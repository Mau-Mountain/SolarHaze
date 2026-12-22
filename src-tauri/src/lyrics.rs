use crate::db::Database;
use crate::models::{LyricsLine, LyricsResponse, TranslatedLyricLine, TranslatedLyricsResponse};
use futures_util::future::join_all;
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

pub async fn fetch_lyrics(
    client: &Client,
    title: &str,
    artist: &str,
    duration_seconds: f64,
) -> Result<LyricsResponse, String> {
    let clean_title = title.trim();
    let clean_artist = artist.trim();
    if clean_title.is_empty() {
        return Err("Título vacío".into());
    }

    // 1. LRCLIB (letras sincronizadas en milisegundos + planas)
    let mut url = format!(
        "https://lrclib.net/api/get?track_name={}&artist_name={}",
        urlencoding::encode(clean_title),
        urlencoding::encode(clean_artist)
    );
    if duration_seconds > 10.0 {
        url.push_str(&format!("&duration={}", duration_seconds.round() as i64));
    }

    if let Ok(resp) = client
        .get(&url)
        .header("User-Agent", "SolarHaze/1.0")
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if let Some(synced) = v.get("syncedLyrics").and_then(|s| s.as_str()) {
                    let lines = parse_lrc(synced);
                    if !lines.is_empty() {
                        return Ok(LyricsResponse {
                            synced: true,
                            lines,
                            plain: v.get("plainLyrics").and_then(|s| s.as_str()).map(|s| s.to_string()),
                            source: "LRCLIB (Sincronizada)".into(),
                        });
                    }
                }
                if let Some(plain) = v.get("plainLyrics").and_then(|s| s.as_str()) {
                    if !plain.trim().is_empty() {
                        return Ok(LyricsResponse {
                            synced: false,
                            lines: plain
                                .lines()
                                .map(|l| LyricsLine {
                                    time: 0.0,
                                    text: l.to_string(),
                                })
                                .collect(),
                            plain: Some(plain.to_string()),
                            source: "LRCLIB".into(),
                        });
                    }
                }
            }
        }
    }

    // 2. Fallback búsqueda LRCLIB /api/search
    let search_url = format!(
        "https://lrclib.net/api/search?q={}",
        urlencoding::encode(&format!("{clean_title} {clean_artist}"))
    );
    if let Ok(resp) = client
        .get(&search_url)
        .header("User-Agent", "SolarHaze/1.0")
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if let Ok(arr) = resp.json::<Vec<Value>>().await {
            if let Some(first) = arr.first() {
                if let Some(synced) = first.get("syncedLyrics").and_then(|s| s.as_str()) {
                    let lines = parse_lrc(synced);
                    if !lines.is_empty() {
                        return Ok(LyricsResponse {
                            synced: true,
                            lines,
                            plain: first.get("plainLyrics").and_then(|s| s.as_str()).map(|s| s.to_string()),
                            source: "LRCLIB Search (Sincronizada)".into(),
                        });
                    }
                }
                if let Some(plain) = first.get("plainLyrics").and_then(|s| s.as_str()) {
                    if !plain.trim().is_empty() {
                        return Ok(LyricsResponse {
                            synced: false,
                            lines: plain
                                .lines()
                                .map(|l| LyricsLine {
                                    time: 0.0,
                                    text: l.to_string(),
                                })
                                .collect(),
                            plain: Some(plain.to_string()),
                            source: "LRCLIB Search".into(),
                        });
                    }
                }
            }
        }
    }

    Err("No se encontraron letras para esta canción".into())
}

fn parse_lrc(raw: &str) -> Vec<LyricsLine> {
    let re = match Regex::new(r"\[(\d+):(\d+(?:\.\d+)?)\]\s*(.*)") {
        Ok(r) => r,
        Err(_) => return vec![],
    };
    let mut lines = Vec::new();
    for line in raw.lines() {
        if let Some(c) = re.captures(line) {
            let m: f64 = c.get(1).and_then(|x| x.as_str().parse().ok()).unwrap_or(0.0);
            let s: f64 = c.get(2).and_then(|x| x.as_str().parse().ok()).unwrap_or(0.0);
            let text = c.get(3).map(|x| x.as_str().trim()).unwrap_or("").to_string();
            lines.push(LyricsLine {
                time: m * 60.0 + s,
                text,
            });
        }
    }
    lines
}

pub fn contains_cjk_or_kana(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF
        )
    })
}

async fn translate_single_line(client: &Client, line: &str, target_lang: &str) -> (String, String, String) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return (String::new(), String::new(), "und".into());
    }
    let url = format!(
        "https://clients5.google.com/translate_a/single?client=dict-chrome-ex&sl=auto&tl={}&dt=t&dt=rm&q={}",
        urlencoding::encode(target_lang),
        urlencoding::encode(trimmed)
    );
    let Ok(resp) = client
        .get(&url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
        )
        .timeout(Duration::from_secs(6))
        .send()
        .await
    else {
        return (trimmed.to_string(), String::new(), "und".into());
    };
    if !resp.status().is_success() {
        return (trimmed.to_string(), String::new(), "und".into());
    }
    let Ok(data) = resp.json::<Value>().await else {
        return (trimmed.to_string(), String::new(), "und".into());
    };
    let detected = data
        .get(2)
        .and_then(|v| v.as_str())
        .unwrap_or("und")
        .to_string();
    let arr = data.get(0).and_then(|v| v.as_array());
    let mut trans = String::new();
    let mut romaji = String::new();
    if let Some(items) = arr {
        for item in items {
            if let Some(t) = item.get(0).and_then(|v| v.as_str()) {
                trans.push_str(t);
            } else if item.get(0).map(|v| v.is_null()).unwrap_or(false) {
                if let Some(rm) = item.get(3).and_then(|v| v.as_str()) {
                    if !rm.trim().is_empty() {
                        romaji = rm.trim().to_string();
                    }
                }
            }
        }
    }
    if trans.trim().is_empty() {
        trans = trimmed.to_string();
    }
    (trans.trim().to_string(), romaji, detected)
}

async fn translate_chunk(
    client: &Client,
    chunk: &[String],
    target_lang: &str,
) -> Vec<(String, String, String)> {
    if chunk.is_empty() {
        return vec![];
    }
    let joined = chunk
        .iter()
        .map(|s| {
            let t = s.trim();
            if t.is_empty() { " " } else { t }
        })
        .collect::<Vec<_>>()
        .join(" \n___\n ");

    let url = format!(
        "https://clients5.google.com/translate_a/single?client=dict-chrome-ex&sl=auto&tl={}&dt=t&dt=rm&q={}",
        urlencoding::encode(target_lang),
        urlencoding::encode(&joined)
    );

    if let Ok(resp) = client
        .get(&url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
        )
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(data) = resp.json::<Value>().await {
                let detected = data
                    .get(2)
                    .and_then(|v| v.as_str())
                    .unwrap_or("und")
                    .to_string();
                let mut raw_trans = String::new();
                let mut raw_romaji = String::new();
                if let Some(items) = data.get(0).and_then(|v| v.as_array()) {
                    for item in items {
                        if let Some(t) = item.get(0).and_then(|v| v.as_str()) {
                            raw_trans.push_str(t);
                        } else if item.get(0).map(|v| v.is_null()).unwrap_or(false) {
                            if let Some(rm) = item.get(3).and_then(|v| v.as_str()) {
                                raw_romaji.push_str(rm);
                            }
                        }
                    }
                }
                let re_sep = Regex::new(r"\n?\s*___\s*\n?").unwrap();
                let re_rm_sep = Regex::new(r"\s*(?:_\s*_\s*_|___)\s*").unwrap();
                let trans_parts: Vec<String> = re_sep
                    .split(&raw_trans)
                    .map(|s| s.trim().to_string())
                    .collect();
                let rm_parts: Vec<String> = if raw_romaji.trim().is_empty() {
                    vec![]
                } else {
                    re_rm_sep
                        .split(&raw_romaji)
                        .map(|s| s.trim().to_string())
                        .collect()
                };

                if trans_parts.len() == chunk.len()
                    && (rm_parts.is_empty() || rm_parts.len() == chunk.len())
                {
                    return chunk
                        .iter()
                        .enumerate()
                        .map(|(idx, orig)| {
                            let tr = trans_parts.get(idx).cloned().unwrap_or_else(|| orig.clone());
                            let rm = rm_parts.get(idx).cloned().unwrap_or_default();
                            (tr, rm, detected.clone())
                        })
                        .collect();
                }
            }
        }
    }

    // Fallback concurrente línea por línea si el delimitador se alteró
    let futs = chunk
        .iter()
        .map(|line| translate_single_line(client, line, target_lang));
    join_all(futs).await
}

/// Traduce y romaniza (Romaji para japonés/CJK) todas las líneas de la canción en paralelo (<1 s) y cachea en SQLite.
pub async fn translate_and_romanize_lyrics(
    client: &Client,
    db: &Database,
    track_key: &str,
    lines: &[LyricsLine],
    target_lang: &str,
) -> Result<TranslatedLyricsResponse, String> {
    if lines.is_empty() {
        return Err("No hay líneas para traducir".into());
    }
    let lang = if target_lang.trim().is_empty() {
        "es"
    } else {
        target_lang.trim()
    };
    let cache_key = format!("{}::{}::{}", track_key.trim(), lang, lines.len());

    if !track_key.trim().is_empty() {
        if let Some(cached_json) = db.get_cached_lyrics_translation(&cache_key) {
            if let Ok(parsed) = serde_json::from_str::<TranslatedLyricsResponse>(&cached_json) {
                if parsed.lines.len() == lines.len() {
                    return Ok(parsed);
                }
            }
        }
    }

    let any_cjk = lines.iter().any(|l| contains_cjk_or_kana(&l.text));
    let texts: Vec<String> = lines.iter().map(|l| l.text.trim().to_string()).collect();

    let chunk_futs = texts
        .chunks(15)
        .map(|chunk| translate_chunk(client, chunk, lang));
    let flat_results: Vec<(String, String, String)> = join_all(chunk_futs)
        .await
        .into_iter()
        .flatten()
        .collect();

    let mut dominant_lang = if any_cjk {
        "ja".to_string()
    } else {
        "und".to_string()
    };

    let mut enriched = Vec::with_capacity(lines.len());
    for (idx, orig_line) in lines.iter().enumerate() {
        let (tr, rm, det) = flat_results
            .get(idx)
            .cloned()
            .unwrap_or_else(|| (orig_line.text.clone(), String::new(), "und".into()));
        if dominant_lang == "und" && !det.is_empty() && det != "und" {
            dominant_lang = det;
        }
        let orig_trim = orig_line.text.trim().to_string();
        let clean_rm = if !rm.trim().is_empty() && rm.trim().to_lowercase() != orig_trim.to_lowercase() {
            rm.trim().to_string()
        } else {
            String::new()
        };
        enriched.push(TranslatedLyricLine {
            time: orig_line.time,
            original: orig_trim.clone(),
            translation: if tr.trim().is_empty() { orig_trim } else { tr },
            romaji: clean_rm,
        });
    }

    let resp = TranslatedLyricsResponse {
        track_key: track_key.to_string(),
        source_lang: dominant_lang.clone(),
        target_lang: lang.to_string(),
        is_japanese: any_cjk || dominant_lang == "ja",
        lines: enriched,
    };

    if !track_key.trim().is_empty() {
        if let Ok(json_str) = serde_json::to_string(&resp) {
            db.save_cached_lyrics_translation(&cache_key, &dominant_lang, lang, &json_str);
        }
    }

    Ok(resp)
}
