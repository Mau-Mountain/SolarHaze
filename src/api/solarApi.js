/**
 * solarApi.js — Puente unificado hacia el backend nativo en Rust (Tauri v2).
 * Importa las APIs de Tauri de forma estática para eliminar retrasos de carga dinámica en clics y ventana.
 */
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { listen } from '@tauri-apps/api/event'

export const isTauriEnv = () =>
  typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__)

function tauriInvoke(cmd, args = {}) {
  if (isTauriEnv()) {
    return invoke(cmd, args)
  }
  return Promise.resolve(null)
}

export const solarApi = {
  getFolders: () => tauriInvoke('get_folders'),
  pickAndScanFolder: () => tauriInvoke('pick_and_scan_folder'),
  rescanAllFolders: () => tauriInvoke('rescan_all_folders'),
  getLocalTracks: (folderId = null) => tauriInvoke('get_local_tracks', { folderId }),
  getFavorites: () => tauriInvoke('get_favorites'),
  toggleFavorite: (track) => tauriInvoke('toggle_favorite', { track }),
  getHistory: () => tauriInvoke('get_history'),
  getTopTracks: () => tauriInvoke('get_top_tracks'),
  getDownloads: () => tauriInvoke('get_downloads'),
  recordPlay: (track) => tauriInvoke('record_play', { track }),
  searchLocalOnly: (query) => tauriInvoke('search_local_only', { query }),
  searchHybrid: (query) => tauriInvoke('search_hybrid', { query }),
  resolveTrackStream: (track, forceFresh = false, preferredCodec = null) =>
    tauriInvoke('resolve_track_stream', { track, forceFresh, preferredCodec }),
  prefetchTracks: (tracks) => tauriInvoke('prefetch_tracks', { tracks }),
  searchTrackSources: (track) => tauriInvoke('search_track_sources', { track }),
  setTrackSource: (track, chosen) => tauriInvoke('set_track_source', { track, chosen }),
  resetTrackSource: (track) => tauriInvoke('reset_track_source', { track }),
  clearResolvedCache: () => tauriInvoke('clear_resolved_cache'),
  getDiscoverWeekly: (customUrl = null) =>
    tauriInvoke('get_discover_weekly', { customUrl }),
  getUserPreferences: () => tauriInvoke('get_user_preferences'),
  updateUserPreferences: (
    discoverPlaylistUrl,
    youtubeRegion,
    lyricsLang,
    uiLang = 'auto',
    resolvedLang = null,
    backgroundServerEnabled = null,
    launchAtStartup = null
  ) =>
    tauriInvoke('update_user_preferences', {
      discoverPlaylistUrl,
      youtubeRegion,
      lyricsLang,
      uiLang,
      resolvedLang,
      backgroundServerEnabled,
      launchAtStartup
    }),
  quitApplication: () => tauriInvoke('quit_application'),
  checkForUpdates: () => tauriInvoke('check_for_updates'),
  installAppUpdate: () => tauriInvoke('install_app_update'),
  getArtistProfile: (artistName, browseId = null) =>
    tauriInvoke('get_artist_profile', { artistName, browseId }),
  getLyrics: (title, artist, durationSeconds = 0) =>
    tauriInvoke('get_lyrics', { title, artist, durationSeconds }),
  translateLyrics: (trackKey, lines, targetLang = 'es') =>
    tauriInvoke('translate_lyrics', { trackKey, lines, targetLang }),
  startMobileServer: () => tauriInvoke('start_mobile_server'),
  stopMobileServer: () => tauriInvoke('stop_mobile_server'),
  getMobileStatus: () => tauriInvoke('get_mobile_status'),
  setMobileRequireToken: (requireToken) =>
    tauriInvoke('set_mobile_require_token', { requireToken }),
  pushMobileState: (desktopState) =>
    tauriInvoke('push_mobile_state', { desktopState }).catch(() => {}),
  getDiscordStatus: () => tauriInvoke('get_discord_status'),
  updateDiscordConfig: (config) => tauriInvoke('update_discord_config', { config }),
  updateDiscordPresence: (payload) =>
    tauriInvoke('update_discord_presence', { payload }).catch(() => {}),
  reconnectDiscord: () => tauriInvoke('reconnect_discord'),
  updateTaskbarControls: (isPlaying, isFavorite, hasTrack) =>
    tauriInvoke('update_taskbar_controls', { isPlaying, isFavorite, hasTrack }).catch(() => {}),
  downloadTrack: (track) => tauriInvoke('download_track', { track }),
  getSystemMetrics: () => tauriInvoke('get_system_metrics'),
  getErrorLogs: () => tauriInvoke('get_error_logs'),
  clearErrorLogs: () => tauriInvoke('clear_error_logs'),
  getLogFilePath: () => tauriInvoke('get_log_file_path'),
  logFrontendEvent: (level, module, message, details = null) =>
    tauriInvoke('log_frontend_event', { level, module, message, details }).catch(() => {}),
  runSelfDiagnostics: () => tauriInvoke('run_self_diagnostics'),
  importAuraFavorites: () => tauriInvoke('import_aura_favorites'),
  openExternalUrl: (url) => {
    if (!url) return
    if (isTauriEnv()) return tauriInvoke('open_external_url', { url })
    window.open(url, '_blank', 'noopener,noreferrer')
  },

  // Escucha de comandos desde SolarHaze Móvil (LAN Axum)
  onMobileCommand: async (handler) => {
    if (!isTauriEnv()) return () => {}
    return listen('mobile-command', (ev) => handler(ev.payload))
  },

  // Escucha de clics en los botones miniatura de la barra de tareas de Windows (ITaskbarList3)
  onTaskbarCommand: async (handler) => {
    if (!isTauriEnv()) return () => {}
    return listen('taskbar-command', (ev) => handler(ev.payload))
  },

  // Escucha de progreso de descarga/instalación del auto-actualizador (GitHub Releases)
  onUpdateProgress: async (handler) => {
    if (!isTauriEnv()) return () => {}
    return listen('update-progress', (ev) => handler(ev.payload))
  },

  // Controles de ventana Tauri v2 (síncronos sobre el handle nativo, sin await import)
  minimize: async () => {
    if (!isTauriEnv()) return
    try {
      await tauriInvoke('minimize_window_clean')
    } catch {
      await getCurrentWindow().minimize()
    }
  },
  toggleMaximize: async () => {
    if (!isTauriEnv()) return false
    const win = getCurrentWindow()
    await win.toggleMaximize()
    return win.isMaximized().catch(() => false)
  },
  isMaximized: async () => {
    if (!isTauriEnv()) return false
    return getCurrentWindow().isMaximized().catch(() => false)
  },
  onWindowResize: async (handler) => {
    if (!isTauriEnv()) return () => {}
    const win = getCurrentWindow()
    return win.onResized(async () => {
      const m = await win.isMaximized().catch(() => false)
      handler(m)
    })
  },
  close: async () => {
    if (!isTauriEnv()) return
    await getCurrentWindow().close()
  }
}
