import React, { useEffect, useRef, useState } from 'react'
import { DEFAULT_PALETTE } from '../utils/colorPalette'

function buildGradientBg(p) {
  const pal = p || DEFAULT_PALETTE
  return `
    radial-gradient(circle at 18% 18%, rgba(${pal.c1Rgb}, 0.72), transparent 46%),
    radial-gradient(circle at 82% 24%, rgba(${pal.c2Rgb}, 0.56), transparent 47%),
    radial-gradient(circle at 58% 86%, rgba(${pal.c3Rgb}, 0.44), transparent 48%),
    linear-gradient(135deg, ${pal.deep1} 0%, ${pal.deep2} 100%)
  `
}

/**
 * LiquidBackground — Fondo dinámico Liquid Gel que adapta sus 3 colores dominantes
 * a la portada de la canción activa con transición cruzada suave de 700 ms (60 fps, sin parpadeos).
 */
function LiquidBackground({ palette = DEFAULT_PALETTE, liteMode = false }) {
  const [layers, setLayers] = useState(() => ({
    active: 0,
    bg0: buildGradientBg(palette),
    bg1: buildGradientBg(palette)
  }))
  const prevSigRef = useRef(`${palette.c1Rgb}|${palette.c2Rgb}|${palette.c3Rgb}`)

  useEffect(() => {
    const pal = palette || DEFAULT_PALETTE
    const root = document.documentElement.style
    root.setProperty('--sh-dyn-accent', pal.accent)
    root.setProperty('--sh-dyn-grad', pal.accentGrad)
    root.setProperty('--sh-dyn-c1', pal.c1Rgb)
    root.setProperty('--sh-dyn-c2', pal.c2Rgb)

    const sig = `${pal.c1Rgb}|${pal.c2Rgb}|${pal.c3Rgb}`
    if (sig === prevSigRef.current) return
    prevSigRef.current = sig
    const nextBg = buildGradientBg(pal)

    setLayers((cur) =>
      cur.active === 0
        ? { active: 1, bg0: cur.bg0, bg1: nextBg }
        : { active: 0, bg0: nextBg, bg1: cur.bg1 }
    )
  }, [palette])

  if (liteMode) {
    return (
      <div
        className="fixed inset-0 z-0 overflow-hidden pointer-events-none"
        style={{ background: layers.active === 0 ? layers.bg0 : layers.bg1 }}
      />
    )
  }

  return (
    <div className="fixed inset-0 z-0 overflow-hidden pointer-events-none">
      <div
        className="absolute inset-0 transition-opacity duration-700 ease-out"
        style={{
          background: layers.bg0,
          opacity: layers.active === 0 ? 1 : 0,
          willChange: 'opacity'
        }}
      />
      <div
        className="absolute inset-0 transition-opacity duration-700 ease-out"
        style={{
          background: layers.bg1,
          opacity: layers.active === 1 ? 1 : 0,
          willChange: 'opacity'
        }}
      />
    </div>
  )
}

export default React.memo(LiquidBackground)
