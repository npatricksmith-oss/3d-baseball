// Pure recording validation for Three.js replays (docs/data-formats.md §5.1).
// Works in both browsers and Node without external dependencies.

const MAX_PLAY_DURATION_S = 120
const SUPPORTED_MAJOR_VERSION = 1
export const CHECKSUM_KEYS = ['checksum', 'sha256', 'digest', 'timeline_md5']

// Compact RFC 1321 MD5 so timeline_md5 checks work in browsers as well as Node
// (Web Crypto does not expose MD5).
const MD5_SHIFTS = [
  7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
  5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
  4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
  6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
]
const MD5_K = Array.from({ length: 64 }, (_, i) =>
  Math.floor(Math.abs(Math.sin(i + 1)) * 0x100000000) >>> 0,
)

export function md5Hex(input) {
  const bytes = input instanceof Uint8Array ? input : new TextEncoder().encode(String(input))
  const bitLen = bytes.length * 8
  const paddedLen = (((bytes.length + 8) >>> 6) + 1) << 6
  const buf = new Uint8Array(paddedLen)
  buf.set(bytes)
  buf[bytes.length] = 0x80
  const view = new DataView(buf.buffer)
  view.setUint32(paddedLen - 8, bitLen >>> 0, true)
  view.setUint32(paddedLen - 4, Math.floor(bitLen / 0x100000000) >>> 0, true)

  let a0 = 0x67452301
  let b0 = 0xefcdab89
  let c0 = 0x98badcfe
  let d0 = 0x10325476

  for (let offset = 0; offset < paddedLen; offset += 64) {
    let a = a0
    let b = b0
    let c = c0
    let d = d0
    for (let i = 0; i < 64; i++) {
      let f
      let g
      if (i < 16) {
        f = (b & c) | (~b & d)
        g = i
      } else if (i < 32) {
        f = (d & b) | (~d & c)
        g = (5 * i + 1) % 16
      } else if (i < 48) {
        f = b ^ c ^ d
        g = (3 * i + 5) % 16
      } else {
        f = c ^ (b | ~d)
        g = (7 * i) % 16
      }
      f = (f + a + MD5_K[i] + view.getUint32(offset + g * 4, true)) >>> 0
      a = d
      d = c
      c = b
      const s = MD5_SHIFTS[i]
      b = (b + (((f << s) | (f >>> (32 - s))) >>> 0)) >>> 0
    }
    a0 = (a0 + a) >>> 0
    b0 = (b0 + b) >>> 0
    c0 = (c0 + c) >>> 0
    d0 = (d0 + d) >>> 0
  }

  const out = new Uint8Array(16)
  const outView = new DataView(out.buffer)
  outView.setUint32(0, a0, true)
  outView.setUint32(4, b0, true)
  outView.setUint32(8, c0, true)
  outView.setUint32(12, d0, true)
  return [...out].map((v) => v.toString(16).padStart(2, '0')).join('')
}

export async function sha256Hex(input) {
  const bytes = input instanceof Uint8Array ? input : new TextEncoder().encode(String(input))
  const subtle = globalThis.crypto?.subtle
  if (!subtle) return null
  const digest = await subtle.digest('SHA-256', bytes)
  return [...new Uint8Array(digest)].map((v) => v.toString(16).padStart(2, '0')).join('')
}

function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

function isFiniteVec3(vec) {
  return (
    Array.isArray(vec) &&
    vec.length >= 3 &&
    Number.isFinite(vec[0]) &&
    Number.isFinite(vec[1]) &&
    Number.isFinite(vec[2])
  )
}

function stripKey(obj, key) {
  const copy = { ...obj }
  delete copy[key]
  return JSON.stringify(copy)
}

async function verifyChecksumField(obj, key, label, rawBytes, errors) {
  const expected = obj[key]
  if (expected == null) return
  if (typeof expected !== 'string') {
    errors.push(`${label} has an invalid ${key} value.`)
    return
  }
  const clean = expected.trim().toLowerCase()
  const isMd5 = key === 'timeline_md5' || clean.length === 32
  const isSha256 = clean.length === 64
  if (!/^[0-9a-f]+$/.test(clean) || (!isMd5 && !isSha256) || (key === 'timeline_md5' && clean.length !== 32)) {
    errors.push(`${label} has a malformed checksum (${key}).`)
    return
  }
  if (key === 'timeline_md5') {
    if (!rawBytes) return
    const actual = md5Hex(rawBytes)
    if (actual !== clean) {
      errors.push(`${label} checksum mismatch (${key}): this file may be damaged or edited.`)
    }
    return
  }
  const payload = rawBytes ?? stripKey(obj, key)
  if (clean.length === 32) {
    const actual = md5Hex(payload)
    if (actual !== clean) {
      errors.push(`${label} checksum mismatch (${key}): this file may be damaged or edited.`)
    }
    return
  }
  const actual = await sha256Hex(payload)
  if (actual && actual !== clean) {
    errors.push(`${label} checksum mismatch (${key}): this file may be damaged or edited.`)
  }
}

function checkVersion(data, errors) {
  for (const field of ['schemaVersion', 'formatVersion', 'version']) {
    if (data[field] == null) continue
    const raw = data[field]
    const match =
      typeof raw === 'number' && Number.isFinite(raw)
        ? [String(Math.trunc(raw)), raw]
        : typeof raw === 'string'
          ? raw.trim().match(/^(\d+)(?:\.\d+)*$/)
          : null
    if (!match) {
      errors.push(`This recording has an unreadable format version (${String(raw)}).`)
      return
    }
    const major = Number(match[1])
    if (major !== SUPPORTED_MAJOR_VERSION) {
      errors.push(
        `This recording uses format version ${raw}, which this viewer does not support (expected version ${SUPPORTED_MAJOR_VERSION}).`,
      )
      return
    }
  }
}

function checkPark(park, errors, warnings) {
  if (!isPlainObject(park)) {
    errors.push('This recording is missing its ballpark layout.')
    return
  }
  if (!Number.isFinite(park.base) || park.base <= 0) {
    errors.push('The ballpark base distance is missing or invalid.')
  }
  if (!Number.isFinite(park.rubber)) {
    errors.push('The ballpark pitching rubber position is missing or invalid.')
  }
  if (!Array.isArray(park.fence) || park.fence.length < 3) {
    errors.push('The ballpark outfield fence outline is missing or incomplete.')
  } else {
    for (let i = 0; i < park.fence.length; i++) {
      const pt = park.fence[i]
      if (!Array.isArray(pt) || pt.length < 2 || !Number.isFinite(pt[0]) || !Number.isFinite(pt[1])) {
        errors.push(`The ballpark fence outline has an invalid coordinate at point ${i + 1}.`)
        break
      }
    }
  }
  if (!Array.isArray(park.foulWalls) || park.foulWalls.length === 0) {
    warnings.add('This older save has no foul-wall layout, so substitute scenery walls are shown.')
  }
  if (Array.isArray(park.fence) && (!Array.isArray(park.heights) || park.heights.length !== park.fence.length)) {
    warnings.add('This older save has no full fence-height profile, so a single wall height is used.')
  }
}

async function checkPlay(play, position, data, seenIndices, errors, warnings) {
  const label = `Play ${position + 1}`
  if (!isPlainObject(play)) {
    errors.push(`${label} is unreadable or corrupted.`)
    return
  }
  const isPickoff = play.pitch?.call === 'Pickoff'
  const idx = play.index
  if (idx == null) {
    if (!isPickoff) {
      errors.push(`${label} is missing its play number.`)
    }
  } else if (!Number.isInteger(idx) || idx < 0) {
    errors.push(`${label} has an invalid play number (${String(idx)}).`)
  } else if (seenIndices.has(idx)) {
    errors.push(`Duplicate play number #${idx} found in this recording.`)
  } else {
    seenIndices.add(idx)
  }

  const display = Number.isInteger(idx) && idx >= 0 ? `Play #${idx}` : label
  for (const key of CHECKSUM_KEYS) {
    if (play[key] != null) {
      await verifyChecksumField(play, key, display, play.timelineBytes ?? null, errors)
    }
  }

  if (!Number.isFinite(play.duration) || play.duration <= 0 || play.duration > MAX_PLAY_DURATION_S) {
    errors.push(
      `${display} has an invalid duration (${String(play.duration)} s; expected between 0 and ${MAX_PLAY_DURATION_S} s).`,
    )
  }

  if (!Array.isArray(play.ball) || play.ball.length === 0) {
    errors.push(`${display} is missing its ball track.`)
  } else {
    for (let k = 0; k < play.ball.length; k++) {
      const knot = play.ball[k]
      if (!Array.isArray(knot) || !Number.isFinite(knot[0]) || !isFiniteVec3(knot[1])) {
        errors.push(`${display} has a corrupted ball position at sample ${k + 1}.`)
        break
      }
      if (knot[2] != null && !isFiniteVec3(knot[2])) {
        errors.push(`${display} has a corrupted ball velocity at sample ${k + 1}.`)
        break
      }
    }
  }

  if (play.ballSpin != null) {
    const spin = play.ballSpin
    if (!Array.isArray(spin) || spin.some((s, i) =>
      !Array.isArray(s) || !Number.isFinite(s[0]) || !Number.isFinite(s[1]) ||
      s[0] >= s[1] || (i > 0 && s[0] < spin[i - 1][1]) || !isFiniteVec3(s[2])
    )) errors.push(`${display} has an invalid ball spin interval.`)
  }

  if (!Array.isArray(play.actors) || play.actors.length === 0) {
    errors.push(`${display} has no players recorded.`)
  } else {
    for (let a = 0; a < play.actors.length; a++) {
      const actor = play.actors[a]
      if (!isPlainObject(actor) || !Number.isFinite(actor.id) || !Array.isArray(actor.track) || actor.track.length === 0) {
        errors.push(`${display} has an invalid or empty player track.`)
        break
      }
      let badSample = false
      for (let k = 0; k < actor.track.length; k++) {
        const sample = actor.track[k]
        if (!Array.isArray(sample) || !Number.isFinite(sample[0]) || !isFiniteVec3(sample[1])) {
          errors.push(`${display} has a corrupted player position for player ${actor.id}.`)
          badSample = true
          break
        }
      }
      if (badSample) break
    }
  }

  if (play.pitch != null) {
    if (!isPlainObject(play.pitch)) {
      errors.push(`${display} has unreadable pitch metadata.`)
    } else {
      const hasBatter = typeof play.pitch.batter === 'string' && play.pitch.batter.trim().length > 0
      const hasPitcher = typeof play.pitch.pitcher === 'string' && play.pitch.pitcher.trim().length > 0
      if (!hasBatter || !hasPitcher) {
        warnings.add('This older save is missing player names, so substitute names are used.')
      }
      if (!isPlainObject(play.pitch.before) || !isPlainObject(play.pitch.after)) {
        warnings.add('This older save is missing scoreboard state for some pitches.')
      }
      if ((data.game != null || data.day != null) && !Array.isArray(data.kits)) {
        warnings.add('This older save has no team uniform colors, so default uniforms are used.')
      }
    }
  }
}

export async function validateReplay(data, options = {}) {
  const errors = []
  const warnings = new Set()

  if (!isPlainObject(data)) {
    return {
      ok: false,
      errors: ['This file is not a valid 3D Baseball recording.'],
      warnings: [],
    }
  }

  checkVersion(data, errors)

  if (options.expectedChecksum != null) {
    const clean = String(options.expectedChecksum).trim().toLowerCase()
    const key = clean.length === 32 ? 'timeline_md5' : 'sha256'
    const payload = options.rawBytes ?? new TextEncoder().encode(JSON.stringify(data))
    await verifyChecksumField({ [key]: clean }, key, 'Recording', payload, errors)
  }
  for (const key of CHECKSUM_KEYS) {
    if (data[key] != null) {
      await verifyChecksumField(data, key, 'Recording', options.timelineBytes ?? null, errors)
    }
  }

  checkPark(data.park, errors, warnings)

  if (!Array.isArray(data.plays) || data.plays.length === 0) {
    errors.push('This recording contains no plays.')
  } else {
    const seenIndices = new Set()
    for (let i = 0; i < data.plays.length; i++) {
      await checkPlay(data.plays[i], i, data, seenIndices, errors, warnings)
      if (errors.length >= 12) {
        errors.push('Stopped checking after finding multiple problems in this recording.')
        break
      }
    }
    if (options.expectedPlay != null) {
      if (!Number.isInteger(options.expectedPlay) || !seenIndices.has(options.expectedPlay)) {
        errors.push(`Play #${options.expectedPlay} was not found in this recording.`)
      }
    }
  }

  return {
    ok: errors.length === 0,
    errors,
    warnings: [...warnings],
  }
}

export async function parseReplayText(text, options = {}) {
  if (typeof text !== 'string' || !text.trim()) {
    return {
      ok: false,
      data: null,
      errors: ['This recording file is empty or unreadable.'],
      warnings: [],
    }
  }
  let data
  try {
    data = JSON.parse(text)
  } catch {
    return {
      ok: false,
      data: null,
      errors: ['This file could not be read as a valid JSON recording (it may be truncated or not a replay file).'],
      warnings: [],
    }
  }
  const result = await validateReplay(data, {
    ...options,
    rawBytes: options.rawBytes ?? new TextEncoder().encode(text),
  })
  return { ...result, data: result.ok ? data : null }
}
