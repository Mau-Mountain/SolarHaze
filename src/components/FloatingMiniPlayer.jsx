import React, { useRef, useState } from 'react'
import { useI18n } from '../i18n'
import {
  PlayIcon,
  PauseIcon,
  PrevIcon,
  NextIcon,
  HeartIcon,
  DownloadIcon,
  ShuffleIcon,
  RepeatIcon,
  VolumeIcon,
  LyricsLinesIcon,
  TranslateIcon,
  PhoneIcon
} from './SolarIcons'

function formatTime(sec) {
  if (!Number.isFinite(sec) || sec <= 0) return '0:00'
  const total = Math.round(sec)
  const m = Math.floor(total / 60)
  const s = total % 60
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

export default function FloatingMiniPlayer({
  track,
  isPlaying,
  isLoading,
  currentTime,
  duration,
  volume,
  onVolumeChange,
  shuffle,
  onToggleShuffle,
  repeatMode,
  onCycleRepeat,
  onTogglePlay,
  onNext,
  onPrevious,
  onSeek,
  isFavorite,
  onToggleFavorite,
  isDownloaded,
  isDownloading,
  onDownload,
  onOpenLyrics,
  onOpenFullscreen,
  onArtistClick,
  translationMode = 'off',
  isTranslating = false,
  onToggleTranslate,
  mobileRunning = false,
  mobileClients = 0,
  onOpenMobile
}) {
  const { t, effectiveLyricsLang, targetLangName } = useI18n()
  const capsuleRef = useRef(null)
  const scrubberRef = useRef(null)
  const volRef = useRef(null)
  const [dragging, setDragging] = useState(false)
  const [volDragging, setVolDragging] = useState(false)

  const handlePointerMove = (e) => {
    const el = capsuleRef.current
    if (!el) return
    const rect = el.getBoundingClientRect()
    el.style.setProperty('--mx', `${e.clientX - rect.left}px`)
    el.style.setProperty('--my', `${e.clientY - rect.top}px`)
    el.style.setProperty('--glint', '0.85')
  }
  const handlePointerLeave = () => {
    capsuleRef.current?.style.setProperty('--glint', '0')
  }

  const seekFromClientX = (clientX) => {
    const bar = scrubberRef.current
    if (!bar || !Number.isFinite(duration) || duration <= 0) return
    const rect = bar.getBoundingClientRect()
    const pct = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width))
    onSeek(pct * duration)
  }

  const volFromClientX = (clientX) => {
    const bar = volRef.current
    if (!bar) return
    const rect = bar.getBoundingClientRect()
    const pct = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width))
    onVolumeChange(pct)
  }

  const pct = Number.isFinite(duration) && duration > 0 ? Math.min(100, (currentTime / duration) * 100) : 0
  const volPct = Math.round(Math.max(0, Math.min(1, volume)) * 100)
  const translateActive = translationMode !== 'off'

  return (
    <footer
      ref={capsuleRef}
      onPointerMove={handlePointerMove}
      onPointerLeave={handlePointerLeave}
      className="sh-liquid-capsule h-[70px] w-full shrink-0 px-[20px] grid grid-cols-[minmax(0,1fr)_minmax(250px,min(38vw,460px))_minmax(0,1fr)] items-center gap-3 relative z-40"
    >
      {/* Izquierda (1fr simétrica): Carátula circular 44px + Título + Artista + Corazón y Descarga */}
      <div className="flex items-center gap-3 min-w-0 w-full justify-self-start">
        {track ? (
          <>
            <button
              type="button"
              onClick={onOpenFullscreen}
              title={t('np_fullscreen')}
              aria-label={t('np_fullscreen')}
              className="w-[44px] h-[44px] rounded-full overflow-hidden shrink-0 cursor-pointer transition-transform duration-250 hover:scale-106 p-0 bg-transparent"
              style={{
                border: '1.5px solid rgba(255,255,255,0.55)',
                boxShadow: '0 6px 16px rgba(0,0,0,0.34)'
              }}
            >
              {track.cover ? (
                <img src={track.cover} alt="" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
              ) : (
                <div
                  className="w-full h-full"
                  style={{ background: 'radial-gradient(circle, #fff 0%, #a855f7 35%, #3b82f6 80%)' }}
                />
              )}
            </button>
            <div className="min-w-0 flex-1">
              <p title={track.title} className="text-[13px] font-bold text-white truncate leading-tight">{track.title}</p>
              <button
                type="button"
                onClick={() => track.artist && onArtistClick?.({ name: track.artist })}
                title={track.artist}
                aria-label={t('aria_open_artist', { artist: track.artist || '' })}
                className="text-[11px] text-white/80 hover:text-[#7DD3FC] truncate block max-w-full cursor-pointer bg-transparent border-none text-left mt-0.5"
              >
                {track.artist}
              </button>
            </div>
            <button
              type="button"
              onClick={() => onToggleFavorite?.(track)}
              title={isFavorite ? t('track_fav_remove') : t('track_fav_add')}
              aria-label={isFavorite ? t('track_fav_remove') : t('track_fav_add')}
              aria-pressed={Boolean(isFavorite)}
              className="p-1.5 rounded-full bg-transparent hover:bg-white/12 text-white/80 hover:text-white border-none cursor-pointer transition-transform active:scale-90"
            >
              <HeartIcon active={isFavorite} size={17} />
            </button>
            {track.is_online && (
              <button
                type="button"
                disabled={isDownloading}
                onClick={() => onDownload?.(track)}
                title={isDownloaded ? t('track_dl_done') : t('track_dl_action')}
                aria-label={isDownloaded ? t('track_dl_done') : t('track_dl_action')}
                className="p-1.5 rounded-full bg-transparent hover:bg-white/12 text-white/80 hover:text-white border-none cursor-pointer transition-transform active:scale-90 disabled:opacity-50"
              >
                <DownloadIcon downloaded={isDownloaded} spinning={isDownloading} size={17} />
              </button>
            )}
          </>
        ) : (
          <div className="flex items-center gap-3 text-white/60 text-xs">
            <div className="w-[42px] h-[42px] rounded-full bg-white/10 border border-white/25" />
            <span>{t('mp_no_track')}</span>
          </div>
        )}
      </div>

      {/* Centro (exactamente centrado al 50% en cualquier resolución): Controles limpios + Orbe coral 36px + Barra líquida */}
      <div className="flex flex-col items-center justify-center w-full justify-self-center gap-1">
        <div className="flex items-center gap-4">
          <button
            type="button"
            onClick={onToggleShuffle}
            title={t('mp_shuffle')}
            aria-label={t('mp_shuffle')}
            aria-pressed={Boolean(shuffle)}
            className="p-1 text-white/80 hover:text-white bg-transparent border-none cursor-pointer transition-colors"
          >
            <ShuffleIcon active={shuffle} size={15} />
          </button>
          <button
            type="button"
            onClick={onPrevious}
            title={t('mp_prev')}
            aria-label={t('mp_prev')}
            className="p-1 text-white/90 hover:text-white bg-transparent border-none cursor-pointer transition-transform active:scale-90"
          >
            <PrevIcon size={16} />
          </button>
          <button
            type="button"
            onClick={onTogglePlay}
            title={isLoading ? t('mp_loading_retry') : isPlaying ? t('mp_pause') : t('mp_play')}
            aria-label={isLoading ? t('mp_loading_retry') : isPlaying ? t('mp_pause') : t('mp_play')}
            className="sh-play-orb w-[36px] h-[36px]"
          >
            {isLoading ? (
              <span className="w-3.5 h-3.5 rounded-full border-2 border-white/40 border-t-white animate-spin" />
            ) : isPlaying ? (
              <PauseIcon size={16} />
            ) : (
              <PlayIcon size={16} />
            )}
          </button>
          <button
            type="button"
            onClick={onNext}
            title={t('mp_next')}
            aria-label={t('mp_next')}
            className="p-1 text-white/90 hover:text-white bg-transparent border-none cursor-pointer transition-transform active:scale-90"
          >
            <NextIcon size={16} />
          </button>
          <button
            type="button"
            onClick={onCycleRepeat}
            title={t('mp_repeat', { mode: repeatMode })}
            aria-label={t('mp_repeat', { mode: repeatMode })}
            className="p-1 text-white/80 hover:text-white bg-transparent border-none cursor-pointer transition-colors"
          >
            <RepeatIcon mode={repeatMode} size={15} />
          </button>
        </div>

        <div className="w-full flex items-center gap-2.5 text-[10.5px] font-mono text-white/80">
          <span className="w-8 text-right">{formatTime(currentTime)}</span>
          <div
            ref={scrubberRef}
            className={`sh-scrubber-wrap flex-1 ${dragging ? 'dragging' : ''}`}
            onPointerDown={(e) => {
              if (e.button !== 0) return
              setDragging(true)
              try { e.currentTarget.setPointerCapture(e.pointerId) } catch {}
              seekFromClientX(e.clientX)
            }}
            onPointerMove={(e) => {
              if (dragging) seekFromClientX(e.clientX)
            }}
            onPointerUp={(e) => {
              setDragging(false)
              try { e.currentTarget.releasePointerCapture(e.pointerId) } catch {}
            }}
            onPointerCancel={() => setDragging(false)}
            onLostPointerCapture={() => setDragging(false)}
          >
            <div className="sh-scrubber-track">
              <div className="sh-scrubber-fill" style={{ width: `${pct}%` }}>
                <div className="sh-scrubber-thumb" />
              </div>
            </div>
          </div>
          <span className="w-8">{formatTime(duration)}</span>
        </div>
      </div>

      {/* Derecha (1fr simétrica): Letras + Traducir + Teléfono Móvil (QR) + Volumen */}
      <div className="flex items-center justify-end gap-1.5 xl:gap-2 min-w-0 w-full justify-self-end text-[12px]">
        <button
          type="button"
          onClick={onOpenLyrics}
          title={t('mp_lyrics_title')}
          aria-label={t('mp_lyrics_title')}
          className="h-[30px] px-2 xl:px-2.5 rounded-full bg-white/[0.11] hover:bg-white/[0.22] border border-white/25 text-white/92 hover:text-white font-semibold cursor-pointer transition-colors flex items-center gap-1.5 shrink-0"
        >
          <LyricsLinesIcon size={14} />
          <span className="hidden xl:inline">{t('mp_lyrics_btn')}</span>
        </button>

        <button
          type="button"
          onClick={onToggleTranslate}
          title={
            translateActive
              ? t('mp_translate_on', { lang: targetLangName })
              : t('mp_translate_off', { lang: targetLangName })
          }
          aria-label={
            translateActive
              ? t('mp_translate_on', { lang: targetLangName })
              : t('mp_translate_off', { lang: targetLangName })
          }
          aria-pressed={Boolean(translateActive)}
          className={`h-[30px] px-2 xl:px-2.5 rounded-full border font-bold cursor-pointer transition-all flex items-center gap-1.5 shrink-0 ${
            translateActive
              ? 'sh-nav-active border-white/80'
              : 'bg-white/[0.11] hover:bg-white/[0.22] border-white/25 text-white/90 hover:text-white'
          }`}
        >
          <TranslateIcon size={14} />
          <span className="text-[11px]">{isTranslating ? '...' : (effectiveLyricsLang || 'en').toUpperCase()}</span>
        </button>

        <button
          type="button"
          onClick={onOpenMobile}
          title={
            mobileRunning
              ? t('mp_mobile_running', { count: mobileClients })
              : t('mp_mobile_idle')
          }
          aria-label={t('mp_mobile_aria')}
          className={`relative w-[30px] h-[30px] rounded-full border flex items-center justify-center cursor-pointer transition-all shrink-0 ${
            mobileRunning
              ? 'bg-sky-400/28 border-sky-300/70 text-white shadow-[0_0_12px_rgba(56,189,248,0.45)]'
              : 'bg-white/[0.11] hover:bg-white/[0.22] border-white/25 text-white/88 hover:text-white'
          }`}
        >
          <PhoneIcon size={15} />
          {mobileRunning && (
            <span className="absolute -top-0.5 -right-0.5 w-2.5 h-2.5 rounded-full bg-emerald-400 border border-[#0b2447] shadow-[0_0_6px_#4ade80]" />
          )}
        </button>

        <button
          type="button"
          onClick={() => onVolumeChange(volume > 0 ? 0 : 0.5)}
          title={t('mp_mute_toggle')}
          aria-label={t('mp_mute_toggle')}
          className="p-1 text-white/90 hover:text-white bg-transparent border-none cursor-pointer shrink-0"
        >
          <VolumeIcon muted={volume === 0} size={16} />
        </button>

        <div
          ref={volRef}
          onPointerDown={(e) => {
            if (e.button !== 0) return
            setVolDragging(true)
            try { e.currentTarget.setPointerCapture(e.pointerId) } catch {}
            volFromClientX(e.clientX)
          }}
          onPointerMove={(e) => {
            if (volDragging) volFromClientX(e.clientX)
          }}
          onPointerUp={(e) => {
            setVolDragging(false)
            try { e.currentTarget.releasePointerCapture(e.pointerId) } catch {}
          }}
          onPointerCancel={() => setVolDragging(false)}
          onLostPointerCapture={() => setVolDragging(false)}
          className="w-[62px] xl:w-[74px] h-5 flex items-center cursor-pointer group shrink-0"
          title={t('mp_volume', { pct: volPct })}
        >
          <div className="w-full h-[5px] group-hover:h-[7px] transition-all rounded-full bg-white/22 overflow-hidden">
            <div
              className="h-full rounded-full bg-white shadow-[0_0_8px_rgba(255,255,255,0.7)]"
              style={{ width: `${volPct}%` }}
            />
          </div>
        </div>
      </div>
    </footer>
  )
}
