import React, { useEffect, useRef, useState } from 'react'
import SolarEmblem from './SolarEmblem'
import {
  SearchIcon,
  HomeIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  SettingsGearIcon,
  DownloadIcon,
  BellIcon,
  FilterLinesIcon,
  CloseIcon,
  WinMinimizeIcon,
  WinMaximizeIcon,
  WinRestoreIcon,
  WinCloseIcon
} from './SolarIcons'
import { solarApi } from '../api/solarApi'
import { useI18n } from '../i18n'

/**
 * Controles de ventana nativos estilo Windows 11 pegados arriba a la derecha (46×36 px, SVG nítido).
 */
export function NativeWindowControls() {
  const { t } = useI18n()
  const [maximized, setMaximized] = useState(false)

  useEffect(() => {
    let unlisten = null
    solarApi.isMaximized().then((m) => setMaximized(Boolean(m))).catch(() => {})
    solarApi
      .onWindowResize((m) => setMaximized(Boolean(m)))
      .then((fn) => {
        unlisten = fn
      })
      .catch(() => {})
    return () => {
      if (typeof unlisten === 'function') unlisten()
    }
  }, [])

  const handleToggleMax = async () => {
    const next = await solarApi.toggleMaximize()
    setMaximized(Boolean(next))
  }

  return (
    <div className="sh-no-drag fixed top-0 right-0 z-[150] flex items-center select-none">
      <button
        type="button"
        onClick={() => solarApi.minimize()}
        title={t('win_minimize')}
        aria-label={t('win_minimize')}
        className="w-[46px] h-[36px] flex items-center justify-center bg-transparent hover:bg-white/14 active:bg-white/22 text-white/90 hover:text-white border-none cursor-pointer transition-colors"
      >
        <WinMinimizeIcon />
      </button>
      <button
        type="button"
        onClick={handleToggleMax}
        title={maximized ? t('win_restore') : t('win_maximize')}
        aria-label={maximized ? t('win_restore') : t('win_maximize')}
        className="w-[46px] h-[36px] flex items-center justify-center bg-transparent hover:bg-white/14 active:bg-white/22 text-white/90 hover:text-white border-none cursor-pointer transition-colors"
      >
        {maximized ? <WinRestoreIcon /> : <WinMaximizeIcon />}
      </button>
      <button
        type="button"
        onClick={() => solarApi.close()}
        title={t('win_close')}
        aria-label={t('win_close')}
        className="w-[46px] h-[36px] flex items-center justify-center bg-transparent hover:bg-[#e81123] active:bg-[#c50f1f] text-white/90 hover:text-white border-none cursor-pointer transition-colors"
      >
        <WinCloseIcon />
      </button>
    </div>
  )
}

export default function TopPillBar({
  activeView,
  onGoHome,
  onOpenSettings,
  onOpenDiscover,
  canGoBack,
  canGoForward,
  onGoBack,
  onGoForward,
  searchQuery,
  onSearchChange,
  onSearchSubmit,
  isPlaying,
  updateInfo = null,
  updateNoticeOpen = false,
  updateProgress = null,
  isUpdatingApp = false,
  onTriggerUpdate,
  onOpenUpdateNotice
}) {
  const { t } = useI18n()
  const searchRef = useRef(null)

  const bindGlint = (ref) => ({
    onPointerMove: (e) => {
      const el = ref.current
      if (!el) return
      const r = el.getBoundingClientRect()
      el.style.setProperty('--mx', `${e.clientX - r.left}px`)
      el.style.setProperty('--my', `${e.clientY - r.top}px`)
      el.style.setProperty('--glint', '0.9')
    },
    onPointerLeave: () => {
      ref.current?.style.setProperty('--glint', '0')
    }
  })

  const handleDoubleClick = (e) => {
    // En Tauri v2, data-tauri-drag-region ya maneja arrastrar y doble clic para maximizar de forma nativa
    if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) return
    if (e.target.closest('.sh-no-drag')) return
    solarApi.toggleMaximize()
  }

  const isHome = activeView === 'home'
  const isSettings = activeView === 'settings'

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={handleDoubleClick}
      className="sh-drag h-[46px] shrink-0 grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-3 relative z-40"
    >
      {/* Izquierda: Emblema SolarHaze + Flechas Atrás / Adelante */}
      <div className="sh-no-drag flex items-center gap-2 justify-self-start">
        <SolarEmblem size={36} isPlaying={isPlaying} onClick={onGoHome} />
        <div className="flex items-center gap-1.5 ml-1">
          <button
            type="button"
            disabled={!canGoBack}
            onClick={onGoBack}
            title={t('nav_back')}
            aria-label={t('nav_back')}
            className="w-[32px] h-[32px] rounded-full bg-white/[0.11] hover:bg-white/[0.22] disabled:opacity-35 disabled:cursor-default border border-white/25 text-white flex items-center justify-center cursor-pointer transition-colors"
          >
            <ChevronLeftIcon size={15} />
          </button>
          <button
            type="button"
            disabled={!canGoForward}
            onClick={onGoForward}
            title={t('nav_forward')}
            aria-label={t('nav_forward')}
            className="w-[32px] h-[32px] rounded-full bg-white/[0.11] hover:bg-white/[0.22] disabled:opacity-35 disabled:cursor-default border border-white/25 text-white flex items-center justify-center cursor-pointer transition-colors"
          >
            <ChevronRightIcon size={15} />
          </button>
        </div>
      </div>

      {/* Centro: Botón circular Inicio + Barra de búsqueda estilo Spotify centrada */}
      <div className="sh-no-drag flex items-center gap-2.5 justify-self-center">
        <button
          type="button"
          onClick={onGoHome}
          title={t('nav_home')}
          aria-label={t('nav_home')}
          className={`w-[38px] h-[38px] rounded-full flex items-center justify-center border cursor-pointer transition-all duration-200 ${
            isHome
              ? 'sh-nav-active border-white/80'
              : 'bg-white/[0.16] hover:bg-white/[0.26] border-white/38 text-white'
          }`}
        >
          <HomeIcon size={18} filled={isHome} />
        </button>

        <form
          ref={searchRef}
          {...bindGlint(searchRef)}
          onSubmit={(e) => {
            e.preventDefault()
            onSearchSubmit?.(searchQuery)
          }}
          className="sh-liquid-capsule w-[clamp(210px,30vw,450px)] h-[38px] px-4 flex items-center gap-2.5"
        >
          <SearchIcon size={15} />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder={t('search_placeholder')}
            className="flex-1 bg-transparent border-none text-[13px] text-white placeholder:text-white/75 font-medium"
          />
          {searchQuery ? (
            <button
              type="button"
              onClick={() => onSearchChange('')}
              className="w-5 h-5 rounded-full bg-white/18 hover:bg-white/32 text-white flex items-center justify-center cursor-pointer border-none"
              title={t('search_clear')}
            >
              <CloseIcon size={11} />
            </button>
          ) : (
            <button
              type="button"
              onClick={onOpenDiscover}
              title={t('discover_explore')}
              className="pl-2.5 border-l border-white/20 text-white/72 hover:text-white bg-transparent border-t-0 border-r-0 border-b-0 flex items-center justify-center cursor-pointer transition-colors"
            >
              <FilterLinesIcon size={15} />
            </button>
          )}
        </form>
      </div>

      {/* Derecha: Notificación de nueva actualización (solo si el aviso flotante está cerrado) + Ajustes */}
      <div className="sh-no-drag flex items-center gap-2 justify-self-end mr-[136px]">
        {(updateInfo?.update_available || isUpdatingApp) && !updateNoticeOpen && (
          <button
            type="button"
            disabled={isUpdatingApp && !onOpenUpdateNotice}
            onClick={() => (onOpenUpdateNotice ? onOpenUpdateNotice() : onTriggerUpdate?.())}
            title={
              isUpdatingApp
                ? updateProgress?.message || t('update_pill_title_busy')
                : t('update_pill_title_ready', { version: updateInfo.latest_version })
            }
            className="h-[34px] px-2.5 lg:px-3 rounded-full flex items-center gap-1.5 text-[11px] lg:text-[11.5px] font-extrabold text-white cursor-pointer transition-all border border-emerald-300/60 bg-emerald-500/28 hover:bg-emerald-500/42 shadow-[0_0_16px_rgba(52,211,153,0.35)] disabled:opacity-80 shrink-0"
          >
            {isUpdatingApp ? (
              <DownloadIcon size={13} spinning />
            ) : (
              <span className="relative inline-flex items-center">
                <BellIcon size={13} />
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-300 animate-ping absolute -top-0.5 -right-0.5" />
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-300 absolute -top-0.5 -right-0.5" />
              </span>
            )}
            <span className="whitespace-nowrap">
              {isUpdatingApp ? (
                updateProgress?.stage === 'downloading'
                  ? t('update_pill_downloading', { pct: Math.round(updateProgress.percent || 0) })
                  : t('update_pill_installing')
              ) : (
                <>
                  <span className="hidden lg:inline">{t('update_pill_available', { version: updateInfo.latest_version })}</span>
                  <span className="lg:hidden">v{updateInfo.latest_version}</span>
                </>
              )}
            </span>
          </button>
        )}
        <button
          type="button"
          onClick={onOpenSettings}
          title={t('settings_title')}
          aria-label={t('settings_aria')}
          className={`relative w-[34px] h-[34px] rounded-full flex items-center justify-center border cursor-pointer transition-all ${
            isSettings
              ? 'sh-nav-active border-white/80'
              : 'bg-white/[0.12] hover:bg-white/[0.22] border-white/28 text-white/90 hover:text-white'
          }`}
        >
          <SettingsGearIcon size={17} />
        </button>
      </div>
    </header>
  )
}
