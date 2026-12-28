import React, { useMemo, useState } from 'react'
import { generateQrSvgData } from '../utils/qrSvg'
import { PhoneIcon, ShieldLockIcon, CopyIcon, CheckIcon, CloseIcon } from './SolarIcons'
import { useI18n } from '../i18n'

/**
 * MobileConnectModal — Panel QR en cristal líquido con:
 * - HTTPS Seguro (TLS 1.3 en https://solarhaze.local:5281 con candado verde)
 * - Certificado (1ª vez): QR directo a /seguro para instalar SolarHaze-CA.crt en 2 toques
 * - HTTP rápido (o IP directa si algún router bloquea mDNS)
 * 100% SVG, cero emojis.
 */
export default function MobileConnectModal({
  open,
  status,
  isStarting,
  onClose,
  onStart,
  onStop,
  onToggleRequireToken
}) {
  const { t } = useI18n()
  const [copied, setCopied] = useState(false)
  const [tab, setTab] = useState('https') // 'https' | 'cert' | 'http'
  const [useIp, setUseIp] = useState(false)

  const activeMode = status?.https_active ? tab : 'http'

  let activeUrl = ''
  let activeDisplay = ''
  if (status?.running) {
    if (activeMode === 'cert') {
      activeUrl = status.cert_setup_url || status.mdns_url || status.url
      activeDisplay = `http://${useIp || !status.mdns_active ? status.lan_ip : status.mdns_host}:${status.port}/seguro`
      if (useIp) {
        activeUrl = status.require_token
          ? `http://${status.lan_ip}:${status.port}/seguro?t=${status.token}`
          : `http://${status.lan_ip}:${status.port}/seguro`
      }
    } else if (activeMode === 'https') {
      activeUrl = useIp ? status.https_ip_url : status.https_url
      activeDisplay = useIp ? status.https_ip_display_url : status.https_display_url
    } else {
      activeUrl = useIp || !status.mdns_active ? status.url : status.mdns_url
      activeDisplay = useIp || !status.mdns_active ? status.display_url : status.mdns_display_url
    }
  }

  const qr = useMemo(() => {
    if (!status?.running || !activeUrl) return null
    try {
      return generateQrSvgData(activeUrl)
    } catch {
      return null
    }
  }, [status?.running, activeUrl])

  if (!open) return null

  const handleCopy = () => {
    if (!activeUrl) return
    navigator.clipboard?.writeText(activeUrl)
    setCopied(true)
    setTimeout(() => setCopied(false), 1800)
  }

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-[160] bg-black/50 backdrop-blur-md flex items-center justify-center p-4 sh-animate-view"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="sh-glass-panel w-full max-w-[392px] p-6 flex flex-col items-center text-center gap-3.5 relative"
      >
        <button
          type="button"
          onClick={onClose}
          aria-label={t('fs_close')}
          className="absolute top-3.5 right-3.5 w-8 h-8 rounded-full bg-white/10 hover:bg-white/22 border border-white/25 text-white flex items-center justify-center cursor-pointer"
        >
          <CloseIcon size={14} />
        </button>

        {/* Ícono circular */}
        <div
          className="w-[46px] h-[46px] rounded-full flex items-center justify-center text-white border border-white/55 shadow-[0_10px_24px_rgba(56,189,248,0.45)]"
          style={{
            background:
              activeMode === 'https'
                ? 'linear-gradient(135deg, #10b981 0%, #38bdf8 100%)'
                : 'linear-gradient(135deg, #38bdf8 0%, #6366f1 100%)'
          }}
        >
          {activeMode === 'https' || activeMode === 'cert' ? (
            <ShieldLockIcon size={21} />
          ) : (
            <PhoneIcon size={20} />
          )}
        </div>

        <div>
          <h2 className="text-[18.5px] font-black text-white">{t('mob_title')}</h2>
          <p className="text-[11.5px] text-white/74 mt-0.5 leading-snug">
            {activeMode === 'cert'
              ? t('mob_desc_cert')
              : activeMode === 'https'
              ? t('mob_desc_https')
              : t('mob_desc_http')}
          </p>
        </div>

        {/* Selector de modo: HTTPS Seguro | Certificado (1ª vez) | HTTP */}
        {status?.running && status?.https_active && (
          <div className="p-[3px] rounded-full bg-black/28 border border-white/22 flex items-center gap-1">
            <button
              type="button"
              onClick={() => setTab('https')}
              className={`px-3 py-1 rounded-full text-[11px] font-bold border-none cursor-pointer transition-all flex items-center gap-1 ${
                tab === 'https' ? 'sh-nav-active' : 'bg-transparent text-white/80 hover:text-white'
              }`}
            >
              <ShieldLockIcon size={12} />
              <span>{t('mob_tab_https')}</span>
            </button>
            <button
              type="button"
              onClick={() => setTab('cert')}
              className={`px-3 py-1 rounded-full text-[11px] font-bold border-none cursor-pointer transition-all ${
                tab === 'cert' ? 'sh-nav-active' : 'bg-transparent text-white/80 hover:text-white'
              }`}
            >
              {t('mob_tab_cert')}
            </button>
            <button
              type="button"
              onClick={() => setTab('http')}
              className={`px-2.5 py-1 rounded-full text-[11px] font-bold border-none cursor-pointer transition-all ${
                tab === 'http' ? 'sh-nav-active' : 'bg-transparent text-white/80 hover:text-white'
              }`}
            >
              HTTP
            </button>
          </div>
        )}

        {/* Tarjeta blanca con QR vectorial ISO-18004 */}
        {status?.running && qr ? (
          <div className="p-3.5 rounded-[22px] bg-white shadow-[0_16px_36px_rgba(0,16,44,0.45)] relative">
            <svg
              width="186"
              height="186"
              viewBox={qr.viewBox}
              shapeRendering="crispEdges"
              className="block"
            >
              <rect width="100%" height="100%" fill="#ffffff" />
              <path d={qr.pathData} fill="#0b2447" />
            </svg>
          </div>
        ) : (
          <div className="w-[206px] h-[206px] rounded-[22px] bg-white/10 border border-white/25 flex flex-col items-center justify-center gap-3 text-white/78">
            {isStarting ? (
              <>
                <span className="w-7 h-7 rounded-full border-2 border-white/30 border-t-[#7DD3FC] animate-spin" />
                <span className="text-[12px] font-semibold">{t('mob_starting')}</span>
              </>
            ) : (
              <>
                <PhoneIcon size={30} />
                <span className="text-[12px] px-4">{t('mob_stopped')}</span>
              </>
            )}
          </div>
        )}

        {/* Enlace bonito copiable */}
        {status?.running && activeUrl && (
          <div className="w-full flex items-center gap-2 px-3.5 py-2 rounded-full bg-black/30 border border-white/22">
            <span className="flex-1 text-[11.5px] font-mono text-[#7DD3FC] truncate text-left">
              {activeDisplay || activeUrl}
            </span>
            <button
              type="button"
              onClick={handleCopy}
              title={t('mob_copy_title')}
              className="px-2.5 py-1 rounded-full bg-white/14 hover:bg-white/25 text-white text-[11px] font-bold flex items-center gap-1 border-none cursor-pointer"
            >
              {copied ? <CheckIcon size={12} /> : <CopyIcon size={12} />}
              <span>{copied ? t('mob_copied') : t('mob_copy')}</span>
            </button>
          </div>
        )}

        {/* Cambio rápido solarhaze.local <-> IP directa */}
        {status?.running && status?.mdns_active && (
          <button
            type="button"
            onClick={() => setUseIp((v) => !v)}
            className="text-[11px] text-white/65 hover:text-white underline bg-transparent border-none cursor-pointer -mt-1"
          >
            {useIp
              ? t('mob_use_mdns')
              : t('mob_use_ip', { ip: status.lan_ip })}
          </button>
        )}

        {/* Modo de acceso: directo solo con enlace (ideal para portar a app) vs token QR */}
        {status?.running && typeof onToggleRequireToken === 'function' && (
          <div className="w-full flex items-center justify-between gap-2 px-3.5 py-2 rounded-[14px] bg-black/22 border border-white/16 text-left">
            <div className="min-w-0">
              <p className="text-[11.5px] font-bold text-white leading-tight">
                {status.require_token ? t('mob_auth_token_title') : t('mob_auth_direct_title')}
              </p>
              <p className="text-[10.5px] text-white/62 leading-snug mt-0.5">
                {status.require_token ? t('mob_auth_token_sub') : t('mob_auth_direct_sub')}
              </p>
            </div>
            <button
              type="button"
              onClick={() => onToggleRequireToken(!status.require_token)}
              className={`px-2.5 py-1 rounded-full text-[10.5px] font-bold border-none cursor-pointer shrink-0 ${
                status.require_token ? 'bg-white/16 text-white/85' : 'sh-nav-active'
              }`}
            >
              {status.require_token ? t('mob_auth_use_direct') : t('mob_auth_direct_badge')}
            </button>
          </div>
        )}

        {/* Estado en vivo + botón encender/apagar */}
        <div className="w-full flex items-center justify-between gap-2 pt-0.5">
          <div
            className={`px-3 py-1.5 rounded-full text-[11px] font-bold flex items-center gap-2 border ${
              status?.running
                ? 'bg-emerald-500/18 border-emerald-400/45 text-emerald-200'
                : 'bg-white/10 border-white/20 text-white/70'
            }`}
          >
            <span
              className={`w-2 h-2 rounded-full ${
                status?.running ? 'bg-emerald-400 shadow-[0_0_8px_#4ade80]' : 'bg-white/40'
              }`}
            />
            <span>
              {status?.running
                ? status.connected_clients > 0
                  ? t('mob_status_clients', { count: status.connected_clients })
                  : status.https_active
                  ? t('mob_status_https')
                  : t('mob_status_http')
                : t('mob_status_off')}
            </span>
          </div>

          <button
            type="button"
            disabled={isStarting}
            onClick={status?.running ? onStop : onStart}
            className={`px-3.5 py-1.5 rounded-full text-[11.5px] font-bold border cursor-pointer transition-colors ${
              status?.running
                ? 'bg-white/12 hover:bg-rose-500/35 border-white/25 text-white'
                : 'sh-nav-active border-white/80'
            }`}
          >
            {status?.running ? t('mob_btn_stop') : t('mob_btn_start')}
          </button>
        </div>
      </div>
    </div>
  )
}
