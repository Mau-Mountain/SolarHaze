import React, { useEffect, useMemo, useRef, useState } from 'react'
import { solarApi, isTauriEnv } from '../api/solarApi'
import { probeAudioCapabilities } from '../audio/useSolarPlayer'
import { useI18n } from '../i18n'
import {
  ActivityIcon,
  AlertTriangleIcon,
  CheckCircleIcon,
  ChevronDownIcon,
  CopyIcon,
  RefreshIcon,
  XCircleIcon
} from './SolarIcons'

async function copyTextSafe(text) {
  if (!text) return false
  try {
    if (navigator?.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
      return true
    }
  } catch {
    // WebKitGTK / contextos locales pueden rechazar navigator.clipboard; usar respaldo execCommand
  }
  try {
    const ta = document.createElement('textarea')
    ta.value = text
    ta.setAttribute('readonly', '')
    ta.style.position = 'fixed'
    ta.style.left = '-9999px'
    document.body.appendChild(ta)
    ta.select()
    const ok = document.execCommand('copy')
    document.body.removeChild(ta)
    return ok
  } catch {
    return false
  }
}

/**
 * Autodiagnóstico automático por evento de registro:
 * analiza módulo, nivel, mensaje y detalles técnicos para explicar qué falló y cómo resolverlo.
 */
export function diagnoseLogEntry(entry, lang = 'es') {
  const isEs = lang === 'es'
  const mod = String(entry?.module || '').toLowerCase()
  const msg = String(entry?.message || '')
  const det = String(entry?.details || '')
  const blob = `${mod} ${msg} ${det}`.toLowerCase()

  if (
    blob.includes('notsupportederror') ||
    blob.includes('operation is not supported') ||
    blob.includes('no es soportada') ||
    blob.includes('media_err_src_not_supported') ||
    blob.includes('media_err_decode') ||
    blob.includes('gstreamer') ||
    (blob.includes('codec') && blob.includes('no soportado'))
  ) {
    return {
      severity: 'error',
      title: isEs
        ? 'Formato o códec de audio no soportado por el motor del sistema'
        : 'Audio format or codec unsupported by the system media engine',
      cause: isEs
        ? 'El motor WebView (en Linux: WebKitGTK + GStreamer) rechazó decodificar el stream de audio (frecuente cuando faltan plugins GStreamer como AAC/libav o Opus, o si hay un caché antiguo de GStreamer).'
        : 'The WebView media engine (on Linux: WebKitGTK + GStreamer) rejected decoding this audio stream (commonly caused by missing GStreamer plugins such as AAC/libav or Opus, or a stale GStreamer registry cache).',
      fix: isEs
        ? 'SolarHaze intenta cambiar automáticamente entre Opus/WebM, AAC/MP4 y respaldo WAV. En Linux Mint/Ubuntu, ejecuta: sudo apt update && sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio ffmpeg && rm -rf ~/.cache/gstreamer-1.0'
        : 'SolarHaze automatically falls back across Opus/WebM, AAC/MP4, and WAV compat mode. On Linux Mint/Ubuntu, run: sudo apt update && sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio ffmpeg && rm -rf ~/.cache/gstreamer-1.0'
    }
  }

  if (
    blob.includes('media_err_network') ||
    blob.includes('ffmpegdemuxer') ||
    blob.includes('pipeline_error_read')
  ) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Corte de red o rechazo del servidor de streaming (MEDIA_ERR_NETWORK)'
        : 'Streaming network cut or upstream rejection (MEDIA_ERR_NETWORK)',
      cause: isEs
        ? 'El motor de audio recibió un corte de conexión o un HTTP 403 al solicitar el siguiente bloque de audio al servidor remoto.'
        : 'The audio engine encountered a network cut or HTTP 403 while fetching the next audio chunk from the remote stream server.',
      fix: isEs
        ? 'SolarHaze rota automáticamente el token de sesión y alterna entre AAC y Opus. Si persiste en una pista concreta, prueba "Limpiar caché" o "¿Audio incorrecto? Cambiar fuente".'
        : 'SolarHaze automatically rotates the session token and alternates between AAC and Opus. If it persists on one specific track, try "Clear cache" or "Wrong audio? Switch source".'
    }
  }

  if (
    (blob.includes('ffmpeg') && !blob.includes('ffmpegdemuxer')) ||
    (mod.includes('proxy') && blob.includes('wav'))
  ) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Fallo en el respaldo de transcodificación WAV (ffmpeg)'
        : 'WAV compatibility transcoding fallback (ffmpeg) failed',
      cause: isEs
        ? 'El respaldo universal WAV intentó decodificar el stream con ffmpeg, pero ffmpeg no está disponible o el origen remoto cerró la conexión.'
        : 'The universal WAV fallback attempted to transcode the stream with ffmpeg, but ffmpeg is unavailable or the upstream closed the connection.',
      fix: isEs
        ? 'Instala los codecs GStreamer nativos y ffmpeg (sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav ffmpeg) y ejecuta el autodiagnóstico.'
        : 'Install native GStreamer codecs and ffmpeg (sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav ffmpeg) and run Self-Diagnostics.'
    }
  }

  if (mod.includes('panic') || blob.includes('panic interno')) {
    return {
      severity: 'error',
      title: isEs
        ? 'Excepción interna inesperada en el motor nativo (Rust)'
        : 'Unexpected internal exception in the native Rust engine',
      cause: isEs
        ? 'Un hilo interno del motor Rust encontró un estado inesperado y registró el detalle técnico antes de cerrarse.'
        : 'An internal Rust engine thread encountered an unexpected state and logged the technical trace.',
      fix: isEs
        ? 'Copia el informe de este error para revisarlo y reinicia SolarHaze.'
        : 'Copy this error diagnostic report for investigation and restart SolarHaze.'
    }
  }

  if (
    blob.includes('403') ||
    blob.includes('unplayable') ||
    blob.includes('visitordata') ||
    blob.includes('no disponible') ||
    blob.includes('no se pudo extraer audio') ||
    blob.includes('no se encontró coincidencia')
  ) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Stream rechazado o bloqueado por YouTube (HTTP 403 / No disponible)'
        : 'Audio stream rejected or unavailable on YouTube (HTTP 403 / Unplayable)',
      cause: isEs
        ? 'El enlace temporal de YouTube expiró, tiene restricción regional o el video original fue retirado.'
        : 'The temporary YouTube stream URL expired, is region-restricted, or the original video is unavailable.',
      fix: isEs
        ? 'Usa "Limpiar caché" arriba en Ajustes o abre "¿Audio incorrecto? Cambiar fuente" en el panel derecho para elegir otra copia oficial.'
        : 'Click "Clear cache" in Settings above or open "Wrong audio? Switch source" in the right panel to pick another official copy.'
    }
  }

  if (
    blob.includes('timeout') ||
    blob.includes('stall') ||
    blob.includes('detenido') ||
    blob.includes('dns') ||
    blob.includes('connection') ||
    blob.includes('bad_gateway') ||
    blob.includes('502')
  ) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Interrupción o lentitud de red en el flujo de audio'
        : 'Network interruption or stream timeout',
      cause: isEs
        ? 'La conexión con los servidores de audio o el proxy local tardó demasiado o se cortó temporalmente.'
        : 'The connection to the audio servers or local proxy timed out or dropped temporarily.',
      fix: isEs
        ? 'Ejecuta el autodiagnóstico del sistema para medir latencia de Proxy, YouTube Music y extracción en vivo.'
        : 'Run Full Self-Diagnostics to check latency for the local Proxy, YouTube Music, and live extraction.'
    }
  }

  if (mod.includes('discover') || blob.includes('spotify') || blob.includes('__next_data__')) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Error sincronizando playlist o metadatos de Spotify'
        : 'Error syncing Spotify playlist or metadata',
      cause: isEs
        ? 'La URL de la playlist puede ser privada, incorrecta o Spotify limitó temporalmente la solicitud embed.'
        : 'The playlist URL may be private or invalid, or Spotify temporarily rate-limited the embed request.',
      fix: isEs
        ? 'Verifica que la playlist de Spotify sea pública (https://open.spotify.com/playlist/...) y vuelve a guardarla en Ajustes.'
        : 'Ensure the Spotify playlist is public (https://open.spotify.com/playlist/...) and save it again in Settings.'
    }
  }

  if (blob.includes('yt-dlp')) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Respaldo auxiliar yt-dlp activado o no disponible'
        : 'Optional yt-dlp fallback used or unavailable',
      cause: isEs
        ? 'La extracción ultrarrápida nativa no obtuvo el stream y se recurrió al respaldo opcional yt-dlp.'
        : 'Fast native extraction did not return a stream and fell back to optional yt-dlp.',
      fix: isEs
        ? 'Si sucede con frecuencia, ejecuta el autodiagnóstico para revisar si YouTube limita la IP actual.'
        : 'If this happens often, run Self-Diagnostics to check whether YouTube is throttling the current IP.'
    }
  }

  if (mod.includes('download')) {
    return {
      severity: entry?.level === 'ERROR' ? 'error' : 'info',
      title: isEs
        ? 'Operación de descarga offline y etiquetado'
        : 'Offline download and metadata tagging event',
      cause: isEs
        ? entry?.level === 'ERROR'
          ? 'No se pudo descargar el archivo de audio o escribir en la carpeta de descargas offline.'
          : 'Descarga offline completada con carátula y metadatos.'
        : entry?.level === 'ERROR'
        ? 'Could not download the audio file or write to the offline downloads folder.'
        : 'Offline download completed with cover art and metadata.',
      fix: isEs
        ? 'Comprueba permisos de escritura en tu carpeta de Música/SolarHaze Offline y ejecuta el autodiagnóstico si el fallo persiste.'
        : 'Check write permissions for your Music/SolarHaze Offline folder and run Self-Diagnostics if the issue persists.'
    }
  }

  if (mod.includes('search')) {
    return {
      severity: 'warn',
      title: isEs
        ? 'Error en la consulta de búsqueda online (YouTube Music)'
        : 'Online search query failed (YouTube Music)',
      cause: isEs
        ? 'YouTube Music no respondió a tiempo o devolvió un error temporal para esa consulta.'
        : 'YouTube Music did not respond in time or returned a temporary error for this query.',
      fix: isEs
        ? 'Ejecuta el autodiagnóstico para probar la conectividad de YouTube Music y prueba otra región en Ajustes.'
        : 'Run Self-Diagnostics to verify YouTube Music connectivity and try switching your search region in Settings.'
    }
  }

  if (mod.includes('discord')) {
    return {
      severity: 'info',
      title: isEs
        ? 'Estado de conexión con Discord Rich Presence'
        : 'Discord Rich Presence connection notice',
      cause: isEs
        ? 'Discord de escritorio no estaba abierto o su socket IPC local aún no aceptaba conexiones.'
        : 'The desktop Discord client was not running or its local IPC socket was not ready yet.',
      fix: isEs
        ? 'Abre Discord de escritorio y pulsa el botón de reconectar en la tarjeta de Discord Rich Presence.'
        : 'Open the desktop Discord app and click the reconnect button in the Discord Rich Presence card.'
    }
  }

  if (mod.includes('updater') || blob.includes('github')) {
    return {
      severity: 'info',
      title: isEs
        ? 'Consulta de actualizaciones en GitHub Releases'
        : 'GitHub Releases update check',
      cause: isEs
        ? 'No se pudo consultar o descargar una release pública desde GitHub (puede ocurrir si una release está en borrador/privada o sin internet).'
        : 'Could not reach or download a public release from GitHub (expected if a release is private/draft or offline).',
      fix: isEs
        ? 'Comprueba tu conexión a internet o revisa las versiones publicadas en GitHub.'
        : 'Check your internet connection or view published releases on GitHub.'
    }
  }

  if (entry?.level === 'ERROR') {
    return {
      severity: 'error',
      title: isEs
        ? `Error interno en el módulo "${entry.module || 'core'}"`
        : `Internal error in module "${entry.module || 'core'}"`,
      cause: isEs
        ? 'Se registró un fallo inesperado durante esta operación. Revisa los detalles técnicos abajo.'
        : 'An unexpected failure occurred during this operation. Review the technical details below.',
      fix: isEs
        ? 'Ejecuta el autodiagnóstico completo y copia el informe para identificar la causa exacta.'
        : 'Run Full Self-Diagnostics and copy the diagnostic report to pinpoint the root cause.'
    }
  }

  return {
    severity: 'info',
    title: isEs
      ? `Evento informativo del módulo "${entry?.module || 'core'}"`
      : `Informational event from "${entry?.module || 'core'}"`,
    cause: isEs
      ? 'Este registro corresponde a telemetría normal de funcionamiento de SolarHaze.'
      : 'This log entry is normal SolarHaze operational telemetry.',
    fix: isEs
      ? 'No requiere acción. Si notas algún problema, ejecuta el autodiagnóstico completo.'
      : 'No action needed. If something feels off, run Full Self-Diagnostics.'
  }
}

function StatusIcon({ status, size = 15 }) {
  if (status === 'ok') {
    return (
      <span className="text-emerald-300 shrink-0 inline-flex">
        <CheckCircleIcon size={size} />
      </span>
    )
  }
  if (status === 'warn') {
    return (
      <span className="text-amber-300 shrink-0 inline-flex">
        <AlertTriangleIcon size={size} />
      </span>
    )
  }
  return (
    <span className="text-rose-300 shrink-0 inline-flex">
      <XCircleIcon size={size} />
    </span>
  )
}

export default function DiagnosticsPanel({
  errorLogs = [],
  logFilePath = '',
  onlyErrorsLog = false,
  onToggleOnlyErrors,
  onRefresh,
  onClearLogs,
  onNotify
}) {
  const { lang, t } = useI18n()
  const isEs = lang === 'es'
  const [expandedId, setExpandedId] = useState(null)
  const [isRunningDiag, setIsRunningDiag] = useState(false)
  const [diagReport, setDiagReport] = useState(null)
  const [showDiagPanel, setShowDiagPanel] = useState(false)
  const rowRefs = useRef({})

  const counts = useMemo(() => {
    let errors = 0
    let warns = 0
    for (const e of errorLogs) {
      if (e.level === 'ERROR') errors += 1
      else if (e.level === 'WARN') warns += 1
    }
    return { errors, warns, total: errorLogs.length }
  }, [errorLogs])

  const visibleLogs = useMemo(() => {
    return errorLogs
      .filter((e) => !onlyErrorsLog || e.level === 'ERROR' || e.level === 'WARN')
      .slice(0, 100)
  }, [errorLogs, onlyErrorsLog])

  useEffect(() => {
    if (expandedId != null && !visibleLogs.some((e) => e.id === expandedId)) {
      setExpandedId(null)
    }
  }, [visibleLogs, expandedId])

  useEffect(() => {
    if (expandedId == null) return
    const el = rowRefs.current[expandedId]
    if (el && typeof el.scrollIntoView === 'function') {
      requestAnimationFrame(() => {
        el.scrollIntoView({ behavior: 'smooth', block: 'nearest' })
      })
    }
  }, [expandedId])

  const buildFrontendCodecCheck = () => {
    const caps = probeAudioCapabilities()
    const opusOk = Boolean(caps.opusWebm)
    const aacOk = Boolean(caps.aacMp4)
    const wavOk = Boolean(caps.wav)
    const status = opusOk && aacOk ? 'ok' : opusOk || aacOk || wavOk ? 'warn' : 'error'
    return {
      id: 'webview_codecs',
      category: 'frontend',
      status,
      title_es: `Codecs HTML5 del WebView (${caps.engine})`,
      title_en: `WebView HTML5 Audio Codecs (${caps.engine})`,
      detail_es: `Opus/WebM=${caps.opusWebm || 'NO'} · AAC/MP4=${caps.aacMp4 || 'NO'} · MP3=${caps.mp3 || 'NO'} · WAV=${caps.wav || 'NO'} · Preferido=${caps.preferredCodec.toUpperCase()}`,
      detail_en: `Opus/WebM=${caps.opusWebm || 'NO'} · AAC/MP4=${caps.aacMp4 || 'NO'} · MP3=${caps.mp3 || 'NO'} · WAV=${caps.wav || 'NO'} · Preferred=${caps.preferredCodec.toUpperCase()}`,
      suggestion_es:
        status === 'ok'
          ? null
          : !aacOk && opusOk
          ? 'Tu WebView soporta Opus/WebM pero no AAC/MP4 (típico en Linux sin gstreamer1.0-libav). SolarHaze seleccionará Opus/WebM automáticamente.'
          : 'Faltan codecs de audio en tu sistema. En Linux Mint instala: sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav ffmpeg',
      suggestion_en:
        status === 'ok'
          ? null
          : !aacOk && opusOk
          ? 'Your WebView supports Opus/WebM but not AAC/MP4 (common on Linux without gstreamer1.0-libav). SolarHaze automatically prefers Opus/WebM.'
          : 'System audio codecs are missing. On Linux Mint run: sudo apt install -y gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav ffmpeg',
      latency_ms: 0
    }
  }

  const handleRunDiagnostics = async () => {
    if (isRunningDiag) return
    setIsRunningDiag(true)
    setShowDiagPanel(true)
    try {
      const frontendCheck = buildFrontendCodecCheck()
      if (isTauriEnv()) {
        const nativeReport = await solarApi.runSelfDiagnostics()
        if (nativeReport) {
          const allChecks = [frontendCheck, ...(nativeReport.checks || [])]
          const overall = allChecks.some((c) => c.status === 'error')
            ? 'error'
            : allChecks.some((c) => c.status === 'warn')
            ? 'warn'
            : 'ok'
          setDiagReport({
            ...nativeReport,
            overall_status: overall,
            checks: allChecks
          })
          onRefresh?.()
          onNotify?.(t('diag_done_toast'))
          return
        }
      }
      setDiagReport({
        generated_at: new Date().toISOString().slice(11, 19) + ' UTC',
        app_version: '1.2.4',
        os: typeof navigator !== 'undefined' ? navigator.platform || 'browser' : 'browser',
        arch: 'web',
        distro: null,
        is_appimage: false,
        proxy_port: 0,
        overall_status: frontendCheck.status,
        checks: [frontendCheck]
      })
      onNotify?.(t('diag_done_toast'))
    } catch (err) {
      onNotify?.(t('diag_err_toast', { err: String(err) }))
    } finally {
      setIsRunningDiag(false)
    }
  }

  const copySingleErrorReport = async (entry, diag) => {
    const caps = probeAudioCapabilities()
    const lines = [
      `=== SolarHaze Error Diagnostic ===`,
      `Timestamp: ${entry.timestamp}`,
      `Level: ${entry.level} | Module: ${entry.module} | ID: #${entry.id}`,
      `Message: ${entry.message}`,
      entry.details ? `Details: ${entry.details}` : null,
      `Engine: ${caps.engine} (opus=${caps.opusWebm || 'no'}, aac=${caps.aacMp4 || 'no'}, wav=${caps.wav || 'no'})`,
      `Auto-Diagnosis: ${diag.title}`,
      `Cause: ${diag.cause}`,
      `Suggested Fix: ${diag.fix}`
    ].filter(Boolean)
    await copyTextSafe(lines.join('\n'))
    onNotify?.(t('diag_copied_entry'))
  }

  const copyFullDiagReport = async () => {
    if (!diagReport) return
    const lines = [
      `=== SolarHaze Self-Diagnostics Report ===`,
      `Time: ${diagReport.generated_at} | Version: v${diagReport.app_version}`,
      `OS: ${diagReport.os} (${diagReport.arch})${diagReport.distro ? ` · ${diagReport.distro}` : ''}${diagReport.is_appimage ? ' [AppImage]' : ''}`,
      `Overall: ${diagReport.overall_status.toUpperCase()}`,
      '',
      ...diagReport.checks.map((c) => {
        const title = isEs ? c.title_es : c.title_en
        const detail = isEs ? c.detail_es : c.detail_en
        const sug = isEs ? c.suggestion_es : c.suggestion_en
        return `[${c.status.toUpperCase()}] ${title}${c.latency_ms != null ? ` (${c.latency_ms}ms)` : ''}: ${detail}${sug ? `\n  -> ${sug}` : ''}`
      }),
      '',
      `Recent Errors/Warnings (${counts.errors} errors, ${counts.warns} warnings):`,
      ...errorLogs
        .filter((e) => e.level === 'ERROR' || e.level === 'WARN')
        .slice(0, 15)
        .map((e) => `[${e.timestamp}] [${e.level}] [${e.module}] ${e.message}${e.details ? ' | ' + e.details : ''}`)
    ]
    await copyTextSafe(lines.join('\n'))
    onNotify?.(t('diag_copied_report'))
  }

  return (
    <div className="p-4 rounded-[18px] bg-black/26 border border-white/18 flex flex-col gap-3.5 w-full">
      {/* Cabecera del panel de registro + botón principal de Autodiagnóstico */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 flex-wrap">
            <p className="text-[14px] font-extrabold text-white">{t('set_logs_title')}</p>
            {counts.errors > 0 && (
              <span className="px-2 py-0.5 rounded-full text-[10px] font-extrabold bg-rose-500/30 border border-rose-400/45 text-rose-200">
                {counts.errors} {t('diag_errors_count')}
              </span>
            )}
            {counts.warns > 0 && (
              <span className="px-2 py-0.5 rounded-full text-[10px] font-extrabold bg-amber-400/25 border border-amber-300/40 text-amber-200">
                {counts.warns} {t('diag_warns_count')}
              </span>
            )}
          </div>
          <p className="text-[11px] text-white/55 font-mono truncate mt-0.5">
            {logFilePath || 'SolarHaze/solarhaze-diagnostics.log'}
          </p>
          <p className="text-[11px] text-white/60 mt-0.5">{t('diag_click_hint')}</p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 shrink-0">
          <button
            type="button"
            disabled={isRunningDiag}
            onClick={handleRunDiagnostics}
            className="px-3.5 py-1.5 rounded-full text-[11.5px] font-extrabold text-white border border-sky-300/55 bg-sky-500/28 hover:bg-sky-500/45 cursor-pointer inline-flex items-center gap-1.5 transition-all disabled:opacity-65"
          >
            <span className={isRunningDiag ? 'inline-flex animate-spin' : 'inline-flex'}>
              {isRunningDiag ? <RefreshIcon size={13} /> : <ActivityIcon size={13} />}
            </span>
            <span>{isRunningDiag ? t('diag_running') : t('diag_run_btn')}</span>
          </button>

          <button
            type="button"
            onClick={onToggleOnlyErrors}
            className={`px-3 py-1.5 rounded-full text-[11px] font-bold cursor-pointer border-none ${
              onlyErrorsLog ? 'sh-nav-active' : 'bg-white/14 text-white hover:bg-white/22'
            }`}
          >
            {onlyErrorsLog ? t('set_logs_only_errors') : t('set_logs_all')}
          </button>

          <button
            type="button"
            onClick={onRefresh}
            title={t('set_logs_refresh')}
            className="w-7 h-7 rounded-full bg-white/14 hover:bg-white/24 text-white flex items-center justify-center border-none cursor-pointer"
          >
            <RefreshIcon size={12} />
          </button>

          <button
            type="button"
            onClick={async () => {
              const txt = errorLogs
                .map((e) => `[${e.timestamp}] [${e.level}] [${e.module}] ${e.message}${e.details ? ' | ' + e.details : ''}`)
                .join('\n')
              await copyTextSafe(txt)
              onNotify?.(t('toast_logs_copied'))
            }}
            className="px-3 py-1.5 rounded-full bg-white/14 hover:bg-white/24 text-[11px] font-bold text-white border-none cursor-pointer"
          >
            {t('set_logs_copy')}
          </button>

          <button
            type="button"
            onClick={() => {
              setExpandedId(null)
              onClearLogs?.()
            }}
            className="px-3 py-1.5 rounded-full bg-white/14 hover:bg-rose-500/45 text-[11px] font-bold text-white border-none cursor-pointer"
          >
            {t('set_logs_clear')}
          </button>
        </div>
      </div>

      {/* Resultado del Autodiagnóstico del Sistema */}
      {showDiagPanel && (
        <div className="p-3.5 rounded-[14px] bg-white/[0.06] border border-sky-300/30 flex flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 flex-wrap">
              <span className="text-[12.5px] font-extrabold text-white">{t('diag_report_title')}</span>
              {diagReport && (
                <>
                  <span
                    className={`px-2 py-0.5 rounded-full text-[10px] font-extrabold uppercase border ${
                      diagReport.overall_status === 'ok'
                        ? 'bg-emerald-500/25 border-emerald-400/45 text-emerald-200'
                        : diagReport.overall_status === 'warn'
                        ? 'bg-amber-400/25 border-amber-300/45 text-amber-200'
                        : 'bg-rose-500/25 border-rose-400/45 text-rose-200'
                    }`}
                  >
                    {diagReport.overall_status === 'ok'
                      ? t('diag_status_ok')
                      : diagReport.overall_status === 'warn'
                      ? t('diag_status_warn')
                      : t('diag_status_err')}
                  </span>
                  <span className="text-[10.5px] font-mono text-white/60">
                    {diagReport.distro || `${diagReport.os}/${diagReport.arch}`}
                    {diagReport.is_appimage ? ' · AppImage' : ''} · {diagReport.generated_at}
                  </span>
                </>
              )}
            </div>
            <div className="flex items-center gap-1.5">
              {diagReport && (
                <button
                  type="button"
                  onClick={copyFullDiagReport}
                  className="px-2.5 py-1 rounded-full bg-white/12 hover:bg-white/22 text-[11px] font-bold text-white border border-white/15 cursor-pointer inline-flex items-center gap-1"
                >
                  <CopyIcon size={11} />
                  <span>{t('diag_copy_report')}</span>
                </button>
              )}
              <button
                type="button"
                onClick={() => setShowDiagPanel(false)}
                className="px-2.5 py-1 rounded-full bg-white/10 hover:bg-white/20 text-[11px] font-bold text-white/80 border-none cursor-pointer"
              >
                {t('diag_hide')}
              </button>
            </div>
          </div>

          {isRunningDiag && !diagReport ? (
            <div className="py-5 flex items-center justify-center gap-2.5 text-[12px] text-white/75">
              <span className="w-4 h-4 rounded-full border-2 border-white/25 border-t-sky-300 animate-spin" />
              <span>{t('diag_running_desc')}</span>
            </div>
          ) : (
            diagReport && (
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-2.5">
                {diagReport.checks.map((chk) => {
                  const title = isEs ? chk.title_es : chk.title_en
                  const detail = isEs ? chk.detail_es : chk.detail_en
                  const sug = isEs ? chk.suggestion_es : chk.suggestion_en
                  return (
                    <div
                      key={chk.id}
                      className={`p-3 rounded-[12px] border flex flex-col gap-1.5 ${
                        chk.status === 'error'
                          ? 'bg-rose-500/12 border-rose-400/35'
                          : chk.status === 'warn'
                          ? 'bg-amber-400/10 border-amber-300/30'
                          : 'bg-black/22 border-white/12'
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2 min-w-0">
                          <StatusIcon status={chk.status} size={15} />
                          <span className="text-[12px] font-bold text-white truncate">{title}</span>
                        </div>
                        {chk.latency_ms != null && chk.latency_ms > 0 && (
                          <span className="text-[10px] font-mono text-white/55 shrink-0">
                            {chk.latency_ms} ms
                          </span>
                        )}
                      </div>
                      <p className="text-[11px] text-white/80 leading-snug break-words">{detail}</p>
                      {sug && (
                        <p className="text-[10.5px] font-mono text-sky-200/95 bg-black/28 border border-white/10 rounded-[8px] px-2.5 py-1.5 select-text break-words">
                          {sug}
                        </p>
                      )}
                    </div>
                  )
                })}
              </div>
            )
          )}
        </div>
      )}

      {/* Lista interactiva clicable / desplegable de eventos de error */}
      <div className="max-h-[540px] overflow-y-auto flex flex-col gap-1.5 font-mono text-[11px] pr-1">
        {visibleLogs.map((e) => {
          const isOpen = expandedId === e.id
          const autoDiag = isOpen ? diagnoseLogEntry(e, lang) : null
          return (
            <div
              key={e.id}
              ref={(el) => {
                if (el) rowRefs.current[e.id] = el
                else delete rowRefs.current[e.id]
              }}
              className={`rounded-[12px] border transition-colors ${
                isOpen
                  ? 'bg-white/[0.11] border-sky-300/45'
                  : 'bg-white/[0.05] hover:bg-white/[0.09] border-white/10'
              }`}
            >
              <button
                type="button"
                aria-expanded={isOpen}
                onClick={() => setExpandedId(isOpen ? null : e.id)}
                className="w-full px-3 py-2 bg-transparent border-none text-left cursor-pointer flex items-center justify-between gap-2"
              >
                <div className="flex items-center gap-2 min-w-0 flex-1 flex-wrap">
                  <span className="text-white/45 shrink-0">{e.timestamp}</span>
                  <span
                    className={`px-1.5 py-0.5 rounded text-[9.5px] font-extrabold shrink-0 ${
                      e.level === 'ERROR'
                        ? 'bg-rose-500/35 text-rose-200'
                        : e.level === 'WARN'
                        ? 'bg-amber-400/30 text-amber-200'
                        : 'bg-sky-400/25 text-sky-200'
                    }`}
                  >
                    {e.level}
                  </span>
                  <span className="text-[#7DD3FC] shrink-0">[{e.module}]</span>
                  <span className="text-white/92 truncate flex-1 min-w-[160px]">{e.message}</span>
                </div>
                <span
                  className={`text-white/60 shrink-0 inline-flex transition-transform duration-200 ${
                    isOpen ? 'rotate-180 text-sky-300' : ''
                  }`}
                >
                  <ChevronDownIcon size={14} />
                </span>
              </button>

              {isOpen && autoDiag && (
                <div className="px-3 pb-3 pt-1 border-t border-white/12 flex flex-col gap-2.5 font-sans">
                  {/* Bloque de Autodiagnóstico del error clicado */}
                  <div
                    className={`p-3 rounded-[10px] border flex flex-col gap-1.5 ${
                      autoDiag.severity === 'error'
                        ? 'bg-rose-500/15 border-rose-400/35'
                        : autoDiag.severity === 'warn'
                        ? 'bg-amber-400/12 border-amber-300/30'
                        : 'bg-sky-400/10 border-sky-300/25'
                    }`}
                  >
                    <div className="flex items-center gap-2">
                      <StatusIcon status={autoDiag.severity === 'info' ? 'ok' : autoDiag.severity} size={14} />
                      <span className="text-[11px] font-extrabold uppercase tracking-wider text-sky-200">
                        {t('diag_auto_label')}
                      </span>
                    </div>
                    <p className="text-[12.5px] font-bold text-white leading-snug">{autoDiag.title}</p>
                    <p className="text-[11.5px] text-white/80 leading-relaxed">{autoDiag.cause}</p>
                    <div className="mt-1 p-2.5 rounded-[8px] bg-black/30 border border-white/12">
                      <p className="text-[10.5px] font-extrabold uppercase tracking-wider text-emerald-300 mb-0.5">
                        {t('diag_suggested_fix')}
                      </p>
                      <p className="text-[11px] font-mono text-white/90 select-text break-words leading-relaxed">
                        {autoDiag.fix}
                      </p>
                    </div>
                  </div>

                  {/* Detalles técnicos completos (seleccionables) */}
                  <div className="p-2.5 rounded-[10px] bg-black/35 border border-white/10 font-mono text-[10.5px] text-white/80 flex flex-col gap-1 select-text">
                    <div className="text-white/50">
                      #{e.id} · {e.timestamp} · {e.level} · [{e.module}]
                    </div>
                    <div className="text-white/95 break-words">{e.message}</div>
                    {e.details && (
                      <div className="text-rose-200/90 break-all pt-1 border-t border-white/10">
                        {e.details}
                      </div>
                    )}
                  </div>

                  {/* Acciones rápidas sobre el error */}
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      disabled={isRunningDiag}
                      onClick={handleRunDiagnostics}
                      className="px-3 py-1 rounded-full bg-sky-500/28 hover:bg-sky-500/45 border border-sky-300/45 text-[11px] font-bold text-white cursor-pointer inline-flex items-center gap-1.5"
                    >
                      <ActivityIcon size={12} />
                      <span>{t('diag_run_full_short')}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => copySingleErrorReport(e, autoDiag)}
                      className="px-3 py-1 rounded-full bg-white/14 hover:bg-white/24 border border-white/15 text-[11px] font-bold text-white cursor-pointer inline-flex items-center gap-1.5"
                    >
                      <CopyIcon size={11} />
                      <span>{t('diag_copy_entry')}</span>
                    </button>
                  </div>
                </div>
              )}
            </div>
          )
        })}

        {visibleLogs.length === 0 && (
          <p className="text-white/50 text-center py-4 font-sans text-[12px]">{t('set_logs_empty')}</p>
        )}
      </div>
    </div>
  )
}
