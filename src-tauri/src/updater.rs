//! Auto-actualizador nativo multiplataforma en Rust vía GitHub Releases.
//! - Windows: descarga `SolarHaze-windows-x64.exe`, verifica cabecera PE (`MZ`), reemplaza el .exe y reinicia.
//! - Linux AppImage: descarga `SolarHaze-linux-x64.AppImage`, verifica ELF, hace swap atómico sin sudo y reinicia.
//! - Linux .deb: descarga `SolarHaze-linux-x64.deb` a Descargas y lo abre con el instalador gráfico (Linux Mint / Ubuntu).

use crate::logger::DiagLogger;
use crate::models::{AppUpdateInfo, UpdateProgressEvent};
use futures_util::StreamExt;
use reqwest::Client;
use serde_json::Value;
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

pub const GITHUB_OWNER: &str = "Mau-Mountain";
pub const GITHUB_REPO: &str = "SolarHaze";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn releases_api_url() -> String {
    format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest")
}

pub fn releases_page_url() -> String {
    format!("https://github.com/{GITHUB_OWNER}/{GITHUB_REPO}/releases")
}

#[derive(Debug, Clone)]
struct ReleaseAsset {
    name: String,
    download_url: String,
    size: u64,
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let cleaned = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("0.0.0");
    let mut parts = cleaned.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

fn is_running_appimage() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some()
}

fn pick_asset_for(
    assets: &[ReleaseAsset],
    target_os: &str,
    running_appimage: bool,
) -> (Option<ReleaseAsset>, String, bool) {
    let find_by = |pred: &dyn Fn(&str) -> bool| -> Option<ReleaseAsset> {
        assets.iter().find(|a| pred(&a.name.to_lowercase())).cloned()
    };

    match target_os {
        "windows" => {
            let asset = find_by(&|n| n.contains("windows") && n.ends_with(".exe"))
                .or_else(|| find_by(&|n| n.ends_with(".exe")));
            let can = asset.is_some();
            (asset, "windows-exe".into(), can)
        }
        "linux" => {
            if running_appimage {
                let asset = find_by(&|n| n.ends_with(".appimage"));
                let can = asset.is_some();
                (asset, "linux-appimage".into(), can)
            } else if let Some(deb) = find_by(&|n| n.ends_with(".deb")) {
                (Some(deb), "linux-deb".into(), true)
            } else if let Some(appimg) = find_by(&|n| n.ends_with(".appimage")) {
                (Some(appimg), "linux-appimage".into(), true)
            } else {
                (None, "manual".into(), false)
            }
        }
        _ => (None, "manual".into(), false),
    }
}

/// Respaldo sin límite de cuota de API REST: consulta la redirección web pública
/// `https://github.com/<owner>/<repo>/releases/latest` -> `.../releases/tag/vX.Y.Z`
/// cuando `api.github.com` devuelve HTTP 403/429 (límite de 60 req/h sin token por IP).
async fn check_for_updates_via_web_redirect(client: &Client) -> Result<AppUpdateInfo, String> {
    let latest_web = format!("https://github.com/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest");
    let resp = client
        .get(&latest_web)
        .header("User-Agent", format!("SolarHaze/{CURRENT_VERSION}"))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Respaldo web GitHub falló: {e}"))?;

    let final_url = resp.url().as_str().to_string();
    let tag = final_url
        .split("/releases/tag/")
        .nth(1)
        .map(|s| s.split(['?', '#']).next().unwrap_or(s).trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "No se pudo determinar la versión desde releases/latest".to_string())?;

    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(CURRENT_VERSION, &latest_version);

    let candidate_names = [
        "SolarHaze-windows-x64.exe",
        "SolarHaze-linux-x64.AppImage",
        "SolarHaze-linux-x64.deb",
    ];
    let mut assets: Vec<ReleaseAsset> = candidate_names
        .iter()
        .map(|name| ReleaseAsset {
            name: (*name).to_string(),
            download_url: format!(
                "https://github.com/{GITHUB_OWNER}/{GITHUB_REPO}/releases/download/{tag}/{name}"
            ),
            size: 0,
        })
        .collect();

    let (mut chosen, install_mode, mut can_auto_install) =
        pick_asset_for(&assets, std::env::consts::OS, is_running_appimage());

    // Verificar existencia real y tamaño con HEAD ligero (sin cuota REST API)
    if let Some(ref mut asset) = chosen {
        match client
            .head(&asset.download_url)
            .header("User-Agent", format!("SolarHaze/{CURRENT_VERSION}"))
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            Ok(h) if h.status().is_success() => {
                if let Some(len) = h
                    .headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    asset.size = len;
                }
            }
            _ => {
                can_auto_install = false;
            }
        }
    }
    let _ = &mut assets;

    Ok(AppUpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_version.clone(),
        update_available,
        release_name: format!("SolarHaze v{latest_version}"),
        release_notes: String::new(),
        release_url: final_url,
        published_at: String::new(),
        asset_name: chosen.as_ref().map(|a| a.name.clone()),
        asset_url: chosen.as_ref().map(|a| a.download_url.clone()),
        asset_size: chosen.as_ref().map(|a| a.size).unwrap_or(0),
        install_mode,
        can_auto_install,
        platform: std::env::consts::OS.to_string(),
    })
}

pub async fn check_for_updates(client: &Client) -> Result<AppUpdateInfo, String> {
    let api_url = releases_api_url();
    let resp = client
        .get(&api_url)
        .header("User-Agent", format!("SolarHaze/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("No se pudo contactar con GitHub: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(AppUpdateInfo {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: CURRENT_VERSION.to_string(),
            update_available: false,
            release_name: format!("SolarHaze v{CURRENT_VERSION}"),
            release_notes: "Aún no hay versiones publicadas en GitHub Releases.".into(),
            release_url: releases_page_url(),
            published_at: String::new(),
            asset_name: None,
            asset_url: None,
            asset_size: 0,
            install_mode: "manual".into(),
            can_auto_install: false,
            platform: std::env::consts::OS.to_string(),
        });
    }

    if resp.status().as_u16() == 403 || resp.status().as_u16() == 429 {
        if let Ok(web_info) = check_for_updates_via_web_redirect(client).await {
            return Ok(web_info);
        }
    }

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub devolvió HTTP {} al consultar actualizaciones",
            resp.status().as_u16()
        ));
    }

    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo respuesta de GitHub Releases: {e}"))?;

    let tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(CURRENT_VERSION)
        .trim();
    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(CURRENT_VERSION, &latest_version);

    let release_name = data
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| format!("SolarHaze v{latest_version}"));
    let release_notes = data
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let release_url = data
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(releases_page_url);
    let published_at = data
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut assets = Vec::new();
    if let Some(arr) = data.get("assets").and_then(|v| v.as_array()) {
        for item in arr {
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let download_url = item
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            if !name.is_empty() && download_url.starts_with("https://") {
                assets.push(ReleaseAsset {
                    name,
                    download_url,
                    size,
                });
            }
        }
    }

    let (chosen, install_mode, can_auto_install) =
        pick_asset_for(&assets, std::env::consts::OS, is_running_appimage());

    Ok(AppUpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version,
        update_available,
        release_name,
        release_notes,
        release_url,
        published_at,
        asset_name: chosen.as_ref().map(|a| a.name.clone()),
        asset_url: chosen.as_ref().map(|a| a.download_url.clone()),
        asset_size: chosen.as_ref().map(|a| a.size).unwrap_or(0),
        install_mode,
        can_auto_install,
        platform: std::env::consts::OS.to_string(),
    })
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    percent: f64,
    downloaded_bytes: u64,
    total_bytes: u64,
    message: &str,
) {
    let _ = app.emit(
        "update-progress",
        UpdateProgressEvent {
            stage: stage.to_string(),
            percent,
            downloaded_bytes,
            total_bytes,
            message: message.to_string(),
        },
    );
}

fn validate_magic_bytes(header: &[u8], install_mode: &str) -> Result<(), String> {
    match install_mode {
        "windows-exe" => {
            if header.len() >= 2 && &header[..2] == b"MZ" {
                Ok(())
            } else {
                Err("El archivo descargado no es un ejecutable de Windows válido".into())
            }
        }
        "linux-appimage" => {
            if header.len() >= 4 && &header[..4] == b"\x7FELF" {
                Ok(())
            } else {
                Err("El archivo descargado no es un AppImage Linux válido".into())
            }
        }
        "linux-deb" => {
            if header.len() >= 8 && &header[..8] == b"!<arch>\n" {
                Ok(())
            } else {
                Err("El archivo descargado no es un paquete .deb válido".into())
            }
        }
        _ => Ok(()),
    }
}

async fn download_to_path(
    app: &AppHandle,
    client: &Client,
    url: &str,
    dest: &Path,
    expected_size: u64,
    install_mode: &str,
) -> Result<u64, String> {
    if !url.starts_with("https://github.com/")
        && !url.starts_with("https://objects.githubusercontent.com/")
        && !url.starts_with("https://release-assets.githubusercontent.com/")
    {
        return Err("Origen de descarga no autorizado".into());
    }

    let resp = client
        .get(url)
        .header("User-Agent", format!("SolarHaze/{CURRENT_VERSION}"))
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| format!("Error descargando actualización: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Error HTTP {} al descargar el binario",
            resp.status().as_u16()
        ));
    }

    let total = resp.content_length().unwrap_or(expected_size);
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| format!("No se pudo crear archivo temporal: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut header_buf: Vec<u8> = Vec::with_capacity(16);
    let mut last_emit_pct: f64 = -1.0;

    emit_progress(app, "downloading", 0.0, 0, total, "Descargando actualización...");

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Descarga interrumpida: {e}"))?;
        if header_buf.len() < 16 {
            let take = (16 - header_buf.len()).min(chunk.len());
            header_buf.extend_from_slice(&chunk[..take]);
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Error escribiendo archivo de actualización: {e}"))?;
        downloaded += chunk.len() as u64;

        let pct = if total > 0 {
            ((downloaded as f64 / total as f64) * 100.0).min(100.0)
        } else {
            0.0
        };
        if (pct - last_emit_pct).abs() >= 1.5 || downloaded == total {
            last_emit_pct = pct;
            emit_progress(
                app,
                "downloading",
                pct,
                downloaded,
                total,
                &format!("Descargando... {:.0}%", pct),
            );
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Error finalizando escritura: {e}"))?;
    drop(file);

    emit_progress(
        app,
        "verifying",
        100.0,
        downloaded,
        total.max(downloaded),
        "Verificando integridad del paquete...",
    );

    if downloaded < 1_000_000 {
        let _ = std::fs::remove_file(dest);
        return Err("El archivo descargado es demasiado pequeño o está incompleto".into());
    }

    if let Err(e) = validate_magic_bytes(&header_buf, install_mode) {
        let _ = std::fs::remove_file(dest);
        return Err(e);
    }

    Ok(downloaded)
}

pub async fn install_app_update(
    app: &AppHandle,
    client: &Client,
    logger: &DiagLogger,
) -> Result<String, String> {
    let info = check_for_updates(client).await?;
    if !info.update_available {
        return Ok(format!(
            "Ya tienes la última versión instalada (v{})",
            info.current_version
        ));
    }

    let Some(asset_url) = info.asset_url.clone() else {
        return Err(format!(
            "No se encontró un paquete compatible para {} en la release v{}",
            info.platform, info.latest_version
        ));
    };
    let asset_name = info
        .asset_name
        .clone()
        .unwrap_or_else(|| format!("SolarHaze-v{}", info.latest_version));

    logger.info(
        "updater",
        &format!(
            "Iniciando actualización v{} -> v{} ({}, modo: {})",
            info.current_version, info.latest_version, asset_name, info.install_mode
        ),
    );

    #[cfg(windows)]
    {
        return install_windows_exe(app, client, logger, &info, &asset_url).await;
    }

    #[cfg(target_os = "linux")]
    {
        return install_linux_update(app, client, logger, &info, &asset_url, &asset_name).await;
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (app, asset_url, asset_name);
        Err("Actualización automática disponible en Windows y Linux. Descarga manualmente desde GitHub Releases.".into())
    }
}

#[cfg(windows)]
async fn install_windows_exe(
    app: &AppHandle,
    client: &Client,
    logger: &DiagLogger,
    info: &AppUpdateInfo,
    asset_url: &str,
) -> Result<String, String> {
    use std::os::windows::process::CommandExt;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("No se pudo ubicar SolarHaze.exe: {e}"))?;
    let exe_dir = current_exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    let staged = exe_dir.join("SolarHaze.update.exe");

    download_to_path(app, client, asset_url, &staged, info.asset_size, "windows-exe").await?;

    emit_progress(
        app,
        "installing",
        100.0,
        info.asset_size,
        info.asset_size,
        "Aplicando actualización y reiniciando SolarHaze...",
    );

    let pid = std::process::id();
    let bat_path = std::env::temp_dir().join(format!("solarhaze-updater-{pid}.cmd"));
    let src_str = staged.to_string_lossy().replace('"', "");
    let dst_str = current_exe.to_string_lossy().replace('"', "");
    let script = format!(
        "@echo off\r\n\
         setlocal\r\n\
         set \"PID={pid}\"\r\n\
         set \"SRC={src_str}\"\r\n\
         set \"DST={dst_str}\"\r\n\
         :waitloop\r\n\
         tasklist /FI \"PID eq %PID%\" 2>NUL | find /I \"%PID%\" >NUL\r\n\
         if not errorlevel 1 (\r\n\
           timeout /t 1 /nobreak >NUL\r\n\
           goto waitloop\r\n\
         )\r\n\
         set /a tries=0\r\n\
         :moveloop\r\n\
         move /Y \"%SRC%\" \"%DST%\" >NUL 2>&1\r\n\
         if errorlevel 1 (\r\n\
           set /a tries+=1\r\n\
           if %tries% LSS 15 (\r\n\
             timeout /t 1 /nobreak >NUL\r\n\
             goto moveloop\r\n\
           )\r\n\
           exit /b 1\r\n\
         )\r\n\
         start \"\" \"%DST%\"\r\n\
         del /F /Q \"%~f0\" >NUL 2>&1\r\n"
    );

    std::fs::write(&bat_path, script)
        .map_err(|e| format!("No se pudo preparar script de reemplazo: {e}"))?;

    std::process::Command::new("cmd.exe")
        .args(["/C", &bat_path.to_string_lossy()])
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| format!("No se pudo lanzar el actualizador: {e}"))?;

    logger.info(
        "updater",
        &format!("Reiniciando para completar v{}", info.latest_version),
    );
    emit_progress(
        app,
        "ready",
        100.0,
        info.asset_size,
        info.asset_size,
        &format!("Reiniciando SolarHaze v{}...", info.latest_version),
    );

    let app_exit = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(350)).await;
        app_exit.exit(0);
    });

    Ok(format!(
        "Actualización v{} descargada. Reiniciando SolarHaze...",
        info.latest_version
    ))
}

#[cfg(target_os = "linux")]
async fn install_linux_update(
    app: &AppHandle,
    client: &Client,
    logger: &DiagLogger,
    info: &AppUpdateInfo,
    asset_url: &str,
    asset_name: &str,
) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;

    if info.install_mode == "linux-appimage" {
        if let Some(appimage_os) = std::env::var_os("APPIMAGE") {
            let appimage_path = PathBuf::from(appimage_os);
            let parent = appimage_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(std::env::temp_dir);
            let staged = parent.join(".SolarHaze.AppImage.new");

            download_to_path(
                app,
                client,
                asset_url,
                &staged,
                info.asset_size,
                "linux-appimage",
            )
            .await?;

            emit_progress(
                app,
                "installing",
                100.0,
                info.asset_size,
                info.asset_size,
                "Reemplazando AppImage y reiniciando SolarHaze...",
            );

            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Error asignando permisos de ejecución: {e}"))?;

            std::fs::rename(&staged, &appimage_path)
                .map_err(|e| format!("No se pudo reemplazar el AppImage actual: {e}"))?;

            std::process::Command::new(&appimage_path)
                .env_remove("APPIMAGE")
                .env_remove("APPDIR")
                .spawn()
                .map_err(|e| format!("Actualizado, pero falló el reinicio automático: {e}"))?;

            logger.info(
                "updater",
                &format!("AppImage actualizado en sitio a v{}", info.latest_version),
            );
            emit_progress(
                app,
                "ready",
                100.0,
                info.asset_size,
                info.asset_size,
                &format!("Reiniciando SolarHaze v{}...", info.latest_version),
            );

            let app_exit = app.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(350)).await;
                app_exit.exit(0);
            });

            return Ok(format!(
                "Actualización v{} instalada. Reiniciando SolarHaze...",
                info.latest_version
            ));
        }
    }

    // Modo .deb o AppImage sin variable APPIMAGE: descargar a Descargas y abrir con xdg-open
    let dl_dir = dirs::download_dir().unwrap_or_else(std::env::temp_dir);
    let target = dl_dir.join(asset_name);

    download_to_path(
        app,
        client,
        asset_url,
        &target,
        info.asset_size,
        &info.install_mode,
    )
    .await?;

    if info.install_mode == "linux-appimage" {
        let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755));
    }

    let _ = std::process::Command::new("xdg-open").arg(&target).spawn();

    logger.info(
        "updater",
        &format!(
            "Paquete v{} descargado en {}",
            info.latest_version,
            target.display()
        ),
    );
    emit_progress(
        app,
        "ready",
        100.0,
        info.asset_size,
        info.asset_size,
        &format!("Instalador guardado en {}", target.display()),
    );

    Ok(format!(
        "v{} descargada en {} y abierta con tu gestor de paquetes.",
        info.latest_version,
        target.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison() {
        assert!(is_newer_version("1.0.0", "1.1.0"));
        assert!(is_newer_version("1.1.0", "v1.1.1"));
        assert!(is_newer_version("1.2.9", "1.10.0"));
        assert!(is_newer_version("1.9.9", "2.0.0"));
        assert!(!is_newer_version("1.1.0", "1.1.0"));
        assert!(!is_newer_version("1.2.0", "1.1.9"));
        assert!(!is_newer_version("1.1.0", "v1.1.0-beta.1"));
    }

    #[test]
    fn test_asset_picker_windows_and_linux() {
        let assets = vec![
            ReleaseAsset {
                name: "SolarHaze-windows-x64.exe".into(),
                download_url: "https://github.com/Mau-Mountain/SolarHaze/releases/download/v1.2.0/SolarHaze-windows-x64.exe".into(),
                size: 12_000_000,
            },
            ReleaseAsset {
                name: "SolarHaze-linux-x64.AppImage".into(),
                download_url: "https://github.com/Mau-Mountain/SolarHaze/releases/download/v1.2.0/SolarHaze-linux-x64.AppImage".into(),
                size: 15_000_000,
            },
            ReleaseAsset {
                name: "SolarHaze-linux-x64.deb".into(),
                download_url: "https://github.com/Mau-Mountain/SolarHaze/releases/download/v1.2.0/SolarHaze-linux-x64.deb".into(),
                size: 8_000_000,
            },
        ];

        let (win_a, win_m, win_ok) = pick_asset_for(&assets, "windows", false);
        assert!(win_ok);
        assert_eq!(win_m, "windows-exe");
        assert_eq!(win_a.unwrap().name, "SolarHaze-windows-x64.exe");

        let (app_a, app_m, app_ok) = pick_asset_for(&assets, "linux", true);
        assert!(app_ok);
        assert_eq!(app_m, "linux-appimage");
        assert_eq!(app_a.unwrap().name, "SolarHaze-linux-x64.AppImage");

        let (deb_a, deb_m, deb_ok) = pick_asset_for(&assets, "linux", false);
        assert!(deb_ok);
        assert_eq!(deb_m, "linux-deb");
        assert_eq!(deb_a.unwrap().name, "SolarHaze-linux-x64.deb");
    }

    #[test]
    fn test_magic_bytes_validation() {
        assert!(validate_magic_bytes(b"MZ\x90\x00", "windows-exe").is_ok());
        assert!(validate_magic_bytes(b"<html>", "windows-exe").is_err());
        assert!(validate_magic_bytes(b"\x7FELF\x02\x01", "linux-appimage").is_ok());
        assert!(validate_magic_bytes(b"MZ\x90\x00", "linux-appimage").is_err());
        assert!(validate_magic_bytes(b"!<arch>\ndebian-binary", "linux-deb").is_ok());
        assert!(validate_magic_bytes(b"not a deb", "linux-deb").is_err());
    }
}
