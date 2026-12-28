mod db;
mod diagnostics;
mod discord_rpc;
mod downloader;
mod logger;
mod lyrics;
mod mdns;
mod mobile_html;
mod mobile_server;
mod models;
mod scanner;
mod single_instance;
mod spotify;
mod stream_proxy;
mod taskbar_controls;
mod tls_cert;
mod updater;
mod youtube;

use crate::db::Database;
use crate::discord_rpc::DiscordRpcController;
use crate::logger::{DiagLogger, LogEntry};
use crate::mobile_server::MobileServerController;
use crate::models::{
    AppUpdateInfo, ArtistProfile, DiscordPlaybackPayload, DiscordRpcConfig, DiscordRpcStatus,
    DiscoverWeeklyResponse, FolderInfo, LyricsLine, LyricsResponse, MobileDesktopState,
    MobileServerStatus, SearchBundle, SelfDiagnosticsReport, StreamResolution, SystemMetrics, Track,
    TranslatedLyricsResponse, UserPreferences,
};
use crate::stream_proxy::ProxyState;
use crate::youtube::YouTubeEngine;
use reqwest::Client;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub yt: YouTubeEngine,
    pub proxy: ProxyState,
    pub proxy_port: u16,
    pub logger: Arc<DiagLogger>,
    pub mobile: Arc<MobileServerController>,
    pub discord: Arc<DiscordRpcController>,
    pub allow_real_exit: Arc<AtomicBool>,
    pub tray_status_item: Mutex<Option<tauri::menu::MenuItem<tauri::Wry>>>,
    _instance_guard: single_instance::SingleInstanceGuard,
}

#[tauri::command]
async fn get_folders(state: State<'_, AppState>) -> Result<Vec<FolderInfo>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_folders())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pick_and_scan_folder(state: State<'_, AppState>) -> Result<Option<(FolderInfo, usize)>, String> {
    let picked = tokio::task::spawn_blocking(|| rfd::FileDialog::new().pick_folder())
        .await
        .map_err(|e| e.to_string())?;

    let Some(path) = picked else {
        return Ok(None);
    };
    let path_str = path.to_string_lossy().to_string();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Música")
        .to_string();

    let fid = state.db.add_folder(&path_str, &name)?;
    let db = state.db.clone();
    let port = state.proxy_port;
    let p_clone = path_str.clone();
    let count = tokio::task::spawn_blocking(move || scanner::scan_folder(&db, fid, &p_clone, port))
        .await
        .map_err(|e| e.to_string())??;

    Ok(Some((
        FolderInfo {
            id: fid,
            path: path_str,
            name,
            track_count: count as i64,
            sample_cover: None,
        },
        count,
    )))
}

#[tauri::command]
async fn rescan_all_folders(state: State<'_, AppState>) -> Result<usize, String> {
    let folders = state.db.list_folders()?;
    let db = state.db.clone();
    let port = state.proxy_port;
    tokio::task::spawn_blocking(move || {
        let mut total = 0usize;
        for f in folders {
            if let Ok(c) = scanner::scan_folder(&db, f.id, &f.path, port) {
                total += c;
            }
        }
        total
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_local_tracks(state: State<'_, AppState>, folder_id: Option<i64>) -> Result<Vec<Track>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_local_tracks(folder_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_favorites(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_favorites())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn toggle_favorite(state: State<'_, AppState>, track: Track) -> Result<bool, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.toggle_favorite(&track))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_history(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_history())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_top_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_top_tracks())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_downloads(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_downloads())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn record_play(state: State<'_, AppState>, track: Track) -> Result<(), String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.record_play(&track))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn search_local_only(state: State<'_, AppState>, query: String) -> Result<Vec<Track>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.search_local_tracks(&query))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn search_hybrid(state: State<'_, AppState>, query: String) -> Result<SearchBundle, String> {
    let db_local = state.db.clone();
    let q_local = query.clone();
    let local_tracks = tokio::task::spawn_blocking(move || db_local.search_local_tracks(&q_local))
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let (mut online_tracks, online_artists, online_albums, online_error) =
        match state.yt.search_music(&query).await {
            Ok((t, a, al)) => (t, a, al, None),
            Err(e) => {
                state
                    .logger
                    .error("search", &format!("Fallo búsqueda online \"{query}\""), Some(e.clone()));
                (vec![], vec![], vec![], Some(e))
            }
        };

    // SH-05: unificar portada y duración canónicas si la pista online ya está descargada localmente
    for t in &mut online_tracks {
        if let Some((_, _, _, dl_cov, dl_dur)) =
            state
                .db
                .find_local_download_meta(&t.artist, &t.title, t.video_id.as_deref())
        {
            if let Some(cov) = dl_cov {
                if !youtube::is_youtube_video_thumb(Some(cov.as_str())) {
                    t.cover = Some(cov);
                }
            }
            if dl_dur > 0.5 {
                t.duration_seconds = dl_dur;
            }
        }
    }

    Ok(SearchBundle {
        local_tracks,
        online_tracks,
        online_artists,
        online_albums,
        online_error,
    })
}

#[tauri::command]
async fn resolve_track_stream(
    state: State<'_, AppState>,
    track: Track,
    force_fresh: bool,
    preferred_codec: Option<String>,
) -> Result<StreamResolution, String> {
    match state
        .yt
        .resolve_stream_with_codec(
            &state.db,
            &state.proxy,
            state.proxy_port,
            &track,
            force_fresh,
            preferred_codec.as_deref(),
        )
        .await
    {
        Ok(res) => {
            let codec_tag = res.codec.as_deref().unwrap_or("auto");
            if res.method.contains("rescue") {
                state.logger.warn(
                    "stream",
                    &format!(
                        "Auto-rescate exitoso para \"{}\" - {} -> {} ({} ms)",
                        track.title,
                        track.artist,
                        res.video_id.as_deref().unwrap_or("?"),
                        res.elapsed_ms
                    ),
                    Some(format!("Método: {} | Codec: {}", res.method, codec_tag)),
                );
            } else if res.method.contains("yt-dlp") {
                state.logger.warn(
                    "stream",
                    &format!(
                        "Respaldo lento yt-dlp usado en \"{}\" - {} ({} ms)",
                        track.title, track.artist, res.elapsed_ms
                    ),
                    Some(format!("Método: {} | Codec: {}", res.method, codec_tag)),
                );
            } else {
                state.logger.info(
                    "stream",
                    &format!(
                        "\"{}\" - {} -> {} [{}] ({} ms)",
                        track.title, track.artist, res.method, codec_tag, res.elapsed_ms
                    ),
                );
            }
            Ok(res)
        }
        Err(e) => {
            state.logger.error(
                "stream",
                &format!("No se pudo reproducir \"{}\" - {}", track.title, track.artist),
                Some(e.clone()),
            );
            Err(e)
        }
    }
}

/// Pre-calentamiento ligero en segundo plano (SOLO vía rápida Rust, nunca lanza yt-dlp.exe)
#[tauri::command]
async fn prefetch_tracks(state: State<'_, AppState>, tracks: Vec<Track>) -> Result<(), String> {
    for track in tracks.into_iter().take(1) {
        if !track.is_online {
            continue;
        }
        let db = state.db.clone();
        let yt = state.yt.clone();
        let proxy = state.proxy.clone();
        let port = state.proxy_port;
        tokio::spawn(async move {
            yt.prefetch_fast(&db, &proxy, port, &track).await;
        });
    }
    Ok(())
}

#[tauri::command]
async fn search_track_sources(
    state: State<'_, AppState>,
    track: Track,
) -> Result<Vec<Track>, String> {
    state.yt.search_alternative_sources(&track).await
}

#[tauri::command]
async fn set_track_source(
    state: State<'_, AppState>,
    track: Track,
    chosen: Track,
) -> Result<(), String> {
    let vid = chosen
        .video_id
        .clone()
        .unwrap_or_else(|| chosen.id.clone());
    if vid.trim().is_empty() {
        return Err("La fuente elegida no tiene ID de video válido".into());
    }
    let src_label = chosen
        .source
        .clone()
        .unwrap_or_else(|| "YouTube Music".into());
    let db = state.db.clone();
    let track_clone = track.clone();
    let title = chosen.title.clone();
    let artist = chosen.artist.clone();
    let vid_clone = vid.clone();
    tokio::task::spawn_blocking(move || {
        db.save_manual_video_override(&track_clone, &vid_clone, &title, &artist, &src_label);
    })
    .await
    .map_err(|e| e.to_string())?;

    state.yt.invalidate_ram_cache_for_track(&track);
    state.logger.info(
        "stream",
        &format!(
            "Fuente manual guardada para \"{}\" - {} -> {} (\"{}\")",
            track.title, track.artist, vid, chosen.title
        ),
    );
    Ok(())
}

#[tauri::command]
async fn reset_track_source(state: State<'_, AppState>, track: Track) -> Result<(), String> {
    let db = state.db.clone();
    let track_clone = track.clone();
    tokio::task::spawn_blocking(move || {
        db.delete_track_cache_entries(&track_clone);
    })
    .await
    .map_err(|e| e.to_string())?;
    state.yt.invalidate_ram_cache_for_track(&track);
    state.logger.info(
        "stream",
        &format!("Caché de fuente reiniciado para \"{}\" - {}", track.title, track.artist),
    );
    Ok(())
}

#[tauri::command]
async fn clear_resolved_cache(state: State<'_, AppState>) -> Result<usize, String> {
    let db = state.db.clone();
    let cleared = tokio::task::spawn_blocking(move || db.clear_auto_resolved_cache())
        .await
        .map_err(|e| e.to_string())?;
    state.yt.clear_ram_cache();
    state.logger.info(
        "db",
        &format!("Caché de coincidencias YouTube limpiado ({cleared} entradas)"),
    );
    Ok(cleared)
}

#[tauri::command]
async fn get_discover_weekly(
    state: State<'_, AppState>,
    custom_url: Option<String>,
) -> Result<DiscoverWeeklyResponse, String> {
    let effective_url = custom_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            state
                .db
                .get_setting("discover_playlist_url")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
    match spotify::fetch_discover_weekly(&state.yt.client, effective_url.as_deref()).await {
        Ok(res) => {
            state.mobile.set_discover_cache(res.tracks.clone());
            state.logger.info(
                "discover",
                &format!("Playlist de Spotify cargada ({} temas)", res.tracks.len()),
            );
            Ok(res)
        }
        Err(e) => {
            state.logger.error("discover", "Error cargando playlist de Spotify", Some(e.clone()));
            Err(e)
        }
    }
}

#[tauri::command]
async fn get_user_preferences(state: State<'_, AppState>) -> Result<UserPreferences, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.get_user_preferences())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_user_preferences(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    discover_playlist_url: String,
    youtube_region: String,
    lyrics_lang: String,
    ui_lang: Option<String>,
    resolved_lang: Option<String>,
    background_server_enabled: Option<bool>,
    launch_at_startup: Option<bool>,
) -> Result<UserPreferences, String> {
    let db = state.db.clone();
    let ui_lang_val = ui_lang.unwrap_or_else(|| "auto".into());
    let prefs = tokio::task::spawn_blocking(move || {
        db.save_user_preferences(
            &discover_playlist_url,
            &youtube_region,
            &lyrics_lang,
            &ui_lang_val,
            background_server_enabled,
            launch_at_startup,
        )
    })
    .await
    .map_err(|e| e.to_string())??;

    state.yt.set_region(&prefs.youtube_region);
    let effective_lang = resolved_lang
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if prefs.ui_lang == "es" || prefs.ui_lang == "en" {
                prefs.ui_lang.as_str()
            } else {
                "en"
            }
        });
    state.yt.set_language(effective_lang);
    if background_server_enabled == Some(true) && !state.mobile.is_running() {
        let mob = state.mobile.clone();
        let app_c = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = mob.start().await;
            refresh_tray_status(&app_c);
        });
    } else {
        refresh_tray_status(&app);
    }
    state.logger.info(
        "settings",
        &format!(
            "Preferences updated (ui: {}/{}, region: {}, lyrics: {}, bg_tray: {}, startup: {}, playlist: {})",
            prefs.ui_lang,
            effective_lang,
            prefs.youtube_region,
            prefs.lyrics_lang,
            prefs.background_server_enabled,
            prefs.launch_at_startup,
            if prefs.discover_playlist_url.is_empty() {
                "unset"
            } else {
                "configured"
            }
        ),
    );
    Ok(prefs)
}

#[tauri::command]
async fn quit_application(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.allow_real_exit.store(true, Ordering::SeqCst);
    state.mobile.stop_for_exit();
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn check_for_updates(state: State<'_, AppState>) -> Result<AppUpdateInfo, String> {
    match updater::check_for_updates(&state.yt.client).await {
        Ok(info) => {
            if info.update_available {
                state.logger.info(
                    "updater",
                    &format!(
                        "Nueva versión disponible: v{} (actual v{})",
                        info.latest_version, info.current_version
                    ),
                );
            }
            Ok(info)
        }
        Err(e) => {
            state.logger.warn("updater", "No se pudo consultar actualizaciones", Some(e.clone()));
            Err(e)
        }
    }
}

#[tauri::command]
async fn install_app_update(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    state.allow_real_exit.store(true, Ordering::SeqCst);
    match updater::install_app_update(&app, &state.yt.client, &state.logger).await {
        Ok(msg) => Ok(msg),
        Err(e) => {
            state.allow_real_exit.store(false, Ordering::SeqCst);
            state.logger.error("updater", "Error instalando actualización", Some(e.clone()));
            Err(e)
        }
    }
}

#[tauri::command]
async fn get_artist_profile(
    state: State<'_, AppState>,
    artist_name: String,
    browse_id: Option<String>,
) -> Result<ArtistProfile, String> {
    match spotify::fetch_artist_profile(&state.yt, &state.db, &artist_name, browse_id.as_deref()).await {
        Ok(prof) => {
            if prof.not_found || prof.songs.is_empty() {
                state.logger.warn(
                    "artist",
                    &format!("Perfil de \"{artist_name}\" (id={}) devolvió 0 canciones", browse_id.as_deref().unwrap_or("none")),
                    None,
                );
            } else {
                state.logger.info(
                    "artist",
                    &format!("Perfil \"{}\" (id={}) cargado ({} canciones)", prof.name, prof.browse_id.as_deref().unwrap_or("none"), prof.songs.len()),
                );
            }
            Ok(prof)
        }
        Err(e) => {
            state.logger.error(
                "artist",
                &format!("Error cargando artista \"{artist_name}\""),
                Some(e.clone()),
            );
            Err(e)
        }
    }
}

#[tauri::command]
async fn get_lyrics(
    state: State<'_, AppState>,
    title: String,
    artist: String,
    duration_seconds: f64,
) -> Result<LyricsResponse, String> {
    lyrics::fetch_lyrics(&state.yt.client, &title, &artist, duration_seconds).await
}

#[tauri::command]
async fn translate_lyrics(
    state: State<'_, AppState>,
    track_key: String,
    lines: Vec<LyricsLine>,
    target_lang: Option<String>,
) -> Result<TranslatedLyricsResponse, String> {
    let lang = target_lang
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| state.yt.current_language());
    lyrics::translate_and_romanize_lyrics(&state.yt.client, &state.db, &track_key, &lines, &lang)
        .await
}

#[tauri::command]
async fn start_mobile_server(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<MobileServerStatus, String> {
    let res = state.mobile.start().await;
    refresh_tray_status(&app);
    res
}

#[tauri::command]
async fn stop_mobile_server(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<MobileServerStatus, String> {
    let st = state.mobile.stop();
    refresh_tray_status(&app);
    Ok(st)
}

#[tauri::command]
async fn get_mobile_status(state: State<'_, AppState>) -> Result<MobileServerStatus, String> {
    Ok(state.mobile.status())
}

#[tauri::command]
async fn set_mobile_require_token(
    state: State<'_, AppState>,
    require_token: bool,
) -> Result<MobileServerStatus, String> {
    Ok(state.mobile.set_require_token(require_token))
}

#[tauri::command]
async fn push_mobile_state(state: State<'_, AppState>, desktop_state: MobileDesktopState) -> Result<(), String> {
    state.mobile.push_desktop_state(desktop_state);
    Ok(())
}

#[tauri::command]
async fn download_track(state: State<'_, AppState>, track: Track) -> Result<String, String> {
    match downloader::download_track_offline(&state.db, &state.yt, &state.proxy, state.proxy_port, &track).await {
        Ok(p) => {
            state.logger.info("download", &format!("Descargada \"{}\" en {p}", track.title));
            Ok(p)
        }
        Err(e) => {
            state.logger.error("download", &format!("Fallo descarga de \"{}\"", track.title), Some(e.clone()));
            Err(e)
        }
    }
}

#[tauri::command]
async fn get_error_logs(state: State<'_, AppState>) -> Result<Vec<LogEntry>, String> {
    Ok(state.logger.list())
}

#[tauri::command]
async fn clear_error_logs(state: State<'_, AppState>) -> Result<(), String> {
    state.logger.clear();
    Ok(())
}

#[tauri::command]
async fn get_log_file_path(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.logger.log_path.to_string_lossy().to_string())
}

#[tauri::command]
async fn log_frontend_event(
    state: State<'_, AppState>,
    level: String,
    module: String,
    message: String,
    details: Option<String>,
) -> Result<(), String> {
    state.logger.log(&level, &module, &message, details);
    Ok(())
}

#[tauri::command]
async fn run_self_diagnostics(state: State<'_, AppState>) -> Result<SelfDiagnosticsReport, String> {
    let report = diagnostics::run_self_diagnostics(&state.db, &state.yt, state.proxy_port).await;
    state.logger.info(
        "diagnostics",
        &format!(
            "Autodiagnóstico completado ({}, {} comprobaciones)",
            report.overall_status.to_uppercase(),
            report.checks.len()
        ),
    );
    Ok(report)
}

#[tauri::command]
async fn import_aura_favorites(state: State<'_, AppState>) -> Result<usize, String> {
    let db = state.db.clone();
    let count = tokio::task::spawn_blocking(move || db.import_aura_favorites_readonly())
        .await
        .map_err(|e| e.to_string())??;
    state.logger.info(
        "db",
        &format!("Importados {count} favoritos desde Aura Player (solo lectura)"),
    );
    Ok(count)
}

#[tauri::command]
async fn get_discord_status(state: State<'_, AppState>) -> Result<DiscordRpcStatus, String> {
    Ok(state.discord.get_status())
}

#[tauri::command]
async fn update_discord_config(
    state: State<'_, AppState>,
    config: DiscordRpcConfig,
) -> Result<DiscordRpcStatus, String> {
    let discord = state.discord.clone();
    tokio::task::spawn_blocking(move || discord.update_config(config))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_discord_presence(
    state: State<'_, AppState>,
    payload: DiscordPlaybackPayload,
) -> Result<(), String> {
    state.discord.update_playback(payload);
    Ok(())
}

#[tauri::command]
async fn reconnect_discord(state: State<'_, AppState>) -> Result<DiscordRpcStatus, String> {
    state.discord.reconnect();
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    Ok(state.discord.get_status())
}

#[tauri::command]
async fn update_taskbar_controls(
    app: tauri::AppHandle,
    is_playing: bool,
    is_favorite: bool,
    has_track: bool,
) -> Result<(), String> {
    taskbar_controls::update_taskbar_state(&app, is_playing, is_favorite, has_track);
    Ok(())
}

#[tauri::command]
async fn minimize_window_clean(app: tauri::AppHandle) -> Result<(), String> {
    taskbar_controls::minimize_window_clean(&app);
    Ok(())
}

#[tauri::command]
async fn get_system_metrics(state: State<'_, AppState>) -> Result<SystemMetrics, String> {
    let db = state.db.clone();
    let (local_tracks, downloaded_tracks, cached_video_ids) =
        tokio::task::spawn_blocking(move || db.counts())
            .await
            .unwrap_or((0, 0, 0));
    Ok(SystemMetrics {
        proxy_port: state.proxy_port,
        cached_streams: state.yt.cached_count(),
        cached_video_ids,
        local_tracks,
        downloaded_tracks,
        ytdlp_ready: state.yt.find_ytdlp_binary().is_some(),
    })
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("URL inválida".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn create_or_focus_main_window_sync(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        taskbar_controls::focus_main_window(app);
        return;
    }

    let Some(win_cfg) = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .or_else(|| app.config().app.windows.first())
        .cloned()
    else {
        return;
    };

    match tauri::WebviewWindowBuilder::from_config(app, &win_cfg).and_then(|b| b.build()) {
        Ok(win) => {
            if let Some(state) = app.try_state::<AppState>() {
                taskbar_controls::init_taskbar_controls(app.clone(), state.logger.clone());
                state.logger.info("window", "Ventana principal iniciada");
            }
            let _ = win.show();
            let _ = win.set_focus();
            taskbar_controls::focus_main_window(app);
        }
        Err(e) => {
            if let Some(state) = app.try_state::<AppState>() {
                state.logger.error(
                    "window",
                    "No se pudo crear la ventana principal",
                    Some(e.to_string()),
                );
            }
        }
    }
}

pub fn show_or_recreate_main_window(app: &tauri::AppHandle) {
    let app_c = app.clone();
    let _ = app.run_on_main_thread(move || {
        create_or_focus_main_window_sync(&app_c);
    });
}

fn tray_is_english(db: &Database) -> bool {
    db.get_setting("ui_lang")
        .map(|s| s.trim().eq_ignore_ascii_case("en"))
        .unwrap_or(false)
}

fn format_tray_server_status(status: &MobileServerStatus, is_en: bool) -> String {
    if status.running {
        if status.https_active && status.https_port > 0 {
            if is_en {
                format!("Mobile server: active (:{} / :{})", status.https_port, status.port)
            } else {
                format!("Servidor móvil: activo (:{} / :{})", status.https_port, status.port)
            }
        } else if is_en {
            format!("Mobile server: active (:{})", status.port)
        } else {
            format!("Servidor móvil: activo (:{})", status.port)
        }
    } else if is_en {
        "Mobile server: stopped".into()
    } else {
        "Servidor móvil: detenido".into()
    }
}

fn refresh_tray_status(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let is_en = tray_is_english(&state.db);
    let mob_status = state.mobile.status();
    let label = format_tray_server_status(&mob_status, is_en);
    if let Ok(guard) = state.tray_status_item.lock() {
        if let Some(ref item) = *guard {
            let _ = item.set_text(&label);
        }
    }
    if let Some(tray) = app.tray_by_id("solarhaze-tray") {
        let tip = if mob_status.running {
            format!("SolarHaze — {label}")
        } else if is_en {
            "SolarHaze — Background ready".into()
        } else {
            "SolarHaze — En bandeja del sistema".into()
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn setup_system_tray(app: &tauri::AppHandle) {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let is_en = tray_is_english(&state.db);
    let open_label = if is_en { "Open SolarHaze" } else { "Abrir SolarHaze" };
    let status_label = format_tray_server_status(&state.mobile.status(), is_en);
    let quit_label = if is_en { "Quit SolarHaze" } else { "Salir de SolarHaze" };

    let Ok(open_item) = MenuItem::with_id(app, "tray_open", open_label, true, None::<&str>) else {
        return;
    };
    let Ok(status_item) = MenuItem::with_id(app, "tray_status", &status_label, false, None::<&str>) else {
        return;
    };
    let Ok(sep) = PredefinedMenuItem::separator(app) else {
        return;
    };
    let Ok(quit_item) = MenuItem::with_id(app, "tray_quit", quit_label, true, None::<&str>) else {
        return;
    };
    let Ok(menu) = Menu::with_items(app, &[&open_item, &status_item, &sep, &quit_item]) else {
        return;
    };

    if let Ok(mut slot) = state.tray_status_item.lock() {
        *slot = Some(status_item);
    }

    let mut builder = TrayIconBuilder::with_id("solarhaze-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("SolarHaze")
        .on_menu_event(|app_h, event| match event.id().as_ref() {
            "tray_open" => {
                show_or_recreate_main_window(app_h);
            }
            "tray_quit" => {
                if let Some(st) = app_h.try_state::<AppState>() {
                    st.allow_real_exit.store(true, Ordering::SeqCst);
                    st.mobile.stop_for_exit();
                }
                app_h.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                show_or_recreate_main_window(tray.app_handle());
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    if let Err(e) = builder.build(app) {
        state.logger.warn(
            "tray",
            "No se pudo crear el ícono de bandeja del sistema",
            Some(e.to_string()),
        );
    } else {
        refresh_tray_status(app);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let start_in_background = std::env::args().any(|a| a == "--background");

    // Instancia única nativa: si SolarHaze ya está activo (con ventana o en bandeja), despierta esa instancia y sale
    let Some(instance_guard) = single_instance::acquire_or_focus_existing(start_in_background) else {
        return;
    };

    let db = Arc::new(Database::open().expect("No se pudo abrir la base de datos de SolarHaze"));
    let client = Client::builder()
        .pool_max_idle_per_host(8)
        .tcp_keepalive(Some(std::time::Duration::from_secs(30)))
        .build()
        .expect("Error creando cliente HTTP");

    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime error");
    let (proxy_port, proxy) = rt
        .block_on(async {
            stream_proxy::start_local_audio_server(db.covers_dir.clone(), client.clone()).await
        })
        .expect("No se pudo iniciar servidor local de audio");
    db.set_proxy_port(proxy_port);

    // Mantener el runtime de Axum vivo en un hilo dedicado ligero
    std::thread::spawn(move || {
        rt.block_on(std::future::pending::<()>());
    });

    let discord_http = client.clone();
    let yt = YouTubeEngine::new(client);
    let init_prefs = db.get_user_preferences();
    yt.set_region(&init_prefs.youtube_region);
    if init_prefs.ui_lang == "es" || init_prefs.ui_lang == "en" {
        yt.set_language(&init_prefs.ui_lang);
    }
    let yt_warm = yt.clone();

    // Escaneo inicial ligero en segundo plano si se importaron carpetas de Aura Player y aún no hay pistas locales
    let (local_cnt, _, _) = db.counts();
    if local_cnt == 0 {
        let db_bg = db.clone();
        std::thread::spawn(move || {
            if let Ok(folders) = db_bg.list_folders() {
                for f in folders {
                    let _ = scanner::scan_folder(&db_bg, f.id, &f.path, proxy_port);
                }
            }
        });
    }

    let logger = Arc::new(DiagLogger::new(&db.data_dir));
    proxy.set_logger(logger.clone());
    // Registrar cualquier panic interno en el archivo de diagnóstico antes de salir
    let panic_logger = logger.clone();
    std::panic::set_hook(Box::new(move |info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "desconocido".into());
        panic_logger.error("panic", &format!("Panic interno en {loc}"), Some(info.to_string()));
    }));
    let mobile = Arc::new(MobileServerController::new(
        db.clone(),
        yt.clone(),
        proxy.clone(),
        proxy_port,
        logger.clone(),
    ));
    let discord = Arc::new(DiscordRpcController::new(
        db.clone(),
        discord_http,
        logger.clone(),
    ));
    let allow_real_exit = Arc::new(AtomicBool::new(false));
    let app_state = AppState {
        db,
        yt,
        proxy,
        proxy_port,
        logger,
        mobile,
        discord,
        allow_real_exit,
        tray_status_item: Mutex::new(None),
        _instance_guard: instance_guard,
    };

    let app = tauri::Builder::default()
        .manage(app_state)
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app_h = window.app_handle();
                if let Some(state) = app_h.try_state::<AppState>() {
                    let real_exit = state.allow_real_exit.load(Ordering::SeqCst);
                    if !real_exit && state.db.is_background_server_enabled() {
                        if state.mobile.is_desktop_playing() {
                            // Audio activo en altavoces del PC: ocultar ventana sin cortar la música
                            api.prevent_close();
                            let _ = window.hide();
                            state.logger.info(
                                "tray",
                                "Ventana ocultada en bandeja (reproducción activa en PC)",
                            );
                        } else {
                            // Sin audio en PC: destruir WebView2 por completo para bajar RAM a ~20 MB
                            // mientras el servidor móvil sigue activo en la bandeja del sistema
                            state.discord.clear_presence();
                            state.mobile.mark_desktop_closed();
                            state.logger.info(
                                "tray",
                                "Interfaz WebView2 cerrada para ahorrar RAM; servidor móvil activo en bandeja",
                            );
                        }
                    }
                }
            }
        })
        .setup(move |app| {
            let state = app.state::<AppState>();
            let mob = state.mobile.clone();
            mob.set_app_handle(app.handle().clone());
            setup_system_tray(app.handle());
            single_instance::start_wake_listener(&state._instance_guard, app.handle().clone());

            if start_in_background {
                state.logger.info(
                    "tray",
                    "Iniciado en modo servidor silencioso (--background), sin procesos WebView2",
                );
            } else {
                create_or_focus_main_window_sync(app.handle());
            }

            tauri::async_runtime::spawn(async move {
                yt_warm.warm_visitor_id().await;
            });
            if mob.should_auto_start(start_in_background) {
                let app_for_mob = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = mob.start().await;
                    refresh_tray_status(&app_for_mob);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_folders,
            pick_and_scan_folder,
            rescan_all_folders,
            get_local_tracks,
            get_favorites,
            toggle_favorite,
            get_history,
            get_top_tracks,
            get_downloads,
            record_play,
            search_local_only,
            search_hybrid,
            resolve_track_stream,
            prefetch_tracks,
            search_track_sources,
            set_track_source,
            reset_track_source,
            clear_resolved_cache,
            get_discover_weekly,
            get_user_preferences,
            update_user_preferences,
            quit_application,
            check_for_updates,
            install_app_update,
            get_artist_profile,
            get_lyrics,
            translate_lyrics,
            start_mobile_server,
            stop_mobile_server,
            get_mobile_status,
            set_mobile_require_token,
            push_mobile_state,
            get_discord_status,
            update_discord_config,
            update_discord_presence,
            reconnect_discord,
            update_taskbar_controls,
            minimize_window_clean,
            download_track,
            get_system_metrics,
            open_external_url,
            get_error_logs,
            clear_error_logs,
            get_log_file_path,
            log_frontend_event,
            run_self_diagnostics,
            import_aura_favorites,
        ])
        .build(tauri::generate_context!())
        .expect("Error inicializando SolarHaze");

    app.run(|app_handle, event| match event {
        tauri::RunEvent::ExitRequested { api, code, .. } => {
            if code.is_none() {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    let real_exit = state.allow_real_exit.load(Ordering::SeqCst);
                    if !real_exit && state.db.is_background_server_enabled() {
                        api.prevent_exit();
                    }
                }
            }
        }
        tauri::RunEvent::Exit => {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.mobile.stop_for_exit();
                state.discord.shutdown_blocking();
            }
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn benchmark_solarhaze_engine() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = Arc::new(Database::open().expect("db"));
            let client = Client::builder().build().unwrap();
            let (port, proxy) = stream_proxy::start_local_audio_server(db.covers_dir.clone(), client.clone())
                .await
                .expect("proxy");
            let yt = YouTubeEngine::new(client.clone());

            // 1. Discover Weekly (vacío por defecto sin URL personal codificada)
            let t0 = Instant::now();
            let dw = spotify::fetch_discover_weekly(&client, None).await;
            assert!(dw.as_ref().map(|d| d.tracks.is_empty()).unwrap_or(false));
            println!("[BENCH] Discover Weekly (empty default): {:?} ({} ms)", dw.as_ref().map(|d| d.tracks.len()), t0.elapsed().as_millis());

            // 2. Hybrid Search ("TV Girl")
            let t1 = Instant::now();
            let (songs, artists, albums) = yt.search_music("TV Girl").await.unwrap_or_default();
            println!("[BENCH] YTM Search 'TV Girl': {} songs, {} artists, {} albums ({} ms)", songs.len(), artists.len(), albums.len(), t1.elapsed().as_millis());

            // 3. Stream Resolution cold + warm ("Wrestle with the id" - "SugarVision")
            let test_track = Track {
                id: "bench_wrestle".into(),
                title: "Wrestle with the id".into(),
                artist: "SugarVision".into(),
                album: "Descubrimiento Semanal".into(),
                duration_seconds: 145.0,
                cover: None,
                file_path: None,
                folder_id: None,
                is_online: true,
                is_spotify: true,
                is_download: false,
                video_id: None,
                source: Some("Spotify".into()),
                format: Some("STREAM".into()),
                play_count: 0,
                added_at: None,
            };
            let t2 = Instant::now();
            let cold = yt.resolve_stream(&db, &proxy, port, &test_track, true).await;
            println!("[BENCH] Cold Stream 'Wrestle with the id': {:?} (wall {} ms)", cold.as_ref().map(|r| (&r.method, r.elapsed_ms, &r.video_id)), t2.elapsed().as_millis());

            let t3 = Instant::now();
            let warm = yt.resolve_stream(&db, &proxy, port, &test_track, false).await;
            println!("[BENCH] Warm RAM Stream 'Wrestle with the id': {:?} (wall {} ms)", warm.as_ref().map(|r| (&r.method, r.elapsed_ms)), t3.elapsed().as_millis());

            // Verify actual audio bytes stream cleanly from our local Axum proxy
            if let Ok(ref res) = warm {
                let resp = client.get(&res.audio_url).header("Range", "bytes=0-1023").send().await;
                println!("[BENCH] Axum Proxy Range Test: {:?}", resp.as_ref().map(|r| (r.status(), r.headers().get("content-type").cloned())));
                assert!(resp.is_ok() && (resp.as_ref().unwrap().status().is_success() || resp.as_ref().unwrap().status().as_u16() == 206));
            }

            // 4. Artist Profile ("TV Girl")
            let t4 = Instant::now();
            let prof = spotify::fetch_artist_profile(&yt, &db, "TV Girl", None).await;
            println!("[BENCH] Artist Profile 'TV Girl': {:?} ({} ms)", prof.as_ref().map(|p| (&p.name, p.songs.len(), p.banner.is_some(), p.bio.is_some())), t4.elapsed().as_millis());

            // 5. Synced Lyrics ("Lovers Rock" - "TV Girl")
            let t5 = Instant::now();
            let lyr = lyrics::fetch_lyrics(&client, "Lovers Rock", "TV Girl", 213.0).await;
            println!("[BENCH] Lyrics 'Lovers Rock': {:?} ({} ms)", lyr.as_ref().map(|l| (l.synced, l.lines.len(), &l.source)), t5.elapsed().as_millis());

            // 6. Local DB & Aura Readonly Import Check
            let folders = db.list_folders().unwrap_or_default();
            println!("[BENCH] Folders imported (read-only from Aura): {:?}", folders.iter().map(|f| (&f.name, f.track_count)).collect::<Vec<_>>());
        });
    }

    fn make_mock_cand(id: &str, title: &str, artist: &str, dur: f64, source: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: source.into(),
            duration_seconds: dur,
            cover: None,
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
    fn test_canonical_keys_and_scoring_guards() {
        // 1. Misma canción con formato Spotify vs YouTube Music debe dar la misma clave canónica
        assert_eq!(
            db::canonical_track_key("XTC", "That's Really Super, Supergirl (Remastered 2001)"),
            db::canonical_track_key("XTC", "That's Really Super, Supergirl - Remastered 2001")
        );
        assert_eq!(
            db::canonical_track_key("Operation Ivy", "Yellin' in My Ear - 2007 Remaster"),
            db::canonical_track_key("Operation Ivy", "Yellin' In My Ear (2007 Remaster)")
        );
        assert_eq!(
            db::canonical_track_key("Mushi-P, Hatsune Miku", "ひとりぼっちクラブ (feat. 初音ミク)"),
            db::canonical_track_key("Mushi-P", "ひとりぼっちクラブ (con 初音ミク)")
        );
        // Variantes musicales reales (Live, Demo) NO se colapsan con la versión de estudio
        assert_ne!(
            db::canonical_track_key("Operation Ivy", "Yellin' In My Ear (2007 Remaster)"),
            db::canonical_track_key("Operation Ivy", "Yellin' In My Ear (Live)")
        );

        // 2. El bass cover de XTC debe ser descartado (-1000) mientras la pista oficial gana alto
        let xtc_official = make_mock_cand(
            "4HT7v-orQLw",
            "That's Really Super, Supergirl (Remastered 2001)",
            "XTC",
            201.0,
            "YouTube Music",
        );
        let xtc_bass_cover = make_mock_cand(
            "wIA0_kiFJkE",
            "XTC bass cover - That's Really Super, Supergirl",
            "tigerlight430",
            202.0,
            "YouTube Video",
        );
        assert!(youtube::score_candidate(&xtc_bass_cover, "That's Really Super, Supergirl - Remastered 2001", "XTC", 201.0, 0) < 0);
        assert!(youtube::score_candidate(&xtc_official, "That's Really Super, Supergirl - Remastered 2001", "XTC", 201.0, 0) >= 400);

        // 3. "Your Cover's Blown" NO debe rechazarse por contener "cover" en el título original
        let belle = make_mock_cand("gk49dYjfY-M", "Your Cover's Blown", "Belle and Sebastian", 360.0, "YouTube Music");
        assert!(youtube::score_candidate(&belle, "Your Cover's Blown", "Belle and Sebastian", 360.0, 0) >= 350);

        // 4. Sped up y slowed espaciado deben ser descartados
        let sped = make_mock_cand("CI6HheNfHeg", "TV Girl - lovers rock (sped up)", "m a r u?", 195.0, "YouTube Video");
        let slowed_spaced = make_mock_cand("flqEat-KR1U", "TV Girl - Lovers Rock ( s l o w e d + r e v e r b )", "yeuric", 243.0, "YouTube Video");
        assert!(youtube::score_candidate(&sped, "Lovers Rock", "TV Girl", 214.0, 0) < 0);
        assert!(youtube::score_candidate(&slowed_spaced, "Lovers Rock", "TV Girl", 214.0, 0) < 0);

        // 5. Otra canción completamente distinta del mismo artista DEBE ser descartada
        let wrong_song = make_mock_cand("XjrZizaIz9E", "peach (demo)", "Pacific Purgatory", 180.0, "YouTube Music");
        assert!(youtube::score_candidate(&wrong_song, "Attagirrrl", "Pacific Purgatory, kikiromi", 327.0, 0) < 0);

        // 6. Auto-curación de caché envenenado
        assert!(!youtube::is_cached_match_sane(
            "XTC bass cover - That's Really Super, Supergirl",
            "tigerlight430",
            "That's Really Super, Supergirl - Remastered 2001",
            "XTC"
        ));
        assert!(!youtube::is_cached_match_sane(
            "TV Girl - lovers rock (sped up)",
            "m a r u?",
            "Lovers Rock",
            "TV Girl"
        ));
        assert!(!youtube::is_cached_match_sane(
            "Operation Ivy- The Crowd",
            "Alec Phillips",
            "Yellin' in My Ear - 2007 Remaster",
            "Operation Ivy"
        ));
        assert!(youtube::is_cached_match_sane(
            "That's Really Super, Supergirl (Remastered 2001)",
            "XTC",
            "That's Really Super, Supergirl - Remastered 2001",
            "XTC"
        ));

        // 7. Deduplicación de Historial, Favoritos unificados y Override Manual en SQLite
        let mem_db = Database::open_in_memory().expect("mem db");
        let ytm_xtc = make_mock_cand(
            "4HT7v-orQLw",
            "That's Really Super, Supergirl (Remastered 2001)",
            "XTC",
            201.0,
            "YouTube Music",
        );
        let mut ytm_xtc = ytm_xtc;
        ytm_xtc.album = "Skylarking".into();

        let sp_xtc = Track {
            id: "spotify_1QSe34AvBgTBTpRK3RLpQe".into(),
            title: "That's Really Super, Supergirl - Remastered 2001".into(),
            artist: "XTC".into(),
            album: "Descubrimiento Semanal".into(),
            duration_seconds: 201.0,
            cover: None,
            file_path: None,
            folder_id: None,
            is_online: true,
            is_spotify: true,
            is_download: false,
            video_id: None,
            source: Some("Spotify".into()),
            format: Some("STREAM".into()),
            play_count: 0,
            added_at: None,
        };

        mem_db.record_play(&ytm_xtc).unwrap();
        mem_db.record_play(&sp_xtc).unwrap();
        let hist = mem_db.list_history().unwrap();
        assert_eq!(hist.len(), 1, "Debe fusionar las 2 versiones equivalentes en 1 sola entrada de Historial");
        assert_eq!(hist[0].album, "Skylarking");
        assert_eq!(hist[0].video_id.as_deref(), Some("4HT7v-orQLw"));

        // Favorito agregado como YTM y quitado desde la versión Spotify -> se unifican!
        assert!(mem_db.toggle_favorite(&ytm_xtc).unwrap());
        assert_eq!(mem_db.list_favorites().unwrap().len(), 1);
        assert!(!mem_db.toggle_favorite(&sp_xtc).unwrap());
        assert_eq!(mem_db.list_favorites().unwrap().len(), 0);

        // Override manual sobrevive a limpieza del caché automático
        mem_db.save_manual_video_override(&sp_xtc, "4HT7v-orQLw", "That's Really Super, Supergirl (Remastered 2001)", "XTC", "YouTube Music");
        mem_db.clear_auto_resolved_cache();
        assert_eq!(
            mem_db.get_manual_video_override(&sp_xtc).map(|v| v.0).as_deref(),
            Some("4HT7v-orQLw")
        );
    }

    #[test]
    fn test_live_ytm_resolution_for_14_cases() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = Database::open_in_memory().expect("db");
            let client = Client::builder().build().unwrap();
            let yt = YouTubeEngine::new(client);

            let cases = [
                ("XTC", "That's Really Super, Supergirl - Remastered 2001", 201.0, Some("4HT7v-orQLw")),
                ("TV Girl", "Lovers Rock", 214.0, Some("j_sG_Juncn8")),
                ("TV Girl", "Louise", 195.0, Some("qMwRRV_mFQE")),
                ("Jordana", "Better in the Dark", 156.0, Some("pqZOj9O8bxc")),
                ("Pacific Purgatory, kikiromi", "Attagirrrl", 327.0, Some("nmw2Aul93Rw")),
                ("Smoking Popes", "I Know You Love Me", 196.0, Some("XKmYOTfmykQ")),
                ("Pinhead Gunpowder", "Losers of the Year", 165.0, Some("1j5UHfRQrkI")),
                ("Operation Ivy", "Yellin' in My Ear - 2007 Remaster", 94.0, Some("G1KYVJxSUyQ")),
                ("Mega Mango", "Something in the Air", 147.0, Some("gRiFLf2Xw5M")),
                ("The Rat Utopia Experiment", "Creature Comfort", 249.0, Some("l0-KnE8q-cA")),
                ("The Rentals", "The Love I'm Searching For", 216.0, Some("YhP3WWqufxQ")),
                ("doefriends", "How to Feel Alive", 178.0, Some("ql2OxmMjtjU")),
                ("Mushi-P, Hatsune Miku", "ひとりぼっちクラブ (feat. 初音ミク)", 222.0, Some("W0QD3_2VUlE")),
                ("osokiro, lamefucc", "Cartoon Wound", 135.0, Some("tPlF1aMspug")),
            ];

            for (artist, title, dur, expected_vid) in cases {
                let tr = Track {
                    id: format!("spotify_test_{}", db::normalize_key(artist, title)),
                    title: title.into(),
                    artist: artist.into(),
                    album: "Descubrimiento Semanal".into(),
                    duration_seconds: dur,
                    cover: None,
                    file_path: None,
                    folder_id: None,
                    is_online: true,
                    is_spotify: true,
                    is_download: false,
                    video_id: None,
                    source: Some("Spotify".into()),
                    format: Some("STREAM".into()),
                    play_count: 0,
                    added_at: None,
                };
                let res = yt.resolve_video_id(&db, &tr, true).await;
                println!("[RESOLVE TEST] {artist} - {title} => {:?}", res);
                let (vid, rtitle, rartist, rsrc) = res.expect("should resolve");
                if let Some(exp) = expected_vid {
                    assert_eq!(
                        vid, exp,
                        "Expected {exp} for {artist} - {title}, got {vid} ({rtitle} / {rartist} / {rsrc})"
                    );
                }
            }
        });
    }

    #[test]
    fn test_official_cover_promotion_and_multicodec_proxy() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = Database::open_in_memory().expect("mem db");
            let client = Client::builder().build().unwrap();
            let (port, proxy) = stream_proxy::start_local_audio_server(db.covers_dir.clone(), client.clone())
                .await
                .expect("proxy");
            let yt = YouTubeEngine::new(client.clone());

            // 1. Proxy /health check
            let health = client
                .get(format!("http://127.0.0.1:{port}/health"))
                .send()
                .await
                .expect("health req");
            assert!(health.status().is_success());

            // 2. Búsqueda con error de tipeo ("Hold me baby kiss kis kiss do do dos")
            // Debe promover la canción oficial de estudio (THE DO DO DO's - MIRACLE) con carátula cuadrada oficial (NO ytimg.com)
            let (songs, _, _) = yt
                .search_music("Hold me baby kiss kis kiss do do dos")
                .await
                .expect("search_music");
            assert!(!songs.is_empty(), "Debe devolver resultados");
            let first = &songs[0];
            println!(
                "[COVER TEST] #1 => {} - {} | album={} | src={:?} | cover={:?}",
                first.title, first.artist, first.album, first.source, first.cover
            );
            assert!(
                first.title.to_lowercase().contains("hold me baby"),
                "El resultado #1 debe ser Hold me baby, llegó: {}",
                first.title
            );
            assert!(
                !youtube::is_youtube_video_thumb(first.cover.as_deref()),
                "La carátula #1 NO puede ser una miniatura de YouTube (ytimg.com): {:?}",
                first.cover
            );
            assert_eq!(
                first.source.as_deref(),
                Some("YouTube Music"),
                "Debe promover la canción oficial de estudio"
            );

            // 3. Resolución multi-codec (Opus/WebM preferido para Linux + AAC/MP4 fallback)
            let res_opus = yt
                .resolve_stream_with_codec(&db, &proxy, port, first, true, Some("opus"))
                .await
                .expect("resolve opus");
            println!(
                "[CODEC TEST] primary={:?}/{:?} fallback={:?}/{:?} url={}",
                res_opus.codec, res_opus.mime_type, res_opus.fallback_codec, res_opus.fallback_mime_type, res_opus.audio_url
            );
            assert_eq!(res_opus.codec.as_deref(), Some("opus"));
            assert_eq!(res_opus.mime_type.as_deref(), Some("audio/webm"));
            assert!(res_opus.fallback_audio_url.is_some(), "Debe incluir URL fallback AAC");
            assert_eq!(res_opus.fallback_codec.as_deref(), Some("aac"));

            // Probar HEAD y Range sobre el proxy local (simula WebKitGTK / GStreamer souphttpsrc)
            let head_resp = client.head(&res_opus.audio_url).send().await.expect("HEAD primary");
            assert!(head_resp.status().is_success(), "HEAD debe responder 200, llegó {}", head_resp.status());
            assert_eq!(
                head_resp.headers().get("content-type").and_then(|v| v.to_str().ok()),
                Some("audio/webm")
            );
            assert_eq!(
                head_resp.headers().get("accept-ranges").and_then(|v| v.to_str().ok()),
                Some("bytes")
            );

            let range_resp = client
                .get(&res_opus.audio_url)
                .header("Range", "bytes=0-1023")
                .send()
                .await
                .expect("Range primary");
            assert!(range_resp.status().as_u16() == 206 || range_resp.status().is_success());

            // Cambiar a AAC desde caché RAM (0 ms, sin re-consultar a YouTube)
            let res_aac = yt
                .resolve_stream_with_codec(&db, &proxy, port, first, false, Some("aac"))
                .await
                .expect("resolve aac");
            assert_eq!(res_aac.codec.as_deref(), Some("aac"));
            assert_eq!(res_aac.mime_type.as_deref(), Some("audio/mp4"));

            // 4. Autodiagnóstico completo
            let diag = diagnostics::run_self_diagnostics(&db, &yt, port).await;
            println!("[DIAG TEST] overall={} checks={}", diag.overall_status, diag.checks.len());
            assert!(diag.checks.len() >= 6);
            assert!(diag.checks.iter().any(|c| c.id == "proxy_health" && c.status == "ok"));
            assert!(diag.checks.iter().any(|c| c.id == "stream_extract" && c.status == "ok"));
        });
    }

    #[test]
    #[ignore = "Live network QA verification for v1.2.1 (run manually with -- --ignored --nocapture)"]
    fn test_v121_qa_live_matrix() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = Database::open_in_memory().expect("mem db");
            let client = Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .unwrap();
            let yt = YouTubeEngine::new(client.clone());

            // 1. SH-01: Identidad de artista con coma/signos ("Um, Jennifer?") via browse_id y via nombre directo
            let (um_songs, um_artists, _) = yt.search_music("Um, Jennifer?").await.expect("search Um, Jennifer?");
            println!(
                "[SH-01 LIVE] search('Um, Jennifer?') => songs={} artists={:?}",
                um_songs.len(),
                um_artists.iter().map(|a| (&a.name, &a.browse_id)).collect::<Vec<_>>()
            );
            let um_browse_id = um_artists
                .iter()
                .find(|a| a.name.to_lowercase().contains("jennifer"))
                .and_then(|a| a.browse_id.clone());

            let prof_by_id = spotify::fetch_artist_profile(&yt, &db, "Um, Jennifer?", um_browse_id.as_deref())
                .await
                .expect("profile Um, Jennifer? by browse_id");
            println!(
                "[SH-01 LIVE BY ID] name='{}' not_found={} songs={} source={:?} bio_url={:?}",
                prof_by_id.name,
                prof_by_id.not_found,
                prof_by_id.songs.len(),
                prof_by_id.listeners_source,
                prof_by_id.bio_url
            );
            assert!(
                prof_by_id.name.to_lowercase().contains("jennifer"),
                "SH-01 FAIL: esperaba Um, Jennifer?, llegó '{}'",
                prof_by_id.name
            );
            assert!(!prof_by_id.not_found, "SH-01 FAIL: Um, Jennifer? marcado como not_found");
            for tr in &prof_by_id.songs {
                let tl = tr.title.to_lowercase();
                let al = tr.artist.to_lowercase();
                assert!(
                    !tl.contains("das haut mich nicht um") && !al.contains("ludmilla"),
                    "SH-01 CONTAMINACION: {} - {}",
                    tr.artist,
                    tr.title
                );
            }

            let prof_by_name = spotify::fetch_artist_profile(&yt, &db, "Um, Jennifer?", None)
                .await
                .expect("profile Um, Jennifer? by name");
            println!(
                "[SH-01 LIVE BY NAME] name='{}' not_found={} songs={}",
                prof_by_name.name,
                prof_by_name.not_found,
                prof_by_name.songs.len()
            );
            assert!(
                prof_by_name.name.to_lowercase().contains("jennifer"),
                "SH-01 BY NAME FAIL: llegó '{}'",
                prof_by_name.name
            );

            // Artista inexistente debe reportar not_found = true y 0 canciones
            let prof_missing = spotify::fetch_artist_profile(&yt, &db, "NoExisteArtistaZZQ998877", None)
                .await
                .expect("profile missing");
            println!(
                "[SH-01/SH-07 MISSING] name='{}' not_found={} songs={} bio={:?}",
                prof_missing.name,
                prof_missing.not_found,
                prof_missing.songs.len(),
                prof_missing.bio
            );
            assert!(prof_missing.not_found, "Artista inexistente debe marcar not_found=true");
            assert!(prof_missing.songs.is_empty(), "Artista inexistente no debe inventar pistas");

            // 2. SH-02: Letras de MIRACLE (THE DO DO DO's) JAMAS deben cruzar con Hold me baby
            let miracle_lyrics = lyrics::fetch_lyrics(&client, "MIRACLE", "THE DO DO DO's", 141.0).await;
            println!(
                "[SH-02 LIVE] MIRACLE lyrics => {:?}",
                miracle_lyrics.as_ref().map(|l| (&l.source, l.synced, l.lines.len(), l.lines.first().map(|x| &x.text)))
            );
            if let Ok(ref lyr) = miracle_lyrics {
                let joined = lyr.lines.iter().map(|l| l.text.to_lowercase()).collect::<Vec<_>>().join(" ");
                assert!(
                    !joined.contains("hold me baby") && !joined.contains("kiss!kiss!kiss"),
                    "SH-02 FAIL: MIRACLE devolvió letras de Hold me baby!"
                );
            }

            // 3. Búsqueda japonesa y Romaji->japonés sin restricción de relevancia (manteniendo filtro de filas vacías)
            let (romaji_s, romaji_a, _) = yt.search_music("gomenne").await.expect("search romaji");
            println!(
                "[SEARCH LIVE ROMAJI] 'gomenne' => songs={} artists={}",
                romaji_s.len(),
                romaji_a.len()
            );
            assert!(romaji_s.len() >= 10, "Búsqueda Romaji debe devolver catálogo amplio: {}", romaji_s.len());

            let (jp_s, _, _) = yt.search_music("夜明け").await.expect("search jp");
            println!("[SH-04 LIVE JP] '夜明け' => songs={}", jp_s.len());
            assert!(!jp_s.is_empty(), "SH-04 FAIL: búsqueda japonesa vacía");
            for s in &jp_s {
                assert!(!s.title.trim().is_empty(), "SH-04 FAIL: título vacío en búsqueda japonesa");
            }

            // 4. SH-05: Carátula oficial cuadrada para Hold me baby kiss kis kiss do do dos
            let (hmb_s, _, _) = yt
                .search_music("Hold me baby kiss kis kiss do do dos")
                .await
                .expect("search hold me baby");
            assert!(!hmb_s.is_empty());
            println!(
                "[SH-05 LIVE] #1='{}' - '{}' | cover={:?}",
                hmb_s[0].title, hmb_s[0].artist, hmb_s[0].cover
            );
            assert!(hmb_s[0].title.to_lowercase().contains("hold me baby"));
            assert!(!youtube::is_youtube_video_thumb(hmb_s[0].cover.as_deref()));

            // 5. SH-08: Romaji selectivo en canción bilingüe EN+JP (Mei Semones - Shinju)
            let shinju_lines = vec![
                models::LyricsLine { time: 1.0, text: "I love you so much right now".into() },
                models::LyricsLine { time: 5.0, text: "夜明けの空を見上げて".into() },
                models::LyricsLine { time: 9.0, text: "Holding on to the summer light".into() },
                models::LyricsLine { time: 13.0, text: "ありがとう、また明日".into() },
            ];
            let tr_res = lyrics::translate_and_romanize_lyrics(
                &client,
                &db,
                "qa_shinju_en_jp",
                &shinju_lines,
                "es",
            )
            .await
            .expect("translate shinju");
            println!("[SH-08 LIVE] Shinju Romaji/Tr => {:?}", tr_res.lines);
            assert!(
                tr_res.lines[0].romaji.is_empty(),
                "SH-08 FAIL: línea en inglés recibió romaji: '{}'",
                tr_res.lines[0].romaji
            );
            assert!(
                tr_res.lines[2].romaji.is_empty(),
                "SH-08 FAIL: línea en inglés recibió romaji: '{}'",
                tr_res.lines[2].romaji
            );
            assert!(
                !tr_res.lines[1].romaji.is_empty() && !tr_res.lines[3].romaji.is_empty(),
                "SH-08 FAIL: líneas japonesas deben recibir romaji"
            );

            // 6. SH-07: Verificación bio artista real conocido (Mild High Club)
            let mhc = spotify::fetch_artist_profile(&yt, &db, "Mild High Club", None)
                .await
                .expect("mhc profile");
            println!(
                "[SH-07 LIVE] Mild High Club => bio_len={} bio_url={:?} listeners={:?} src={:?}",
                mhc.bio.as_ref().map(|b| b.len()).unwrap_or(0),
                mhc.bio_url,
                mhc.listeners,
                mhc.listeners_source
            );
            if mhc.bio.is_some() {
                assert!(mhc.bio_url.is_some(), "SH-07: bio presente debe incluir bio_url verificable");
            }
        });
    }

    #[test]
    #[ignore = "Real end-to-end click -> playing benchmark with Axum stream_proxy + Chromium/Edge"]
    fn test_v121_live_playback_timing_benchmark() {
        use axum::{extract::Query, response::Html, routing::get, Json, Router};
        use std::collections::HashMap;

        let script_path = std::env::var("SOLARHAZE_QA_SCRIPT")
            .expect("Set SOLARHAZE_QA_SCRIPT to qa_browser_suite.mjs path");

        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let base_db = Database::open_in_memory().expect("mem db");
            let client = Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .unwrap();
            let (proxy_port, proxy) =
                stream_proxy::start_local_audio_server(base_db.covers_dir.clone(), client.clone())
                    .await
                    .expect("proxy");
            let qa_log_dir = std::env::temp_dir().join("solarhaze_qa_bench_log");
            let qa_logger = Arc::new(logger::DiagLogger::new(&qa_log_dir));
            qa_logger.clear();
            proxy.set_logger(qa_logger.clone());

            // Collect real local audio files from user's Music directory (or temp WAVs if none)
            let mut local_files: Vec<(String, std::path::PathBuf)> = Vec::new();
            if let Some(home) = dirs::audio_dir() {
                let mut stack = vec![home];
                while let Some(dir) = stack.pop() {
                    if local_files.len() >= 10 {
                        break;
                    }
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for entry in rd.flatten() {
                            let p = entry.path();
                            if p.is_dir() {
                                stack.push(p);
                            } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                                let ext_l = ext.to_lowercase();
                                if matches!(ext_l.as_str(), "m4a" | "mp3" | "wav" | "ogg" | "flac") {
                                    let label = p
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("local")
                                        .to_string();
                                    local_files.push((label, p));
                                    if local_files.len() >= 10 {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let cold_cases: Vec<(&str, &str, f64, &str)> = vec![
                ("Heart Attack Man", "Old Enough 2 Die", 163.0, "ohL9h8zgG9Q"),
                ("Seto Kazuya", "ブギウギハロウィン-Boogie Woogie Halloween-", 195.0, "2kIegsdRJps"),
                ("THE DO DO DO's", "Hold me baby,kiss!kiss!kiss!", 200.0, "gGZ_zZsije8"),
                ("Mild High Club", "Homage", 177.0, "4u7kNELI76A"),
                ("TV Girl", "Lovers Rock", 214.0, "j_sG_Juncn8"),
                ("Kaneko Ayano", "Gomenne", 228.0, "bjNKmG5WrPM"),
            ];

            let local_files_arc = Arc::new(local_files);
            let cold_cases_arc = Arc::new(
                cold_cases
                    .into_iter()
                    .map(|(a, t, d, v)| (a.to_string(), t.to_string(), d, v.to_string()))
                    .collect::<Vec<_>>(),
            );
            let proxy_arc = Arc::new(proxy);
            let client_arc = client.clone();

            let lf_plan = local_files_arc.clone();
            let cc_plan = cold_cases_arc.clone();
            let lf_res = local_files_arc.clone();
            let p_res_l = proxy_arc.clone();
            let cc_res = cold_cases_arc.clone();
            let p_res_c = proxy_arc.clone();
            let c_res_c = client_arc.clone();

            let player_html = r#"<!doctype html><html><body>
<audio id="a" preload="auto"></audio>
<script>
window.__runClickToPlaying = async (endpoint) => {
  const clickAt = performance.now();
  const audio = document.getElementById('a');
  audio.pause();
  audio.removeAttribute('src');
  let waitingCount = 0;
  let loadedMetadataMs = -1;
  let resolveMs = -1;
  try {
    const res = await fetch(endpoint);
    const data = await res.json();
    resolveMs = performance.now() - clickAt;
    if (!data.audio_url) {
      return { ok: false, resolveMs, loadedMetadataMs, clickToPlayingMs: -1, waitingCount, source: data.error || 'err' };
    }
    const candidates = [data.audio_url];
    if (data.fallback_audio_url && data.fallback_audio_url !== data.audio_url) {
      candidates.push(data.fallback_audio_url);
    }
    let lastErr = 'unknown';
    for (let idx = 0; idx < candidates.length; idx++) {
      const url = candidates[idx];
      const attempt = await new Promise((resolve) => {
        let done = false;
        const timer = setTimeout(() => {
          if (done) return;
          done = true;
          cleanup();
          resolve({ ok: false, err: 'timeout' });
        }, 12000);
        const onMeta = () => { if (loadedMetadataMs < 0) loadedMetadataMs = performance.now() - clickAt; };
        const onWait = () => { waitingCount++; };
        const onPlaying = () => {
          if (done) return;
          done = true;
          const clickToPlayingMs = performance.now() - clickAt;
          cleanup();
          audio.pause();
          resolve({ ok: true, clickToPlayingMs });
        };
        const onError = () => {
          if (done) return;
          done = true;
          cleanup();
          resolve({ ok: false, err: 'audio_error_' + (audio.error?.code || 0) });
        };
        const cleanup = () => {
          clearTimeout(timer);
          audio.removeEventListener('loadedmetadata', onMeta);
          audio.removeEventListener('waiting', onWait);
          audio.removeEventListener('playing', onPlaying);
          audio.removeEventListener('error', onError);
        };
        audio.addEventListener('loadedmetadata', onMeta);
        audio.addEventListener('waiting', onWait);
        audio.addEventListener('playing', onPlaying);
        audio.addEventListener('error', onError);
        audio.volume = 0.01;
        audio.src = url;
        audio.load();
        audio.play().catch((e) => {
          if (done) return;
          done = true;
          cleanup();
          resolve({ ok: false, err: String(e) });
        });
      });
      if (attempt.ok) {
        const tag = idx === 0 ? (data.source_label || '') : ((data.source_label || '') + '+fallback');
        return { ok: true, resolveMs, loadedMetadataMs, clickToPlayingMs: attempt.clickToPlayingMs, waitingCount, source: tag };
      }
      lastErr = attempt.err;
    }
    return { ok: false, resolveMs, loadedMetadataMs, clickToPlayingMs: performance.now() - clickAt, waitingCount, source: lastErr };
  } catch (e) {
    return { ok: false, resolveMs, loadedMetadataMs, clickToPlayingMs: -1, waitingCount, source: String(e) };
  }
};
</script></body></html>"#;

            let app = Router::new()
                .route("/qa/player.html", get(move || async move { Html(player_html) }))
                .route(
                    "/qa/plan",
                    get(move || {
                        let lf = lf_plan.clone();
                        let cc = cc_plan.clone();
                        async move {
                            let local: Vec<_> = lf
                                .iter()
                                .enumerate()
                                .map(|(i, (lbl, _))| {
                                    serde_json::json!({
                                        "label": lbl,
                                        "endpoint": format!("/qa/resolve_local?idx={i}")
                                    })
                                })
                                .collect();
                            let cold: Vec<_> = cc
                                .iter()
                                .enumerate()
                                .map(|(i, (a, t, _, _))| {
                                    serde_json::json!({
                                        "label": format!("{a} - {t}"),
                                        "endpoint": format!("/qa/resolve_cold?idx={i}")
                                    })
                                })
                                .collect();
                            Json(serde_json::json!({ "local": local, "cold": cold }))
                        }
                    }),
                )
                .route(
                    "/qa/resolve_local",
                    get(move |Query(q): Query<HashMap<String, String>>| {
                        let lf = lf_res.clone();
                        let _proxy = p_res_l.clone();
                        async move {
                            let idx: usize = q.get("idx").and_then(|v| v.parse().ok()).unwrap_or(0);
                            if let Some((_, path)) = lf.get(idx) {
                                let t0 = std::time::Instant::now();
                                let audio_url = stream_proxy::ProxyState::local_file_url(
                                    proxy_port,
                                    &path.to_string_lossy(),
                                );
                                Json(serde_json::json!({
                                    "audio_url": audio_url,
                                    "source_label": "local-disk",
                                    "elapsed_ms": t0.elapsed().as_millis()
                                }))
                            } else {
                                Json(serde_json::json!({ "error": "bad idx" }))
                            }
                        }
                    }),
                )
                .route(
                    "/qa/resolve_cold",
                    get(move |Query(q): Query<HashMap<String, String>>| {
                        let cc = cc_res.clone();
                        let proxy = p_res_c.clone();
                        let client = c_res_c.clone();
                        async move {
                            let idx: usize = q.get("idx").and_then(|v| v.parse().ok()).unwrap_or(0);
                            if let Some((artist, title, dur, vid)) = cc.get(idx) {
                                // Fresh YouTubeEngine + fresh in-memory DB => guaranteed 100% COLD stream resolution!
                                let fresh_db = Database::open_in_memory().expect("fresh mem db");
                                let fresh_yt = YouTubeEngine::new(client.clone());
                                let tr = Track {
                                    id: format!("qa_cold_{idx}"),
                                    title: title.clone(),
                                    artist: artist.clone(),
                                    album: String::new(),
                                    duration_seconds: *dur,
                                    cover: None,
                                    file_path: None,
                                    folder_id: None,
                                    is_online: true,
                                    is_spotify: false,
                                    is_download: false,
                                    video_id: Some(vid.clone()),
                                    source: Some("YouTube Music".into()),
                                    format: Some("STREAM".into()),
                                    play_count: 0,
                                    added_at: None,
                                };
                                match fresh_yt
                                    .resolve_stream_with_codec(&fresh_db, &proxy, proxy_port, &tr, true, Some("aac"))
                                    .await
                                {
                                    Ok(res) => Json(serde_json::json!({
                                        "audio_url": res.audio_url,
                                        "fallback_audio_url": res.fallback_audio_url,
                                        "compat_audio_url": res.compat_audio_url,
                                        "source_label": res.source_label,
                                        "elapsed_ms": res.elapsed_ms,
                                        "codec": res.codec
                                    })),
                                    Err(e) => Json(serde_json::json!({ "error": e })),
                                }
                            } else {
                                Json(serde_json::json!({ "error": "bad idx" }))
                            }
                        }
                    }),
                );

            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
            let bridge_port = listener.local_addr().unwrap().port();
            let srv = tokio::spawn(async move {
                let _ = axum::serve(listener, app).await;
            });

            let status = tokio::process::Command::new("node")
                .arg(&script_path)
                .env("SOLARHAZE_LIVE_BRIDGE_URL", format!("http://127.0.0.1:{bridge_port}"))
                .status()
                .await
                .expect("run node qa_browser_suite.mjs");

            srv.abort();
            for entry in qa_logger.list() {
                println!("[PROXY LOG] [{}] {} | {:?}", entry.level, entry.message, entry.details);
            }
            assert!(status.success(), "Live playback timing benchmark failed");
        });
    }

    #[test]
    #[ignore = "Verify 30/30 chunks past 1MiB without HTTP 403 across 6 real songs"]
    fn test_v124_rust_stream_stability() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let c_yt = Client::builder().pool_max_idle_per_host(8).build().unwrap();
            let db = Database::open_in_memory().unwrap();
            let (port, proxy) = stream_proxy::start_local_audio_server(db.covers_dir.clone(), c_yt.clone())
                .await
                .unwrap();
            let yt = YouTubeEngine::new(c_yt.clone());

            let mut ok_chunks = 0;
            let mut total_chunks = 0;
            for (name, ytid) in [
                ("Old Enough 2 Die", "ohL9h8zgG9Q"),
                ("Seto Kazuya", "2kIegsdRJps"),
                ("Hold me baby", "gGZ_zZsije8"),
                ("Homage", "4u7kNELI76A"),
                ("Gomenne", "bjNKmG5WrPM"),
                ("XTC", "4HT7v-orQLw"),
            ] {
                let tr = Track {
                    id: format!("t_{ytid}"),
                    title: name.into(),
                    artist: "Test".into(),
                    album: String::new(),
                    duration_seconds: 180.0,
                    cover: None,
                    file_path: None,
                    folder_id: None,
                    is_online: true,
                    is_spotify: false,
                    is_download: false,
                    video_id: Some(ytid.into()),
                    source: Some("YouTube Music".into()),
                    format: Some("STREAM".into()),
                    play_count: 0,
                    added_at: None,
                };
                let res = yt.resolve_stream_with_codec(&db, &proxy, port, &tr, true, Some("aac")).await.unwrap();
                let mut statuses = Vec::new();
                for rng in ["bytes=0-", "bytes=0-1048575", "bytes=1048576-", "bytes=1048576-2097151", "bytes=2097152-"] {
                    total_chunks += 1;
                    let r = c_yt.get(&res.audio_url).header("Range", rng).send().await.unwrap();
                    let st = r.status().as_u16();
                    // 416 es válido si el archivo pesa menos de 2 MiB (ej. Opus)
                    if st == 200 || st == 206 || st == 416 {
                        ok_chunks += 1;
                    }
                    statuses.push(format!("{rng}=>{st}"));
                }
                println!("[STABILITY] {name} (codec={:?}, {}ms): {}", res.codec, res.elapsed_ms, statuses.join(" | "));
            }
            println!("=== [STABILITY] SCORE: {ok_chunks}/{total_chunks} ===");
            assert_eq!(ok_chunks, total_chunks, "Every range chunk past 1MiB must succeed without 403!");
        });
    }
}
