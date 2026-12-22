import React, { useEffect, useState } from 'react'
import { DiscordIcon, HeadphonesIcon, RefreshIcon, CheckIcon } from './SolarIcons'
import emblemImg from '../assets/solar-emblem.png'
import { useI18n } from '../i18n'

function formatTime(sec) {
  if (!Number.isFinite(sec) || sec <= 0) return '0:00'
  const m = Math.floor(sec / 60)
  const s = Math.floor(sec % 60)
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

export default function DiscordSettingsCard({
  status,
  currentTrack,
  isPlaying,
  currentTime,
  duration,
  musicUrl,
  onUpdateConfig,
  onReconnect
}) {
  const { t } = useI18n()
  const enabled = status?.enabled ?? true
  const connected = status?.connected ?? false
  const username = status?.discord_username || null
  const displayMode = status?.display_mode || 'app'
  const hideWhenPaused = status?.hide_when_paused ?? true
  const showButtons = status?.show_buttons ?? true
  const savedClientId = status?.client_id || '1583564335987564614'

  const [clientIdInput, setClientIdInput] = useState(savedClientId)
  const [busy, setBusy] = useState(false)
  const [showAdvanced, setShowAdvanced] = useState(false)

  useEffect(() => {
    setClientIdInput(savedClientId)
  }, [savedClientId])

  const applyPatch = async (patch) => {
    setBusy(true)
    try {
      await onUpdateConfig?.({
        enabled,
        client_id: savedClientId,
        display_mode: displayMode,
        hide_when_paused: hideWhenPaused,
        show_buttons: showButtons,
        ...patch
      })
    } finally {
      setBusy(false)
    }
  }

  const handleSaveClientId = async (e) => {
    e.preventDefault()
    const clean = clientIdInput.trim().replace(/\D/g, '')
    if (!clean) return
    await applyPatch({ client_id: clean })
  }

  const handleReconnectClick = async () => {
    setBusy(true)
    try {
      await onReconnect?.()
    } finally {
      setBusy(false)
    }
  }

  // Datos para la vista previa en vivo estilo tarjeta de Spotify en Discord
  const previewTitle = currentTrack?.title || status?.active_title || t('dc_preview_track')
  const previewArtist = currentTrack?.artist || status?.active_artist || t('dc_preview_artist')
  const previewAlbum =
    (currentTrack?.album &&
      !['local', 'unknown', 'desconocido', 'youtube', 'youtube music', 'online'].includes(
        currentTrack.album.toLowerCase()
      )
      ? currentTrack.album
      : status?.active_album) || 'SolarHaze'
  const previewCover = status?.active_cover || currentTrack?.cover || emblemImg
  const effectiveDur = duration > 0 ? duration : currentTrack?.duration_seconds || 205
  const effectiveCur = currentTrack ? Math.min(currentTime || 0, effectiveDur) : 74
  const pct = effectiveDur > 0 ? Math.min(100, (effectiveCur / effectiveDur) * 100) : 0
  const previewPaused = Boolean(currentTrack && !isPlaying)
  const previewHiddenByPause = previewPaused && hideWhenPaused

  const memberLine =
    displayMode === 'artist'
      ? t('dc_listening_x', { name: previewArtist })
      : displayMode === 'song'
      ? t('dc_listening_x', { name: previewTitle })
      : t('dc_listening_header')

  const hasPreviewBtn = showButtons && Boolean(musicUrl || status?.active_music_url || currentTrack?.video_id)

  return (
    <div className="p-4 rounded-[18px] bg-white/[0.08] border border-white/20 flex flex-col gap-4">
      {/* Cabecera: icono Discord + estado en vivo + interruptor maestro */}
      <div className="flex items-start sm:items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0 flex-1">
          <div
            className="w-10 h-10 rounded-[13px] flex items-center justify-center shrink-0 text-white"
            style={{
              background: enabled
                ? 'linear-gradient(135deg, #5865F2 0%, #4752C4 100%)'
                : 'rgba(255,255,255,0.12)',
              boxShadow: enabled ? '0 8px 20px rgba(88,101,242,0.38)' : 'none',
              border: '1px solid rgba(255,255,255,0.28)'
            }}
          >
            <DiscordIcon size={20} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 flex-wrap">
              <p className="text-[14px] font-extrabold text-white tracking-[-0.01em]">
                Discord Rich Presence
              </p>
              <span
                className={`inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[10.5px] font-bold border ${
                  !enabled
                    ? 'bg-white/10 border-white/15 text-white/60'
                    : connected
                    ? 'bg-emerald-500/20 border-emerald-400/40 text-emerald-200'
                    : 'bg-amber-400/18 border-amber-300/35 text-amber-200'
                }`}
              >
                <span
                  className={`w-1.5 h-1.5 rounded-full ${
                    !enabled
                      ? 'bg-white/40'
                      : connected
                      ? 'bg-emerald-400 shadow-[0_0_8px_#34d399]'
                      : 'bg-amber-300 animate-pulse'
                  }`}
                />
                {!enabled
                  ? t('dc_status_off')
                  : connected
                  ? username
                    ? t('dc_status_user', { user: username })
                    : t('dc_status_connected')
                  : t('dc_status_waiting')}
              </span>
            </div>
            <p className="text-[11.5px] text-white/65 mt-0.5 leading-snug">
              {t('dc_subtitle')}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {enabled && (
            <button
              type="button"
              disabled={busy}
              onClick={handleReconnectClick}
              title={t('dc_reconnect')}
              className="w-8 h-8 rounded-full bg-white/12 hover:bg-white/22 text-white/85 flex items-center justify-center border border-white/15 cursor-pointer disabled:opacity-50"
            >
              <RefreshIcon size={13} />
            </button>
          )}
          <button
            type="button"
            disabled={busy}
            onClick={() => applyPatch({ enabled: !enabled })}
            className={`px-4 py-1.5 rounded-full text-[12px] font-bold cursor-pointer border-none transition-all disabled:opacity-60 ${
              enabled ? 'sh-nav-active' : 'bg-white/16 text-white/80 hover:bg-white/24'
            }`}
          >
            {enabled ? t('dc_enabled') : t('dc_disabled')}
          </button>
        </div>
      </div>

      {/* Vista previa fiel de cómo se ve tu tarjeta en Discord */}
      <div
        className={`rounded-[15px] p-3.5 border transition-opacity ${
          enabled ? 'opacity-100' : 'opacity-45'
        }`}
        style={{
          background: 'linear-gradient(155deg, rgba(24,25,30,0.92), rgba(17,18,22,0.96))',
          borderColor: 'rgba(255,255,255,0.14)',
          boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.08)'
        }}
      >
        <div className="flex items-center justify-between gap-2 mb-2.5">
          <span className="inline-flex items-center gap-1.5 text-[10.5px] font-extrabold uppercase tracking-[0.06em] text-white/75">
            <HeadphonesIcon size={12} />
            <span>{t('dc_listening_header')}</span>
          </span>
          <span className="text-[10.5px] text-[#949BA4] truncate max-w-[230px]">
            {t('dc_member_list')} <strong className="text-white/85 font-semibold">{memberLine}</strong>
          </span>
        </div>

        {previewHiddenByPause ? (
          <div className="py-3 text-center text-[11.5px] text-white/55">
            {t('dc_paused_hidden')}
          </div>
        ) : (
          <div className="flex items-center gap-3.5">
            <div className="w-[62px] h-[62px] rounded-[10px] overflow-hidden shrink-0 bg-white/10 border border-white/12">
              <img
                src={previewCover}
                alt=""
                referrerPolicy="no-referrer"
                className="w-full h-full object-cover"
              />
            </div>

            <div className="min-w-0 flex-1 flex flex-col gap-0.5">
              <p className="text-[13.5px] font-bold text-white truncate leading-snug">
                {previewTitle}
              </p>
              <p className="text-[12px] text-[#DBDEE1] truncate leading-snug">
                {previewPaused ? t('dc_paused_suffix', { artist: previewArtist }) : previewArtist}
              </p>
              <p className="text-[11px] text-[#949BA4] truncate leading-snug">{previewAlbum}</p>

              {/* Barra de progreso estilo Spotify en Discord */}
              {!previewPaused && (
                <div className="mt-1.5 flex items-center gap-2">
                  <span className="text-[10px] font-mono text-[#B5BAC1] tabular-nums">
                    {formatTime(effectiveCur)}
                  </span>
                  <div className="flex-1 h-[4px] rounded-full bg-white/15 overflow-hidden">
                    <div
                      className="h-full rounded-full bg-white transition-all duration-300"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <span className="text-[10px] font-mono text-[#B5BAC1] tabular-nums">
                    {formatTime(effectiveDur)}
                  </span>
                </div>
              )}
            </div>
          </div>
        )}

        {!previewHiddenByPause && hasPreviewBtn && (
          <div className="mt-2.5 pt-2 border-t border-white/8">
            <div className="w-full py-1.5 rounded-[7px] bg-white/[0.1] text-center text-[11.5px] font-semibold text-white/85">
              {t('dc_ytm_btn')}
            </div>
          </div>
        )}
      </div>

      {status?.last_error && (
        <div className="px-3 py-2 rounded-[11px] bg-rose-500/18 border border-rose-400/35 text-[11.5px] text-rose-100">
          {status.last_error}
        </div>
      )}

      {/* Opciones de visualización estilo Spotify */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div className="p-3 rounded-[14px] bg-black/20 border border-white/12 flex flex-col gap-2">
          <p className="text-[11.5px] font-bold text-white/90">{t('dc_friend_text')}</p>
          <div className="grid grid-cols-3 gap-1 p-1 rounded-full bg-black/30 border border-white/10">
            {[
              { id: 'app', label: 'SolarHaze' },
              { id: 'artist', label: t('dc_opt_artist') },
              { id: 'song', label: t('dc_opt_song') }
            ].map((opt) => (
              <button
                key={opt.id}
                type="button"
                disabled={busy}
                onClick={() => applyPatch({ display_mode: opt.id })}
                className={`py-1 rounded-full text-[11px] font-bold border-none cursor-pointer transition-all ${
                  displayMode === opt.id
                    ? 'sh-nav-active'
                    : 'bg-transparent text-white/70 hover:text-white'
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>

        <div className="p-3 rounded-[14px] bg-black/20 border border-white/12 flex flex-col justify-between gap-2">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[11.5px] font-semibold text-white/88">
              {t('dc_hide_paused')}
            </span>
            <button
              type="button"
              disabled={busy}
              onClick={() => applyPatch({ hide_when_paused: !hideWhenPaused })}
              className={`px-2.5 py-0.5 rounded-full text-[10.5px] font-bold border-none cursor-pointer ${
                hideWhenPaused ? 'sh-nav-active' : 'bg-white/15 text-white/75'
              }`}
            >
              {hideWhenPaused ? t('dc_yes') : t('dc_no')}
            </button>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[11.5px] font-semibold text-white/88">
              {t('dc_show_ytm_btn')}
            </span>
            <button
              type="button"
              disabled={busy}
              onClick={() => applyPatch({ show_buttons: !showButtons })}
              className={`px-2.5 py-0.5 rounded-full text-[10.5px] font-bold border-none cursor-pointer ${
                showButtons ? 'sh-nav-active' : 'bg-white/15 text-white/75'
              }`}
            >
              {showButtons ? t('dc_yes') : t('dc_no')}
            </button>
          </div>
        </div>
      </div>

      {/* Application ID editable (colapsable para mantener Ajustes limpio) */}
      <div className="flex flex-col gap-2">
        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="self-start text-[11px] font-semibold text-white/55 hover:text-white/90 bg-transparent border-none cursor-pointer p-0"
        >
          {showAdvanced
            ? t('dc_hide_appid')
            : t('dc_edit_appid', { id: savedClientId })}
        </button>

        {showAdvanced && (
          <form onSubmit={handleSaveClientId} className="flex gap-2">
            <input
              type="text"
              value={clientIdInput}
              onChange={(e) => setClientIdInput(e.target.value)}
              placeholder="1583564335987564614"
              className="flex-1 px-3.5 py-1.5 rounded-full text-[12px] font-mono bg-black/26 border border-white/22 text-white placeholder:text-white/45"
            />
            <button
              type="submit"
              disabled={busy}
              className="sh-pill-btn px-3.5 py-1.5 text-[11.5px] font-bold inline-flex items-center gap-1.5"
            >
              <CheckIcon size={12} />
              <span>{t('dc_save')}</span>
            </button>
          </form>
        )}
      </div>
    </div>
  )
}
