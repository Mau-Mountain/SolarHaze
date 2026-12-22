use crate::db::Database;
use crate::models::{ArtistProfile, DiscoverWeeklyResponse, Track};
use crate::youtube::{is_youtube_video_thumb, YouTubeEngine};
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

pub async fn fetch_discover_weekly(
    client: &Client,
    custom_url: Option<&str>,
) -> Result<DiscoverWeeklyResponse, String> {
    let raw = custom_url.unwrap_or("").trim();
    if raw.is_empty() {
        return Ok(DiscoverWeeklyResponse {
            title: "Playlist de Spotify".into(),
            cover: None,
            tracks: Vec::new(),
            total_duration: 0.0,
        });
    }
    let playlist_id = extract_spotify_id(raw).ok_or_else(|| {
        "Enlace de playlist de Spotify no válido. Usa una URL como https://open.spotify.com/playlist/..."
            .to_string()
    })?;
    let embed_url = format!("https://open.spotify.com/embed/playlist/{playlist_id}");

    let html = client
        .get(&embed_url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36")
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| format!("Spotify embed fetch error: {e}"))?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    let re = Regex::new(r#"<script id="__NEXT_DATA__" type="application/json">([^<]+)</script>"#)
        .map_err(|e| e.to_string())?;
    let caps = re
        .captures(&html)
        .ok_or_else(|| "No se pudo leer __NEXT_DATA__ de Spotify".to_string())?;
    let json_str = caps.get(1).map(|m| m.as_str()).unwrap_or("{}");
    let data: Value = serde_json::from_str(json_str).map_err(|e| e.to_string())?;

    let entity = data
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| "Estructura de playlist de Spotify no encontrada".to_string())?;

    let title = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("Descubrimiento Semanal")
        .to_string();

    let playlist_cover = entity
        .pointer("/coverArt/sources/0/url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let mut tracks = Vec::new();
    let mut sp_ids: Vec<String> = Vec::new();
    let mut total_duration = 0.0f64;

    if let Some(list) = entity.get("trackList").and_then(|v| v.as_array()) {
        for item in list {
            let uri = item.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            let sp_id = uri.split(':').last().unwrap_or("").to_string();
            let t_title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let t_artist = item
                .get("subtitle")
                .and_then(|v| v.as_str())
                .unwrap_or("Artista")
                .replace('\u{a0}', " ")
                .trim()
                .to_string();
            let dur = item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0;
            if t_title.is_empty() {
                continue;
            }
            total_duration += dur;

            sp_ids.push(sp_id.clone());
            tracks.push(Track {
                id: format!("spotify_{}", if sp_id.is_empty() { t_title.clone() } else { sp_id }),
                title: t_title,
                artist: t_artist,
                album: title.clone(),
                duration_seconds: dur,
                cover: playlist_cover.clone(),
                file_path: None,
                folder_id: None,
                is_online: true,
                is_spotify: true,
                is_download: false,
                video_id: None,
                source: Some("Spotify".into()),
                format: Some("STREAM".into()),
                play_count: 0,
                added_at: Some("Esta semana".into()),
            });
        }
    }

    let sem = Arc::new(Semaphore::new(8));
    let mut tasks = Vec::with_capacity(tracks.len());
    for (idx, tr) in tracks.iter().enumerate() {
        let cli = client.clone();
        let sem_c = sem.clone();
        let sp_id = sp_ids.get(idx).cloned().unwrap_or_default();
        let fallback_q = format!("{} {}", tr.title, tr.artist);
        tasks.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await.ok();
            if !sp_id.is_empty() {
                let oembed_url = format!(
                    "https://open.spotify.com/oembed?url=https://open.spotify.com/track/{sp_id}"
                );
                if let Ok(r) = cli.get(&oembed_url).timeout(Duration::from_secs(4)).send().await {
                    if r.status().is_success() {
                        if let Ok(v) = r.json::<Value>().await {
                            if let Some(thumb) = v.get("thumbnail_url").and_then(|s| s.as_str()) {
                                if thumb.starts_with("http") {
                                    return (idx, Some(thumb.to_string()));
                                }
                            }
                        }
                    }
                }
            }
            let dz_url = format!(
                "https://api.deezer.com/search?q={}&limit=1",
                urlencoding::encode(&fallback_q)
            );
            let cov = match cli.get(&dz_url).timeout(Duration::from_secs(4)).send().await {
                Ok(r) => match r.json::<Value>().await {
                    Ok(v) => v
                        .pointer("/data/0/album/cover_big")
                        .or_else(|| v.pointer("/data/0/album/cover_medium"))
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_string()),
                    Err(_) => None,
                },
                Err(_) => None,
            };
            (idx, cov)
        }));
    }

    for task in tasks {
        if let Ok((idx, Some(cov))) = task.await {
            if let Some(t) = tracks.get_mut(idx) {
                t.cover = Some(cov);
            }
        }
    }

    Ok(DiscoverWeeklyResponse {
        title,
        cover: playlist_cover,
        tracks,
        total_duration,
    })
}

fn norm_artist_key(s: &str) -> String {
    s.replace('\u{a0}', " ")
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Coincidencia estricta de identidad de artista (SH-01):
/// exige igualdad normalizada exacta (sin coincidencias parciales arbitrarias por subcadena).
pub(crate) fn artist_exact_match(a: &str, b: &str) -> bool {
    let na = norm_artist_key(a);
    let nb = norm_artist_key(b);
    !na.is_empty() && na == nb
}

/// Comprueba si una pista pertenece realmente al artista objetivo (por crédito real de artista, NUNCA por coincidencia en el título).
/// Soporta artistas cuyo nombre contiene comas/signos (ej. "Um, Jennifer?", "THE DO DO DO's") y colaboraciones explícitas ("A & B", "A feat. B", "A, B").
pub(crate) fn track_credited_to_artist(track_artist: &str, target_artist: &str) -> bool {
    let target_norm = norm_artist_key(target_artist);
    if target_norm.is_empty() {
        return false;
    }
    // 1. Coincidencia íntegra exacta (preserva "Um, Jennifer?", "Tyler, The Creator", "THE DO DO DO's")
    if artist_exact_match(track_artist, target_artist) {
        return true;
    }
    // 2. Separar colaboraciones explícitas (sin romper nombres que contienen comas si ya coinciden íntegros arriba)
    let cleaned = track_artist.replace('\u{a0}', " ");
    let mut parts: Vec<String> = Vec::new();
    for seg in cleaned.split([';', '&', '·', '•']) {
        let mut cur = seg.to_string();
        for kw in [" feat. ", " feat ", " ft. ", " ft ", " with ", " x "] {
            cur = cur.replace(kw, "|");
            cur = cur.replace(&kw.to_uppercase(), "|");
        }
        for sub in cur.split('|') {
            let trimmed = sub.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_string());
                // Solo dividir por coma si el nombre objetivo NO contiene coma (evita que "Um, Jennifer?" se divida en "Um" y "Jennifer")
                if !target_artist.contains(',') && trimmed.contains(',') {
                    for comma_part in trimmed.split(',') {
                        let cp = comma_part.trim();
                        if !cp.is_empty() {
                            parts.push(cp.to_string());
                        }
                    }
                }
            }
        }
    }
    parts.iter().any(|p| artist_exact_match(p, target_artist))
}

/// Verifica que un resumen de Wikipedia corresponda realmente a un artista/grupo musical y no a un homónimo ajeno (SH-07).
pub(crate) fn is_verified_music_wikipedia_summary(v: &Value) -> bool {
    if v.get("type").and_then(|s| s.as_str()) == Some("disambiguation") {
        return false;
    }
    let desc = v
        .get("description")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_lowercase();
    let extract = v
        .get("extract")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_lowercase();
    if extract.trim().len() < 45 {
        return false;
    }
    let combined = format!("{desc} {extract}");
    let music_signals = [
        "band",
        "banda",
        "musician",
        "músico",
        "musico",
        "singer",
        "cantante",
        "songwriter",
        "cantautor",
        "composer",
        "compositor",
        "rapper",
        "rapero",
        "record producer",
        "productor musical",
        "music",
        "música",
        "musica",
        "album",
        "álbum",
        "discography",
        "discografía",
        "duo",
        "dúo",
        "trio",
        "trío",
        "quartet",
        "rock",
        "pop",
        "indie",
        "jazz",
        "punk",
        "hip hop",
        "electronic",
        "guitarist",
        "guitarrista",
        "vocalist",
        "vocalista",
        "dj",
        "group",
        "grupo musical",
        "agrupación",
    ];
    music_signals.iter().any(|kw| combined.contains(kw))
}

async fn fetch_verified_wikipedia_bio(
    client: &Client,
    artist_name: &str,
    prefer_es: bool,
) -> Option<(String, String, Option<String>)> {
    let title_cased: String = artist_name
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let mut base_candidates = vec![artist_name.to_string()];
    if title_cased != artist_name {
        base_candidates.push(title_cased.clone());
    }
    let ua = format!("SolarHaze/{}", env!("CARGO_PKG_VERSION"));
    let langs = if prefer_es { ["es", "en"] } else { ["en", "es"] };
    let mut best_short_es: Option<(String, String, Option<String>)> = None;

    for lang in langs {
        let mut cands = base_candidates.clone();
        if lang == "en" {
            cands.push(format!("{artist_name} (band)"));
            cands.push(format!("{artist_name} (musician)"));
        } else {
            cands.push(format!("{artist_name} (banda)"));
            cands.push(format!("{artist_name} (músico)"));
        }
        for cand in &cands {
            let url = format!(
                "https://{lang}.wikipedia.org/api/rest_v1/page/summary/{}",
                urlencoding::encode(cand)
            );
            let Ok(r) = client
                .get(&url)
                .header("User-Agent", &ua)
                .timeout(Duration::from_secs(4))
                .send()
                .await
            else {
                continue;
            };
            if !r.status().is_success() {
                continue;
            }
            let Ok(v) = r.json::<Value>().await else {
                continue;
            };
            if !is_verified_music_wikipedia_summary(&v) {
                continue;
            }
            let Some(ext) = v.get("extract").and_then(|s| s.as_str()) else {
                continue;
            };
            let page_url = v
                .pointer("/content_urls/desktop/page")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            let source_label = format!("Wikipedia ({})", lang.to_uppercase());
            // SH-07: si Wikipedia ES solo tiene 1 frase muy breve (<140 chars), revisar EN para ver si hay una biografía verificada más completa
            if lang == "es" && ext.trim().len() < 140 {
                if best_short_es.is_none() {
                    best_short_es = Some((ext.trim().to_string(), source_label, page_url));
                }
                break;
            }
            return Some((ext.trim().to_string(), source_label, page_url));
        }
    }
    best_short_es
}

/// Perfil de artista con identidad autoritativa por `browse_id` (SH-01) y biografía verificable (SH-07).
/// NUNCA divide nombres con coma (ej. "Um, Jennifer?") ni acepta coincidencias de título como prueba de artista.
pub async fn fetch_artist_profile(
    yt: &YouTubeEngine,
    db: &Database,
    artist_name: &str,
    browse_id: Option<&str>,
) -> Result<ArtistProfile, String> {
    let raw_clean = artist_name.replace('\u{a0}', " ").trim().to_string();
    let explicit_bid = browse_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    if raw_clean.is_empty() && explicit_bid.is_none() {
        return Err("Empty artist name and browse_id".into());
    }

    // Preservar el nombre íntegro (solo limpiar créditos " feat. " explícitos si vienen de una canción, JAMÁS dividir comas!)
    let intact_name = raw_clean
        .split(" feat.")
        .next()
        .unwrap_or(&raw_clean)
        .split(" ft.")
        .next()
        .unwrap_or(&raw_clean)
        .trim()
        .to_string();

    let pref_lang = yt.current_language();
    let is_es = pref_lang == "es";

    // 1) Si recibimos `browse_id` desde una tarjeta de artista (o lo resolvemos de forma exacta), consultar /youtubei/v1/browse primero!
    let mut resolved_bid = explicit_bid.clone();
    let mut browse_data = if let Some(ref bid) = resolved_bid {
        yt.fetch_ytm_artist_browse(bid).await.ok()
    } else {
        None
    };

    // Si no teníamos browse_id, buscar artista oficial exacto con el nombre íntegro (ej. "Um, Jennifer?")
    let mut matched_yt_artist = None;
    let mut query_name = browse_data
        .as_ref()
        .and_then(|b| b.name.clone())
        .unwrap_or_else(|| intact_name.clone());

    if browse_data.is_none() && !query_name.is_empty() {
        if let Ok((_, yt_artists, _)) = yt
            .search_music_raw(&query_name, Some("EgWKAQIgAWoMEAMQBBAJEAoQBRAV"))
            .await
        {
            if let Some(exact) = yt_artists.into_iter().find(|a| artist_exact_match(&a.name, &query_name)) {
                if let Some(ref bid) = exact.browse_id {
                    if !bid.is_empty() {
                        resolved_bid = Some(bid.clone());
                        browse_data = yt.fetch_ytm_artist_browse(bid).await.ok();
                    }
                }
                matched_yt_artist = Some(exact);
            }
        }
        // Solo si el nombre íntegro NO coincidió con ningún artista oficial Y parece un crédito múltiple de pista ("a, b" sin '?'),
        // probar el primer artista acreditado (>=3 chars).
        if browse_data.is_none()
            && matched_yt_artist.is_none()
            && query_name.contains(',')
            && !query_name.contains('?')
            && !query_name.contains('!')
        {
            let first_credit = query_name.split(',').next().unwrap_or("").trim().to_string();
            if first_credit.chars().count() >= 3 {
                if let Ok((_, yt_artists, _)) = yt
                    .search_music_raw(&first_credit, Some("EgWKAQIgAWoMEAMQBBAJEAoQBRAV"))
                    .await
                {
                    if let Some(exact) = yt_artists.into_iter().find(|a| artist_exact_match(&a.name, &first_credit)) {
                        query_name = exact.name.clone();
                        if let Some(ref bid) = exact.browse_id {
                            if !bid.is_empty() {
                                resolved_bid = Some(bid.clone());
                                browse_data = yt.fetch_ytm_artist_browse(bid).await.ok();
                            }
                        }
                        matched_yt_artist = Some(exact);
                    }
                }
            }
        }
    }

    let canonical_name = browse_data
        .as_ref()
        .and_then(|b| b.name.clone())
        .or_else(|| matched_yt_artist.as_ref().map(|a| a.name.clone()))
        .unwrap_or_else(|| query_name.clone());

    let client = yt.client.clone();
    let name_for_deezer = canonical_name.clone();
    let name_for_wiki = canonical_name.clone();

    let (yt_songs_res, deezer_res, wiki_res) = tokio::join!(
        yt.search_music_raw(&canonical_name, Some("EgWKAQIIAWoMEAMQBBAJEAoQBRAV")),
        async move {
            let url = format!(
                "https://api.deezer.com/search/artist?q={}&limit=5",
                urlencoding::encode(&name_for_deezer)
            );
            let r = client.get(&url).timeout(Duration::from_secs(5)).send().await.ok()?;
            let v: Value = r.json().await.ok()?;
            let arr = v.get("data")?.as_array()?;
            // Coincidencia ESTRICTA de identidad en Deezer (nunca subcadena!)
            let item = arr.iter().find(|it| {
                it.get("name")
                    .and_then(|s| s.as_str())
                    .map(|n| artist_exact_match(n, &name_for_deezer))
                    .unwrap_or(false)
            })?;
            let artist_id = item.get("id").and_then(|n| n.as_u64());
            let avatar = item
                .get("picture_big")
                .or_else(|| item.get("picture_xl"))
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            let banner = item
                .get("picture_xl")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            let fans = item
                .get("nb_fan")
                .and_then(|n| n.as_u64())
                .filter(|&n| n > 0)
                .map(|n| {
                    if is_es {
                        format!("{} fans", format_thousands(n))
                    } else {
                        format!("{} fans", format_thousands(n))
                    }
                });

            let mut top_tracks: Vec<Track> = Vec::new();
            if let Some(aid) = artist_id {
                let top_url = format!("https://api.deezer.com/artist/{aid}/top?limit=30");
                if let Ok(tr_resp) = client.get(&top_url).timeout(Duration::from_secs(5)).send().await {
                    if let Ok(tv) = tr_resp.json::<Value>().await {
                        if let Some(t_arr) = tv.get("data").and_then(|d| d.as_array()) {
                            for tr in t_arr {
                                let title = tr.get("title").and_then(|s| s.as_str()).unwrap_or("").trim().to_string();
                                if title.is_empty() {
                                    continue;
                                }
                                let tid = tr.get("id").and_then(|n| n.as_u64()).unwrap_or(0);
                                let artist = tr
                                    .pointer("/artist/name")
                                    .and_then(|s| s.as_str())
                                    .unwrap_or(&name_for_deezer)
                                    .to_string();
                                if !track_credited_to_artist(&artist, &name_for_deezer) {
                                    continue;
                                }
                                let album = tr
                                    .pointer("/album/title")
                                    .and_then(|s| s.as_str())
                                    .unwrap_or("Single")
                                    .to_string();
                                let dur = tr.get("duration").and_then(|n| n.as_f64()).unwrap_or(0.0);
                                let cov = tr
                                    .pointer("/album/cover_big")
                                    .or_else(|| tr.pointer("/album/cover_medium"))
                                    .and_then(|s| s.as_str())
                                    .map(|s| s.to_string());
                                top_tracks.push(Track {
                                    id: format!("dz_{tid}"),
                                    title,
                                    artist,
                                    album,
                                    duration_seconds: dur,
                                    cover: cov,
                                    file_path: None,
                                    folder_id: None,
                                    is_online: true,
                                    is_spotify: false,
                                    is_download: false,
                                    video_id: None,
                                    source: Some("YouTube Music".into()),
                                    format: Some("STREAM".into()),
                                    play_count: 0,
                                    added_at: None,
                                });
                            }
                        }
                    }
                }
            }
            Some((avatar, banner, fans, top_tracks))
        },
        fetch_verified_wikipedia_bio(&yt.client, &name_for_wiki, is_es)
    );

    let (yt_song_list, _, _) = yt_songs_res.unwrap_or_default();
    let (dz_avatar, dz_banner, dz_fans, dz_top_tracks) =
        deezer_res.unwrap_or((None, None, None, Vec::new()));

    let mut title_to_idx: HashMap<String, usize> = HashMap::new();
    let mut merged_songs: Vec<Track> = Vec::new();

    // 1) Canciones oficiales de la página del canal del artista (`/youtubei/v1/browse`, máxima autoridad!)
    if let Some(ref bd) = browse_data {
        for t in &bd.songs {
            if !track_credited_to_artist(&t.artist, &canonical_name) {
                continue;
            }
            let k = t.title.to_lowercase().trim().to_string();
            if !k.is_empty() && !title_to_idx.contains_key(&k) {
                title_to_idx.insert(k, merged_songs.len());
                merged_songs.push(t.clone());
            }
        }
    }

    // 2) Canciones oficiales de YTM Songs acreditadas estrictamente al artista (NUNCA coincidencia en título!)
    for t in yt_song_list {
        if !track_credited_to_artist(&t.artist, &canonical_name) {
            continue;
        }
        let k = t.title.to_lowercase().trim().to_string();
        if let Some(&idx) = title_to_idx.get(&k) {
            if let Some(existing) = merged_songs.get_mut(idx) {
                if is_youtube_video_thumb(existing.cover.as_deref())
                    && !is_youtube_video_thumb(t.cover.as_deref())
                {
                    existing.cover = t.cover;
                }
            }
        } else if !k.is_empty() {
            title_to_idx.insert(k, merged_songs.len());
            merged_songs.push(t);
        }
    }

    // 3) Canciones Top 30 de Deezer verificadas por identidad exacta
    for t in dz_top_tracks {
        let k = t.title.to_lowercase().trim().to_string();
        if let Some(&idx) = title_to_idx.get(&k) {
            if let Some(existing) = merged_songs.get_mut(idx) {
                if is_youtube_video_thumb(existing.cover.as_deref())
                    && !is_youtube_video_thumb(t.cover.as_deref())
                {
                    existing.cover = t.cover;
                }
                if (existing.album == "YouTube Music"
                    || existing.album == "YouTube"
                    || existing.album.is_empty())
                    && !t.album.is_empty()
                {
                    existing.album = t.album;
                }
            }
        } else if !k.is_empty() {
            title_to_idx.insert(k, merged_songs.len());
            merged_songs.push(t);
        }
    }

    // 4) Canciones locales del usuario acreditadas estrictamente a este artista
    if let Ok(local_matches) = db.search_local_tracks(&canonical_name) {
        for t in local_matches {
            if track_credited_to_artist(&t.artist, &canonical_name) {
                let k = t.title.to_lowercase().trim().to_string();
                if !k.is_empty() && !title_to_idx.contains_key(&k) {
                    title_to_idx.insert(k, merged_songs.len());
                    merged_songs.push(t);
                }
            }
        }
    }

    merged_songs.truncate(30);
    let enrich_len = merged_songs.len();
    yt.enrich_official_album_covers(&mut merged_songs, enrich_len).await;

    let yt_avatar = browse_data
        .as_ref()
        .and_then(|b| b.avatar.clone())
        .or_else(|| matched_yt_artist.as_ref().and_then(|a| a.thumbnail.clone()));
    let yt_banner = browse_data.as_ref().and_then(|b| b.banner.clone());
    let yt_subs = browse_data
        .as_ref()
        .and_then(|b| b.subscribers.clone())
        .or_else(|| matched_yt_artist.as_ref().and_then(|a| a.subscribers.clone()));

    let (listeners, listeners_source) = if let Some(s) = yt_subs {
        (Some(s), Some("YouTube Music".into()))
    } else if let Some(f) = dz_fans {
        (Some(f), Some("Deezer".into()))
    } else {
        (None, None)
    };

    // Biografía estrictamente verificada: Wikipedia verificada > descripción oficial del canal YTM > None (nunca inventar)
    let (bio, bio_source, bio_url) = if let Some((b, src, url)) = wiki_res {
        (Some(b), Some(src), url)
    } else if let Some(desc) = browse_data.as_ref().and_then(|b| b.description.clone()) {
        let ytm_url = resolved_bid
            .as_ref()
            .map(|id| format!("https://music.youtube.com/channel/{id}"));
        (Some(desc), Some("YouTube Music".into()), ytm_url)
    } else {
        (None, None, None)
    };

    let not_found = browse_data.is_none()
        && matched_yt_artist.is_none()
        && dz_avatar.is_none()
        && merged_songs.is_empty();

    let fallback_cover = merged_songs.first().and_then(|t| t.cover.clone());
    Ok(ArtistProfile {
        name: canonical_name,
        browse_id: resolved_bid,
        avatar: yt_avatar.or(dz_avatar).or_else(|| fallback_cover.clone()),
        banner: yt_banner.or(dz_banner).or(fallback_cover),
        bio,
        bio_source,
        bio_url,
        listeners,
        listeners_source,
        not_found,
        genres: vec![],
        songs: merged_songs,
    })
}

fn extract_spotify_id(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if let Ok(re) = Regex::new(r"playlist/([a-zA-Z0-9]+)") {
        if let Some(id) = re.captures(trimmed).and_then(|c| c.get(1)) {
            return Some(id.as_str().to_string());
        }
    }
    if let Ok(re_uri) = Regex::new(r"spotify:playlist:([a-zA-Z0-9]+)") {
        if let Some(id) = re_uri.captures(trimmed).and_then(|c| c.get(1)) {
            return Some(id.as_str().to_string());
        }
    }
    if trimmed.len() >= 16
        && trimmed.len() <= 32
        && trimmed.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Some(trimmed.to_string());
    }
    None
}

fn format_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_artist_identity_um_jennifer_and_strict_credits() {
        // SH-01: "Um, Jennifer?" jamás debe igualar a "Um" ni a "Jennifer"
        assert!(artist_exact_match("Um, Jennifer?", "Um Jennifer?"));
        assert!(!artist_exact_match("Um", "Um, Jennifer?"));
        assert!(!artist_exact_match("Jennifer", "Um, Jennifer?"));

        // "Das Haut Mich Nicht Um" de "Jennifer" NO pertenece a "Um, Jennifer?"
        assert!(!track_credited_to_artist("Jennifer", "Um, Jennifer?"));
        assert!(!track_credited_to_artist("LUDMILLA", "Um, Jennifer?"));
        assert!(track_credited_to_artist("Um, Jennifer?", "Um, Jennifer?"));
        assert!(track_credited_to_artist("Um, Jennifer? feat. Guest", "Um, Jennifer?"));

        // Colaboración explícita real sí pertenece a cada artista sin coma en su nombre
        assert!(track_credited_to_artist("osokiro, lamefucc", "osokiro"));
        assert!(track_credited_to_artist("osokiro, lamefucc", "lamefucc"));
        assert!(track_credited_to_artist("THE DO DO DO's", "THE DO DO DO's"));
        assert!(!track_credited_to_artist("Random Cover Channel", "THE DO DO DO's"));
    }

    #[test]
    fn test_wikipedia_music_entity_verification() {
        let valid_band = json!({
            "type": "standard",
            "description": "American indie rock musician",
            "extract": "Mei Semones is an American singer-songwriter and guitarist blending indie rock and bossa nova."
        });
        assert!(is_verified_music_wikipedia_summary(&valid_band));

        let wrong_homonym = json!({
            "type": "standard",
            "description": "River in northern Germany",
            "extract": "The Um is a small river flowing through northern Germany and emptying into the sea."
        });
        assert!(!is_verified_music_wikipedia_summary(&wrong_homonym));

        let disamb = json!({
            "type": "disambiguation",
            "description": "Topics referred to by the same term",
            "extract": "Miracle may refer to a band, a film, or a town in Colorado."
        });
        assert!(!is_verified_music_wikipedia_summary(&disamb));
    }
}
