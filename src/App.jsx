import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { solarApi, isTauriEnv } from './api/solarApi'
import useSolarPlayer from './audio/useSolarPlayer'
import { DEFAULT_PALETTE, extractCoverPalette } from './utils/colorPalette'
import { canonicalTrackKey } from './utils/trackIdentity'
import LiquidSvgLens from './components/LiquidSvgLens'
import LiquidBackground from './components/LiquidBackground'
import TopPillBar, { NativeWindowControls } from './components/TopPillBar'
import SidebarNav from './components/SidebarNav'
import HomeDashboardView from './components/HomeDashboardView'
import TrackListView from './components/TrackListView'
import NowPlayingPanel from './components/NowPlayingPanel'
import ArtistProfileView from './components/ArtistProfileView'
import FloatingMiniPlayer from './components/FloatingMiniPlayer'
import FullscreenMirage from './components/FullscreenMirage'
import MobileConnectModal from './components/MobileConnectModal'
import DiscordSettingsCard from './components/DiscordSettingsCard'
import DiagnosticsPanel from './components/DiagnosticsPanel'
import { HeartIcon, RefreshIcon, PlusIcon, DownloadIcon, CheckIcon, BellIcon, CloseIcon, ServerIcon, PowerIcon } from './components/SolarIcons'
import {
  I18nProvider,
  useI18n,
  detectDeviceLanguage,
  resolveUiLanguage,
  getTargetLanguageName
} from './i18n'

const YOUTUBE_REGIONS = {
  es: [
    { code: 'US', label: 'Global / Estados Unidos (US)' },
    { code: 'CL', label: 'Chile (CL)' },
    { code: 'MX', label: 'México (MX)' },
    { code: 'ES', label: 'España (ES)' },
    { code: 'AR', label: 'Argentina (AR)' },
    { code: 'CO', label: 'Colombia (CO)' },
    { code: 'PE', label: 'Perú (PE)' },
    { code: 'BR', label: 'Brasil (BR)' },
    { code: 'JP', label: 'Japón (JP)' },
    { code: 'GB', label: 'Reino Unido (GB)' },
    { code: 'DE', label: 'Alemania (DE)' },
    { code: 'FR', label: 'Francia (FR)' }
  ],
  en: [
    { code: 'US', label: 'Global / United States (US)' },
    { code: 'GB', label: 'United Kingdom (GB)' },
    { code: 'CL', label: 'Chile (CL)' },
    { code: 'MX', label: 'Mexico (MX)' },
    { code: 'ES', label: 'Spain (ES)' },
    { code: 'AR', label: 'Argentina (AR)' },
    { code: 'CO', label: 'Colombia (CO)' },
    { code: 'PE', label: 'Peru (PE)' },
    { code: 'BR', label: 'Brazil (BR)' },
    { code: 'JP', label: 'Japan (JP)' },
    { code: 'DE', label: 'Germany (DE)' },
    { code: 'FR', label: 'France (FR)' }
  ]
}

const LYRICS_TARGET_CODES = ['es', 'en', 'pt', 'fr', 'de', 'it', 'ja']

export default function App() {
  const [uiLang, setUiLang] = useState(() => localStorage.getItem('solarhaze-ui-lang') || 'auto')
  const [lyricsLang, setLyricsLang] = useState(() => localStorage.getItem('solarhaze-lyrics-lang') || 'auto')

  return (
    <I18nProvider uiLangSetting={uiLang} lyricsLangSetting={lyricsLang}>
      <SolarHazeApp
        uiLang={uiLang}
        setUiLang={setUiLang}
        lyricsLang={lyricsLang}
        setLyricsLang={setLyricsLang}
      />
    </I18nProvider>
  )
}

function SolarHazeApp({ uiLang, setUiLang, lyricsLang, setLyricsLang }) {
  const { lang, effectiveLyricsLang, t } = useI18n()
  const player = useSolarPlayer(t)

  const [liteMode, setLiteMode] = useState(() => localStorage.getItem('solarhaze-lite') === '1')
  const [activeView, setActiveView] = useState('home')
  const [navStack, setNavStack] = useState(['home'])
  const [navIdx, setNavIdx] = useState(0)

  const [selectedFolder, setSelectedFolder] = useState(null)
  const [selectedArtist, setSelectedArtist] = useState(null)

  const [folders, setFolders] = useState([])
  const [localTracks, setLocalTracks] = useState([])
  const [folderTracks, setFolderTracks] = useState([])
  const [favorites, setFavorites] = useState([])
  const [historyTracks, setHistoryTracks] = useState([])
  const [topTracks, setTopTracks] = useState([])
  const [downloads, setDownloads] = useState([])
  const [discover, setDiscover] = useState(null)
  const [isLoadingDiscover, setIsLoadingDiscover] = useState(false)
  const [customPlaylistUrl, setCustomPlaylistUrl] = useState('')
  const [youtubeRegion, setYoutubeRegion] = useState('US')
  const [backgroundServerEnabled, setBackgroundServerEnabled] = useState(true)
  const [launchAtStartup, setLaunchAtStartup] = useState(false)
  const [userPrefs, setUserPrefs] = useState(null)
  const [isSavingPrefs, setIsSavingPrefs] = useState(false)

  // Auto-actualizador nativo (GitHub Releases Windows + Linux)
  const [updateInfo, setUpdateInfo] = useState(null)
  const [updateNoticeOpen, setUpdateNoticeOpen] = useState(false)
  const [isCheckingUpdate, setIsCheckingUpdate] = useState(false)
  const [isUpdatingApp, setIsUpdatingApp] = useState(false)
  const [updateProgress, setUpdateProgress] = useState(null)

  const [searchQuery, setSearchQuery] = useState('')
  const [searchBundle, setSearchBundle] = useState(null)
  const [isSearching, setIsSearching] = useState(false)
  const searchTimerRef = useRef(null)
  const searchTokenRef = useRef(0)

  const [artistProfile, setArtistProfile] = useState(null)
  const [isLoadingArtist, setIsLoadingArtist] = useState(false)
  const [prevViewBeforeArtist, setPrevViewBeforeArtist] = useState('home')
  const artistTokenRef = useRef(0)

  // Fondo dinámico adaptativo según la portada de la canción activa
  const [palette, setPalette] = useState(DEFAULT_PALETTE)

  // Letras + Traducción Español y Romaji
  const [lyrics, setLyrics] = useState(null)
  const [isLoadingLyrics, setIsLoadingLyrics] = useState(false)
  const [translationMode, setTranslationMode] = useState(() => localStorage.getItem('solarhaze-tr-mode') || 'off')
  const [translatedLyrics, setTranslatedLyrics] = useState(null)
  const [isTranslating, setIsTranslating] = useState(false)
  const translatedKeyRef = useRef('')
  const [fullscreenOpen, setFullscreenOpen] = useState(false)

  // Servidor Móvil Web LAN (Axum Rust + QR)
  const [mobileModalOpen, setMobileModalOpen] = useState(false)
  const [mobileStatus, setMobileStatus] = useState(null)
  const [isStartingMobile, setIsStartingMobile] = useState(false)

  // Discord Rich Presence nativo (IPC local estilo Spotify)
  const [discordStatus, setDiscordStatus] = useState(null)

  const [metrics, setMetrics] = useState(null)
  const [errorLogs, setErrorLogs] = useState([])
  const [logFilePath, setLogFilePath] = useState('')
  const [onlyErrorsLog, setOnlyErrorsLog] = useState(false)
  const [isScanning, setIsScanning] = useState(false)
  const [downloadingIds, setDownloadingIds] = useState(() => new Set())
  const [toast, setToast] = useState(null)

  const showToast = useCallback((msg) => {
    setToast(msg)
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3200)
  }, [])

  // Navegación con historial real (< Atrás / > Adelante)
  const navigateTo = useCallback(
    (nextView, { push = true } = {}) => {
      if (nextView !== 'folder') setSelectedFolder(null)
      setActiveView(nextView)
      if (push) {
        setNavStack((prev) => {
          const sliced = prev.slice(0, navIdx + 1)
          if (sliced[sliced.length - 1] === nextView) return sliced
          const next = [...sliced, nextView].slice(-30)
          setNavIdx(next.length - 1)
          return next
        })
      }
    },
    [navIdx]
  )

  const canGoBack = navIdx > 0
  const canGoForward = navIdx < navStack.length - 1

  const handleGoBack = useCallback(() => {
    if (navIdx <= 0) return
    const nextIdx = navIdx - 1
    setNavIdx(nextIdx)
    const target = navStack[nextIdx] || 'home'
    if (target !== 'folder') setSelectedFolder(null)
    setActiveView(target)
  }, [navIdx, navStack])

  const handleGoForward = useCallback(() => {
    if (navIdx >= navStack.length - 1) return
    const nextIdx = navIdx + 1
    setNavIdx(nextIdx)
    const target = navStack[nextIdx] || 'home'
    if (target !== 'folder') setSelectedFolder(null)
    setActiveView(target)
  }, [navIdx, navStack])

  const refreshMetrics = useCallback(async () => {
    const [m, logs, lp, mob] = await Promise.all([
      solarApi.getSystemMetrics().catch(() => null),
      solarApi.getErrorLogs().catch(() => null),
      solarApi.getLogFilePath().catch(() => null),
      solarApi.getMobileStatus().catch(() => null)
    ])
    if (m) setMetrics(m)
    if (logs) setErrorLogs(logs)
    if (lp) setLogFilePath(lp)
    if (mob) setMobileStatus(mob)
  }, [])

  const handleImportAuraFavs = useCallback(async () => {
    if (!isTauriEnv()) return
    try {
      const added = await solarApi.importAuraFavorites()
      const favs = await solarApi.getFavorites()
      if (favs) setFavorites(favs)
      refreshMetrics()
      showToast(
        added > 0 ? t('toast_aura_imported', { count: added }) : t('toast_aura_synced')
      )
    } catch (err) {
      showToast(t('toast_aura_err', { err: String(err) }))
    }
  }, [refreshMetrics, showToast, t])

  const loadLibraryData = useCallback(async () => {
    if (!isTauriEnv()) return
    const [fList, lTracks, favs, hist, top, dls] = await Promise.all([
      solarApi.getFolders().catch(() => []),
      solarApi.getLocalTracks(null).catch(() => []),
      solarApi.getFavorites().catch(() => []),
      solarApi.getHistory().catch(() => []),
      solarApi.getTopTracks().catch(() => []),
      solarApi.getDownloads().catch(() => [])
    ])
    if (fList) setFolders(fList)
    if (lTracks) setLocalTracks(lTracks)
    if (favs) setFavorites(favs)
    if (hist) setHistoryTracks(hist)
    if (top) setTopTracks(top)
    if (dls) setDownloads(dls)
    refreshMetrics()
  }, [refreshMetrics])

  const loadDiscover = useCallback(
    async (customUrl = null) => {
      if (!isTauriEnv()) return
      setIsLoadingDiscover(true)
      try {
        const res = await solarApi.getDiscoverWeekly(customUrl)
        if (res) {
          setDiscover(res)
          if (customUrl) showToast(t('toast_sp_updated'))
        }
      } catch (err) {
        showToast(typeof err === 'string' && err.length < 110 ? err : t('toast_sp_err'))
      } finally {
        setIsLoadingDiscover(false)
      }
    },
    [showToast, t]
  )

  const handleSaveUserPreferences = useCallback(
    async ({
      playlistUrl,
      region,
      lang: nextLyricsArg,
      uiLang: nextUiArg,
      backgroundServer,
      startup,
      openDiscover = false
    } = {}) => {
      if (!isTauriEnv()) return
      setIsSavingPrefs(true)
      try {
        const nextUrl = (playlistUrl !== undefined ? playlistUrl : customPlaylistUrl).trim()
        const nextRegion = region || youtubeRegion
        const nextLyrics = nextLyricsArg || lyricsLang
        const nextUi = nextUiArg || uiLang
        const resolved = resolveUiLanguage(nextUi)
        const saved = await solarApi.updateUserPreferences(
          nextUrl,
          nextRegion,
          nextLyrics,
          nextUi,
          resolved,
          backgroundServer !== undefined ? Boolean(backgroundServer) : null,
          startup !== undefined ? Boolean(startup) : null
        )
        if (saved) {
          setUserPrefs(saved)
          setCustomPlaylistUrl(saved.discover_playlist_url || '')
          setYoutubeRegion(saved.youtube_region || 'US')
          setBackgroundServerEnabled(saved.background_server_enabled !== false)
          setLaunchAtStartup(Boolean(saved.launch_at_startup))
          const savedLyrics = saved.lyrics_lang || 'auto'
          const savedUi = saved.ui_lang || 'auto'
          setLyricsLang(savedLyrics)
          setUiLang(savedUi)
          localStorage.setItem('solarhaze-lyrics-lang', savedLyrics)
          localStorage.setItem('solarhaze-ui-lang', savedUi)
          if (savedLyrics !== lyricsLang || savedUi !== uiLang) {
            translatedKeyRef.current = ''
            setTranslatedLyrics(null)
          }
          if (backgroundServer === true) {
            setTimeout(() => {
              solarApi.getMobileStatus().then((st) => st && setMobileStatus(st)).catch(() => {})
            }, 450)
          }
          if (playlistUrl !== undefined) {
            await loadDiscover(saved.discover_playlist_url || null)
            if (openDiscover && saved.discover_playlist_url) {
              navigateTo('discover')
            }
          }
          showToast(t('toast_prefs_saved'))
        }
      } catch (err) {
        showToast(t('toast_prefs_err', { err: String(err) }))
      } finally {
        setIsSavingPrefs(false)
      }
    },
    [customPlaylistUrl, youtubeRegion, lyricsLang, uiLang, setLyricsLang, setUiLang, loadDiscover, navigateTo, showToast, t]
  )

  const handleCheckUpdates = useCallback(
    async (silent = false) => {
      if (!isTauriEnv() || isCheckingUpdate) return null
      setIsCheckingUpdate(true)
      try {
        const info = await solarApi.checkForUpdates()
        if (info) {
          setUpdateInfo(info)
          if (info.update_available) setUpdateNoticeOpen(true)
          if (!silent) {
            showToast(
              info.update_available
                ? t('toast_upd_new', { version: info.latest_version })
                : t('toast_upd_latest', { version: info.current_version })
            )
          }
        }
        return info
      } catch (err) {
        if (!silent) showToast(t('toast_upd_check_err', { err: String(err) }))
        return null
      } finally {
        setIsCheckingUpdate(false)
      }
    },
    [isCheckingUpdate, showToast, t]
  )

  const handleInstallUpdate = useCallback(async () => {
    if (!isTauriEnv() || isUpdatingApp) return
    setIsUpdatingApp(true)
    setUpdateProgress({
      stage: 'downloading',
      percent: 0,
      downloaded_bytes: 0,
      total_bytes: 0,
      message: t('toast_upd_preparing')
    })
    try {
      const msg = await solarApi.installAppUpdate()
      if (msg) showToast(msg)
    } catch (err) {
      setUpdateProgress(null)
      showToast(t('toast_upd_err', { err: String(err) }))
    } finally {
      setIsUpdatingApp(false)
    }
  }, [isUpdatingApp, showToast, t])

  useEffect(() => {
    loadLibraryData()
    // Cargar preferencias persistidas del usuario (idioma, playlist Spotify, región YTM, idioma letras) antes de Discover
    if (isTauriEnv()) {
      solarApi
        .getUserPreferences()
        .then((prefs) => {
          if (prefs) {
            setUserPrefs(prefs)
            setCustomPlaylistUrl(prefs.discover_playlist_url || '')
            setYoutubeRegion(prefs.youtube_region || 'US')
            setBackgroundServerEnabled(prefs.background_server_enabled !== false)
            setLaunchAtStartup(Boolean(prefs.launch_at_startup))
            const savedUi = prefs.ui_lang || 'auto'
            const savedLyrics = prefs.lyrics_lang || 'auto'
            setUiLang(savedUi)
            setLyricsLang(savedLyrics)
            localStorage.setItem('solarhaze-ui-lang', savedUi)
            localStorage.setItem('solarhaze-lyrics-lang', savedLyrics)
            // Sincronizar idioma resuelto con el motor Rust (YouTube Music hl / Wikipedia)
            const resolved = resolveUiLanguage(savedUi)
            solarApi
              .updateUserPreferences(
                prefs.discover_playlist_url || '',
                prefs.youtube_region || 'US',
                savedLyrics,
                savedUi,
                resolved
              )
              .catch(() => {})
            loadDiscover(prefs.discover_playlist_url || null)
          } else {
            loadDiscover(null)
          }
        })
        .catch(() => loadDiscover(null))
    } else {
      loadDiscover(null)
    }
    // Si el servidor móvil se auto-inició en segundo plano en Rust, sincronizar su estado en el botón
    const tMob = setTimeout(() => {
      solarApi.getMobileStatus().then((st) => st && setMobileStatus(st)).catch(() => {})
      solarApi.getDiscordStatus().then((st) => st && setDiscordStatus(st)).catch(() => {})
    }, 650)
    return () => {
      clearTimeout(tMob)
    }
  }, [loadLibraryData, loadDiscover])

  // Comprobación silenciosa de nuevas versiones en GitHub Releases una sola vez al arrancar
  useEffect(() => {
    if (!isTauriEnv()) return
    const tUpd = setTimeout(() => {
      solarApi
        .checkForUpdates()
        .then((info) => {
          if (info) {
            setUpdateInfo(info)
            if (info.update_available) setUpdateNoticeOpen(true)
          }
        })
        .catch(() => {})
    }, 2500)
    return () => clearTimeout(tUpd)
  }, [])

  useEffect(() => {
    if (!isTauriEnv()) return
    let unlisten = null
    solarApi
      .onUpdateProgress((ev) => {
        if (ev) setUpdateProgress(ev)
      })
      .then((fn) => {
        unlisten = fn
      })
      .catch(() => {})
    return () => {
      if (typeof unlisten === 'function') unlisten()
    }
  }, [])

  useEffect(() => {
    if (!isTauriEnv()) return
    if (folders.length > 0 && localTracks.length === 0) {
      const t1 = setTimeout(() => loadLibraryData(), 2000)
      const t2 = setTimeout(() => loadLibraryData(), 5000)
      return () => {
        clearTimeout(t1)
        clearTimeout(t2)
      }
    }
  }, [folders.length, localTracks.length, loadLibraryData])

  // Extraer paleta dinámica de la carátula activa (<2 ms) vía proxy CORS local
  useEffect(() => {
    const cover = player.currentTrack?.cover
    if (!cover) {
      setPalette(DEFAULT_PALETTE)
      return
    }
    let alive = true
    extractCoverPalette(cover, metrics?.proxy_port || 0).then((pal) => {
      if (alive && pal) setPalette(pal)
    })
    return () => {
      alive = false
    }
  }, [player.currentTrack?.cover, metrics?.proxy_port])

  useEffect(() => {
    if (player.currentTrack) {
      refreshMetrics()
      solarApi.getHistory().then((h) => h && setHistoryTracks(h)).catch(() => {})
      solarApi.getTopTracks().then((t) => t && setTopTracks(t)).catch(() => {})
    }
  }, [player.currentTrack, player.streamMeta, refreshMetrics])

  // Cargar letras sincronizadas con propietario estricto por pista (SH-02: nunca arrastrar letras de la canción anterior)
  useEffect(() => {
    const tr = player.currentTrack
    setLyrics(null)
    setTranslatedLyrics(null)
    translatedKeyRef.current = ''
    if (!tr || !isTauriEnv()) {
      setIsLoadingLyrics(false)
      return
    }
    const ownerTrackId = tr.id
    let alive = true
    setIsLoadingLyrics(true)
    solarApi
      .getLyrics(tr.title, tr.artist, tr.duration_seconds || 0)
      .then((res) => {
        if (alive && res) {
          setLyrics({ ...res, ownerTrackId })
        }
      })
      .catch(() => {
        if (alive) setLyrics(null)
      })
      .finally(() => {
        if (alive) setIsLoadingLyrics(false)
      })
    return () => {
      alive = false
    }
  }, [player.currentTrack?.id])

  // Traducir automáticamente al idioma elegido (+ Romaji solo en líneas japonesas) verificando propietario exacto
  useEffect(() => {
    const tr = player.currentTrack
    if (
      translationMode === 'off' ||
      !lyrics?.lines?.length ||
      !tr ||
      lyrics.ownerTrackId !== tr.id ||
      !isTauriEnv()
    ) {
      return
    }
    const ownerTrackId = tr.id
    const targetLang = effectiveLyricsLang || 'en'
    const trackKey = `${(tr.artist || '').toLowerCase()}::${(tr.title || '').toLowerCase()}::${lyrics.lines.length}::${targetLang}`
    if (translatedKeyRef.current === trackKey) {
      return
    }
    translatedKeyRef.current = trackKey
    let alive = true
    setIsTranslating(true)
    solarApi
      .translateLyrics(trackKey, lyrics.lines, targetLang)
      .then((res) => {
        if (alive && res) setTranslatedLyrics({ ...res, ownerTrackId })
      })
      .catch(() => {
        if (alive) translatedKeyRef.current = ''
      })
      .finally(() => {
        if (alive) setIsTranslating(false)
      })
    return () => {
      alive = false
    }
  }, [translationMode, lyrics, player.currentTrack?.id, effectiveLyricsLang])

  const handleChangeTranslationMode = useCallback((nextMode) => {
    setTranslationMode(nextMode)
    localStorage.setItem('solarhaze-tr-mode', nextMode)
  }, [])

  const handleToggleTranslateBtn = useCallback(() => {
    if (translationMode === 'off') {
      handleChangeTranslationMode('both')
      if (player.currentTrack) setFullscreenOpen(true)
    } else {
      handleChangeTranslationMode('off')
    }
  }, [translationMode, handleChangeTranslationMode, player.currentTrack])

  // Atajos de teclado + modalidad teclado vs puntero (evita halo azul al clic y garantiza que Espacio SIEMPRE pause/reanude)
  useEffect(() => {
    const root = document.documentElement
    const blurNonEditable = () => {
      delete root.dataset.kbdNav
      requestAnimationFrame(() => {
        const active = document.activeElement
        if (
          !root.dataset.kbdNav &&
          active &&
          active instanceof HTMLElement &&
          active !== document.body &&
          !['INPUT', 'TEXTAREA', 'SELECT'].includes(active.tagName) &&
          !active.isContentEditable
        ) {
          active.blur()
        }
      })
    }
    const onPointerDown = () => {
      delete root.dataset.kbdNav
    }
    const onPointerUp = blurNonEditable
    const onKey = (e) => {
      if (e.key === 'Tab' || e.key === 'ArrowUp' || e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        root.dataset.kbdNav = 'true'
      }
      if (e.key === 'F5') {
        e.preventDefault()
        return
      }
      const target = e.target
      const isEditable =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      if (isEditable) return

      if (e.code === 'Space' || e.key === ' ') {
        e.preventDefault()
        e.stopPropagation()
        player.togglePlayPause()
      } else if (e.code === 'Escape') {
        setFullscreenOpen(false)
        setMobileModalOpen(false)
        setUpdateNoticeOpen(false)
      }
    }
    window.addEventListener('pointerdown', onPointerDown, true)
    window.addEventListener('pointerup', onPointerUp, true)
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('pointerdown', onPointerDown, true)
      window.removeEventListener('pointerup', onPointerUp, true)
      window.removeEventListener('keydown', onKey, true)
    }
  }, [player])

  const favoriteIds = useMemo(() => {
    const set = new Set()
    for (const t of favorites) {
      if (t.id) set.add(t.id)
      if (t.video_id) set.add(t.video_id)
    }
    return set
  }, [favorites])

  const favoriteCanonKeys = useMemo(() => {
    const set = new Set()
    for (const t of favorites) {
      const ck = canonicalTrackKey(t.artist, t.title)
      if (ck) set.add(ck)
    }
    return set
  }, [favorites])

  const isTrackFavorite = useCallback(
    (t) => {
      if (!t) return false
      if (t.id && favoriteIds.has(t.id)) return true
      if (t.video_id && favoriteIds.has(t.video_id)) return true
      const ck = canonicalTrackKey(t.artist, t.title)
      return Boolean(ck && favoriteCanonKeys.has(ck))
    },
    [favoriteIds, favoriteCanonKeys]
  )

  const favoriteIdsList = useMemo(() => favorites.map((t) => t.id), [favorites])

  const downloadedKeys = useMemo(() => {
    const set = new Set()
    for (const d of downloads) {
      set.add(d.id)
      set.add(`${(d.title || '').toLowerCase()}::${(d.artist || '').toLowerCase()}`)
    }
    return set
  }, [downloads])

  // Sincronizar estado de escritorio hacia SolarHaze Móvil (SSE)
  const lastMobilePushRef = useRef(0)
  const pushStateToMobile = useCallback(
    (force = false) => {
      if (!isTauriEnv() || !mobileStatus?.running) return
      const now = Date.now()
      if (!force && now - lastMobilePushRef.current < 850) return
      lastMobilePushRef.current = now
      solarApi.pushMobileState({
        current_track: player.currentTrack || null,
        is_playing: player.isPlaying,
        is_loading: player.isLoading,
        current_time: player.currentTime || 0,
        duration: player.duration || 0,
        volume: player.volume ?? 0.5,
        shuffle: player.shuffle,
        repeat_mode: player.repeatMode,
        queue: (player.queue || []).slice(0, 40),
        queue_index: player.queueIndex ?? -1,
        favorite_ids: favoriteIdsList,
        palette: {
          c1: palette.c1Rgb,
          c2: palette.c2Rgb,
          c3: palette.c3Rgb
        },
        ui_lang: lang,
        lyrics_lang: effectiveLyricsLang
      })
    },
    [
      mobileStatus?.running,
      player.currentTrack,
      player.isPlaying,
      player.isLoading,
      player.currentTime,
      player.duration,
      player.volume,
      player.shuffle,
      player.repeatMode,
      player.queue,
      player.queueIndex,
      favoriteIdsList,
      palette,
      lang,
      effectiveLyricsLang
    ]
  )

  useEffect(() => {
    pushStateToMobile(true)
  }, [
    mobileStatus?.running,
    player.currentTrack?.id,
    player.isPlaying,
    player.isLoading,
    player.volume,
    player.shuffle,
    player.repeatMode,
    favoriteIdsList,
    palette,
    lang,
    effectiveLyricsLang
  ])

  useEffect(() => {
    pushStateToMobile(false)
  }, [player.currentTime, pushStateToMobile])

  // Sincronizar presencia en vivo con Discord RPC (estilo Spotify: cero spam por segundo)
  const roundedDuration = Math.round(player.duration || 0)
  useEffect(() => {
    if (!isTauriEnv()) return
    const liveTime =
      typeof window !== 'undefined' && window.__solarAudio && !isNaN(window.__solarAudio.currentTime)
        ? window.__solarAudio.currentTime
        : player.currentTime || 0

    solarApi.updateDiscordPresence({
      track: player.currentTrack || null,
      is_playing: Boolean(player.isPlaying),
      is_loading: Boolean(player.isLoading),
      current_time: liveTime,
      duration: player.duration || player.currentTrack?.duration_seconds || 0,
      resolved_video_id: player.streamMeta?.video_id || player.currentTrack?.video_id || null,
      music_url: player.streamMeta?.music_url || null
    })
  }, [
    player.currentTrack?.id,
    player.isPlaying,
    player.isLoading,
    roundedDuration,
    player.streamMeta?.video_id,
    player.streamMeta?.music_url,
    player.seekVersion
  ])

  // Refrescar estado de conexión de Discord mientras el usuario está en Ajustes
  useEffect(() => {
    if (!isTauriEnv() || activeView !== 'settings') return
    let alive = true
    const pull = () => {
      solarApi
        .getDiscordStatus()
        .then((st) => {
          if (alive && st) setDiscordStatus(st)
        })
        .catch(() => {})
    }
    pull()
    const iv = setInterval(pull, 3500)
    return () => {
      alive = false
      clearInterval(iv)
    }
  }, [activeView])

  const handleUpdateDiscordConfig = useCallback(
    async (cfg) => {
      if (!isTauriEnv()) return
      try {
        const st = await solarApi.updateDiscordConfig(cfg)
        if (st) setDiscordStatus(st)
        // Refrescar estado de conexión tras breve margen para capturar handshake READY
        setTimeout(() => {
          solarApi.getDiscordStatus().then((s2) => s2 && setDiscordStatus(s2)).catch(() => {})
        }, 650)
      } catch {
        showToast(t('toast_dc_cfg_err'))
      }
    },
    [showToast, t]
  )

  const handleReconnectDiscord = useCallback(async () => {
    if (!isTauriEnv()) return
    try {
      const st = await solarApi.reconnectDiscord()
      if (st) setDiscordStatus(st)
      showToast(st?.connected ? t('toast_dc_connected') : t('toast_dc_searching'))
    } catch {
      showToast(t('toast_dc_err'))
    }
  }, [showToast, t])

  // Escuchar comandos en tiempo real desde el teléfono (Controlar PC, Favoritos instantáneos, Handoff)
  const playerRef = useRef(player)
  playerRef.current = player
  useEffect(() => {
    if (!isTauriEnv()) return
    let unlisten = null
    solarApi
      .onMobileCommand(async (cmd) => {
        if (!cmd || !cmd.action) return
        const p = playerRef.current
        switch (cmd.action) {
          case 'toggle':
            p.togglePlayPause()
            break
          case 'pause_pc':
            p.pausePlayback()
            break
          case 'next':
            p.handleNext()
            break
          case 'prev':
            p.handlePrevious()
            break
          case 'seek':
            if (typeof cmd.time === 'number') p.seek(cmd.time)
            break
          case 'volume':
            if (typeof cmd.volume === 'number') p.setVolume(Math.max(0, Math.min(1, cmd.volume)))
            break
          case 'shuffle':
            p.toggleShuffle()
            break
          case 'repeat':
            p.cycleRepeat()
            break
          case 'play_track':
            if (cmd.track) {
              p.playTrack(cmd.track, Array.isArray(cmd.queue) ? cmd.queue : [cmd.track], cmd.index || 0)
            }
            break
          case 'transfer_to_pc':
            if (cmd.track) {
              const sameTrack = p.currentTrack?.id === cmd.track.id
              if (sameTrack) {
                if (typeof cmd.time === 'number') p.seek(cmd.time)
                if (cmd.play && !p.isPlaying) p.togglePlayPause()
              } else {
                p.playTrack(cmd.track, p.queue?.length ? p.queue : [cmd.track], 0, {
                  startTime: typeof cmd.time === 'number' ? cmd.time : 0,
                  autoPlay: cmd.play !== false
                })
              }
            }
            break
          case 'favorites_changed': {
            const updated = await solarApi.getFavorites().catch(() => null)
            if (updated) setFavorites(updated)
            break
          }
          default:
            break
        }
      })
      .then((fn) => {
        unlisten = fn
      })
      .catch(() => {})
    return () => {
      if (typeof unlisten === 'function') unlisten()
    }
  }, [])

  // Sincronizar botones miniatura de la barra de tareas de Windows (Favorito / Anterior / Play-Pausa / Siguiente)
  const isCurrentFav = Boolean(player.currentTrack && isTrackFavorite(player.currentTrack))
  useEffect(() => {
    if (!isTauriEnv()) return
    solarApi.updateTaskbarControls(
      Boolean(player.isPlaying),
      isCurrentFav,
      Boolean(player.currentTrack)
    )
  }, [player.isPlaying, isCurrentFav, player.currentTrack?.id])

  const favToggleRef = useRef(null)
  const fallbackPoolRef = useRef([])
  fallbackPoolRef.current = favorites.length ? favorites : discover?.tracks?.length ? discover.tracks : localTracks

  useEffect(() => {
    if (!isTauriEnv()) return
    let unlisten = null
    solarApi
      .onTaskbarCommand((cmd) => {
        if (!cmd || !cmd.action) return
        const p = playerRef.current
        switch (cmd.action) {
          case 'toggle':
            if (p.currentTrack) {
              p.togglePlayPause()
            } else if (fallbackPoolRef.current.length > 0) {
              const pool = fallbackPoolRef.current
              p.playTrack(pool[0], pool, 0)
            }
            break
          case 'prev':
            p.handlePrevious()
            break
          case 'next':
            p.handleNext()
            break
          case 'favorite':
            if (p.currentTrack) favToggleRef.current?.(p.currentTrack)
            break
          default:
            break
        }
      })
      .then((fn) => {
        unlisten = fn
      })
      .catch(() => {})
    return () => {
      if (typeof unlisten === 'function') unlisten()
    }
  }, [])

  // Refrescar estado del servidor móvil mientras el modal está abierto
  useEffect(() => {
    if (!mobileModalOpen || !isTauriEnv()) return
    const timer = setInterval(() => {
      solarApi.getMobileStatus().then((st) => st && setMobileStatus(st)).catch(() => {})
    }, 2500)
    return () => clearInterval(timer)
  }, [mobileModalOpen])

  const handleStartMobile = useCallback(async () => {
    if (!isTauriEnv()) return
    setIsStartingMobile(true)
    try {
      const st = await solarApi.startMobileServer()
      if (st) {
        setMobileStatus(st)
        showToast(t('toast_mob_started', { url: st.mdns_active ? st.mdns_display_url : st.display_url }))
      }
    } catch (err) {
      showToast(t('toast_mob_err', { err: String(err) }))
    } finally {
      setIsStartingMobile(false)
    }
  }, [showToast, t])

  const handleStopMobile = useCallback(async () => {
    if (!isTauriEnv()) return
    const st = await solarApi.stopMobileServer().catch(() => null)
    if (st) setMobileStatus(st)
    showToast(t('toast_mob_stopped'))
  }, [showToast, t])

  const handleToggleMobileRequireToken = useCallback(
    async (requireToken) => {
      if (!isTauriEnv()) return
      const st = await solarApi.setMobileRequireToken(Boolean(requireToken)).catch(() => null)
      if (st) {
        setMobileStatus(st)
        showToast(st.require_token ? t('toast_mob_token_on') : t('toast_mob_token_off'))
      }
    },
    [showToast, t]
  )

  const handleOpenMobileModal = useCallback(async () => {
    setMobileModalOpen(true)
    if (!isTauriEnv()) return
    const cur = await solarApi.getMobileStatus().catch(() => null)
    if (cur) setMobileStatus(cur)
    if (!cur?.running) {
      handleStartMobile()
    }
  }, [handleStartMobile])

  const handleToggleFavorite = useCallback(
    async (track) => {
      if (!track || !isTauriEnv()) return
      try {
        const enriched =
          player.currentTrack?.id === track.id && player.streamMeta?.video_id && !track.video_id
            ? { ...track, video_id: player.streamMeta.video_id }
            : track
        const added = await solarApi.toggleFavorite(enriched)
        const updated = await solarApi.getFavorites()
        if (updated) setFavorites(updated)
        showToast(added ? t('toast_fav_added', { title: track.title }) : t('toast_fav_removed'))
      } catch {
        showToast(t('toast_fav_err'))
      }
    },
    [showToast, t, player.currentTrack?.id, player.streamMeta?.video_id]
  )
  favToggleRef.current = handleToggleFavorite

  const handleSelectTrackSource = useCallback(
    async (track, chosen) => {
      if (!track || !chosen || !isTauriEnv()) return
      try {
        await solarApi.setTrackSource(track, chosen)
        showToast(t('toast_src_changed', { title: chosen.title }))
        await player.playTrack(track, player.queue, player.queueIndex, {
          forceFresh: true,
          resetRetries: true
        })
        refreshMetrics()
      } catch (err) {
        showToast(t('toast_src_err', { err: String(err) }))
      }
    },
    [player, refreshMetrics, showToast, t]
  )

  const handleResetTrackSource = useCallback(
    async (track) => {
      if (!track || !isTauriEnv()) return
      try {
        await solarApi.resetTrackSource(track)
        showToast(t('toast_src_reset', { title: track.title }))
        await player.playTrack(track, player.queue, player.queueIndex, {
          forceFresh: true,
          resetRetries: true
        })
        refreshMetrics()
      } catch (err) {
        showToast(t('toast_src_reset_err', { err: String(err) }))
      }
    },
    [player, refreshMetrics, showToast, t]
  )

  const handleClearResolvedCache = useCallback(async () => {
    if (!isTauriEnv()) return
    try {
      const cleared = await solarApi.clearResolvedCache()
      refreshMetrics()
      showToast(t('toast_cache_cleared', { count: cleared || 0 }))
    } catch {
      showToast(t('toast_cache_err'))
    }
  }, [refreshMetrics, showToast, t])

  const handleDownload = useCallback(
    async (track) => {
      if (!track || !track.is_online || !isTauriEnv()) return
      setDownloadingIds((prev) => new Set(prev).add(track.id))
      showToast(t('toast_dl_starting', { title: track.title }))
      try {
        await solarApi.downloadTrack(track)
        const dls = await solarApi.getDownloads()
        if (dls) setDownloads(dls)
        refreshMetrics()
        showToast(t('toast_dl_saved', { title: track.title }))
      } catch (err) {
        showToast(t('toast_dl_err', { err: String(err) }))
      } finally {
        setDownloadingIds((prev) => {
          const next = new Set(prev)
          next.delete(track.id)
          return next
        })
      }
    },
    [refreshMetrics, showToast, t]
  )

  const handleAddFolder = useCallback(async () => {
    if (!isTauriEnv()) return
    setIsScanning(true)
    try {
      const res = await solarApi.pickAndScanFolder()
      if (res) {
        const [folderInfo, count] = res
        await loadLibraryData()
        showToast(t('toast_folder_indexed', { name: folderInfo.name, count }))
      }
    } catch {
      showToast(t('toast_folder_err'))
    } finally {
      setIsScanning(false)
    }
  }, [loadLibraryData, showToast, t])

  const handleRescanFolders = useCallback(async () => {
    if (!isTauriEnv()) return
    setIsScanning(true)
    try {
      const total = await solarApi.rescanAllFolders()
      await loadLibraryData()
      showToast(t('toast_folders_rescanned', { count: total }))
    } finally {
      setIsScanning(false)
    }
  }, [loadLibraryData, showToast, t])

  const handleSelectFolder = useCallback(
    async (folder) => {
      setSelectedFolder(folder)
      navigateTo('folder')
      if (isTauriEnv()) {
        const list = await solarApi.getLocalTracks(folder.id).catch(() => [])
        setFolderTracks(list || [])
      }
    },
    [navigateTo]
  )

  const runSearch = useCallback(
    async (q) => {
      if (searchTimerRef.current) {
        clearTimeout(searchTimerRef.current)
        searchTimerRef.current = null
      }
      const trimmed = q.trim()
      if (!trimmed) {
        searchTokenRef.current += 1
        setSearchBundle(null)
        setIsSearching(false)
        navigateTo('home')
        return
      }
      const myTok = ++searchTokenRef.current
      // SH-04/SH-09: limpiar resultados/conteos de la consulta anterior al instante y devolver locales sin esperar red
      setSearchBundle(null)
      navigateTo('search')
      if (!isTauriEnv()) return
      setIsSearching(true)

      solarApi
        .searchLocalOnly(trimmed)
        .then((localList) => {
          if (searchTokenRef.current === myTok && Array.isArray(localList)) {
            setSearchBundle((prev) =>
              prev
                ? prev
                : {
                    local_tracks: localList,
                    online_tracks: [],
                    online_artists: [],
                    online_albums: [],
                    online_error: null
                  }
            )
          }
        })
        .catch(() => {})

      try {
        const res = await solarApi.searchHybrid(trimmed)
        if (searchTokenRef.current === myTok) {
          setSearchBundle(res)
        }
      } catch (err) {
        if (searchTokenRef.current === myTok) {
          setSearchBundle((prev) => ({
            local_tracks: prev?.local_tracks || [],
            online_tracks: [],
            online_artists: [],
            online_albums: [],
            online_error: String(err || 'Online search failed')
          }))
        }
      } finally {
        if (searchTokenRef.current === myTok) {
          setIsSearching(false)
        }
      }
    },
    [navigateTo]
  )

  const handleSearchChange = (val) => {
    setSearchQuery(val)
    if (searchTimerRef.current) clearTimeout(searchTimerRef.current)
    if (!val.trim()) {
      searchTokenRef.current += 1
      setSearchBundle(null)
      setIsSearching(false)
      if (activeView === 'search') navigateTo('home')
      return
    }
    searchTimerRef.current = setTimeout(() => {
      runSearch(val)
    }, 300)
  }

  const handleClearSearch = useCallback(() => {
    if (searchTimerRef.current) {
      clearTimeout(searchTimerRef.current)
      searchTimerRef.current = null
    }
    searchTokenRef.current += 1
    setSearchQuery('')
    setSearchBundle(null)
    setIsSearching(false)
    navigateTo('home')
  }, [navigateTo])

  const handleOpenArtist = useCallback(
    async (artistInput) => {
      const name = typeof artistInput === 'string' ? artistInput : artistInput?.name || ''
      const browseId =
        typeof artistInput === 'object' && artistInput
          ? artistInput.browseId || artistInput.browse_id || null
          : null
      if (!name && !browseId) return
      const myTok = ++artistTokenRef.current
      setPrevViewBeforeArtist(activeView === 'artist' ? prevViewBeforeArtist : activeView)
      setSelectedArtist(name)
      setArtistProfile(null)
      navigateTo('artist')
      if (!isTauriEnv()) return
      setIsLoadingArtist(true)
      try {
        const prof = await solarApi.getArtistProfile(name, browseId)
        if (artistTokenRef.current === myTok) {
          setArtistProfile(prof)
        }
      } catch {
        if (artistTokenRef.current === myTok) {
          setArtistProfile({ name, browse_id: browseId, not_found: true, songs: [], genres: [] })
        }
      } finally {
        if (artistTokenRef.current === myTok) {
          setIsLoadingArtist(false)
        }
      }
    },
    [activeView, prevViewBeforeArtist, navigateTo]
  )

  const handleSelectView = useCallback(
    (view) => {
      navigateTo(view)
      if (view === 'settings') refreshMetrics()
    },
    [navigateTo, refreshMetrics]
  )

  const handleToggleLite = () => {
    setLiteMode((prev) => {
      const next = !prev
      localStorage.setItem('solarhaze-lite', next ? '1' : '0')
      return next
    })
  }

  const currentTrackDownloaded = useMemo(() => {
    const t = player.currentTrack
    if (!t) return false
    if (!t.is_online || t.is_download) return true
    return (
      downloadedKeys.has(t.id) ||
      downloadedKeys.has(`${(t.title || '').toLowerCase()}::${(t.artist || '').toLowerCase()}`)
    )
  }, [player.currentTrack, downloadedKeys])

  const viewConfig = useMemo(() => {
    switch (activeView) {
      case 'discover':
        return {
          mode: 'discover',
          title: discover?.tracks?.length ? discover.title || t('home_tile_spotify_playlist') : t('view_discover_default_title'),
          subtitle: discover?.tracks?.length
            ? t('view_discover_synced', { count: discover.tracks.length })
            : t('view_discover_empty_sub'),
          stamp: t('view_discover_stamp'),
          stampRight: discover?.tracks?.length ? t('view_discover_active') : t('view_discover_configurable'),
          heroCover: discover?.cover,
          tracks: discover?.tracks || [],
          loading: isLoadingDiscover
        }
      case 'library':
        return {
          mode: 'library',
          title: t('view_library_title'),
          subtitle: t('view_library_sub', { count: localTracks.length }),
          stamp: t('view_library_stamp'),
          stampRight: '0 MS',
          heroCover: localTracks[0]?.cover,
          tracks: localTracks,
          loading: false
        }
      case 'folder':
        return {
          mode: 'folder',
          title: selectedFolder?.name || t('view_folder_fallback'),
          subtitle: selectedFolder?.path || '',
          stamp: t('view_folder_stamp'),
          stampRight: t('view_folder_tracks', { count: folderTracks.length }),
          heroCover: selectedFolder?.sample_cover || folderTracks[0]?.cover,
          tracks: folderTracks,
          loading: false
        }
      case 'favorites':
        return {
          mode: 'favorites',
          title: t('view_favorites_title'),
          subtitle: t('view_favorites_sub', { count: favorites.length }),
          stamp: t('view_favorites_stamp'),
          stampRight: t('view_favorites_right'),
          heroCover: favorites[0]?.cover,
          tracks: favorites,
          loading: false
        }
      case 'top':
        return {
          mode: 'top',
          title: t('view_top_title'),
          subtitle: t('view_top_sub'),
          stamp: t('view_top_stamp'),
          stampRight: 'TOP',
          heroCover: topTracks[0]?.cover,
          tracks: topTracks,
          loading: false
        }
      case 'history':
        return {
          mode: 'history',
          title: t('view_history_title'),
          subtitle: t('view_history_sub'),
          stamp: t('view_history_stamp'),
          stampRight: t('view_history_right'),
          heroCover: historyTracks[0]?.cover,
          tracks: historyTracks,
          loading: false
        }
      case 'downloads':
        return {
          mode: 'downloads',
          title: t('view_downloads_title'),
          subtitle: t('view_downloads_sub'),
          stamp: t('view_downloads_stamp'),
          stampRight: '0 MS',
          heroCover: downloads[0]?.cover,
          tracks: downloads,
          loading: false
        }
      case 'artists':
        return { mode: 'artists', tracks: [] }
      case 'albums':
        return { mode: 'albums', tracks: [] }
      case 'search':
        return { mode: 'search', tracks: [], loading: isSearching }
      default:
        return { mode: 'discover', title: t('view_discover_default_title'), tracks: [] }
    }
  }, [
    activeView,
    discover,
    isLoadingDiscover,
    localTracks,
    selectedFolder,
    folderTracks,
    favorites,
    topTracks,
    historyTracks,
    downloads,
    isSearching,
    t
  ])

  return (
    <div className={`w-full h-full relative overflow-hidden ${liteMode ? 'lite-mode' : ''}`}>
      <LiquidSvgLens />
      <LiquidBackground palette={palette} liteMode={liteMode} />

      {/* Controles de ventana nativos Windows 11 pegados arriba a la derecha */}
      <NativeWindowControls />

      {/* Layout principal Liquid Gel */}
      <div className="relative z-10 w-full h-full flex flex-col px-[16px] pt-[8px] pb-[14px] gap-[10px] overflow-hidden">
        <TopPillBar
          activeView={activeView}
          onGoHome={() => handleSelectView('home')}
          onOpenSettings={() => handleSelectView('settings')}
          onOpenDiscover={() => handleSelectView('discover')}
          canGoBack={canGoBack}
          canGoForward={canGoForward}
          onGoBack={handleGoBack}
          onGoForward={handleGoForward}
          searchQuery={searchQuery}
          onSearchChange={handleSearchChange}
          onSearchSubmit={runSearch}
          isPlaying={player.isPlaying}
          updateInfo={updateInfo}
          updateNoticeOpen={updateNoticeOpen}
          updateProgress={updateProgress}
          isUpdatingApp={isUpdatingApp}
          onTriggerUpdate={handleInstallUpdate}
          onOpenUpdateNotice={() => setUpdateNoticeOpen(true)}
        />

        <div className="flex-1 min-h-0 flex gap-[12px] overflow-hidden">
          <SidebarNav
            activeView={activeView}
            selectedFolderId={selectedFolder?.id}
            onSelectView={handleSelectView}
            onSelectFolder={handleSelectFolder}
            folders={folders}
            onAddFolder={handleAddFolder}
            onRescanFolders={handleRescanFolders}
            isScanning={isScanning}
            counts={{
              local: localTracks.length,
              favorites: favorites.length,
              downloads: downloads.length
            }}
          />

          <main className="sh-glass-panel flex-1 min-w-0 overflow-hidden flex flex-col">
            <div className="flex-1 min-h-0 overflow-y-auto px-[20px] py-[18px] sh-scroll-inner">
            {activeView === 'home' ? (
              <HomeDashboardView
                discover={discover}
                favorites={favorites}
                history={historyTracks}
                topTracks={topTracks}
                downloads={downloads}
                localTracks={localTracks}
                folders={folders}
                currentTrack={player.currentTrack}
                onNavigateView={handleSelectView}
                onSelectFolder={handleSelectFolder}
                onPlayTrack={player.playTrack}
                onPlayAll={(list) => list.length && player.playTrack(list[0], list, 0)}
                onArtistClick={handleOpenArtist}
                onAlbumClick={(alb) => {
                  const q = `${alb.title} ${alb.artist}`
                  setSearchQuery(q)
                  runSearch(q)
                }}
                onPrewarm={player.prewarmTrack}
                onCancelPrewarm={player.cancelPrewarm}
              />
            ) : activeView === 'settings' ? (
              <div className="sh-animate-view flex flex-col gap-5 w-full pb-4">
                <div>
                  <span className="sh-stamp">{t('set_stamp')}</span>
                  <h1 className="text-[28px] font-black tracking-[-0.03em] text-white mt-1.5">
                    {t('set_heading')}
                  </h1>
                  <p className="text-[12.5px] text-white/70 mt-0.5">
                    {t('set_sub')}
                  </p>
                </div>

                <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 w-full">
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">{t('set_metric_proxy')}</p>
                    <p className="text-[15px] font-mono font-extrabold text-emerald-300 mt-1">
                      :{metrics?.proxy_port || '—'}
                    </p>
                  </div>
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">{t('set_metric_ram')}</p>
                    <p className="text-[15px] font-mono font-extrabold text-[#7DD3FC] mt-1">
                      {metrics?.cached_streams ?? 0}
                    </p>
                  </div>
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">{t('set_metric_ids')}</p>
                    <p className="text-[15px] font-mono font-extrabold text-white mt-1">
                      {metrics?.cached_video_ids ?? 0}
                    </p>
                  </div>
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">{t('set_metric_local')}</p>
                    <p className="text-[15px] font-mono font-extrabold text-white mt-1">
                      {metrics?.local_tracks ?? 0} / {metrics?.downloaded_tracks ?? 0}
                    </p>
                  </div>
                </div>

                {/* Actualizaciones del programa (Windows + Linux Mint XFCE vía GitHub Releases) */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-col gap-3 w-full">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <p className="text-[14px] font-extrabold text-white">{t('set_upd_title')}</p>
                        <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-mono font-bold bg-white/12 border border-white/20 text-white/90">
                          v{userPrefs?.app_version || updateInfo?.current_version || '1.2.6'}
                        </span>
                        <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-bold uppercase tracking-wider bg-sky-400/18 border border-sky-300/30 text-sky-200">
                          {userPrefs?.platform || updateInfo?.platform || 'desktop'}
                        </span>
                        {updateInfo?.update_available && (
                          <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-bold bg-emerald-500/25 border border-emerald-400/45 text-emerald-200">
                            {t('set_upd_available_badge', { version: updateInfo.latest_version })}
                          </span>
                        )}
                      </div>
                      <p className="text-[11.5px] text-white/65 mt-1">
                        {updateInfo?.update_available
                          ? t('set_upd_desc_available', { asset: updateInfo.asset_name || 'GitHub Releases' })
                          : t('set_upd_desc_synced')}
                      </p>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        type="button"
                        disabled={isCheckingUpdate || isUpdatingApp}
                        onClick={() => handleCheckUpdates(false)}
                        className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold disabled:opacity-55"
                      >
                        <span className={isCheckingUpdate ? 'inline-flex animate-spin' : 'inline-flex'}>
                          <RefreshIcon size={13} />
                        </span>
                        <span>{isCheckingUpdate ? t('set_upd_checking') : t('set_upd_check')}</span>
                      </button>
                      {updateInfo?.update_available && updateInfo?.can_auto_install && (
                        <button
                          type="button"
                          disabled={isUpdatingApp}
                          onClick={handleInstallUpdate}
                          className="px-4 py-1.5 rounded-full text-[12px] font-extrabold text-white border border-emerald-300/60 bg-emerald-500/35 hover:bg-emerald-500/50 cursor-pointer inline-flex items-center gap-1.5 disabled:opacity-60"
                        >
                          <DownloadIcon size={13} spinning={isUpdatingApp} />
                          <span>
                            {isUpdatingApp
                              ? t('set_upd_updating')
                              : t('set_upd_install', { version: updateInfo.latest_version })}
                          </span>
                        </button>
                      )}
                    </div>
                  </div>

                  {isUpdatingApp && updateProgress && (
                    <div className="flex flex-col gap-1.5 p-3 rounded-[12px] bg-black/26 border border-white/14">
                      <div className="flex items-center justify-between text-[11px] font-semibold text-white/85">
                        <span>{updateProgress.message}</span>
                        <span className="font-mono">{Math.round(updateProgress.percent || 0)}%</span>
                      </div>
                      <div className="w-full h-1.5 rounded-full bg-white/15 overflow-hidden">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-sky-400 to-emerald-400 transition-all duration-200"
                          style={{ width: `${Math.min(100, Math.max(4, updateProgress.percent || 0))}%` }}
                        />
                      </div>
                    </div>
                  )}

                  {updateInfo?.update_available && updateInfo?.release_notes && (
                    <div className="p-3 rounded-[12px] bg-black/22 border border-white/12 text-[11.5px] text-white/75 whitespace-pre-line max-h-28 overflow-y-auto">
                      {updateInfo.release_notes}
                    </div>
                  )}

                  <div className="flex items-center justify-between text-[11px] text-white/55">
                    <span>{t('set_upd_repo')}</span>
                    <button
                      type="button"
                      onClick={() =>
                        solarApi.openExternalUrl(
                          updateInfo?.release_url || 'https://github.com/Mau-Mountain/SolarHaze/releases'
                        )
                      }
                      className="text-[#7DD3FC] hover:text-white bg-transparent border-none cursor-pointer font-semibold p-0"
                    >
                      {t('set_upd_view_gh')}
                    </button>
                  </div>
                </div>

                {/* Idioma del programa, Región de búsqueda e Idioma de traducción de letras */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 grid grid-cols-1 md:grid-cols-3 gap-4 w-full">
                  <div className="flex flex-col justify-between gap-2">
                    <label htmlFor="sh-ui-lang-select" className="text-[12px] font-bold text-white leading-snug">
                      {t('set_lang_app_label')}
                    </label>
                    <select
                      id="sh-ui-lang-select"
                      value={uiLang}
                      disabled={isSavingPrefs}
                      onChange={(e) => handleSaveUserPreferences({ uiLang: e.target.value })}
                      className="w-full px-3.5 py-2 rounded-full text-[12px] bg-[#161a24] border border-white/25 text-white cursor-pointer"
                    >
                      <option value="auto" className="bg-[#161a24] text-white">
                        {t('set_lang_auto', {
                          detected: detectDeviceLanguage() === 'es' ? 'Español' : 'English'
                        })}
                      </option>
                      <option value="en" className="bg-[#161a24] text-white">
                        English
                      </option>
                      <option value="es" className="bg-[#161a24] text-white">
                        Español
                      </option>
                    </select>
                  </div>

                  <div className="flex flex-col justify-between gap-2">
                    <label htmlFor="sh-lang-select" className="text-[12px] font-bold text-white leading-snug">
                      {t('set_lang_lyrics_label')}
                    </label>
                    <select
                      id="sh-lang-select"
                      value={lyricsLang}
                      disabled={isSavingPrefs}
                      onChange={(e) => handleSaveUserPreferences({ lang: e.target.value })}
                      className="w-full px-3.5 py-2 rounded-full text-[12px] bg-[#161a24] border border-white/25 text-white cursor-pointer"
                    >
                      <option value="auto" className="bg-[#161a24] text-white">
                        {t('set_lang_lyrics_auto', { lang: getTargetLanguageName(lang, lang) })}
                      </option>
                      {LYRICS_TARGET_CODES.map((code) => (
                        <option key={code} value={code} className="bg-[#161a24] text-white">
                          {getTargetLanguageName(code, lang)} ({code})
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="flex flex-col justify-between gap-2">
                    <label htmlFor="sh-region-select" className="text-[12px] font-bold text-white leading-snug">
                      {t('set_lang_region_label')}
                    </label>
                    <select
                      id="sh-region-select"
                      value={youtubeRegion}
                      disabled={isSavingPrefs}
                      onChange={(e) => handleSaveUserPreferences({ region: e.target.value })}
                      className="w-full px-3.5 py-2 rounded-full text-[12px] bg-[#161a24] border border-white/25 text-white cursor-pointer"
                    >
                      {(YOUTUBE_REGIONS[lang] || YOUTUBE_REGIONS.en).map((r) => (
                        <option key={r.code} value={r.code} className="bg-[#161a24] text-white">
                          {r.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                {/* Tarjetas compactas en 2 columnas en pantallas anchas */}
                <div className="grid grid-cols-1 xl:grid-cols-2 gap-4 w-full">
                  <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex items-center justify-between gap-4">
                    <div className="min-w-0">
                      <p className="text-[13.5px] font-bold text-white">{t('set_glass_title')}</p>
                      <p className="text-[11.5px] text-white/65 mt-0.5">
                        {t('set_glass_sub')}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={handleToggleLite}
                      className={`px-4 py-1.5 rounded-full text-[12px] font-bold cursor-pointer border-none shrink-0 ${
                        liteMode ? 'bg-white/20 text-white' : 'sh-nav-active'
                      }`}
                    >
                      {liteMode ? t('set_glass_lite') : t('set_glass_ultra')}
                    </button>
                  </div>

                  <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex items-center justify-between gap-4">
                    <div className="min-w-0">
                      <p className="text-[13.5px] font-bold text-white">{t('set_cache_title')}</p>
                      <p className="text-[11.5px] text-white/65 mt-0.5">
                        {t('set_cache_sub', { count: metrics?.cached_video_ids ?? 0 })}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={handleClearResolvedCache}
                      className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold shrink-0"
                    >
                      <RefreshIcon size={13} />
                      <span>{t('set_cache_clear')}</span>
                    </button>
                  </div>
                </div>

                {/* Servidor en segundo plano (Bandeja del sistema, ahorro RAM WebView2 y arranque con Windows) */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-col gap-3.5 w-full">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="flex items-start gap-2.5 min-w-0 flex-1">
                      <span className="w-8 h-8 rounded-[11px] bg-sky-400/20 border border-sky-300/35 text-sky-200 flex items-center justify-center shrink-0 mt-0.5">
                        <ServerIcon size={16} />
                      </span>
                      <div className="min-w-0">
                        <div className="flex items-center gap-2 flex-wrap">
                          <p className="text-[14px] font-extrabold text-white">{t('set_bg_title')}</p>
                          <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-mono font-bold bg-emerald-500/20 border border-emerald-300/35 text-emerald-200">
                            {mobileStatus?.running
                              ? t('set_bg_badge_fixed', {
                                  https: mobileStatus.https_port || 5281,
                                  http: mobileStatus.port || 5280
                                })
                              : t('set_bg_badge_ready')}
                          </span>
                        </div>
                        <p className="text-[11.5px] text-white/65 mt-0.5 leading-relaxed">
                          {t('set_bg_sub')}
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => solarApi.quitApplication()}
                      className="px-3.5 py-1.5 rounded-full text-[11.5px] font-bold bg-white/10 hover:bg-rose-500/35 text-white/90 border border-white/18 cursor-pointer inline-flex items-center gap-1.5 shrink-0"
                    >
                      <PowerIcon size={13} />
                      <span>{t('set_bg_quit_btn')}</span>
                    </button>
                  </div>

                  <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
                    <div className="p-3.5 rounded-[14px] bg-black/22 border border-white/14 flex items-center justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-[12.5px] font-bold text-white">{t('set_bg_tray_label')}</p>
                        <p className="text-[11px] text-white/60 mt-0.5 leading-snug">{t('set_bg_tray_hint')}</p>
                      </div>
                      <button
                        type="button"
                        disabled={isSavingPrefs}
                        onClick={() => handleSaveUserPreferences({ backgroundServer: !backgroundServerEnabled })}
                        className={`px-3.5 py-1.5 rounded-full text-[11.5px] font-bold cursor-pointer border-none shrink-0 disabled:opacity-55 ${
                          backgroundServerEnabled ? 'sh-nav-active' : 'bg-white/16 text-white/80'
                        }`}
                      >
                        {backgroundServerEnabled ? t('set_bg_on') : t('set_bg_off')}
                      </button>
                    </div>

                    {(userPrefs?.platform === 'windows' || !userPrefs?.platform) && (
                      <div className="p-3.5 rounded-[14px] bg-black/22 border border-white/14 flex items-center justify-between gap-3">
                        <div className="min-w-0">
                          <p className="text-[12.5px] font-bold text-white">{t('set_bg_startup_label')}</p>
                          <p className="text-[11px] text-white/60 mt-0.5 leading-snug">{t('set_bg_startup_hint')}</p>
                        </div>
                        <button
                          type="button"
                          disabled={isSavingPrefs}
                          onClick={() => handleSaveUserPreferences({ startup: !launchAtStartup })}
                          className={`px-3.5 py-1.5 rounded-full text-[11.5px] font-bold cursor-pointer border-none shrink-0 disabled:opacity-55 ${
                            launchAtStartup ? 'sh-nav-active' : 'bg-white/16 text-white/80'
                          }`}
                        >
                          {launchAtStartup ? t('set_bg_on') : t('set_bg_off')}
                        </button>
                      </div>
                    )}
                  </div>
                </div>

                <DiscordSettingsCard
                  status={discordStatus}
                  currentTrack={player.currentTrack}
                  isPlaying={player.isPlaying}
                  currentTime={player.currentTime}
                  duration={player.duration}
                  musicUrl={player.streamMeta?.music_url || null}
                  onUpdateConfig={handleUpdateDiscordConfig}
                  onReconnect={handleReconnectDiscord}
                />

                {/* Playlist pública de Spotify configurable + Carpetas locales */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-col gap-2.5 w-full">
                  <div>
                    <p className="text-[13.5px] font-bold text-white">{t('set_sp_title')}</p>
                    <p className="text-[11.5px] text-white/65 mt-0.5">
                      {t('set_sp_sub')}
                    </p>
                  </div>
                  <form
                    onSubmit={(e) => {
                      e.preventDefault()
                      handleSaveUserPreferences({ playlistUrl: customPlaylistUrl, openDiscover: Boolean(customPlaylistUrl.trim()) })
                    }}
                    className="flex flex-wrap gap-2"
                  >
                    <input
                      type="text"
                      value={customPlaylistUrl}
                      onChange={(e) => setCustomPlaylistUrl(e.target.value)}
                      placeholder="https://open.spotify.com/playlist/..."
                      className="flex-1 min-w-[220px] px-3.5 py-2 rounded-full text-[12.5px] bg-black/24 border border-white/25 text-white placeholder:text-white/50"
                    />
                    <button
                      type="submit"
                      disabled={isSavingPrefs}
                      className="sh-pill-btn px-4 py-2 text-[12px] font-bold disabled:opacity-55"
                    >
                      <CheckIcon size={13} />
                      <span>{t('set_sp_save')}</span>
                    </button>
                    {customPlaylistUrl.trim() && (
                      <button
                        type="button"
                        disabled={isSavingPrefs}
                        onClick={() => handleSaveUserPreferences({ playlistUrl: '' })}
                        className="px-3.5 py-2 rounded-full text-[12px] font-bold bg-white/12 hover:bg-rose-500/35 text-white border border-white/18 cursor-pointer"
                      >
                        {t('set_sp_remove')}
                      </button>
                    )}
                  </form>
                </div>

                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-wrap items-center justify-between gap-4 w-full">
                  <div className="min-w-0">
                    <p className="text-[13.5px] font-bold text-white">{t('set_folders_title')}</p>
                    <p className="text-[11.5px] text-white/65 mt-0.5">
                      {t('set_folders_sub', { folders: folders.length, favs: favorites.length })}
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2 shrink-0">
                    {userPrefs?.has_aura_db && (
                      <button type="button" onClick={handleImportAuraFavs} className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold">
                        <HeartIcon active size={13} />
                        <span>{t('set_folders_sync_aura')}</span>
                      </button>
                    )}
                    <button type="button" onClick={handleRescanFolders} className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold">
                      <RefreshIcon size={13} />
                      <span>{t('set_folders_rescan')}</span>
                    </button>
                    <button type="button" onClick={handleAddFolder} className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold">
                      <PlusIcon size={13} />
                      <span>{t('set_folders_add')}</span>
                    </button>
                  </div>
                </div>

                {/* Registro interno de errores desplegable + Autodiagnóstico interactivo */}
                <DiagnosticsPanel
                  errorLogs={errorLogs}
                  logFilePath={logFilePath}
                  onlyErrorsLog={onlyErrorsLog}
                  onToggleOnlyErrors={() => setOnlyErrorsLog((v) => !v)}
                  onRefresh={refreshMetrics}
                  onClearLogs={async () => {
                    await solarApi.clearErrorLogs()
                    setErrorLogs([])
                    showToast(t('toast_logs_cleared'))
                  }}
                  onNotify={showToast}
                />
              </div>
            ) : activeView === 'artist' ? (
              <ArtistProfileView
                artistName={selectedArtist}
                profile={artistProfile}
                isLoading={isLoadingArtist}
                currentTrack={player.currentTrack}
                isPlaying={player.isPlaying}
                favoriteIds={favoriteIds}
                isTrackFavorite={isTrackFavorite}
                downloadedKeys={downloadedKeys}
                downloadingIds={downloadingIds}
                onBack={() => handleSelectView(prevViewBeforeArtist || 'home')}
                onPlayTrack={player.playTrack}
                onToggleFavorite={handleToggleFavorite}
                onDownload={handleDownload}
                onPrewarm={player.prewarmTrack}
                onCancelPrewarm={player.cancelPrewarm}
              />
            ) : (
              <TrackListView
                mode={viewConfig.mode}
                title={viewConfig.title}
                subtitle={viewConfig.subtitle}
                stamp={viewConfig.stamp}
                stampRight={viewConfig.stampRight}
                heroCover={viewConfig.heroCover}
                tracks={viewConfig.tracks}
                searchBundle={searchBundle}
                searchQuery={searchQuery}
                isLoadingList={viewConfig.loading}
                currentTrack={player.currentTrack}
                isPlaying={player.isPlaying}
                favoriteIds={favoriteIds}
                isTrackFavorite={isTrackFavorite}
                downloadedKeys={downloadedKeys}
                downloadingIds={downloadingIds}
                allLocalTracks={localTracks}
                onPlayTrack={player.playTrack}
                onPlayAll={(list) => list.length && player.playTrack(list[0], list, 0)}
                onShufflePlay={(list) => {
                  if (!list.length) return
                  const idx = Math.floor(Math.random() * list.length)
                  player.playTrack(list[idx], list, idx)
                }}
                onRefreshDiscover={loadDiscover}
                onToggleFavorite={handleToggleFavorite}
                onDownload={handleDownload}
                onArtistClick={handleOpenArtist}
                onAlbumClick={(alb) => {
                  const q = `${alb.title} ${alb.artist}`
                  setSearchQuery(q)
                  runSearch(q)
                }}
                onPrewarm={player.prewarmTrack}
                onCancelPrewarm={player.cancelPrewarm}
                savedPlaylistUrl={customPlaylistUrl}
                onSavePlaylistUrl={(url) => handleSaveUserPreferences({ playlistUrl: url, openDiscover: false })}
                onRetrySearch={() => runSearch(searchQuery)}
                onClearSearch={handleClearSearch}
              />
            )}
            </div>
          </main>

          <NowPlayingPanel
            track={player.currentTrack}
            streamMeta={player.streamMeta}
            isPlaying={player.isPlaying}
            isLoading={player.isLoading}
            lyrics={lyrics?.ownerTrackId === player.currentTrack?.id ? lyrics : null}
            isLoadingLyrics={isLoadingLyrics}
            translatedLyrics={
              translatedLyrics?.ownerTrackId === player.currentTrack?.id ? translatedLyrics : null
            }
            translationMode={translationMode}
            currentTime={player.currentTime}
            onArtistClick={handleOpenArtist}
            onOpenFullscreen={() => player.currentTrack && setFullscreenOpen(true)}
            onOpenLyrics={() => player.currentTrack && setFullscreenOpen(true)}
            onSelectSource={handleSelectTrackSource}
            onResetSource={handleResetTrackSource}
          />
        </div>

        {/* Cápsula inferior con Letras + Traducir + Teléfono QR + Volumen */}
        <FloatingMiniPlayer
          track={player.currentTrack}
          isPlaying={player.isPlaying}
          isLoading={player.isLoading}
          currentTime={player.currentTime}
          duration={player.duration}
          volume={player.volume}
          onVolumeChange={player.setVolume}
          shuffle={player.shuffle}
          onToggleShuffle={player.toggleShuffle}
          repeatMode={player.repeatMode}
          onCycleRepeat={player.cycleRepeat}
          onTogglePlay={player.togglePlayPause}
          onNext={player.handleNext}
          onPrevious={player.handlePrevious}
          onSeek={player.seek}
          isFavorite={player.currentTrack ? isTrackFavorite(player.currentTrack) : false}
          onToggleFavorite={handleToggleFavorite}
          isDownloaded={currentTrackDownloaded}
          isDownloading={player.currentTrack ? downloadingIds.has(player.currentTrack.id) : false}
          onDownload={handleDownload}
          onOpenLyrics={() => player.currentTrack && setFullscreenOpen(true)}
          onOpenFullscreen={() => player.currentTrack && setFullscreenOpen(true)}
          onArtistClick={handleOpenArtist}
          translationMode={translationMode}
          isTranslating={isTranslating}
          onToggleTranslate={handleToggleTranslateBtn}
          mobileRunning={Boolean(mobileStatus?.running)}
          mobileClients={mobileStatus?.connected_clients || 0}
          onOpenMobile={handleOpenMobileModal}
        />
      </div>

      {/* Letras sincronizadas + Traducción y Romaji a pantalla completa */}
      <FullscreenMirage
        open={fullscreenOpen}
        track={player.currentTrack}
        streamMeta={player.streamMeta}
        palette={palette}
        lyrics={lyrics?.ownerTrackId === player.currentTrack?.id ? lyrics : null}
        isLoadingLyrics={isLoadingLyrics}
        translatedLyrics={
          translatedLyrics?.ownerTrackId === player.currentTrack?.id ? translatedLyrics : null
        }
        translationMode={translationMode}
        isTranslating={isTranslating}
        onChangeTranslationMode={handleChangeTranslationMode}
        isPlaying={player.isPlaying}
        isLoading={player.isLoading}
        currentTime={player.currentTime}
        duration={player.duration}
        isFavorite={player.currentTrack ? isTrackFavorite(player.currentTrack) : false}
        isDownloaded={currentTrackDownloaded}
        isDownloading={player.currentTrack ? downloadingIds.has(player.currentTrack.id) : false}
        onClose={() => setFullscreenOpen(false)}
        onTogglePlay={player.togglePlayPause}
        onNext={player.handleNext}
        onPrevious={player.handlePrevious}
        onSeek={player.seek}
        onToggleFavorite={handleToggleFavorite}
        onDownload={handleDownload}
      />

      {/* Modal QR para SolarHaze Móvil Web (100% SVG, sin emojis) */}
      <MobileConnectModal
        open={mobileModalOpen}
        status={mobileStatus}
        isStarting={isStartingMobile}
        onClose={() => setMobileModalOpen(false)}
        onStart={handleStartMobile}
        onStop={handleStopMobile}
        onToggleRequireToken={handleToggleMobileRequireToken}
      />

      {/* Notificación flotante de nueva actualización disponible */}
      {updateNoticeOpen && updateInfo?.update_available && (
        <div
          role="status"
          style={{
            position: 'fixed',
            top: '60px',
            right: '18px',
            zIndex: 155,
            background: 'linear-gradient(155deg, rgba(10, 22, 44, 0.90) 0%, rgba(12, 20, 36, 0.94) 100%)'
          }}
          className="w-[min(360px,calc(100vw-36px))] sh-glass-panel p-4 flex flex-col gap-3 border-emerald-300/65 shadow-[0_18px_44px_rgba(0,10,28,0.68)] sh-animate-view"
        >
          <div className="flex items-start justify-between gap-2.5">
            <div className="flex items-center gap-2.5 min-w-0">
              <div className="w-9 h-9 rounded-full bg-emerald-500/28 border border-emerald-300/60 text-emerald-200 flex items-center justify-center shrink-0">
                <BellIcon size={16} />
              </div>
              <div className="min-w-0">
                <p className="text-[13px] font-extrabold text-white leading-tight">
                  {t('upd_notif_title')}
                </p>
                <p className="text-[11.5px] text-white/75 leading-snug mt-0.5 truncate">
                  {t('upd_notif_sub', { version: updateInfo.latest_version })}
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setUpdateNoticeOpen(false)}
              title={t('upd_notif_dismiss')}
              aria-label={t('upd_notif_dismiss')}
              className="w-6 h-6 rounded-full bg-white/12 hover:bg-white/25 text-white/80 hover:text-white flex items-center justify-center border-none cursor-pointer shrink-0"
            >
              <CloseIcon size={12} />
            </button>
          </div>

          {isUpdatingApp && updateProgress && (
            <div className="flex flex-col gap-1">
              <div className="flex items-center justify-between text-[10.5px] font-semibold text-white/85">
                <span className="truncate">{updateProgress.message}</span>
                <span className="font-mono shrink-0">{Math.round(updateProgress.percent || 0)}%</span>
              </div>
              <div className="w-full h-1.5 rounded-full bg-white/15 overflow-hidden">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-sky-400 to-emerald-400 transition-all duration-200"
                  style={{ width: `${Math.min(100, Math.max(4, updateProgress.percent || 0))}%` }}
                />
              </div>
            </div>
          )}

          <div className="flex items-center gap-2">
            {updateInfo.can_auto_install ? (
              <button
                type="button"
                disabled={isUpdatingApp}
                onClick={handleInstallUpdate}
                className="flex-1 py-1.5 px-3 rounded-full text-[11.5px] font-extrabold text-white border border-emerald-300/60 bg-emerald-500/35 hover:bg-emerald-500/52 cursor-pointer inline-flex items-center justify-center gap-1.5 disabled:opacity-60"
              >
                <DownloadIcon size={13} spinning={isUpdatingApp} />
                <span>{isUpdatingApp ? t('set_upd_updating') : t('upd_notif_install')}</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() => solarApi.openExternalUrl(updateInfo.release_url)}
                className="flex-1 py-1.5 px-3 rounded-full text-[11.5px] font-extrabold text-white border border-emerald-300/60 bg-emerald-500/35 hover:bg-emerald-500/52 cursor-pointer inline-flex items-center justify-center gap-1.5"
              >
                <DownloadIcon size={13} />
                <span>{t('set_upd_view_gh')}</span>
              </button>
            )}
            <button
              type="button"
              onClick={() => {
                setUpdateNoticeOpen(false)
                handleSelectView('settings')
              }}
              className="py-1.5 px-3 rounded-full text-[11.5px] font-bold text-white/90 bg-white/14 hover:bg-white/24 border border-white/20 cursor-pointer"
            >
              {t('upd_notif_details')}
            </button>
          </div>
        </div>
      )}

      {/* Toast discreto */}
      {(toast || player.errorMsg) && (
        <div
          style={{
            position: 'fixed',
            bottom: '92px',
            left: '50%',
            transform: 'translateX(-50%)',
            zIndex: 160,
            background: 'linear-gradient(160deg, rgba(12, 26, 52, 0.88) 0%, rgba(10, 18, 36, 0.92) 100%)'
          }}
          className="sh-liquid-capsule px-4 py-1.5 text-[12px] font-bold text-white pointer-events-none"
        >
          {player.errorMsg || toast}
        </div>
      )}
    </div>
  )
}
