use crate::db::{strip_edition_tags, Database};
use crate::models::{LyricsLine, LyricsResponse, TranslatedLyricLine, TranslatedLyricsResponse};
use futures_util::future::join_all;
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::Duration;

fn norm_lyric_text(s: &str) -> String {
    s.replace('\u{a0}', " ")
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Valida estrictamente un candidato LRCLIB frente a título, artista y duración solicitados (SH-02).
/// Impide que LRCLIB Search asocie la letra de otra canción (ej. "Hold me baby" al reproducir "MIRACLE").
pub(crate) fn score_lrclib_candidate(
    cand: &Value,
    target_title: &str,
    target_artist: &str,
    target_duration: f64,
) -> Option<(i32, bool)> {
    let cand_title = cand
        .get("trackName")
        .or_else(|| cand.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let cand_artist = cand
        .get("artistName")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if cand_title.is_empty() {
        return None;
    }

    let has_synced = cand
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_plain = cand
        .get("plainLyrics")
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if !has_synced && !has_plain {
        return None;
    }

    // 1. Validación estricta de título (normalizado y sin tags de edición)
    let nt_raw = norm_lyric_text(target_title);
    let nt_base = norm_lyric_text(&strip_edition_tags(target_title));
    let ct_raw = norm_lyric_text(cand_title);
    let ct_base = norm_lyric_text(&strip_edition_tags(cand_title));
    if nt_base.is_empty() || ct_base.is_empty() {
        return None;
    }

    let title_score: i32 = if ct_raw == nt_raw || ct_base == nt_base {
        200
    } else {
        let nt_words: Vec<&str> = nt_base.split_whitespace().collect();
        let ct_words: Vec<&str> = ct_base.split_whitespace().collect();
        if nt_words.is_empty() || ct_words.is_empty() {
            return None;
        }
        let shared = nt_words.iter().filter(|w| ct_words.contains(w)).count();
        let max_len = nt_words.len().max(ct_words.len());
        let ratio = shared as f64 / max_len as f64;
        if ratio >= 0.85 {
            150
        } else if ratio >= 0.65 && nt_words.len() >= 3 {
            100
        } else {
            return None;
        }
    };

    // 2. Validación estricta de artista (no aceptar canciones homónimas de otro artista)
    let na = norm_lyric_text(target_artist);
    let ca = norm_lyric_text(cand_artist);
    let artist_score: i32 = if na.is_empty() {
        20
    } else if ca.is_empty() {
        return None;
    } else if ca == na {
        160
    } else {
        // Permitir coincidencia de artista principal en colaboraciones ("A, B" vs "A") preservando nombres enteros como "Um, Jennifer?"
        let na_compact: String = na.chars().filter(|c| !c.is_whitespace()).collect();
        let ca_compact: String = ca.chars().filter(|c| !c.is_whitespace()).collect();
        if na_compact == ca_compact {
            155
        } else {
            let target_parts: Vec<String> = target_artist
                .split([';', '&'])
                .flat_map(|p| p.split(" feat. "))
                .flat_map(|p| p.split(" ft. "))
                .map(norm_lyric_text)
                .filter(|s| !s.is_empty())
                .collect();
            let cand_parts: Vec<String> = cand_artist
                .split([';', '&'])
                .flat_map(|p| p.split(" feat. "))
                .flat_map(|p| p.split(" ft. "))
                .map(norm_lyric_text)
                .filter(|s| !s.is_empty())
                .collect();
            let exact_part = target_parts.iter().any(|tp| cand_parts.iter().any(|cp| cp == tp));
            let comma_primary_match = {
                let tp0 = norm_lyric_text(target_artist.split(',').next().unwrap_or(""));
                let cp0 = norm_lyric_text(cand_artist.split(',').next().unwrap_or(""));
                !tp0.is_empty()
                    && tp0.chars().count() >= 4
                    && (cp0 == tp0 || ca == tp0 || na == cp0)
                    && !target_artist.contains('?')
                    && !cand_artist.contains('?')
            };
            if exact_part || comma_primary_match {
                110
            } else {
                return None;
            }
        }
    };

    // 3. Validación de duración compatible (SH-02: rechazar desajustes grandes, exigir <= 5s para sincronización confirmada)
    let cand_dur = cand.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mut dur_score: i32 = 0;
    let mut sync_compatible = has_synced;
    if target_duration > 10.0 && cand_dur > 10.0 {
        let diff = (cand_dur - target_duration).abs();
        if diff <= 2.5 {
            dur_score = 90;
        } else if diff <= 5.0 {
            dur_score = 50;
        } else if diff <= 12.0 {
            dur_score = -20;
            sync_compatible = false; // No fingir sincronización exacta si difiere >5 s
        } else {
            return None;
        }
    } else if target_duration <= 10.0 {
        // Sin duración de referencia fiable, conservar synced solo si es coincidencia exacta de título y artista
        sync_compatible = has_synced && title_score >= 200 && artist_score >= 150;
    }

    let sync_bonus = if sync_compatible { 35 } else { 0 };
    Some((title_score + artist_score + dur_score + sync_bonus, sync_compatible))
}

fn build_lyrics_response(cand: &Value, sync_allowed: bool, source_prefix: &str) -> Option<LyricsResponse> {
    let plain_opt = cand
        .get("plainLyrics")
        .and_then(|s| s.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty());

    if sync_allowed {
        if let Some(synced) = cand.get("syncedLyrics").and_then(|s| s.as_str()) {
            let lines = parse_lrc(synced);
            if !lines.is_empty() {
                return Some(LyricsResponse {
                    synced: true,
                    lines,
                    plain: plain_opt,
                    source: format!("{source_prefix} (Synced)"),
                });
            }
        }
    }

    if let Some(plain) = plain_opt {
        let lines: Vec<LyricsLine> = plain
            .lines()
            .map(|l| LyricsLine {
                time: 0.0,
                text: l.to_string(),
            })
            .collect();
        if !lines.is_empty() {
            return Some(LyricsResponse {
                synced: false,
                lines,
                plain: Some(plain),
                source: source_prefix.to_string(),
            });
        }
    }

    // Si solo había syncedLyrics pero la duración no garantizaba sincronía exacta, degradar a texto plano honesto
    if let Some(synced) = cand.get("syncedLyrics").and_then(|s| s.as_str()) {
        let parsed = parse_lrc(synced);
        if !parsed.is_empty() {
            let plain_text = parsed
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let plain_lines = parsed
                .into_iter()
                .map(|l| LyricsLine {
                    time: 0.0,
                    text: l.text,
                })
                .collect();
            return Some(LyricsResponse {
                synced: false,
                lines: plain_lines,
                plain: Some(plain_text),
                source: format!("{source_prefix} (Plain)"),
            });
        }
    }

    None
}

pub(crate) fn pick_best_lrclib_candidate(
    candidates: &[Value],
    target_title: &str,
    target_artist: &str,
    target_duration: f64,
    source_prefix: &str,
) -> Option<LyricsResponse> {
    let mut best: Option<(i32, bool, &Value)> = None;
    for cand in candidates {
        if let Some((score, sync_ok)) =
            score_lrclib_candidate(cand, target_title, target_artist, target_duration)
        {
            if best.map(|(bs, _, _)| score > bs).unwrap_or(true) {
                best = Some((score, sync_ok, cand));
            }
        }
    }
    let (_, sync_ok, winner) = best?;
    build_lyrics_response(winner, sync_ok, source_prefix)
}

pub async fn fetch_lyrics(
    client: &Client,
    title: &str,
    artist: &str,
    duration_seconds: f64,
) -> Result<LyricsResponse, String> {
    let clean_title = title.trim();
    let clean_artist = artist.trim();
    if clean_title.is_empty() {
        return Err("Empty title".into());
    }
    let ua = format!("SolarHaze/{}", env!("CARGO_PKG_VERSION"));

    // 1. LRCLIB exact endpoint /api/get (validando también la respuesta directa!)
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
        .header("User-Agent", &ua)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if let Some((_, sync_ok)) =
                    score_lrclib_candidate(&v, clean_title, clean_artist, duration_seconds)
                {
                    if let Some(res) = build_lyrics_response(&v, sync_ok, "LRCLIB") {
                        return Ok(res);
                    }
                }
            }
        }
    }

    // 2. Búsqueda estructurada LRCLIB /api/search?track_name=...&artist_name=...
    let base_title = strip_edition_tags(clean_title);
    let structured_url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        urlencoding::encode(&base_title),
        urlencoding::encode(clean_artist)
    );
    if let Ok(resp) = client
        .get(&structured_url)
        .header("User-Agent", &ua)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(arr) = resp.json::<Vec<Value>>().await {
                if let Some(res) = pick_best_lrclib_candidate(
                    &arr,
                    clean_title,
                    clean_artist,
                    duration_seconds,
                    "LRCLIB Search",
                ) {
                    return Ok(res);
                }
            }
        }
    }

    // 3. Fallback /api/search?q=... estrictamente validado (si ninguno coincide, devolver error honesto)
    let search_url = format!(
        "https://lrclib.net/api/search?q={}",
        urlencoding::encode(&format!("{base_title} {clean_artist}").trim())
    );
    if let Ok(resp) = client
        .get(&search_url)
        .header("User-Agent", &ua)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(arr) = resp.json::<Vec<Value>>().await {
                if let Some(res) = pick_best_lrclib_candidate(
                    &arr,
                    clean_title,
                    clean_artist,
                    duration_seconds,
                    "LRCLIB Search",
                ) {
                    return Ok(res);
                }
            }
        }
    }

    Err("No verified lyrics found for this song".into())
}

/// Parser LRC robusto (SH-08): soporta múltiples timestamps por línea (`[00:10.50][00:20.00] texto`),
/// cabecera `[offset:±ms]` y ordenamiento estable por tiempo ascendente.
pub fn parse_lrc(raw: &str) -> Vec<LyricsLine> {
    let re_offset = match Regex::new(r"(?i)^\s*\[offset\s*:\s*([+-]?\d+)\s*\]") {
        Ok(r) => r,
        Err(_) => return vec![],
    };
    let re_tag = match Regex::new(r"\[(\d+):(\d+(?:\.\d+)?)\]") {
        Ok(r) => r,
        Err(_) => return vec![],
    };

    let mut offset_sec = 0.0f64;
    for line in raw.lines() {
        if let Some(c) = re_offset.captures(line) {
            if let Some(ms) = c.get(1).and_then(|x| x.as_str().parse::<f64>().ok()) {
                offset_sec = ms / 1000.0;
                break;
            }
        }
    }

    let mut indexed_lines: Vec<(f64, usize, String)> = Vec::new();
    let mut seq = 0usize;
    for line in raw.lines() {
        let mut times: Vec<f64> = Vec::new();
        let mut last_end = 0usize;
        for cap in re_tag.captures_iter(line) {
            let m: f64 = cap.get(1).and_then(|x| x.as_str().parse().ok()).unwrap_or(0.0);
            let s: f64 = cap.get(2).and_then(|x| x.as_str().parse().ok()).unwrap_or(0.0);
            let t = (m * 60.0 + s + offset_sec).max(0.0);
            times.push(t);
            if let Some(full) = cap.get(0) {
                last_end = full.end();
            }
        }
        if times.is_empty() {
            continue;
        }
        let text = line[last_end..].trim().to_string();
        for t in times {
            indexed_lines.push((t, seq, text.clone()));
            seq += 1;
        }
    }

    indexed_lines.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });

    indexed_lines
        .into_iter()
        .map(|(time, _, text)| LyricsLine { time, text })
        .collect()
}

/// Detecta escritura japonesa exclusiva (Hiragana / Katakana).
pub fn contains_japanese_kana(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9D))
}

/// Detecta escritura coreana (Hangul).
pub fn contains_hangul(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F))
}

/// Detecta ideogramas Han (Kanji / Hanzi).
pub fn contains_han(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF))
}

/// Determina si una línea concreta debe mostrar romanización (SH-08):
/// NUNCA romaniza líneas en inglés/latín; solo líneas con kana japonés (o kanji cuando la canción es japonesa confirmada,
/// nunca confundiendo chino o coreano con japonés).
pub fn line_needs_japanese_romaji(line: &str, song_is_japanese: bool) -> bool {
    if contains_japanese_kana(line) {
        return true;
    }
    song_is_japanese && contains_han(line) && !contains_hangul(line)
}

pub fn detect_song_is_japanese(lines: &[LyricsLine], detected_lang: &str) -> bool {
    let any_kana = lines.iter().any(|l| contains_japanese_kana(&l.text));
    let any_hangul = lines.iter().any(|l| contains_hangul(&l.text));
    if any_kana {
        return true;
    }
    if any_hangul {
        return false;
    }
    let any_han = lines.iter().any(|l| contains_han(&l.text));
    any_han && detected_lang.eq_ignore_ascii_case("ja")
}

fn compute_lyrics_fingerprint(lines: &[LyricsLine]) -> String {
    let mut hasher = Sha256::new();
    for l in lines {
        hasher.update(format!("{:.2}|{}\n", l.time, l.text.trim()).as_bytes());
    }
    let digest = hasher.finalize();
    digest.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

async fn translate_single_line(
    client: &Client,
    line: &str,
    target_lang: &str,
    source_hint: &str,
) -> (String, String, String) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return (String::new(), String::new(), "und".into());
    }
    let url = format!(
        "https://clients5.google.com/translate_a/single?client=dict-chrome-ex&sl={}&tl={}&dt=t&dt=rm&q={}",
        urlencoding::encode(source_hint),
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
    source_hint: &str,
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
        "https://clients5.google.com/translate_a/single?client=dict-chrome-ex&sl={}&tl={}&dt=t&dt=rm&q={}",
        urlencoding::encode(source_hint),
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
        .map(|line| translate_single_line(client, line, target_lang, source_hint));
    join_all(futs).await
}

/// Traduce y romaniza (Romaji estrictamente en líneas japonesas reales) en paralelo y cachea con clave v2 (hash de contenido).
pub async fn translate_and_romanize_lyrics(
    client: &Client,
    db: &Database,
    track_key: &str,
    lines: &[LyricsLine],
    target_lang: &str,
) -> Result<TranslatedLyricsResponse, String> {
    if lines.is_empty() {
        return Err("No lines to translate".into());
    }
    let lang = if target_lang.trim().is_empty() {
        "es"
    } else {
        target_lang.trim()
    };

    // Caché v2: incluye hash SHA-256 del contenido y timestamps para nunca devolver traducción de otra letra con igual nº de líneas (SH-02).
    let content_fp = compute_lyrics_fingerprint(lines);
    let cache_key = format!("v2::{}::{}::{}", track_key.trim(), lang, content_fp);

    if !track_key.trim().is_empty() {
        if let Some(cached_json) = db.get_cached_lyrics_translation(&cache_key) {
            if let Ok(parsed) = serde_json::from_str::<TranslatedLyricsResponse>(&cached_json) {
                if parsed.lines.len() == lines.len() {
                    return Ok(parsed);
                }
            }
        }
    }

    let any_kana = lines.iter().any(|l| contains_japanese_kana(&l.text));
    let texts: Vec<String> = lines.iter().map(|l| l.text.trim().to_string()).collect();

    // Traducir en bloques con detección automática para respetar canciones bilingües (ej. japonés + inglés en Shinju)
    let chunk_futs = texts
        .chunks(15)
        .map(|chunk| translate_chunk(client, chunk, lang, "auto"));
    let flat_results: Vec<(String, String, String)> = join_all(chunk_futs)
        .await
        .into_iter()
        .flatten()
        .collect();

    let mut dominant_lang = if any_kana {
        "ja".to_string()
    } else {
        "und".to_string()
    };
    for (_, _, det) in &flat_results {
        if dominant_lang == "und" && !det.is_empty() && det != "und" {
            dominant_lang = det.clone();
            break;
        }
    }
    let is_japanese = detect_song_is_japanese(lines, &dominant_lang);

    // Si alguna línea japonesa en una canción mixta no recibió romaji porque el bloque fue detectado como inglés,
    // solicitar romaji específicamente con sl=ja solo para esas líneas japonesas.
    let mut enriched = Vec::with_capacity(lines.len());
    let mut missing_jp_romaji: Vec<(usize, String)> = Vec::new();

    for (idx, orig_line) in lines.iter().enumerate() {
        let (tr, rm, _) = flat_results
            .get(idx)
            .cloned()
            .unwrap_or_else(|| (orig_line.text.clone(), String::new(), "und".into()));
        let orig_trim = orig_line.text.trim().to_string();
        let wants_romaji = line_needs_japanese_romaji(&orig_trim, is_japanese);

        let clean_rm = if wants_romaji
            && !rm.trim().is_empty()
            && rm.trim().to_lowercase() != orig_trim.to_lowercase()
        {
            rm.trim().to_string()
        } else {
            if wants_romaji && !orig_trim.is_empty() {
                missing_jp_romaji.push((idx, orig_trim.clone()));
            }
            String::new()
        };

        enriched.push(TranslatedLyricLine {
            time: orig_line.time,
            original: orig_trim.clone(),
            translation: if tr.trim().is_empty() { orig_trim } else { tr },
            romaji: clean_rm,
        });
    }

    if !missing_jp_romaji.is_empty() {
        let jp_only: Vec<String> = missing_jp_romaji.iter().map(|(_, s)| s.clone()).collect();
        let jp_res = translate_chunk(client, &jp_only, lang, "ja").await;
        for ((orig_idx, orig_text), (jp_tr, jp_rm, _)) in
            missing_jp_romaji.into_iter().zip(jp_res.into_iter())
        {
            if let Some(slot) = enriched.get_mut(orig_idx) {
                if !jp_rm.trim().is_empty() && jp_rm.trim().to_lowercase() != orig_text.to_lowercase()
                {
                    slot.romaji = jp_rm.trim().to_string();
                }
                if slot.translation.to_lowercase() == orig_text.to_lowercase() && !jp_tr.trim().is_empty() {
                    slot.translation = jp_tr.trim().to_string();
                }
            }
        }
    }

    let resp = TranslatedLyricsResponse {
        track_key: track_key.to_string(),
        source_lang: dominant_lang.clone(),
        target_lang: lang.to_string(),
        is_japanese,
        lines: enriched,
    };

    if !track_key.trim().is_empty() {
        if let Ok(json_str) = serde_json::to_string(&resp) {
            db.save_cached_lyrics_translation(&cache_key, &dominant_lang, lang, &json_str);
        }
    }

    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_lrclib_rejects_wrong_song_miracle_vs_hold_me_baby() {
        let wrong_song = json!({
            "trackName": "Hold me baby,kiss!kiss!kiss!",
            "artistName": "THE DO DO DO's",
            "duration": 297.0,
            "syncedLyrics": "[00:05.00] 真夏の日差し避けるように"
        });
        assert!(
            score_lrclib_candidate(&wrong_song, "MIRACLE", "THE DO DO DO's", 210.0).is_none(),
            "Must reject completely different song title by same artist"
        );

        let wrong_artist = json!({
            "trackName": "MIRACLE",
            "artistName": "Some Other Band",
            "duration": 210.0,
            "syncedLyrics": "[00:05.00] Some other lyrics"
        });
        assert!(
            score_lrclib_candidate(&wrong_artist, "MIRACLE", "THE DO DO DO's", 210.0).is_none(),
            "Must reject same title by different artist"
        );

        let wrong_duration = json!({
            "trackName": "MIRACLE",
            "artistName": "THE DO DO DO's",
            "duration": 380.0,
            "syncedLyrics": "[00:05.00] Live 6 minute version"
        });
        assert!(
            score_lrclib_candidate(&wrong_duration, "MIRACLE", "THE DO DO DO's", 210.0).is_none(),
            "Must reject incompatible duration (>12s drift)"
        );

        let valid_exact = json!({
            "trackName": "MIRACLE",
            "artistName": "THE DO DO DO's",
            "duration": 211.0,
            "syncedLyrics": "[00:05.00] Real miracle lyrics"
        });
        let hit = score_lrclib_candidate(&valid_exact, "MIRACLE", "THE DO DO DO's", 210.0);
        assert!(hit.is_some());
        assert!(hit.unwrap().1, "Within 2.5s should allow synced mode");
    }

    #[test]
    fn test_parse_lrc_multi_timestamp_offset_and_sorting() {
        let raw = "[offset:500]\n[00:20.00][00:10.50]Chorus line\n[00:05.00]First verse\n";
        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "First verse");
        assert!((lines[0].time - 5.5).abs() < 0.01);
        assert_eq!(lines[1].text, "Chorus line");
        assert!((lines[1].time - 11.0).abs() < 0.01);
        assert_eq!(lines[2].text, "Chorus line");
        assert!((lines[2].time - 20.5).abs() < 0.01);
    }

    #[test]
    fn test_romaji_script_detection_no_english_and_no_korean_or_chinese_confusion() {
        let mixed_jp_en = vec![
            LyricsLine { time: 1.0, text: "I fell in love with you in the rain".into() },
            LyricsLine { time: 4.0, text: "真珠みたいに光るよ".into() },
            LyricsLine { time: 8.0, text: "夜明け".into() },
        ];
        assert!(detect_song_is_japanese(&mixed_jp_en, "ja"));
        assert!(!line_needs_japanese_romaji(&mixed_jp_en[0].text, true), "English line must NEVER get Romaji");
        assert!(line_needs_japanese_romaji(&mixed_jp_en[1].text, true), "Japanese kana+kanji line gets Romaji");
        assert!(line_needs_japanese_romaji(&mixed_jp_en[2].text, true), "Kanji line inside Japanese song gets Romaji");

        // Pure Korean song must not be classified as Japanese
        let korean = vec![LyricsLine { time: 1.0, text: "사랑해 너를 기억해".into() }];
        assert!(!detect_song_is_japanese(&korean, "ko"));
        assert!(!line_needs_japanese_romaji(&korean[0].text, false));

        // Pure Chinese song (Han only, detected zh) must not be classified as Japanese
        let chinese = vec![LyricsLine { time: 1.0, text: "我爱你就像老鼠爱大米".into() }];
        assert!(!detect_song_is_japanese(&chinese, "zh"));
        assert!(!line_needs_japanese_romaji(&chinese[0].text, false));
    }

    #[test]
    fn test_lyrics_fingerprint_distinguishes_same_line_count() {
        let a = vec![LyricsLine { time: 1.0, text: "Hold me baby".into() }];
        let b = vec![LyricsLine { time: 1.0, text: "Miracle song".into() }];
        assert_ne!(compute_lyrics_fingerprint(&a), compute_lyrics_fingerprint(&b));
    }
}
