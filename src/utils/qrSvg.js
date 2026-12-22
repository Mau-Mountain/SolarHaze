/**
 * Generador QR ISO-18004 puro en JS (Byte mode, ECC Level M, Versiones 1..8)
 * Sin dependencias externas ni peticiones de red.
 */

// Tabla de parámetros por versión en nivel ECC M: [totalDataCodewords, ecCodewordsPerBlock, numBlocksGroup1, dataPerBlockG1, numBlocksG2, dataPerBlockG2]
const VERSION_SPECS_M = [
  null,
  [16, 10, 1, 16, 0, 0],  // v1 (21x21, max 14 bytes)
  [28, 16, 1, 28, 0, 0],  // v2 (25x25, max 26 bytes)
  [44, 26, 1, 44, 0, 0],  // v3 (29x29, max 42 bytes)
  [64, 18, 2, 32, 0, 0],  // v4 (33x33, max 62 bytes)
  [86, 24, 2, 43, 0, 0],  // v5 (37x37, max 84 bytes)
  [108, 16, 4, 27, 0, 0], // v6 (41x41, max 106 bytes)
  [124, 18, 4, 31, 0, 0], // v7 (45x45, max 122 bytes)
  [154, 22, 2, 38, 2, 39] // v8 (49x49, max 152 bytes)
]

const ALIGNMENT_POS = [
  [],
  [],
  [6, 18],
  [6, 22],
  [6, 26],
  [6, 30],
  [6, 34],
  [6, 22, 38],
  [6, 24, 42]
]

// Tablas GF(256) con polinomio primitivo 0x11d
const GF_EXP = new Uint8Array(512)
const GF_LOG = new Uint8Array(256)
;(function initGf() {
  let x = 1
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = x
    GF_LOG[x] = i
    x <<= 1
    if (x & 0x100) x ^= 0x11d
  }
  for (let i = 255; i < 512; i++) {
    GF_EXP[i] = GF_EXP[i - 255]
  }
})()

function gfMul(a, b) {
  if (a === 0 || b === 0) return 0
  return GF_EXP[GF_LOG[a] + GF_LOG[b]]
}

function getRsGenerator(degree) {
  let poly = [1]
  for (let i = 0; i < degree; i++) {
    const next = new Array(poly.length + 1).fill(0)
    const root = GF_EXP[i]
    for (let j = 0; j < poly.length; j++) {
      next[j] ^= poly[j]
      next[j + 1] ^= gfMul(poly[j], root)
    }
    poly = next
  }
  return poly
}

function rsRemainder(data, ecCount) {
  const gen = getRsGenerator(ecCount)
  const buf = new Array(data.length + ecCount).fill(0)
  for (let i = 0; i < data.length; i++) buf[i] = data[i]
  for (let i = 0; i < data.length; i++) {
    const factor = buf[i]
    if (factor !== 0) {
      for (let j = 0; j < gen.length; j++) {
        buf[i + j] ^= gfMul(gen[j], factor)
      }
    }
  }
  return buf.slice(data.length)
}

function encodeBytes(text) {
  const bytes = new TextEncoder().encode(String(text || ''))
  let version = -1
  for (let v = 1; v < VERSION_SPECS_M.length; v++) {
    const totalData = VERSION_SPECS_M[v][0]
    // 4 bits modo + 8 bits longitud + 4 bits terminador = 2 bytes overhead (v1-v9 Byte mode)
    if (bytes.length + 2 <= totalData) {
      version = v
      break
    }
  }
  if (version === -1) {
    throw new Error('Texto demasiado largo para QR v8 M')
  }

  const [totalData, ecPerBlock, g1Count, g1Len, g2Count, g2Len] = VERSION_SPECS_M[version]
  const bits = []
  const pushBits = (val, count) => {
    for (let i = count - 1; i >= 0; i--) {
      bits.push((val >>> i) & 1)
    }
  }

  // Modo Byte (0100) + longitud 8 bits
  pushBits(0b0100, 4)
  pushBits(bytes.length, 8)
  for (const b of bytes) pushBits(b, 8)

  // Terminador (hasta 4 ceros) y alineación a 8 bits
  const maxBits = totalData * 8
  const termLen = Math.min(4, maxBits - bits.length)
  for (let i = 0; i < termLen; i++) bits.push(0)
  while (bits.length % 8 !== 0) bits.push(0)

  const codewords = []
  for (let i = 0; i < bits.length; i += 8) {
    let val = 0
    for (let j = 0; j < 8; j++) val = (val << 1) | bits[i + j]
    codewords.push(val)
  }

  // Padding alterno 0xEC, 0x11
  let padToggle = 0
  while (codewords.length < totalData) {
    codewords.push(padToggle % 2 === 0 ? 0xec : 0x11)
    padToggle++
  }

  // Bloques + ECC Reed-Solomon + intercalado
  const dataBlocks = []
  const ecBlocks = []
  let offset = 0
  for (let i = 0; i < g1Count; i++) {
    const blk = codewords.slice(offset, offset + g1Len)
    offset += g1Len
    dataBlocks.push(blk)
    ecBlocks.push(rsRemainder(blk, ecPerBlock))
  }
  for (let i = 0; i < g2Count; i++) {
    const blk = codewords.slice(offset, offset + g2Len)
    offset += g2Len
    dataBlocks.push(blk)
    ecBlocks.push(rsRemainder(blk, ecPerBlock))
  }

  const finalCodewords = []
  const maxDataLen = Math.max(g1Len, g2Len)
  for (let i = 0; i < maxDataLen; i++) {
    for (const blk of dataBlocks) {
      if (i < blk.length) finalCodewords.push(blk[i])
    }
  }
  for (let i = 0; i < ecPerBlock; i++) {
    for (const ec of ecBlocks) {
      finalCodewords.push(ec[i])
    }
  }

  return { version, finalCodewords }
}

function buildMatrix(version, finalCodewords) {
  const size = 17 + version * 4
  // -1 = sin asignar, 0 = blanco, 1 = negro
  const grid = Array.from({ length: size }, () => new Int8Array(size).fill(-1))
  const isFunc = Array.from({ length: size }, () => new Uint8Array(size))

  const setFunc = (r, c, val) => {
    if (r >= 0 && r < size && c >= 0 && c < size) {
      grid[r][c] = val ? 1 : 0
      isFunc[r][c] = 1
    }
  }

  const drawFinder = (top, left) => {
    for (let r = -1; r <= 7; r++) {
      for (let c = -1; c <= 7; c++) {
        const rr = top + r
        const cc = left + c
        if (rr < 0 || rr >= size || cc < 0 || cc >= size) continue
        const inOuter = r >= 0 && r <= 6 && c >= 0 && c <= 6 && (r === 0 || r === 6 || c === 0 || c === 6)
        const inInner = r >= 2 && r <= 4 && c >= 2 && c <= 4
        setFunc(rr, cc, inOuter || inInner ? 1 : 0)
      }
    }
  }

  drawFinder(0, 0)
  drawFinder(0, size - 7)
  drawFinder(size - 7, 0)

  // Timing patterns
  for (let i = 8; i < size - 8; i++) {
    const bit = i % 2 === 0 ? 1 : 0
    if (!isFunc[6][i]) setFunc(6, i, bit)
    if (!isFunc[i][6]) setFunc(i, 6, bit)
  }

  // Dark module
  setFunc(size - 8, 8, 1)

  // Alignment patterns
  const align = ALIGNMENT_POS[version]
  for (const ar of align) {
    for (const ac of align) {
      if (isFunc[ar][ac]) continue
      for (let r = -2; r <= 2; r++) {
        for (let c = -2; c <= 2; c++) {
          const val = Math.abs(r) === 2 || Math.abs(c) === 2 || (r === 0 && c === 0) ? 1 : 0
          setFunc(ar + r, ac + c, val)
        }
      }
    }
  }

  // Reservar zona de Format Info (15 bits alrededor de finders) y Version Info (v>=7)
  for (let i = 0; i <= 8; i++) {
    if (i !== 6) {
      isFunc[8][i] = 1
      isFunc[i][8] = 1
    }
  }
  for (let i = 0; i < 8; i++) {
    isFunc[8][size - 1 - i] = 1
    isFunc[size - 1 - i][8] = 1
  }
  if (version >= 7) {
    // Version info 6x3 blocks
    let rem = version
    for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >>> 11) * 0x1f25)
    const vBits = (version << 12) | rem
    for (let i = 0; i < 18; i++) {
      const bit = (vBits >>> i) & 1
      const a = size - 11 + (i % 3)
      const b = Math.floor(i / 3)
      setFunc(a, b, bit)
      setFunc(b, a, bit)
    }
  }

  // Colocar bits de datos en zigzag de derecha a izquierda en pares de columnas
  const bitStream = []
  for (const cw of finalCodewords) {
    for (let b = 7; b >= 0; b--) bitStream.push((cw >>> b) & 1)
  }

  let bitIdx = 0
  let upward = true
  for (let col = size - 1; col >= 1; col -= 2) {
    if (col === 6) col-- // Saltar columna de timing
    for (let step = 0; step < size; step++) {
      const r = upward ? size - 1 - step : step
      for (let dc = 0; dc < 2; dc++) {
        const c = col - dc
        if (!isFunc[r][c]) {
          grid[r][c] = bitIdx < bitStream.length ? bitStream[bitIdx++] : 0
        }
      }
    }
    upward = !upward
  }

  // Aplicar mejor máscara (0..7) minimizando penalidad ISO
  let bestMask = 0
  let bestScore = Infinity
  let bestGrid = null

  for (let mask = 0; mask < 8; mask++) {
    const cand = grid.map((row) => new Int8Array(row))
    for (let r = 0; r < size; r++) {
      for (let c = 0; c < size; c++) {
        if (isFunc[r][c]) continue
        let invert = false
        switch (mask) {
          case 0: invert = (r + c) % 2 === 0; break
          case 1: invert = r % 2 === 0; break
          case 2: invert = c % 3 === 0; break
          case 3: invert = (r + c) % 3 === 0; break
          case 4: invert = (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0; break
          case 5: invert = ((r * c) % 2) + ((r * c) % 3) === 0; break
          case 6: invert = (((r * c) % 2) + ((r * c) % 3)) % 2 === 0; break
          case 7: invert = (((r + c) % 2) + ((r * c) % 3)) % 2 === 0; break
        }
        if (invert) cand[r][c] ^= 1
      }
    }

    writeFormatBits(cand, mask)
    const score = calcPenalty(cand)
    if (score < bestScore) {
      bestScore = score
      bestMask = mask
      bestGrid = cand
    }
  }

  return { size, mask: bestMask, modules: bestGrid }
}

function writeFormatBits(mat, mask) {
  const size = mat.length
  // ECC Level M = 00 -> data = (00 << 3) | mask = mask
  const data = mask & 0b111
  let rem = data
  for (let i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >>> 9) * 0x537)
  const raw = ((data << 10) | rem) ^ 0x5412

  for (let i = 0; i < 15; i++) {
    const bit = (raw >>> i) & 1
    // Vertical cerca de top-left y bottom-left
    if (i < 6) mat[i][8] = bit
    else if (i < 8) mat[i + 1][8] = bit
    else mat[size - 15 + i][8] = bit

    // Horizontal cerca de top-left y top-right
    if (i < 8) mat[8][size - 1 - i] = bit
    else if (i < 9) mat[8][15 - i] = bit
    else mat[8][14 - i] = bit
  }
}

function calcPenalty(mat) {
  const size = mat.length
  let penalty = 0

  // 1. Filas y columnas con >=5 iguales consecutivos
  for (let r = 0; r < size; r++) {
    let runR = 1
    let runC = 1
    for (let i = 1; i < size; i++) {
      if (mat[r][i] === mat[r][i - 1]) runR++
      else {
        if (runR >= 5) penalty += 3 + (runR - 5)
        runR = 1
      }
      if (mat[i][r] === mat[i - 1][r]) runC++
      else {
        if (runC >= 5) penalty += 3 + (runC - 5)
        runC = 1
      }
    }
    if (runR >= 5) penalty += 3 + (runR - 5)
    if (runC >= 5) penalty += 3 + (runC - 5)
  }

  // 2. Bloques 2x2
  for (let r = 0; r < size - 1; r++) {
    for (let c = 0; c < size - 1; c++) {
      const v = mat[r][c]
      if (v === mat[r][c + 1] && v === mat[r + 1][c] && v === mat[r + 1][c + 1]) {
        penalty += 3
      }
    }
  }

  // 3. Patrones finder-like 1:1:3:1:1
  const matchPattern = (arr) => {
    const p1 = [1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0]
    const p2 = [0, 0, 0, 0, 1, 0, 1, 1, 1, 0, 1]
    let cnt = 0
    for (let i = 0; i <= arr.length - 11; i++) {
      let ok1 = true
      let ok2 = true
      for (let k = 0; k < 11; k++) {
        if (arr[i + k] !== p1[k]) ok1 = false
        if (arr[i + k] !== p2[k]) ok2 = false
      }
      if (ok1 || ok2) cnt++
    }
    return cnt
  }
  for (let r = 0; r < size; r++) {
    penalty += matchPattern(mat[r]) * 40
    const colArr = new Int8Array(size)
    for (let c = 0; c < size; c++) colArr[c] = mat[c][r]
    penalty += matchPattern(colArr) * 40
  }

  // 4. Balance claro/oscuro
  let dark = 0
  for (let r = 0; r < size; r++) {
    for (let c = 0; c < size; c++) dark += mat[r][c]
  }
  const pct = (dark * 100) / (size * size)
  const k = Math.abs(Math.trunc(pct) - 50) / 5
  penalty += Math.floor(k) * 10

  return penalty
}

/**
 * Genera el SVG path (`d`) para un código QR escaneable (con margen quiet-zone de 4 módulos).
 */
export function generateQrSvgData(text) {
  const { version, finalCodewords } = encodeBytes(text)
  const { size, modules } = buildMatrix(version, finalCodewords)
  const quiet = 4
  const viewBoxSize = size + quiet * 2
  const paths = []

  for (let r = 0; r < size; r++) {
    let startC = -1
    for (let c = 0; c <= size; c++) {
      const val = c < size ? modules[r][c] : 0
      if (val === 1 && startC === -1) {
        startC = c
      } else if (val === 0 && startC !== -1) {
        const len = c - startC
        paths.push(`M${startC + quiet},${r + quiet}h${len}v1h-${len}z`)
        startC = -1
      }
    }
  }

  return {
    version,
    size,
    viewBox: `0 0 ${viewBoxSize} ${viewBoxSize}`,
    pathData: paths.join('')
  }
}
