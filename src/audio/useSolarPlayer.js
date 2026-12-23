import { useState, useRef, useCallback, useEffect } from 'react'
import { solarApi } from '../api/solarApi'

const PLAY_TIMEOUT_MS = 12000
const STALL_WATCHDOG_MS = 9000

const MEDIA_ERROR_LABELS = {
  1: 'MEDIA_ERR_ABORTED',
  2: 'MEDIA_ERR_NETWORK',
  3: 'MEDIA_ERR_DECODE',
  4: 'MEDIA_ERR_SRC_NOT_SUPPORTED'
}

export function probeAudioCapabilities() {
  if (typeof document === 'undefined') {
    return {
      engine: 'unknown',
      isLinuxWebKit: false,
      opusWebm: '',
      opusOgg: '',
      aacMp4: '',
      mp3: '',
      wav: '',
      preferredCodec: 'opus'
    }
  }
  const a = document.createElement('audio')
  const safeCan = (mime) => {
    try {
      return a.canPlayType(mime) || ''
    } catch {
      return ''
    }
  }
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent || '' : ''
  const isLinux = /linux/i.test(ua) && !/android/i.test(ua)
  const isWebKitGtk = isLinux && /applewebkit/i.test(ua) && !/chrome|chromium|edg/i.test(ua)
  const opusWebm = safeCan('audio/webm; codecs="opus"') || safeCan('audio/webm')
  const opusOgg = safeCan('audio/ogg; codecs="opus"')
  const aacMp4 = safeCan('audio/mp4; codecs="mp4a.40.2"') || safeCan('audio/mp4')
  const mp3 = safeCan('audio/mpeg')
  const wav = safeCan('audio/wav')

  // En Linux / WebKitGTK (Linux Mint XFCE), Opus/WebM es libre y soportado nativamente por gstreamer-plugins-base/good,
  // mientras AAC/MP4 requiere gstreamer1.0-libav y suele lanzar NotSupportedError ("La operación no es soportada").
  let preferredCodec = 'aac'
  if (isLinux || isWebKitGtk) {
    preferredCodec = opusWebm ? 'opus' : aacMp4 ? 'aac' : 'opus'
  } else if (!aacMp4 && opusWebm) {
    preferredCodec = 'opus'
  }

  return {
    engine: isWebKitGtk ? 'WebKitGTK (Linux)' : /edg/i.test(ua) ? 'WebView2 / Edge' : /chrome/i.test(ua) ? 'Chromium' : 'WebView',
    isLinuxWebKit: isLinux || isWebKitGtk,
    opusWebm,
    opusOgg,
    aacMp4,
    mp3,
    wav,
    preferredCodec
  }
}

function isFormatOrSupportError(err, audio) {
  const name = err?.name || ''
  const msg = String(err?.message || err || '').toLowerCase()
  const code = audio?.error?.code || 0
  return (
    name === 'NotSupportedError' ||
    code === 4 ||
    code === 3 ||
    msg.includes('not supported') ||
    msg.includes('no es soportada') ||
    msg.includes('no supported source') ||
    msg.includes('decode')
  )
}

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
  const capsRef = useRef(probeAudioCapabilities())
  const preferredCodecRef = useRef(capsRef.current.preferredCodec)
  const preferCompatRef = useRef(false)
  const activeCodecRef = useRef(null)
  const pendingSeekCleanupRef = useRef(null)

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
  const inFlightPlayRef = useRef({ key: null, at: 0 })
  const playReqSeqRef = useRef(0)
  const activePerfRef = useRef(null)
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
    setTimeout(() => setErrorMsg((cur) => (cur === msg ? null : cur)), 4600)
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
      const cleanup = () => {
        clearTimeout(timer)
        audio.removeEventListener('playing', onReady)
        audio.removeEventListener('canplay', onReady)
        audio.removeEventListener('error', onMediaErr)
      }
      const onReady = () => {
        if (!settled && audio.readyState >= 3 && !audio.paused) {
          settled = true
          cleanup()
          resolve()
        }
      }
      const onMediaErr = () => {
        if (!settled) {
          settled = true
          cleanup()
          const code = audio.error?.code || 0
          const label = MEDIA_ERROR_LABELS[code] || 'MEDIA_ERR_UNKNOWN'
          const e = new Error(audio.error?.message || `Audio error (${label})`)
          e.name = code === 4 ? 'NotSupportedError' : 'MediaError'
          e.mediaErrorCode = code
          reject(e)
        }
      }
      const timer = setTimeout(() => {
        if (settled) return
        settled = true
        cleanup()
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
      audio.addEventListener('error', onMediaErr)

      const playPromise = audio.play()
      if (playPromise && typeof playPromise.then === 'function') {
        playPromise.then(
          () => {
            if (!settled) {
              settled = true
              cleanup()
              resolve()
            }
          },
          (err) => {
            if (!settled) {
              settled = true
              cleanup()
              reject(err)
            }
          }
        )
      }
    })
  }, [])

  const playTrackRef = useRef(null)

  const playTrack = useCallback(
    async (track, trackList = [], startIndex = 0, { forceFresh = false, resetRetries = false, startTime = 0, autoPlay = true } = {}) => {
      if (!track) return
      // SH-03: deduplicar doble clic o solicitudes simultáneas en vuelo para la MISMA pista (sin bloquear nunca una pista distinta ni reintento explícito)
      const dedupKey = track.video_id || track.id || `${track.artist}::${track.title}`
      const nowPerf = typeof performance !== 'undefined' ? performance.now() : Date.now()
      if (
        !forceFresh &&
        inFlightPlayRef.current.key === dedupKey &&
        nowPerf - inFlightPlayRef.current.at < 1400
      ) {
        return
      }
      inFlightPlayRef.current = { key: dedupKey, at: nowPerf }

      clearStallTimer()
      if (pendingSeekCleanupRef.current) {
        pendingSeekCleanupRef.current()
        pendingSeekCleanupRef.current = null
      }
      if (upcomingTimerRef.current) {
        clearTimeout(upcomingTimerRef.current)
        upcomingTimerRef.current = null
      }

      const audio = audioRef.current
      const token = Symbol('solar-play')
      const reqId = `req-${++playReqSeqRef.current}`
      requestTokenRef.current = token
      retryCountRef.current = forceFresh && !resetRetries ? retryCountRef.current + 1 : 0

      // Instrumentación de tiempos reales click -> resolve -> loadedmetadata -> playing -> first timeupdate (estándar QA §3)
      activePerfRef.current = {
        reqId,
        token,
        trackId: track.id,
        title: track.title,
        isOnline: Boolean(track.is_online),
        isDownload: Boolean(track.is_download),
        clickAt: nowPerf,
        resolveMs: null,
        loadedMetadataMs: null,
        playingMs: null,
        firstTimeupdateMs: null,
        waitingCount: 0,
        method: null,
        codec: null,
        recorded: false
      }

      isResettingRef.current = true
      setIsLoading(true)
      setIsPlaying(false)
      setStreamMeta(null)
      setCurrentTime(0)
      setDuration(track.duration_seconds || 0)
      setCurrentTrack(track)
      lastProgressRef.current = { time: 0, at: Date.now() }

      // Pausar limpiamente sin disparar audio.load() sobre src vacío (en WebKitGTK eso deja estado MEDIA_ERR_SRC_NOT_SUPPORTED)
      audio.pause()
      audio.removeAttribute('src')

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

      let resolvedRes = null
      const attemptedCodecs = []

      try {
        const res = await solarApi.resolveTrackStream(track, forceFresh, preferredCodecRef.current)
        if (requestTokenRef.current !== token) return
        if (!res?.audio_url) {
          throw new Error('No se obtuvo URL reproducible')
        }
        resolvedRes = res
        if (activePerfRef.current?.token === token) {
          activePerfRef.current.resolveMs = Math.round(
            (typeof performance !== 'undefined' ? performance.now() : Date.now()) - activePerfRef.current.clickAt
          )
          activePerfRef.current.method = res.method
        }

        // SH-05: sincronizar portada oficial y duración canónica si la pista online se resolvió desde descarga offline
        if (res.resolved_cover || (Number.isFinite(res.resolved_duration) && res.resolved_duration > 0.5)) {
          setCurrentTrack((prev) => {
            if (!prev || prev.id !== track.id) return prev
            return {
              ...prev,
              cover: res.resolved_cover || prev.cover,
              duration_seconds:
                Number.isFinite(res.resolved_duration) && res.resolved_duration > 0.5
                  ? res.resolved_duration
                  : prev.duration_seconds
            }
          })
          if (Number.isFinite(res.resolved_duration) && res.resolved_duration > 0.5) {
            setDuration(res.resolved_duration)
          }
        }

        // Cascada multi-codec automática (0 ms): primario -> codec alternativo (Opus<->AAC) -> WAV compatibilidad ffmpeg
        const candidates = [
          {
            url: res.audio_url,
            codec: res.codec || preferredCodecRef.current || 'auto',
            mime: res.mime_type || 'audio/auto'
          }
        ]
        if (res.fallback_audio_url && res.fallback_audio_url !== res.audio_url) {
          candidates.push({
            url: res.fallback_audio_url,
            codec: res.fallback_codec || 'fallback',
            mime: res.fallback_mime_type || 'audio/auto'
          })
        }
        if (res.compat_audio_url) {
          const compatCand = {
            url: res.compat_audio_url,
            codec: 'wav-compat',
            mime: 'audio/wav'
          }
          if (preferCompatRef.current) {
            candidates.unshift(compatCand)
          } else {
            candidates.push(compatCand)
          }
        }

        let lastErr = null
        let chosenCand = null
        const failedNativeCodecs = new Set()

        for (let i = 0; i < candidates.length; i++) {
          if (requestTokenRef.current !== token) return
          const cand = candidates[i]
          attemptedCodecs.push(`${cand.codec}(${cand.mime})`)
          activeCodecRef.current = cand.codec

          if (pendingSeekCleanupRef.current) {
            pendingSeekCleanupRef.current()
            pendingSeekCleanupRef.current = null
          }

          isResettingRef.current = false
          isHandlingPlayRef.current = true
          audio.preload = 'auto'
          audio.src = cand.url
          // Llamar audio.load() explícitamente tras asignar src limpia cualquier pipeline GStreamer previo en WebKitGTK
          try {
            audio.load()
          } catch {
            // Ignorar
          }

          if (startTime > 0.5 && cand.codec !== 'wav-compat') {
            const onSeekReady = () => {
              audio.removeEventListener('loadedmetadata', onSeekReady)
              pendingSeekCleanupRef.current = null
              if (Number.isFinite(audio.duration) && startTime < audio.duration - 1) {
                audio.currentTime = startTime
                setCurrentTime(startTime)
              }
            }
            audio.addEventListener('loadedmetadata', onSeekReady)
            pendingSeekCleanupRef.current = () => {
              audio.removeEventListener('loadedmetadata', onSeekReady)
            }
          }

          try {
            if (autoPlay) {
              await playWithTimeout(token)
            }
            chosenCand = cand
            lastErr = null
            break
          } catch (playErr) {
            lastErr = playErr
            if (pendingSeekCleanupRef.current) {
              pendingSeekCleanupRef.current()
              pendingSeekCleanupRef.current = null
            }
            if (requestTokenRef.current !== token) return
            if (playErr?.name === 'AbortError') throw playErr

            if (cand.codec === 'opus' || cand.codec === 'aac') {
              failedNativeCodecs.add(cand.codec)
            }

            const hasNext = i + 1 < candidates.length
            if (hasNext && isFormatOrSupportError(playErr, audio)) {
              const nextCand = candidates[i + 1]
              solarApi.logFrontendEvent(
                'WARN',
                'player',
                `Codec ${cand.codec} no soportado en "${track.title}", cambiando a ${nextCand.codec}`,
                `err=${playErr?.name || 'Error'}: ${playErr?.message || String(playErr)} | mediaCode=${audio.error?.code || 0} | engine=${capsRef.current.engine}`
              )
              audio.pause()
              continue
            }
            throw playErr
          }
        }

        if (lastErr) throw lastErr
        if (requestTokenRef.current !== token) return

        // Recordar el codec que funcionó en esta máquina para futuras canciones (0 reintentos)
        if (chosenCand) {
          activeCodecRef.current = chosenCand.codec
          if (chosenCand.codec === 'opus' || chosenCand.codec === 'aac') {
            preferredCodecRef.current = chosenCand.codec
            preferCompatRef.current = false
          } else if (
            chosenCand.codec === 'wav-compat' &&
            failedNativeCodecs.has('opus') &&
            failedNativeCodecs.has('aac')
          ) {
            preferCompatRef.current = true
          }
        }

        setStreamMeta((prev) => ({
          ...res,
          codec: chosenCand?.codec || res.codec,
          mime_type: chosenCand?.mime || res.mime_type,
          request_id: reqId,
          start_ms:
            activePerfRef.current?.token === token && activePerfRef.current.playingMs != null
              ? activePerfRef.current.playingMs
              : prev?.request_id === reqId
              ? prev.start_ms
              : null
        }))
        if (activePerfRef.current?.token === token) {
          activePerfRef.current.codec = chosenCand?.codec || res.codec
        }
        if (inFlightPlayRef.current.key === dedupKey) {
          inFlightPlayRef.current = { key: null, at: 0 }
        }

        isHandlingPlayRef.current = false
        setIsLoading(autoPlay && audio.readyState < 3)
        if (autoPlay && audio.readyState >= 3) setIsPlaying(true)

        solarApi.recordPlay({
          ...track,
          video_id: res.video_id || track.video_id || null
        })?.catch(() => {})
        prefetchUpcoming(activeList, activeIdx)
      } catch (err) {
        if (inFlightPlayRef.current.key === dedupKey) {
          inFlightPlayRef.current = { key: null, at: 0 }
        }
        isResettingRef.current = false
        isHandlingPlayRef.current = false
        if (requestTokenRef.current !== token) return
        if (err?.name === 'AbortError') {
          setIsLoading(false)
          return
        }

        const isNotSupported = isFormatOrSupportError(err, audio)
        const wasCachedOrLocal = Boolean(
          resolvedRes?.is_local ||
          String(resolvedRes?.method || '').startsWith('ram-cache')
        )
        // Reintentar 1 vez con stream fresco si falló red/timeout, O si NotSupportedError vino de caché (RAM expirada 403 o .m4a offline)
        const canRetryFresh =
          track.is_online &&
          retryCountRef.current < 1 &&
          (!isNotSupported || (!forceFresh && wasCachedOrLocal))
        if (canRetryFresh) {
          solarApi.logFrontendEvent(
            'WARN',
            'player',
            `Reintentando stream fresco para "${track.title}"`,
            `prevMethod=${resolvedRes?.method || 'unknown'} | err=${err?.name || 'Error'}: ${err?.message || String(err)}`
          )
          playTrackRef.current?.(track, activeList, activeIdx, { forceFresh: true })
          return
        }

        // Limpiar src roto antes de salir para evitar que un evento 'error' asíncrono posterior dispare un reintento fantasma
        isResettingRef.current = true
        audio.pause()
        audio.removeAttribute('src')
        setTimeout(() => {
          if (requestTokenRef.current === token) isResettingRef.current = false
        }, 50)

        setIsLoading(false)
        setIsPlaying(false)
        const caps = capsRef.current
        const mCode = audio.error?.code || err?.mediaErrorCode || 0
        const mLabel = MEDIA_ERROR_LABELS[mCode] || 'NONE'
        const errDetail = [
          `error=${err?.name || 'Error'}: ${err?.message || String(err)}`,
          `mediaError=${mCode} (${mLabel})${audio.error?.message ? ` "${audio.error.message}"` : ''}`,
          `readyState=${audio.readyState} networkState=${audio.networkState}`,
          `attempted=${attemptedCodecs.join(' -> ') || 'none'}`,
          `videoId=${resolvedRes?.video_id || track.video_id || 'none'} method=${resolvedRes?.method || 'unknown'}`,
          `canPlay[opus=${caps.opusWebm || 'no'}, aac=${caps.aacMp4 || 'no'}, mp3=${caps.mp3 || 'no'}, wav=${caps.wav || 'no'}]`,
          `engine=${caps.engine}`
        ].join(' | ')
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
    if (Number.isFinite(timeSec) && timeSec >= 0) {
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
      const curT = audio.currentTime
      setCurrentTime(curT)
      if (curT > 0 && curT !== lastProgressRef.current.time) {
        lastProgressRef.current = { time: curT, at: Date.now() }
        clearStallTimer()
        setIsLoading(false)
        if (!audio.paused) setIsPlaying(true)
        const perf = activePerfRef.current
        if (perf && perf.token === requestTokenRef.current && perf.firstTimeupdateMs == null && !audio.paused) {
          const nowP = typeof performance !== 'undefined' ? performance.now() : Date.now()
          perf.firstTimeupdateMs = Math.round(nowP - perf.clickAt)
          if (perf.playingMs == null) {
            perf.playingMs = perf.firstTimeupdateMs
            setStreamMeta((prev) => (prev ? { ...prev, start_ms: perf.playingMs } : prev))
          }
          if (!perf.recorded && typeof window !== 'undefined') {
            perf.recorded = true
            const list = (window.__solarPerfSamples = window.__solarPerfSamples || [])
            list.push({
              reqId: perf.reqId,
              trackId: perf.trackId,
              title: perf.title,
              method: perf.method,
              codec: perf.codec,
              resolveMs: perf.resolveMs,
              loadedMetadataMs: perf.loadedMetadataMs,
              playingMs: perf.playingMs,
              firstTimeupdateMs: perf.firstTimeupdateMs,
              waitingCount: perf.waitingCount
            })
            if (list.length > 200) list.shift()
          }
        }
      }
    }
    const onMeta = () => {
      const perf = activePerfRef.current
      if (perf && perf.token === requestTokenRef.current && perf.loadedMetadataMs == null) {
        const nowP = typeof performance !== 'undefined' ? performance.now() : Date.now()
        perf.loadedMetadataMs = Math.round(nowP - perf.clickAt)
      }
      const d = audio.duration
      if (!Number.isFinite(d) || d <= 0) return
      // En modo wav-compat (pipe:1), la cabecera RIFF sin longitud puede reportar ~24347s; conservar duración real de pista
      const trackDur = currentTrackRef.current?.duration_seconds || 0
      if (activeCodecRef.current === 'wav-compat' && trackDur > 0 && d > Math.max(trackDur * 2.5, 3600)) {
        setDuration(trackDur)
        return
      }
      setDuration(d)
    }
    const onPlaying = () => {
      clearStallTimer()
      setIsLoading(false)
      setIsPlaying(true)
      const perf = activePerfRef.current
      if (perf && perf.token === requestTokenRef.current && perf.playingMs == null) {
        const nowP = typeof performance !== 'undefined' ? performance.now() : Date.now()
        perf.playingMs = Math.round(nowP - perf.clickAt)
        setStreamMeta((prev) => (prev ? { ...prev, start_ms: perf.playingMs } : prev))
      }
    }
    const onCanPlay = () => {
      clearStallTimer()
      setIsLoading(false)
    }
    const onWaiting = () => {
      const perf = activePerfRef.current
      if (perf && perf.token === requestTokenRef.current) {
        perf.waitingCount += 1
      }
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
      const mCode = audio.error?.code || 0
      const mLabel = MEDIA_ERROR_LABELS[mCode] || 'NONE'
      if (cur && (mCode === 2 || mCode === 3 || mCode === 4)) {
        preferredCodecRef.current = preferredCodecRef.current === 'opus' ? 'aac' : 'opus'
      }
      if (cur?.is_online && retryCountRef.current < 2) {
        solarApi.logFrontendEvent(
          'WARN',
          'player',
          `Error de reproducción durante "${cur.title}", reintentando stream fresco`,
          `mediaError=${mCode} (${mLabel}) | codec=${activeCodecRef.current || 'unknown'} | nextCodec=${preferredCodecRef.current}`
        )
        playTrackRef.current?.(cur, queueRef.current, queueIndexRef.current, { forceFresh: true })
      } else {
        setIsLoading(false)
        setIsPlaying(false)
        if (cur) {
          solarApi.logFrontendEvent(
            'ERROR',
            'player',
            `Fallo reproducción "${cur.title}" - ${cur.artist}`,
            `mediaError=${mCode} (${mLabel})${audio.error?.message ? ` "${audio.error.message}"` : ''} | codec=${activeCodecRef.current || 'unknown'} | engine=${capsRef.current.engine}`
          )
          showError(t ? t('player_err_play', { title: cur.title }) : `Could not play "${cur.title}"`)
        }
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
  }, [clearStallTimer, handleNext, showError, t])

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
        // Ignorar si WebView rechaza alguna URL de carátula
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
