/**
 * colorPalette.js — Extractor ultrarrápido (<2 ms) de 3 colores dominantes vibrantes
 * a partir de la carátula activa para el fondo dinámico Liquid Gel de SolarHaze.
 */

export const DEFAULT_PALETTE = {
  c1: 'rgb(56, 189, 248)',
  c2: 'rgb(244, 114, 182)',
  c3: 'rgb(74, 222, 128)',
  c1Rgb: '56, 189, 248',
  c2Rgb: '244, 114, 182',
  c3Rgb: '74, 222, 128',
  accent: '#7DD3FC',
  accentGrad: 'linear-gradient(90deg, #38bdf8 0%, #7dd3fc 100%)',
  deep1: '#0c2340',
  deep2: '#161538'
}

const paletteCache = new Map()

function rgbToHsl(r, g, b) {
  r /= 255
  g /= 255
  b /= 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  let h = 0
  let s = 0
  const l = (max + min) / 2
  if (max !== min) {
    const d = max - min
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
    switch (max) {
      case r:
        h = (g - b) / d + (g < b ? 6 : 0)
        break
      case g:
        h = (b - r) / d + 2
        break
      default:
        h = (r - g) / d + 4
        break
    }
    h /= 6
  }
  return [h, s, l]
}

function hslToRgb(h, s, l) {
  let r, g, b
  if (s === 0) {
    r = g = b = l
  } else {
    const hue2rgb = (p, q, t) => {
      if (t < 0) t += 1
      if (t > 1) t -= 1
      if (t < 1 / 6) return p + (q - p) * 6 * t
      if (t < 1 / 2) return q
      if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6
      return p
    }
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s
    const p = 2 * l - q
    r = hue2rgb(p, q, h + 1 / 3)
    g = hue2rgb(p, q, h)
    b = hue2rgb(p, q, h - 1 / 3)
  }
  return [Math.round(r * 255), Math.round(g * 255), Math.round(b * 255)]
}

function clampVibrant([r, g, b], minL = 0.42, maxL = 0.64, minS = 0.52) {
  const [h, s, l] = rgbToHsl(r, g, b)
  const ns = Math.min(0.92, Math.max(minS, s * 1.22))
  const nl = Math.min(maxL, Math.max(minL, l))
  return hslToRgb(h, ns, nl)
}

function makeDeepTint([r, g, b], shift = 0) {
  const [h, s] = rgbToHsl(r, g, b)
  const nh = (h + shift + 1) % 1
  const [dr, dg, db] = hslToRgb(nh, Math.min(0.62, Math.max(0.32, s * 0.85)), 0.14)
  return `rgb(${dr}, ${dg}, ${db})`
}

function hueDist(h1, h2) {
  const d = Math.abs(h1 - h2)
  return Math.min(d, 1 - d)
}

function analyzeImageData(data) {
  // 18 cubetas por matiz (20 grados cada una) para encontrar los 3 colores más representativos y contrastados
  const buckets = Array.from({ length: 18 }, () => ({
    weight: 0,
    r: 0,
    g: 0,
    b: 0
  }))
  let totalR = 0
  let totalG = 0
  let totalB = 0
  let totalCnt = 0

  for (let i = 0; i < data.length; i += 4) {
    const a = data[i + 3]
    if (a < 180) continue
    const r = data[i]
    const g = data[i + 1]
    const b = data[i + 2]
    totalR += r
    totalG += g
    totalB += b
    totalCnt++

    const [h, s, l] = rgbToHsl(r, g, b)
    if (l < 0.08 || l > 0.94) continue
    const bi = Math.min(17, Math.floor(h * 18))
    const w = 0.25 + s * s * 2.8 + (1 - Math.abs(l - 0.52) * 1.4)
    if (w <= 0) continue
    buckets[bi].weight += w
    buckets[bi].r += r * w
    buckets[bi].g += g * w
    buckets[bi].b += b * w
  }

  const ranked = buckets
    .map((bk, idx) => ({
      idx,
      h: idx / 18,
      weight: bk.weight,
      rgb: bk.weight > 0 ? [bk.r / bk.weight, bk.g / bk.weight, bk.b / bk.weight] : null
    }))
    .filter((x) => x.weight > 0 && x.rgb)
    .sort((a, b) => b.weight - a.weight)

  if (ranked.length === 0) {
    if (totalCnt > 0) {
      const avg = [totalR / totalCnt, totalG / totalCnt, totalB / totalCnt]
      const [h] = rgbToHsl(avg[0], avg[1], avg[2])
      const c1 = clampVibrant(avg, 0.48, 0.62, 0.45)
      const c2 = hslToRgb((h + 0.14) % 1, 0.64, 0.56)
      const c3 = hslToRgb((h + 0.52) % 1, 0.58, 0.48)
      return buildPalette(c1, c2, c3)
    }
    return DEFAULT_PALETTE
  }

  const pick1 = ranked[0]
  const pick2 =
    ranked.find((x) => hueDist(x.h, pick1.h) >= 0.12) ||
    ranked[1] || {
      h: (pick1.h + 0.14) % 1,
      rgb: hslToRgb((pick1.h + 0.14) % 1, 0.72, 0.58)
    }
  const pick3 =
    ranked.find((x) => hueDist(x.h, pick1.h) >= 0.22 && hueDist(x.h, pick2.h) >= 0.14) ||
    ranked[2] || {
      h: (pick1.h + 0.42) % 1,
      rgb: hslToRgb((pick1.h + 0.42) % 1, 0.65, 0.5)
    }

  const c1 = clampVibrant(pick1.rgb, 0.46, 0.64, 0.56)
  const c2 = clampVibrant(pick2.rgb, 0.46, 0.66, 0.54)
  const c3 = clampVibrant(pick3.rgb, 0.38, 0.58, 0.48)
  return buildPalette(c1, c2, c3)
}

function buildPalette(c1, c2, c3) {
  const [h1, s1] = rgbToHsl(c1[0], c1[1], c1[2])
  const [ar, ag, ab] = hslToRgb(h1, Math.min(0.95, Math.max(0.65, s1)), 0.74)
  return {
    c1: `rgb(${c1[0]}, ${c1[1]}, ${c1[2]})`,
    c2: `rgb(${c2[0]}, ${c2[1]}, ${c2[2]})`,
    c3: `rgb(${c3[0]}, ${c3[1]}, ${c3[2]})`,
    c1Rgb: `${c1[0]}, ${c1[1]}, ${c1[2]}`,
    c2Rgb: `${c2[0]}, ${c2[1]}, ${c2[2]}`,
    c3Rgb: `${c3[0]}, ${c3[1]}, ${c3[2]}`,
    accent: `rgb(${ar}, ${ag}, ${ab})`,
    accentGrad: `linear-gradient(90deg, rgb(${c1[0]}, ${c1[1]}, ${c1[2]}) 0%, rgb(${c2[0]}, ${c2[1]}, ${c2[2]}) 100%)`,
    deep1: makeDeepTint(c1, 0),
    deep2: makeDeepTint(c2, 0.04)
  }
}

function loadImage(src) {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.crossOrigin = 'anonymous'
    img.referrerPolicy = 'no-referrer'
    img.onload = () => resolve(img)
    img.onerror = reject
    img.src = src
  })
}

export async function extractCoverPalette(coverUrl, proxyPort = 0) {
  if (!coverUrl) return DEFAULT_PALETTE
  if (paletteCache.has(coverUrl)) return paletteCache.get(coverUrl)

  const isLocal = coverUrl.startsWith('http://127.0.0.1:') || coverUrl.startsWith('data:')
  const targetUrl =
    !isLocal && proxyPort > 0 && /^https?:\/\//i.test(coverUrl)
      ? `http://127.0.0.1:${proxyPort}/img-proxy?url=${encodeURIComponent(coverUrl)}`
      : coverUrl

  try {
    const img = await loadImage(targetUrl)
    const canvas = document.createElement('canvas')
    canvas.width = 32
    canvas.height = 32
    const ctx = canvas.getContext('2d', { willReadFrequently: true })
    if (!ctx) return DEFAULT_PALETTE
    ctx.drawImage(img, 0, 0, 32, 32)
    const imgData = ctx.getImageData(0, 0, 32, 32).data
    const palette = analyzeImageData(imgData)
    if (paletteCache.size > 80) paletteCache.clear()
    paletteCache.set(coverUrl, palette)
    return palette
  } catch {
    return DEFAULT_PALETTE
  }
}
