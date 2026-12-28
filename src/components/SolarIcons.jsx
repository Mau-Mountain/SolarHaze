import React from 'react'

/**
 * SolarIcons.jsx — Biblioteca completa 100% SVG vectorial para SolarHaze (CERO emojis).
 */

export const PlayIcon = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M8 5.6c0-1.08 1.18-1.74 2.1-1.18l9.1 5.48c.9.54.9 1.86 0 2.4l-9.1 5.48c-.92.56-2.1-.1-2.1-1.18V5.6z"
      fill="currentColor"
    />
  </svg>
)

export const PauseIcon = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="6.5" y="5" width="3.8" height="14" rx="1.9" fill="currentColor" />
    <rect x="13.7" y="5" width="3.8" height="14" rx="1.9" fill="currentColor" />
  </svg>
)

export const PrevIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="5" y="5.5" width="2.4" height="13" rx="1.2" fill="currentColor" />
    <path d="M18.2 6.5c0-.98-1.08-1.58-1.92-1.07l-7.2 4.42c-.78.48-.78 1.62 0 2.1l7.2 4.42c.84.51 1.92-.09 1.92-1.07V6.5z" fill="currentColor" />
  </svg>
)

export const NextIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="16.6" y="5.5" width="2.4" height="13" rx="1.2" fill="currentColor" />
    <path d="M5.8 6.5c0-.98 1.08-1.58 1.92-1.07l7.2 4.42c.78.48.78 1.62 0 2.1l-7.2 4.42c-.84.51-1.92-.09-1.92-1.07V6.5z" fill="currentColor" />
  </svg>
)

export const ShuffleIcon = ({ active = false, size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M3.5 7.5h3.6c1.2 0 2.2.6 2.9 1.6l3.4 5.8c.7 1 1.8 1.6 3 1.6H20m0 0l-2.6-2.6M20 16.5l-2.6 2.6M20 7.5h-3.4c-1.2 0-2.2.6-2.9 1.6l-3.4 5.8c-.7 1-1.8 1.6-3 1.6H3.5M20 7.5l-2.6-2.6M20 7.5l-2.6 2.6"
      stroke={active ? '#7DD3FC' : 'currentColor'}
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
)

export const RepeatIcon = ({ mode = 'off', size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M17 4.5l3 3-3 3M4 11V9.5A2 2 0 0 1 6 7.5h14M7 19.5l-3-3 3-3M20 13v1.5a2 2 0 0 1-2 2H4"
      stroke={mode !== 'off' ? '#7DD3FC' : 'currentColor'}
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    {mode === 'one' && <circle cx="12" cy="12" r="2.6" fill="#7DD3FC" />}
  </svg>
)

export const HeartIcon = ({ active = false, size = 16, solidWhite = false }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M12 20.4s-7.4-4.7-7.4-10.1a4.2 4.2 0 0 1 7.4-2.6 4.2 4.2 0 0 1 7.4 2.6c0 5.4-7.4 10.1-7.4 10.1z"
      fill={solidWhite ? '#ffffff' : active ? '#FF5E7E' : 'none'}
      stroke={solidWhite ? '#ffffff' : active ? '#FF5E7E' : 'currentColor'}
      strokeWidth="1.9"
      strokeLinejoin="round"
    />
  </svg>
)

export const DownloadIcon = ({ downloaded = false, spinning = false, size = 16 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    className={spinning ? 'animate-pulse' : ''}
  >
    {downloaded ? (
      <path
        d="M5 12.8l4.4 4.4L19 7.5"
        stroke="#4ADE80"
        strokeWidth="2.3"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    ) : (
      <path
        d="M12 4.5v10.5m0 0l-4-4m4 4l4-4M5.5 19.5h13"
        stroke="currentColor"
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    )}
  </svg>
)

export const SearchIcon = ({ size = 15, color = '#7DD3FC' }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="10.5" cy="10.5" r="6.5" stroke={color} strokeWidth="2.1" />
    <path d="M15.6 15.6L20.5 20.5" stroke={color} strokeWidth="2.2" strokeLinecap="round" />
  </svg>
)

export const VolumeIcon = ({ muted = false, size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M4.5 9.5h3.8l4.7-4v13l-4.7-4H4.5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z" fill="currentColor" />
    {muted ? (
      <path d="M16.5 9.5l4 5m0-5l-4 5" stroke="#FF5E7E" strokeWidth="2" strokeLinecap="round" />
    ) : (
      <path d="M16.2 8.8a4.5 4.5 0 0 1 0 6.4M18.8 6.4a8 8 0 0 1 0 11.2" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" />
    )}
  </svg>
)

export const RefreshIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M20 12a8 8 0 1 1-2.3-5.6L20 8.5M20 4v4.5h-4.5"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
)

export const HomeIcon = ({ size = 17, filled = false }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M3.5 10.6L12 3.8l8.5 6.8v8.4a1.5 1.5 0 0 1-1.5 1.5h-4.5v-5.5a1.5 1.5 0 0 0-1.5-1.5h-2a1.5 1.5 0 0 0-1.5 1.5v5.5H5A1.5 1.5 0 0 1 3.5 19v-8.4z"
      fill={filled ? 'currentColor' : 'none'}
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinejoin="round"
    />
  </svg>
)

export const SparkleIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M12 3.2l2.1 5.6 5.7 2.1-5.7 2.1-2.1 5.8-2.1-5.8-5.7-2.1 5.7-2.1L12 3.2z"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinejoin="round"
    />
  </svg>
)

export const MusicNoteIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M9 18V6l11-2v12" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" />
    <circle cx="6.5" cy="18" r="2.6" stroke="currentColor" strokeWidth="1.85" />
    <circle cx="17.5" cy="16" r="2.6" stroke="currentColor" strokeWidth="1.85" />
  </svg>
)

export const ArtistUserIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="8.2" r="3.8" stroke="currentColor" strokeWidth="1.85" />
    <path d="M5 19.5c1.2-3.4 4-5 7-5s5.8 1.6 7 5" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" />
  </svg>
)

export const AlbumDiscIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="8.5" stroke="currentColor" strokeWidth="1.85" />
    <circle cx="12" cy="12" r="2.6" stroke="currentColor" strokeWidth="1.85" />
  </svg>
)

export const ClockIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="8.5" stroke="currentColor" strokeWidth="1.85" />
    <path d="M12 7.5V12l3.2 2" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const TopChartIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M4.5 18.5V13M10 18.5V8.5M15.5 18.5V11M20 18.5V5.5" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
  </svg>
)

export const SettingsGearIcon = ({ size = 17 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="3.2" stroke="currentColor" strokeWidth="1.85" />
    <path
      d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"
      stroke="currentColor"
      strokeWidth="1.65"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
)

export const ChevronLeftIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M14.5 6.5L9 12l5.5 5.5" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const ChevronRightIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M9.5 6.5L15 12l-5.5 5.5" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const FilterLinesIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M4 7h16M7 12h10M10 17h4" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
  </svg>
)

export const LyricsLinesIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M4 7h16M4 12h11M4 17h14" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
  </svg>
)

export const TranslateIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M4 6h10M9 4v2m-3.5 0c.5 3.6 2.8 6.5 6.5 8.2M12.5 6c-1 3.7-3.5 6.8-7.5 8.5" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" />
    <path d="M13.5 19.5l3.2-8.2 3.3 8.2M14.6 17h4.3" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const PhoneIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="6.5" y="2.8" width="11" height="18.4" rx="2.4" stroke="currentColor" strokeWidth="1.85" />
    <circle cx="12" cy="17.8" r="0.9" fill="currentColor" />
  </svg>
)

export const ShieldLockIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M12 3l7 3v5c0 4.6-3 8.5-7 10-4-1.5-7-5.4-7-10V6l7-3z" stroke="currentColor" strokeWidth="1.9" strokeLinejoin="round" />
    <path d="M9.2 12l1.9 1.9 3.8-3.8" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const CopyIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="9" y="9" width="11" height="11" rx="2" stroke="currentColor" strokeWidth="1.85" />
    <path d="M5 15H4a1.5 1.5 0 0 1-1.5-1.5v-9A1.5 1.5 0 0 1 4 3h9A1.5 1.5 0 0 1 14.5 4.5V6" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" />
  </svg>
)

export const CheckIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M5 12.8l4.4 4.4L19 7.5" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const CloseIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M6 6l12 12M18 6L6 18" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
  </svg>
)

export const FolderIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M3.5 7.5a2 2 0 0 1 2-2h4.2l2 2h6.8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-10z" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round" />
  </svg>
)

export const PlusIcon = ({ size = 13 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M12 5v14M5 12h14" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
  </svg>
)

/* Controles de ventana estilo Windows 11 nativo (nítidos y grandes) */
export const WinMinimizeIcon = () => (
  <svg width="13" height="13" viewBox="0 0 12 12" fill="none">
    <path d="M1 6h10" stroke="currentColor" strokeWidth="1.35" strokeLinecap="round" />
  </svg>
)

export const WinMaximizeIcon = () => (
  <svg width="13" height="13" viewBox="0 0 12 12" fill="none">
    <rect x="1.5" y="1.5" width="9" height="9" rx="1.6" stroke="currentColor" strokeWidth="1.35" />
  </svg>
)

export const WinRestoreIcon = () => (
  <svg width="13" height="13" viewBox="0 0 12 12" fill="none">
    <rect x="1.3" y="3.3" width="7.4" height="7.4" rx="1.4" stroke="currentColor" strokeWidth="1.3" />
    <path d="M3.6 3.3V2.5A1.2 1.2 0 0 1 4.8 1.3h4.7a1.2 1.2 0 0 1 1.2 1.2v4.7a1.2 1.2 0 0 1-1.2 1.2h-.8" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
  </svg>
)

export const WinCloseIcon = () => (
  <svg width="13" height="13" viewBox="0 0 12 12" fill="none">
    <path d="M2 2l8 8M10 2l-8 8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
)

export const DiscordIcon = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor">
    <path d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
  </svg>
)

export const HeadphonesIcon = ({ size = 13 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M4 13v-1a8 8 0 0 1 16 0v1" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
    <rect x="3" y="13" width="4" height="6.5" rx="1.8" stroke="currentColor" strokeWidth="1.9" />
    <rect x="17" y="13" width="4" height="6.5" rx="1.8" stroke="currentColor" strokeWidth="1.9" />
  </svg>
)

export const ChevronDownIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M6.5 9.5L12 15l5.5-5.5" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const ActivityIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M3 12h4l2.4-6.5L14 18.5 16.6 12H21"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
)

export const CheckCircleIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.9" />
    <path d="M8.5 12.4l2.4 2.4 4.8-5" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const AlertTriangleIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M10.4 4.6L2.8 17.8A1.8 1.8 0 0 0 4.4 20.5h15.2a1.8 1.8 0 0 0 1.6-2.7L13.6 4.6a1.8 1.8 0 0 0-3.2 0z"
      stroke="currentColor"
      strokeWidth="1.85"
      strokeLinejoin="round"
    />
    <path d="M12 9.5v4.5" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
    <circle cx="12" cy="17" r="1" fill="currentColor" />
  </svg>
)

export const XCircleIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.9" />
    <path d="M9.2 9.2l5.6 5.6m0-5.6l-5.6 5.6" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
  </svg>
)

export const BellIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path
      d="M18 9a6 6 0 1 0-12 0c0 6-2.5 7.8-2.5 7.8h17S18 15 18 9z"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <path d="M10.2 20a2 2 0 0 0 3.6 0" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" />
  </svg>
)

export const ServerIcon = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="3.5" y="4" width="17" height="6.5" rx="2" stroke="currentColor" strokeWidth="1.85" />
    <rect x="3.5" y="13.5" width="17" height="6.5" rx="2" stroke="currentColor" strokeWidth="1.85" />
    <circle cx="7.5" cy="7.25" r="1" fill="currentColor" />
    <circle cx="7.5" cy="16.75" r="1" fill="currentColor" />
    <path d="M11 7.25h5.5M11 16.75h5.5" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
  </svg>
)

export const PowerIcon = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M12 3.5v7.5" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" />
    <path
      d="M7.2 6.8a7.5 7.5 0 1 0 9.6 0"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
    />
  </svg>
)
