import React, { useEffect, useRef } from 'react'
import {
  PlayIcon,
  PauseIcon,
  PrevIcon,
  NextIcon,
  HeartIcon,
  DownloadIcon,
  TranslateIcon,
  CloseIcon,
  MusicNoteIcon
} from './SolarIcons'
import SolarEmblem from './SolarEmblem'
import { DEFAULT_PALETTE } from '../utils/colorPalette'
import { useI18n } from '../i18n'

function formatTime(sec) {
  if (!Number.isFinite(sec) || sec <= 0) return '0:00'
  const total = Math.round(sec)
  const m = Math.floor(total / 60)
  const s = total % 60
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

export default function FullscreenMirage({
  open,
  track,
  streamMeta,
  palette = DEFAULT_PALETTE,
  lyrics,
  isLoadingLyrics,
  translatedLyrics,
  translationMode = 'off',
  isTranslating = false,
  onChangeTranslationMode,
  isPlaying,
  isLoading,
  currentTime,
  duration,
  isFavorite,
  isDownloaded,
  isDownloading,
  onClose,
  onTogglePlay,
  onNext,
  onPrevious,
  onSeek,
  onToggleFavorite,
  onDownload
}) {
  const { t, targetLangName } = useI18n()
  const lyricsPanelRef = useRef(null)

  const modes = [
    { id: 'off', label: t('fs_mode_original') },
    { id: 'both', label: t('fs_mode_both') },
    { id: 'es', label: t('fs_mode_only', { lang: targetLangName }) }
  ]
  const activeLineRef = useRef(null)
  const manualScrollUntilRef = useRef(0)

  const activeIdx = React.useMemo(() => {
    if (!lyrics?.synced || !lyrics.lines?.length) return -1
    let idx = 0
    for (let i = 0; i < lyrics.lines.length; i++) {
      if (lyrics.lines[i].time <= currentTime + 0.35) idx = i
      else break
    }
    return idx
  }, [lyrics, currentTime])

  // Centrar automáticamente la línea activa al iniciar canción, al llegar letras/traducción y en cada cambio de verso
  useEffect(() => {
    if (!open || activeIdx < 0) return
    const panel = lyricsPanelRef.current
    const el = activeLineRef.current
    if (!panel || !el) return
    if (Date.now() < manualScrollUntilRef.current && activeIdx > 0) return
    const rPanel = panel.getBoundingClientRect()
    const rEl = el.getBoundingClientRect()
    const targetTop = panel.scrollTop + (rEl.top - rPanel.top) - panel.clientHeight / 2 + rEl.height / 2
    panel.scrollTo({
      top: Math.max(0, targetTop),
      behavior: activeIdx === 0 ? 'auto' : 'smooth'
    })
  }, [activeIdx, open, lyrics, translatedLyrics, translationMode, track?.id])

  if (!open || !track) return null

  const pct = Number.isFinite(duration) && duration > 0 ? Math.min(100, (currentTime / duration) * 100) : 0
  const pal = palette || DEFAULT_PALETTE
  const hasLines = Boolean(lyrics?.lines?.length)
  const trLines = translatedLyrics?.lines || null

  return (
    <div
      className="fixed inset-0 z-[120] flex flex-col p-6 overflow-hidden sh-animate-view transition-all duration-700"
      style={{
        background: `
          radial-gradient(circle at 20% 22%, rgba(${pal.c1Rgb}, 0.62), transparent 48%),
          radial-gradient(circle at 80% 25%, rgba(${pal.c2Rgb}, 0.50), transparent 48%),
          radial-gradient(circle at 55% 88%, rgba(${pal.c3Rgb}, 0.38), transparent 50%),
          linear-gradient(135deg, ${pal.deep1} 0%, ${pal.deep2} 100%)
        `
      }}
    >
      {/* Cabecera: Logo + Cápsula segmentada Traducción (Propuesta 03) + Cerrar */}
      <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-4 mb-5">
        <div className="flex items-center gap-3 justify-self-start">
          <SolarEmblem size={36} isPlaying={isPlaying} onClick={onClose} />
          <div>
            <p className="text-[11px] font-extrabold uppercase tracking-[0.16em] text-[#7DD3FC]">
              {t('fs_header')}
            </p>
            <p className="text-[11px] text-white/68">
              {lyrics?.source ? t('fs_source', { source: lyrics.source }) : 'LRCLIB'}
              {translationMode !== 'off' ? ` · ${t('fs_realtime_tr', { lang: targetLangName })}` : ''}
              {streamMeta
                ? ` · ${t('np_resolve_short')} ${streamMeta.elapsed_ms} ms${
                    typeof streamMeta.start_ms === 'number'
                      ? ` · ${t('np_start_short')} ${streamMeta.start_ms} ms`
                      : ''
                  }`
                : ''}
            </p>
          </div>
        </div>

        {/* Cápsula segmentada: Original | Traducido | Solo idioma destino */}
        <div className="sh-liquid-capsule p-[4px] flex items-center gap-1 justify-self-center">
          {modes.map((m) => {
            const active = translationMode === m.id
            return (
              <button
                key={m.id}
                type="button"
                onClick={() => onChangeTranslationMode?.(m.id)}
                className={`px-3.5 py-1.5 rounded-full text-[12px] font-bold flex items-center gap-1.5 cursor-pointer border-none transition-all duration-200 ${
                  active
                    ? 'sh-nav-active'
                    : 'bg-transparent text-white/84 hover:text-white hover:bg-white/12'
                }`}
              >
                {m.id === 'both' && <TranslateIcon size={13} />}
                <span>{m.label}</span>
              </button>
            )
          })}
        </div>

        <button
          type="button"
          onClick={onClose}
          className="sh-pill-btn px-4 py-1.5 text-[12px] font-bold justify-self-end mr-[136px]"
        >
          <CloseIcon size={13} />
          <span>{t('fs_close')}</span>
        </button>
      </div>

      {/* Contenido centrado */}
      <div className="flex-1 min-h-0 grid grid-cols-1 lg:grid-cols-[380px_1fr] gap-8 items-center max-w-[1220px] w-full mx-auto">
        <div className="flex flex-col items-center text-center gap-5">
          <div
            className="w-[300px] h-[300px] rounded-[28px] overflow-hidden"
            style={{
              border: '1.5px solid rgba(255,255,255,0.58)',
              boxShadow: '0 24px 60px rgba(0,16,44,0.55)'
            }}
          >
            {track.cover ? (
              <img src={track.cover} alt="" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
            ) : (
              <div
                className="w-full h-full flex items-center justify-center text-white"
                style={{ background: 'radial-gradient(circle, #fff 0%, #a855f7 35%, #3b82f6 80%)' }}
              >
                <MusicNoteIcon size={64} />
              </div>
            )}
          </div>

          <div className="w-full px-3">
            <h1 title={track.title} className="text-[25px] font-black text-white leading-tight truncate">{track.title}</h1>
            <p title={track.artist} className="text-[15px] font-bold text-[#7DD3FC] mt-1 truncate">{track.artist}</p>
          </div>

          <div className="w-full px-3">
            <div
              onClick={(e) => {
                if (!Number.isFinite(duration) || duration <= 0) return
                const r = e.currentTarget.getBoundingClientRect()
                const p = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width))
                onSeek(p * duration)
              }}
              className="sh-scrubber-wrap"
            >
              <div className="sh-scrubber-track">
                <div className="sh-scrubber-fill" style={{ width: `${pct}%` }}>
                  <div className="sh-scrubber-thumb" />
                </div>
              </div>
            </div>
            <div className="flex justify-between text-[11px] font-mono text-white/75 mt-1">
              <span>{formatTime(currentTime)}</span>
              <span>{formatTime(duration)}</span>
            </div>
          </div>

          <div className="flex items-center gap-4">
            <button
              type="button"
              onClick={() => onToggleFavorite?.(track)}
              aria-label={isFavorite ? t('mp_remove_fav') : t('mp_add_fav')}
              aria-pressed={isFavorite}
              title={isFavorite ? t('mp_remove_fav') : t('mp_add_fav')}
              className="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white border border-white/25 flex items-center justify-center cursor-pointer"
            >
              <HeartIcon active={isFavorite} size={18} />
            </button>
            <button
              type="button"
              onClick={onPrevious}
              aria-label={t('aria_previous_track')}
              title={t('aria_previous_track')}
              className="sh-pill-btn w-10 h-10"
            >
              <PrevIcon size={18} />
            </button>
            <button
              type="button"
              onClick={onTogglePlay}
              aria-label={isPlaying ? t('aria_pause') : t('aria_play')}
              title={isPlaying ? t('aria_pause') : t('aria_play')}
              className="sh-play-orb w-[52px] h-[52px]"
            >
              {isLoading ? (
                <span className="w-4 h-4 rounded-full border-2 border-white/40 border-t-white animate-spin" />
              ) : isPlaying ? (
                <PauseIcon size={22} />
              ) : (
                <PlayIcon size={22} />
              )}
            </button>
            <button
              type="button"
              onClick={onNext}
              aria-label={t('aria_next_track')}
              title={t('aria_next_track')}
              className="sh-pill-btn w-10 h-10"
            >
              <NextIcon size={18} />
            </button>
            {track.is_online && (
              <button
                type="button"
                disabled={isDownloading}
                onClick={() => onDownload?.(track)}
                aria-label={isDownloaded ? t('mp_downloaded') : t('mp_download_offline')}
                title={isDownloaded ? t('mp_downloaded') : t('mp_download_offline')}
                className="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white border border-white/25 flex items-center justify-center cursor-pointer"
              >
                <DownloadIcon downloaded={isDownloaded} spinning={isDownloading} size={18} />
              </button>
            )}
          </div>
        </div>

        {/* Panel de Letras con traducción y Romaji integrado en cristal líquido */}
        <div className="sh-glass-panel h-[min(570px,76vh)] overflow-hidden flex flex-col">
          <div
            ref={lyricsPanelRef}
            onWheel={() => {
              manualScrollUntilRef.current = Date.now() + 4000
            }}
            className="flex-1 min-h-0 overflow-y-auto p-6 flex flex-col gap-2.5 sh-scroll-inner"
          >
          {isLoadingLyrics ? (
            <div className="flex-1 flex flex-col items-center justify-center gap-3 text-white/75">
              <span className="w-7 h-7 rounded-full border-2 border-white/25 border-t-[#7DD3FC] animate-spin" />
              <span className="text-[13px] font-semibold">{t('fs_syncing')}</span>
            </div>
          ) : hasLines ? (
            <>
              {isTranslating && translationMode !== 'off' && (
                <div className="px-3.5 py-2 rounded-[12px] bg-white/10 border border-white/20 text-[12px] text-[#7DD3FC] font-semibold flex items-center gap-2 shrink-0">
                  <span className="w-3.5 h-3.5 rounded-full border-2 border-white/30 border-t-[#7DD3FC] animate-spin" />
                  <span>{t('fs_translating', { lang: targetLangName })}</span>
                </div>
              )}

              {lyrics.lines.map((line, i) => {
                const isAct = lyrics.synced && i === activeIdx
                const tr = trLines?.[i]
                const showOrig = translationMode === 'off' || translationMode === 'both'
                const showRomaji = translationMode === 'both' && tr?.romaji
                const showEs =
                  translationMode !== 'off' &&
                  tr?.translation &&
                  (translationMode === 'es' ||
                    tr.translation.toLowerCase() !== line.text.trim().toLowerCase())

                if (!line.text.trim()) {
                  return <div key={`sp-${i}`} className="h-2" />
                }

                return (
                  <button
                    key={`${line.time}-${i}`}
                    ref={isAct ? activeLineRef : null}
                    type="button"
                    onClick={() => lyrics.synced && onSeek(line.time)}
                    className={`w-full text-left border transition-all duration-300 leading-snug rounded-[16px] ${
                      lyrics.synced ? 'cursor-pointer' : 'cursor-default'
                    } ${
                      isAct
                        ? 'px-4 py-3.5 bg-white/[0.14] border-white/45 shadow-[inset_0_1.5px_0_rgba(255,255,255,0.55),0_10px_28px_rgba(0,16,44,0.28)]'
                        : 'px-3 py-2 bg-transparent border-transparent hover:bg-white/[0.07]'
                    }`}
                  >
                    {showOrig && (
                      <div
                        className={
                          isAct
                            ? 'text-[23px] font-black text-white drop-shadow-[0_4px_16px_rgba(56,189,248,0.45)]'
                            : 'text-[17.5px] font-bold text-white/50 hover:text-white/82'
                        }
                      >
                        {line.text}
                      </div>
                    )}

                    {showRomaji && (
                      <div
                        className={
                          isAct
                            ? 'text-[13.5px] italic text-sky-100/88 mt-1 font-medium'
                            : 'text-[12px] italic text-white/44 mt-0.5'
                        }
                      >
                        {tr.romaji}
                      </div>
                    )}

                    {showEs && (
                      <div
                        className={
                          translationMode === 'es'
                            ? isAct
                              ? 'text-[22px] font-black text-[#FDE047]'
                              : 'text-[17px] font-bold text-[#FDE047]/65'
                            : isAct
                            ? 'text-[16.5px] font-extrabold text-[#FDE047] mt-1.5'
                            : 'text-[13.5px] font-bold text-[#FDE047]/62 mt-1'
                        }
                      >
                        {tr.translation}
                      </div>
                    )}
                  </button>
                )
              })}
            </>
          ) : (
            <div className="flex-1 flex flex-col items-center justify-center text-center gap-2 text-white/68">
              <p className="text-[16px] font-bold text-white">{t('fs_unavailable_title')}</p>
              <p className="text-[12px] max-w-sm">
                {t('fs_unavailable_sub')}
              </p>
            </div>
          )}
          </div>
        </div>
      </div>
    </div>
  )
}
