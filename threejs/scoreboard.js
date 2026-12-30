import { control } from './launcher-link.js'
import { scoreFrame, scoreHistory } from './park-board.js'
import { poseAt } from './tracks.js'

const M_TO_FT = 3.28084
const CLOSE_MARGIN_S = 0.15
const CAPTION_BASES = ['home', '1st', '2nd', '3rd', 'home']

function isOverFenceHomeRun(play) {
  const summary = play?.summary ?? ''
  return /\bhome run\b/i.test(summary) && !/inside-the-park/i.test(summary)
}

export function contactTime(play) {
  if (play?.pitch?.contact != null) return play.pitch.contact
  if (play?.pitch && play.pitch.contact == null) return null
  const ball = play?.ball ?? []
  for (let i = 1; i < ball.length; i++) {
    if (ball[i][0] === ball[i - 1][0]) return ball[i][0]
  }
  return null
}

// Projected/landing home run distance (ft) from explicit telemetry when
// present, otherwise the final ball knot's horizontal distance from home.
export function homeRunDistanceFt(play, contactAt) {
  const p = play?.pitch
  const explicitFt = p?.distanceFt ?? play?.distanceFt
  if (Number.isFinite(explicitFt) && explicitFt > 0) return explicitFt
  const explicitM = p?.projectedDistanceM ?? play?.projectedDistanceM
  if (Number.isFinite(explicitM) && explicitM > 0) return explicitM * M_TO_FT
  const ball = play?.ball
  if (!ball?.length || contactAt == null) return null
  const last = ball.at(-1)
  if (!last || last[0] <= contactAt || !last[1]) return null
  const distM = Math.hypot(last[1][0], last[1][1])
  return Number.isFinite(distM) && distM >= 50 ? distM * M_TO_FT : null
}

export function homeRunCallAt(play) {
  if (!isOverFenceHomeRun(play)) return null
  const contactAt = contactTime(play)
  const last = play?.ball?.at(-1)
  if (contactAt == null || !last || last[0] <= contactAt) return null
  return last[0]
}

function withFullBatterName(summary, batter) {
  const full = typeof batter === 'string' ? batter.trim() : ''
  if (!full) return summary
  if (summary.toLowerCase().startsWith(full.toLowerCase() + ':')) return summary
  const match = summary.match(/^([^:]+):\s*(.*)$/)
  if (!match) return `${full}: ${summary}`
  const [, prefix, rest] = match
  if (full.toLowerCase().endsWith(prefix.trim().toLowerCase())) {
    return `${full}: ${rest}`
  }
  return summary
}

// Identify close base outs from umpire out signals and recorded runner tracks.
// Matches the simulator's bang-bang threshold (CLOSE_MARGIN_S = 0.15 s).
function closeOuts(play, signals, baseDist = 27.432) {
  if (!play || !signals?.length) return []
  const pitch = play.pitch
  if (pitch?.hitBatter || pitch?.call === 'HitByPitch' || pitch?.call === 'Foul') return []
  const afterSet = new Set((pitch?.after?.bases ?? []).filter((id) => id != null))
  const runners = (play.actors ?? []).filter((a) => !a.fielding && a.track?.length >= 2 && !afterSet.has(a.id))
  if (!runners.length) return []
  const d = baseDist / Math.SQRT2
  const bags = [
    { x: 0, y: 0 },
    { x: d, y: d },
    { x: 0, y: 2 * d },
    { x: -d, y: d },
    { x: 0, y: 0 },
  ]
  const found = []
  for (const s of signals) {
    if (s?.kind !== 'out' || !(s.base >= 1 && s.base <= 4) || !Number.isFinite(s.at)) continue
    const bag = bags[s.base]
    let best = null
    for (const r of runners) {
      const startT = r.track[0][0]
      const lastT = r.track.at(-1)[0]
      const sampleT = Math.min(s.at, lastT)
      const prevT = Math.max(startT, sampleT - 0.1)
      const dt = sampleT - prevT
      if (dt < 0.02) continue
      const pos = poseAt(r.track, sampleT).position
      const prev = poseAt(r.track, prevT).position
      const dist = Math.hypot(pos.x - bag.x, pos.y - bag.y)
      const prevDist = Math.hypot(prev.x - bag.x, prev.y - bag.y)
      const closingSpd = (prevDist - dist) / dt
      if (closingSpd < 2 || dist > 2.5) continue
      // Raw replays can stop a step short of the bag; carry the closing pace up to s.at.
      const extrapDt = Math.max(0, Math.min(0.25, s.at - sampleT))
      const remaining = Math.max(0, dist - closingSpd * extrapDt)
      const margin = remaining / closingSpd
      if (margin <= CLOSE_MARGIN_S && (!best || margin < best.margin)) {
        best = { base: s.base, baseName: CAPTION_BASES[s.base], at: s.at, margin }
      }
    }
    if (best) found.push(best)
  }
  return found.sort((a, b) => a.at - b.at)
}

// Show the game's counts and bases verbatim, including across a half change.
// Flag a contradictory runner result without announcing it as a valid steal.
// Enrich over-the-fence home runs (hitter, distance, exit speed) and close outs
// without duplicating details already present in the summary.
export function caption(play, options) {
  const text = captionOf(play, options)
  // No pitch shows an intentional walk, so the next one tells of it.
  return play?.pitch?.walked ? text + ' · Before this, an intentional walk to ' + play.pitch.walked : text
}

function captionOf(play, { signals = null, baseDist = 27.432 } = {}) {
  if (!play) return '—'
  const { hitBatter, call, batter } = play.pitch ?? {}
  if ((hitBatter || call === 'HitByPitch') && play.catches?.[0]?.throwAt != null) {
    // Older exports appended the steal. New timelines name the base as well.
    const pitch = play.summary.split(/ · (?:Stolen base|Caught stealing)|, (?:stole|caught stealing) /)[0]
    return pitch + ' · Dead ball · Recorded runner result conflicts with call'
  }
  if (typeof play.summary !== 'string') return play.summary
  let text = play.summary
  if (isOverFenceHomeRun(play)) {
    text = withFullBatterName(text, batter)
    const parts = []
    const contactAt = contactTime(play)
    if (!/\b\d+\s*ft\b/i.test(text)) {
      const distFt = homeRunDistanceFt(play, contactAt)
      if (distFt != null) parts.push(`${Math.round(distFt)} ft`)
    }
    if (!/\b\d+\s*mph\b/i.test(text)) {
      const exit = exitMetrics(play, contactAt)
      if (exit) parts.push(`${Math.round(exit.mph)} mph exit`)
    }
    if (parts.length) text += ' · ' + parts.join(' · ')
  } else if (signals?.length && !/\bclose (?:out|play)\b/i.test(text)) {
    const bases = [...new Set(closeOuts(play, signals, baseDist).map((c) => c.baseName))]
    if (bases.length) text += ` · Close out at ${bases.join(', ')}`
  }
  return text
}

const BASE_NAMES = ['1st', '2nd', '3rd']
const SVG_NS = 'http://www.w3.org/2000/svg'
// Diamond SVG coordinates in viewBox="0 0 38 30": 1st right, 2nd top, 3rd left, home bottom.
const DIAMOND_BASES = [
  { x: 28, y: 16 },
  { x: 19, y: 7 },
  { x: 10, y: 16 },
]

// Returns occupancy flags and a plain-language label for the three bases.
export function baseOccupancy(bases = []) {
  const occupied = [0, 1, 2].map((i) => bases[i] != null)
  const names = BASE_NAMES.filter((_, i) => occupied[i])
  const label = names.length ? names.join(', ') : 'Bases empty'
  return { occupied, names, label }
}

// Map world coordinates (metres, home at (0,0), 1st at (+d,+d), 2nd at (0,2d), 3rd at (-d,+d))
// onto the scoreboard diamond SVG viewBox (0 0 38 30).
export function worldToDiamond(x, y, baseDist = 27.432) {
  const d = baseDist / Math.SQRT2
  const sx = Math.max(2, Math.min(36, 19 + (x / d) * 9))
  const sy = Math.max(2, Math.min(28, 25 - (y / d) * 9))
  return { x: sx, y: sy }
}

// Whether a runner comes home on this track and, by time t, is already past
// first base. A home run hitter is as near the plate when he starts as when he scores.
function comingHome(track, t, baseDist) {
  if (!track || track.length < 2) return false
  const d = baseDist / Math.SQRT2
  let rounded = Infinity
  for (const [at, pos] of track) {
    if (pos[1] > d * 0.9) rounded = Math.min(rounded, at)
    if (rounded < Infinity && Math.hypot(pos[0], pos[1]) < 3) return t >= rounded
  }
  return false
}

// Compute live runner dots for the scoreboard diamond at replay time `t`.
// Follows the actual foul ruling and clears on the third out when the play is done.
export function runnerDots(play, t = 0, done = false, baseDist = 27.432) {
  const before = play?.pitch?.before
  const after = play?.pitch?.after
  if (!before || !after) return []
  const state = done ? after : before
  const isFoul = play.pitch.call === 'Foul'

  // Once the play finishes (including third out clearing after.bases), show authoritative bases.
  if (done) {
    const bases = isFoul ? before.bases : state.bases
    if (before.outs === 2 && after.outs === 0) return []
    const dots = []
    for (let i = 0; i < 3; i++) {
      if (bases[i] != null) {
        dots.push({ id: bases[i], ...DIAMOND_BASES[i], status: 'active' })
      }
    }
    return dots
  }

  const onBase = new Set((before.bases ?? []).filter((id) => id != null))
  const afterSet = new Set((after.bases ?? []).filter((id) => id != null))
  const actors = play.actors ?? []
  const dots = []

  for (const actor of actors) {
    if (actor.fielding || !actor.track?.length) continue
    // A man who has scored stays at the plate here while he walks off (scorer-finish.js).
    const track = actor.recorded ?? actor.track
    const startedOnBase = onBase.has(actor.id)
    const { position } = poseAt(track, t)
    const distFromHome = Math.hypot(position.x, position.y)
    // Hide the batter at home plate until they leave the box.
    if (!startedOnBase && distFromHome < 2.2) continue

    const pt = worldToDiamond(position.x, position.y, baseDist)
    let status = 'active'
    if (!isFoul && !afterSet.has(actor.id)) {
      const scored = comingHome(track, t, baseDist)
      if (scored && distFromHome < 3.5 && position.y < baseDist * 0.5) {
        status = 'scored'
      } else if (t >= (track.at(-1)[0] ?? 0) - 0.15) {
        status = 'out'
      }
    }
    dots.push({ id: actor.id, x: pt.x, y: pt.y, status })
  }
  return dots
}

// A runner on or leading off a filled base needs no dot as well.
export function dotsOffBase(dots, bases = []) {
  return dots.filter((dot) => dot.status !== 'active' ||
    !DIAMOND_BASES.some((bag, i) => bases[i] === dot.id && Math.hypot(dot.x - bag.x, dot.y - bag.y) < 2.6))
}

function renderRunnerDots(layer, dots) {
  if (!layer) return
  const doc = layer.ownerDocument ?? globalThis.document
  if (!doc?.createElementNS) return
  const nodes = dots.map((dot) => {
    const c = doc.createElementNS(SVG_NS, 'circle')
    c.setAttribute('class', dot.status === 'active' ? 'runner-dot' : `runner-dot ${dot.status}`)
    c.setAttribute('cx', dot.x.toFixed(1))
    c.setAttribute('cy', dot.y.toFixed(1))
    c.setAttribute('r', '2.5')
    return c
  })
  layer.replaceChildren(...nodes)
}

const MPS_TO_MPH = 2.23694
const PITCH_TYPE_NAMES = {
  1: 'Four-seam',
  2: 'Sinker',
  3: 'Cutter',
  4: 'Slider',
  5: 'Sweeper',
  6: 'Slurve',
  7: 'Curveball',
  8: 'Knuckle-curve',
  9: 'Changeup',
  10: 'Splitter',
  FourSeam: 'Four-seam',
  Sinker: 'Sinker',
  Cutter: 'Cutter',
  Slider: 'Slider',
  Sweeper: 'Sweeper',
  Slurve: 'Slurve',
  Curveball: 'Curveball',
  KnuckleCurve: 'Knuckle-curve',
  Changeup: 'Changeup',
  Splitter: 'Splitter',
}

export function formatPitchType(raw) {
  if (raw == null) return ''
  if (Object.hasOwn(PITCH_TYPE_NAMES, raw)) return PITCH_TYPE_NAMES[raw]
  if (typeof raw === 'string') return raw.trim()
  return ''
}

function roundDeg(deg) {
  const rounded = Math.round(deg)
  return Object.is(rounded, -0) ? 0 : rounded
}

// Find the interpolated moment when a non-contact pitch crosses home plate
// (y = 0), falling back to the final recorded ball knot.
function plateCrossingTime(ball) {
  if (!ball?.length) return null
  const plateY = 0
  for (let i = 1; i < ball.length; i++) {
    const [t0, p0] = ball[i - 1]
    const [t1, p1] = ball[i]
    if (p0[1] > plateY && p1[1] <= plateY) {
      const denom = p0[1] - p1[1]
      const frac = denom > 1e-9 ? (p0[1] - plateY) / denom : 0
      return t0 + (t1 - t0) * frac
    }
  }
  return ball.at(-1)[0]
}

// Read exit speed (mph) and launch angle (deg) from exported telemetry fields
// when present, otherwise derive them from the outgoing ball knot at contact.
export function exitMetrics(play, contactAt) {
  const p = play?.pitch
  const explicitMph = p?.exitSpeedMph ?? play?.exitSpeedMph
  const explicitMps = p?.exitSpeed ?? play?.exitSpeed
  const explicitDeg = p?.launchAngleDeg ?? play?.launchAngleDeg
  const explicitRad = p?.launchAngle ?? play?.launchAngle
  if (explicitMph != null && explicitDeg != null) {
    return { mph: explicitMph, angleDeg: explicitDeg }
  }
  if (explicitMps != null && explicitRad != null) {
    return { mph: explicitMps * MPS_TO_MPH, angleDeg: (explicitRad * 180) / Math.PI }
  }
  const ball = play?.ball
  if (!ball?.length || contactAt == null) return null
  // export.rs keeps equal-time incoming and outgoing knots at contact; take the last one.
  let idx = -1
  for (let i = 0; i < ball.length; i++) {
    if (ball[i][0] <= contactAt + 1e-5) idx = i
    else break
  }
  const vel = idx >= 0 ? ball[idx][2] : null
  if (!vel) return null
  const [vx, vy, vz] = vel
  const speed = Math.hypot(vx, vy, vz)
  const horiz = Math.hypot(vx, vy)
  if (!Number.isFinite(speed) || speed <= 1e-6) return null
  return {
    mph: speed * MPS_TO_MPH,
    angleDeg: (Math.atan2(vz, horiz) * 180) / Math.PI,
  }
}

// Speed and type: "81 mph Slider". An older recording has no type.
const velocity = (play) => `${Math.round(play.speed * MPS_TO_MPH)} mph`
const pitchType = (play) => formatPitchType(play.pitch?.pitchType ?? play.pitchType)

function pitchName(play) {
  return [velocity(play), pitchType(play)].filter(Boolean).join(' ')
}

// Pure time-aware HUD readout from (play, t, info). Hides pitch speed and type
// until the pitch crosses the plate, reaches contact, or ends in a catch/HBP,
// and reveals batted-ball exit speed and launch angle at/after contact.
export function pitchReadout(play, t = 0, info = null) {
  const empty = { visible: false, text: '', pitchText: '', exitText: '', revealAt: null, contactAt: null }
  if (!play || play.pitch?.call === 'Pickoff' || play.speed == null) return empty
  const contactAt = play.pitch ? (play.pitch.contact ?? null) : (info?.timing?.contact ?? null)
  let revealAt = contactAt
  if (revealAt == null) {
    revealAt = plateCrossingTime(play.ball)
    if (play.pitch?.hitBatter || play.pitch?.call === 'HitByPitch') {
      if (Number.isFinite(info?.ballEnd)) revealAt = revealAt == null ? info.ballEnd : Math.min(revealAt, info.ballEnd)
    }
    const firstCatch = play.catches?.[0]?.at
    if (revealAt == null && firstCatch != null) revealAt = firstCatch
  }
  if (revealAt == null || t < revealAt - 1e-7) {
    return { ...empty, revealAt, contactAt }
  }
  const pitchText = pitchName(play)

  let exitText = ''
  if (contactAt != null && t >= contactAt - 1e-7) {
    const exit = exitMetrics(play, contactAt)
    if (exit) exitText = `Exit ${Math.round(exit.mph)} mph · ${roundDeg(exit.angleDeg)}°`
  }
  const text = exitText ? `${pitchText} · ${exitText}` : pitchText
  return { visible: true, text, pitchText, exitText, revealAt, contactAt }
}

const NON_PITCH_CALLS = new Set(['Pickoff', 'IntentionalWalk', 'Time', 'Timeout'])

function isNonPitch(pitch) {
  return !pitch || NON_PITCH_CALLS.has(pitch.call)
}

function isHalfEnded(before, after) {
  if (!before || !after) return false
  return after.outs === 3 || after.top !== before.top || after.inning !== before.inning ||
    (before.outs === 2 && after.outs === 0)
}

function formatNumber(raw) {
  if (typeof raw === 'number') return Number.isFinite(raw) ? `#${raw}` : ''
  if (typeof raw === 'string' && /^\d+$/.test(raw.trim())) return `#${raw.trim()}`
  return ''
}

function formatPlayerTag({ name, number, position }) {
  const parts = []
  const num = formatNumber(number)
  if (num) parts.push(num)
  if (position) parts.push(String(position).trim())
  if (name) parts.push(String(name).trim())
  return parts.join(' ')
}

// Each pitch carries the batting agent id: (side << 8) | place in
// the order. Substitutes inherit that place (data-formats.md §2.4).
export function battingSlot(play) {
  const id = play?.batter
  if (!Number.isInteger(id) || id < 1 || id > 0x109) return null
  const slot = id & 0xff
  return slot >= 1 && slot <= 9 ? slot : null
}

// An accepted pinch hitter can replace the batter before the simulator sends
// the new pitch. Only the score box sees this copy. Keep the batting slot and
// every earlier pitch, and never carry the old hitter's number or stats over.
export function pendingHitter(plays, hitter) {
  const play = plays.at(-1)
  const batter = play?.actors?.find((a) => !a.fielding && a.id === play.batter)
  if (!hitter || !batter || hitter.id === batter.playerId) return plays
  const actors = play.actors.map((a) => a === batter ? { ...a, playerId: hitter.id, number: null } : a)
  const pitch = { ...play.pitch, batter: hitter.name, batterNumber: null, batterPosition: 'PH' }
  return [...plays.slice(0, -1), { ...play, actors, pitch }]
}

// Structured batter and pitcher matchup details from explicit play/actor fields.
// Omits uniform numbers and positions when the recording does not supply them.
export function matchupDetails(play) {
  const pitch = play?.pitch ?? {}
  const actors = play?.actors ?? []
  const batterActor = actors.find((a) => !a.fielding && a.id === play?.batter)
  const pitcherActor = actors.find((a) => a.fielding && (a.id & 127) === 1)
  return {
    batter: {
      name: pitch.batter ?? '',
      number: pitch.batterNumber ?? batterActor?.number ?? null,
      position: pitch.batterPosition ?? batterActor?.position ?? null,
    },
    pitcher: {
      name: pitch.pitcher ?? '',
      number: pitch.pitcherNumber ?? pitcherActor?.number ?? null,
      position: pitch.pitcherPosition ?? pitcherActor?.position ?? null,
    },
  }
}

export function formatMatchup(play) {
  const { batter, pitcher } = matchupDetails(play)
  const left = formatPlayerTag(batter)
  const right = formatPlayerTag(pitcher)
  return left && right ? `${left} vs ${right}` : left || right
}

function batterKey(play) {
  const before = play?.pitch?.before
  if (!before) return null
  const actor = play?.actors?.find((a) => !a.fielding && a.id === play?.batter)
  const side = before.top ? 'A' : 'H'
  if (actor?.playerId != null) return `${side}/p:${actor.playerId}`
  if (play?.pitch?.batter) return `${side}/n:${play.pitch.batter}`
  if (play?.batter != null) return `${side}/a:${play.batter}`
  return null
}

function parsePlateAppearance(play) {
  const pitch = play?.pitch
  if (!pitch || isNonPitch(pitch)) return null
  const before = pitch.before
  const after = pitch.after
  const batSide = before?.top ? 0 : 1
  const scored = before && after ? Math.max(0, (after.score?.[batSide] ?? 0) - (before.score?.[batSide] ?? 0)) : 0
  const body = (play.summary ?? '').replace(/^[^:]+:\s*/, '').trim()

  if (pitch.hitBatter || pitch.call === 'HitByPitch' || /^Hit by pitch\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 1, k: 0, sf: 0 }
  }
  if (/^Strikeout\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 1, sf: 0 }
  }
  if (/^(?:Intentional walk|Walk)\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 1, hbp: 0, k: 0, sf: 0 }
  }
  if (/^Sacrifice fly\b/i.test(body) || /^Double play: sacrifice fly\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 1 }
  }
  if (/^Sacrifice bunt\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^(?:Inside-the-park home run|Home run)\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 0, triples: 0, hr: 1, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^Triple\b(?! play)/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 0, triples: 1, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^(?:Ground-rule double|Double)\b(?! play)/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 1, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^Single\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^Reached on an? (?:(?:throwing |fielding |missed catch )?error|throw out of play)\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^(?:Double play|Triple play):/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  if (/^(?:Ground out|Fly out|Pop out|Line out|Infield fly|Force out|Batter out|Ball hit)\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0 }
  }
  return null
}

// Concise plain-English result of a completed plate appearance for the HUD (for example
// "Double to left" or "Struck out looking"), or '' for pitches that did not end a PA.
export function formatLastAtBat(play) {
  if (!parsePlateAppearance(play)) return ''
  const pitch = play?.pitch
  const body = (play.summary ?? '').replace(/^[^:]+:\s*/, '').trim()

  if (pitch?.hitBatter || pitch?.call === 'HitByPitch' || /^Hit by pitch\b/i.test(body)) {
    return 'Hit by pitch'
  }
  if (/^Strikeout looking\b/i.test(body)) return 'Struck out looking'
  if (/^Strikeout swinging\b/i.test(body)) return 'Struck out swinging'
  if (/^Strikeout on a foul bunt\b/i.test(body)) return 'Struck out on foul bunt'
  if (/^Strikeout on a missed bunt\b/i.test(body)) return 'Struck out on missed bunt'
  if (/^Strikeout\b/i.test(body)) return 'Struck out'
  if (/^Intentional walk\b/i.test(body)) return 'Intentional walk'
  if (/^Walk\b/i.test(body)) return 'Walked'
  if (/^Inside-the-park home run\b/i.test(body)) return 'Inside-the-park home run'
  if (/^Home run\b/i.test(body)) return 'Home run'
  if (/^Double play:\s*sacrifice fly\b/i.test(body)) return 'Double play (sac fly)'
  const sacFly = body.match(/^Sacrifice fly\b([^,]*)/i)
  if (sacFly) {
    const where = sacFly[1].trim()
    return where ? `Sacrifice fly ${where}` : 'Sacrifice fly'
  }
  const sacBunt = body.match(/^Sacrifice bunt\b([^,]*)/i)
  if (sacBunt) {
    const where = sacBunt[1].trim()
    return where ? `Sacrifice bunt ${where}` : 'Sacrifice bunt'
  }
  const hit = body.match(/^(Ground-rule double|Single|Double|Triple)\b(?! play)([^,]*)/i)
  if (hit) {
    const kind = hit[1]
    const raw = hit[2].trim()
    const bunted = /\bon a bunt$/i.test(raw)
    const where = raw.replace(/\s*on a bunt$/i, '').trim()
    if (bunted && /^single$/i.test(kind)) {
      return where ? `Bunt single ${where}` : 'Bunt single'
    }
    return where ? `${kind} ${where}` : kind
  }
  if (/^Triple play:/i.test(body)) return 'Triple play'
  const dp = body.match(/^Double play:\s*(.+)/i)
  if (dp) {
    const whereMatch = dp[1].match(/(?:ball hit|ground out|fly out|line out|pop out|infield fly)\s+(to [^,(]+)/i)
    const where = whereMatch ? whereMatch[1].replace(/\s*on a bunt$/i, '').trim() : ''
    return where ? `Double play ${where}` : 'Double play'
  }
  if (/^Reached on an? (?:(?:throwing |fielding |missed catch )?error|throw out of play)\b/i.test(body)) {
    return 'Reached on error'
  }
  const forceFirst = body.match(/^Force out at first on a ball hit (to [^,(]+)/i)
  if (forceFirst) {
    return `Ground out ${forceFirst[1].replace(/\s*on a bunt$/i, '').trim()}`
  }
  const forceHit = body.match(/^Force out\b.*?\bball hit (to [^,(]+)/i)
  if (forceHit) {
    return `Fielder's choice ${forceHit[1].replace(/\s*on a bunt$/i, '').trim()}`
  }
  if (/^Force out\b/i.test(body)) return "Fielder's choice"
  const fcHit = body.match(/^Ball hit (to [^,(]+)/i)
  if (fcHit) {
    return `Fielder's choice ${fcHit[1].replace(/\s*on a bunt$/i, '').trim()}`
  }
  if (/^Ball hit\b/i.test(body)) return "Fielder's choice"
  const out = body.match(/^(Ground out|Fly out|Line out|Pop out|Infield fly)\b([^,]*)/i)
  if (out) {
    const where = out[2].replace(/\s*on a bunt$/i, '').trim()
    return where ? `${out[1]} ${where}` : out[1]
  }
  if (/^Batter out\b/i.test(body)) return 'Out on the bases'
  return body.split(',')[0].trim()
}

// Hits and at-bats as a batting average: .284, or nothing before the first at-bat.
export function average([hits, atBats] = []) {
  return atBats > 0 ? (hits / atBats).toFixed(3).replace(/^0/, '') : ''
}

// The name without its first word: Evans, De La Cruz. A single name stays whole.
export function lastName(name) {
  return String(name ?? '').trim().replace(/^\S+\s+/, '')
}

// Format a batter's game line in broadcast order: H-AB, HR, 3B, 2B, RBI, BB, HBP, K.
export function formatBatterDay(line) {
  if (!line || !line.pa) return 'first time up'
  const parts = [`${line.h}-${line.ab}`]
  if (line.hr > 0) parts.push(line.hr > 1 ? `${line.hr} HR` : 'HR')
  if (line.triples > 0) parts.push(line.triples > 1 ? `${line.triples} 3B` : '3B')
  if (line.doubles > 0) parts.push(line.doubles > 1 ? `${line.doubles} 2B` : '2B')
  if (line.rbi > 0) parts.push(`${line.rbi} RBI`)
  if (line.bb > 0) parts.push(line.bb > 1 ? `${line.bb} BB` : 'BB')
  if (line.hbp > 0) parts.push(line.hbp > 1 ? `${line.hbp} HBP` : 'HBP')
  if (line.k > 0) parts.push(line.k > 1 ? `${line.k} K` : 'K')
  return parts.join(', ')
}

// Batter's game line through play `index` (including `index` only when `done`).
// Returns null if the recording does not start at the first pitch of the game.
export function batterDay(plays, index, done = false) {
  if (!startsGame(plays) || !plays[index]) return null
  const key = batterKey(plays[index])
  if (!key) return null
  const line = { pa: 0, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 0, sf: 0 }
  const end = done ? index : index - 1
  for (let j = 0; j <= end; j++) {
    if (batterKey(plays[j]) !== key) continue
    const pa = parsePlateAppearance(plays[j])
    if (!pa) continue
    for (const field of Object.keys(line)) line[field] += pa[field]
  }
  return { ...line, text: formatBatterDay(line) }
}

// What the batter at play `index` did in their previous completed plate appearance,
// or null on their first plate appearance or when the recording starts mid-game.
export function lastAtBat(plays, index) {
  if (!startsGame(plays) || !plays[index]) return null
  const key = batterKey(plays[index])
  if (!key) return null
  for (let j = index - 1; j >= 0; j--) {
    if (batterKey(plays[j]) !== key) continue
    const text = formatLastAtBat(plays[j])
    if (text) return text
  }
  return null
}

// The next hitters after the pitch on screen: the batting club's while its half goes on (`onDeck`,
// exported with every play), then the other club's (`dueUp`, on the play that ends a half).
// An older recording has no `onDeck`: there they are read from the pitches that follow, if none is missing.
export function dueUp(plays, index, count = 3, done = false) {
  const current = plays?.[index]
  if (!current || count <= 0) return { side: null, hitters: [], text: '' }
  const over = done && current.pitch?.lineScore?.final
  const switching = done && isHalfEnded(current.pitch?.before, current.pitch?.after)
  const batting = switching ? plays[index + 1] ?? current : current
  const top = switching && batting === current ? !current.pitch.before.top : batting.pitch?.before?.top
  const side = top == null ? null : top ? 0 : 1
  const exported = switching ? current.pitch.dueUp?.map(({ name }) => name) : current.pitch?.onDeck
  const names = over ? [] : exported ?? hittersAfter(plays, index, side, switching)
  const hitters = names.slice(0, count)
  return { side, hitters, text: hitters.length ? 'Due up: ' + hitters.map(lastName).join(', ') : '' }
}

function hittersAfter(plays, index, side, switching) {
  if (!startsGame(plays)) return []
  const seen = new Set(switching ? [] : [plays[index].batter])
  const names = []
  for (const { pitch, batter } of plays.slice(index + 1)) {
    if (!pitch?.batter || (pitch.before?.top ? 0 : 1) !== side || seen.has(batter)) continue
    seen.add(batter)
    names.push(pitch.batter)
  }
  return names
}

// Whether the recording begins with the first pitch of the game and leaves no play out
// (kept highlights do), so that its pitches and at-bats can be counted.
export function startsGame(plays) {
  const opening = plays[0]?.pitch?.before
  // A throw to a base has no number of its own.
  const numbers = plays.map((play) => play.index).filter((index) => index != null)
  if (numbers.some((index, i) => i && index - numbers[i - 1] > 1)) return false
  return !!opening?.top && opening.inning === 1 && !opening.outs && !opening.balls && !opening.strikes &&
    !opening.score.some(Boolean) && !opening.bases?.some((id) => id != null)
}

function pitcherKey(play) {
  const actor = play.actors?.find((a) => a.fielding && (a.id & 127) === 1)
  return play.pitch.before.top + '/' + (actor?.playerId ?? play.pitch.pitcher)
}

// For each play, the pitches its pitcher had thrown in the game before it.
// A recording that starts partway through a game cannot know: null.
export function pitchCounts(plays) {
  if (!startsGame(plays)) return null
  const thrown = new Map()
  return plays.map((play) => {
    const key = pitcherKey(play)
    const count = thrown.get(key) ?? 0
    if (!isNonPitch(play.pitch)) thrown.set(key, count + 1)
    return count
  })
}

// A pitch counts from the moment it leaves the hand.
export function pitchesThrown(plays, counts, i, t, done) {
  if (!counts || !plays[i]) return null
  const { pitch, ball } = plays[i]
  const released = !isNonPitch(pitch) && (t == null ? done : t >= (ball?.[0]?.[0] ?? 0))
  return counts[i] + Number(released)
}

// The newest pitch by the man on the mound, such as "81 mph Slider", or null before his first
// in this recording. The pitch in progress counts once its own speed is shown (pitchReadout).
function lastDelivery(plays, i, t, done, info) {
  const shown = t == null ? done : pitchReadout(plays[i], t, info).visible
  const key = pitcherKey(plays[i])
  for (let j = shown ? i : i - 1; j >= 0; j--) {
    const { pitch, speed } = plays[j]
    if (speed != null && !isNonPitch(pitch) && pitcherKey(plays[j]) === key) return plays[j]
  }
  return null
}

export function lastPitch(plays, i, t, done, info = null) {
  const last = lastDelivery(plays, i, t, done, info)
  return last && pitchName(last)
}

// Whether the moment on screen has been seen before: a close play shown again, a highlight, or in
// a live game anything before the latest moment he has watched (`seen`, on play `newest`).
// Stepping back through a recording is not a replay: nothing in it is live.
export function isReplay({ again, reel, live, index, newest, t, end, seen }) {
  return !!(again || reel || live && t < end && (index < newest || t < seen))
}

// Dark letters on a pale club color, white on the rest.
export function clubText(color) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16))
  return (299 * r + 587 * g + 114 * b) / 1000 > 150 ? '#111111' : '#ffffff'
}

// Names keep one size unless one is too long for its cell. Then both shrink
// together, so the box itself never grows. Returns the share of full size.
export function nameFit(room, widths) {
  return Math.min(1, ...widths.filter((w) => w > 0).map((w) => room / w))
}

function fitNames(board) {
  const cells = [...(board.querySelectorAll?.('.team-code') ?? [])]
  if (!cells.length) return
  board.style.setProperty('--fit', 1)
  const { paddingLeft, paddingRight } = getComputedStyle(cells[0])
  const room = cells[0].clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight)
  if (room > 0)
    board.style.setProperty('--fit', nameFit(room, cells.map((el) => el.firstElementChild.getBoundingClientRect().width)))
}

// `strip`, when given, is the line under the picture: who is batting against
// whom and the last play. The box itself holds only what a broadcast shows.
// `batting` holds each man's season hits and at-bats before this game, by player id.
// `thrown` holds the pitch counts that were kept with a saved play (pitchCounts of its whole game).
export function scoreboard(plays, board = document.getElementById('scoreboard'), codes, baseDist = 27.432, { strip, title, colors, live, batting, thrown: kept } = {}) {
  const [away, home] = codes ?? ['Away', 'Home']
  board.hidden = false
  const find = (selector, root = board) => root?.querySelector?.(selector) ?? null
  const put = (selector, text) => {
    const el = find(selector)
    if (el) el.textContent = text
    return el
  }
  const putOptional = (selector, text) => {
    const el = find(selector)
    if (!el) return null
    el.textContent = text
    el.hidden = !text
    return el
  }
  const setClubVars = (el, color) => {
    if (!el || !color) return
    el.style?.setProperty('--club', color)
    el.style?.setProperty('--club-text', clubText(color))
  }
  const sides = ['away', 'home']
  put('.bug-title', title ?? '')
  sides.forEach((side, i) => {
    setClubVars(find('.bug-team.' + side), colors?.[i])
  })
  const outsEl = find('.bug-outs')
  const outDots = outsEl ? [...outsEl.querySelectorAll('.out-dot')] : []
  const inningEl = find('.bug-inning')
  const diamond = find('.bases-diamond')
  const runnerLayer = find('.runner-dots', diamond)
  const history = scoreHistory(plays)
  const counts = kept ?? pitchCounts(plays)
  // Size the text independently of the aligned team and score cells.
  const cell = (selector, text) => {
    const el = find(selector)
    if (!el) return
    const inner = el.firstElementChild ?? el.appendChild(document.createElement('span'))
    inner.textContent = text
    el.classList.toggle('wide', text.length > 1)
  }
  sides.forEach((side, k) => cell(`.bug-team.${side} .team-code`, [away, home][k]))
  fitNames(board)
  // Measure again once the lettering has loaded.
  globalThis.document?.fonts?.load("700 16px 'Score Box'").then(() => fitNames(board), () => {})
  let previous
  let previousKey = ''
  return (i, done, t = null, info = null, signals = null) => {
    const play = plays[i]
    const game = live && i === plays.length - 1 ? control.live?.() : null
    const delivery = game?.pitch
    // The last entry can still supply the setup after an early order.
    // A scrub to release must not count the withdrawn ball as a pitch.
    if (delivery && (delivery.takenBack || game.unsure)) {
      done = false
      t = Math.min(t, play.ball[0][0] - 0.001)
    }
    const state = scoreFrame(play, done, t, signals)
    done = state === play.pitch.after
    if (done) game?.shown()
    if (runnerLayer) {
      renderRunnerDots(runnerLayer, dotsOffBase(runnerDots(play, t ?? 0, done, baseDist), state.bases))
    }
    const thrown = pitchesThrown(plays, counts, i, t, done)
    put('.bug-pitches', 'P: ' + (thrown ?? '–'))
    putOptional('.bug-pitcher-count', thrown == null ? '' : `${thrown} ${thrown === 1 ? 'pitch' : 'pitches'}`)
    const last = lastDelivery(plays, i, t, done, info)
    putOptional('.bug-velocity', last ? velocity(last) : '')
    putOptional('.bug-pitch-type', last ? pitchType(last) : '')
    const hrAt = t != null ? homeRunCallAt(play) : null
    const hrCalled = !done && hrAt != null && t >= hrAt - 1e-7
    const activeClose = !done && t != null && signals?.length
      ? closeOuts(play, signals, baseDist).findLast((c) => t >= c.at - 1e-7) ?? null
      : null
    const callKey = done && delivery?.over ? 'final' : hrCalled ? 'hr' : activeClose ? `close:${activeClose.base}` : ''
    if (previous?.i === i && previous.state.outs === state.outs && previous.done === done && previousKey === callKey) return previous
    previousKey = callKey
    const totals = history[i + Number(done)]
    const result = done
      ? caption(plays[i], { signals, baseDist })
      : hrCalled
        ? caption(plays[i], { baseDist })
        : activeClose
          ? `Close out at ${activeClose.baseName}`
          : caption(plays[i - 1])
    const { top, inning, outs, balls, strikes, bases } = state
    const matchup = matchupDetails(play)
    const matchupText = formatMatchup(play)
    const day = batterDay(plays, i, done)
    const priorAtBat = lastAtBat(plays, i)
    const nextUp = dueUp(plays, i, 3, done)
    previous = {
      ...totals,
      state,
      i,
      done,
      teams: [away, home],
      result,
      matchup,
      matchupText,
      batterDay: day,
      lastAtBat: priorAtBat,
      dueUp: nextUp,
    }
    if (colors) {
      const playTop = play.pitch.before?.top ?? top
      const battingColor = playTop ? colors[0] : colors[1]
      const fieldingColor = playTop ? colors[1] : colors[0]
      for (const target of [board, strip]) {
        target?.style?.setProperty('--batting-club', battingColor)
        target?.style?.setProperty('--batting-club-text', clubText(battingColor))
        target?.style?.setProperty('--fielding-club', fieldingColor)
        target?.style?.setProperty('--fielding-club-text', clubText(fieldingColor))
      }
      setClubVars(find('.bug-batter'), battingColor)
      setClubVars(find('.bug-pitcher'), fieldingColor)
    }
    // The newest pitch of a live game is its last one only when the game is over.
    const final = codes && done && i === plays.length - 1 && (delivery ? delivery.over : !live || !!play.pitch.lineScore?.final)
    const { label } = baseOccupancy(bases)
    // The whole score in words, for screen readers.
    put('.bug-sr-score', `${final ? 'Final' : `${top ? '▲' : '▼'} ${inning}`}    ${away} ${state.score[0]}    ${home} ${state.score[1]}`)
    sides.forEach((side, k) => {
      cell(`.bug-team.${side} .team-score`, String(state.score[k]))
    })
    if (inningEl) {
      inningEl.setAttribute('aria-label', final ? 'Final' : `${top ? 'Top' : 'Bottom'} of inning ${inning}`)
      put('.inning-number', final ? 'F' : String(inning))
      find('.half-top')?.classList.toggle('active', !final && top)
      find('.half-bottom')?.classList.toggle('active', !final && !top)
    }
    if (outsEl) {
      outsEl.setAttribute('aria-label', `${outs} ${outs === 1 ? 'out' : 'outs'}`)
      outDots.forEach((dot, k) => dot.classList.toggle('active', k < outs))
    }
    if (diamond) {
      const { occupied } = baseOccupancy(bases)
      for (const rect of diamond.querySelectorAll('.base'))
        rect.classList.toggle('occupied', Boolean(occupied[Number(rect.dataset.base)]))
      diamond.setAttribute('aria-label', label === 'Bases empty' ? label : `Runners on ${label}`)
    }
    put('.score-count', `${balls}-${strikes}`)
    const slot = battingSlot(play)
    const name = lastName(matchup.batter.name)
    putOptional('.bug-batter', slot && name ? `${slot}. ${name}` : name)
    putOptional('.bug-pitcher', lastName(matchup.pitcher.name))
    putOptional('.bug-batter-about', matchup.batter.position ?? '')
    const hitter = play.actors?.find((a) => !a.fielding && a.id === play.batter)
    putOptional('.bug-batter-average', average(batting?.[hitter?.playerId]))
    putOptional('.bug-batter-day', day?.text ?? '')?.classList?.toggle('numeric', !!day?.pa)
    putOptional('.bug-batter-last', priorAtBat ?? '')
    const lastAbRow = find('.bug-last-ab')
    if (lastAbRow) lastAbRow.hidden = !priorAtBat
    if (strip) {
      const matchupEl = find('.bug-matchup', strip)
      if (matchupEl) matchupEl.textContent = matchupText
      const dueEl = find('.bug-due-up', strip)
      if (dueEl) dueEl.textContent = nextUp.text
      const lastEl = find('.last-play', strip)
      // The whole line on hover too, for a window that cuts it.
      if (lastEl) lastEl.title = lastEl.textContent = 'Last  ·  ' + previous.result
    }
    return previous
  }
}
