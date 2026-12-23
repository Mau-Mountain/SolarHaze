import React, { useEffect, useState } from 'react'
import { solarApi } from '../api/solarApi'
import { PlayIcon, ShuffleIcon, HeartIcon, DownloadIcon } from './SolarIcons'
import { useI18n } from '../i18n'

const PAGE_SIZE = 10

function formatTime(sec) {
  if (!Number.isFinite(sec) || sec <= 0) return '--:--'
  const total = Math.round(sec)
  const m = Math.floor(total / 60)
  const s = total % 60
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

export default function ArtistProfileView({
  artistName,
  profile,
  isLoading,
  currentTrack,
  isPlaying,
  favoriteIds,
  isTrackFavorite,
  downloadedKeys,
  downloadingIds,
  onBack,
  onPlayTrack,
  onToggleFavorite,
  onDownload,
  onPrewarm,
  onCancelPrewarm
}) {
  const { t } = useI18n()
  const [page, setPage] = useState(0)
  const [bannerBroken, setBannerBroken] = useState(false)
  const [avatarBroken, setAvatarBroken] = useState(false)

  useEffect(() => {
    setPage(0)
    setBannerBroken(false)
    setAvatarBroken(false)
  }, [artistName, profile?.browse_id, profile?.name])

  const songs = (profile?.songs || []).slice(0, 30)
  const totalPages = Math.max(1, Math.ceil(songs.length / PAGE_SIZE))
  const safePage = Math.min(page, totalPages - 1)
  const pageSongs = songs.slice(safePage * PAGE_SIZE, (safePage + 1) * PAGE_SIZE)

  const isTrackDownloaded = (tr) => {
    if (!tr) return false
    if (tr.is_download || !tr.is_online) return true
    const key = `${(tr.title || '').toLowerCase()}::${(tr.artist || '').toLowerCase()}`
    return downloadedKeys?.has(key) || downloadedKeys?.has(tr.id)
  }

  const displayName = profile?.name || artistName || ''
  const showBanner = Boolean((profile?.banner || profile?.avatar) && !bannerBroken)
  const showAvatar = Boolean(profile?.avatar && !avatarBroken)

  return (
    <div className="sh-animate-view flex flex-col gap-4 pb-4">
      <div className="flex items-center gap-2.5">
        <button
          type="button"
          onClick={onBack}
          aria-label={t('artist_back')}
          className="sh-pill-btn px-3.5 py-1.5 text-[12px] font-bold"
        >
          ← {t('artist_back')}
        </button>
        <span className="text-[12px] text-white/75 font-medium">{t('artist_profile_label')}</span>
      </div>

      {isLoading ? (
        <div className="py-20 flex flex-col items-center gap-3 text-white/80">
          <span className="w-8 h-8 rounded-full border-2 border-white/25 border-t-[#7DD3FC] animate-spin" />
          <span className="text-[13px] font-semibold">{t('artist_loading', { name: artistName })}</span>
        </div>
      ) : profile?.not_found ? (
        <div className="py-16 px-6 text-center rounded-[22px] bg-black/28 border border-white/18 flex flex-col items-center gap-2.5">
          <p className="text-[18px] font-black text-white">{t('artist_not_found_title')}</p>
          <p className="text-[12.5px] text-white/75 max-w-md">
            {t('artist_not_found_sub', { name: artistName })}
          </p>
        </div>
      ) : (
        <>
          {/* Hero Banner + Avatar Circular superpuesto con encuadre focal superior para no recortar rostros */}
          <div className="relative rounded-[22px] overflow-hidden border border-white/40 shadow-[0_14px_34px_rgba(0,18,46,0.38)]">
            <div className="h-[190px] w-full relative overflow-hidden">
              {showBanner ? (
                <img
                  src={profile.banner || profile.avatar}
                  alt=""
                  referrerPolicy="no-referrer"
                  onError={() => setBannerBroken(true)}
                  className="w-full h-full object-cover object-[50%_22%] scale-105"
                />
              ) : (
                <div className="w-full h-full bg-gradient-to-r from-sky-600 via-indigo-700 to-pink-600" />
              )}
              <div
                className="absolute inset-0"
                style={{
                  background:
                    'linear-gradient(180deg, rgba(9,24,46,0.16) 0%, rgba(10,22,48,0.58) 58%, rgba(8,18,38,0.94) 100%)'
                }}
              />
            </div>

            <div className="relative px-5 pb-4 -mt-14 flex flex-wrap items-end gap-4">
              <div
                className="w-[104px] h-[104px] rounded-full overflow-hidden shrink-0"
                style={{
                  border: '2.5px solid rgba(255,255,255,0.85)',
                  boxShadow: '0 12px 28px rgba(0,0,0,0.45)'
                }}
              >
                {showAvatar ? (
                  <img
                    src={profile.avatar}
                    alt={displayName}
                    referrerPolicy="no-referrer"
                    onError={() => setAvatarBroken(true)}
                    className="w-full h-full object-cover object-[50%_22%]"
                  />
                ) : (
                  <div className="w-full h-full bg-gradient-to-br from-sky-400 via-indigo-500 to-pink-500 flex items-center justify-center text-3xl font-black text-white">
                    {(displayName || 'A').slice(0, 1).toUpperCase()}
                  </div>
                )}
              </div>

              <div className="min-w-0 flex-1 pb-0.5">
                <div className="flex flex-wrap items-center gap-2 mb-1">
                  <span className="sh-stamp">{t('artist_stamp')}</span>
                  {profile?.listeners && (
                    <span className="text-[11.5px] font-semibold text-white/90">
                      {profile.listeners}
                      {profile.listeners_source ? ` · ${profile.listeners_source}` : ''}
                    </span>
                  )}
                </div>
                <h1
                  title={displayName}
                  className="text-[32px] font-black text-white tracking-[-0.03em] leading-tight truncate"
                >
                  {displayName}
                </h1>
                <div className="flex items-center gap-2.5 mt-2.5">
                  <button
                    type="button"
                    disabled={songs.length === 0}
                    onClick={() => onPlayTrack(songs[0], songs, 0)}
                    className="sh-play-orb w-[40px] h-[40px] disabled:opacity-45"
                    title={t('artist_play_top')}
                    aria-label={t('artist_play_top')}
                  >
                    <PlayIcon size={17} />
                  </button>
                  <button
                    type="button"
                    disabled={songs.length === 0}
                    onClick={() => {
                      const idx = Math.floor(Math.random() * songs.length)
                      onPlayTrack(songs[idx], songs, idx)
                    }}
                    className="sh-pill-btn px-4 py-1.5 text-[12px] font-bold disabled:opacity-45"
                  >
                    <ShuffleIcon size={14} />
                    <span>{t('btn_shuffle')}</span>
                  </button>
                </div>
              </div>
            </div>
          </div>

          {/* Tarjeta de Biografía verificable o aviso honesto de ausencia de fuente */}
          <div className="rounded-[18px] p-4 bg-black/30 border border-white/18">
            <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
              <span className="text-[10.5px] font-extrabold uppercase tracking-[0.14em] text-[#7DD3FC]">
                {t('artist_bio_heading')}
              </span>
              <div className="flex items-center gap-2.5">
                {profile?.bio_source && (
                  <span className="text-[11px] text-white/72">
                    {t('artist_bio_source', { source: profile.bio_source })}
                  </span>
                )}
                {profile?.bio_url && (
                  <button
                    type="button"
                    onClick={() => solarApi.openExternalUrl(profile.bio_url)}
                    className="text-[11px] font-bold text-[#7DD3FC] hover:text-white bg-transparent border-none cursor-pointer p-0"
                  >
                    {t('artist_bio_open_source')}
                  </button>
                )}
              </div>
            </div>
            {profile?.bio ? (
              <p className="text-[12.5px] text-white/90 leading-relaxed">{profile.bio}</p>
            ) : (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-[12px] text-white/72">{t('artist_bio_missing')}</p>
                {profile?.browse_id && (
                  <button
                    type="button"
                    onClick={() =>
                      solarApi.openExternalUrl(`https://music.youtube.com/channel/${profile.browse_id}`)
                    }
                    className="text-[11px] font-bold text-[#7DD3FC] hover:text-white bg-transparent border-none cursor-pointer p-0"
                  >
                    YouTube Music ↗
                  </button>
                )}
              </div>
            )}
          </div>

          {/* Canciones Populares + Paginación */}
          <div className="flex items-center justify-between px-1">
            <h2 className="text-[12px] font-extrabold uppercase tracking-[0.14em] text-white/90">
              {t('artist_popular_songs', { count: songs.length })}
            </h2>
            {totalPages > 1 && (
              <div className="flex items-center gap-1.5">
                {Array.from({ length: totalPages }).map((_, idx) => (
                  <button
                    key={idx}
                    type="button"
                    aria-label={`Page ${idx + 1}`}
                    aria-current={safePage === idx ? 'page' : undefined}
                    onClick={() => setPage(idx)}
                    className={`w-7 h-7 rounded-full text-[11.5px] font-extrabold cursor-pointer border-none transition-all ${
                      safePage === idx
                        ? 'sh-nav-active'
                        : 'bg-white/14 text-white hover:bg-white/25'
                    }`}
                  >
                    {idx + 1}
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className="flex flex-col gap-[3px]">
            {pageSongs.map((track, localIdx) => {
              const globalIdx = safePage * PAGE_SIZE + localIdx
              const isCurrent = currentTrack?.id === track.id
              const fav = isTrackFavorite ? isTrackFavorite(track) : favoriteIds?.has(track.id)
              const dl = isTrackDownloaded(track)
              const num = globalIdx + 1 < 10 ? `0${globalIdx + 1}` : String(globalIdx + 1)
              return (
                <div
                  key={`${track.id}-${globalIdx}`}
                  role="button"
                  tabIndex={0}
                  aria-label={t('aria_play_track', { title: track.title })}
                  onClick={(e) => {
                    if (e.detail > 0) e.currentTarget.blur()
                    onPlayTrack(track, songs, globalIdx)
                  }}
                  onKeyDown={(e) => {
                    if (e.target !== e.currentTarget) return
                    if (e.key === 'Enter') {
                      e.preventDefault()
                      onPlayTrack(track, songs, globalIdx)
                    }
                  }}
                  onMouseEnter={() => onPrewarm?.(track)}
                  onMouseLeave={() => onCancelPrewarm?.()}
                  className={`sh-track-row group grid grid-cols-[38px_minmax(0,2fr)_minmax(100px,1fr)_56px_54px] items-center gap-3 px-[12px] py-[7px] cursor-pointer ${
                    isCurrent ? 'active' : ''
                  }`}
                >
                  <div className="flex items-center justify-center text-[12px] font-mono text-white/78">
                    {isCurrent && isPlaying ? (
                      <div className="flex items-end gap-[2px] h-3.5">
                        <span className="sh-eq-bar" />
                        <span className="sh-eq-bar" />
                        <span className="sh-eq-bar" />
                      </div>
                    ) : (
                      num
                    )}
                  </div>
                  <div className="flex items-center gap-[11px] min-w-0">
                    <div className="w-[36px] h-[36px] rounded-[9px] overflow-hidden shrink-0 border border-white/28">
                      {track.cover ? (
                        <img src={track.cover} alt="" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
                      ) : (
                        <div className="w-full h-full bg-gradient-to-br from-sky-400 to-pink-500" />
                      )}
                    </div>
                    <div className="min-w-0">
                      <p title={track.title} className="text-[13px] font-bold text-white truncate">{track.title}</p>
                      <p title={track.artist} className="text-[11.5px] text-white/75 truncate">{track.artist}</p>
                    </div>
                  </div>
                  <div title={track.album || 'Single'} className="text-[12px] text-white/75 truncate">{track.album || 'Single'}</div>
                  <div className="grid grid-cols-2 items-center justify-items-center w-[56px]">
                    <button
                      type="button"
                      title={fav ? t('track_fav_remove') : t('track_fav_add')}
                      aria-label={fav ? t('track_fav_remove') : t('track_fav_add')}
                      aria-pressed={Boolean(fav)}
                      onClick={(e) => {
                        e.stopPropagation()
                        onToggleFavorite?.(track)
                      }}
                      className="w-[24px] h-[24px] flex items-center justify-center bg-transparent border-none cursor-pointer text-white/75 hover:text-white"
                    >
                      <HeartIcon active={fav} size={14} />
                    </button>
                    {track.is_online ? (
                      <button
                        type="button"
                        disabled={downloadingIds?.has(track.id)}
                        title={dl ? t('track_dl_done') : t('track_dl_action')}
                        aria-label={dl ? t('track_dl_done') : t('track_dl_action')}
                        onClick={(e) => {
                          e.stopPropagation()
                          onDownload?.(track)
                        }}
                        className="w-[24px] h-[24px] flex items-center justify-center bg-transparent border-none cursor-pointer text-white/75 hover:text-white"
                      >
                        <DownloadIcon downloaded={dl} spinning={downloadingIds?.has(track.id)} size={14} />
                      </button>
                    ) : (
                      <span className="w-[24px] h-[24px]" aria-hidden="true" />
                    )}
                  </div>
                  <div className="text-right text-[12px] font-mono text-white/80">
                    {formatTime(track.duration_seconds)}
                  </div>
                </div>
              )
            })}
          </div>
        </>
      )}
    </div>
  )
}
