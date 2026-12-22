import React, { useEffect, useRef } from 'react'

/**
 * LiquidSvgLens — Genera una sola vez en memoria el mapa de desplazamiento óptico (bisel convexo)
 * que permite refracción real tipo iOS 26 en las cápsulas flotantes sin consumir CPU en cada frame.
 */
export default function LiquidSvgLens() {
  const feImgRef = useRef(null)

  useEffect(() => {
    const canvas = document.createElement('canvas')
    canvas.width = 256
    canvas.height = 128
    const ctx = canvas.getContext('2d')
    if (!ctx) return

    const img = ctx.createImageData(canvas.width, canvas.height)
    const d = img.data
    for (let y = 0; y < canvas.height; y++) {
      const ny = (y / (canvas.height - 1)) * 2 - 1
      for (let x = 0; x < canvas.width; x++) {
        const nx = (x / (canvas.width - 1)) * 2 - 1
        // Centro neutro (texto nítido 100%); solo los bordes curvos refractan suavemente
        const edgeX = Math.max(0, Math.abs(nx) - 0.74) / 0.26
        const edgeY = Math.max(0, Math.abs(ny) - 0.54) / 0.46
        const dx = Math.sign(nx) * Math.pow(edgeX, 1.55) * 86
        const dy = Math.sign(ny) * Math.pow(edgeY, 1.55) * 94
        const idx = (y * canvas.width + x) * 4
        d[idx] = Math.max(0, Math.min(255, Math.round(128 + dx)))
        d[idx + 1] = Math.max(0, Math.min(255, Math.round(128 + dy)))
        d[idx + 2] = 128
        d[idx + 3] = 255
      }
    }
    ctx.putImageData(img, 0, 0)
    if (feImgRef.current) {
      feImgRef.current.setAttributeNS('http://www.w3.org/1999/xlink', 'href', canvas.toDataURL('image/png'))
    }
  }, [])

  return (
    <svg width="0" height="0" style={{ position: 'absolute', pointerEvents: 'none' }}>
      <defs>
        <filter id="sh-liquid-bezel" x="-4%" y="-4%" width="108%" height="108%" colorInterpolationFilters="sRGB">
          <feImage ref={feImgRef} result="lensMap" width="100%" height="100%" preserveAspectRatio="none" />
          <feDisplacementMap in="SourceGraphic" in2="lensMap" scale="12" xChannelSelector="R" yChannelSelector="G" />
        </filter>
      </defs>
    </svg>
  )
}
