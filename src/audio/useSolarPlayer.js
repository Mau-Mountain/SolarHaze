import { useState, useRef, useCallback, useEffect } from 'react'
import { solarApi } from '../api/solarApi'

const PLAY_TIMEOUT_MS = 12000
const STALL_WATCHDOG_MS = 9000

function shuffleList(arr) {
  const copy = [...arr]
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1))
    ;[copy[i], copy[j]] = [copy[j], copy[i]]
  }
  return copy
}

export default function useSolarPlayer(t = null) {
  const audioRef = useRef(new Audio())
  const [currentTrack, setCurrentTrack] = useState(null)
  const [streamMeta, setStreamMeta] = useState(null)
  const [isPlaying, setIsPlaying] = useState(false)
  const [isLoading, setIsLoading] = useState(false)
  const [currentTime, setCurrentTime] = useState(0)
  const [duration, setDuration] = useState(0)
  const [volume, setVolume] = useState(() => {
    const v = localStorage.getItem('solarhaze-volume')
    return v !== null ? parseFloat(v) : 0.45
  })
  const [shuffle, setShuffle] = useState(false)
  const [repeatMode, setRepeatMode] = useState('off')
  const [queue, setQueue] = useState([])
  const [queueIndex, setQueueIndex] = useState(-1)
  const [seekVersion, setSeekVersion] = useState(0)
  const [errorMsg, setErrorMsg] = useState(null)

  const queueRef = useRef(queue)
  const queueIndexRef = useRef(queueIndex)
  const repeatRef = useRef(repeatMode)
  const currentTrackRef = useRef(currentTrack)
  const requestTokenRef = useRef(null)
  const retryCountRef = useRef(0)
  const isResettingRef = useRef(false)
  const isHandlingPlayRef = useRef(false)
  const stallTimerRef = useRef(null)
  const lastProgressRef = useRef({ time: 0, at: 0 })
  const hoverTimerRef = useRef(null)
  const upcomingTimerRef = useRef(null)
  const lastHoverPrefetchRef = useRef(0)
  const prewarmedIdsRef = useRef(new Set())

  useEffect(() => { queueRef.current = queue }, [queue])
  useEffect(() => { queueIndexRef.current = queueIndex }, [queueIndex])
  useEffect(() => { repeatRef.current = repeatMode }, [repeatMode])
  useEffect(() => { currentTrackRef.current = currentTrack }, [currentTrack])

  useEffect(() => {
    window.__solarAudio = audioRef.current
    audioRef.current.volume = volume * volume
    localStorage.setItem('solarhaze-volume', String(volume))
  }, [volume])

  const clearStallTimer = useCallback(() => {
    if (stallTimerRef.current) {
      clearTimeout(stallTimerRef.current)
      stallTimerRef.current = null
    }
  }, [])

  const showError = useCallback((msg) => {
    setErrorMsg(msg)
    setTimeout(() => setErrorMsg((cur) => (cur === msg ? null : cur)), 4200)
  }, [])

  // Pre-calentamiento inteligente por hover (>320 ms + cooldown 1.5 s) para no saturar visitorData de YouTube
  const prewarmTrack = useCallback((track) => {
    if (!track?.is_online) return
    if (prewarmedIdsRef.current.has(track.id)) return
    if (hoverTimerRef.current) clearTimeout(hoverTimerRef.current)
    hoverTimerRef.current = setTimeout(() => {
      const now = Date.now()
      if (now - lastHoverPrefetchRef.current < 1500) return
      lastHoverPrefetchRef.current = now
      prewarmedIdsRef.current.add(track.id)
      if (prewarmedIdsRef.current.size > 48) {
        prewarmedIdsRef.current.clear()
      }
      solarApi.prefetchTracks([track])?.catch(() => {})
    }, 320)
  }, [])

  const cancelPrewarm = useCallback(() => {
    if (hoverTimerRef.current) {
      clearTimeout(hoverTimerRef.current)
      hoverTimerRef.current = null
    }
  }, [])

  const prefetchUpcoming = useCallback((list, idx) => {
    if (upcomingTimerRef.current) {
      clearTimeout(upcomingTimerRef.current)
      upcomingTimerRef.current = null
    }
    if (!list || list.length === 0) return
    const nextTrack = list[idx + 1]
    if (!nextTrack?.is_online || prewarmedIdsRef.current.has(nextTrack.id)) return
    // Esperar 1.8 s a que la pista actual ya esté sonando para no competir por ancho de banda ni saturar si el usuario salta rápido
    upcomingTimerRef.current = setTimeout(() => {
      upcomingTimerRef.current = null
      prewarmedIdsRef.current.add(nextTrack.id)
      solarApi.prefetchTracks([nextTrack])?.catch(() => {})
    }, 1800)
  }, [])

  const playWithTimeout = useCallback((token) => {
    const audio = audioRef.current
    return new Promise((resolve, reject) => {
      let settled = false
      const onReady = () => {
        if (!settled && audio.readyState >= 3 && !audio.paused) {
          settled = true
          clearTimeout(timer)
          audio.removeEventListener('playing', onReady)
          audio.removeEventListener('canplay', onReady)
          resolve()
        }
      }
      const timer = setTimeout(() => {
        if (settled) return
        settled = true
        audio.removeEventListener('playing', onReady)
        audio.removeEventListener('canplay', onReady)
        if (requestTokenRef.current !== token) {
          const e = new Error('aborted')
          e.name = 'AbortError'
          reject(e)
        } else if (!audio.paused && audio.readyState < 3) {
          const e = new Error('Stream timeout')
          e.name = 'StreamTimeoutError'
          reject(e)
        } else {
          resolve()
        }
      }, PLAY_TIMEOUT_MS)

      audio.addEventListener('playing', onReady)
      audio.addEventListener('canplay', onReady)
      audio.play().then(
        () => {
          if (!settled) {
            settled = true
            clearTimeout(timer)
            audio.removeEventListener('playing', onReady)
            audio.removeEventListener('canplay', onReady)
            resolve()
          }
        },
        (err) => {
          if (!settled) {
            settled = true
            clearTimeout(timer)
            audio.removeEventListener('playing', onReady)
            audio.removeEventListener('canplay', onReady)
            reject(err)
          }
        }
      )
    })
  }, [])

  const playTrackRef = useRef(null)

  const playTrack = useCallback(
    async (track, trackList = [], startIndex = 0, { forceFresh = false, resetRetries = false, startTime = 0, autoPlay = true } = {}) => {
      if (!track) return
      clearStallTimer()
      if (upcomingTimerRef.current) {
        clearTimeout(upcomingTimerRef.current)
        upcomingTimerRef.current = null
      }

      const audio = audioRef.current
      const token = Symbol('solar-play')
      requestTokenRef.current = token
      retryCountRef.current = forceFresh && !resetRetries ? retryCountRef.current + 1 : 0

      isResettingRef.current = true
      setIsLoading(true)
      setIsPlaying(false)
      setStreamMeta(null)
      setCurrentTime(0)
      setDuration(track.duration_seconds || 0)
      setCurrentTrack(track)
      lastProgressRef.current = { time: 0, at: Date.now() }

      audio.pause()
      audio.removeAttribute('src')
      audio.load()

      let activeList = trackList?.length ? trackList : queueRef.current?.length ? queueRef.current : [track]
      let activeIdx = startIndex
      if (shuffle && activeList.length > 1 && !forceFresh) {
        activeList = [track, ...shuffleList(activeList.filter((t) => t.id !== track.id))]
        activeIdx = 0
      } else {
        const found = activeList.findIndex((t) => t.id === track.id)
        if (found !== -1) activeIdx = found
      }
      setQueue(activeList)
      setQueueIndex(activeIdx)

      try {
        const res = await solarApi.resolveTrackStream(track, forceFresh)
        if (requestTokenRef.current !== token) return
        if (!res?.audio_url) {
          throw new Error('No se obtuvo URL reproducible')
        }

        setStreamMeta(res)
        audio.src = res.audio_url
        isResettingRef.current = false
        isHandlingPlayRef.current = true

        if (startTime > 0.5) {
          const onSeekReady = () => {
            audio.removeEventListener('loadedmetadata', onSeekReady)
            if (audio.duration && startTime < audio.duration - 1) {
              audio.currentTime = startTime
              setCurrentTime(startTime)
            }
          }
          audio.addEventListener('loadedmetadata', onSeekReady)
        }

        if (autoPlay) {
          await playWithTimeout(token)
        }
        isHandlingPlayRef.current = false
        if (requestTokenRef.current !== token) return

        setIsLoading(autoPlay && audio.readyState < 3)
        if (autoPlay && audio.readyState >= 3) setIsPlaying(true)

        solarApi.recordPlay({
          ...track,
          video_id: res.video_id || track.video_id || null
        })?.catch(() => {})
        prefetchUpcoming(activeList, activeIdx)
      } catch (err) {
        isResettingRef.current = false
        isHandlingPlayRef.current = false
        if (requestTokenRef.current !== token) return
        if (err?.name === 'AbortError') {
          setIsLoading(false)
          return
        }

        if (track.is_online && retryCountRef.current < 1) {
          playTrackRef.current?.(track, activeList, activeIdx, { forceFresh: true })
          return
        }

        setIsLoading(false)
        setIsPlaying(false)
        const errDetail = err?.message || String(err)
        solarApi.logFrontendEvent('ERROR', 'player', `Fallo reproducción "${track.title}" - ${track.artist}`, errDetail)
        showError(
          t
            ? t('player_err_play', { title: track.title })
            : `Could not play "${track.title}"`
        )
      }
    },
    [clearStallTimer, playWithTimeout, prefetchUpcoming, showError, shuffle, t]
  )

  useEffect(() => {
    playTrackRef.current = playTrack
  }, [playTrack])

  const handleNext = useCallback(() => {
    const q = queueRef.current
    if (!q.length) return
    const idx = queueIndexRef.current
    if (repeatRef.current === 'one' && currentTrackRef.current) {
      audioRef.current.currentTime = 0
      setCurrentTime(0)
      setSeekVersion((v) => v + 1)
      audioRef.current.play().catch(() => {})
      return
    }
    if (idx + 1 < q.length) {
      playTrackRef.current?.(q[idx + 1], q, idx + 1)
    } else if (repeatRef.current === 'all') {
      playTrackRef.current?.(q[0], q, 0)
    } else {
      setIsPlaying(false)
    }
  }, [])

  const handlePrevious = useCallback(() => {
    const audio = audioRef.current
    if (audio.currentTime > 3) {
      audio.currentTime = 0
      setCurrentTime(0)
      setSeekVersion((v) => v + 1)
      return
    }
    const q = queueRef.current
    const idx = queueIndexRef.current
    if (idx > 0 && q[idx - 1]) {
      playTrackRef.current?.(q[idx - 1], q, idx - 1)
    }
  }, [])

  const togglePlayPause = useCallback(() => {
    const audio = audioRef.current
    const cur = currentTrackRef.current
    if (!audio.src) {
      if (cur) playTrackRef.current?.(cur, queueRef.current, queueIndexRef.current)
      return
    }
    if (isLoading && !isPlaying && cur?.is_online && audio.readyState < 3) {
      playTrackRef.current?.(cur, queueRef.current, queueIndexRef.current, { forceFresh: true })
      return
    }
    if (audio.paused) {
      audio.play().catch(() => {
        if (cur?.is_online) {
          playTrackRef.current?.(cur, queueRef.current, queueIndexRef.current, { forceFresh: true })
        }
      })
    } else {
      clearStallTimer()
      audio.pause()
    }
  }, [clearStallTimer, isLoading, isPlaying])

  const pausePlayback = useCallback(() => {
    clearStallTimer()
    audioRef.current.pause()
  }, [clearStallTimer])

  const seek = useCallback((timeSec) => {
    const audio = audioRef.current
    if (!isNaN(timeSec)) {
      audio.currentTime = timeSec
      setCurrentTime(timeSec)
      setSeekVersion((v) => v + 1)
    }
  }, [])

  useEffect(() => {
    const audio = audioRef.current

    const armWatchdog = () => {
      if (stallTimerRef.current || audio.paused || isHandlingPlayRef.current || isResettingRef.current) return
      const cur = currentTrackRef.current
      if (!cur?.is_online) return
      const snap = audio.currentTime
      const tok = requestTokenRef.current
      stallTimerRef.current = setTimeout(() => {
        stallTimerRef.current = null
        if (requestTokenRef.current !== tok || audio.paused) return
        if (audio.currentTime > snap + 0.15) {
          setIsLoading(false)
          return
        }
        if (retryCountRef.current < 2) {
          solarApi.logFrontendEvent('WARN', 'player', `Stall en "${cur.title}", reintentando stream fresco`, `t=${snap.toFixed(1)}s`)
          playTrackRef.current?.(cur, queueRef.current, queueIndexRef.current, { forceFresh: true })
        } else {
          setIsLoading(false)
          setIsPlaying(false)
          audio.pause()
          solarApi.logFrontendEvent('ERROR', 'player', `Stream detenido definitivamente en "${cur.title}"`, `t=${snap.toFixed(1)}s`)
          showError(t ? t('player_err_stall') : 'Stream connection stalled')
        }
      }, STALL_WATCHDOG_MS)
    }

    const onTime = () => {
      const t = audio.currentTime
      setCurrentTime(t)
      if (t > 0 && t !== lastProgressRef.current.time) {
        lastProgressRef.current = { time: t, at: Date.now() }
        clearStallTimer()
        setIsLoading(false)
        if (!audio.paused) setIsPlaying(true)
      }
    }
    const onMeta = () => {
      if (audio.duration && !isNaN(audio.duration)) setDuration(audio.duration)
    }
    const onPlaying = () => {
      clearStallTimer()
      setIsLoading(false)
      setIsPlaying(true)
    }
    const onCanPlay = () => {
      clearStallTimer()
      setIsLoading(false)
    }
    const onWaiting = () => {
      if (!audio.paused && currentTrackRef.current?.is_online) {
        setIsLoading(true)
        armWatchdog()
      }
    }
    const onStalled = () => {
      if (!audio.paused && audio.readyState < 3 && currentTrackRef.current?.is_online) {
        armWatchdog()
      }
    }
    const onPause = () => {
      clearStallTimer()
      setIsPlaying(false)
      if (!isResettingRef.current && !isHandlingPlayRef.current) setIsLoading(false)
    }
    const onEnded = () => {
      clearStallTimer()
      handleNext()
    }
    const onError = () => {
      if (isResettingRef.current || isHandlingPlayRef.current || !audio.src) return
      clearStallTimer()
      const cur = currentTrackRef.current
      if (cur?.is_online && retryCountRef.current < 2) {
        playTrackRef.current?.(cur, queueRef.current, queueIndexRef.current, { forceFresh: true })
      } else {
        setIsLoading(false)
        setIsPlaying(false)
      }
    }

    audio.addEventListener('timeupdate', onTime)
    audio.addEventListener('loadedmetadata', onMeta)
    audio.addEventListener('playing', onPlaying)
    audio.addEventListener('canplay', onCanPlay)
    audio.addEventListener('waiting', onWaiting)
    audio.addEventListener('stalled', onStalled)
    audio.addEventListener('pause', onPause)
    audio.addEventListener('ended', onEnded)
    audio.addEventListener('error', onError)

    return () => {
      clearStallTimer()
      audio.removeEventListener('timeupdate', onTime)
      audio.removeEventListener('loadedmetadata', onMeta)
      audio.removeEventListener('playing', onPlaying)
      audio.removeEventListener('canplay', onCanPlay)
      audio.removeEventListener('waiting', onWaiting)
      audio.removeEventListener('stalled', onStalled)
      audio.removeEventListener('pause', onPause)
      audio.removeEventListener('ended', onEnded)
      audio.removeEventListener('error', onError)
    }
  }, [clearStallTimer, handleNext, showError])

  // Integración nativa Windows SMTC / teclas multimedia físicas (Media Session API)
  useEffect(() => {
    if (typeof navigator === 'undefined' || !('mediaSession' in navigator)) return
    const ms = navigator.mediaSession
    if (currentTrack) {
      try {
        ms.metadata = new MediaMetadata({
          title: currentTrack.title || 'SolarHaze',
          artist: currentTrack.artist || '',
          album: currentTrack.album || 'SolarHaze',
          artwork: currentTrack.cover
            ? [{ src: currentTrack.cover, sizes: '512x512', type: 'image/jpeg' }]
            : []
        })
      } catch {
        // Ignorar si WebView2 rechaza alguna URL de carátula
      }
    }
    ms.playbackState = isPlaying ? 'playing' : currentTrack ? 'paused' : 'none'
  }, [currentTrack, isPlaying])

  useEffect(() => {
    if (typeof navigator === 'undefined' || !('mediaSession' in navigator)) return
    const ms = navigator.mediaSession
    const safeHandler = (action, fn) => {
      try {
        ms.setActionHandler(action, fn)
      } catch {
        // Acción no soportada
      }
    }
    safeHandler('play', () => togglePlayPause())
    safeHandler('pause', () => pausePlayback())
    safeHandler('previoustrack', () => handlePrevious())
    safeHandler('nexttrack', () => handleNext())
    safeHandler('seekto', (details) => {
      if (details && typeof details.seekTime === 'number') seek(details.seekTime)
    })
    return () => {
      safeHandler('play', null)
      safeHandler('pause', null)
      safeHandler('previoustrack', null)
      safeHandler('nexttrack', null)
      safeHandler('seekto', null)
    }
  }, [togglePlayPause, pausePlayback, handlePrevious, handleNext, seek])

  return {
    currentTrack,
    streamMeta,
    isPlaying,
    isLoading,
    currentTime,
    duration,
    volume,
    setVolume,
    shuffle,
    toggleShuffle: () => setShuffle((s) => !s),
    repeatMode,
    cycleRepeat: () =>
      setRepeatMode((m) => (m === 'off' ? 'all' : m === 'all' ? 'one' : 'off')),
    queue,
    queueIndex,
    seekVersion,
    errorMsg,
    playTrack,
    togglePlayPause,
    pausePlayback,
    handleNext,
    handlePrevious,
    seek,
    prewarmTrack,
    cancelPrewarm
  }
}
