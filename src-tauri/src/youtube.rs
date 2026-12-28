use crate::db::{canonical_track_key, normalize_key, strip_edition_tags, Database};
use crate::models::{AlbumSummary, ArtistSummary, StreamResolution, Track};
use crate::stream_proxy::{find_ffmpeg_binary, ProxyState};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

const YTM_SONGS_PARAM: &str = "EgWKAQIIAWoMEAMQBBAJEAoQBRAV";
const YTM_ARTISTS_PARAM: &str = "EgWKAQIgAWoMEAMQBBAJEAoQBRAV";
const STREAM_CACHE_TTL: Duration = Duration::from_secs(25 * 60);
const RAM_RECHECK_AFTER: Duration = Duration::from_secs(15 * 60);
const VISITOR_TTL: Duration = Duration::from_secs(12 * 60);
const MAX_CACHE_ENTRIES: usize = 64;

#[derive(Clone, Debug)]
struct ExtractedAudio {
    url: String,
    mime_type: String,
    codec: String,
}

#[derive(Clone, Debug, Default)]
struct ExtractedFormats {
    aac: Option<ExtractedAudio>,
    opus: Option<ExtractedAudio>,
}

impl ExtractedFormats {
    fn has_any(&self) -> bool {
        self.aac.is_some() || self.opus.is_some()
    }

    fn pick(&self, prefer_opus: bool) -> Option<(ExtractedAudio, Option<ExtractedAudio>)> {
        if prefer_opus {
            match (&self.opus, &self.aac) {
                (Some(op), Some(aa)) => Some((op.clone(), Some(aa.clone()))),
                (Some(op), None) => Some((op.clone(), None)),
                (None, Some(aa)) => Some((aa.clone(), None)),
                (None, None) => None,
            }
        } else {
            match (&self.aac, &self.opus) {
                (Some(aa), Some(op)) => Some((aa.clone(), Some(op.clone()))),
                (Some(aa), None) => Some((aa.clone(), None)),
                (None, Some(op)) => Some((op.clone(), None)),
                (None, None) => None,
            }
        }
    }
}

fn should_prefer_opus(preferred_codec: Option<&str>) -> bool {
    match preferred_codec.map(|s| s.trim().to_lowercase()).as_deref() {
        Some("opus") | Some("webm") => true,
        Some("aac") | Some("m4a") | Some("mp4") => false,
        _ => cfg!(target_os = "linux"),
    }
}

#[derive(Clone)]
struct CachedStream {
    formats: ExtractedFormats,
    video_id: String,
    title: String,
    artist: String,
    source: String,
    method: String,
    inserted_at: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct YtmBrowseArtist {
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub subscribers: Option<String>,
    pub description: Option<String>,
    pub songs: Vec<Track>,
}

#[derive(Clone)]
pub struct YouTubeEngine {
    pub client: Client,
    cache: Arc<Mutex<HashMap<String, CachedStream>>>,
    visitor_id: Arc<Mutex<Option<(String, Instant)>>>,
    in_flight_prefetch: Arc<Mutex<HashSet<String>>>,
    region: Arc<RwLock<String>>,
    hl: Arc<RwLock<String>>,
}

impl YouTubeEngine {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            cache: Arc::new(Mutex::new(HashMap::new())),
            visitor_id: Arc::new(Mutex::new(None)),
            in_flight_prefetch: Arc::new(Mutex::new(HashSet::new())),
            region: Arc::new(RwLock::new("US".to_string())),
            hl: Arc::new(RwLock::new("en".to_string())),
        }
    }

    pub fn set_region(&self, code: &str) {
        let clean: String = code
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        if clean.len() == 2 {
            if let Ok(mut g) = self.region.write() {
                *g = clean;
            }
        }
    }

    fn current_region(&self) -> String {
        self.region
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "US".to_string())
    }

    pub fn set_language(&self, lang: &str) {
        let clean = if lang.trim().to_lowercase().starts_with("es") {
            "es".to_string()
        } else {
            "en".to_string()
        };
        if let Ok(mut g) = self.hl.write() {
            *g = clean;
        }
    }

    pub fn current_language(&self) -> String {
        self.hl
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "en".to_string())
    }

    pub async fn warm_visitor_id(&self) {
        let _ = self.get_visitor_id(false).await;
    }

    fn invalidate_visitor_id(&self) {
        if let Ok(mut guard) = self.visitor_id.lock() {
            *guard = None;
        }
    }

    async fn get_visitor_id(&self, force_refresh: bool) -> Option<String> {
        if !force_refresh {
            if let Ok(guard) = self.visitor_id.lock() {
                if let Some((ref v, ts)) = *guard {
                    if ts.elapsed() < VISITOR_TTL {
                        return Some(v.clone());
                    }
                }
            }
        }
        let resp = self
            .client
            .post("https://www.youtube.com/youtubei/v1/visitor_id?prettyPrint=false")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
            )
            .header("Origin", "https://www.youtube.com")
            .json(&json!({
                "context": {
                    "client": {
                        "clientName": "WEB",
                        "clientVersion": "2.20250301.00.00"
                    }
                }
            }))
            .timeout(Duration::from_secs(4))
            .send()
            .await
            .ok()?;
        let v: Value = resp.json().await.ok()?;
        let vid = v.pointer("/responseContext/visitorData")?.as_str()?.to_string();
        if let Ok(mut guard) = self.visitor_id.lock() {
            *guard = Some((vid.clone(), Instant::now()));
        }
        Some(vid)
    }

    pub fn cached_count(&self) -> usize {
        self.cache.lock().map(|m| m.len()).unwrap_or(0)
    }

    pub fn invalidate_ram_cache_for_track(&self, track: &Track) {
        let norm = normalize_key(&track.artist, &track.title);
        let canon = canonical_track_key(&track.artist, &track.title);
        if let Ok(mut map) = self.cache.lock() {
            map.retain(|k, _| {
                !k.starts_with(&format!("{}::", track.id))
                    && (norm.is_empty() || !k.ends_with(&format!("::{norm}")))
                    && (canon.is_empty() || !k.contains(&canon))
            });
        }
    }

    pub fn clear_ram_cache(&self) {
        if let Ok(mut map) = self.cache.lock() {
            map.clear();
        }
    }

    pub fn find_ytdlp_binary(&self) -> Option<PathBuf> {
        #[cfg(windows)]
        let bin_name = "yt-dlp.exe";
        #[cfg(not(windows))]
        let bin_name = "yt-dlp";

        if let Some(app_data) = dirs::data_dir() {
            let solar_bin = app_data.join("SolarHaze").join("bin").join(bin_name);
            if solar_bin.exists() {
                return Some(solar_bin);
            }
            #[cfg(windows)]
            {
                let aura_bin = app_data.join("aura-player").join("bin").join(bin_name);
                if aura_bin.exists() {
                    return Some(aura_bin);
                }
            }
        }

        #[cfg(unix)]
        {
            for std_path in ["/usr/local/bin/yt-dlp", "/usr/bin/yt-dlp"] {
                let p = PathBuf::from(std_path);
                if p.exists() {
                    return Some(p);
                }
            }
            if let Some(home) = dirs::home_dir() {
                let local_bin = home.join(".local").join("bin").join("yt-dlp");
                if local_bin.exists() {
                    return Some(local_bin);
                }
            }
        }

        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let cand = dir.join(bin_name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
        None
    }

    /// Búsqueda en YouTube Music Innertube con filtro opcional:
    /// - None: búsqueda general (incluye Tarjeta Principal, Canciones, Artistas, Álbumes, Vídeos)
    /// - Some("EgWKAQIIAWoMEAMQBBAJEAoQBRAV"): filtro Canciones (metadatos completos de artista/álbum/duración)
    /// - Some("EgWKAQIgAWoMEAMQBBAJEAoQBRAV"): filtro Artistas oficiales
    pub async fn search_music_raw(
        &self,
        query: &str,
        params: Option<&str>,
    ) -> Result<(Vec<Track>, Vec<ArtistSummary>, Vec<AlbumSummary>), String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok((vec![], vec![], vec![]));
        }

        let region = self.current_region();
        let hl = self.current_language();
        let mut payload = json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20250305.01.00",
                    "hl": hl,
                    "gl": region
                }
            },
            "query": trimmed
        });
        if let Some(p) = params {
            payload["params"] = json!(p);
        }

        let res = self
            .client
            .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .json(&payload)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| format!("YTM search error: {e}"))?;

        if !res.status().is_success() {
            return Err(format!("YTM search HTTP {}", res.status().as_u16()));
        }
        let data: Value = res.json().await.map_err(|e| e.to_string())?;
        let mut tracks = Vec::new();
        let mut artists = Vec::new();
        let mut albums = Vec::new();
        let is_songs_filter = params == Some(YTM_SONGS_PARAM);
        collect_ytm_items(&data, &mut tracks, &mut artists, &mut albums, is_songs_filter);
        Ok((tracks, artists, albums))
    }

    /// Búsqueda híbrida completa en YouTube Music (General + Canciones + Artistas oficiales en paralelo).
    /// Promueve siempre versiones oficiales de estudio (carátula cuadrada de álbum) sobre videos de YouTube,
    /// deduplica por clave canónica y enriquece cualquier miniatura de YouTube con carátula oficial (Deezer/iTunes).
    pub async fn search_music(&self, query: &str) -> Result<(Vec<Track>, Vec<ArtistSummary>, Vec<AlbumSummary>), String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok((vec![], vec![], vec![]));
        }

        let (all_res, songs_res, artists_res) = tokio::join!(
            self.search_music_raw(trimmed, None),
            self.search_music_raw(trimmed, Some(YTM_SONGS_PARAM)),
            self.search_music_raw(trimmed, Some(YTM_ARTISTS_PARAM))
        );

        // Si las 3 llamadas principales fallaron todas (ej. sin red o proveedor caído), propagar error real (SH-04/SH-09).
        if all_res.is_err() && songs_res.is_err() && artists_res.is_err() {
            let err_msg = all_res
                .err()
                .or_else(|| songs_res.err())
                .or_else(|| artists_res.err())
                .unwrap_or_else(|| "YouTube Music unavailable".into());
            return Err(err_msg);
        }

        let (all_tracks, all_artists, all_albums) = all_res.unwrap_or_default();
        let (song_tracks, _, _) = songs_res.unwrap_or_default();
        let (_, official_artists, _) = artists_res.unwrap_or_default();

        // Filtrar únicamente entradas con título visualmente vacío (ej. U+3164 Hangul Filler, U+2800, caracteres invisibles),
        // respetando todos los resultados que devuelve YouTube Music (Romaji→japonés, búsquedas por letra/OST, typos y artistas asociados).
        let all_tracks: Vec<Track> = all_tracks
            .into_iter()
            .filter(|t| !is_visually_blank(&t.title))
            .collect();
        let song_tracks: Vec<Track> = song_tracks
            .into_iter()
            .filter(|t| !is_visually_blank(&t.title))
            .collect();

        // 1) Si la Tarjeta Principal (all_tracks[0]) es un Vídeo de YouTube (miniatura 16:9 ytimg.com),
        // buscar primero la Canción Oficial de Estudio equivalente (misma pista con carátula cuadrada de álbum).
        let mut promoted_top: Option<Track> = None;
        let mut replaced_video_card_id: Option<String> = None;
        if let Some(first_card) = all_tracks.first() {
            let card_is_video = first_card.source.as_deref() != Some("YouTube Music")
                || is_youtube_video_thumb(first_card.cover.as_deref());
            if !card_is_video {
                promoted_top = Some(first_card.clone());
            } else {
                // a) Buscar coincidencia exacta en song_tracks ya descargados (0 ms)
                let card_canon = canonical_track_key(&first_card.artist, &first_card.title);
                if let Some(matched) = song_tracks.iter().find(|s| {
                    let sc = canonical_track_key(&s.artist, &s.title);
                    (!card_canon.is_empty() && sc == card_canon)
                        || score_candidate(s, &first_card.title, &first_card.artist, first_card.duration_seconds, 0) >= 220
                }) {
                    promoted_top = Some(matched.clone());
                    replaced_video_card_id = Some(first_card.id.clone());
                } else {
                    // b) Consulta dirigida rápida con el título/artista corregido del Top Card (cubre errores de tipeo en la búsqueda)
                    let primary_art = clean_primary_artist(&first_card.artist);
                    let refined_q = format!("{} {}", strip_edition_tags(&first_card.title), primary_art)
                        .trim()
                        .to_string();
                    if !refined_q.is_empty() {
                        if let Ok((refined_songs, _, _)) = self
                            .search_music_raw(&refined_q, Some(YTM_SONGS_PARAM))
                            .await
                        {
                            if let Some((sc, best)) = pick_best_candidate_scored(
                                &refined_songs,
                                &first_card.title,
                                &first_card.artist,
                                first_card.duration_seconds,
                            ) {
                                if sc >= 160 {
                                    promoted_top = Some(best.clone());
                                    replaced_video_card_id = Some(first_card.id.clone());
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2) Combinar y deduplicar por ID y clave canónica, prefiriendo SIEMPRE Canciones Oficiales (carátula cuadrada)
        // frente a vídeos de YouTube con miniatura 16:9.
        let mut tracks: Vec<Track> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut canon_to_idx: HashMap<String, usize> = HashMap::new();
        let promoted_id = promoted_top.as_ref().map(|t| t.id.clone());
        if let Some(ref vid_id) = replaced_video_card_id {
            if promoted_id.as_deref() != Some(vid_id.as_str()) {
                seen_ids.insert(vid_id.clone());
            }
        }

        let mut push_track = |t: Track| {
            if !seen_ids.insert(t.id.clone()) {
                return;
            }
            let ck = canonical_track_key(&t.artist, &t.title);
            let incoming_official = t.source.as_deref() == Some("YouTube Music")
                && !is_youtube_video_thumb(t.cover.as_deref());
            if !ck.is_empty() {
                if let Some(&existing_idx) = canon_to_idx.get(&ck) {
                    let existing = &tracks[existing_idx];
                    let existing_official = existing.source.as_deref() == Some("YouTube Music")
                        && !is_youtube_video_thumb(existing.cover.as_deref());
                    if incoming_official && !existing_official {
                        tracks[existing_idx] = t;
                    }
                    return;
                }
                canon_to_idx.insert(ck, tracks.len());
            }
            tracks.push(t);
        };

        if let Some(top) = promoted_top {
            push_track(top);
        }
        for t in song_tracks {
            push_track(t);
        }
        for t in all_tracks {
            push_track(t);
        }

        // 3) Ordenar priorizando: (a) pista oficial promovida del Top Card, (b) relevancia real con la consulta,
        // (c) canciones oficiales de álbum frente a vídeos de YouTube.
        let mut indexed: Vec<(usize, i32, Track)> = tracks
            .into_iter()
            .enumerate()
            .map(|(orig_idx, t)| {
                let is_promoted = promoted_id.as_deref() == Some(t.id.as_str());
                let rel = score_search_display_rank(&t, trimmed, orig_idx, is_promoted);
                (orig_idx, rel, t)
            })
            .collect();
        indexed.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut tracks: Vec<Track> = indexed.into_iter().map(|(_, _, t)| t).collect();
        tracks.truncate(30);

        // 4) Enriquecer carátulas oficiales cuadradas (Deezer -> iTunes) para cualquier resultado restante
        // que todavía tenga una miniatura de vídeo de YouTube (i.ytimg.com o 16:9) o sin carátula.
        let total_tracks = tracks.len();
        self.enrich_official_album_covers(&mut tracks, total_tracks).await;

        // Combinar artistas: priorizar Artistas Oficiales + Top Card sin restringir por coincidencia textual rígida
        let q_low = trimmed.to_lowercase();
        let mut artists = Vec::new();
        let mut seen_a = std::collections::HashSet::new();
        for a in official_artists.into_iter().chain(all_artists.into_iter()) {
            if is_visually_blank(&a.name) {
                continue;
            }
            let key = a
                .browse_id
                .as_deref()
                .filter(|b| !b.is_empty())
                .map(|b| format!("id:{b}"))
                .unwrap_or_else(|| a.name.to_lowercase().trim().to_string());
            if !key.is_empty() && seen_a.insert(key) {
                artists.push(a);
            }
        }
        artists.sort_by_key(|a| {
            let n = a.name.to_lowercase();
            let n_norm = norm_match_str(&a.name);
            let q_norm = norm_match_str(trimmed);
            if n == q_low || (!q_norm.is_empty() && n_norm == q_norm) {
                0
            } else if n.contains(&q_low) || q_low.contains(&n) || (!q_norm.is_empty() && (n_norm.contains(&q_norm) || q_norm.contains(&n_norm))) {
                1
            } else {
                2
            }
        });

        let mut albums = Vec::new();
        let mut seen_al = std::collections::HashSet::new();
        for al in all_albums {
            if is_visually_blank(&al.title) {
                continue;
            }
            if seen_al.insert(al.id.clone()) {
                albums.push(al);
            }
        }

        artists.truncate(12);
        albums.truncate(15);
        Ok((tracks, artists, albums))
    }

    /// Consulta autoritativa por `browse_id` en YouTube Music Innertube (`/youtubei/v1/browse`) (SH-01).
    /// Conserva la identidad exacta del artista (p. ej. "Um, Jennifer?") y obtiene sus canciones oficiales sin cruzar artistas.
    pub async fn fetch_ytm_artist_browse(&self, browse_id: &str) -> Result<YtmBrowseArtist, String> {
        let bid = browse_id.trim();
        if bid.is_empty() {
            return Err("Empty browse_id".into());
        }
        let region = self.current_region();
        let hl = self.current_language();
        let payload = json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20250305.01.00",
                    "hl": hl,
                    "gl": region
                }
            },
            "browseId": bid
        });

        let res = self
            .client
            .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
            )
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .json(&payload)
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| format!("YTM artist browse error: {e}"))?;

        if !res.status().is_success() {
            return Err(format!("YTM artist browse HTTP {}", res.status()));
        }
        if !res.status().is_success() {
            return Err(format!("YTM search HTTP {}", res.status().as_u16()));
        }
        let data: Value = res.json().await.map_err(|e| e.to_string())?;
        let mut out = YtmBrowseArtist::default();

        let header = data
            .pointer("/header/musicImmersiveHeaderRenderer")
            .or_else(|| data.pointer("/header/musicVisualHeaderRenderer"));
        if let Some(h) = header {
            let name = h
                .pointer("/title/runs/0/text")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            out.name = name;

            if let Some(desc_runs) = h.pointer("/description/runs").and_then(|v| v.as_array()) {
                let d: String = desc_runs
                    .iter()
                    .filter_map(|r| r.get("text").and_then(|s| s.as_str()))
                    .collect();
                let d_trim = d.trim();
                if d_trim.len() > 25 {
                    out.description = Some(d_trim.to_string());
                }
            }

            let subs = h
                .pointer("/subscriptionButton/subscribeButtonRenderer/subscriberCountText/runs/0/text")
                .or_else(|| h.pointer("/subscriptionButton/subscribeButtonRenderer/longSubscriberCountText/runs/0/text"))
                .or_else(|| h.pointer("/monthlyListenerCount/runs/0/text"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            out.subscribers = subs;

            let thumbs = h
                .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                .or_else(|| h.pointer("/foregroundThumbnail/musicThumbnailRenderer/thumbnail/thumbnails"))
                .and_then(|v| v.as_array());
            if let Some(arr) = thumbs {
                if let Some(best) = arr.last().and_then(|t| t.get("url")).and_then(|u| u.as_str()) {
                    out.banner = Some(best.to_string());
                    out.avatar = Some(upscale_ytm_thumb(best));
                }
            }
            if let Some(fg) = h
                .pointer("/foregroundThumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.last())
                .and_then(|t| t.get("url"))
                .and_then(|u| u.as_str())
            {
                out.avatar = Some(upscale_ytm_thumb(fg));
            }
        }

        let mut songs = Vec::new();
        let mut dummy_a = Vec::new();
        let mut dummy_al = Vec::new();
        if let Some(sections) = data
            .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
            .and_then(|v| v.as_array())
        {
            for sec in sections {
                if let Some(shelf) = sec.get("musicShelfRenderer") {
                    collect_ytm_items(shelf, &mut songs, &mut dummy_a, &mut dummy_al, true);
                }
            }
        }
        if let Some(ref canonical_name) = out.name {
            for t in &mut songs {
                if t.artist.trim().is_empty() || t.artist == "YouTube Music" {
                    t.artist = canonical_name.clone();
                }
            }
        }
        songs.retain(|t| !is_visually_blank(&t.title));
        out.songs = songs;
        Ok(out)
    }

    pub(crate) async fn enrich_official_album_covers(&self, tracks: &mut [Track], max_check: usize) {
        let indices: Vec<usize> = tracks
            .iter()
            .enumerate()
            .take(max_check)
            .filter(|(_, t)| is_youtube_video_thumb(t.cover.as_deref()))
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            return;
        }
        let sem = Arc::new(Semaphore::new(6));
        let mut tasks = Vec::with_capacity(indices.len());
        for idx in indices {
            let cli = self.client.clone();
            let sem_c = sem.clone();
            let title = strip_edition_tags(&tracks[idx].title);
            let artist = clean_primary_artist(&tracks[idx].artist);
            tasks.push(tokio::spawn(async move {
                let _permit = sem_c.acquire().await.ok();
                let cov = lookup_official_cover_art(&cli, &title, &artist).await;
                (idx, cov)
            }));
        }
        for task in tasks {
            if let Ok((idx, Some((cov, opt_album)))) = task.await {
                if let Some(t) = tracks.get_mut(idx) {
                    t.cover = Some(cov);
                    if let Some(alb) = opt_album {
                        if t.album == "YouTube Music" || t.album == "YouTube" || t.album.is_empty() {
                            t.album = alb;
                        }
                    }
                }
            }
        }
    }

    /// Búsqueda de respaldo en YouTube Web estándar (para pistas indie o re-subidas que no están en YTM Songs)
    pub async fn search_youtube_web(&self, query: &str) -> Result<Vec<Track>, String> {
        let region = self.current_region();
        let hl = self.current_language();
        let payload = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250305.00.00",
                    "hl": hl,
                    "gl": region
                }
            },
            "query": query.trim()
        });
        let res = self
            .client
            .post("https://www.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36")
            .json(&payload)
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| format!("YT web search error: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("YTM search HTTP {}", res.status().as_u16()));
        }
        let data: Value = res.json().await.map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        collect_yt_web_videos(&data, &mut out);
        out.truncate(12);
        Ok(out)
    }

    /// Resolución TURBO de stream:
    /// 1) Descarga local offline (<1 ms)
    /// 2) Caché RAM vigente (0 ms durante 15 min)
    /// 3) Caché permanente SQLite de videoId (evita re-buscar en YTM)
    /// 4) Vía rápida Innertube VISIONOS en Rust (~90-180 ms) extrayendo Opus/WebM + AAC/MP4 en paralelo
    /// 5) Respaldo automático `yt-dlp` verificado + Auto-rescate si el ID murió
    pub async fn resolve_stream(
        &self,
        db: &Database,
        proxy: &ProxyState,
        proxy_port: u16,
        track: &Track,
        force_fresh: bool,
    ) -> Result<StreamResolution, String> {
        self.resolve_stream_inner(db, proxy, proxy_port, track, force_fresh, true, None)
            .await
    }

    pub async fn resolve_stream_with_codec(
        &self,
        db: &Database,
        proxy: &ProxyState,
        proxy_port: u16,
        track: &Track,
        force_fresh: bool,
        preferred_codec: Option<&str>,
    ) -> Result<StreamResolution, String> {
        self.resolve_stream_inner(
            db,
            proxy,
            proxy_port,
            track,
            force_fresh,
            true,
            preferred_codec,
        )
        .await
    }

    /// Pre-calentamiento ligero en segundo plano: SOLO usa vía rápida Rust (~100 ms),
    /// deduplica solicitudes en vuelo y NUNCA lanza yt-dlp en segundo plano.
    pub async fn prefetch_fast(
        &self,
        db: &Database,
        proxy: &ProxyState,
        proxy_port: u16,
        track: &Track,
    ) {
        if !track.is_online {
            return;
        }
        if db
            .find_local_download(&track.artist, &track.title, track.video_id.as_deref())
            .is_some()
        {
            return;
        }
        let cache_key = format!("{}::{}", track.id, normalize_key(&track.artist, &track.title));
        if let Ok(m) = self.cache.lock() {
            if let Some(entry) = m.get(&cache_key) {
                if entry.inserted_at.elapsed() < STREAM_CACHE_TTL {
                    return;
                }
            }
        }
        {
            let Ok(mut inflight) = self.in_flight_prefetch.lock() else {
                return;
            };
            if inflight.len() >= 2 || !inflight.insert(cache_key.clone()) {
                return;
            }
        }
        let _ = self
            .resolve_stream_inner(db, proxy, proxy_port, track, false, false, None)
            .await;
        if let Ok(mut inflight) = self.in_flight_prefetch.lock() {
            inflight.remove(&cache_key);
        }
    }

    fn build_remote_resolution(
        proxy: &ProxyState,
        proxy_port: u16,
        token_seed: &str,
        formats: &ExtractedFormats,
        prefer_opus: bool,
        video_id: String,
        title: String,
        artist: String,
        source_label: String,
        method: String,
        elapsed_ms: u128,
    ) -> Option<StreamResolution> {
        let (primary, fallback) = formats.pick(prefer_opus)?;
        let primary_token = format!("sh_{}_{}", hash_short(token_seed), primary.codec);
        proxy.register_remote_stream(
            &primary_token,
            primary.url.clone(),
            Some(primary.mime_type.clone()),
        );
        let audio_url = format!("http://127.0.0.1:{proxy_port}/stream/{primary_token}");

        let (fallback_audio_url, fallback_mime_type, fallback_codec) = if let Some(fb) = fallback {
            let fb_token = format!("sh_{}_{}", hash_short(token_seed), fb.codec);
            proxy.register_remote_stream(&fb_token, fb.url, Some(fb.mime_type.clone()));
            (
                Some(format!("http://127.0.0.1:{proxy_port}/stream/{fb_token}")),
                Some(fb.mime_type),
                Some(fb.codec),
            )
        } else {
            (None, None, None)
        };

        let compat_audio_url = find_ffmpeg_binary()
            .map(|_| format!("http://127.0.0.1:{proxy_port}/stream-compat/{primary_token}"));

        Some(StreamResolution {
            audio_url,
            fallback_audio_url,
            compat_audio_url,
            mime_type: Some(primary.mime_type),
            fallback_mime_type,
            codec: Some(primary.codec),
            fallback_codec,
            raw_url: Some(primary.url),
            video_id: Some(video_id.clone()),
            youtube_url: Some(format!("https://www.youtube.com/watch?v={video_id}")),
            music_url: Some(format!("https://music.youtube.com/watch?v={video_id}")),
            resolved_title: Some(title),
            resolved_artist: Some(artist),
            resolved_cover: None,
            resolved_duration: None,
            source_label,
            is_local: false,
            elapsed_ms,
            method,
        })
    }

    async fn resolve_stream_inner(
        &self,
        db: &Database,
        proxy: &ProxyState,
        proxy_port: u16,
        track: &Track,
        force_fresh: bool,
        allow_slow_fallback: bool,
        preferred_codec: Option<&str>,
    ) -> Result<StreamResolution, String> {
        let t0 = Instant::now();
        let prefer_opus = should_prefer_opus(preferred_codec);

        // 1. Archivo local directo o descarga offline previa (0 ms!)
        if let Some(fp) = &track.file_path {
            if !track.is_online && std::path::Path::new(fp).exists() {
                return Ok(StreamResolution {
                    audio_url: ProxyState::local_file_url(proxy_port, fp),
                    fallback_audio_url: None,
                    compat_audio_url: ProxyState::local_compat_url(proxy_port, fp),
                    mime_type: None,
                    fallback_mime_type: None,
                    codec: track.format.clone(),
                    fallback_codec: None,
                    raw_url: None,
                    video_id: track.video_id.clone(),
                    youtube_url: None,
                    music_url: None,
                    resolved_title: Some(track.title.clone()),
                    resolved_artist: Some(track.artist.clone()),
                    resolved_cover: track.cover.clone(),
                    resolved_duration: (track.duration_seconds > 0.5).then_some(track.duration_seconds),
                    source_label: "Biblioteca Local".into(),
                    is_local: true,
                    elapsed_ms: t0.elapsed().as_millis(),
                    method: "local-disk".into(),
                });
            }
        }
        if !force_fresh {
            if let Some((dl_path, fmt, ytid, dl_cover, dl_dur)) =
                db.find_local_download_meta(&track.artist, &track.title, track.video_id.as_deref())
            {
                let chosen_cover = dl_cover
                    .filter(|c| !is_youtube_video_thumb(Some(c.as_str())))
                    .or_else(|| track.cover.clone().filter(|c| !is_youtube_video_thumb(Some(c.as_str()))))
                    .or_else(|| track.cover.clone());
                let chosen_dur = if dl_dur > 0.5 {
                    Some(dl_dur)
                } else if track.duration_seconds > 0.5 {
                    Some(track.duration_seconds)
                } else {
                    None
                };
                return Ok(StreamResolution {
                    audio_url: ProxyState::local_file_url(proxy_port, &dl_path),
                    fallback_audio_url: None,
                    compat_audio_url: ProxyState::local_compat_url(proxy_port, &dl_path),
                    mime_type: None,
                    fallback_mime_type: None,
                    codec: Some(fmt),
                    fallback_codec: None,
                    raw_url: None,
                    video_id: ytid.clone(),
                    youtube_url: ytid.as_ref().map(|v| format!("https://www.youtube.com/watch?v={v}")),
                    music_url: ytid.as_ref().map(|v| format!("https://music.youtube.com/watch?v={v}")),
                    resolved_title: Some(track.title.clone()),
                    resolved_artist: Some(track.artist.clone()),
                    resolved_cover: chosen_cover,
                    resolved_duration: chosen_dur,
                    source_label: "Descarga Offline (0 ms)".into(),
                    is_local: true,
                    elapsed_ms: t0.elapsed().as_millis(),
                    method: "offline-cache".into(),
                });
            }
        }

        let cache_key = format!("{}::{}", track.id, normalize_key(&track.artist, &track.title));

        // 2. Caché RAM (0 ms si el buffer ya está activo; al reproducir valida/abre la única conexión `bytes=0-` antes de devolver)
        if !force_fresh {
            let cached_opt = self.cache.lock().ok().and_then(|m| m.get(&cache_key).cloned());
            if let Some(entry) = cached_opt {
                if entry.inserted_at.elapsed() < STREAM_CACHE_TTL {
                    if let Some((primary, _)) = entry.formats.pick(prefer_opus) {
                        let primary_token = format!("sh_{}_{}", hash_short(&cache_key), primary.codec);
                        let ok = if allow_slow_fallback {
                            proxy
                                .prime_remote_stream(&primary_token, &primary.url, Some(&primary.mime_type))
                                .await
                                .is_ok()
                        } else if entry.inserted_at.elapsed() > RAM_RECHECK_AFTER {
                            self.check_reachable(&primary.url, true).await
                        } else {
                            true
                        };
                        if ok {
                            if let Some(res) = Self::build_remote_resolution(
                                proxy,
                                proxy_port,
                                &cache_key,
                                &entry.formats,
                                prefer_opus,
                                entry.video_id.clone(),
                                entry.title.clone(),
                                entry.artist.clone(),
                                entry.source.clone(),
                                format!("ram-cache({})", entry.method),
                                t0.elapsed().as_millis(),
                            ) {
                                return Ok(res);
                            }
                        } else if let Ok(mut m) = self.cache.lock() {
                            m.remove(&cache_key);
                        }
                    }
                }
            }
        } else {
            if let Ok(mut m) = self.cache.lock() {
                m.remove(&cache_key);
            }
            // Rotar visitorData al forzar stream fresco para no reutilizar un token agotado/403 en bucle
            self.invalidate_visitor_id();
        }

        // 3. Determinar video_id (priorizando override manual -> ID directo -> caché validado -> YTM Songs oficial)
        let (mut video_id, mut res_title, mut res_artist, mut res_source) =
            self.resolve_video_id(db, track, force_fresh).await?;

        // 4. Extraer stream del video_id inicial (Innertube VISIONOS ~90-180 ms: extrae Opus/WebM + AAC/MP4 simultáneamente)
        let mut resolved_pair: Option<(ExtractedFormats, String)> = None;
        let mut is_dead_video = false;
        match self.extract_via_innertube_fast(&video_id, prefer_opus).await {
            Ok(fmts) => {
                resolved_pair = Some((fmts, "rust-innertube-fast".into()));
            }
            Err(e) if e.starts_with("UNPLAYABLE:") => {
                is_dead_video = true;
            }
            Err(_) => {}
        }

        // Si es pre-calentamiento en segundo plano, nunca disparar yt-dlp ni búsquedas de rescate pesadas
        if resolved_pair.is_none() && !allow_slow_fallback {
            return Err("Prefetch omitido (requiere extracción lenta)".into());
        }

        // 5. Respaldo yt-dlp solo si el video NO está marcado como borrado/no disponible, verificando que sea reproducible
        if resolved_pair.is_none() && !is_dead_video {
            if let Ok(ext) = self.extract_via_ytdlp(&video_id, prefer_opus).await {
                if self.check_reachable(&ext.url, true).await {
                    let mut fmts = ExtractedFormats::default();
                    if ext.codec == "opus" {
                        fmts.opus = Some(ext);
                    } else {
                        fmts.aac = Some(ext);
                    }
                    resolved_pair = Some((fmts, "yt-dlp-fallback".into()));
                }
            }
        }

        // 6. AUTO-RESCATE DE ID MUERTO/NO DISPONIBLE (instantáneo en Rust y cacheado permanentemente!)
        if resolved_pair.is_none() && !track.title.trim().is_empty() {
            let dead_id = video_id.clone();
            let rescue_cands = self.find_rescue_candidates(track, &dead_id).await;
            for cand in rescue_cands.into_iter().take(3) {
                let cand_vid = cand.video_id.clone().unwrap_or_else(|| cand.id.clone());
                let mut extracted: Option<(ExtractedFormats, String)> = None;
                if let Ok(fmts) = self.extract_via_innertube_fast(&cand_vid, prefer_opus).await {
                    extracted = Some((fmts, "rust-rescue-fast".into()));
                }
                if extracted.is_none() {
                    if let Ok(ext) = self.extract_via_ytdlp(&cand_vid, prefer_opus).await {
                        if self.check_reachable(&ext.url, true).await {
                            let mut fmts = ExtractedFormats::default();
                            if ext.codec == "opus" {
                                fmts.opus = Some(ext);
                            } else {
                                fmts.aac = Some(ext);
                            }
                            extracted = Some((fmts, "yt-dlp-rescue".into()));
                        }
                    }
                }
                if let Some(pair) = extracted {
                    let dead_key = format!("dead_id::{dead_id}");
                    let lookup_key = normalize_key(&track.artist, &track.title);
                    let canon_key = canonical_track_key(&track.artist, &track.title);
                    let src_label = cand.source.as_deref().unwrap_or("YouTube Music");
                    db.save_cached_video_id(&dead_key, &cand_vid, &cand.title, &cand.artist, src_label);
                    db.save_cached_video_id(&lookup_key, &cand_vid, &cand.title, &cand.artist, src_label);
                    if !canon_key.is_empty() && canon_key != lookup_key {
                        db.save_cached_video_id(&canon_key, &cand_vid, &cand.title, &cand.artist, src_label);
                    }
                    video_id = cand_vid;
                    res_title = cand.title;
                    res_artist = cand.artist;
                    res_source = "YouTube Music (Rescatado)".into();
                    resolved_pair = Some(pair);
                    break;
                }
            }
        }

        let (mut formats, method) = resolved_pair.ok_or_else(|| {
            format!(
                "No se pudo extraer audio para \"{}\" (ID {video_id} no disponible y sin copia alternativa)",
                track.title
            )
        })?;

        let mut token_seed = format!("{cache_key}_{}", t0.elapsed().as_nanos());

        // Para reproducción real (no hover prefetch), abrir y validar la ÚNICA conexión `bytes=0-` hacia el buffer RAM
        // ANTES de devolver la URL a `<audio>`. Si googlevideo rechaza con 403 en el primer byte, rotamos visitorData
        // y/o probamos el códec alternativo al instante para no entregar jamás un stream 403 al reproductor.
        if allow_slow_fallback {
            let mut primed = false;
            for prime_try in 0..3 {
                if let Some((primary, fallback)) = formats.pick(prefer_opus) {
                    let p_tok = format!("sh_{}_{}", hash_short(&token_seed), primary.codec);
                    if proxy
                        .prime_remote_stream(&p_tok, &primary.url, Some(&primary.mime_type))
                        .await
                        .is_ok()
                    {
                        primed = true;
                        break;
                    }
                    if let Some(fb) = fallback {
                        let fb_tok = format!("sh_{}_{}", hash_short(&token_seed), fb.codec);
                        if proxy
                            .prime_remote_stream(&fb_tok, &fb.url, Some(&fb.mime_type))
                            .await
                            .is_ok()
                        {
                            let mut only_fb = ExtractedFormats::default();
                            if fb.codec == "opus" {
                                only_fb.opus = Some(fb);
                            } else {
                                only_fb.aac = Some(fb);
                            }
                            formats = only_fb;
                            primed = true;
                            break;
                        }
                    }
                }
                if prime_try < 2 {
                    self.invalidate_visitor_id();
                    if let Ok(fresh_fmts) = self.extract_via_innertube_fast(&video_id, prefer_opus).await {
                        formats = fresh_fmts;
                        token_seed = format!("{cache_key}_{}_{}", t0.elapsed().as_nanos(), prime_try + 1);
                    }
                }
            }
            if !primed {
                // Último intento rápido con yt-dlp antes de fallar
                if let Ok(ext) = self.extract_via_ytdlp(&video_id, prefer_opus).await {
                    let y_tok = format!("sh_{}_{}", hash_short(&token_seed), ext.codec);
                    if proxy
                        .prime_remote_stream(&y_tok, &ext.url, Some(&ext.mime_type))
                        .await
                        .is_ok()
                    {
                        let mut only_y = ExtractedFormats::default();
                        if ext.codec == "opus" {
                            only_y.opus = Some(ext);
                        } else {
                            only_y.aac = Some(ext);
                        }
                        formats = only_y;
                    }
                }
            }
        }

        // Guardar en caché RAM
        if let Ok(mut map) = self.cache.lock() {
            if map.len() >= MAX_CACHE_ENTRIES {
                if let Some(oldest_k) = map
                    .iter()
                    .min_by_key(|(_, v)| v.inserted_at)
                    .map(|(k, _)| k.clone())
                {
                    map.remove(&oldest_k);
                }
            }
            map.insert(
                cache_key.clone(),
                CachedStream {
                    formats: formats.clone(),
                    video_id: video_id.clone(),
                    title: res_title.clone(),
                    artist: res_artist.clone(),
                    source: res_source.clone(),
                    method: method.clone(),
                    inserted_at: Instant::now(),
                },
            );
        }

        Self::build_remote_resolution(
            proxy,
            proxy_port,
            &token_seed,
            &formats,
            prefer_opus,
            video_id,
            res_title,
            res_artist,
            res_source,
            method,
            t0.elapsed().as_millis(),
        )
        .ok_or_else(|| "Sin formato de audio utilizable".into())
    }

    /// Busca fuentes alternativas candidatas (YTM Canciones Oficiales + YTM General + YouTube Web)
    /// para que el usuario pueda verificar o cambiar manualmente la fuente de cualquier pista.
    pub async fn search_alternative_sources(&self, track: &Track) -> Result<Vec<Track>, String> {
        let base_title = strip_edition_tags(&track.title);
        let primary_artist = clean_primary_artist(&track.artist);
        let q_exact = format!("{} {}", track.title, primary_artist).trim().to_string();
        let q_clean = format!("{} {}", base_title, primary_artist).trim().to_string();
        let q_main = if !q_clean.is_empty() { q_clean.clone() } else { q_exact.clone() };
        if q_main.is_empty() {
            return Ok(vec![]);
        }

        let (songs_res, gen_res, web_res) = tokio::join!(
            self.search_music_raw(&q_exact, Some(YTM_SONGS_PARAM)),
            self.search_music_raw(&q_main, None),
            self.search_youtube_web(&q_main)
        );

        let mut pool: Vec<(i32, Track)> = Vec::new();
        let mut seen = HashSet::new();

        let mut push_candidates = |list: Vec<Track>| {
            for (idx, t) in list.into_iter().enumerate() {
                let vid = t.video_id.clone().unwrap_or_else(|| t.id.clone());
                if is_valid_yt_id(&vid) && seen.insert(vid) {
                    let s = score_candidate(&t, &track.title, &track.artist, track.duration_seconds, idx);
                    // Excluir descartados extremos (-1000) salvo si el pool queda casi vacío
                    pool.push((s, t));
                }
            }
        };

        if let Ok((ytm_songs, _, _)) = songs_res {
            push_candidates(ytm_songs);
        }
        if let Ok((ytm_gen, _, _)) = gen_res {
            push_candidates(ytm_gen);
        }
        if let Ok(yt_web) = web_res {
            push_candidates(yt_web);
        }

        pool.sort_by(|a, b| b.0.cmp(&a.0));
        let good: Vec<Track> = pool
            .iter()
            .filter(|(s, _)| *s > -200)
            .map(|(_, t)| t.clone())
            .take(10)
            .collect();
        if !good.is_empty() {
            return Ok(good);
        }
        Ok(pool.into_iter().map(|(_, t)| t).take(8).collect())
    }

    pub(crate) async fn resolve_video_id(
        &self,
        db: &Database,
        track: &Track,
        bypass_cache: bool,
    ) -> Result<(String, String, String, String), String> {
        // 0. Override manual del usuario siempre tiene máxima prioridad
        if let Some(manual) = db.get_manual_video_override(track) {
            return Ok(manual);
        }

        let direct_vid = track
            .video_id
            .as_deref()
            .filter(|v| is_valid_yt_id(v))
            .or_else(|| is_valid_yt_id(&track.id).then_some(track.id.as_str()));

        if let Some(vid) = direct_vid {
            // Si este ID antiguo ya había sido marcado como muerto/rescatado, saltar directo a la copia viva en 0 ms
            if let Some(rescued) = db.get_cached_video_id(&format!("dead_id::{vid}")) {
                return Ok(rescued);
            }
            return Ok((
                vid.to_string(),
                track.title.clone(),
                track.artist.clone(),
                "YouTube Music".into(),
            ));
        }

        let lookup_key = normalize_key(&track.artist, &track.title);
        let canon_key = canonical_track_key(&track.artist, &track.title);

        if !bypass_cache {
            for key in [&lookup_key, &canon_key] {
                if key.is_empty() {
                    continue;
                }
                if let Some((vid, c_title, c_artist, c_source)) = db.get_cached_video_id(key) {
                    if is_cached_match_sane(&c_title, &c_artist, &track.title, &track.artist) {
                        return Ok((vid, c_title, c_artist, c_source));
                    }
                    // Auto-curación: descartar entrada envenenada del caché (ej. bass cover / sped up / otra canción)
                    db.delete_cached_video_id(key);
                }
            }
        } else {
            if !lookup_key.is_empty() {
                db.delete_cached_video_id(&lookup_key);
            }
            if !canon_key.is_empty() {
                db.delete_cached_video_id(&canon_key);
            }
        }

        let primary_artist = clean_primary_artist(&track.artist);
        let base_title = strip_edition_tags(&track.title);

        let mut queries: Vec<String> = Vec::new();
        let push_q = |qs: &mut Vec<String>, s: String| {
            let trimmed = s.split_whitespace().collect::<Vec<_>>().join(" ");
            if !trimmed.is_empty() && !qs.iter().any(|x| x.eq_ignore_ascii_case(&trimmed)) {
                qs.push(trimmed);
            }
        };
        push_q(&mut queries, format!("{} {}", track.title, track.artist));
        push_q(&mut queries, format!("{} {}", base_title, primary_artist));
        push_q(&mut queries, format!("{} {}", track.title, primary_artist));

        let save_winner = |vid: &str, title: &str, artist: &str, source: &str| {
            if !lookup_key.is_empty() {
                db.save_cached_video_id(&lookup_key, vid, title, artist, source);
            }
            if !canon_key.is_empty() && canon_key != lookup_key {
                db.save_cached_video_id(&canon_key, vid, title, artist, source);
            }
        };

        // 1. PRIORIDAD MÁXIMA: YouTube Music filtro "Canciones" (pistas oficiales de estudio / Art Tracks).
        // Evita covers de fans, videos en vivo grabados con teléfono, versiones sped-up y podcasts.
        let mut best_overall: Option<(i32, Track)> = None;
        for q in queries.iter().take(2) {
            if let Ok((song_candidates, _, _)) = self.search_music_raw(q, Some(YTM_SONGS_PARAM)).await {
                if let Some((score, win)) = pick_best_candidate_scored(&song_candidates, &track.title, &track.artist, track.duration_seconds) {
                    if score >= 200 {
                        let vid = win.video_id.clone().unwrap_or_else(|| win.id.clone());
                        save_winner(&vid, &win.title, &win.artist, "YouTube Music");
                        return Ok((vid, win.title.clone(), win.artist.clone(), "YouTube Music".into()));
                    }
                    if best_overall.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                        best_overall = Some((score, win.clone()));
                    }
                }
            }
        }

        // 2. Respaldo 1: Búsqueda General de YouTube Music (separa Canciones de Vídeos y descarta Episodios/Podcasts)
        for q in queries.iter().take(2) {
            if let Ok((candidates, _, _)) = self.search_music_raw(q, None).await {
                if let Some((score, win)) = pick_best_candidate_scored(&candidates, &track.title, &track.artist, track.duration_seconds) {
                    if best_overall.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                        best_overall = Some((score, win.clone()));
                    }
                    if score >= 240 {
                        break;
                    }
                }
            }
        }

        if let Some((score, win)) = &best_overall {
            if *score >= 130 {
                let vid = win.video_id.clone().unwrap_or_else(|| win.id.clone());
                let src = win.source.clone().unwrap_or_else(|| "YouTube Music".into());
                save_winner(&vid, &win.title, &win.artist, &src);
                return Ok((vid, win.title.clone(), win.artist.clone(), src));
            }
        }

        // 3. Respaldo 2: búsqueda en YouTube Web estándar (cubre temas indie o archivos re-subidos como Cartoon Wound)
        let web_q = format!("{} {}", base_title, primary_artist);
        if let Ok(web_cands) = self.search_youtube_web(&web_q).await {
            if let Some((score, win)) = pick_best_candidate_scored(&web_cands, &track.title, &track.artist, track.duration_seconds) {
                if best_overall.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                    best_overall = Some((score, win.clone()));
                }
            }
        }

        if let Some((score, win)) = best_overall {
            if score >= 80 {
                let vid = win.video_id.clone().unwrap_or_else(|| win.id.clone());
                let src = win.source.clone().unwrap_or_else(|| "YouTube".into());
                save_winner(&vid, &win.title, &win.artist, &src);
                return Ok((vid, win.title, win.artist, src));
            }
        }

        Err(format!("No se encontró coincidencia fiable para \"{} - {}\"", track.title, track.artist))
    }

    /// Sondeo para el autodiagnóstico interno: comprueba si Innertube devuelve Opus y/o AAC alcanzables (HTTP 206).
    pub async fn probe_audio_formats(&self, video_id: &str) -> Result<(bool, bool, u128), String> {
        let t0 = Instant::now();
        let fmts = self.extract_via_innertube_fast(video_id, cfg!(target_os = "linux")).await?;
        Ok((fmts.opus.is_some(), fmts.aac.is_some(), t0.elapsed().as_millis()))
    }

    /// Extracción ultrarrápida directa en Rust vía Innertube VISIONOS (~90-180 ms, HTTP 206 completo).
    /// Extrae simultáneamente Opus/WebM (ideal para Linux WebKitGTK) y AAC-LC/MP4 (ideal para Windows WebView2).
    /// Verifica alcanzabilidad MÁS ALLÁ de 1 MiB (`bytes=1048576-1049599`) para descartar sesiones con bloqueo
    /// 403-a-1MiB de googlevideo.com, rotando visitorData automáticamente hasta 3 veces si ocurre.
    async fn extract_via_innertube_fast(
        &self,
        video_id: &str,
        prefer_opus: bool,
    ) -> Result<ExtractedFormats, String> {
        for attempt in 0..3 {
            let force_refresh = attempt > 0;
            if force_refresh {
                self.invalidate_visitor_id();
            }
            let vid = self.get_visitor_id(force_refresh).await.unwrap_or_default();
            match self.extract_via_innertube_once(video_id, &vid).await {
                Ok(fmts) => {
                    if let Some((primary, fallback)) = fmts.pick(prefer_opus) {
                        if self.check_reachable(&primary.url, true).await {
                            return Ok(fmts);
                        }
                        // Si el códec primario dio 403 pasado 1 MiB pero el alternativo pasa completo, usar solo el sano
                        if let Some(fb) = fallback {
                            if self.check_reachable(&fb.url, true).await {
                                let mut clean = ExtractedFormats::default();
                                if fb.codec == "opus" {
                                    clean.opus = Some(fb);
                                } else {
                                    clean.aac = Some(fb);
                                }
                                return Ok(clean);
                            }
                        }
                    }
                }
                Err(e) if e.starts_with("UNPLAYABLE:") => return Err(e),
                Err(_) => {}
            }
        }
        Err("VISIONOS devolvió URL rechazada (HTTP 403 pasado 1 MiB) tras rotar visitorData".into())
    }

    async fn extract_via_innertube_once(
        &self,
        video_id: &str,
        visitor_id: &str,
    ) -> Result<ExtractedFormats, String> {
        let vision_ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
        let body = json!({
            "context": {
                "client": {
                    "clientName": "VISIONOS",
                    "clientVersion": "1.02",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "userAgent": vision_ua,
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "hl": "en",
                    "timeZone": "UTC",
                    "utcOffsetMinutes": 0
                }
            },
            "videoId": video_id,
            "playbackContext": {
                "contentPlaybackContext": {
                    "html5Preference": "HTML5_PREF_WANTS"
                }
            },
            "contentCheckOk": true,
            "racyCheckOk": true
        });

        let mut req = self
            .client
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", vision_ua)
            .header("X-Youtube-Client-Name", "101")
            .header("X-Youtube-Client-Version", "1.02")
            .header("Origin", "https://www.youtube.com")
            .header("Cookie", "PREF=hl=en&tz=UTC; SOCS=CAI")
            .json(&body)
            .timeout(Duration::from_secs(5));
        if !visitor_id.is_empty() {
            req = req.header("X-Goog-Visitor-Id", visitor_id);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("VISIONOS request error: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("VISIONOS HTTP {}", resp.status()));
        }
        let data: Value = resp
            .json()
            .await
            .map_err(|e| format!("VISIONOS parse error: {e}"))?;

        let play_status = data
            .pointer("/playabilityStatus/status")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if play_status == "UNPLAYABLE" || play_status == "ERROR" {
            let reason = data
                .pointer("/playabilityStatus/reason")
                .and_then(|v| v.as_str())
                .unwrap_or("Video unavailable");
            return Err(format!("UNPLAYABLE: {reason}"));
        }

        if let Some(formats) = data
            .pointer("/streamingData/adaptiveFormats")
            .and_then(|v| v.as_array())
        {
            let mut best_aac: Option<(u64, ExtractedAudio)> = None;
            let mut best_opus: Option<(u64, ExtractedAudio)> = None;
            for f in formats {
                let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
                if !mime.starts_with("audio/") {
                    continue;
                }
                let is_aac_lc = mime.contains("mp4a.40.2");
                let is_opus = mime.contains("opus");
                if !is_aac_lc && !is_opus {
                    continue;
                }
                let Some(url) = f.get("url").and_then(|v| v.as_str()) else {
                    continue;
                };
                if url.contains(".m3u8") || url.contains("manifest.googlevideo.com") {
                    continue;
                }
                let bitrate = f.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
                if is_aac_lc && best_aac.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                    best_aac = Some((
                        bitrate,
                        ExtractedAudio {
                            url: url.to_string(),
                            mime_type: "audio/mp4".to_string(),
                            codec: "aac".to_string(),
                        },
                    ));
                } else if is_opus && best_opus.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                    best_opus = Some((
                        bitrate,
                        ExtractedAudio {
                            url: url.to_string(),
                            mime_type: "audio/webm".to_string(),
                            codec: "opus".to_string(),
                        },
                    ));
                }
            }
            let extracted = ExtractedFormats {
                aac: best_aac.map(|(_, a)| a),
                opus: best_opus.map(|(_, o)| o),
            };
            if extracted.has_any() {
                return Ok(extracted);
            }
        }
        let reason = data
            .pointer("/playabilityStatus/reason")
            .and_then(|v| v.as_str())
            .unwrap_or("sin formatos directos");
        Err(format!("VISIONOS ({play_status}): {reason}"))
    }

    /// Busca copias oficiales verificadas del MISMO artista y título cuando un video_id guardado dejó de estar disponible
    async fn find_rescue_candidates(&self, track: &Track, exclude_id: &str) -> Vec<Track> {
        let base_title = strip_edition_tags(&track.title);
        let primary_artist = clean_primary_artist(&track.artist);
        let q = format!("{} {}", base_title, primary_artist).trim().to_string();
        let (songs_res, ytm_res, web_res) = tokio::join!(
            self.search_music_raw(&q, Some(YTM_SONGS_PARAM)),
            self.search_music_raw(&q, None),
            self.search_youtube_web(&q)
        );

        let mut pool: Vec<Track> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        seen.insert(exclude_id.to_string());

        if let Ok((song_tracks, _, _)) = songs_res {
            for t in song_tracks {
                let vid = t.video_id.clone().unwrap_or_else(|| t.id.clone());
                if is_valid_yt_id(&vid) && seen.insert(vid) {
                    pool.push(t);
                }
            }
        }
        if let Ok((ytm_tracks, _, _)) = ytm_res {
            for t in ytm_tracks {
                let vid = t.video_id.clone().unwrap_or_else(|| t.id.clone());
                if is_valid_yt_id(&vid) && seen.insert(vid) {
                    pool.push(t);
                }
            }
        }
        if let Ok(web_tracks) = web_res {
            for t in web_tracks {
                let vid = t.video_id.clone().unwrap_or_else(|| t.id.clone());
                if is_valid_yt_id(&vid) && seen.insert(vid) {
                    pool.push(t);
                }
            }
        }

        let mut scored: Vec<(i32, Track)> = pool
            .into_iter()
            .enumerate()
            .filter_map(|(idx, cand)| {
                let s = score_candidate(&cand, &track.title, &track.artist, track.duration_seconds, idx);
                (s >= 80).then_some((s, cand))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().map(|(_, t)| t).collect()
    }

    async fn extract_via_ytdlp(&self, video_id: &str, prefer_opus: bool) -> Result<ExtractedAudio, String> {
        let bin = self
            .find_ytdlp_binary()
            .ok_or_else(|| "No se encontró yt-dlp".to_string())?;
        let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
        let fmt = if prefer_opus {
            "bestaudio[ext=webm][protocol=https]/bestaudio[ext=m4a][protocol=https]/bestaudio[protocol=https]/bestaudio"
        } else {
            "bestaudio[ext=m4a][protocol=https]/bestaudio[ext=webm][protocol=https]/bestaudio[protocol=https]/bestaudio"
        };

        let attempts: Vec<Vec<&str>> = vec![
            vec!["-g", "--force-ipv4", "-f", fmt, "--no-warnings", "--no-playlist", "--no-check-certificates", &watch_url],
            vec!["-g", "--extractor-args", "youtube:player_client=visionos,default,android", "-f", fmt, "--no-warnings", "--no-playlist", "--no-check-certificates", &watch_url],
        ];

        for args in attempts {
            let mut cmd = tokio::process::Command::new(&bin);
            cmd.args(&args);
            #[cfg(windows)]
            {
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(18), cmd.output()).await {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Some(first) = stdout.lines().next().map(|s| s.trim()) {
                        if first.starts_with("http") && !first.contains(".m3u8") {
                            let is_webm = first.contains("mime=audio%2Fwebm") || first.contains("mime=audio/webm");
                            return Ok(ExtractedAudio {
                                url: first.to_string(),
                                mime_type: if is_webm { "audio/webm".into() } else { "audio/mp4".into() },
                                codec: if is_webm { "opus".into() } else { "aac".into() },
                            });
                        }
                    }
                }
            }
        }
        Err(format!("yt-dlp no pudo extraer audio para {video_id}"))
    }

    async fn check_reachable(&self, url: &str, strict: bool) -> bool {
        if !url.starts_with("http") || url.contains(".m3u8") {
            return false;
        }
        let is_vision_or_ios = url.contains("c=VISIONOS") || url.contains("c=IOS");
        let ua = if is_vision_or_ios {
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
        } else {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36"
        };

        // Sondeo ultrarrápido de 1 KB sobre el inicio del stream (el proxy descarga el tema completo
        // en una sola conexión `bytes=0-` hacia su buffer progresivo en RAM, sin abrir rangos adicionales).
        let mut req = self
            .client
            .get(url)
            .header("Range", "bytes=0-1023")
            .header("User-Agent", ua)
            .timeout(Duration::from_secs(3));
        if !is_vision_or_ios {
            req = req
                .header("Origin", "https://www.youtube.com")
                .header("Referer", "https://www.youtube.com/");
        }
        match req.send().await {
            Ok(r) => matches!(r.status().as_u16(), 200 | 206),
            Err(_) => !strict,
        }
    }
}

fn is_valid_yt_id(s: &str) -> bool {
    s.len() == 11 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn hash_short(s: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    h.finalize().iter().take(8).map(|b| format!("{:02x}", b)).collect()
}

fn clean_primary_artist(artist: &str) -> String {
    let cleaned = artist.replace('\u{a0}', " ");
    let first = cleaned
        .split([',', '&', ';'])
        .next()
        .unwrap_or(&cleaned);
    let lower = first.to_lowercase();
    let trimmed = if let Some(idx) = lower.find(" feat") {
        &first[..idx]
    } else if let Some(idx) = lower.find(" ft.") {
        &first[..idx]
    } else {
        first
    };
    trimmed.trim().to_string()
}

fn pick_best_candidate_scored<'a>(
    candidates: &'a [Track],
    title: &str,
    artist: &str,
    target_dur: f64,
) -> Option<(i32, &'a Track)> {
    let mut best: Option<(i32, &Track)> = None;
    for (idx, cand) in candidates.iter().enumerate() {
        let s = score_candidate(cand, title, artist, target_dur, idx);
        if s > 0 && best.map(|(bs, _)| s > bs).unwrap_or(true) {
            best = Some((s, cand));
        }
    }
    best
}

fn norm_match_str(s: &str) -> String {
    s.replace('\u{a0}', " ")
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn contains_word_phrase(norm_haystack: &str, needle: &str) -> bool {
    if norm_haystack.is_empty() || needle.is_empty() {
        return false;
    }
    let padded = format!(" {norm_haystack} ");
    padded.contains(&format!(" {needle} "))
}

fn strip_leading_artist_prefix(ct_norm: &str, ta_norm: &str, primary_artist_norm: &str) -> String {
    for prefix in [ta_norm, primary_artist_norm] {
        if prefix.len() >= 2 {
            let p = format!("{prefix} ");
            if let Some(rest) = ct_norm.strip_prefix(&p) {
                let r = rest.trim();
                if !r.is_empty() {
                    return r.to_string();
                }
            }
        }
    }
    ct_norm.to_string()
}

fn has_non_ascii_chars(s: &str) -> bool {
    s.chars().any(|c| !c.is_ascii())
}

fn is_disallowed_derivative(
    cand_title_norm: &str,
    cand_artist_norm: &str,
    target_title_norm: &str,
    target_artist_norm: &str,
) -> bool {
    let target_combined = format!("{target_title_norm} {target_artist_norm}");
    let cand_nospace: String = cand_title_norm.chars().filter(|c| !c.is_whitespace()).collect();
    let target_nospace: String = target_combined.chars().filter(|c| !c.is_whitespace()).collect();

    // Detectar variantes con letras separadas por espacios (ej. "( s l o w e d + r e v e r b )")
    for compact_bad in [
        "slowed",
        "spedup",
        "speedup",
        "nightcore",
        "daycore",
        "basscover",
        "guitarcover",
        "drumcover",
        "pianocover",
        "vocalcover",
        "violincover",
        "ukulelecover",
        "acousticcover",
        "backingtrack",
        "minustrack",
        "karaoke",
        "bassboosted",
        "vocalmuted",
    ] {
        if cand_nospace.contains(compact_bad) && !target_nospace.contains(compact_bad) {
            return true;
        }
    }

    // Frases de contenido derivado / no original (rechazo estricto salvo que el título pedido lo solicite)
    for bad_phrase in [
        "bass cover",
        "guitar cover",
        "drum cover",
        "piano cover",
        "vocal cover",
        "violin cover",
        "ukulele cover",
        "acoustic cover",
        "band cover",
        "sped up",
        "speed up",
        "slowed down",
        "slowed reverb",
        "slowed n",
        "8d audio",
        "bass boosted",
        "pitch shifted",
        "1 hour",
        "10 hours",
        "10 hour",
        "backing track",
        "minus track",
        "vocal muted",
        "lead vocal muted",
        "no vocals",
        "how to play",
        "guitar tab",
        "bass tab",
        "drum tab",
        "animation meme",
        "fan music video",
        "fan video",
        "vocal coach",
        "live at",
        "live from",
        "live in",
        "en vivo",
        "first night of tour",
        "full set",
        "multicam",
        "blocked words remix",
    ] {
        if (contains_word_phrase(cand_title_norm, bad_phrase)
            || contains_word_phrase(cand_artist_norm, bad_phrase))
            && !contains_word_phrase(&target_combined, bad_phrase)
        {
            return true;
        }
    }

    // Palabras individuales con límite de palabra (así "Your Cover's Blown" o "Uncovered" NO se rechazan por error)
    for bad_word in [
        "cover",
        "covers",
        "tribute",
        "fingerstyle",
        "reaction",
        "reacts",
        "react",
        "reacciona",
        "reaccion",
        "review",
        "resena",
        "parody",
        "parodia",
        "karaoke",
        "tutorial",
        "lesson",
        "lessons",
        "playthrough",
        "bassline",
        "drumless",
        "bassless",
        "guitarless",
        "tabs",
        "chords",
        "nightcore",
        "daycore",
        "slowed",
        "reverb",
        "reverbed",
        "chipmunk",
        "doomer",
        "earrape",
        "pmv",
        "amv",
        "gmv",
        "podcast",
        "episode",
        "episodio",
        "instrumental",
        "acapella",
        "mashup",
        "ranked",
    ] {
        if (contains_word_phrase(cand_title_norm, bad_word)
            || contains_word_phrase(cand_artist_norm, bad_word))
            && !contains_word_phrase(&target_combined, bad_word)
        {
            return true;
        }
    }

    false
}

fn title_similarity_score(
    ct_base: &str,
    ct_no_artist: &str,
    tt_base: &str,
) -> Option<(i32, bool)> {
    if tt_base.is_empty() || ct_base.is_empty() {
        return None;
    }

    // 1. Coincidencia exacta del título base (con o sin prefijo de artista)
    if ct_base == tt_base || ct_no_artist == tt_base {
        return Some((175, true));
    }

    // 2. El título candidato contiene el título objetivo completo
    if tt_base.len() >= 4 && (contains_word_phrase(ct_base, tt_base) || ct_base.contains(tt_base)) {
        return Some((130, tt_base.len() >= 5));
    }

    // 3. El título objetivo contiene el título candidato (cubre títulos largos con subtítulo extra)
    if ct_base.len() >= 4
        && tt_base.contains(ct_base)
        && ct_base.chars().count() * 10 >= tt_base.chars().count() * 6
    {
        return Some((115, ct_base.len() >= 5));
    }

    // 4. Coincidencia por tokens significativos (evita aceptar canciones totalmente distintas del mismo artista!)
    let target_tokens: Vec<&str> = tt_base
        .split_whitespace()
        .filter(|w| w.chars().count() >= 2)
        .collect();

    if !target_tokens.is_empty() {
        let hits = target_tokens
            .iter()
            .filter(|w| contains_word_phrase(ct_base, w) || (w.chars().count() >= 4 && ct_base.contains(*w)))
            .count();
        let ratio = hits as f64 / target_tokens.len() as f64;

        if ratio >= 0.75 && hits >= 1 {
            return Some((95, hits >= 2 || tt_base.chars().count() >= 6));
        }
        if ratio >= 0.55 && hits >= 2 {
            return Some((55, false));
        }
    }

    // 5. Soporte para títulos CJK sin espacios (japonés / coreano / chino)
    if has_non_ascii_chars(tt_base) && has_non_ascii_chars(ct_base) {
        let t_chars: Vec<char> = tt_base.chars().filter(|c| !c.is_whitespace()).collect();
        if t_chars.len() >= 2 {
            let hits = t_chars.iter().filter(|&&ch| ct_base.contains(ch)).count();
            let ratio = hits as f64 / t_chars.len() as f64;
            if ratio >= 0.8 {
                return Some((120, true));
            }
        }
    }

    None
}

/// Valida si una entrada ya guardada en `resolved_yt_cache` sigue siendo coherente con la pista pedida.
/// Evita servir permanentemente errores viejos (covers, sped-up, videos en vivo o canciones equivocadas).
pub(crate) fn is_cached_match_sane(
    cached_title: &str,
    cached_artist: &str,
    target_title: &str,
    target_artist: &str,
) -> bool {
    if cached_title.trim().is_empty() || target_title.trim().is_empty() {
        return true;
    }
    let ct = norm_match_str(cached_title);
    let ca = norm_match_str(cached_artist);
    let tt = norm_match_str(target_title);
    let ta = norm_match_str(target_artist);

    if is_disallowed_derivative(&ct, &ca, &tt, &ta) {
        return false;
    }

    let ct_base = norm_match_str(&strip_edition_tags(cached_title));
    let tt_base = norm_match_str(&strip_edition_tags(target_title));
    let primary_ta = norm_match_str(&clean_primary_artist(target_artist));
    let ct_no_artist = strip_leading_artist_prefix(&ct_base, &ta, &primary_ta);

    // Si es un título con caracteres no latinos y la caché tiene un título romanizado de la misma pista, permitir solo si el artista coincide
    if title_similarity_score(&ct_base, &ct_no_artist, &tt_base).is_none() {
        let cross_script = has_non_ascii_chars(&tt_base) != has_non_ascii_chars(&ct_base);
        if cross_script && !primary_ta.is_empty() && (ca.contains(&primary_ta) || ct.contains(&primary_ta)) {
            return true;
        }
        return false;
    }

    true
}

pub(crate) fn score_candidate(cand: &Track, title: &str, artist: &str, target_dur: f64, rank: usize) -> i32 {
    let ct = norm_match_str(&cand.title);
    let ca = norm_match_str(&cand.artist);
    let tt = norm_match_str(title);
    let ta = norm_match_str(artist);
    let primary_ta = norm_match_str(&clean_primary_artist(artist));

    // 1. Descarte inmediato de covers, sped-up, slowed+reverb, karaoke, tutorials, podcasts y conciertos en vivo
    if is_disallowed_derivative(&ct, &ca, &tt, &ta) {
        return -1000;
    }

    // 2. Descarte inmediato por duración absurda (ej. compilaciones, podcasts o shorts)
    if target_dur > 0.0 && cand.duration_seconds > 0.0 {
        if cand.duration_seconds > 600.0 && target_dur < 360.0 {
            return -1000;
        }
        if cand.duration_seconds < 30.0 && target_dur > 60.0 {
            return -1000;
        }
        let diff = (cand.duration_seconds - target_dur).abs();
        if diff > 120.0 && (cand.duration_seconds > target_dur * 1.8 || cand.duration_seconds < target_dur * 0.45) {
            return -1000;
        }
    }

    // 3. Puerta obligatoria de coincidencia de título (tras quitar etiquetas de remaster/feat)
    let ct_base = norm_match_str(&strip_edition_tags(&cand.title));
    let tt_base = norm_match_str(&strip_edition_tags(title));
    let ct_no_artist = strip_leading_artist_prefix(&ct_base, &ta, &primary_ta);

    let Some((title_pts, strong_title)) = title_similarity_score(&ct_base, &ct_no_artist, &tt_base) else {
        // Jamás aceptar otra canción distinta del mismo artista (ej. "The Crowd" en vez de "Yellin' in My Ear")
        return -1000;
    };

    let mut score = title_pts;
    let is_official_song = cand.source.as_deref() == Some("YouTube Music");

    // Bonificación fuerte a pistas oficiales de YouTube Music ("Canción") frente a videos de usuarios
    if is_official_song {
        score += 110;
    } else {
        score -= 40;
    }

    // Empate fino: si ambos mencionan exactamente la misma edición/remasterización
    if !tt.is_empty() && ct == tt {
        score += 15;
    }

    // Penalizar variantes suaves (live / demo / remix / subtitulado) si no fueron pedidas
    let target_combined = format!("{tt} {ta}");
    for (soft_kw, penalty) in [
        ("live", 150),
        ("concert", 160),
        ("tour", 140),
        ("demo", 120),
        ("acoustic", 120),
        ("acustico", 120),
        ("unplugged", 120),
        ("remix", 130),
        ("subtitulado", 110),
        ("sub espanol", 110),
        ("eng sub", 110),
        ("english sub", 110),
        ("legendado", 110),
        ("traducao", 110),
        ("read pinned comment", 100),
    ] {
        if (contains_word_phrase(&ct, soft_kw) || contains_word_phrase(&ca, soft_kw))
            && !contains_word_phrase(&target_combined, soft_kw)
        {
            score -= penalty;
        }
    }

    let dur_close = target_dur > 0.0
        && cand.duration_seconds > 0.0
        && (cand.duration_seconds - target_dur).abs() <= 15.0;

    // 4. Coincidencia de artista (distinguiendo canal oficial vs mera mención en el título de un fan)
    if !ta.is_empty() {
        let tokens: Vec<&str> = ta
            .split_whitespace()
            .filter(|w| w.len() >= 2 && !["feat", "ft", "and", "the", "con", "with"].contains(w))
            .collect();

        let channel_exact = (!primary_ta.is_empty() && (ca == primary_ta || ca.contains(&primary_ta)))
            || ca == ta;
        let channel_token_hit = tokens
            .iter()
            .any(|tok| contains_word_phrase(&ca, tok) || (tok.len() >= 4 && ca.contains(tok)));
        let title_token_hit = tokens
            .iter()
            .any(|tok| contains_word_phrase(&ct, tok) || (tok.len() >= 4 && ct.contains(tok)));

        if channel_exact {
            score += 150;
        } else if channel_token_hit {
            score += 120;
        } else if title_token_hit {
            // Un video subido por un usuario random ("Accounts 128") que menciona el artista en el título
            // vale MUCHO menos que el canal oficial del artista.
            score += 45;
        } else if is_official_song
            && (ct_base == tt_base)
            && (has_non_ascii_chars(&ca) || has_non_ascii_chars(&tt_base))
            && (dur_close || target_dur <= 0.0)
        {
            // Artista japonés/coreano romanizado en Spotify (ej. "Mushi-P" vs "ムシぴ" en YTM oficial)
            score += 75;
        } else if strong_title && dur_close && rank <= 2 && tt_base.chars().count() >= 7 {
            // Re-subida indie con título exacto y duración casi idéntica (ej. Cartoon Wound 2:12 vs 2:15)
            score += 20;
        } else {
            score -= 180;
        }
    }

    // 5. Comparación de duración
    if target_dur > 0.0 && cand.duration_seconds > 0.0 {
        let diff = (cand.duration_seconds - target_dur).abs();
        if diff <= 5.0 {
            score += 60;
        } else if diff <= 12.0 {
            score += 35;
        } else if diff <= 25.0 {
            score += 15;
        } else if diff > 60.0 {
            score -= 80;
        }
    }

    score + (20i32 - (rank as i32 * 3)).max(0)
}

fn parse_duration_str(s: &str) -> f64 {
    let parts: Vec<f64> = s.trim().split(':').filter_map(|p| p.parse().ok()).collect();
    match parts.as_slice() {
        [m, sec] => m * 60.0 + sec,
        [h, m, sec] => h * 3600.0 + m * 60.0 + sec,
        _ => 0.0,
    }
}

fn extract_runs_joined(val: &Value) -> String {
    val.pointer("/text/runs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
        })
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn split_bullet_segments(runs: &[Value]) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    for r in runs {
        if let Some(txt) = r.get("text").and_then(|t| t.as_str()) {
            if txt.contains('•') || txt.contains('·') {
                for (i, part) in txt.split(['•', '·']).enumerate() {
                    if i > 0 {
                        let seg = current.trim().to_string();
                        if !seg.is_empty() {
                            segments.push(seg);
                        }
                        current.clear();
                    }
                    current.push_str(part);
                }
            } else {
                current.push_str(txt);
            }
        }
    }
    let last = current.trim().to_string();
    if !last.is_empty() {
        segments.push(last);
    }
    segments
}

fn is_views_or_plays_segment(s: &str) -> bool {
    let low = s.to_lowercase();
    low.contains("visualizacion")
        || low.contains("views")
        || low.contains("reproduccion")
        || low.contains("plays")
        || low.contains("suscriptor")
        || low.contains("subscriber")
        || low.contains("mensual")
}

fn is_duration_segment(s: &str) -> bool {
    s.contains(':') && s.chars().all(|c| c.is_ascii_digit() || c == ':')
}

fn collect_ytm_items(
    node: &Value,
    tracks: &mut Vec<Track>,
    artists: &mut Vec<ArtistSummary>,
    albums: &mut Vec<AlbumSummary>,
    is_songs_filter: bool,
) {
    match node {
        Value::Object(map) => {
            // 1) Tarjeta Principal de YouTube Music (Top Result: canción #1 o artista oficial #1)
            if let Some(card) = map.get("musicCardShelfRenderer") {
                let title: String = card
                    .pointer("/title/runs")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                            .collect::<String>()
                    })
                    .unwrap_or_default()
                    .trim()
                    .to_string();

                let sub_parts: Vec<String> = card
                    .pointer("/subtitle/runs")
                    .and_then(|v| v.as_array())
                    .map(|arr| split_bullet_segments(arr))
                    .unwrap_or_default();

                let thumb = card
                    .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.last())
                    .and_then(|t| t.get("url"))
                    .and_then(|u| u.as_str())
                    .map(upscale_ytm_thumb);

                let vid = card
                    .pointer("/title/runs/0/navigationEndpoint/watchEndpoint/videoId")
                    .or_else(|| card.pointer("/onTap/watchEndpoint/videoId"))
                    .or_else(|| card.pointer("/buttons/0/buttonRenderer/command/watchEndpoint/videoId"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let bid = card
                    .pointer("/title/runs/0/navigationEndpoint/browseEndpoint/browseId")
                    .or_else(|| card.pointer("/onTap/browseEndpoint/browseId"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let is_episode = sub_parts.iter().any(|p| {
                    let l = p.to_lowercase();
                    l == "episodio" || l == "episode" || l == "podcast"
                });
                let is_video_card = !is_songs_filter
                    && sub_parts.iter().any(|p| {
                        let l = p.to_lowercase();
                        l == "vídeo" || l == "video" || is_views_or_plays_segment(p)
                    });

                if let Some(vid) = vid {
                    if !is_episode && is_valid_yt_id(&vid) && !title.is_empty() {
                        let mut artist = String::from("YouTube Music");
                        let mut dur = 0.0;
                        for piece in &sub_parts {
                            if is_duration_segment(piece) {
                                dur = parse_duration_str(piece);
                            } else if !["Canción", "Song", "Video", "Vídeo", "Episodio", "Episode", "Podcast"].contains(&piece.as_str())
                                && !is_views_or_plays_segment(piece)
                                && artist == "YouTube Music"
                            {
                                artist = piece.clone();
                            }
                        }
                        let source_label = if is_video_card {
                            "YouTube Video"
                        } else {
                            "YouTube Music"
                        };
                        tracks.insert(
                            0,
                            Track {
                                id: vid.clone(),
                                title: title.clone(),
                                artist,
                                album: "YouTube Music".into(),
                                duration_seconds: dur,
                                cover: thumb.clone(),
                                file_path: None,
                                folder_id: None,
                                is_online: true,
                                is_spotify: false,
                                is_download: false,
                                video_id: Some(vid),
                                source: Some(source_label.into()),
                                format: Some("STREAM".into()),
                                play_count: 0,
                                added_at: None,
                            },
                        );
                    }
                } else if let Some(bid) = bid {
                    if bid.starts_with("UC") && !title.is_empty() {
                        let subs = sub_parts
                            .iter()
                            .find(|s| s.to_lowercase().contains("suscriptor") || s.to_lowercase().contains("mensual") || s.to_lowercase().contains("sub"))
                            .cloned();
                        artists.insert(
                            0,
                            ArtistSummary {
                                name: title,
                                browse_id: Some(bid),
                                thumbnail: thumb,
                                subscribers: subs,
                                is_online: true,
                                track_count: 0,
                            },
                        );
                    }
                }
            }

            if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                let video_id = item
                    .pointer("/playlistItemData/videoId")
                    .or_else(|| item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let browse_id = item
                    .pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let thumb = item
                    .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.last())
                    .and_then(|t| t.get("url"))
                    .and_then(|u| u.as_str())
                    .map(upscale_ytm_thumb);

                let cols = item
                    .get("flexColumns")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();

                let title = cols
                    .first()
                    .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
                    .map(extract_runs_joined)
                    .unwrap_or_default();

                let col1_segments: Vec<String> = cols
                    .get(1)
                    .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
                    .and_then(|v| v.as_array())
                    .map(|arr| split_bullet_segments(arr))
                    .unwrap_or_default();

                if let Some(vid) = video_id {
                    let is_episode = col1_segments.iter().any(|p| {
                        let l = p.to_lowercase();
                        l == "episodio" || l == "episode" || l == "podcast"
                    });
                    let is_video_item = !is_songs_filter
                        && col1_segments.iter().any(|p| {
                            let l = p.to_lowercase();
                            l == "vídeo" || l == "video" || is_views_or_plays_segment(p)
                        });

                    if !is_episode && is_valid_yt_id(&vid) && !title.is_empty() {
                        let mut artist = String::from("YouTube Music");
                        let mut album = String::from("YouTube Music");
                        let mut dur = 0.0;
                        for piece in &col1_segments {
                            if is_duration_segment(piece) {
                                dur = parse_duration_str(piece);
                            } else if !["Canción", "Song", "Video", "Vídeo", "Episodio", "Episode", "Podcast"].contains(&piece.as_str())
                                && !is_views_or_plays_segment(piece)
                            {
                                if artist == "YouTube Music" {
                                    artist = piece.clone();
                                } else if album == "YouTube Music" {
                                    album = piece.clone();
                                }
                            }
                        }
                        let source_label = if is_video_item {
                            "YouTube Video"
                        } else {
                            "YouTube Music"
                        };
                        tracks.push(Track {
                            id: vid.clone(),
                            title,
                            artist,
                            album,
                            duration_seconds: dur,
                            cover: thumb,
                            file_path: None,
                            folder_id: None,
                            is_online: true,
                            is_spotify: false,
                            is_download: false,
                            video_id: Some(vid),
                            source: Some(source_label.into()),
                            format: Some("STREAM".into()),
                            play_count: 0,
                            added_at: None,
                        });
                    }
                } else if let Some(bid) = browse_id {
                    if bid.starts_with("UC") && !title.is_empty() {
                        artists.push(ArtistSummary {
                            name: title,
                            browse_id: Some(bid),
                            thumbnail: thumb,
                            subscribers: col1_segments.last().cloned(),
                            is_online: true,
                            track_count: 0,
                        });
                    } else if bid.starts_with("MPREb") && !title.is_empty() {
                        albums.push(AlbumSummary {
                            id: bid,
                            title,
                            artist: col1_segments.get(1).or(col1_segments.first()).cloned().unwrap_or_default(),
                            year: col1_segments.last().cloned(),
                            cover: thumb,
                            is_online: true,
                            track_count: 0,
                        });
                    }
                }
            }
            for v in map.values() {
                collect_ytm_items(v, tracks, artists, albums, is_songs_filter);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_ytm_items(v, tracks, artists, albums, is_songs_filter);
            }
        }
        _ => {}
    }
}

fn collect_yt_web_videos(node: &Value, out: &mut Vec<Track>) {
    match node {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                let vid = vr.get("videoId").and_then(|v| v.as_str()).unwrap_or("");
                let title: String = vr
                    .pointer("/title/runs")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                            .collect::<String>()
                    })
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let author = vr
                    .pointer("/ownerText/runs/0/text")
                    .or_else(|| vr.pointer("/longBylineText/runs/0/text"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("YouTube")
                    .to_string();
                let dur_str = vr
                    .pointer("/lengthText/simpleText")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let thumb = vr
                    .pointer("/thumbnail/thumbnails")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.last())
                    .and_then(|t| t.get("url"))
                    .and_then(|u| u.as_str())
                    .map(|s| s.to_string());
                if is_valid_yt_id(vid) && !title.is_empty() {
                    out.push(Track {
                        id: vid.to_string(),
                        title,
                        artist: author,
                        album: "YouTube".into(),
                        duration_seconds: parse_duration_str(dur_str),
                        cover: thumb,
                        file_path: None,
                        folder_id: None,
                        is_online: true,
                        is_spotify: false,
                        is_download: false,
                        video_id: Some(vid.to_string()),
                        source: Some("YouTube".into()),
                        format: Some("STREAM".into()),
                        play_count: 0,
                        added_at: None,
                    });
                }
            }
            for v in map.values() {
                collect_yt_web_videos(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_yt_web_videos(v, out);
            }
        }
        _ => {}
    }
}

fn is_non_square_google_thumb(url_low: &str) -> bool {
    if !url_low.contains("googleusercontent.com") && !url_low.contains("ggpht.com") {
        return false;
    }
    if let Some(eq_idx) = url_low.rfind('=') {
        let suffix = &url_low[eq_idx + 1..];
        if let Some(rest) = suffix.strip_prefix('w') {
            if let Some(dash_h) = rest.find("-h") {
                let w_part = &rest[..dash_h];
                let after_h = &rest[dash_h + 2..];
                let h_len = after_h.chars().take_while(|c| c.is_ascii_digit()).count();
                let h_part = &after_h[..h_len];
                if !w_part.is_empty()
                    && !h_part.is_empty()
                    && w_part.chars().all(|c| c.is_ascii_digit())
                    && w_part != h_part
                {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn is_youtube_video_thumb(cover: Option<&str>) -> bool {
    let Some(u) = cover else {
        return true;
    };
    let low = u.trim().to_lowercase();
    low.is_empty()
        || low.contains("ytimg.com")
        || low.contains("img.youtube.com")
        || is_non_square_google_thumb(&low)
}

fn upscale_ytm_thumb(url: &str) -> String {
    if !url.contains("googleusercontent.com") {
        return url.to_string();
    }
    if let Some(eq_idx) = url.rfind('=') {
        let suffix = &url[eq_idx + 1..];
        if suffix.starts_with('w') {
            if let Some(dash_h) = suffix.find("-h") {
                let w_part = &suffix[1..dash_h];
                let after_h = &suffix[dash_h + 2..];
                let h_len = after_h.chars().take_while(|c| c.is_ascii_digit()).count();
                let h_part = &after_h[..h_len];
                if !w_part.is_empty()
                    && w_part.chars().all(|c| c.is_ascii_digit())
                    && w_part == h_part
                {
                    let rest = &after_h[h_len..];
                    return format!("{}=w544-h544{rest}", &url[..eq_idx]);
                }
            }
        }
    }
    url.replace("w60-h60", "w544-h544")
        .replace("w120-h120", "w544-h544")
        .replace("w226-h226", "w544-h544")
}

/// Detecta cadenas visualmente vacías compuestas solo por espacios o rellenos Unicode invisibles (ej. U+3164, U+2800, ZWSP).
pub(crate) fn is_visually_blank(s: &str) -> bool {
    !s.chars().any(|c| {
        !c.is_whitespace()
            && !c.is_control()
            && !matches!(
                c as u32,
                0x00AD
                    | 0x034F
                    | 0x061C
                    | 0x115F
                    | 0x1160
                    | 0x17B4
                    | 0x17B5
                    | 0x180E
                    | 0x200B..=0x200F
                    | 0x202A..=0x202E
                    | 0x2060..=0x206F
                    | 0x2800
                    | 0x3164
                    | 0xFEFF
                    | 0xFFA0
            )
    })
}

/// Comprueba si un texto candidato guarda relación real con la consulta de búsqueda (SH-04).
/// Evita que consultas inexistentes (ej. `zzqnoexiste_9f8k4_!!`) muestren recomendaciones ajenas,
/// conservando búsquedas Unicode, signos legítimos y errores leves de tipeo.
#[allow(dead_code)]
pub(crate) fn text_matches_search_query(candidate: &str, query: &str) -> bool {
    let q_trim = query.trim();
    if q_trim.is_empty() {
        return false;
    }
    if candidate.to_lowercase().contains(&q_trim.to_lowercase()) {
        return true;
    }
    let q_norm = norm_match_str(q_trim);
    let c_norm = norm_match_str(candidate);
    if q_norm.is_empty() {
        // Consulta puramente de símbolos (ej. `%`, `_`, `!!!`): exigir coincidencia literal
        return candidate.to_lowercase().contains(&q_trim.to_lowercase());
    }
    if c_norm.is_empty() {
        return false;
    }
    if c_norm.contains(&q_norm) || (c_norm.chars().count() >= 3 && q_norm.contains(&c_norm)) {
        return true;
    }
    let q_tokens: Vec<&str> = q_norm
        .split_whitespace()
        .filter(|w| w.chars().count() >= 2)
        .collect();
    let c_words: Vec<&str> = c_norm.split_whitespace().collect();
    if q_tokens.is_empty() {
        return c_norm.contains(&q_norm);
    }
    let mut hits = 0usize;
    for qt in &q_tokens {
        let qt_len = qt.chars().count();
        let matched = c_words.iter().any(|w| {
            let w_len = w.chars().count();
            *w == *qt
                || (qt_len >= 3 && (w.starts_with(qt) || (w_len >= 3 && qt.starts_with(w))))
                || (qt_len >= 4 && w.contains(qt))
                || (qt_len >= 4 && w_len >= 4 && edit_distance_le_one(qt, w))
        });
        if matched {
            hits += 1;
        }
    }
    if q_tokens.len() == 1 {
        hits >= 1
    } else {
        hits >= 1 && (hits * 3 >= q_tokens.len() || hits >= 2)
    }
}

#[allow(dead_code)]
fn edit_distance_le_one(a: &str, b: &str) -> bool {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (la, lb) = (ac.len(), bc.len());
    if la.abs_diff(lb) > 1 {
        return false;
    }
    let (mut i, mut j, mut diffs) = (0usize, 0usize, 0usize);
    while i < la && j < lb {
        if ac[i] == bc[j] {
            i += 1;
            j += 1;
        } else {
            diffs += 1;
            if diffs > 1 {
                return false;
            }
            if la > lb {
                i += 1;
            } else if lb > la {
                j += 1;
            } else {
                i += 1;
                j += 1;
            }
        }
    }
    diffs + (la - i) + (lb - j) <= 1
}

#[allow(dead_code)]
pub(crate) fn track_matches_search_query(track: &Track, query: &str) -> bool {
    let combined = format!("{} {} {}", track.title, track.artist, track.album);
    text_matches_search_query(&combined, query)
}

fn score_search_display_rank(track: &Track, query: &str, orig_idx: usize, is_promoted: bool) -> i32 {
    let mut score: i32 = 0;
    if is_promoted {
        score += 420;
    }

    let is_official_song = track.source.as_deref() == Some("YouTube Music")
        && !is_youtube_video_thumb(track.cover.as_deref());
    if is_official_song {
        score += 95;
    } else if is_youtube_video_thumb(track.cover.as_deref()) {
        score -= 75;
    }

    let q_norm = norm_match_str(query);
    let t_norm = norm_match_str(&track.title);
    let a_norm = norm_match_str(&track.artist);
    let combined = format!("{t_norm} {a_norm}");
    let combined_words: Vec<&str> = combined.split_whitespace().collect();

    if !q_norm.is_empty() {
        if t_norm == q_norm || a_norm == q_norm {
            score += 220;
        } else if contains_word_phrase(&combined, &q_norm) {
            score += 140;
        }
        let q_tokens: Vec<&str> = q_norm
            .split_whitespace()
            .filter(|w| w.chars().count() >= 2)
            .collect();
        if !q_tokens.is_empty() {
            let mut exact_hits = 0i32;
            let mut fuzzy_hits = 0i32;
            for qt in &q_tokens {
                if combined_words.iter().any(|w| w == qt) {
                    exact_hits += 1;
                } else if qt.chars().count() >= 3
                    && combined_words.iter().any(|w| {
                        w.starts_with(qt) || (w.chars().count() >= 2 && qt.starts_with(w))
                    })
                {
                    fuzzy_hits += 1;
                }
            }
            let total_hits = exact_hits + fuzzy_hits;
            score += exact_hits * 42 + fuzzy_hits * 24;
            if total_hits as usize * 2 >= q_tokens.len() && total_hits >= 2 {
                score += 65;
            }
        }
    }

    score + (28i32 - (orig_idx as i32 * 2)).max(0)
}

fn build_cover_lookup_terms(clean_title: &str, clean_artist: &str, generic_artist: bool) -> (String, String, String) {
    let ta_norm = norm_match_str(clean_artist);
    let raw_tt = norm_match_str(&strip_edition_tags(clean_title));
    let tt_base = if !generic_artist && !ta_norm.is_empty() {
        strip_leading_artist_prefix(&raw_tt, &ta_norm, &ta_norm)
    } else {
        raw_tt
    };
    let query = if generic_artist || (!ta_norm.is_empty() && norm_match_str(clean_title).contains(&ta_norm)) {
        clean_title.to_string()
    } else {
        format!("{clean_title} {clean_artist}")
    };
    (query, tt_base, ta_norm)
}

async fn lookup_official_cover_art(
    client: &Client,
    title: &str,
    artist: &str,
) -> Option<(String, Option<String>)> {
    let clean_title = title.trim();
    if clean_title.is_empty() {
        return None;
    }
    let clean_artist = artist.trim();
    let generic_artist = clean_artist.is_empty()
        || clean_artist.eq_ignore_ascii_case("youtube music")
        || clean_artist.eq_ignore_ascii_case("youtube");
    let (query, tt_base, ta_norm) = build_cover_lookup_terms(clean_title, clean_artist, generic_artist);

    // 1) Deezer oficial (500x500 cuadrado idéntico a Spotify/distribuidoras oficiales)
    let dz_url = format!(
        "https://api.deezer.com/search?q={}&limit=4",
        urlencoding::encode(&query)
    );
    if let Ok(resp) = client
        .get(&dz_url)
        .header("User-Agent", "Mozilla/5.0 SolarHaze")
        .timeout(Duration::from_millis(2600))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
                    for item in arr {
                        let it_title = item.get("title").and_then(|s| s.as_str()).unwrap_or("");
                        let it_artist = item
                            .pointer("/artist/name")
                            .and_then(|s| s.as_str())
                            .unwrap_or("");
                        let ct_base = norm_match_str(&strip_edition_tags(it_title));
                        let ca_norm = norm_match_str(it_artist);
                        let title_ok = title_similarity_score(&ct_base, &ct_base, &tt_base)
                            .map(|(pts, _)| pts >= 90)
                            .unwrap_or(false);
                        let artist_ok = generic_artist
                            || ta_norm.is_empty()
                            || ca_norm == ta_norm
                            || ca_norm.contains(&ta_norm)
                            || ta_norm.contains(&ca_norm);
                        if title_ok && artist_ok {
                            let cov = item
                                .pointer("/album/cover_big")
                                .or_else(|| item.pointer("/album/cover_xl"))
                                .or_else(|| item.pointer("/album/cover_medium"))
                                .and_then(|s| s.as_str())
                                .filter(|s| s.starts_with("http"))
                                .map(|s| s.to_string());
                            let alb = item
                                .pointer("/album/title")
                                .and_then(|s| s.as_str())
                                .filter(|s| !s.trim().is_empty())
                                .map(|s| s.trim().to_string());
                            if let Some(c) = cov {
                                return Some((c, alb));
                            }
                        }
                    }
                }
            }
        }
    }

    // 2) Respaldo iTunes / Apple Music (600x600 cuadrado oficial)
    let it_url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=4",
        urlencoding::encode(&query)
    );
    if let Ok(resp) = client
        .get(&it_url)
        .header("User-Agent", "Mozilla/5.0 SolarHaze")
        .timeout(Duration::from_millis(2600))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if let Some(arr) = v.get("results").and_then(|d| d.as_array()) {
                    for item in arr {
                        let it_title = item.get("trackName").and_then(|s| s.as_str()).unwrap_or("");
                        let it_artist = item.get("artistName").and_then(|s| s.as_str()).unwrap_or("");
                        let ct_base = norm_match_str(&strip_edition_tags(it_title));
                        let ca_norm = norm_match_str(it_artist);
                        let title_ok = title_similarity_score(&ct_base, &ct_base, &tt_base)
                            .map(|(pts, _)| pts >= 90)
                            .unwrap_or(false);
                        let artist_ok = generic_artist
                            || ta_norm.is_empty()
                            || ca_norm == ta_norm
                            || ca_norm.contains(&ta_norm)
                            || ta_norm.contains(&ca_norm);
                        if title_ok && artist_ok {
                            if let Some(raw_art) = item.get("artworkUrl100").and_then(|s| s.as_str()) {
                                if raw_art.starts_with("http") {
                                    let hi = raw_art.replace("100x100bb", "600x600bb");
                                    let alb = item
                                        .get("collectionName")
                                        .and_then(|s| s.as_str())
                                        .filter(|s| !s.trim().is_empty())
                                        .map(|s| s.trim().to_string());
                                    return Some((hi, alb));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    fn mk_track(id: &str, title: &str, artist: &str, source: &str, cover: Option<&str>) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: source.into(),
            duration_seconds: 240.0,
            cover: cover.map(|s| s.to_string()),
            file_path: None,
            folder_id: None,
            is_online: true,
            is_spotify: false,
            is_download: false,
            video_id: Some(id.into()),
            source: Some(source.into()),
            format: Some("STREAM".into()),
            play_count: 0,
            added_at: None,
        }
    }

    #[test]
    fn test_codec_preference_and_format_picking() {
        assert!(should_prefer_opus(Some("opus")));
        assert!(should_prefer_opus(Some("webm")));
        assert!(!should_prefer_opus(Some("aac")));
        assert!(!should_prefer_opus(Some("m4a")));

        let both = ExtractedFormats {
            aac: Some(ExtractedAudio {
                url: "https://example.com/aac".into(),
                mime_type: "audio/mp4".into(),
                codec: "aac".into(),
            }),
            opus: Some(ExtractedAudio {
                url: "https://example.com/opus".into(),
                mime_type: "audio/webm".into(),
                codec: "opus".into(),
            }),
        };

        let (p_linux, fb_linux) = both.pick(true).expect("opus pick");
        assert_eq!(p_linux.codec, "opus");
        assert_eq!(fb_linux.unwrap().codec, "aac");

        let (p_win, fb_win) = both.pick(false).expect("aac pick");
        assert_eq!(p_win.codec, "aac");
        assert_eq!(fb_win.unwrap().codec, "opus");

        let only_opus = ExtractedFormats {
            aac: None,
            opus: both.opus.clone(),
        };
        let (p_only, fb_only) = only_opus.pick(false).expect("fallback to opus");
        assert_eq!(p_only.codec, "opus");
        assert!(fb_only.is_none());
    }

    #[test]
    fn test_youtube_thumb_detection_and_upscale() {
        assert!(is_youtube_video_thumb(None));
        assert!(is_youtube_video_thumb(Some("")));
        assert!(is_youtube_video_thumb(Some(
            "https://i.ytimg.com/vi/bVFYuCNgM2w/hqdefault.jpg"
        )));
        assert!(is_youtube_video_thumb(Some(
            "https://img.youtube.com/vi/abc12345678/0.jpg"
        )));
        assert!(is_youtube_video_thumb(Some(
            "https://lh3.googleusercontent.com/video_frame=w226-h127-l90-rj"
        )));
        assert!(!is_youtube_video_thumb(Some(
            "https://yt3.googleusercontent.com/abc=w544-h544-l90-rj"
        )));

        let (q_dedup, tt_stripped, _) = build_cover_lookup_terms(
            "TV Girl - Louise (Official Music Video)",
            "TV Girl",
            false,
        );
        assert_eq!(q_dedup, "TV Girl - Louise (Official Music Video)");
        assert_eq!(tt_stripped, "louise");
        assert!(!is_youtube_video_thumb(Some(
            "https://i.scdn.co/image/ab67616d0000b273c3c94872e83c02b3617e2725"
        )));
        assert!(!is_youtube_video_thumb(Some(
            "https://cdn-images.dzcdn.net/images/cover/ae8f/500x500.jpg"
        )));

        assert_eq!(
            upscale_ytm_thumb("https://yt3.googleusercontent.com/xyz=w120-h120-l90-rj"),
            "https://yt3.googleusercontent.com/xyz=w544-h544-l90-rj"
        );
        assert_eq!(
            upscale_ytm_thumb("https://lh3.googleusercontent.com/xyz=w48-h48-p-l90-rj"),
            "https://lh3.googleusercontent.com/xyz=w544-h544-p-l90-rj"
        );
        assert_eq!(
            upscale_ytm_thumb("https://i.ytimg.com/vi/bVFYuCNgM2w/hqdefault.jpg"),
            "https://i.ytimg.com/vi/bVFYuCNgM2w/hqdefault.jpg"
        );
    }

    #[test]
    fn test_search_ranking_promotes_official_album_over_yt_video() {
        let query = "Hold me baby kiss kis kiss do do dos";
        let official = mk_track(
            "gGZ_zZsije8",
            "Hold me baby,kiss！kiss！kiss！",
            "THE DO DO DO's",
            "YouTube Music",
            Some("https://yt3.googleusercontent.com/mJJk=w544-h544-l90-rj"),
        );
        let yt_video = mk_track(
            "bVFYuCNgM2w",
            "Hold me baby,kiss!kiss!kiss!",
            "THE DO DO DO's",
            "YouTube Video",
            Some("https://i.ytimg.com/vi/bVFYuCNgM2w/hqdefault.jpg"),
        );
        let kiss_noise = mk_track(
            "12fJAnaif34",
            "I Was Made For Lovin' You",
            "Kiss",
            "YouTube Music",
            Some("https://yt3.googleusercontent.com/Obg=w544-h544-l90-rj"),
        );

        let s_official = score_search_display_rank(&official, query, 5, false);
        let s_video = score_search_display_rank(&yt_video, query, 0, false);
        let s_kiss = score_search_display_rank(&kiss_noise, query, 0, false);
        assert!(
            s_official > s_video,
            "Official Art Track ({s_official}) must outrank YouTube Video ({s_video})"
        );
        assert!(
            s_official > s_kiss,
            "Exact match ({s_official}) must outrank partial Kiss noise ({s_kiss})"
        );
    }

    #[test]
    fn test_search_relevance_gate_and_invisible_unicode_filter() {
        // SH-04: caracteres de relleno invisibles como U+3164 y U+2800 deben detectarse como visualmente vacíos
        assert!(is_visually_blank("\u{3164}\u{3164}"));
        assert!(is_visually_blank("  \u{200B}\u{2800} "));
        assert!(!is_visually_blank("夜明け"));
        assert!(!is_visually_blank("Um, Jennifer?"));

        let bogus_q = "zzqnoexiste_9f8k4_!!";
        let lambada = mk_track("x1", "Lambada", "Kaoma", "YouTube Music", None);
        let acdc = mk_track("x2", "Rock N Roll Train", "AC/DC", "YouTube Music", None);
        let tupac = mk_track("x3", "California Love", "2Pac", "YouTube Music", None);
        assert!(!track_matches_search_query(&lambada, bogus_q));
        assert!(!track_matches_search_query(&acdc, bogus_q));
        assert!(!track_matches_search_query(&tupac, bogus_q));

        // Búsquedas legítimas (con typo, signos, japonés) deben pasar
        let dodo = mk_track("gGZ_zZsije8", "Hold me baby,kiss!kiss!kiss!", "THE DO DO DO's", "YouTube Music", None);
        assert!(track_matches_search_query(&dodo, "Hold me baby kiss kis kiss do do dos"));
        assert!(text_matches_search_query("Um, Jennifer?", "Um Jennifer?"));
        let yoake = mk_track("y1", "夜明け (Yoake)", "Mei Semones", "YouTube Music", None);
        assert!(track_matches_search_query(&yoake, "夜明け"));
        assert!(track_matches_search_query(&yoake, "Yoake"));
    }
}
