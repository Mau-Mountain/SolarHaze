const MUSICAL_VARIANT_WORDS = [
  'live',
  'demo',
  'acoustic',
  'acustico',
  'unplugged',
  'remix',
  'cover',
  'sped',
  'speed',
  'slowed',
  'nightcore',
  'daycore',
  'instrumental',
  'karaoke',
  'acapella',
  'backing',
  'muted',
  'parody',
  'reprise',
  'part',
  'pt',
  'japanese',
  'spanish',
  'english'
]

const EDITION_NOISE_KEYWORDS = [
  'remaster',
  'deluxe',
  'bonus',
  'single version',
  'album version',
  'radio edit',
  'explicit',
  'clean',
  'mono',
  'stereo',
  'feat.',
  'feat ',
  'ft.',
  'ft ',
  'con ',
  'with ',
  'official',
  'audio',
  'video',
  'lyric',
  'mv',
  'hd',
  '4k',
  'visualizer',
  'anniversary',
  'reissue',
  'expanded',
  'digital',
  'original mix',
  'edit',
  'version'
]

function normAlphaNum(str) {
  return String(str || '')
    .replace(/\u00a0/g, ' ')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()
    .replace(/\s+/g, ' ')
}

function isEditionNoise(seg) {
  const lower = String(seg || '').trim().toLowerCase()
  if (!lower) return false
  const padded = ` ${normAlphaNum(lower)} `
  if (MUSICAL_VARIANT_WORDS.some((w) => padded.includes(` ${w} `))) return false
  if (/^\d{4}$/.test(lower)) return true
  return EDITION_NOISE_KEYWORDS.some((kw) => lower.includes(kw))
}

export function stripEditionTags(title) {
  let s = String(title || '').replace(/\u00a0/g, ' ').trim()
  if (!s) return ''

  s = s.replace(/\(([^()]*)\)/g, (m, inner) => (isEditionNoise(inner) ? ' ' : m))
  s = s.replace(/\[([^\[\]]*)\]/g, (m, inner) => (isEditionNoise(inner) ? ' ' : m))
  s = s.replace(/【([^【】]*)】/g, (m, inner) => (isEditionNoise(inner) ? ' ' : m))

  for (const sep of [' - ', ' – ', ' — ']) {
    const idx = s.lastIndexOf(sep)
    if (idx > 0) {
      const head = s.slice(0, idx).trim()
      const tail = s.slice(idx + sep.length).trim()
      if (head && isEditionNoise(tail)) {
        s = head
      }
    }
  }

  return s.replace(/\s+/g, ' ').trim()
}

export function primaryArtistClean(artist) {
  let best = String(artist || '').replace(/\u00a0/g, ' ').trim()
  for (const sep of [',', ';', ' feat.', ' feat ', ' ft.', ' ft ', ' y ', ' con ']) {
    const idx = best.toLowerCase().indexOf(sep)
    if (idx > 0) {
      const head = best.slice(0, idx).trim()
      if (head) best = head
    }
  }
  return best.trim()
}

export function canonicalTrackKey(artist, title) {
  const a = normAlphaNum(primaryArtistClean(artist))
  const t = normAlphaNum(stripEditionTags(title))
  if (!t) return ''
  return `${a}::${t}`
}
