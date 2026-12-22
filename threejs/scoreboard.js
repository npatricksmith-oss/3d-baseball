import { scoreFrame, scoreHistory } from './park-board.js'
import { poseAt } from './tracks.js'

// Show the game's counts and bases verbatim, including across a half change.
// Flag a contradictory runner result without announcing it as a valid steal.
function caption(play) {
  if (!play) return '—'
  const { hitBatter, call } = play.pitch
  if ((!hitBatter && call !== 'HitByPitch') || play.catches?.[0]?.throwAt == null)
    return play.summary
  // Older exports appended the steal. New timelines name the base as well.
  const pitch = play.summary.split(/ · (?:Stolen base|Caught stealing)|, (?:stole|caught stealing) /)[0]
  return pitch + ' · Dead ball · Recorded runner result conflicts with call'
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

function trackCrossesHome(track, baseDist) {
  if (!track || track.length < 2) return false
  const d = baseDist / Math.SQRT2
  let rounded = false
  for (const [, pos] of track) {
    if (pos[1] > d * 0.9) rounded = true
    if (rounded && Math.hypot(pos[0], pos[1]) < 3) return true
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
    const startedOnBase = onBase.has(actor.id)
    const { position } = poseAt(actor.track, t)
    const distFromHome = Math.hypot(position.x, position.y)
    // Hide the batter at home plate until they leave the box.
    if (!startedOnBase && distFromHome < 2.2) continue

    const pt = worldToDiamond(position.x, position.y, baseDist)
    let status = 'active'
    if (!isFoul && !afterSet.has(actor.id)) {
      const scored = trackCrossesHome(actor.track, baseDist)
      if (scored && distFromHome < 3.5 && position.y < baseDist * 0.5) {
        status = 'scored'
      } else if (t >= (actor.track.at(-1)[0] ?? 0) - 0.15) {
        status = 'out'
      }
    }
    dots.push({ id: actor.id, x: pt.x, y: pt.y, status })
  }
  return dots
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

function formatPitchType(raw) {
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
function exitMetrics(play, contactAt) {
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
  const pitchMph = Math.round(play.speed * MPS_TO_MPH)
  const pitchType = formatPitchType(play.pitch?.pitchType ?? play.pitchType)
  const pitchText = pitchType ? `${pitchMph} mph ${pitchType}` : `${pitchMph} mph`

  let exitText = ''
  if (contactAt != null && t >= contactAt - 1e-7) {
    const exit = exitMetrics(play, contactAt)
    if (exit) exitText = `Exit ${Math.round(exit.mph)} mph · ${roundDeg(exit.angleDeg)}°`
  }
  const text = exitText ? `${pitchText} · ${exitText}` : pitchText
  return { visible: true, text, pitchText, exitText, revealAt, contactAt }
}

function renderPitchReadout(el, readout) {
  if (!el) return
  el.hidden = !readout.visible
  el.textContent = readout.text
}

export function scoreboard(plays, board = document.getElementById('scoreboard'), codes, baseDist = 27.432) {
  const [away, home] = codes ?? ['Away', 'Home']
  board.hidden = false
  const [score, count, matchup, result] = board.children
  const scoreText = score.querySelector?.('.bug-sr-score') ?? score
  const awayCode = score.querySelector?.('.bug-team.away .team-code') ?? null
  const awayScore = score.querySelector?.('.bug-team.away .team-score') ?? null
  const homeCode = score.querySelector?.('.bug-team.home .team-code') ?? null
  const homeScore = score.querySelector?.('.bug-team.home .team-score') ?? null
  const inningEl = count.querySelector?.('.bug-inning') ?? null
  const outsEl = count.querySelector?.('.bug-outs') ?? null
  const outDots = outsEl ? [...outsEl.querySelectorAll('.out-dot')] : []
  const countText = count.querySelector?.('.score-count') ?? count
  const hasBugLayout = Boolean(awayScore && homeScore && inningEl)
  const diamond = board.querySelector?.('.bases-diamond') ?? null
  const runnerLayer = diamond?.querySelector?.('.runner-dots') ?? null
  const pitchEl = board.querySelector?.('.bug-pitch') ?? null
  const history = scoreHistory(plays)
  const hitLabels = board.querySelectorAll?.('.team-hits') ?? []
  let previous
  return (i, done, t = null, info = null, signals = null) => {
    const play = plays[i]
    const { before, batter, pitcher } = play.pitch
    const state = scoreFrame(play, done, t, signals)
    done = state === play.pitch.after
    if (runnerLayer && t != null) {
      renderRunnerDots(runnerLayer, runnerDots(play, t, done, baseDist))
    }
    if (pitchEl && t != null) {
      renderPitchReadout(pitchEl, pitchReadout(play, t, info))
    }
    if (previous?.i === i && previous.state.outs === state.outs && previous.done === done) return previous
    const totals = history[i + Number(done)]
    previous = { ...totals, state, i, done, teams: [away, home], result: caption(plays[done ? i : i - 1]) }
    hitLabels.forEach((el, side) => { el.textContent = (totals.hits[side] ?? '–') + ' H' })
    const { top, inning, outs, balls, strikes, bases } = state
    const half = codes && done && i === plays.length - 1 ? 'Final' : `${top ? '▲' : '▼'} ${inning}`
    scoreText.textContent = `${half}    ${away} ${state.score[0]}    ${home} ${state.score[1]}`
    if (hasBugLayout) {
      awayCode.textContent = away
      awayScore.textContent = String(state.score[0])
      homeCode.textContent = home
      homeScore.textContent = String(state.score[1])
      inningEl.textContent = half
      if (outsEl) {
        outsEl.setAttribute('aria-label', `${outs} ${outs === 1 ? 'out' : 'outs'}`)
        for (let k = 0; k < outDots.length; k++) {
          outDots[k].classList.toggle('active', k < outs)
        }
      }
    }
    const { occupied, label } = baseOccupancy(bases)
    if (diamond) {
      for (const rect of diamond.querySelectorAll('.base')) {
        const index = Number(rect.dataset.base)
        rect.classList.toggle('occupied', Boolean(occupied[index]))
      }
      diamond.setAttribute('aria-label', label === 'Bases empty' ? label : `Runners on ${label}`)
      if (runnerLayer && t == null) {
        renderRunnerDots(runnerLayer, runnerDots(play, 0, done, baseDist))
      }
    }
    if (pitchEl && t == null) {
      renderPitchReadout(pitchEl, pitchReadout(play, 0, info))
    }
    countText.textContent = hasBugLayout
      ? `${balls}–${strikes}`
      : `${balls}–${strikes}   ·   ${outs} out   ·   ${label}`
    matchup.textContent = batter + ' vs ' + pitcher
    result.textContent = 'Last  ·  ' + previous.result
    return previous
  }
}
