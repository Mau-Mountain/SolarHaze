import React, { useEffect, useRef, useState } from 'react'
import emblemSrc from '../assets/solar-emblem.png'

/**
 * SolarEmblem — Emblema solar circular de SolarHaze con efecto sutil de espejismo / calor del sol
 * (<feTurbulence> + <feDisplacementMap>) sin rotación simple y sin sonido molesto.
 */
export default function SolarEmblem({
  size = 38,
  isPlaying = false,
  onClick,
  className = ''
}) {
  const turbRef = useRef(null)
  const dispRef = useRef(null)
  const [hovered, setHovered] = useState(false)
  const [pulseKey, setPulseKey] = useState(0)
  const reactId = React.useId().replace(/:/g, '')
  const filterId = `solar-mirage-${reactId}`

  // Solo animar el espejismo SVG cuando está reproduciendo o con hover y la ventana es visible (~10 fps) para ~0% CPU en reposo
  useEffect(() => {
    if (!isPlaying && !hovered) return
    let rafId = null
    let lastTs = 0
    let phase = 0

    const tick = (ts) => {
      if (document.visibilityState === 'visible' && ts - lastTs >= 95) {
        lastTs = ts
        phase += isPlaying ? 0.14 : 0.1
        const bfX = (0.024 + Math.sin(phase * 0.7) * 0.006).toFixed(4)
        const bfY = (0.072 + Math.cos(phase * 1.1) * 0.013).toFixed(4)
        const scale = ((isPlaying ? 3.2 : 2.1) + Math.sin(phase * 1.3) * 0.65).toFixed(2)
        turbRef.current?.setAttribute('baseFrequency', `${bfX} ${bfY}`)
        dispRef.current?.setAttribute('scale', scale)
      }
      rafId = requestAnimationFrame(tick)
    }

    rafId = requestAnimationFrame(tick)
    return () => {
      if (rafId) cancelAnimationFrame(rafId)
    }
  }, [isPlaying, hovered])

  return (
    <button
      type="button"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      onClick={() => {
        setPulseKey((k) => k + 1)
        onClick?.()
      }}
      title="SolarHaze · Inicio"
      className={`sh-no-drag relative inline-flex items-center justify-center rounded-full cursor-pointer border-none bg-transparent group shrink-0 ${className}`}
      style={{ width: size, height: size, contain: 'layout style' }}
    >
      <svg width="0" height="0" style={{ position: 'absolute' }}>
        <defs>
          <filter id={filterId} x="-15%" y="-15%" width="130%" height="130%">
            <feTurbulence
              ref={turbRef}
              type="fractalNoise"
              baseFrequency="0.026 0.078"
              numOctaves="2"
              seed="7"
              result="heatNoise"
            />
            <feDisplacementMap
              ref={dispRef}
              in="SourceGraphic"
              in2="heatNoise"
              scale="2.6"
              xChannelSelector="R"
              yChannelSelector="G"
            />
          </filter>
        </defs>
      </svg>

      {/* Halo solar suave (solo pulsa al reproducir para ahorrar GPU en reposo) */}
      <span
        className="absolute rounded-full pointer-events-none"
        style={{
          inset: -6,
          background:
            'radial-gradient(circle, rgba(255,154,92,0.72) 0%, rgba(255,71,126,0.34) 55%, transparent 80%)',
          filter: 'blur(5px)',
          opacity: isPlaying ? undefined : 0.65,
          animation: isPlaying ? 'solarCoronaPulse 2.8s ease-in-out infinite' : 'none'
        }}
      />

      {/* Onda expansiva sutil al pulsar */}
      {pulseKey > 0 && (
        <span
          key={pulseKey}
          className="absolute inset-0 rounded-full pointer-events-none"
          style={{
            border: '2px solid rgba(255, 224, 178, 0.9)',
            animation: 'mirageRingExpand 0.9s cubic-bezier(0.22, 1, 0.36, 1) forwards'
          }}
        />
      )}

      {/* Emblema circular estilo caramelo brillante */}
      <span
        className="relative rounded-full overflow-hidden flex items-center justify-center transition-transform duration-300 group-hover:scale-108 group-active:scale-94"
        style={{
          width: size,
          height: size,
          border: '1.5px solid rgba(255, 255, 255, 0.78)',
          boxShadow: 'inset 0 2px 2px rgba(255,255,255,0.75), 0 8px 20px rgba(255, 71, 126, 0.48)'
        }}
      >
        <img
          src={emblemSrc}
          alt="SolarHaze"
          draggable={false}
          className="w-full h-full object-cover"
          style={{
            filter: isPlaying || hovered ? `url(#${filterId}) saturate(1.15) brightness(1.04)` : 'saturate(1.12) brightness(1.03)'
          }}
        />
        <span
          className="absolute inset-x-[14%] top-[4%] h-[38%] rounded-full pointer-events-none"
          style={{
            background: 'linear-gradient(180deg, rgba(255,255,255,0.52), rgba(255,255,255,0))'
          }}
        />
      </span>
    </button>
  )
}
