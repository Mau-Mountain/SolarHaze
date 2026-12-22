import React, { useEffect, useState } from 'react'
import { solarApi } from '../api/solarApi'
import { MusicNoteIcon, RefreshIcon } from './SolarIcons'
import { useI18n } from '../i18n'

function fmtDur(sec) {
  if (!Number.isFinite(sec) || sec <= 0) return ''
  const total = Math.round(sec)
  const m = Math.floor(total / 60)
  const s = total % 60
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

export default function NowPlayingPanel({
  track,
  streamMeta,
  isPlaying,
  isLoading,
  lyrics,
  isLoadingLyrics = false,
  translatedLyrics,
  translationMode = 'off',
  currentTime,
  onArtistClick,
  onOpenFullscreen,
  onOpenLyrics,
  onSelectSource,
  onResetSource
}) {
  const { t, effectiveLyricsLang } = useI18n()
  const [sourcePickerOpen, setSourcePickerOpen] = useState(false)
  const [sourceCandidates, setSourceCandidates] = useState([])
  const [loadingSources, setLoadingSources] = useState(false)
  const [switchingSourceId, setSwitchingSourceId] = useState(null)

  useEffect(() => {
    setSourcePickerOpen(false)
    setSourceCandidates([])
    setSwitchingSourceId(null)
  }, [track?.id])

  const handleToggleSourcePicker = async () => {
    if (!track?.is_online) return
    const nextOpen = !sourcePickerOpen
    setSourcePickerOpen(nextOpen)
    if (nextOpen && sourceCandidates.length === 0) {
      setLoadingSources(true)
      try {
        const list = await solarApi.searchTrackSources(track)
        setSourceCandidates(Array.isArray(list) ? list : [])
      } catch {
        setSourceCandidates([])
      } finally {
        setLoadingSources(false)
      }
    }
  }

  const handlePickCandidate = async (cand) => {
    if (!track || !cand) return
    const vid = cand.video_id || cand.id
    setSwitchingSourceId(vid)
    try {
      await onSelectSource?.(track, cand)
      setSourcePickerOpen(false)
    } finally {
      setSwitchingSourceId(null)
    }
  }

  const handleResetAuto = async () => {
    if (!track) return
    setSwitchingSourceId('__auto__')
    try {
      await onResetSource?.(track)
      setSourcePickerOpen(false)
      setSourceCandidates([])
    } finally {
      setSwitchingSourceId(null)
    }
  }
  const activeLyricIdx = React.useMemo(() => {
    if (!lyrics?.synced || !lyrics.lines?.length) return -1
    let idx = 0
    for (let i = 0; i < lyrics.lines.length; i++) {
      if (lyrics.lines[i].time <= currentTime + 0.35) idx = i
      else break
    }
    return idx
  }, [lyrics, currentTime])

  const activeLine = activeLyricIdx >= 0 ? lyrics?.lines?.[activeLyricIdx] : null
  const activeTranslated =
    translationMode !== 'off' && activeLyricIdx >= 0
      ? translatedLyrics?.lines?.[activeLyricIdx]
      : translationMode !== 'off'
      ? translatedLyrics?.lines?.find((l) => l.translation)
      : null

  return (
    <aside className="sh-glass-panel w-[240px] shrink-0 overflow-hidden flex flex-col">
      <div className="flex-1 min-h-0 overflow-y-auto p-[14px] flex flex-col gap-[11px]">
      <div className="flex items-center justify-between">
        <span className="text-[10.5px] font-extrabold tracking-[0.1em] uppercase text-white/65">
          {t('np_title')}
        </span>
        {isPlaying && (
          <span className="w-2 h-2 rounded-full bg-emerald-400 shadow-[0_0_8px_#4ade80]" title={t('np_playing')} />
        )}
      </div>

      {!track ? (
        <div className="flex-1 flex flex-col items-center justify-center text-center px-2 gap-3">
          <div
            className="w-full aspect-square rounded-[20px] flex items-center justify-center text-white/65"
            style={{
              background: 'radial-gradient(circle at 50% 42%, rgba(255,255,255,0.22) 0%, rgba(56,189,248,0.18) 50%, rgba(15,23,42,0.5) 100%)',
              border: '1.5px solid rgba(255,255,255,0.34)'
            }}
          >
            <MusicNoteIcon size={38} />
          </div>
          <p className="text-[13px] font-bold text-white/85">{t('np_empty_title')}</p>
          <p className="text-[11.5px] text-white/55 leading-snug">
            {t('np_empty_sub')}
          </p>
        </div>
      ) : (
        <>
          {/* Carátula cuadrada 20px-rounded */}
          <button
            type="button"
            onClick={onOpenFullscreen}
            title={t('np_open_fullscreen')}
            aria-label={t('np_open_fullscreen')}
            className="group relative w-full aspect-square rounded-[20px] overflow-hidden cursor-pointer shrink-0 transition-transform duration-300 hover:scale-[1.015] p-0 bg-transparent text-left"
            style={{
              border: '1.5px solid rgba(255,255,255,0.48)',
              boxShadow: '0 16px 32px rgba(0,0,0,0.42)'
            }}
          >
            {track.cover ? (
              <img
                src={track.cover}
                alt={track.title}
                referrerPolicy="no-referrer"
                className="w-full h-full object-cover"
              />
            ) : (
              <div
                className="w-full h-full flex items-center justify-center text-white"
                style={{
                  background: 'radial-gradient(circle at 50% 42%, #ffffff 0%, #a855f7 24%, #3b82f6 58%, #0f172a 100%)'
                }}
              >
                <MusicNoteIcon size={44} />
              </div>
            )}
            <div className="absolute inset-0 bg-black/35 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
              <span className="px-3 py-1 rounded-full bg-white/25 backdrop-blur-md border border-white/50 text-[11px] font-bold text-white">
                {t('np_fullscreen')}
              </span>
            </div>
          </button>

          {/* Título blanco bold + Artista celeste */}
          <div className="min-w-0">
            <h2
              title={track.title}
              className="text-[17px] font-extrabold text-white leading-snug line-clamp-2"
            >
              {track.title}
            </h2>
            <button
              type="button"
              onClick={() => track.artist && onArtistClick?.({ name: track.artist })}
              title={track.artist}
              aria-label={t('aria_open_artist', { artist: track.artist || '' })}
              className="mt-0.5 text-[12.5px] font-bold text-[#7DD3FC] hover:text-white truncate block max-w-full cursor-pointer bg-transparent border-none text-left transition-colors"
            >
              {track.artist}
            </button>
          </div>

          {/* Tarjeta técnica limpia y compacta: distingue Resolución vs Inicio real */}
          <div className="p-[10px] rounded-[12px] bg-black/34 border border-white/15 text-[11px] leading-[1.55] font-mono text-white/92">
            <div className="truncate">
              <span className="text-white/65">FMT:</span>{' '}
              {streamMeta?.codec
                ? `${streamMeta.codec.toUpperCase()} / ${streamMeta.is_local ? 'OFFLINE' : track.is_online ? 'STREAM' : 'LOCAL'}`
                : track.format || (track.is_online ? 'STREAM' : 'LOCAL AUDIO')}
            </div>
            <div className="truncate">
              <span className="text-white/65">SRC:</span> {(streamMeta?.source_label || track.source || 'YOUTUBE MUSIC').toUpperCase()}
            </div>
            {streamMeta?.video_id && (
              <div className="truncate">
                <span className="text-white/65">ID:</span> {streamMeta.video_id}
              </div>
            )}
            {track.is_online && streamMeta?.resolved_title && (
              <div className="truncate" title={`${streamMeta.resolved_title} — ${streamMeta.resolved_artist || ''}`}>
                <span className="text-white/65">AUDIO:</span> {streamMeta.resolved_title}
              </div>
            )}
            <div className="truncate">
              <span className="text-white/65">{t('np_res_label')}:</span>{' '}
              <span className="text-emerald-300 font-bold">
                {isLoading && !streamMeta ? t('np_loading') : streamMeta ? `${streamMeta.elapsed_ms} ms` : '0 ms'}
              </span>
              {Number.isFinite(streamMeta?.start_ms) && (
                <>
                  <span className="text-white/45"> · </span>
                  <span className="text-white/65">{t('np_start_label')}:</span>{' '}
                  <span className="text-sky-300 font-bold">{streamMeta.start_ms} ms</span>
                </>
              )}
            </div>
          </div>

          {/* Enlaces discretos a YouTube + Selector de fuente */}
          {track.is_online && (
            <div className="flex flex-col gap-1.5">
              {streamMeta?.youtube_url && (
                <div className="flex gap-1.5">
                  <button
                    type="button"
                    onClick={() => solarApi.openExternalUrl(streamMeta.youtube_url)}
                    className="flex-1 py-1.5 rounded-[10px] bg-white/10 hover:bg-white/20 border border-white/20 text-[11px] font-semibold text-white cursor-pointer transition-colors"
                  >
                    YouTube ↗
                  </button>
                  {streamMeta.music_url && (
                    <button
                      type="button"
                      onClick={() => solarApi.openExternalUrl(streamMeta.music_url)}
                      className="flex-1 py-1.5 rounded-[10px] bg-white/10 hover:bg-white/20 border border-white/20 text-[11px] font-semibold text-white cursor-pointer transition-colors"
                    >
                      YT Music ↗
                    </button>
                  )}
                </div>
              )}

              <button
                type="button"
                onClick={handleToggleSourcePicker}
                title={t('np_source_picker_title')}
                className={`w-full py-1.5 px-2.5 rounded-[10px] border text-[11px] font-semibold flex items-center justify-center gap-1.5 cursor-pointer transition-colors ${
                  sourcePickerOpen
                    ? 'bg-sky-400/25 border-sky-300/50 text-white'
                    : 'bg-white/[0.07] hover:bg-white/[0.15] border-white/16 text-white/85'
                }`}
              >
                <RefreshIcon size={11} />
                <span>{sourcePickerOpen ? t('np_source_close') : t('np_source_wrong')}</span>
              </button>

              {sourcePickerOpen && (
                <div className="p-2 rounded-[12px] bg-black/40 border border-white/18 flex flex-col gap-1.5">
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-[9.5px] font-extrabold uppercase tracking-wider text-[#7DD3FC]">
                      {t('np_sources_available')}
                    </span>
                    <button
                      type="button"
                      disabled={switchingSourceId !== null}
                      onClick={handleResetAuto}
                      className="px-2 py-0.5 rounded-full bg-white/12 hover:bg-white/22 text-[9.5px] font-bold text-white border-none cursor-pointer"
                    >
                      {switchingSourceId === '__auto__' ? t('np_sources_searching') : t('np_sources_auto')}
                    </button>
                  </div>

                  {loadingSources ? (
                    <div className="py-3 text-center text-[10.5px] text-white/65">
                      {t('np_sources_loading')}
                    </div>
                  ) : sourceCandidates.length === 0 ? (
                    <div className="py-2 text-center text-[10.5px] text-white/55">
                      {t('np_sources_none')}
                    </div>
                  ) : (
                    <div className="max-h-[185px] overflow-y-auto flex flex-col gap-1 pr-0.5">
                      {sourceCandidates.map((cand) => {
                        const vid = cand.video_id || cand.id
                        const isActive = streamMeta?.video_id === vid
                        const isOfficial = cand.source === 'YouTube Music'
                        const dur = fmtDur(cand.duration_seconds)
                        return (
                          <button
                            key={vid}
                            type="button"
                            disabled={switchingSourceId !== null}
                            onClick={() => handlePickCandidate(cand)}
                            className={`w-full text-left p-1.5 rounded-[9px] border cursor-pointer transition-colors ${
                              isActive
                                ? 'bg-emerald-400/20 border-emerald-300/50 text-white'
                                : 'bg-white/[0.06] hover:bg-white/[0.15] border-white/10 text-white/90'
                            }`}
                          >
                            <div className="flex items-center justify-between gap-1">
                              <span
                                className={`text-[8.5px] font-extrabold uppercase px-1.5 py-0.2 rounded ${
                                  isOfficial
                                    ? 'bg-sky-400/25 text-sky-200'
                                    : 'bg-amber-400/20 text-amber-200'
                                }`}
                              >
                                {isOfficial ? t('np_source_ytm_official') : 'YouTube'}
                              </span>
                              <span className="text-[9.5px] font-mono text-white/60">
                                {isActive ? t('np_source_active') : dur}
                              </span>
                            </div>
                            <p className="text-[10.5px] font-bold leading-tight truncate mt-0.5">
                              {cand.title}
                            </p>
                            <p className="text-[9.5px] text-white/60 truncate">
                              {cand.artist}
                              {cand.album && cand.album !== 'YouTube Music' && cand.album !== 'YouTube'
                                ? ` · ${cand.album}`
                                : ''}
                            </p>
                          </button>
                        )
                      })}
                    </div>
                  )}
                </div>
              )}
            </div>
          )}

          {/* Vista previa de letra sincronizada + traducción */}
          <button
            type="button"
            onClick={onOpenLyrics}
            aria-label={t('np_lyrics')}
            className="mt-auto p-[10px] rounded-[12px] bg-black/28 hover:bg-black/38 border border-white/20 text-left cursor-pointer transition-colors"
          >
            <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-[#7DD3FC] mb-1">
              <span>{translationMode !== 'off' ? t('np_lyrics_lang', { code: (effectiveLyricsLang || 'en').toUpperCase() }) : t('np_lyrics')}</span>
              <span className="text-white/70 font-normal normal-case">
                {isLoadingLyrics ? '...' : lyrics?.source?.split(' ')[0] || '—'}
              </span>
            </div>
            <p className="text-[11.5px] font-semibold text-white/95 leading-snug line-clamp-2">
              {isLoadingLyrics
                ? t('np_lyrics_searching')
                : activeLine?.text ||
                  lyrics?.plain?.split('\n').find((l) => l.trim()) ||
                  t('np_lyrics_unavailable')}
            </p>
            {!isLoadingLyrics &&
              activeTranslated?.translation &&
              activeTranslated.translation.toLowerCase() !== (activeLine?.text || '').toLowerCase() && (
                <p className="text-[11px] font-bold text-[#FDE047] leading-snug line-clamp-2 mt-1">
                  {activeTranslated.translation}
                </p>
              )}
          </button>
        </>
      )}
      </div>
    </aside>
  )
}
