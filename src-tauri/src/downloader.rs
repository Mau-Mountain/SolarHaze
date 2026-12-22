use crate::db::{normalize_key, Database};
use crate::lyrics;
use crate::models::{LyricsResponse, Track};
use crate::stream_proxy::ProxyState;
use crate::youtube::YouTubeEngine;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use futures_util::stream::{self, StreamExt};
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};
use reqwest::Client;
use std::path::Path;
use std::time::Duration;

const CHUNK_SIZE: u64 = 512 * 1024; // 512 KB por segmento paralelo (evita throttling 32 KB/s de YouTube -> ~20 MB/s!)
const CHUNK_CONCURRENCY: usize = 4;
const CHROME_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\r' | '\n' => '_',
            _ => c,
        })
        .collect();
    cleaned.trim().chars().take(90).collect()
}

/// Descarga ultrarrápida por segmentos paralelos HTTP Range (4×512 KB):
/// evita el throttling de ~32 KB/s de googlevideo.com y baja ~5 MB en ~0.25–0.6 s.
pub async fn download_url_fast(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    // 1. Sonda de 1 byte para conocer Content-Length real en ~40 ms
    let total_size = probe_content_length(client, url).await;

    if let Some(total) = total_size {
        if total > 256 * 1024 && total < 120 * 1024 * 1024 {
            let mut ranges: Vec<(usize, u64, u64)> = Vec::new();
            let mut start = 0u64;
            let mut idx = 0usize;
            while start < total {
                let end = (start + CHUNK_SIZE - 1).min(total - 1);
                ranges.push((idx, start, end));
                start = end + 1;
                idx += 1;
            }
            let num_chunks = ranges.len();
            let results: Vec<Result<(usize, Vec<u8>), String>> = stream::iter(ranges)
                .map(|(i, s, e)| {
                    let c = client.clone();
                    let u = url.to_string();
                    async move {
                        let bytes = fetch_range_with_retry(&c, &u, s, e).await?;
                        Ok((i, bytes))
                    }
                })
                .buffer_unordered(CHUNK_CONCURRENCY)
                .collect()
                .await;

            let mut ordered: Vec<Option<Vec<u8>>> = vec![None; num_chunks];
            let mut ok_all = true;
            for r in results {
                match r {
                    Ok((i, data)) => ordered[i] = Some(data),
                    Err(_) => {
                        ok_all = false;
                        break;
                    }
                }
            }
            if ok_all {
                let mut merged = Vec::with_capacity(total as usize);
                for part in ordered.into_iter().flatten() {
                    merged.extend_from_slice(&part);
                }
                if merged.len() as u64 == total {
                    return Ok(merged);
                }
            }
        }
    }

    // Fallback descarga lineal simple
    let resp = client
        .get(url)
        .header("User-Agent", CHROME_UA)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|e| format!("Error iniciando descarga: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Descarga rechazada: HTTP {}", resp.status()));
    }
    resp.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| format!("Error leyendo audio: {e}"))
}

async fn probe_content_length(client: &Client, url: &str) -> Option<u64> {
    let resp = client
        .get(url)
        .header("Range", "bytes=0-0")
        .header("User-Agent", CHROME_UA)
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .ok()?;
    if let Some(cr) = resp
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
    {
        if let Some(total_str) = cr.rsplit('/').next() {
            if let Ok(total) = total_str.trim().parse::<u64>() {
                return Some(total);
            }
        }
    }
    resp.headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
}

async fn fetch_range_with_retry(
    client: &Client,
    url: &str,
    start: u64,
    end: u64,
) -> Result<Vec<u8>, String> {
    let range_val = format!("bytes={start}-{end}");
    for attempt in 0..2 {
        if let Ok(resp) = client
            .get(url)
            .header("Range", &range_val)
            .header("User-Agent", CHROME_UA)
            .timeout(Duration::from_secs(12))
            .send()
            .await
        {
            let code = resp.status().as_u16();
            if code == 206 || code == 200 {
                if let Ok(b) = resp.bytes().await {
                    return Ok(b.to_vec());
                }
            }
        }
        if attempt == 0 {
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
    }
    Err(format!("Fallo descargando segmento {range_val}"))
}

/// Obtiene bytes de carátula desde URL remota, proxy local o fallback de YouTube.
async fn fetch_cover_bytes(
    client: &Client,
    db: &Database,
    cover_opt: Option<&str>,
    video_id_opt: Option<&str>,
) -> Option<(Vec<u8>, MimeType)> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(c) = cover_opt {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            // Resolver carátulas locales servidas por el proxy (0 ms disco)
            if let Some(idx) = trimmed.find("/cover/") {
                let name = &trimmed[idx + 7..];
                let p = db.covers_dir.join(name);
                if let Ok(bytes) = tokio::fs::read(&p).await {
                    if !bytes.is_empty() {
                        let mime = detect_image_mime(&bytes);
                        return Some((bytes, mime));
                    }
                }
            } else if let Some(idx) = trimmed.find("/local?p=") {
                let b64 = trimmed[idx + 9..].split('&').next().unwrap_or("");
                if let Ok(dec) = URL_SAFE_NO_PAD.decode(b64.as_bytes()) {
                    if let Ok(fp) = String::from_utf8(dec) {
                        if let Ok(bytes) = tokio::fs::read(&fp).await {
                            if !bytes.is_empty() {
                                let mime = detect_image_mime(&bytes);
                                return Some((bytes, mime));
                            }
                        }
                    }
                }
            } else if Path::new(trimmed).exists() {
                if let Ok(bytes) = tokio::fs::read(trimmed).await {
                    if !bytes.is_empty() {
                        let mime = detect_image_mime(&bytes);
                        return Some((bytes, mime));
                    }
                }
            } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                candidates.push(trimmed.to_string());
            }
        }
    }
    if let Some(vid) = video_id_opt {
        if !vid.trim().is_empty() {
            candidates.push(format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", vid.trim()));
            candidates.push(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", vid.trim()));
        }
    }

    for url in candidates {
        if let Ok(resp) = client
            .get(&url)
            .header("User-Agent", CHROME_UA)
            .timeout(Duration::from_secs(5))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(b) = resp.bytes().await {
                    if b.len() > 1024 {
                        let bytes = b.to_vec();
                        let mime = detect_image_mime(&bytes);
                        return Some((bytes, mime));
                    }
                }
            }
        }
    }
    None
}

fn detect_image_mime(bytes: &[u8]) -> MimeType {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        MimeType::Png
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        MimeType::Unknown("image/webp".to_string())
    } else {
        MimeType::Jpeg
    }
}

fn format_lyrics_for_tag(lyr: &LyricsResponse) -> Option<String> {
    if lyr.synced && !lyr.lines.is_empty() {
        let mut out = String::new();
        for ln in &lyr.lines {
            let mins = (ln.time / 60.0).floor() as u32;
            let secs = ln.time - (mins as f64 * 60.0);
            out.push_str(&format!("[{:02}:{:05.2}] {}\n", mins, secs, ln.text.trim()));
        }
        if !out.trim().is_empty() {
            return Some(out);
        }
    }
    lyr.plain
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Comprueba si un archivo de audio ya tiene metadatos básicos (título + carátula).
fn file_has_embedded_metadata(path: &Path) -> bool {
    let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) else {
        return false;
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return false;
    };
    let has_title = tag.title().map(|t| !t.trim().is_empty()).unwrap_or(false);
    let has_artist = tag.artist().map(|a| !a.trim().is_empty()).unwrap_or(false);
    let has_cover = !tag.pictures().is_empty();
    has_title && has_artist && has_cover
}

/// Incrusta Título, Artista, Álbum, Carátula HD y Letras (LRC/texto) en el archivo de audio usando `lofty` (<5 ms).
pub fn embed_audio_metadata(
    path: &Path,
    title: &str,
    artist: &str,
    album: &str,
    cover: Option<(Vec<u8>, MimeType)>,
    lyrics_text: Option<&str>,
) -> Result<(), String> {
    let mut tagged_file = Probe::open(path)
        .map_err(|e| format!("Probe open error: {e}"))?
        .read()
        .map_err(|e| format!("Probe read error: {e}"))?;

    let tag_type = tagged_file.primary_tag_type();
    if tagged_file.primary_tag_mut().is_none() {
        tagged_file.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged_file
        .primary_tag_mut()
        .ok_or_else(|| "No se pudo inicializar etiqueta de audio".to_string())?;

    if !title.trim().is_empty() {
        tag.set_title(title.trim().to_string());
    }
    if !artist.trim().is_empty() {
        tag.set_artist(artist.trim().to_string());
    }
    let clean_album = album.trim();
    if !clean_album.is_empty() {
        tag.set_album(clean_album.to_string());
    } else if !title.trim().is_empty() {
        tag.set_album(title.trim().to_string());
    }
    if let Some(lyr) = lyrics_text {
        if !lyr.trim().is_empty() {
            tag.insert_text(ItemKey::Lyrics, lyr.to_string());
        }
    }
    if let Some((img_bytes, mime)) = cover {
        if !img_bytes.is_empty() {
            tag.remove_picture_type(PictureType::CoverFront);
            tag.push_picture(Picture::new_unchecked(
                PictureType::CoverFront,
                Some(mime),
                None,
                img_bytes,
            ));
        }
    }

    tagged_file
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| format!("Error guardando metadatos: {e}"))
}

/// Descarga ultrarrápida (paralela ~0.3 s) + incrusta Título, Artista, Álbum, Carátula HD y Letras sincronizadas.
/// Si ya existía en disco sin metadatos (descarga antigua), los incrusta automáticamente.
pub async fn download_track_offline(
    db: &Database,
    yt: &YouTubeEngine,
    proxy: &ProxyState,
    proxy_port: u16,
    track: &Track,
) -> Result<String, String> {
    // 1. Revisar si ya existe descargada en disco
    if let Some((existing, _, ytid)) =
        db.find_local_download(&track.artist, &track.title, track.video_id.as_deref())
    {
        let ex_path = Path::new(&existing);
        if ex_path.exists() {
            if !file_has_embedded_metadata(ex_path) {
                let (cover_res, lyr_res) = tokio::join!(
                    fetch_cover_bytes(
                        &yt.client,
                        db,
                        track.cover.as_deref(),
                        ytid.as_deref().or(track.video_id.as_deref()),
                    ),
                    lyrics::fetch_lyrics(&yt.client, &track.title, &track.artist, track.duration_seconds)
                );
                let lyr_str = lyr_res.ok().and_then(|l| format_lyrics_for_tag(&l));
                let p_buf = ex_path.to_path_buf();
                let title = track.title.clone();
                let artist = track.artist.clone();
                let album = track.album.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    embed_audio_metadata(&p_buf, &title, &artist, &album, cover_res, lyr_str.as_deref())
                })
                .await;
            }
            return Ok(existing);
        }
    }

    // 2. Resolver stream directo (priorizando AAC-LC .m4a para incrustar carátula y letras con lofty en Windows y Linux)
    let resolved = yt
        .resolve_stream_with_codec(db, proxy, proxy_port, track, false, Some("aac"))
        .await?;
    let raw_url = resolved
        .raw_url
        .ok_or_else(|| "La pista ya es local o no tiene stream remoto".to_string())?;

    let ext = if raw_url.contains("mime=audio%2Fwebm") || raw_url.contains("audio/webm") {
        "webm"
    } else {
        "m4a"
    };

    let vid_ref = resolved.video_id.as_deref().or(track.video_id.as_deref());

    // 3. Descargar audio en paralelo (4×512KB ~250 ms) + carátula HD + letras LRCLIB AL MISMO TIEMPO!
    let (audio_res, cover_res, lyr_res) = tokio::join!(
        download_url_fast(&yt.client, &raw_url),
        fetch_cover_bytes(&yt.client, db, track.cover.as_deref(), vid_ref),
        lyrics::fetch_lyrics(&yt.client, &track.title, &track.artist, track.duration_seconds)
    );
    let audio_bytes = audio_res?;
    let lyr_str = lyr_res.ok().and_then(|l| format_lyrics_for_tag(&l));

    let filename = format!(
        "{} - {}.{}",
        sanitize_filename(&track.artist),
        sanitize_filename(&track.title),
        ext
    );
    let dest = db.downloads_dir.join(&filename);
    tokio::fs::write(&dest, &audio_bytes)
        .await
        .map_err(|e| format!("Error guardando archivo descargado: {e}"))?;

    // 4. Incrustar metadatos completos (Título, Artista, Álbum, Carátula HD y Letras LRC) vía lofty
    if ext != "webm" {
        let dest_clone = dest.clone();
        let title = track.title.clone();
        let artist = track.artist.clone();
        let album = track.album.clone();
        let _ = tokio::task::spawn_blocking(move || {
            embed_audio_metadata(
                &dest_clone,
                &title,
                &artist,
                &album,
                cover_res,
                lyr_str.as_deref(),
            )
        })
        .await;
    }

    let dest_str = dest.to_string_lossy().to_string();
    let dl_id = format!("dl_{}", normalize_key(&track.artist, &track.title));
    db.save_download(
        &dl_id,
        &track.title,
        &track.artist,
        &track.album,
        track.duration_seconds,
        track.cover.as_deref(),
        &dest_str,
        resolved.video_id.as_deref(),
        &ext.to_uppercase(),
    )?;

    Ok(dest_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_fast_download_and_tags() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let client = Client::builder().build().unwrap();
            let yt = YouTubeEngine::new(client.clone());
            let db = Database::open().expect("db");
            let (port, proxy) = crate::stream_proxy::start_local_audio_server(db.covers_dir.clone(), client.clone())
                .await
                .expect("proxy");

            let track = Track {
                id: "test_dl_tag".into(),
                title: "Hold me baby,kiss!kiss!kiss!".into(),
                artist: "THE DO DO DO's".into(),
                album: "Hold me baby,kiss!kiss!kiss!".into(),
                duration_seconds: 297.0,
                cover: Some("https://i.scdn.co/image/ab67616d0000b273c3c94872e83c02b3617e2725".into()),
                file_path: None,
                folder_id: None,
                is_online: true,
                is_spotify: false,
                is_download: false,
                video_id: Some("gGZ_zZsije8".into()),
                source: Some("YouTube Music".into()),
                format: None,
                play_count: 0,
                added_at: None,
            };

            let t0 = Instant::now();
            let resolved = yt
                .resolve_stream_with_codec(&db, &proxy, port, &track, true, Some("aac"))
                .await
                .expect("resolve");
            let raw_url = resolved.raw_url.expect("raw_url");
            let t1 = Instant::now();
            let (audio_res, cover_res, lyr_res) = tokio::join!(
                download_url_fast(&client, &raw_url),
                fetch_cover_bytes(&client, &db, track.cover.as_deref(), Some("gGZ_zZsije8")),
                lyrics::fetch_lyrics(&client, &track.title, &track.artist, track.duration_seconds)
            );
            let audio_bytes = audio_res.expect("download_url_fast");
            let dl_ms = t1.elapsed().as_millis();
            println!("[DL_TEST] resolve={}ms, download={}ms, bytes={}, has_cover={}, has_lyrics={}",
                t0.elapsed().as_millis(), dl_ms, audio_bytes.len(), cover_res.is_some(), lyr_res.is_ok());

            let tmp_path = std::env::temp_dir().join("solarhaze_tag_verify.m4a");
            std::fs::write(&tmp_path, &audio_bytes).expect("write tmp");
            let lyr_str = lyr_res.ok().and_then(|l| format_lyrics_for_tag(&l));
            let tag_res = embed_audio_metadata(
                &tmp_path,
                &track.title,
                &track.artist,
                &track.album,
                cover_res,
                lyr_str.as_deref(),
            );
            println!("[TAG_WRITE_RESULT] {:?}", tag_res);
            assert!(tag_res.is_ok(), "embed_audio_metadata failed: {:?}", tag_res);

            // Leer de vuelta con lofty para confirmar que título, artista, álbum, carátula y letra quedaron incrustados!
            let readback = Probe::open(&tmp_path).expect("probe").read().expect("read");
            let tag = readback.primary_tag().expect("primary_tag");
            println!("[TAG_READBACK] title={:?}, artist={:?}, album={:?}, pictures={}, lyrics_len={}",
                tag.title(),
                tag.artist(),
                tag.album(),
                tag.pictures().len(),
                tag.get_string(&ItemKey::Lyrics).map(|s| s.len()).unwrap_or(0)
            );
            assert_eq!(tag.title().as_deref(), Some("Hold me baby,kiss!kiss!kiss!"));
            assert_eq!(tag.artist().as_deref(), Some("THE DO DO DO's"));
            assert!(!tag.pictures().is_empty(), "No cover art embedded!");
            assert!(tag.get_string(&ItemKey::Lyrics).map(|s| s.len()).unwrap_or(0) > 50, "No lyrics embedded!");
            let _ = std::fs::remove_file(&tmp_path);
        });
    }
}
