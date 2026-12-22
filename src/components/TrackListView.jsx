import React, { useMemo, useState } from 'react'
import {
  PlayIcon,
  ShuffleIcon,
  RefreshIcon,
  HeartIcon,
  DownloadIcon,
  MusicNoteIcon
} from './SolarIcons'

function formatTime(sec) {
  if (!sec || isNaN(sec) || sec <= 0) return '--:--'
  const m = Math.floor(sec / 60)
  const s = Math.floor(sec % 60)
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

function padIndex(i) {
  const n = i + 1
  return n < 10 ? `0${n}` : String(n)
}

function TrackRow({
  track,
  index,
  isCurrent,
  isPlaying,
  isFavorite,
  isDownloaded,
  isDownloading,
  onPlay,
  onToggleFavorite,
  onDownload,
  onArtistClick,
  onPrewarm,
  onCancelPrewarm
}) {
  return (
    <div
      onClick={onPlay}
      onMouseEnter={() => track.is_online && onPrewarm?.(track)}
      onMouseLeave={() => track.is_online && onCancelPrewarm?.()}
      className={`sh-track-row group grid grid-cols-[38px_minmax(0,2fr)_minmax(110px,1.05fr)_56px_54px] items-center gap-3 px-[12px] py-[7px] cursor-pointer ${
        isCurrent ? 'active' : ''
      }`}
    >
      {/* Índice 01 / 02 o indicador cian activo */}
      <div className="flex items-center justify-center text-[12px] font-mono text-white/70">
        {isCurrent && isPlaying ? (
          <div className="flex items-end gap-[2px] h-3.5">
            <span className="sh-eq-bar" />
            <span className="sh-eq-bar" />
            <span className="sh-eq-bar" />
          </div>
        ) : isCurrent ? (
          <span className="text-[#7DD3FC] flex items-center">
            <PlayIcon size={13} />
          </span>
        ) : (
          <>
            <span className="group-hover:hidden">{padIndex(index)}</span>
            <span className="hidden group-hover:flex text-[#7DD3FC]">
              <PlayIcon size={13} />
            </span>
          </>
        )}
      </div>

      {/* Carátula 36px rounded-9 + Título + Artista */}
      <div className="flex items-center gap-[11px] min-w-0">
        <div
          className="w-[36px] h-[36px] rounded-[9px] overflow-hidden shrink-0"
          style={{ border: '1px solid rgba(255,255,255,0.28)' }}
        >
          {track.cover ? (
            <img
              src={track.cover}
              alt=""
              loading="lazy"
              referrerPolicy="no-referrer"
              className="w-full h-full object-cover"
            />
          ) : (
            <div className="w-full h-full bg-gradient-to-br from-sky-400 via-indigo-500 to-pink-500 flex items-center justify-center text-white">
              <MusicNoteIcon size={15} />
            </div>
          )}
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-bold text-white truncate leading-snug">
            {track.title}
          </p>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation()
              if (track.artist) onArtistClick?.(track.artist)
            }}
            className="text-[11.5px] text-white/65 hover:text-[#7DD3FC] truncate block max-w-full cursor-pointer bg-transparent border-none text-left transition-colors"
          >
            {track.artist}
          </button>
        </div>
      </div>

      {/* Álbum */}
      <div className="text-[12px] text-white/62 truncate">
        {track.album || '—'}
      </div>

      {/* Acciones sutiles (2 columnas fijas: Corazón siempre alineado + Descarga) */}
      <div className="grid grid-cols-2 items-center justify-items-center w-[56px]">
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation()
            onToggleFavorite?.(track)
          }}
          className={`w-[24px] h-[24px] flex items-center justify-center bg-transparent border-none cursor-pointer transition-all hover:scale-110 ${
            isFavorite ? 'opacity-100' : 'text-white/30 hover:text-white/90 opacity-60 group-hover:opacity-100'
          }`}
          title={isFavorite ? 'Quitar de favoritos' : 'Añadir a favoritos'}
        >
          <HeartIcon active={isFavorite} size={14} />
        </button>

        {track.is_online ? (
          <button
            type="button"
            disabled={isDownloading}
            onClick={(e) => {
              e.stopPropagation()
              onDownload?.(track)
            }}
            className={`w-[24px] h-[24px] flex items-center justify-center bg-transparent border-none cursor-pointer transition-all hover:scale-110 ${
              isDownloaded ? 'opacity-100' : 'text-white/30 hover:text-white/90 opacity-0 group-hover:opacity-100'
            }`}
            title={isDownloaded ? 'Descargada offline (0 ms)' : 'Descargar offline'}
          >
            <DownloadIcon downloaded={isDownloaded} spinning={isDownloading} size={14} />
          </button>
        ) : (
          <span className="w-[24px] h-[24px]" aria-hidden="true" />
        )}
      </div>

      {/* Duración */}
      <div className="text-right text-[12px] font-mono text-white/68">
        {formatTime(track.duration_seconds)}
      </div>
    </div>
  )
}

export default function TrackListView({
  mode,
  title,
  subtitle,
  stamp,
  stampRight,
  heroCover,
  tracks = [],
  searchBundle,
  searchQuery,
  isLoadingList,
  currentTrack,
  isPlaying,
  favoriteIds,
  isTrackFavorite,
  downloadedKeys,
  downloadingIds,
  onPlayTrack,
  onPlayAll,
  onShufflePlay,
  onRefreshDiscover,
  onToggleFavorite,
  onDownload,
  onArtistClick,
  onAlbumClick,
  onPrewarm,
  onCancelPrewarm,
  allLocalTracks = [],
  savedPlaylistUrl = '',
  onSavePlaylistUrl
}) {
  const [localFilter, setLocalFilter] = useState('')
  const [searchFilter, setSearchFilter] = useState('all')
  const [visibleLimit, setVisibleLimit] = useState(120)
  const [playlistInput, setPlaylistInput] = useState(savedPlaylistUrl || '')

  const isTrackDownloaded = (t) => {
    if (!t) return false
    if (t.is_download || !t.is_online) return true
    const key = `${(t.title || '').toLowerCase()}::${(t.artist || '').toLowerCase()}`
    return downloadedKeys?.has(key) || downloadedKeys?.has(t.id)
  }

  const directoryArtists = useMemo(() => {
    if (mode !== 'artists') return []
    const map = new Map()
    for (const t of allLocalTracks) {
      const name = t.artist || 'Artista Desconocido'
      const cur = map.get(name) || { name, count: 0, cover: t.cover }
      cur.count += 1
      if (!cur.cover && t.cover) cur.cover = t.cover
      map.set(name, cur)
    }
    return [...map.values()].sort((a, b) => b.count - a.count)
  }, [mode, allLocalTracks])

  const directoryAlbums = useMemo(() => {
    if (mode !== 'albums') return []
    const map = new Map()
    for (const t of allLocalTracks) {
      const alb = t.album || 'Sin Álbum'
      const key = `${alb}::${t.artist}`
      const cur = map.get(key) || { title: alb, artist: t.artist, count: 0, cover: t.cover, tracks: [] }
      cur.count += 1
      if (!cur.cover && t.cover) cur.cover = t.cover
      cur.tracks.push(t)
      map.set(key, cur)
    }
    return [...map.values()].sort((a, b) => b.count - a.count)
  }, [mode, allLocalTracks])

  const filteredTracks = useMemo(() => {
    const q = localFilter.trim().toLowerCase()
    if (!q) return tracks
    return tracks.filter(
      (t) =>
        t.title?.toLowerCase().includes(q) ||
        t.artist?.toLowerCase().includes(q) ||
        t.album?.toLowerCase().includes(q)
    )
  }, [tracks, localFilter])

  // VISTA: ARTISTAS
  if (mode === 'artists') {
    return (
      <div className="sh-animate-view flex flex-col gap-5 pb-4">
        <div>
          <span className="sh-stamp">BIBLIOTECA</span>
          <h1 className="text-[28px] font-black tracking-[-0.03em] text-white mt-1.5">
            Artistas ({directoryArtists.length})
          </h1>
          <p className="text-[12.5px] text-white/70 mt-0.5">
            Pulsa cualquier artista para ver su perfil completo, biografía y 30 canciones populares.
          </p>
        </div>

        <div className="grid grid-cols-[repeat(auto-fill,minmax(142px,1fr))] gap-3.5">
          {directoryArtists.slice(0, 80).map((art) => (
            <button
              key={art.name}
              type="button"
              onClick={() => onArtistClick?.(art.name)}
              className="group p-3.5 rounded-[20px] bg-white/[0.08] hover:bg-white/[0.16] border border-white/20 hover:border-white/48 flex flex-col items-center text-center gap-2.5 cursor-pointer transition-all hover:-translate-y-0.5"
            >
              <div className="w-[88px] h-[88px] rounded-full overflow-hidden border-[1.5px] border-white/60 shadow-lg">
                {art.cover ? (
                  <img src={art.cover} alt="" className="w-full h-full object-cover group-hover:scale-105 transition-transform" />
                ) : (
                  <div className="w-full h-full bg-gradient-to-br from-sky-400 via-indigo-500 to-pink-500 flex items-center justify-center text-2xl font-black text-white">
                    {art.name.slice(0, 1).toUpperCase()}
                  </div>
                )}
              </div>
              <div className="w-full">
                <p className="text-[12.5px] font-bold text-white truncate">{art.name}</p>
                <p className="text-[11px] text-white/60">{art.count} temas</p>
              </div>
            </button>
          ))}
        </div>
      </div>
    )
  }

  // VISTA: ÁLBUMES
  if (mode === 'albums') {
    return (
      <div className="sh-animate-view flex flex-col gap-5 pb-4">
        <div>
          <span className="sh-stamp">DISCOGRAFÍA</span>
          <h1 className="text-[28px] font-black tracking-[-0.03em] text-white mt-1.5">
            Álbumes ({directoryAlbums.length})
          </h1>
        </div>

        <div className="grid grid-cols-[repeat(auto-fill,minmax(154px,1fr))] gap-3.5">
          {directoryAlbums.slice(0, 80).map((alb) => (
            <button
              key={`${alb.title}::${alb.artist}`}
              type="button"
              onClick={() => onPlayTrack?.(alb.tracks[0], alb.tracks, 0)}
              className="group p-3 rounded-[20px] bg-white/[0.08] hover:bg-white/[0.16] border border-white/20 hover:border-white/48 flex flex-col text-left gap-2 cursor-pointer transition-all hover:-translate-y-0.5"
            >
              <div className="w-full aspect-square rounded-[14px] overflow-hidden border border-white/30 relative">
                {alb.cover ? (
                  <img src={alb.cover} alt="" className="w-full h-full object-cover group-hover:scale-105 transition-transform" />
                ) : (
                  <div className="w-full h-full bg-gradient-to-br from-sky-400 via-indigo-500 to-pink-500 flex items-center justify-center text-white">
                    <MusicNoteIcon size={32} />
                  </div>
                )}
              </div>
              <div className="min-w-0 w-full">
                <p className="text-[12.5px] font-bold text-white truncate">{alb.title}</p>
                <p className="text-[11px] text-white/62 truncate">{alb.artist} · {alb.count}</p>
              </div>
            </button>
          ))}
        </div>
      </div>
    )
  }

  // VISTA: BÚSQUEDA HÍBRIDA
  if (mode === 'search') {
    const localList = searchBundle?.local_tracks || []
    const onlineList = searchBundle?.online_tracks || []
    const artistsList = searchBundle?.online_artists || []
    const albumsList = searchBundle?.online_albums || []

    const pills = [
      { id: 'all', label: 'Todo' },
      { id: 'songs', label: `Canciones (${localList.length + onlineList.length})` },
      { id: 'artists', label: `Artistas (${artistsList.length})` },
      { id: 'albums', label: `Álbumes (${albumsList.length})` }
    ]

    return (
      <div className="sh-animate-view flex flex-col gap-5 pb-4">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <span className="sh-stamp">BÚSQUEDA HÍBRIDA</span>
            <h1 className="text-[28px] font-black tracking-[-0.03em] text-white mt-1.5">
              Resultados: &ldquo;{searchQuery}&rdquo;
            </h1>
            <p className="text-[12px] text-white/70 mt-0.5">
              {localList.length} en tu biblioteca · {onlineList.length} online · {artistsList.length} artistas
            </p>
          </div>
          <div className="flex items-center gap-1 p-1 rounded-full bg-black/20 border border-white/24">
            {pills.map((p) => (
              <button
                key={p.id}
                type="button"
                onClick={() => setSearchFilter(p.id)}
                className={`px-3 py-1 rounded-full text-[11.5px] font-bold cursor-pointer border-none transition-all ${
                  searchFilter === p.id
                    ? 'sh-nav-active'
                    : 'bg-transparent text-white/80 hover:text-white'
                }`}
              >
                {p.label}
              </button>
            ))}
          </div>
        </div>

        {isLoadingList ? (
          <div className="py-16 flex flex-col items-center gap-3 text-white/75">
            <span className="w-7 h-7 rounded-full border-2 border-white/25 border-t-[#7DD3FC] animate-spin" />
            <span className="text-[13px] font-semibold">Buscando en biblioteca y YouTube Music...</span>
          </div>
        ) : (
          <>
            {(searchFilter === 'all' || searchFilter === 'artists') && artistsList.length > 0 && (
              <section>
                <h3 className="text-[11px] font-extrabold uppercase tracking-[0.14em] text-[#7DD3FC] mb-2.5">
                  Artistas
                </h3>
                <div className="grid grid-cols-[repeat(auto-fill,minmax(138px,1fr))] gap-3">
                  {artistsList.map((art) => (
                    <button
                      key={`${art.name}-${art.browse_id}`}
                      type="button"
                      onClick={() => onArtistClick?.(art.name)}
                      className="group p-3 rounded-[20px] bg-white/[0.08] hover:bg-white/[0.18] border border-white/22 hover:border-white/50 flex flex-col items-center text-center gap-2 cursor-pointer transition-all hover:-translate-y-0.5"
                    >
                      <div className="w-[74px] h-[74px] rounded-full overflow-hidden border-[1.5px] border-white/60 shadow-md">
                        {art.thumbnail ? (
                          <img src={art.thumbnail} alt="" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
                        ) : (
                          <div className="w-full h-full bg-gradient-to-br from-sky-400 to-pink-500 flex items-center justify-center text-lg font-black text-white">
                            {art.name.slice(0, 1)}
                          </div>
                        )}
                      </div>
                      <p className="text-[12.5px] font-bold text-white truncate w-full">{art.name}</p>
                      <span className="text-[10.5px] text-white/60">Artista</span>
                    </button>
                  ))}
                </div>
              </section>
            )}

            {(searchFilter === 'all' || searchFilter === 'albums') && albumsList.length > 0 && (
              <section>
                <h3 className="text-[11px] font-extrabold uppercase tracking-[0.14em] text-[#7DD3FC] mb-2.5">
                  Álbumes
                </h3>
                <div className="grid grid-cols-[repeat(auto-fill,minmax(142px,1fr))] gap-3">
                  {albumsList.map((alb) => (
                    <button
                      key={alb.id}
                      type="button"
                      onClick={() => onAlbumClick?.(alb)}
                      className="group p-2.5 rounded-[18px] bg-white/[0.08] hover:bg-white/[0.16] border border-white/22 hover:border-white/48 text-left cursor-pointer transition-all hover:-translate-y-0.5"
                    >
                      <div className="w-full aspect-square rounded-[12px] overflow-hidden border border-white/30 mb-2">
                        {alb.cover ? (
                          <img src={alb.cover} alt="" referrerPolicy="no-referrer" className="w-full h-full object-cover" />
                        ) : (
                          <div className="w-full h-full bg-gradient-to-br from-sky-400 to-indigo-500" />
                        )}
                      </div>
                      <p className="text-[12px] font-bold text-white truncate">{alb.title}</p>
                      <p className="text-[10.5px] text-white/62 truncate">
                        {alb.artist}{alb.year ? ` · ${alb.year}` : ''}
                      </p>
                    </button>
                  ))}
                </div>
              </section>
            )}

            {(searchFilter === 'all' || searchFilter === 'songs') && localList.length > 0 && (
              <section>
                <h3 className="text-[11px] font-extrabold uppercase tracking-[0.14em] text-emerald-300 mb-1.5">
                  En tu Biblioteca ({localList.length})
                </h3>
                <div className="flex flex-col gap-[3px]">
                  {localList.map((t, i) => (
                    <TrackRow
                      key={t.id}
                      track={t}
                      index={i}
                      isCurrent={currentTrack?.id === t.id}
                      isPlaying={isPlaying}
                      isFavorite={isTrackFavorite ? isTrackFavorite(t) : favoriteIds?.has(t.id)}
                      isDownloaded
                      onPlay={() => onPlayTrack(t, localList, i)}
                      onToggleFavorite={onToggleFavorite}
                      onArtistClick={onArtistClick}
                    />
                  ))}
                </div>
              </section>
            )}

            {(searchFilter === 'all' || searchFilter === 'songs') && onlineList.length > 0 && (
              <section>
                <h3 className="text-[11px] font-extrabold uppercase tracking-[0.14em] text-[#7DD3FC] mb-1.5">
                  Canciones Online ({onlineList.length})
                </h3>
                <div className="flex flex-col gap-[3px]">
                  {onlineList.map((t, i) => (
                    <TrackRow
                      key={t.id}
                      track={t}
                      index={i}
                      isCurrent={currentTrack?.id === t.id}
                      isPlaying={isPlaying}
                      isFavorite={isTrackFavorite ? isTrackFavorite(t) : favoriteIds?.has(t.id)}
                      isDownloaded={isTrackDownloaded(t)}
                      isDownloading={downloadingIds?.has(t.id)}
                      onPlay={() => onPlayTrack(t, onlineList, i)}
                      onToggleFavorite={onToggleFavorite}
                      onDownload={onDownload}
                      onArtistClick={onArtistClick}
                      onPrewarm={onPrewarm}
                      onCancelPrewarm={onCancelPrewarm}
                    />
                  ))}
                </div>
              </section>
            )}
          </>
        )}
      </div>
    )
  }

  // VISTA ESTÁNDAR (EXACTA AL BOCETO GRUPO 2: Hero integrado directamente sobre el cristal principal, SIN caja duplicada!)
  const shownTracks = filteredTracks.slice(0, visibleLimit)

  return (
    <div className="sh-animate-view flex flex-col gap-[14px] pb-4">
      {/* Hero integrado limpio e idéntico al boceto */}
      <div className="flex items-center gap-[18px] shrink-0">
        <div
          className="w-[104px] h-[104px] rounded-[20px] overflow-hidden shrink-0 flex items-end p-2.5"
          style={{
            background: 'linear-gradient(135deg, #ff006e 0%, #3a86ff 55%, #ffbe0b 100%)',
            border: '1.5px solid rgba(255,255,255,0.46)',
            boxShadow: '0 12px 28px rgba(0, 18, 46, 0.36)'
          }}
        >
          {heroCover ? (
            <img
              src={heroCover}
              alt=""
              referrerPolicy="no-referrer"
              className="w-full h-full object-cover -m-2.5 max-w-none"
              style={{ width: 'calc(100% + 20px)', height: 'calc(100% + 20px)' }}
            />
          ) : (
            <span className="font-black text-[9.5px] leading-[1.15] uppercase text-white drop-shadow">
              {title}
            </span>
          )}
        </div>

        <div className="flex-1 min-w-0">
          <div className="flex items-center gap-2 mb-[5px]">
            {stamp && <span className="sh-stamp">{stamp}</span>}
            {stampRight && (
              <span className="text-[11px] font-semibold tracking-wide text-white/75 uppercase">
                {stampRight}
              </span>
            )}
          </div>

          <h1 className="text-[30px] font-black tracking-[-0.03em] text-white leading-tight truncate">
            {title}
          </h1>

          <p className="text-[12.5px] text-white/80 mt-[3px] mb-[12px] truncate">
            {currentTrack && mode === 'discover' ? (
              <>
                Sonando: <strong className="text-white">{currentTrack.title}</strong> · {currentTrack.artist} · {tracks.length} temas
              </>
            ) : (
              subtitle || `${tracks.length} canciones`
            )}
          </p>

          <div className="flex flex-wrap items-center gap-[10px]">
            <button
              type="button"
              disabled={filteredTracks.length === 0}
              onClick={() => onPlayAll?.(filteredTracks)}
              title="Reproducir"
              className="sh-play-orb w-[44px] h-[44px] disabled:opacity-45"
            >
              <PlayIcon size={18} />
            </button>

            <button
              type="button"
              disabled={filteredTracks.length === 0}
              onClick={() => onShufflePlay?.(filteredTracks)}
              className="sh-pill-btn px-[15px] py-[7px] text-[12px] font-bold disabled:opacity-45"
            >
              <ShuffleIcon size={14} />
              <span>Aleatorio</span>
            </button>

            {mode === 'discover' && (
              <button
                type="button"
                onClick={() => onRefreshDiscover?.(null)}
                className="sh-pill-btn px-[15px] py-[7px] text-[12px] font-bold"
              >
                <RefreshIcon size={13} />
                <span>Actualizar</span>
              </button>
            )}

            {tracks.length > 20 && (
              <input
                type="text"
                value={localFilter}
                onChange={(e) => {
                  setLocalFilter(e.target.value)
                  setVisibleLimit(120)
                }}
                placeholder="Filtrar lista..."
                className="ml-auto px-3.5 py-1.5 rounded-full text-[12px] text-white placeholder:text-white/60 bg-black/20 border border-white/28 w-44"
              />
            )}
          </div>
        </div>
      </div>

      {/* Lista de canciones limpia y aireada */}
      {isLoadingList ? (
        <div className="py-16 flex flex-col items-center gap-3 text-white/75">
          <span className="w-7 h-7 rounded-full border-2 border-white/25 border-t-[#7DD3FC] animate-spin" />
          <span className="text-[13px] font-semibold">Cargando canciones...</span>
        </div>
      ) : shownTracks.length === 0 ? (
        mode === 'discover' && !localFilter.trim() ? (
          <div className="py-10 px-6 text-center rounded-[22px] bg-white/[0.07] border border-white/18 flex flex-col items-center gap-3.5 max-w-xl mx-auto">
            <span className="sh-stamp">SPOTIFY PLAYLIST</span>
            <p className="text-[17px] font-black text-white">Conecta cualquier playlist pública de Spotify</p>
            <p className="text-[12.5px] text-white/70 leading-relaxed max-w-md">
              Pega el enlace de tu <strong>Descubrimiento Semanal</strong> o cualquier playlist pública de Spotify. Se guardará en tu equipo para cargarse automáticamente.
            </p>
            <form
              onSubmit={(e) => {
                e.preventDefault()
                const clean = playlistInput.trim()
                if (clean) onSavePlaylistUrl?.(clean)
              }}
              className="w-full flex flex-col sm:flex-row gap-2 mt-1"
            >
              <input
                type="text"
                value={playlistInput}
                onChange={(e) => setPlaylistInput(e.target.value)}
                placeholder="https://open.spotify.com/playlist/..."
                className="flex-1 px-4 py-2.5 rounded-full text-[12.5px] bg-black/28 border border-white/25 text-white placeholder:text-white/50"
              />
              <button type="submit" className="sh-pill-btn px-5 py-2.5 text-[12px] font-bold justify-center">
                Guardar y cargar
              </button>
            </form>
            <p className="text-[11px] text-white/50">
              También puedes cambiar o quitar esta playlist en cualquier momento desde Ajustes.
            </p>
          </div>
        ) : (
          <div className="py-16 text-center rounded-[20px] bg-white/[0.06] border border-white/15">
            <p className="text-[15px] font-bold text-white/90">No hay pistas aquí todavía</p>
            <p className="text-[12px] text-white/60 mt-1">
              Explora Descubrimiento, busca online o añade una carpeta local.
            </p>
          </div>
        )
      ) : (
        <div className="flex flex-col gap-[3px]">
          {shownTracks.map((track, i) => (
            <TrackRow
              key={`${track.id}-${i}`}
              track={track}
              index={i}
              isCurrent={currentTrack?.id === track.id}
              isPlaying={isPlaying}
              isFavorite={isTrackFavorite ? isTrackFavorite(track) : favoriteIds?.has(track.id)}
              isDownloaded={isTrackDownloaded(track)}
              isDownloading={downloadingIds?.has(track.id)}
              onPlay={() => onPlayTrack(track, filteredTracks, i)}
              onToggleFavorite={onToggleFavorite}
              onDownload={onDownload}
              onArtistClick={onArtistClick}
              onPrewarm={onPrewarm}
              onCancelPrewarm={onCancelPrewarm}
            />
          ))}

          {filteredTracks.length > visibleLimit && (
            <button
              type="button"
              onClick={() => setVisibleLimit((v) => v + 150)}
              className="sh-pill-btn mx-auto mt-3 px-6 py-2 text-[12px] font-bold"
            >
              Mostrar más ({filteredTracks.length - visibleLimit} restantes)
            </button>
          )}
        </div>
      )}
    </div>
  )
}
