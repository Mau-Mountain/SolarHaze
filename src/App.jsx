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
import { HeartIcon, RefreshIcon, PlusIcon, DownloadIcon, CheckIcon } from './components/SolarIcons'

const YOUTUBE_REGIONS = [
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
]

const LYRICS_LANGUAGES = [
  { code: 'es', label: 'Español (es)' },
  { code: 'en', label: 'Inglés (en)' },
  { code: 'pt', label: 'Portugués (pt)' },
  { code: 'fr', label: 'Francés (fr)' },
  { code: 'de', label: 'Alemán (de)' },
  { code: 'it', label: 'Italiano (it)' },
  { code: 'ja', label: 'Japonés (ja)' }
]

export default function App() {
  const player = useSolarPlayer()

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
  const [lyricsLang, setLyricsLang] = useState('es')
  const [userPrefs, setUserPrefs] = useState(null)
  const [isSavingPrefs, setIsSavingPrefs] = useState(false)

  // Auto-actualizador nativo (GitHub Releases Windows + Linux)
  const [updateInfo, setUpdateInfo] = useState(null)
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
  const [isRefreshingApp, setIsRefreshingApp] = useState(false)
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
      showToast(added > 0 ? `Importados ${added} Me Gusta de Aura Player` : 'Tus Me Gusta de Aura Player ya están sincronizados')
    } catch (err) {
      showToast(`Error importando favoritos: ${String(err)}`)
    }
  }, [refreshMetrics, showToast])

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
          if (customUrl) showToast('Playlist de Spotify actualizada')
        }
      } catch (err) {
        showToast(typeof err === 'string' && err.length < 110 ? err : 'No se pudo cargar la playlist de Spotify')
      } finally {
        setIsLoadingDiscover(false)
      }
    },
    [showToast]
  )

  const handleSaveUserPreferences = useCallback(
    async ({ playlistUrl, region, lang, openDiscover = false } = {}) => {
      if (!isTauriEnv()) return
      setIsSavingPrefs(true)
      try {
        const nextUrl = (playlistUrl !== undefined ? playlistUrl : customPlaylistUrl).trim()
        const nextRegion = region || youtubeRegion
        const nextLang = lang || lyricsLang
        const saved = await solarApi.updateUserPreferences(nextUrl, nextRegion, nextLang)
        if (saved) {
          setUserPrefs(saved)
          setCustomPlaylistUrl(saved.discover_playlist_url || '')
          setYoutubeRegion(saved.youtube_region || 'US')
          setLyricsLang(saved.lyrics_lang || 'es')
          if (saved.lyrics_lang !== lyricsLang) {
            translatedKeyRef.current = ''
            setTranslatedLyrics(null)
          }
          if (playlistUrl !== undefined) {
            await loadDiscover(saved.discover_playlist_url || null)
            if (openDiscover && saved.discover_playlist_url) {
              navigateTo('discover')
            }
          }
          showToast('Preferencias guardadas')
        }
      } catch (err) {
        showToast(`Error guardando preferencias: ${String(err)}`)
      } finally {
        setIsSavingPrefs(false)
      }
    },
    [customPlaylistUrl, youtubeRegion, lyricsLang, loadDiscover, navigateTo, showToast]
  )

  const handleCheckUpdates = useCallback(
    async (silent = false) => {
      if (!isTauriEnv() || isCheckingUpdate) return null
      setIsCheckingUpdate(true)
      try {
        const info = await solarApi.checkForUpdates()
        if (info) {
          setUpdateInfo(info)
          if (!silent) {
            showToast(
              info.update_available
                ? `Nueva versión v${info.latest_version} disponible`
                : `Ya tienes la última versión (v${info.current_version})`
            )
          }
        }
        return info
      } catch (err) {
        if (!silent) showToast(`No se pudo comprobar actualizaciones: ${String(err)}`)
        return null
      } finally {
        setIsCheckingUpdate(false)
      }
    },
    [isCheckingUpdate, showToast]
  )

  const handleInstallUpdate = useCallback(async () => {
    if (!isTauriEnv() || isUpdatingApp) return
    setIsUpdatingApp(true)
    setUpdateProgress({
      stage: 'downloading',
      percent: 0,
      downloaded_bytes: 0,
      total_bytes: 0,
      message: 'Preparando descarga desde GitHub...'
    })
    try {
      const msg = await solarApi.installAppUpdate()
      if (msg) showToast(msg)
    } catch (err) {
      setUpdateProgress(null)
      showToast(`No se pudo actualizar: ${String(err)}`)
    } finally {
      setIsUpdatingApp(false)
    }
  }, [isUpdatingApp, showToast])

  useEffect(() => {
    loadLibraryData()
    // Cargar preferencias persistidas del usuario (playlist Spotify, región YTM, idioma letras) antes de Discover
    if (isTauriEnv()) {
      solarApi
        .getUserPreferences()
        .then((prefs) => {
          if (prefs) {
            setUserPrefs(prefs)
            setCustomPlaylistUrl(prefs.discover_playlist_url || '')
            setYoutubeRegion(prefs.youtube_region || 'US')
            setLyricsLang(prefs.lyrics_lang || 'es')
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
    // Comprobación silenciosa de nuevas versiones en GitHub Releases (sin bloquear el arranque)
    const tUpd = setTimeout(() => {
      solarApi.checkForUpdates().then((info) => info && setUpdateInfo(info)).catch(() => {})
    }, 3500)
    return () => {
      clearTimeout(tMob)
      clearTimeout(tUpd)
    }
  }, [loadLibraryData, loadDiscover])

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

  // Cargar letras sincronizadas
  useEffect(() => {
    const tr = player.currentTrack
    if (!tr || !isTauriEnv()) {
      setLyrics(null)
      setTranslatedLyrics(null)
      return
    }
    let alive = true
    setIsLoadingLyrics(true)
    setTranslatedLyrics(null)
    translatedKeyRef.current = ''
    solarApi
      .getLyrics(tr.title, tr.artist, tr.duration_seconds || 0)
      .then((res) => {
        if (alive) setLyrics(res)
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

  // Traducir automáticamente al idioma elegido (+ Romaji si aplica) cuando la traducción está activa (sin bucles)
  useEffect(() => {
    if (translationMode === 'off' || !lyrics?.lines?.length || !player.currentTrack || !isTauriEnv()) {
      return
    }
    const trackKey = `${(player.currentTrack.artist || '').toLowerCase()}::${(player.currentTrack.title || '').toLowerCase()}::${lyrics.lines.length}::${lyricsLang}`
    if (translatedKeyRef.current === trackKey) {
      return
    }
    translatedKeyRef.current = trackKey
    let alive = true
    setIsTranslating(true)
    solarApi
      .translateLyrics(trackKey, lyrics.lines, lyricsLang || 'es')
      .then((res) => {
        if (alive && res) setTranslatedLyrics(res)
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
  }, [translationMode, lyrics, player.currentTrack?.id, lyricsLang])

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

  // Atajos de teclado
  const refreshAppRef = useRef(null)
  useEffect(() => {
    const onKey = (e) => {
      if (e.key === 'F5') {
        e.preventDefault()
        refreshAppRef.current?.()
        return
      }
      if (e.target.tagName === 'INPUT' || e.target.tagName === 'TEXTAREA') return
      if (e.code === 'Space') {
        e.preventDefault()
        player.togglePlayPause()
      } else if (e.code === 'Escape') {
        setFullscreenOpen(false)
        setMobileModalOpen(false)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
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
        }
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
      palette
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
    palette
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
        showToast('No se pudo actualizar la configuración de Discord')
      }
    },
    [showToast]
  )

  const handleReconnectDiscord = useCallback(async () => {
    if (!isTauriEnv()) return
    try {
      const st = await solarApi.reconnectDiscord()
      if (st) setDiscordStatus(st)
      showToast(st?.connected ? 'Conectado con Discord' : 'Buscando Discord en segundo plano…')
    } catch {
      showToast('No se pudo reconectar con Discord')
    }
  }, [showToast])

  // Botón superior derecho "Actualizar" (↻): refresca biblioteca, Descubrimiento, vista activa y reconecta Discord/Móvil sin cortar la música
  const handleRefreshApp = useCallback(
    async (ev) => {
      if (ev?.shiftKey) {
        window.location.reload()
        return
      }
      if (isRefreshingApp) return
      setIsRefreshingApp(true)
      try {
        if (isTauriEnv()) {
          if (folders.length > 0) {
            await solarApi.rescanAllFolders().catch(() => {})
          }
          const jobs = [
            loadLibraryData(),
            loadDiscover(customPlaylistUrl.trim() || null),
            solarApi.getMobileStatus().then((st) => st && setMobileStatus(st)).catch(() => {}),
            solarApi.reconnectDiscord().then((st) => st && setDiscordStatus(st)).catch(() => {})
          ]
          if (activeView === 'folder' && selectedFolder?.id) {
            jobs.push(
              solarApi
                .getLocalTracks(selectedFolder.id)
                .then((t) => setFolderTracks(t || []))
                .catch(() => {})
            )
          } else if (activeView === 'artist' && selectedArtist) {
            jobs.push(
              solarApi
                .getArtistProfile(selectedArtist)
                .then((p) => p && setArtistProfile(p))
                .catch(() => {})
            )
          } else if (activeView === 'search' && searchQuery.trim()) {
            jobs.push(
              solarApi
                .searchHybrid(searchQuery.trim())
                .then((b) => b && setSearchBundle(b))
                .catch(() => {})
            )
          }
          await Promise.allSettled(jobs)
          pushStateToMobile(true)
          const p = playerRef.current
          if (p.currentTrack) {
            const liveTime =
              typeof window !== 'undefined' && window.__solarAudio && !isNaN(window.__solarAudio.currentTime)
                ? window.__solarAudio.currentTime
                : p.currentTime || 0
            solarApi.updateDiscordPresence({
              track: p.currentTrack,
              is_playing: Boolean(p.isPlaying),
              is_loading: Boolean(p.isLoading),
              current_time: liveTime,
              duration: p.duration || p.currentTrack?.duration_seconds || 0,
              resolved_video_id: p.streamMeta?.video_id || p.currentTrack?.video_id || null,
              music_url: p.streamMeta?.music_url || null
            })
          }
        }
        showToast('SolarHaze actualizado')
      } finally {
        setIsRefreshingApp(false)
      }
    },
    [
      isRefreshingApp,
      folders.length,
      loadLibraryData,
      loadDiscover,
      customPlaylistUrl,
      activeView,
      selectedFolder?.id,
      selectedArtist,
      searchQuery,
      pushStateToMobile,
      showToast
    ]
  )
  refreshAppRef.current = handleRefreshApp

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
        showToast(`Servidor móvil activo en ${st.mdns_active ? st.mdns_display_url : st.display_url}`)
      }
    } catch (err) {
      showToast(`Error iniciando servidor móvil: ${String(err)}`)
    } finally {
      setIsStartingMobile(false)
    }
  }, [showToast])

  const handleStopMobile = useCallback(async () => {
    if (!isTauriEnv()) return
    const st = await solarApi.stopMobileServer().catch(() => null)
    if (st) setMobileStatus(st)
    showToast('Servidor móvil detenido')
  }, [showToast])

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
        showToast(added ? `Guardada "${track.title}" en Favoritos` : 'Quitada de Favoritos')
      } catch {
        showToast('Error actualizando favoritos')
      }
    },
    [showToast, player.currentTrack?.id, player.streamMeta?.video_id]
  )
  favToggleRef.current = handleToggleFavorite

  const handleSelectTrackSource = useCallback(
    async (track, chosen) => {
      if (!track || !chosen || !isTauriEnv()) return
      try {
        await solarApi.setTrackSource(track, chosen)
        showToast(`Fuente cambiada a "${chosen.title}"`)
        await player.playTrack(track, player.queue, player.queueIndex, {
          forceFresh: true,
          resetRetries: true
        })
        refreshMetrics()
      } catch (err) {
        showToast(`No se pudo cambiar la fuente: ${String(err)}`)
      }
    },
    [player, refreshMetrics, showToast]
  )

  const handleResetTrackSource = useCallback(
    async (track) => {
      if (!track || !isTauriEnv()) return
      try {
        await solarApi.resetTrackSource(track)
        showToast(`Re-buscando audio oficial para "${track.title}"…`)
        await player.playTrack(track, player.queue, player.queueIndex, {
          forceFresh: true,
          resetRetries: true
        })
        refreshMetrics()
      } catch (err) {
        showToast(`No se pudo re-buscar la fuente: ${String(err)}`)
      }
    },
    [player, refreshMetrics, showToast]
  )

  const handleClearResolvedCache = useCallback(async () => {
    if (!isTauriEnv()) return
    try {
      const cleared = await solarApi.clearResolvedCache()
      refreshMetrics()
      showToast(`Caché de coincidencias limpiado (${cleared || 0} entradas)`)
    } catch {
      showToast('No se pudo limpiar el caché de coincidencias')
    }
  }, [refreshMetrics, showToast])

  const handleDownload = useCallback(
    async (track) => {
      if (!track || !track.is_online || !isTauriEnv()) return
      setDownloadingIds((prev) => new Set(prev).add(track.id))
      showToast(`Descargando "${track.title}"...`)
      try {
        await solarApi.downloadTrack(track)
        const dls = await solarApi.getDownloads()
        if (dls) setDownloads(dls)
        refreshMetrics()
        showToast(`"${track.title}" guardada en Descargas Offline`)
      } catch (err) {
        showToast(`No se pudo descargar: ${String(err)}`)
      } finally {
        setDownloadingIds((prev) => {
          const next = new Set(prev)
          next.delete(track.id)
          return next
        })
      }
    },
    [refreshMetrics, showToast]
  )

  const handleAddFolder = useCallback(async () => {
    if (!isTauriEnv()) return
    setIsScanning(true)
    try {
      const res = await solarApi.pickAndScanFolder()
      if (res) {
        const [folderInfo, count] = res
        await loadLibraryData()
        showToast(`Carpeta "${folderInfo.name}" indexada (${count} pistas)`)
      }
    } catch {
      showToast('Error escaneando la carpeta')
    } finally {
      setIsScanning(false)
    }
  }, [loadLibraryData, showToast])

  const handleRescanFolders = useCallback(async () => {
    if (!isTauriEnv()) return
    setIsScanning(true)
    try {
      const total = await solarApi.rescanAllFolders()
      await loadLibraryData()
      showToast(`Carpetas re-escaneadas (${total} pistas)`)
    } finally {
      setIsScanning(false)
    }
  }, [loadLibraryData, showToast])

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
        navigateTo('home')
        return
      }
      const myTok = ++searchTokenRef.current
      navigateTo('search')
      if (!isTauriEnv()) return
      setIsSearching(true)
      try {
        const res = await solarApi.searchHybrid(trimmed)
        if (searchTokenRef.current === myTok) {
          setSearchBundle(res)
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
      if (activeView === 'search') navigateTo('home')
      return
    }
    searchTimerRef.current = setTimeout(() => {
      runSearch(val)
    }, 300)
  }

  const handleOpenArtist = useCallback(
    async (artistName) => {
      if (!artistName) return
      setPrevViewBeforeArtist(activeView === 'artist' ? prevViewBeforeArtist : activeView)
      setSelectedArtist(artistName)
      navigateTo('artist')
      if (!isTauriEnv()) return
      setIsLoadingArtist(true)
      try {
        const prof = await solarApi.getArtistProfile(artistName)
        setArtistProfile(prof)
      } finally {
        setIsLoadingArtist(false)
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
          title: discover?.tracks?.length ? discover.title || 'Playlist de Spotify' : 'Descubrimiento / Spotify',
          subtitle: discover?.tracks?.length
            ? `${discover.tracks.length} temas sincronizados`
            : 'Pega cualquier playlist pública de Spotify para empezar',
          stamp: 'SPOTIFY PICK',
          stampRight: discover?.tracks?.length ? 'ACTIVA' : 'CONFIGURABLE',
          heroCover: discover?.cover,
          tracks: discover?.tracks || [],
          loading: isLoadingDiscover
        }
      case 'library':
        return {
          mode: 'library',
          title: 'Todas las Canciones',
          subtitle: `${localTracks.length} pistas locales reproducibles en 0 ms`,
          stamp: 'BIBLIOTECA LOCAL',
          stampRight: '0 MS',
          heroCover: localTracks[0]?.cover,
          tracks: localTracks,
          loading: false
        }
      case 'folder':
        return {
          mode: 'folder',
          title: selectedFolder?.name || 'Carpeta',
          subtitle: selectedFolder?.path || '',
          stamp: 'CARPETA LOCAL',
          stampRight: `${folderTracks.length} PISTAS`,
          heroCover: selectedFolder?.sample_cover || folderTracks[0]?.cover,
          tracks: folderTracks,
          loading: false
        }
      case 'favorites':
        return {
          mode: 'favorites',
          title: 'Favoritos',
          subtitle: `${favorites.length} canciones guardadas`,
          stamp: 'COLECCIÓN',
          stampRight: 'FAVORITOS',
          heroCover: favorites[0]?.cover,
          tracks: favorites,
          loading: false
        }
      case 'top':
        return {
          mode: 'top',
          title: 'Top Escuchadas',
          subtitle: 'Tus canciones más reproducidas en SolarHaze',
          stamp: 'ESTADÍSTICAS',
          stampRight: 'TOP',
          heroCover: topTracks[0]?.cover,
          tracks: topTracks,
          loading: false
        }
      case 'history':
        return {
          mode: 'history',
          title: 'Historial',
          subtitle: 'Últimas pistas reproducidas',
          stamp: 'RECIENTE',
          stampRight: 'HISTORIAL',
          heroCover: historyTracks[0]?.cover,
          tracks: historyTracks,
          loading: false
        }
      case 'downloads':
        return {
          mode: 'downloads',
          title: 'Descargas',
          subtitle: 'SolarHaze Offline · Carga instantánea 0 ms',
          stamp: 'OFFLINE',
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
        return { mode: 'discover', title: 'Descubrimiento Semanal', tracks: [] }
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
    isSearching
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
          onRefreshApp={handleRefreshApp}
          isRefreshing={isRefreshingApp}
          updateInfo={updateInfo}
          updateProgress={updateProgress}
          isUpdatingApp={isUpdatingApp}
          onTriggerUpdate={handleInstallUpdate}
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
              <div className="sh-animate-view flex flex-col gap-5 max-w-2xl">
                <div>
                  <span className="sh-stamp">MOTOR NATIVO RUST</span>
                  <h1 className="text-[28px] font-black tracking-[-0.03em] text-white mt-1.5">
                    Ajustes y Rendimiento
                  </h1>
                  <p className="text-[12.5px] text-white/70 mt-0.5">
                    Telemetría en vivo de SolarHaze (Tokio + Axum + SQLite WAL + Innertube directo).
                  </p>
                </div>

                <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">Proxy Axum</p>
                    <p className="text-[15px] font-mono font-extrabold text-emerald-300 mt-1">
                      :{metrics?.proxy_port || '—'}
                    </p>
                  </div>
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">Streams RAM (0ms)</p>
                    <p className="text-[15px] font-mono font-extrabold text-[#7DD3FC] mt-1">
                      {metrics?.cached_streams ?? 0}
                    </p>
                  </div>
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">IDs en SQLite</p>
                    <p className="text-[15px] font-mono font-extrabold text-white mt-1">
                      {metrics?.cached_video_ids ?? 0}
                    </p>
                  </div>
                  <div className="p-3.5 rounded-[16px] bg-black/22 border border-white/18">
                    <p className="text-[10px] uppercase tracking-wider text-white/60">Local / Offline</p>
                    <p className="text-[15px] font-mono font-extrabold text-white mt-1">
                      {metrics?.local_tracks ?? 0} / {metrics?.downloaded_tracks ?? 0}
                    </p>
                  </div>
                </div>

                {/* Actualizaciones del programa (Windows + Linux Mint XFCE vía GitHub Releases) */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-col gap-3">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <p className="text-[14px] font-extrabold text-white">Actualizaciones de SolarHaze</p>
                        <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-mono font-bold bg-white/12 border border-white/20 text-white/90">
                          v{userPrefs?.app_version || updateInfo?.current_version || '1.1.0'}
                        </span>
                        <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-bold uppercase tracking-wider bg-sky-400/18 border border-sky-300/30 text-sky-200">
                          {userPrefs?.platform || updateInfo?.platform || 'desktop'}
                        </span>
                        {updateInfo?.update_available && (
                          <span className="px-2.5 py-0.5 rounded-full text-[10.5px] font-bold bg-emerald-500/25 border border-emerald-400/45 text-emerald-200">
                            v{updateInfo.latest_version} disponible
                          </span>
                        )}
                      </div>
                      <p className="text-[11.5px] text-white/65 mt-1">
                        {updateInfo?.update_available
                          ? `Hay una actualización lista (${updateInfo.asset_name || 'GitHub Releases'}). Al instalar, SolarHaze se actualizará y reiniciará automáticamente.`
                          : 'Sincronizado con GitHub Releases para Windows y Linux (AppImage / .deb).'}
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
                        <span>{isCheckingUpdate ? 'Buscando...' : 'Buscar'}</span>
                      </button>
                      {updateInfo?.update_available && updateInfo?.can_auto_install && (
                        <button
                          type="button"
                          disabled={isUpdatingApp}
                          onClick={handleInstallUpdate}
                          className="px-4 py-1.5 rounded-full text-[12px] font-extrabold text-white border border-emerald-300/60 bg-emerald-500/35 hover:bg-emerald-500/50 cursor-pointer inline-flex items-center gap-1.5 disabled:opacity-60"
                        >
                          <DownloadIcon size={13} spinning={isUpdatingApp} />
                          <span>{isUpdatingApp ? 'Actualizando...' : `Instalar v${updateInfo.latest_version}`}</span>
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
                    <span>Repositorio oficial: Mau-Mountain/SolarHaze</span>
                    <button
                      type="button"
                      onClick={() =>
                        solarApi.openExternalUrl(
                          updateInfo?.release_url || 'https://github.com/Mau-Mountain/SolarHaze/releases'
                        )
                      }
                      className="text-[#7DD3FC] hover:text-white bg-transparent border-none cursor-pointer font-semibold p-0"
                    >
                      Ver versiones en GitHub
                    </button>
                  </div>
                </div>

                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex items-center justify-between gap-4">
                  <div>
                    <p className="text-[13.5px] font-bold text-white">Efecto Liquid Glass</p>
                    <p className="text-[11.5px] text-white/65">
                      Desactiva la refracción SVG avanzada si prefieres modo de ahorro GPU.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={handleToggleLite}
                    className={`px-4 py-1.5 rounded-full text-[12px] font-bold cursor-pointer border-none ${
                      liteMode ? 'bg-white/20 text-white' : 'sh-nav-active'
                    }`}
                  >
                    {liteMode ? 'Modo Ligero' : 'Liquid Ultra'}
                  </button>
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

                {/* Playlist pública de Spotify configurable y persistida localmente */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-col gap-2.5">
                  <div>
                    <p className="text-[13.5px] font-bold text-white">Playlist de Spotify (Descubrimiento / Personalizada)</p>
                    <p className="text-[11.5px] text-white/65 mt-0.5">
                      Pega cualquier enlace público de Spotify (por ejemplo tu Descubrimiento Semanal). Se guarda de forma privada solo en tu equipo.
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
                      <span>Guardar</span>
                    </button>
                    {customPlaylistUrl.trim() && (
                      <button
                        type="button"
                        disabled={isSavingPrefs}
                        onClick={() => handleSaveUserPreferences({ playlistUrl: '' })}
                        className="px-3.5 py-2 rounded-full text-[12px] font-bold bg-white/12 hover:bg-rose-500/35 text-white border border-white/18 cursor-pointer"
                      >
                        Quitar
                      </button>
                    )}
                  </form>
                </div>

                {/* Preferencias regionales e idioma de letras */}
                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 grid grid-cols-1 sm:grid-cols-2 gap-3.5">
                  <div className="flex flex-col gap-1.5">
                    <label htmlFor="sh-region-select" className="text-[12.5px] font-bold text-white">
                      Región de búsqueda (YouTube Music)
                    </label>
                    <select
                      id="sh-region-select"
                      value={youtubeRegion}
                      disabled={isSavingPrefs}
                      onChange={(e) => handleSaveUserPreferences({ region: e.target.value })}
                      className="px-3.5 py-2 rounded-full text-[12px] bg-[#161a24] border border-white/25 text-white cursor-pointer"
                    >
                      {YOUTUBE_REGIONS.map((r) => (
                        <option key={r.code} value={r.code} className="bg-[#161a24] text-white">
                          {r.label}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="flex flex-col gap-1.5">
                    <label htmlFor="sh-lang-select" className="text-[12.5px] font-bold text-white">
                      Idioma de traducción de letras
                    </label>
                    <select
                      id="sh-lang-select"
                      value={lyricsLang}
                      disabled={isSavingPrefs}
                      onChange={(e) => handleSaveUserPreferences({ lang: e.target.value })}
                      className="px-3.5 py-2 rounded-full text-[12px] bg-[#161a24] border border-white/25 text-white cursor-pointer"
                    >
                      {LYRICS_LANGUAGES.map((l) => (
                        <option key={l.code} value={l.code} className="bg-[#161a24] text-white">
                          {l.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex items-center justify-between gap-4">
                  <div>
                    <p className="text-[13.5px] font-bold text-white">Carpetas de Música Local</p>
                    <p className="text-[11.5px] text-white/65">
                      {folders.length} carpeta(s) indexada(s) · {favorites.length} favoritos guardados.
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    {userPrefs?.has_aura_db && (
                      <button type="button" onClick={handleImportAuraFavs} className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold">
                        <HeartIcon active size={13} />
                        <span>Sincronizar Me Gusta</span>
                      </button>
                    )}
                    <button type="button" onClick={handleRescanFolders} className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold">
                      <RefreshIcon size={13} />
                      <span>Re-escanear</span>
                    </button>
                    <button type="button" onClick={handleAddFolder} className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold">
                      <PlusIcon size={13} />
                      <span>Añadir</span>
                    </button>
                  </div>
                </div>

                <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex items-center justify-between gap-4">
                  <div>
                    <p className="text-[13.5px] font-bold text-white">Caché de Coincidencias Spotify → YouTube Music</p>
                    <p className="text-[11.5px] text-white/65">
                      {metrics?.cached_video_ids ?? 0} coincidencias guardadas. Limpia el caché automático para forzar nuevas búsquedas oficiales (conserva tus elecciones manuales).
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={handleClearResolvedCache}
                    className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold shrink-0"
                  >
                    <RefreshIcon size={13} />
                    <span>Limpiar caché</span>
                  </button>
                </div>

                {/* Registro interno de errores y diagnóstico */}
                <div className="p-4 rounded-[18px] bg-black/24 border border-white/18 flex flex-col gap-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <p className="text-[13.5px] font-bold text-white">Registro Interno de Errores y Diagnóstico</p>
                      <p className="text-[11px] text-white/55 font-mono truncate max-w-[420px]">
                        {logFilePath || 'SolarHaze/solarhaze-diagnostics.log'}
                      </p>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => setOnlyErrorsLog((v) => !v)}
                        className={`px-3 py-1 rounded-full text-[11px] font-bold cursor-pointer border-none ${
                          onlyErrorsLog ? 'sh-nav-active' : 'bg-white/14 text-white hover:bg-white/22'
                        }`}
                      >
                        {onlyErrorsLog ? 'Solo errores' : 'Todos'}
                      </button>
                      <button
                        type="button"
                        onClick={refreshMetrics}
                        title="Actualizar registro"
                        className="w-7 h-7 rounded-full bg-white/14 hover:bg-white/24 text-white flex items-center justify-center border-none cursor-pointer"
                      >
                        <RefreshIcon size={12} />
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          const txt = errorLogs
                            .map((e) => `[${e.timestamp}] [${e.level}] [${e.module}] ${e.message}${e.details ? ' | ' + e.details : ''}`)
                            .join('\n')
                          navigator.clipboard?.writeText(txt)
                          showToast('Registro copiado al portapapeles')
                        }}
                        className="px-3 py-1 rounded-full bg-white/14 hover:bg-white/24 text-[11px] font-bold text-white border-none cursor-pointer"
                      >
                        Copiar
                      </button>
                      <button
                        type="button"
                        onClick={async () => {
                          await solarApi.clearErrorLogs()
                          setErrorLogs([])
                          showToast('Registro limpiado')
                        }}
                        className="px-3 py-1 rounded-full bg-white/14 hover:bg-rose-500/45 text-[11px] font-bold text-white border-none cursor-pointer"
                      >
                        Limpiar
                      </button>
                    </div>
                  </div>

                  <div className="max-h-[210px] overflow-y-auto flex flex-col gap-1.5 font-mono text-[11px] pr-1">
                    {errorLogs
                      .filter((e) => !onlyErrorsLog || e.level === 'ERROR' || e.level === 'WARN')
                      .slice(0, 80)
                      .map((e) => (
                        <div
                          key={e.id}
                          className="px-2.5 py-1.5 rounded-[10px] bg-white/[0.06] border border-white/10 flex flex-col gap-0.5"
                        >
                          <div className="flex items-center gap-2">
                            <span className="text-white/45 shrink-0">{e.timestamp}</span>
                            <span
                              className={`px-1.5 py-0.2 rounded text-[9.5px] font-extrabold shrink-0 ${
                                e.level === 'ERROR'
                                  ? 'bg-rose-500/35 text-rose-200'
                                  : e.level === 'WARN'
                                  ? 'bg-amber-400/30 text-amber-200'
                                  : 'bg-sky-400/25 text-sky-200'
                              }`}
                            >
                              {e.level}
                            </span>
                            <span className="text-[#7DD3FC] shrink-0">[{e.module}]</span>
                            <span className="text-white/92 break-all">{e.message}</span>
                          </div>
                          {e.details && (
                            <span className="text-[10.5px] text-rose-200/80 pl-2 break-all">{e.details}</span>
                          )}
                        </div>
                      ))}
                    {errorLogs.length === 0 && (
                      <p className="text-white/50 text-center py-4">Sin eventos registrados.</p>
                    )}
                  </div>
                </div>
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
              />
            )}
            </div>
          </main>

          <NowPlayingPanel
            track={player.currentTrack}
            streamMeta={player.streamMeta}
            isPlaying={player.isPlaying}
            isLoading={player.isLoading}
            lyrics={lyrics}
            translatedLyrics={translatedLyrics}
            translationMode={translationMode}
            currentTime={player.currentTime}
            onArtistClick={handleOpenArtist}
            onOpenFullscreen={() => player.currentTrack && setFullscreenOpen(true)}
            onOpenLyrics={() => player.currentTrack && setFullscreenOpen(true)}
            onSelectSource={handleSelectTrackSource}
            onResetSource={handleResetTrackSource}
          />
        </div>

        {/* Cápsula inferior con Letras + Traducir ES + Teléfono QR + Volumen */}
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

      {/* Letras sincronizadas + Traducción Español y Romaji a pantalla completa */}
      <FullscreenMirage
        open={fullscreenOpen}
        track={player.currentTrack}
        streamMeta={player.streamMeta}
        palette={palette}
        lyrics={lyrics}
        isLoadingLyrics={isLoadingLyrics}
        translatedLyrics={translatedLyrics}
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
      />

      {/* Toast discreto */}
      {(toast || player.errorMsg) && (
        <div className="fixed top-[62px] left-1/2 -translate-x-1/2 z-[160] sh-liquid-capsule px-4 py-1.5 text-[12px] font-bold text-white pointer-events-none">
          {player.errorMsg || toast}
        </div>
      )}
    </div>
  )
}
