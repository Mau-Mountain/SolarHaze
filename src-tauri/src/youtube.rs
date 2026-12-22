use crate::db::{canonical_track_key, normalize_key, strip_edition_tags, Database};
use crate::models::{AlbumSummary, ArtistSummary, StreamResolution, Track};
use crate::stream_proxy::ProxyState;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

const YTM_SONGS_PARAM: &str = "EgWKAQIIAWoMEAMQBBAJEAoQBRAV";
const YTM_ARTISTS_PARAM: &str = "EgWKAQIgAWoMEAMQBBAJEAoQBRAV";
const STREAM_CACHE_TTL: Duration = Duration::from_secs(25 * 60);
const RAM_RECHECK_AFTER: Duration = Duration::from_secs(15 * 60);
const VISITOR_TTL: Duration = Duration::from_secs(12 * 60);
const MAX_CACHE_ENTRIES: usize = 64;

#[derive(Clone)]
struct CachedStream {
    raw_url: String,
    video_id: String,
    title: String,
    artist: String,
    source: String,
    method: String,
    inserted_at: Instant,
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

        let data: Value = res.json().await.map_err(|e| e.to_string())?;
        let mut tracks = Vec::new();
        let mut artists = Vec::new();
        let mut albums = Vec::new();
        let is_songs_filter = params == Some(YTM_SONGS_PARAM);
        collect_ytm_items(&data, &mut tracks, &mut artists, &mut albums, is_songs_filter);
        Ok((tracks, artists, albums))
    }

    /// Búsqueda híbrida completa en YouTube Music (General + Canciones + Artistas oficiales en paralelo)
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

        let (all_tracks, all_artists, all_albums) = all_res.unwrap_or_default();
        let (song_tracks, _, _) = songs_res.unwrap_or_default();
        let (_, official_artists, _) = artists_res.unwrap_or_default();

        // Combinar canciones: Top Card primero (all_tracks[0] si existe), luego Songs filtradas (mejores metadatos), luego resto
        let mut tracks = Vec::new();
        let mut seen_t = std::collections::HashSet::new();
        if let Some(first) = all_tracks.first() {
            if seen_t.insert(first.id.clone()) {
                tracks.push(first.clone());
            }
        }
        for t in song_tracks.into_iter().chain(all_tracks.into_iter()) {
            if seen_t.insert(t.id.clone()) {
                tracks.push(t);
            }
        }

        // Combinar artistas: priorizar Artistas Oficiales + Top Card y ordenar por coincidencia real con la consulta
        let q_low = trimmed.to_lowercase();
        let mut artists = Vec::new();
        let mut seen_a = std::collections::HashSet::new();
        for a in official_artists.into_iter().chain(all_artists.into_iter()) {
            let key = a.name.to_lowercase().trim().to_string();
            if !key.is_empty() && seen_a.insert(key) {
                artists.push(a);
            }
        }
        artists.sort_by_key(|a| {
            let n = a.name.to_lowercase();
            if n == q_low {
                0
            } else if n.contains(&q_low) || q_low.contains(&n) {
                1
            } else {
                2
            }
        });

        let mut albums = Vec::new();
        let mut seen_al = std::collections::HashSet::new();
        for al in all_albums {
            if seen_al.insert(al.id.clone()) {
                albums.push(al);
            }
        }

        tracks.truncate(24);
        artists.truncate(10);
        albums.truncate(12);
        Ok((tracks, artists, albums))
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
    /// 4) Vía rápida Innertube VISIONOS en Rust (~90-180 ms) con auto-rotación de visitorData
    /// 5) Respaldo automático `yt-dlp.exe` verificado + Auto-rescate si el ID murió
    pub async fn resolve_stream(
        &self,
        db: &Database,
        proxy: &ProxyState,
        proxy_port: u16,
        track: &Track,
        force_fresh: bool,
    ) -> Result<StreamResolution, String> {
        self.resolve_stream_inner(db, proxy, proxy_port, track, force_fresh, true)
            .await
    }

    /// Pre-calentamiento ligero en segundo plano: SOLO usa vía rápida Rust (~100 ms),
    /// deduplica solicitudes en vuelo y NUNCA lanza yt-dlp.exe en segundo plano.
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
            .resolve_stream_inner(db, proxy, proxy_port, track, false, false)
            .await;
        if let Ok(mut inflight) = self.in_flight_prefetch.lock() {
            inflight.remove(&cache_key);
        }
    }

    async fn resolve_stream_inner(
        &self,
        db: &Database,
        proxy: &ProxyState,
        proxy_port: u16,
        track: &Track,
        force_fresh: bool,
        allow_slow_fallback: bool,
    ) -> Result<StreamResolution, String> {
        let t0 = Instant::now();

        // 1. Archivo local directo o descarga offline previa (0 ms!)
        if let Some(fp) = &track.file_path {
            if !track.is_online && std::path::Path::new(fp).exists() {
                return Ok(StreamResolution {
                    audio_url: ProxyState::local_file_url(proxy_port, fp),
                    raw_url: None,
                    video_id: track.video_id.clone(),
                    youtube_url: None,
                    music_url: None,
                    resolved_title: Some(track.title.clone()),
                    resolved_artist: Some(track.artist.clone()),
                    source_label: "Biblioteca Local".into(),
                    is_local: true,
                    elapsed_ms: t0.elapsed().as_millis(),
                    method: "local-disk".into(),
                });
            }
        }
        if let Some((dl_path, _fmt, ytid)) =
            db.find_local_download(&track.artist, &track.title, track.video_id.as_deref())
        {
            return Ok(StreamResolution {
                audio_url: ProxyState::local_file_url(proxy_port, &dl_path),
                raw_url: None,
                video_id: ytid.clone(),
                youtube_url: ytid.as_ref().map(|v| format!("https://www.youtube.com/watch?v={v}")),
                music_url: ytid.as_ref().map(|v| format!("https://music.youtube.com/watch?v={v}")),
                resolved_title: Some(track.title.clone()),
                resolved_artist: Some(track.artist.clone()),
                source_label: "Descarga Offline (0 ms)".into(),
                is_local: true,
                elapsed_ms: t0.elapsed().as_millis(),
                method: "offline-cache".into(),
            });
        }

        let cache_key = format!("{}::{}", track.id, normalize_key(&track.artist, &track.title));

        // 2. Caché RAM (0 ms sin re-verificar durante 15 min; YouTube firma URLs por ~6 h)
        if !force_fresh {
            let cached_opt = self.cache.lock().ok().and_then(|m| m.get(&cache_key).cloned());
            if let Some(entry) = cached_opt {
                if entry.inserted_at.elapsed() < STREAM_CACHE_TTL {
                    let ok = if entry.inserted_at.elapsed() > RAM_RECHECK_AFTER {
                        self.check_reachable(&entry.raw_url, true).await
                    } else {
                        true
                    };
                    if ok {
                        let token = format!("sh_{}", hash_short(&cache_key));
                        proxy.register_remote_url(&token, entry.raw_url.clone());
                        return Ok(StreamResolution {
                            audio_url: format!("http://127.0.0.1:{proxy_port}/stream/{token}"),
                            raw_url: Some(entry.raw_url),
                            video_id: Some(entry.video_id.clone()),
                            youtube_url: Some(format!("https://www.youtube.com/watch?v={}", entry.video_id)),
                            music_url: Some(format!("https://music.youtube.com/watch?v={}", entry.video_id)),
                            resolved_title: Some(entry.title),
                            resolved_artist: Some(entry.artist),
                            source_label: entry.source,
                            is_local: false,
                            elapsed_ms: t0.elapsed().as_millis(),
                            method: format!("ram-cache({})", entry.method),
                        });
                    }
                }
            }
        } else if let Ok(mut m) = self.cache.lock() {
            m.remove(&cache_key);
        }

        // 3. Determinar video_id (priorizando override manual -> ID directo -> caché validado -> YTM Songs oficial)
        let (mut video_id, mut res_title, mut res_artist, mut res_source) =
            self.resolve_video_id(db, track, force_fresh).await?;

        // 4. Extraer stream del video_id inicial (Innertube VISIONOS ~90-180 ms con auto-rotación de visitorData y verificación 206)
        let mut resolved_pair: Option<(String, String)> = None;
        let mut is_dead_video = false;
        match self.extract_via_innertube_fast(&video_id).await {
            Ok(url) => {
                resolved_pair = Some((url, "rust-innertube-fast".into()));
            }
            Err(e) if e.starts_with("UNPLAYABLE:") => {
                is_dead_video = true;
            }
            Err(_) => {}
        }

        // Si es pre-calentamiento en segundo plano, nunca disparar yt-dlp.exe ni búsquedas de rescate pesadas
        if resolved_pair.is_none() && !allow_slow_fallback {
            return Err("Prefetch omitido (requiere extracción lenta)".into());
        }

        // 5. Respaldo yt-dlp solo si el video NO está marcado como borrado/no disponible, verificando que sea reproducible
        if resolved_pair.is_none() && !is_dead_video {
            if let Ok(url) = self.extract_via_ytdlp(&video_id).await {
                if self.check_reachable(&url, true).await {
                    resolved_pair = Some((url, "yt-dlp-fallback".into()));
                }
            }
        }

        // 6. AUTO-RESCATE DE ID MUERTO/NO DISPONIBLE (instantáneo en Rust y cacheado permanentemente!)
        if resolved_pair.is_none() && !track.title.trim().is_empty() {
            let dead_id = video_id.clone();
            let rescue_cands = self
                .find_rescue_candidates(track, &dead_id)
                .await;
            for cand in rescue_cands.into_iter().take(3) {
                let cand_vid = cand.video_id.clone().unwrap_or_else(|| cand.id.clone());
                let mut extracted: Option<(String, String)> = None;
                if let Ok(u) = self.extract_via_innertube_fast(&cand_vid).await {
                    extracted = Some((u, "rust-rescue-fast".into()));
                }
                if extracted.is_none() {
                    if let Ok(u) = self.extract_via_ytdlp(&cand_vid).await {
                        if self.check_reachable(&u, true).await {
                            extracted = Some((u, "yt-dlp-rescue".into()));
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

        let (raw_url, method) = resolved_pair
            .ok_or_else(|| format!("No se pudo extraer audio para \"{}\" (ID {video_id} no disponible y sin copia alternativa)", track.title))?;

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
                    raw_url: raw_url.clone(),
                    video_id: video_id.clone(),
                    title: res_title.clone(),
                    artist: res_artist.clone(),
                    source: res_source.clone(),
                    method: method.clone(),
                    inserted_at: Instant::now(),
                },
            );
        }

        let token = format!("sh_{}", hash_short(&format!("{cache_key}_{}", t0.elapsed().as_nanos())));
        proxy.register_remote_url(&token, raw_url.clone());

        Ok(StreamResolution {
            audio_url: format!("http://127.0.0.1:{proxy_port}/stream/{token}"),
            raw_url: Some(raw_url),
            video_id: Some(video_id.clone()),
            youtube_url: Some(format!("https://www.youtube.com/watch?v={video_id}")),
            music_url: Some(format!("https://music.youtube.com/watch?v={video_id}")),
            resolved_title: Some(res_title),
            resolved_artist: Some(res_artist),
            source_label: res_source,
            is_local: false,
            elapsed_ms: t0.elapsed().as_millis(),
            method,
        })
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

    /// Extracción ultrarrápida directa en Rust vía Innertube VISIONOS (~90-180 ms, HTTP 206 completo).
    /// Si el token visitorData fue rate-limited o la URL devuelve 403, rota visitorData automáticamente y reintenta 1 vez.
    async fn extract_via_innertube_fast(&self, video_id: &str) -> Result<String, String> {
        let vid1 = self.get_visitor_id(false).await.unwrap_or_default();
        match self.extract_via_innertube_once(video_id, &vid1).await {
            Ok(url) => {
                if self.check_reachable(&url, true).await {
                    return Ok(url);
                }
            }
            Err(e) if e.starts_with("UNPLAYABLE:") => return Err(e),
            Err(_) => {}
        }

        // Auto-recuperación: invalidar visitorData agotado, obtener uno fresco y reintentar 1 vez (~120 ms)
        self.invalidate_visitor_id();
        let vid2 = self.get_visitor_id(true).await.unwrap_or_default();
        let url2 = self.extract_via_innertube_once(video_id, &vid2).await?;
        if self.check_reachable(&url2, true).await {
            Ok(url2)
        } else {
            Err("VISIONOS devolvió URL rechazada (HTTP 403) tras rotar visitorData".into())
        }
    }

    async fn extract_via_innertube_once(&self, video_id: &str, visitor_id: &str) -> Result<String, String> {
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
            let mut best_audio: Option<(u64, String)> = None;
            for f in formats {
                let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
                if !mime.starts_with("audio/") {
                    continue;
                }
                // Aceptar únicamente codecs nativos de WebView2/Chromium (AAC-LC itag 140 y Opus itag 251)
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
                let bonus = if is_aac_lc { 120_000 } else { 40_000 };
                let score = bitrate + bonus;
                if best_audio.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                    best_audio = Some((score, url.to_string()));
                }
            }
            if let Some((_, url)) = best_audio {
                return Ok(url);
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

    async fn extract_via_ytdlp(&self, video_id: &str) -> Result<String, String> {
        let bin = self
            .find_ytdlp_binary()
            .ok_or_else(|| "No se encontró yt-dlp".to_string())?;
        let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
        let fmt = "bestaudio[ext=m4a][protocol=https]/bestaudio[ext=webm][protocol=https]/bestaudio[protocol=https]/bestaudio";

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
                            return Ok(first.to_string());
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
        match self
            .client
            .get(url)
            .header("Range", "bytes=0-")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36")
            .timeout(Duration::from_secs(3))
            .send()
            .await
        {
            Ok(r) => {
                let code = r.status().as_u16();
                code == 200 || code == 206
            }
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
                    .map(|u| u.replace("w60-h60", "w544-h544").replace("w120-h120", "w544-h544"));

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
                    .map(|u| u.replace("w60-h60", "w544-h544").replace("w120-h120", "w544-h544"));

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
