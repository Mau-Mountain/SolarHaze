import React from 'react'
import { useI18n } from '../i18n'
import {
  HomeIcon,
  SparkleIcon,
  MusicNoteIcon,
  HeartIcon,
  ArtistUserIcon,
  AlbumDiscIcon,
  ClockIcon,
  DownloadIcon,
  FolderIcon,
  RefreshIcon,
  PlusIcon
} from './SolarIcons'

export default function SidebarNav({
  activeView,
  selectedFolderId,
  onSelectView,
  onSelectFolder,
  folders = [],
  onAddFolder,
  onRescanFolders,
  isScanning,
  counts = {}
}) {
  const { t } = useI18n()
  const navItems = [
    { id: 'home', label: t('sb_home'), icon: (act) => <HomeIcon size={16} filled={act} /> },
    { id: 'discover', label: t('sb_discover'), icon: () => <SparkleIcon size={16} /> },
    { id: 'library', label: t('sb_songs'), count: counts.local, icon: () => <MusicNoteIcon size={16} /> },
    { id: 'favorites', label: t('sb_favorites'), count: counts.favorites, icon: () => <HeartIcon size={15} active={false} solidWhite={false} /> },
    { id: 'artists', label: t('sb_artists'), icon: () => <ArtistUserIcon size={16} /> },
    { id: 'albums', label: t('sb_albums'), icon: () => <AlbumDiscIcon size={16} /> },
    { id: 'history', label: t('sb_history'), icon: () => <ClockIcon size={16} /> },
    { id: 'downloads', label: t('sb_downloads'), count: counts.downloads, icon: () => <DownloadIcon size={15} /> }
  ]

  return (
    <aside className="sh-glass-panel w-[212px] shrink-0 flex flex-col px-[10px] py-[13px] gap-[4px] overflow-hidden">
      <nav className="flex flex-col gap-[3px]">
        {navItems.map((item) => {
          const isActive = activeView === item.id && !selectedFolderId
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectView(item.id)}
              className={`w-full px-[12px] py-[8px] text-[13px] text-left flex items-center justify-between transition-all duration-200 cursor-pointer border-none ${
                isActive
                  ? 'sh-nav-active rounded-[12px]'
                  : 'rounded-[10px] bg-transparent text-white/86 hover:bg-white/12 hover:text-white font-medium'
              }`}
            >
              <span className="flex items-center gap-2.5 min-w-0">
                <span className={`shrink-0 flex items-center ${isActive ? 'text-[#0b2447]' : 'text-white/75'}`}>
                  {item.icon(isActive)}
                </span>
                <span className="truncate">{item.label}</span>
              </span>
              {typeof item.count === 'number' && item.count > 0 && (
                <span
                  className={`text-[11px] font-mono ml-2 ${
                    isActive ? 'text-[#0b2447]/75 font-bold' : 'text-white/55'
                  }`}
                >
                  {item.count}
                </span>
              )}
            </button>
          )
        })}
      </nav>

      {/* Sección CARPETAS con íconos SVG limpios */}
      <div className="mt-2.5 pt-2.5 border-t border-white/15 flex-1 min-h-0 flex flex-col">
        <div className="flex items-center justify-between px-[10px] mb-2">
          <span className="text-[10px] font-bold tracking-[0.12em] uppercase text-white/55">
            {t('sb_folders')}
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={onRescanFolders}
              disabled={isScanning}
              title={t('sb_rescan_folders')}
              aria-label={t('sb_rescan_folders')}
              className="w-5 h-5 rounded-full bg-white/10 hover:bg-white/24 text-white/85 flex items-center justify-center cursor-pointer border-none disabled:opacity-40"
            >
              <span className={isScanning ? 'animate-spin inline-flex' : 'inline-flex'}>
                <RefreshIcon size={11} />
              </span>
            </button>
            <button
              type="button"
              onClick={onAddFolder}
              title={t('sb_add_folder_title')}
              aria-label={t('sb_add_folder_title')}
              className="w-5 h-5 rounded-full bg-white/14 hover:bg-white/28 text-white flex items-center justify-center cursor-pointer border-none"
            >
              <PlusIcon size={11} />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto flex flex-col gap-1.5">
          {folders.length === 0 ? (
            <button
              type="button"
              onClick={onAddFolder}
              className="px-3 py-2.5 rounded-[10px] border border-dashed border-white/25 bg-white/5 hover:bg-white/12 text-[11.5px] text-white/75 text-left cursor-pointer flex items-center gap-2"
            >
              <PlusIcon size={12} />
              <span>{t('sb_add_local_folder')}</span>
            </button>
          ) : (
            folders.map((folder) => {
              const active = activeView === 'folder' && selectedFolderId === folder.id
              return (
                <button
                  key={folder.id}
                  type="button"
                  onClick={() => onSelectFolder(folder)}
                  className={`w-full px-[11px] py-[8.5px] rounded-[11px] text-left flex items-center justify-between gap-2 text-[12px] font-bold transition-all cursor-pointer border-none ${
                    active
                      ? 'sh-nav-active'
                      : 'bg-white/[0.08] hover:bg-white/[0.16] text-white/92'
                  }`}
                >
                  <span className="flex items-center gap-2 min-w-0">
                    <span className={`shrink-0 ${active ? 'text-[#0b2447]' : 'text-white/70'}`}>
                      <FolderIcon size={14} />
                    </span>
                    <span className="truncate">{folder.name}</span>
                  </span>
                  <span className={`font-mono text-[11px] shrink-0 ${active ? 'text-[#0b2447]/80' : 'text-white/65'}`}>
                    {folder.track_count}
                  </span>
                </button>
              )
            })
          )}
        </div>
      </div>
    </aside>
  )
}
