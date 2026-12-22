use crate::db::Database;
use crate::models::{DiagnosticCheck, SelfDiagnosticsReport};
use crate::stream_proxy::find_ffmpeg_binary;
use crate::youtube::YouTubeEngine;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn read_linux_distro() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
            for line in text.lines() {
                if let Some(val) = line.strip_prefix("PRETTY_NAME=") {
                    return Some(val.trim_matches('"').trim().to_string());
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn format_utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let day_secs = secs % 86400;
    let h = day_secs / 3600;
    let m = (day_secs % 3600) / 60;
    let s = day_secs % 60;
    format!("{h:02}:{m:02}:{s:02} UTC")
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Default)]
struct GstreamerProbeResult {
    http: bool,
    opus: bool,
    webm: bool,
    mp4: bool,
    aac: bool,
    wav: bool,
    audio_sink: bool,
}

#[cfg(any(target_os = "linux", test))]
fn classify_gstreamer_so_names(file_names: &[String]) -> GstreamerProbeResult {
    let mut r = GstreamerProbeResult::default();
    for raw in file_names {
        let low = raw.to_lowercase();
        if !low.ends_with(".so") && !low.contains(".so.") {
            continue;
        }
        if low.contains("libgstsoup") {
            r.http = true;
        }
        if low.contains("libgstopus") {
            r.opus = true;
        }
        if low.contains("libgstmatroska") {
            r.webm = true;
        }
        if low.contains("libgstisomp4") {
            r.mp4 = true;
        }
        if low.contains("libgstlibav") || low.contains("libgstfaad") || low.contains("libgstfdkaac") {
            r.aac = true;
        }
        if low.contains("libgstwavparse") {
            r.wav = true;
        }
        if low.contains("libgstpulseaudio")
            || low.contains("libgstpipewire")
            || low.contains("libgstalsa")
            || low.contains("libgstautodetect")
        {
            r.audio_sink = true;
        }
    }
    r
}

#[cfg(any(target_os = "linux", test))]
fn build_gstreamer_diagnostic_check(
    p: &GstreamerProbeResult,
    probe_source: &str,
    elapsed_ms: u128,
) -> DiagnosticCheck {
    let mut missing: Vec<&str> = Vec::new();
    if !p.http {
        missing.push("souphttpsrc");
    }
    if !p.opus {
        missing.push("opusdec");
    }
    if !p.webm {
        missing.push("matroskademux");
    }
    if !p.mp4 {
        missing.push("qtdemux");
    }
    if !p.aac {
        missing.push("avdec_aac/faad");
    }
    if !p.audio_sink {
        missing.push("pulse/pipewire/alsa-sink");
    }

    let opus_ready = p.http && p.opus && p.webm && p.audio_sink;
    let aac_ready = p.http && p.mp4 && p.aac && p.audio_sink;
    let status = if opus_ready && aac_ready {
        "ok"
    } else if opus_ready || aac_ready {
        "warn"
    } else {
        "error"
    };

    DiagnosticCheck {
        id: "linux_gstreamer".into(),
        category: "audio".into(),
        status: status.into(),
        title_es: "Codecs GStreamer (Linux WebKitGTK)".into(),
        title_en: "GStreamer Codecs (Linux WebKitGTK)".into(),
        detail_es: format!(
            "[{probe_source}] HTTP={}, Opus/WebM={}, AAC/MP4={}, WAV={}, Salida={}{}",
            if p.http { "OK" } else { "FALTA" },
            if p.opus && p.webm { "OK" } else { "FALTA" },
            if p.mp4 && p.aac { "OK" } else { "FALTA" },
            if p.wav { "OK" } else { "FALTA" },
            if p.audio_sink { "OK" } else { "FALTA" },
            if missing.is_empty() {
                String::new()
            } else {
                format!(" · Faltan: {}", missing.join(", "))
            }
        ),
        detail_en: format!(
            "[{probe_source}] HTTP={}, Opus/WebM={}, AAC/MP4={}, WAV={}, Sink={}{}",
            if p.http { "OK" } else { "MISSING" },
            if p.opus && p.webm { "OK" } else { "MISSING" },
            if p.mp4 && p.aac { "OK" } else { "MISSING" },
            if p.wav { "OK" } else { "MISSING" },
            if p.audio_sink { "OK" } else { "MISSING" },
            if missing.is_empty() {
                String::new()
            } else {
                format!(" · Missing: {}", missing.join(", "))
            }
        ),
        suggestion_es: if status == "ok" {
            None
        } else {
            Some("Ejecuta en terminal: sudo apt update && sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio ffmpeg && rm -rf ~/.cache/gstreamer-1.0".into())
        },
        suggestion_en: if status == "ok" {
            None
        } else {
            Some("Run in terminal: sudo apt update && sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio ffmpeg && rm -rf ~/.cache/gstreamer-1.0".into())
        },
        latency_ms: Some(elapsed_ms),
    }
}

#[cfg(target_os = "linux")]
async fn check_linux_gstreamer() -> DiagnosticCheck {
    tokio::task::spawn_blocking(move || {
        let t0 = Instant::now();
        let has_plugin = |name: &str| -> bool {
            std::process::Command::new("gst-inspect-1.0")
                .arg(name)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };

        let inspect_exists = std::process::Command::new("gst-inspect-1.0")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if inspect_exists {
            let probe = GstreamerProbeResult {
                http: has_plugin("souphttpsrc"),
                opus: has_plugin("opusdec"),
                webm: has_plugin("matroskademux"),
                mp4: has_plugin("qtdemux"),
                aac: has_plugin("avdec_aac") || has_plugin("faad"),
                wav: has_plugin("wavparse"),
                audio_sink: has_plugin("pulsesink")
                    || has_plugin("pipewiresink")
                    || has_plugin("alsasink")
                    || has_plugin("autoaudiosink"),
            };
            return build_gstreamer_diagnostic_check(&probe, "gst-inspect-1.0", t0.elapsed().as_millis());
        }

        // Respaldo cuando gstreamer1.0-tools no está instalado (común en Linux Mint XFCE):
        // inspeccionar directamente los archivos .so de los directorios GStreamer activos.
        let mut search_dirs: Vec<std::path::PathBuf> = Vec::new();
        for env_key in ["GST_PLUGIN_SYSTEM_PATH_1_0", "GST_PLUGIN_PATH_1_0", "GST_PLUGIN_PATH"] {
            if let Some(val) = std::env::var_os(env_key) {
                for p in std::env::split_paths(&val) {
                    if p.is_dir() && !search_dirs.contains(&p) {
                        search_dirs.push(p);
                    }
                }
            }
        }
        if let Some(appdir) = std::env::var_os("APPDIR") {
            let bundled = std::path::PathBuf::from(appdir).join("usr/lib/gstreamer-1.0");
            if bundled.is_dir() && !search_dirs.contains(&bundled) {
                search_dirs.push(bundled);
            }
        }
        for std_dir in [
            "/usr/lib/x86_64-linux-gnu/gstreamer-1.0",
            "/usr/lib/aarch64-linux-gnu/gstreamer-1.0",
            "/usr/lib/gstreamer-1.0",
            "/usr/lib64/gstreamer-1.0",
        ] {
            let p = std::path::PathBuf::from(std_dir);
            if p.is_dir() && !search_dirs.contains(&p) {
                search_dirs.push(p);
            }
        }

        let mut so_names: Vec<String> = Vec::new();
        for dir in &search_dirs {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        so_names.push(name.to_string());
                    }
                }
            }
        }

        if so_names.is_empty() {
            let elapsed = t0.elapsed().as_millis();
            return DiagnosticCheck {
                id: "linux_gstreamer".into(),
                category: "audio".into(),
                status: "error".into(),
                title_es: "Codecs GStreamer (Linux WebKitGTK)".into(),
                title_en: "GStreamer Codecs (Linux WebKitGTK)".into(),
                detail_es: "No se encontraron plugins GStreamer (.so) ni gst-inspect-1.0 en el sistema.".into(),
                detail_en: "No GStreamer plugins (.so) or gst-inspect-1.0 were found on this system.".into(),
                suggestion_es: Some("Instala los codecs: sudo apt update && sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio ffmpeg".into()),
                suggestion_en: Some("Install codecs: sudo apt update && sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio ffmpeg".into()),
                latency_ms: Some(elapsed),
            };
        }

        let probe = classify_gstreamer_so_names(&so_names);
        build_gstreamer_diagnostic_check(&probe, "gstreamer-1.0/*.so", t0.elapsed().as_millis())
    })
    .await
    .unwrap_or_else(|_| DiagnosticCheck {
        id: "linux_gstreamer".into(),
        category: "audio".into(),
        status: "warn".into(),
        title_es: "Codecs GStreamer (Linux WebKitGTK)".into(),
        title_en: "GStreamer Codecs (Linux WebKitGTK)".into(),
        detail_es: "No se pudo completar la inspección de GStreamer.".into(),
        detail_en: "Could not complete GStreamer plugin inspection.".into(),
        suggestion_es: None,
        suggestion_en: None,
        latency_ms: None,
    })
}

pub async fn run_self_diagnostics(
    db: &Database,
    yt: &YouTubeEngine,
    proxy_port: u16,
) -> SelfDiagnosticsReport {
    let client = yt.client.clone();
    let local_client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap_or_else(|_| client.clone());

    // 1) Proxy local Axum (sin proxy de sistema para que HTTP_PROXY nunca bloquee 127.0.0.1)
    let proxy_fut = async {
        let t0 = Instant::now();
        let url = format!("http://127.0.0.1:{proxy_port}/health");
        match local_client.get(&url).timeout(Duration::from_secs(3)).send().await {
            Ok(r) if r.status().is_success() => DiagnosticCheck {
                id: "proxy_health".into(),
                category: "core".into(),
                status: "ok".into(),
                title_es: "Proxy local de audio (Axum)".into(),
                title_en: "Local Audio Proxy (Axum)".into(),
                detail_es: format!("Activo en 127.0.0.1:{proxy_port} (HTTP 200 OK)."),
                detail_en: format!("Active at 127.0.0.1:{proxy_port} (HTTP 200 OK)."),
                suggestion_es: None,
                suggestion_en: None,
                latency_ms: Some(t0.elapsed().as_millis()),
            },
            Ok(r) => DiagnosticCheck {
                id: "proxy_health".into(),
                category: "core".into(),
                status: "error".into(),
                title_es: "Proxy local de audio (Axum)".into(),
                title_en: "Local Audio Proxy (Axum)".into(),
                detail_es: format!("El proxy en :{proxy_port} devolvió HTTP {}.", r.status().as_u16()),
                detail_en: format!("Proxy on :{proxy_port} returned HTTP {}.", r.status().as_u16()),
                suggestion_es: Some("Reinicia SolarHaze y verifica que el firewall no bloquee 127.0.0.1.".into()),
                suggestion_en: Some("Restart SolarHaze and check that your firewall does not block 127.0.0.1.".into()),
                latency_ms: Some(t0.elapsed().as_millis()),
            },
            Err(e) => DiagnosticCheck {
                id: "proxy_health".into(),
                category: "core".into(),
                status: "error".into(),
                title_es: "Proxy local de audio (Axum)".into(),
                title_en: "Local Audio Proxy (Axum)".into(),
                detail_es: format!("Sin respuesta en 127.0.0.1:{proxy_port}: {e}"),
                detail_en: format!("No response on 127.0.0.1:{proxy_port}: {e}"),
                suggestion_es: Some("Reinicia SolarHaze; el bucle local 127.0.0.1 debe estar habilitado.".into()),
                suggestion_en: Some("Restart SolarHaze; local loopback 127.0.0.1 must be enabled.".into()),
                latency_ms: Some(t0.elapsed().as_millis()),
            },
        }
    };

    // 2) Búsqueda YouTube Music Innertube
    let ytm_fut = async {
        let t0 = Instant::now();
        match yt.search_music_raw("TV Girl", None).await {
            Ok((tracks, _, _)) if !tracks.is_empty() => DiagnosticCheck {
                id: "ytm_search".into(),
                category: "network".into(),
                status: "ok".into(),
                title_es: "Búsqueda YouTube Music (Innertube)".into(),
                title_en: "YouTube Music Search (Innertube)".into(),
                detail_es: format!("Conectado correctamente ({} resultados devueltos).", tracks.len()),
                detail_en: format!("Connected successfully ({} results returned).", tracks.len()),
                suggestion_es: None,
                suggestion_en: None,
                latency_ms: Some(t0.elapsed().as_millis()),
            },
            Ok(_) => DiagnosticCheck {
                id: "ytm_search".into(),
                category: "network".into(),
                status: "warn".into(),
                title_es: "Búsqueda YouTube Music (Innertube)".into(),
                title_en: "YouTube Music Search (Innertube)".into(),
                detail_es: "YouTube Music respondió pero devolvió 0 resultados.".into(),
                detail_en: "YouTube Music responded but returned 0 results.".into(),
                suggestion_es: Some("Prueba cambiar la región de búsqueda en Ajustes.".into()),
                suggestion_en: Some("Try changing the search region in Settings.".into()),
                latency_ms: Some(t0.elapsed().as_millis()),
            },
            Err(e) => DiagnosticCheck {
                id: "ytm_search".into(),
                category: "network".into(),
                status: "error".into(),
                title_es: "Búsqueda YouTube Music (Innertube)".into(),
                title_en: "YouTube Music Search (Innertube)".into(),
                detail_es: format!("Error consultando YouTube Music: {e}"),
                detail_en: format!("Error querying YouTube Music: {e}"),
                suggestion_es: Some("Revisa tu conexión a internet, DNS o VPN.".into()),
                suggestion_en: Some("Check your internet connection, DNS, or VPN.".into()),
                latency_ms: Some(t0.elapsed().as_millis()),
            },
        }
    };

    // 3) Extracción real de stream (Opus + AAC + HTTP 206)
    let stream_fut = async {
        match yt.probe_audio_formats("j_sG_Juncn8").await {
            Ok((has_opus, has_aac, ms)) => DiagnosticCheck {
                id: "stream_extract".into(),
                category: "audio".into(),
                status: if has_opus || has_aac { "ok".into() } else { "error".into() },
                title_es: "Extracción de audio en vivo (Opus / AAC)".into(),
                title_en: "Live Audio Extraction (Opus / AAC)".into(),
                detail_es: format!(
                    "Streams alcanzables (HTTP 206): Opus/WebM={}, AAC/MP4={}.",
                    if has_opus { "Disponible" } else { "No" },
                    if has_aac { "Disponible" } else { "No" }
                ),
                detail_en: format!(
                    "Reachable streams (HTTP 206): Opus/WebM={}, AAC/MP4={}.",
                    if has_opus { "Available" } else { "No" },
                    if has_aac { "Available" } else { "No" }
                ),
                suggestion_es: if has_opus || has_aac {
                    None
                } else {
                    Some("Limpia el caché de coincidencias y comprueba si YouTube está bloqueado en tu red.".into())
                },
                suggestion_en: if has_opus || has_aac {
                    None
                } else {
                    Some("Clear the match cache and check whether YouTube is restricted on your network.".into())
                },
                latency_ms: Some(ms),
            },
            Err(e) => DiagnosticCheck {
                id: "stream_extract".into(),
                category: "audio".into(),
                status: "error".into(),
                title_es: "Extracción de audio en vivo (Opus / AAC)".into(),
                title_en: "Live Audio Extraction (Opus / AAC)".into(),
                detail_es: format!("No se pudo extraer un stream de prueba: {e}"),
                detail_en: format!("Could not extract a test audio stream: {e}"),
                suggestion_es: Some("Comprueba tu conexión a YouTube o instala yt-dlp como respaldo automático.".into()),
                suggestion_en: Some("Check your connection to YouTube or install yt-dlp as automatic fallback.".into()),
                latency_ms: None,
            },
        }
    };

    // 4) Carátulas oficiales (Spotify oEmbed + Deezer)
    let covers_fut = async {
        let t0 = Instant::now();
        let sp_req = client
            .get("https://open.spotify.com/oembed?url=https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT")
            .header("User-Agent", "Mozilla/5.0 SolarHaze")
            .timeout(Duration::from_secs(4))
            .send();
        let dz_req = client
            .get("https://api.deezer.com/search?q=TV%20Girl&limit=1")
            .header("User-Agent", "Mozilla/5.0 SolarHaze")
            .timeout(Duration::from_secs(4))
            .send();
        let (sp_res, dz_res) = tokio::join!(sp_req, dz_req);
        let sp_ok = sp_res.map(|r| r.status().is_success()).unwrap_or(false);
        let dz_ok = dz_res.map(|r| r.status().is_success()).unwrap_or(false);
        let status = if sp_ok && dz_ok {
            "ok"
        } else if sp_ok || dz_ok {
            "warn"
        } else {
            "error"
        };
        DiagnosticCheck {
            id: "covers_api".into(),
            category: "metadata".into(),
            status: status.into(),
            title_es: "Carátulas oficiales (Spotify / Deezer)".into(),
            title_en: "Official Album Artwork (Spotify / Deezer)".into(),
            detail_es: format!(
                "Spotify oEmbed={}, Deezer API={}.",
                if sp_ok { "OK" } else { "Sin respuesta" },
                if dz_ok { "OK" } else { "Sin respuesta" }
            ),
            detail_en: format!(
                "Spotify oEmbed={}, Deezer API={}.",
                if sp_ok { "OK" } else { "Unreachable" },
                if dz_ok { "OK" } else { "Unreachable" }
            ),
            suggestion_es: if status == "ok" {
                None
            } else {
                Some("Verifica si algún bloqueador DNS/firewall filtra open.spotify.com o api.deezer.com.".into())
            },
            suggestion_en: if status == "ok" {
                None
            } else {
                Some("Check if a DNS filter or firewall is blocking open.spotify.com or api.deezer.com.".into())
            },
            latency_ms: Some(t0.elapsed().as_millis()),
        }
    };

    let (proxy_chk, ytm_chk, stream_chk, covers_chk) =
        tokio::join!(proxy_fut, ytm_fut, stream_fut, covers_fut);

    let (local_cnt, dl_cnt, cache_cnt) = db.counts();
    let db_chk = DiagnosticCheck {
        id: "sqlite_db".into(),
        category: "core".into(),
        status: "ok".into(),
        title_es: "Base de datos SQLite (WAL)".into(),
        title_en: "SQLite Database (WAL)".into(),
        detail_es: format!(
            "{local_cnt} pistas locales, {dl_cnt} descargas offline y {cache_cnt} coincidencias en caché."
        ),
        detail_en: format!(
            "{local_cnt} local tracks, {dl_cnt} offline downloads, and {cache_cnt} cached matches."
        ),
        suggestion_es: None,
        suggestion_en: None,
        latency_ms: Some(0),
    };

    let ytdlp_ok = yt.find_ytdlp_binary().is_some();
    let ffmpeg_ok = find_ffmpeg_binary().is_some();
    let tools_chk = DiagnosticCheck {
        id: "aux_tools".into(),
        category: "audio".into(),
        status: if ffmpeg_ok { "ok".into() } else { "warn".into() },
        title_es: "Herramientas auxiliares (ffmpeg / yt-dlp)".into(),
        title_en: "Helper Tools (ffmpeg / yt-dlp)".into(),
        detail_es: format!(
            "ffmpeg={}, yt-dlp={}.",
            if ffmpeg_ok { "Instalado (respaldo WAV activo)" } else { "No detectado" },
            if ytdlp_ok { "Instalado" } else { "No detectado (opcional)" }
        ),
        detail_en: format!(
            "ffmpeg={}, yt-dlp={}.",
            if ffmpeg_ok { "Installed (WAV fallback ready)" } else { "Not detected" },
            if ytdlp_ok { "Installed" } else { "Not detected (optional)" }
        ),
        suggestion_es: if ffmpeg_ok {
            None
        } else {
            Some("Instalar ffmpeg permite un respaldo universal WAV automático si faltan codecs del sistema.".into())
        },
        suggestion_en: if ffmpeg_ok {
            None
        } else {
            Some("Installing ffmpeg enables automatic universal WAV fallback if system audio codecs are missing.".into())
        },
        latency_ms: Some(0),
    };

    #[allow(unused_mut)]
    let mut checks = vec![proxy_chk, db_chk, ytm_chk, stream_chk, covers_chk, tools_chk];

    #[cfg(target_os = "linux")]
    {
        checks.push(check_linux_gstreamer().await);
    }

    let overall_status = if checks.iter().any(|c| c.status == "error") {
        "error"
    } else if checks.iter().any(|c| c.status == "warn") {
        "warn"
    } else {
        "ok"
    }
    .to_string();

    SelfDiagnosticsReport {
        generated_at: format_utc_now(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        distro: read_linux_distro(),
        is_appimage: cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some(),
        proxy_port,
        overall_status,
        checks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gstreamer_so_classification_and_diagnostic_status() {
        // 1. Full Linux Mint codec suite -> ok
        let full: Vec<String> = [
            "libgstsoup.so",
            "libgstopus.so",
            "libgstmatroska.so",
            "libgstisomp4.so",
            "libgstlibav.so",
            "libgstwavparse.so",
            "libgstpulseaudio.so",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let p_full = classify_gstreamer_so_names(&full);
        let c_full = build_gstreamer_diagnostic_check(&p_full, "gstreamer-1.0/*.so", 5);
        assert_eq!(c_full.status, "ok");
        assert!(c_full.suggestion_es.is_none());

        // 2. Stock Linux Mint without gstreamer1.0-libav (Opus works, AAC missing) -> warn
        let opus_only: Vec<String> = [
            "libgstsoup.so",
            "libgstopus.so",
            "libgstmatroska.so",
            "libgstisomp4.so",
            "libgstwavparse.so",
            "libgstpipewire.so",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let p_opus = classify_gstreamer_so_names(&opus_only);
        let c_opus = build_gstreamer_diagnostic_check(&p_opus, "gstreamer-1.0/*.so", 4);
        assert_eq!(c_opus.status, "warn");
        assert!(c_opus.detail_en.contains("avdec_aac/faad"));
        assert!(c_opus.suggestion_en.is_some());

        // 3. Broken AppImage missing souphttpsrc & decoders -> error
        let broken: Vec<String> = ["libgstcoreelements.so".to_string()].to_vec();
        let p_broken = classify_gstreamer_so_names(&broken);
        let c_broken = build_gstreamer_diagnostic_check(&p_broken, "gstreamer-1.0/*.so", 2);
        assert_eq!(c_broken.status, "error");
        assert!(c_broken.detail_es.contains("souphttpsrc"));
        assert!(c_broken.detail_es.contains("opusdec"));
    }
}
