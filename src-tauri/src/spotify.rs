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

    // Obtener la carátula OFICIAL de cada canción vía Spotify oEmbed (100% de acierto, incluyendo indie/Vocaloid)
    // con reintento automático y respaldo a Deezer si oEmbed fallara para alguna pista.
    let sem = Arc::new(Semaphore::new(6));
    let mut tasks = Vec::with_capacity(tracks.len());
    for (idx, tr) in tracks.iter().enumerate() {
        let cli = client.clone();
        let sem_c = sem.clone();
        let sp_id = sp_ids.get(idx).cloned().unwrap_or_default();
        let fallback_q = format!("{} {}", tr.title, tr.artist);
        tasks.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await.ok();
            // 1) Spotify oEmbed oficial (rápido y exacto para cada track ID, con 1 reintento si hay rate-limit)
            if !sp_id.is_empty() {
                let oembed_url = format!(
                    "https://open.spotify.com/oembed?url=https://open.spotify.com/track/{sp_id}"
                );
                for attempt in 0..2 {
                    if attempt > 0 {
                        tokio::time::sleep(Duration::from_millis(280)).await;
                    }
                    if let Ok(r) = cli
                        .get(&oembed_url)
                        .header(
                            "User-Agent",
                            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
                        )
                        .timeout(Duration::from_secs(5))
                        .send()
                        .await
                    {
                        if r.status().is_success() {
                            if let Ok(v) = r.json::<Value>().await {
                                if let Some(thumb) = v.get("thumbnail_url").and_then(|s| s.as_str()) {
                                    if thumb.starts_with("http") {
                                        return (idx, Some(thumb.to_string()));
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
            // 2) Respaldo Deezer
            let dz_url = format!(
                "https://api.deezer.com/search?q={}&limit=1",
                urlencoding::encode(&fallback_q)
            );
            let cov = match cli
                .get(&dz_url)
                .header("User-Agent", "Mozilla/5.0 SolarHaze")
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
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

fn names_match_artist(a: &str, b: &str) -> bool {
    let norm = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    let na = norm(a);
    let nb = norm(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    na == nb || (na.len() >= 4 && nb.contains(&na)) || (nb.len() >= 4 && na.contains(&nb))
}

/// Perfil de artista multi-fuente (YouTube Music Songs + YTM Artists + Deezer verificado + Biblioteca Local + Wikipedia)
pub async fn fetch_artist_profile(
    yt: &YouTubeEngine,
    db: &Database,
    artist_name: &str,
) -> Result<ArtistProfile, String> {
    let raw_clean = artist_name.replace('\u{a0}', " ").trim().to_string();
    if raw_clean.is_empty() {
        return Err("Nombre de artista vacío".into());
    }
    // Si viene un crédito múltiple como "osokiro, lamefucc", usar el artista principal para búsquedas precisas
    let clean = raw_clean
        .split([',', ';'])
        .next()
        .unwrap_or(&raw_clean)
        .split(" feat.")
        .next()
        .unwrap_or(&raw_clean)
        .trim()
        .to_string();

    let client = yt.client.clone();
    let pref_lang = yt.current_language();
    let is_es = pref_lang == "es";
    let name_for_deezer = clean.clone();
    let name_for_wiki = clean.clone();

    let (yt_songs_res, yt_artists_res, yt_general_res, deezer_res, wiki_res) = tokio::join!(
        yt.search_music_raw(&clean, Some("EgWKAQIIAWoMEAMQBBAJEAoQBRAV")),
        yt.search_music_raw(&clean, Some("EgWKAQIgAWoMEAMQBBAJEAoQBRAV")),
        yt.search_music_raw(&clean, None),
        async move {
            let url = format!(
                "https://api.deezer.com/search/artist?q={}&limit=3",
                urlencoding::encode(&name_for_deezer)
            );
            let r = client.get(&url).timeout(Duration::from_secs(5)).send().await.ok()?;
            let v: Value = r.json().await.ok()?;
            let arr = v.get("data")?.as_array()?;
            // Verificar que el artista de Deezer coincida realmente con el nombre pedido
            let item = arr.iter().find(|it| {
                it.get("name")
                    .and_then(|s| s.as_str())
                    .map(|n| names_match_artist(n, &name_for_deezer))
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
                        format!("{} seguidores", format_thousands(n))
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
        async move {
            let title_cased: String = name_for_wiki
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
            let mut candidates = vec![name_for_wiki.clone()];
            if title_cased != name_for_wiki {
                candidates.push(title_cased);
            }
            let wiki_langs = if is_es { ["es", "en"] } else { ["en", "es"] };
            for lang in wiki_langs {
                for cand in &candidates {
                    let url = format!(
                        "https://{lang}.wikipedia.org/api/rest_v1/page/summary/{}",
                        urlencoding::encode(cand)
                    );
                    if let Ok(r) = yt
                        .client
                        .get(&url)
                        .header("User-Agent", format!("SolarHaze/{}", env!("CARGO_PKG_VERSION")))
                        .timeout(Duration::from_secs(4))
                        .send()
                        .await
                    {
                        if r.status().is_success() {
                            if let Ok(v) = r.json::<Value>().await {
                                let is_disamb = v.get("type").and_then(|s| s.as_str()) == Some("disambiguation");
                                if !is_disamb {
                                    if let Some(ext) = v.get("extract").and_then(|s| s.as_str()) {
                                        if ext.len() > 40 {
                                            return Some((ext.to_string(), format!("Wikipedia ({})", lang.to_uppercase())));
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
    );

    let (yt_song_list, _, _) = yt_songs_res.unwrap_or_default();
    let (_, yt_artist_list, _) = yt_artists_res.unwrap_or_default();
    let (yt_gen_songs, yt_gen_artists, _) = yt_general_res.unwrap_or_default();

    // Encontrar únicamente el artista de YTM cuyo nombre coincida realmente (nunca tomar los suscriptores de otro artista!)
    let matched_yt_artist = yt_artist_list
        .iter()
        .chain(yt_gen_artists.iter())
        .find(|a| names_match_artist(&a.name, &clean));

    let yt_avatar = matched_yt_artist.and_then(|a| a.thumbnail.clone());
    let yt_subs = matched_yt_artist.and_then(|a| a.subscribers.clone());
    let browse_id = matched_yt_artist.and_then(|a| a.browse_id.clone());

    let (dz_avatar, dz_banner, dz_fans, dz_top_tracks) =
        deezer_res.unwrap_or((None, None, None, Vec::new()));
    let (bio, bio_source) = wiki_res
        .map(|(b, s)| (Some(b), Some(s)))
        .unwrap_or((None, None));

    let clean_low = clean.to_lowercase();
    let mut title_to_idx: HashMap<String, usize> = HashMap::new();
    let mut merged_songs: Vec<Track> = Vec::new();

    // 1) Canciones filtradas oficiales de YTM donde coincide el artista o aparece acreditado en el título (ej. SugarVision)
    for t in yt_song_list {
        let a_low = t.artist.to_lowercase();
        let t_low = t.title.to_lowercase();
        if names_match_artist(&t.artist, &clean) || a_low.contains(&clean_low) || t_low.contains(&clean_low) {
            let k = t.title.to_lowercase().trim().to_string();
            if !title_to_idx.contains_key(&k) {
                title_to_idx.insert(k, merged_songs.len());
                merged_songs.push(t);
            }
        }
    }

    // 2) Canciones Top 30 de Deezer (si ya existe en YTM con miniatura de vídeo/vacía, mejorar carátula oficial!)
    for t in dz_top_tracks {
        let k = t.title.to_lowercase().trim().to_string();
        if let Some(&idx) = title_to_idx.get(&k) {
            if let Some(existing) = merged_songs.get_mut(idx) {
                if is_youtube_video_thumb(existing.cover.as_deref()) && !is_youtube_video_thumb(t.cover.as_deref()) {
                    existing.cover = t.cover;
                }
                if (existing.album == "YouTube Music" || existing.album == "YouTube" || existing.album.is_empty())
                    && !t.album.is_empty()
                {
                    existing.album = t.album;
                }
            }
        } else {
            title_to_idx.insert(k, merged_songs.len());
            merged_songs.push(t);
        }
    }

    // 3) Canciones de la búsqueda general de YTM (incluye Top Card tracks cuando YTM omite el artista en el subtítulo)
    if merged_songs.len() < 12 {
        for mut t in yt_gen_songs {
            let a_low = t.artist.to_lowercase();
            let t_low = t.title.to_lowercase();
            let is_top_sub = t.artist == "YouTube Music" && matched_yt_artist.is_some();
            if is_top_sub {
                t.artist = clean.clone();
            }
            if is_top_sub || names_match_artist(&t.artist, &clean) || a_low.contains(&clean_low) || t_low.contains(&clean_low) {
                let k = t.title.to_lowercase().trim().to_string();
                if !title_to_idx.contains_key(&k) {
                    title_to_idx.insert(k, merged_songs.len());
                    merged_songs.push(t);
                }
            }
        }
    }

    // 4) Canciones locales del usuario para este artista
    if let Ok(local_matches) = db.search_local_tracks(&clean) {
        for t in local_matches {
            if names_match_artist(&t.artist, &clean) {
                let k = t.title.to_lowercase().trim().to_string();
                if !title_to_idx.contains_key(&k) {
                    title_to_idx.insert(k, merged_songs.len());
                    merged_songs.push(t);
                }
            }
        }
    }

    merged_songs.truncate(30);
    // Enriquecer cualquier pista restante con miniatura de YouTube (ytimg.com / 16:9) hacia carátula cuadrada oficial
    let enrich_len = merged_songs.len();
    yt.enrich_official_album_covers(&mut merged_songs, enrich_len).await;

    let fallback_cover = merged_songs.first().and_then(|t| t.cover.clone());
    Ok(ArtistProfile {
        name: matched_yt_artist.map(|a| a.name.clone()).unwrap_or(clean),
        browse_id,
        avatar: dz_avatar.or(yt_avatar).or_else(|| fallback_cover.clone()),
        banner: dz_banner.or(fallback_cover),
        bio,
        bio_source,
        listeners: yt_subs.or(dz_fans),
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
