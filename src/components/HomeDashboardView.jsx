import React, { useMemo, useState } from 'react'
import { canonicalTrackKey } from '../utils/trackIdentity'
import { useI18n } from '../i18n'
import {
  HeartIcon,
  DownloadIcon,
  MusicNoteIcon,
  FolderIcon
} from './SolarIcons'

function extractPrimaryArtist(raw) {
  const s = (raw || '').trim()
  if (!s) return ''
  // Preserve artist names with punctuation like "Um, Jennifer?" or "Tyler, The Creator"
  if (/[?!]/.test(s)) return s
  const firstComma = s.indexOf(',')
  if (firstComma > 0 && firstComma < 4) return s
  const beforeFeat = s.split(/\s+(?:feat\.?|ft\.?|featuring)\s+/i)[0].trim()
  return beforeFeat.split(';')[0].trim() || s
}

/**
 * HomeDashboardView — Inicio estilo Spotify adaptado a Liquid Gel (exacto a Propuesta 01):
 * - Chips de filtro arriba
 * - Grilla 2×4 de accesos rápidos
 * - Estantería "Vuelve a escuchar"
 * - Estantería circular "Tus artistas frecuentes"
 */
export default function HomeDashboardView({
  discover,
  favorites = [],
  history = [],
  topTracks = [],
  downloads = [],
  localTracks = [],
  folders = [],
  currentTrack,
  onNavigateView,
  onSelectFolder,
  onPlayTrack,
  onPlayAll,
  onArtistClick,
  onAlbumClick,
  onPrewarm,
  onCancelPrewarm
}) {
  const { t } = useI18n()
  const [filter, setFilter] = useState('all')

  const homeFilters = useMemo(
    () => [
      { id: 'all', label: t('home_filter_all') },
      { id: 'music', label: t('home_filter_music') },
      { id: 'favorites', label: t('home_filter_favorites') },
      { id: 'artists', label: t('home_filter_artists') },
      { id: 'albums', label: t('home_filter_albums') }
    ],
    [t]
  )

  // Deduplicar pistas recientes ("Vuelve a escuchar") mezclando historial + top + favoritos + descubrimiento
  const recentTracks = useMemo(() => {
    const out = []
    const seen = new Set()
    const pool = [...history, ...topTracks, ...favorites.slice(0, 12), ...(discover?.tracks || []).slice(0, 12)]
    for (const t of pool) {
      if (!t?.title) continue
      const key = canonicalTrackKey(t.artist, t.title) || `${(t.artist || '').toLowerCase()}::${t.title.toLowerCase()}`
      if (seen.has(key)) continue
      seen.add(key)
      out.push(t)
      if (out.length >= 15) break
    }
    return out
  }, [history, topTracks, favorites, discover])

  // Artistas frecuentes con carátula real (circular)
  const frequentArtists = useMemo(() => {
    const map = new Map()
    const push = (t, weight) => {
      if (!t?.artist) return
      const name = extractPrimaryArtist(t.artist)
      if (!name || name.toLowerCase() === 'artista' || name.toLowerCase() === 'artista desconocido') return
      const key = name.toLowerCase()
      const cur = map.get(key) || { name, cover: null, score: 0 }
      cur.score += weight
      if (!cur.cover && t.cover) cur.cover = t.cover
      map.set(key, cur)
    }
    history.forEach((t) => push(t, 4))
    topTracks.forEach((t) => push(t, 5))
    favorites.forEach((t) => push(t, 3))
    ;(discover?.tracks || []).forEach((t) => push(t, 1))
    localTracks.slice(0, 200).forEach((t) => push(t, 1))
    return [...map.values()].sort((a, b) => b.score - a.score).slice(0, 10)
  }, [history, topTracks, favorites, discover, localTracks])

  // Álbumes frecuentes de la biblioteca / favoritos
  const recentAlbums = useMemo(() => {
    const map = new Map()
    const pool = [...history, ...favorites, ...localTracks.slice(0, 250)]
    for (const t of pool) {
      const alb = (t.album || '').trim()
      if (!alb || /descubrimiento|youtube|single|desconocido/i.test(alb)) continue
      const primaryArtist = extractPrimaryArtist(t.artist)
      const key = `${alb.toLowerCase()}::${primaryArtist.toLowerCase()}`
      if (!map.has(key)) {
        map.set(key, {
          id: key,
          title: alb,
          artist: primaryArtist,
          cover: t.cover || null,
          tracks: [t]
        })
      } else {
        const cur = map.get(key)
        if (!cur.cover && t.cover) cur.cover = t.cover
        cur.tracks.push(t)
      }
    }
    return [...map.values()].slice(0, 10)
  }, [history, favorites, localTracks])

  // Grilla 2×4 de accesos rápidos estilo Spotify (hasta 8 tarjetas equilibradas)
  const quickTiles = useMemo(() => {
    const tiles = [
      {
        id: 'favs',
        title: t('home_tile_liked'),
        kind: 'heart',
        onClick: () => onNavigateView('favorites'),
        onPlay: () => favorites.length && onPlayAll(favorites)
      },
      {
        id: 'discover',
        title: discover?.tracks?.length ? discover.title || t('home_tile_discover_default') : t('home_tile_spotify_playlist'),
        cover: discover?.cover || discover?.tracks?.[0]?.cover || null,
        kind: 'discover',
        onClick: () => onNavigateView('discover'),
        onPlay: () => discover?.tracks?.length && onPlayAll(discover.tracks)
      }
    ]

    // Añadir primer track o álbum reciente destacado
    const usedTitles = new Set(['canciones que te gustan', 'descubrimiento semanal'])
    for (const tr of recentTracks) {
      if (tiles.length >= 4) break
      const low = tr.title.toLowerCase()
      if (usedTitles.has(low)) continue
      usedTitles.add(low)
      tiles.push({
        id: `rec_${tr.id}`,
        title: tr.title,
        cover: tr.cover,
        track: tr,
        onClick: () => onPlayTrack(tr, recentTracks, recentTracks.indexOf(tr)),
        onPlay: () => onPlayTrack(tr, recentTracks, recentTracks.indexOf(tr))
      })
    }

    // Carpeta local principal
    if (folders[0]) {
      tiles.push({
        id: `folder_${folders[0].id}`,
        title: folders[0].name,
        badge: `${folders[0].track_count}`,
        kind: 'folder',
        cover: folders[0].sample_cover,
        onClick: () => onSelectFolder(folders[0]),
        onPlay: () => onSelectFolder(folders[0])
      })
    }

    // Álbum reciente
    for (const alb of recentAlbums) {
      if (tiles.length >= 6) break
      const low = alb.title.toLowerCase()
      if (usedTitles.has(low)) continue
      usedTitles.add(low)
      tiles.push({
        id: `alb_${alb.id}`,
        title: alb.title,
        cover: alb.cover,
        onClick: () => onAlbumClick?.(alb),
        onPlay: () => alb.tracks?.length && onPlayAll(alb.tracks)
      })
    }

    // Descargas Offline
    tiles.push({
      id: 'downloads',
      title: t('home_tile_downloads'),
      kind: 'download',
      onClick: () => onNavigateView('downloads'),
      onPlay: () => downloads.length && onPlayAll(downloads)
    })

    // Artista frecuente para cerrar las 8 tarjetas
    for (const art of frequentArtists) {
      if (tiles.length >= 8) break
      const low = art.name.toLowerCase()
      if (usedTitles.has(low)) continue
      usedTitles.add(low)
      tiles.push({
        id: `art_${art.name}`,
        title: art.name,
        cover: art.cover,
        onClick: () => onArtistClick?.(art.name),
        onPlay: () => onArtistClick?.(art.name)
      })
    }

    return tiles.slice(0, 8)
  }, [
    discover,
    favorites,
    recentTracks,
    folders,
    recentAlbums,
    downloads,
    frequentArtists,
    onNavigateView,
    onSelectFolder,
    onPlayAll,
    onPlayTrack,
    onArtistClick,
    onAlbumClick,
    t
  ])

  const showQuick = filter === 'all' || filter === 'music'
  const showRecent = filter === 'all' || filter === 'music'
  const showFavShelf = filter === 'favorites'
  const showArtists = filter === 'all' || filter === 'artists'
  const showAlbums = filter === 'albums'

  return (
    <div className="sh-animate-view flex flex-col gap-5 pb-4">
      {/* Chips de filtro superiores estilo Spotify en Liquid Glass */}
      <div className="flex flex-wrap items-center gap-2">
        {homeFilters.map((f) => {
          const active = filter === f.id
          return (
            <button
              key={f.id}
              type="button"
              onClick={() => setFilter(f.id)}
              className={`px-4 py-[6px] rounded-full text-[12.5px] font-bold cursor-pointer transition-all duration-200 border ${
                active
                  ? 'sh-nav-active border-white/80'
                  : 'bg-white/[0.13] hover:bg-white/[0.22] border-white/30 text-white/90'
              }`}
            >
              {f.label}
            </button>
          )
        })}
      </div>

      {/* Grilla 2×4 de Accesos Rápidos (Spotify Liquid Gel) */}
      {showQuick && (
        <section className="grid grid-cols-2 xl:grid-cols-4 gap-2.5">
          {quickTiles.map((tile) => (
            <div
              key={tile.id}
              role="button"
              tabIndex={0}
              title={tile.title}
              onClick={(e) => {
                if (e.detail > 0) e.currentTarget.blur()
                tile.onClick?.()
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault()
                  tile.onClick?.()
                }
              }}
              onMouseEnter={() => tile.track?.is_online && onPrewarm?.(tile.track)}
              onMouseLeave={() => tile.track?.is_online && onCancelPrewarm?.()}
              className="group relative h-[54px] rounded-[14px] overflow-hidden flex items-center gap-2.5 pr-3 bg-white/[0.12] hover:bg-white/[0.22] border border-white/26 hover:border-white/46 transition-all duration-200 cursor-pointer shadow-[inset_0_1px_0_rgba(255,255,255,0.4)]"
            >
              <div className="w-[54px] h-[54px] shrink-0 overflow-hidden flex items-center justify-center">
                {tile.kind === 'heart' ? (
                  <div
                    className="w-full h-full flex items-center justify-center"
                    style={{ background: 'linear-gradient(135deg, #6366f1 0%, #38bdf8 60%, #a5f3fc 100%)' }}
                  >
                    <HeartIcon size={20} solidWhite />
                  </div>
                ) : tile.kind === 'download' ? (
                  <div
                    className="w-full h-full flex items-center justify-center text-white"
                    style={{ background: 'linear-gradient(135deg, #059669 0%, #34d399 100%)' }}
                  >
                    <DownloadIcon size={20} />
                  </div>
                ) : tile.kind === 'folder' && !tile.cover ? (
                  <div
                    className="w-full h-full flex flex-col items-center justify-center text-white"
                    style={{ background: 'linear-gradient(135deg, #0284c7 0%, #2dd4bf 100%)' }}
                  >
                    <FolderIcon size={18} />
                    {tile.badge && <span className="text-[9px] font-mono font-extrabold mt-0.5">{tile.badge}</span>}
                  </div>
                ) : tile.cover ? (
                  <img
                    src={tile.cover}
                    alt=""
                    loading="lazy"
                    referrerPolicy="no-referrer"
                    className="w-full h-full object-cover"
                  />
                ) : (
                  <div
                    className="w-full h-full flex items-center justify-center text-white/85"
                    style={{ background: 'linear-gradient(135deg, #38bdf8 0%, #818cf8 100%)' }}
                  >
                    <MusicNoteIcon size={18} />
                  </div>
                )}
              </div>

              <span className="text-[12.5px] font-extrabold text-white leading-tight line-clamp-2 flex-1 min-w-0 pr-1">
                {tile.title}
              </span>
            </div>
          ))}
        </section>
      )}

      {/* Estantería: Vuelve a escuchar */}
      {showRecent && (
        <section className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <h2 className="text-[18px] font-black tracking-[-0.02em] text-white">
              {t('home_section_recent')}
            </h2>
            <button
              type="button"
              onClick={() => onNavigateView('history')}
              className="text-[12px] font-bold text-white/70 hover:text-white bg-transparent border-none cursor-pointer transition-colors"
            >
              {t('home_show_all')}
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
            {recentTracks.slice(0, filter === 'music' ? 10 : 5).map((tr, idx) => {
              const isCur = currentTrack?.id === tr.id
              return (
                <div
                  key={`${tr.id}_${idx}`}
                  role="button"
                  tabIndex={0}
                  onClick={(e) => {
                    if (e.detail > 0) e.currentTarget.blur()
                    onPlayTrack(tr, recentTracks, idx)
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault()
                      onPlayTrack(tr, recentTracks, idx)
                    }
                  }}
                  onMouseEnter={() => tr.is_online && onPrewarm?.(tr)}
                  onMouseLeave={() => tr.is_online && onCancelPrewarm?.()}
                  className={`group p-2.5 rounded-[18px] border transition-all duration-200 cursor-pointer flex flex-col gap-2.5 ${
                    isCur
                      ? 'bg-white/[0.22] border-white/55 shadow-[inset_0_1px_0_rgba(255,255,255,0.65)]'
                      : 'bg-white/[0.09] hover:bg-white/[0.17] border-white/22 hover:border-white/42'
                  }`}
                >
                  <div className="relative aspect-square w-full rounded-[13px] overflow-hidden border border-white/28 shadow-[0_10px_22px_rgba(0,12,34,0.34)]">
                    {tr.cover ? (
                      <img
                        src={tr.cover}
                        alt=""
                        loading="lazy"
                        referrerPolicy="no-referrer"
                        className="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105"
                      />
                    ) : (
                      <div
                        className="w-full h-full flex items-center justify-center text-white/80"
                        style={{ background: 'linear-gradient(135deg, #38bdf8, #818cf8, #f472b6)' }}
                      >
                        <MusicNoteIcon size={28} />
                      </div>
                    )}
                  </div>
                  <div className="min-w-0">
                    <p title={tr.title} className="text-[13px] font-extrabold text-white truncate leading-snug">
                      {tr.title}
                    </p>
                    <button
                      type="button"
                      title={tr.artist}
                      onClick={(e) => {
                        e.stopPropagation()
                        tr.artist && onArtistClick?.(tr.artist)
                      }}
                      className="text-[11.5px] text-white/75 hover:text-[#7DD3FC] truncate block max-w-full bg-transparent border-none text-left cursor-pointer mt-0.5 transition-colors"
                    >
                      {tr.artist}
                    </button>
                  </div>
                </div>
              )
            })}
          </div>
        </section>
      )}

      {/* Filtro Favoritos directo en Inicio */}
      {showFavShelf && (
        <section className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <h2 className="text-[18px] font-black tracking-[-0.02em] text-white">
              {t('home_section_liked_count', { count: favorites.length })}
            </h2>
            <button
              type="button"
              onClick={() => onNavigateView('favorites')}
              className="text-[12px] font-bold text-white/70 hover:text-white bg-transparent border-none cursor-pointer"
            >
              {t('home_view_full_list')}
            </button>
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
            {favorites.slice(0, 15).map((tr, idx) => (
              <div
                key={`fav_${tr.id}_${idx}`}
                onClick={() => onPlayTrack(tr, favorites, idx)}
                onMouseEnter={() => tr.is_online && onPrewarm?.(tr)}
                onMouseLeave={() => tr.is_online && onCancelPrewarm?.()}
                className="group p-2.5 rounded-[18px] bg-white/[0.09] hover:bg-white/[0.17] border border-white/22 hover:border-white/42 transition-all cursor-pointer flex flex-col gap-2"
              >
                <div className="relative aspect-square w-full rounded-[13px] overflow-hidden border border-white/28">
                  {tr.cover ? (
                    <img src={tr.cover} alt="" loading="lazy" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
                  ) : (
                    <div className="w-full h-full bg-gradient-to-br from-sky-400 to-pink-500 flex items-center justify-center text-white">
                      <MusicNoteIcon size={26} />
                    </div>
                  )}
                </div>
                <p className="text-[13px] font-extrabold text-white truncate">{tr.title}</p>
                <p className="text-[11.5px] text-white/65 truncate -mt-1">{tr.artist}</p>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Estantería circular: Tus artistas frecuentes */}
      {showArtists && frequentArtists.length > 0 && (
        <section className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <h2 className="text-[18px] font-black tracking-[-0.02em] text-white">
              {t('home_section_artists')}
            </h2>
            <button
              type="button"
              onClick={() => onNavigateView('artists')}
              className="text-[12px] font-bold text-white/70 hover:text-white bg-transparent border-none cursor-pointer transition-colors"
            >
              {t('home_view_all')}
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
            {frequentArtists.slice(0, filter === 'artists' ? 10 : 5).map((art) => (
              <button
                key={art.name}
                type="button"
                onClick={() => onArtistClick?.(art.name)}
                className="group p-3.5 rounded-[18px] bg-white/[0.09] hover:bg-white/[0.17] border border-white/22 hover:border-white/44 transition-all cursor-pointer flex flex-col items-center text-center gap-2.5"
              >
                <div className="w-[86px] h-[86px] rounded-full overflow-hidden border-[1.5px] border-white/45 shadow-[0_12px_24px_rgba(0,12,34,0.38)] transition-transform duration-300 group-hover:scale-105">
                  {art.cover ? (
                    <img
                      src={art.cover}
                      alt={art.name}
                      loading="lazy"
                      referrerPolicy="no-referrer"
                      className="w-full h-full object-cover"
                    />
                  ) : (
                    <div
                      className="w-full h-full flex items-center justify-center text-2xl font-black text-white"
                      style={{ background: 'linear-gradient(135deg, #38bdf8, #a855f7, #f472b6)' }}
                    >
                      {art.name.slice(0, 1).toUpperCase()}
                    </div>
                  )}
                </div>
                <div className="min-w-0 w-full">
                  <p className="text-[13px] font-extrabold text-white truncate">{art.name}</p>
                  <p className="text-[11px] text-white/62 mt-0.5">{t('home_label_artist')}</p>
                </div>
              </button>
            ))}
          </div>
        </section>
      )}

      {/* Filtro Álbumes directo en Inicio */}
      {showAlbums && (
        <section className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <h2 className="text-[18px] font-black tracking-[-0.02em] text-white">
              {t('home_section_albums')}
            </h2>
            <button
              type="button"
              onClick={() => onNavigateView('albums')}
              className="text-[12px] font-bold text-white/70 hover:text-white bg-transparent border-none cursor-pointer"
            >
              {t('home_view_all')}
            </button>
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
            {recentAlbums.map((alb) => (
              <div
                key={alb.id}
                onClick={() => onAlbumClick?.(alb)}
                className="group p-2.5 rounded-[18px] bg-white/[0.09] hover:bg-white/[0.17] border border-white/22 hover:border-white/42 transition-all cursor-pointer flex flex-col gap-2"
              >
                <div className="aspect-square w-full rounded-[13px] overflow-hidden border border-white/28">
                  {alb.cover ? (
                    <img src={alb.cover} alt="" loading="lazy" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
                  ) : (
                    <div className="w-full h-full bg-gradient-to-br from-indigo-500 to-sky-400 flex items-center justify-center text-white">
                      <MusicNoteIcon size={26} />
                    </div>
                  )}
                </div>
                <p className="text-[13px] font-extrabold text-white truncate">{alb.title}</p>
                <p className="text-[11.5px] text-white/65 truncate -mt-1">{alb.artist}</p>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  )
}
