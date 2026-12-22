use crate::db::Database;
use crate::models::Track;
use lofty::prelude::*;
use lofty::probe::Probe;
use sha2::{Digest, Sha256};
use std::path::Path;
use walkdir::WalkDir;

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "wav", "m4a", "ogg", "opus", "aac", "wma"];

fn hash_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    digest.iter().take(12).map(|b| format!("{:02x}", b)).collect()
}

/// Escaneo nativo ultra-rápido en Rust con `walkdir` + `lofty`
pub fn scan_folder(db: &Database, folder_id: i64, folder_path: &str, proxy_port: u16) -> Result<usize, String> {
    let root = Path::new(folder_path);
    if !root.exists() {
        return Err(format!("Carpeta no existe: {folder_path}"));
    }

    let mut batch: Vec<Track> = Vec::new();
    for entry in WalkDir::new(root).follow_links(true).into_iter().flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some(e) => e.to_lowercase(),
            None => continue,
        };
        if !AUDIO_EXTS.contains(&ext.as_str()) {
            continue;
        }

        let path_str = path.to_string_lossy().to_string();
        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Sin título")
            .to_string();

        let mut title = file_stem.clone();
        let mut artist = String::from("Artista Desconocido");
        let mut album = String::from("Biblioteca Local");
        let mut duration_seconds = 0.0f64;
        let mut cover: Option<String> = None;

        if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
            duration_seconds = tagged.properties().duration().as_secs_f64();
            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                if let Some(t) = tag.title() {
                    let s = t.trim();
                    if !s.is_empty() {
                        title = s.to_string();
                    }
                }
                if let Some(a) = tag.artist() {
                    let s = a.trim();
                    if !s.is_empty() {
                        artist = s.to_string();
                    }
                }
                if let Some(al) = tag.album() {
                    let s = al.trim();
                    if !s.is_empty() {
                        album = s.to_string();
                    }
                }
                if let Some(pic) = tag.pictures().first() {
                    let cov_ext = match pic.mime_type() {
                        Some(lofty::picture::MimeType::Png) => "png",
                        Some(lofty::picture::MimeType::Unknown(m)) if m.contains("webp") => "webp",
                        _ => "jpg",
                    };
                    let key = hash_hex(&format!("{artist}::{album}::{title}"));
                    let cov_name = format!("{key}.{cov_ext}");
                    let cov_path = db.covers_dir.join(&cov_name);
                    if !cov_path.exists() {
                        let _ = std::fs::write(&cov_path, pic.data());
                    }
                    if cov_path.exists() {
                        cover = Some(format!("http://127.0.0.1:{proxy_port}/cover/{cov_name}"));
                    }
                }
            }
        }

        // Parsear "Artista - Título" si no había tag de artista
        if artist == "Artista Desconocido" {
            if let Some((a, t)) = file_stem.split_once(" - ") {
                if !a.trim().is_empty() && !t.trim().is_empty() {
                    artist = a.trim().to_string();
                    title = t.trim().to_string();
                }
            }
        }

        batch.push(Track {
            id: format!("loc_{}", hash_hex(&path_str)),
            title,
            artist,
            album,
            duration_seconds,
            cover,
            file_path: Some(path_str),
            folder_id: Some(folder_id),
            is_online: false,
            is_spotify: false,
            is_download: false,
            video_id: None,
            source: Some("Local".into()),
            format: Some(ext.to_uppercase()),
            play_count: 0,
            added_at: None,
        });
    }

    db.upsert_tracks_batch(&batch)
}
