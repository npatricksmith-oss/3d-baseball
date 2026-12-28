// The measurements of one play for the Tracking view (#282): the pitch, how much it looked like the
// one before it, the swing, the batted ball, and the men who ran and threw. Everything is worked out
// from the recorded movements, so old recordings and saved plays have it too. The words follow
// Statcast's (baseballsavant.mlb.com, mlb.com/glossary/statcast) where it has the same measurement.
import { Vector3 } from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { batterChanged } from './batter-pa.js'
import { pitchLocation } from './pitch-marker.js'
import { STOPPED_S } from './review.js'
import { contactTime, exitMetrics, homeRunCallAt, homeRunDistanceFt } from './scoreboard.js'
import { STRIKE_ZONE } from './strike-zone.js'
import { ballAt, batAt, poseAt } from './tracks.js'

export const MPH = 2.23694
export const FEET = 3.28084
export const INCHES = 39.3701
const RPM = 30 / Math.PI
const GRAVITY = new Vector3(0, 0, -9.80665)
// The bat of every hitter is 34 in long. Statcast measures it 6 in from the end of the barrel.
export const BAT_M = 0.8636
export const SWEET_M = BAT_M - 0.1524
// The hitter has to decide about 150 ms before the ball gets to the plate
// (Baseball Prospectus, "Pitch Tunnels", 2017 update: baseballprospectus.com/?p=37436).
export const DECIDE_S = 0.15

const once = (measure) => {
  const known = new WeakMap()
  return (play) => {
    if (!play) return null
    if (!known.has(play)) known.set(play, measure(play))
    return known.get(play)
  }
}
const isPitch = (play) => !!play?.pitch && play.pitch.call !== 'Pickoff' && play.speed != null && play.ball?.length > 1

// The pitch up to the bat, the glove or the plate, with its line drawn on to the plate if it was hit
// in front of it. `at` is when it got to the plate, or would have.
const path = once((play) => {
  if (!isPitch(play)) return null
  const mark = pitchLocation(play)
  if (!mark) return null
  const contact = play.pitch.contact ?? Infinity
  const end = Math.min(mark.at, contact)
  const knots = play.ball.filter(([t]) => t < end - 1e-6)
  const point = (t) => {
    const over = t - end
    if (over <= 0) return ballAt(play.ball, t)
    // Just before contact, not after it.
    const last = knots.at(-1)
    return new Vector3(...last[1]).addScaledVector(new Vector3(...last[2]), t - last[0])
  }
  const [t, p, v] = knots.at(-1)
  const short = ballAt(play.ball, end - 1e-6).y - STRIKE_ZONE.plateY
  const at = short > 1e-3 ? t + (STRIKE_ZONE.plateY - p[1]) / v[1] : mark.at
  return { at, end, x: mark.x, z: mark.z, knots, point }
})
export const pitchPath = path

// Spin at release. `axis` is Savant's: 180° is pure backspin, 0° pure topspin. `tilt` is the same
// as a clock seen by the pitcher, 12 for pure backspin (docs/data-formats.md §9).
export function spinOf(play) {
  const first = play.ballSpin?.[0]
  if (!isPitch(play) || !first || first[0] > 0.02) return null
  const spin = new Vector3(...first[2])
  const rate = spin.length()
  if (!(rate > 0)) return null
  const line = new Vector3(...play.ball[0][2]).normalize()
  const across = spin.clone().addScaledVector(line, -spin.dot(line))
  const push = across.clone().cross(line).normalize()
  const axis = (180 + (Math.atan2(-push.x, push.z) * 180) / Math.PI + 360) % 360
  return { rpm: rate * RPM, active: across.length() / rate, axis, tilt: ((axis - 180) / 30 + 12) % 12 }
}

// To the nearest quarter of an hour, as on Savant.
export function clockText(tilt) {
  const quarters = Math.round(tilt * 4) % 48
  return `${Math.floor(quarters / 4) || 12}:${String((quarters % 4) * 15).padStart(2, '0')}`
}

// How far the spin moved the pitch by the time it got to the plate, against the same pitch with no
// spin: the part of its acceleration that is neither gravity nor drag, added up twice.
// `across` is as the catcher sees it, positive toward first base.
function movement(play, { knots, at }) {
  const speed = new Vector3()
  const moved = new Vector3()
  let since = null
  for (let i = 1; i < knots.length; i++) {
    const [from, , a] = knots[i - 1]
    const [to, , b] = knots[i]
    const dt = to - from
    if (dt < 1e-6) continue
    const v0 = new Vector3(...a), v1 = new Vector3(...b)
    const line = v0.clone().add(v1).normalize()
    const push = v1.sub(v0).divideScalar(dt).sub(GRAVITY)
    push.addScaledVector(line, -push.dot(line))
    moved.addScaledVector(speed, dt).addScaledVector(push, (dt * dt) / 2)
    speed.addScaledVector(push, dt)
    since = { to, push }
  }
  if (!since) return null
  const rest = at - since.to
  moved.addScaledVector(speed, rest).addScaledVector(since.push, (rest * rest) / 2)
  return { across: moved.x, up: moved.z }
}

export const pitchNumbers = once((play) => {
  const line = path(play)
  if (!line) return null
  const last = line.knots.at(-1)
  const { end } = line
  return {
    type: play.pitch.pitchType ?? play.pitchType ?? null,
    mph: play.speed * MPH,
    plateMph: new Vector3(...last[2]).length() * MPH,
    spin: spinOf(play),
    move: movement(play, line),
    // Known when it gets to the bat or the plate.
    at: end,
  }
})

// Where the hitter sees the ball from: his place in the box, a little lower than when he stands.
const EYES_M = 1.52
function eyes(play) {
  const hitter = play.actors.find((a) => a.id === play.batter)
  const [x, y] = hitter.track[0][1]
  return new Vector3(x, y, EYES_M * (hitter.physique?.stature ?? 1))
}

// How far apart two pitches look to the hitter `t` seconds after each left the hand: the angle between
// them, turned into a distance at the place where they are.
function gapSeen(eye, a, b, t) {
  const p = a.point(t).sub(eye)
  const q = b.point(t).sub(eye)
  return p.angleTo(q) * ((p.length() + q.length()) / 2)
}

// The last pitch to the same hitter in this turn at bat, if both can be measured.
export function pitchBefore(plays, index) {
  const play = plays[index]
  if (!path(play)) return null
  for (let i = index - 1; i >= 0; i--) {
    const before = plays[i].pitch?.before
    if (before?.inning !== play.pitch.before?.inning || before?.top !== play.pitch.before?.top ||
        batterChanged(plays[i], play)) return null
    if (path(plays[i])) return plays[i]
  }
  return null
}

// Did this pitch look like the one before it when the hitter had to decide? They are compared at the
// same time after release, as he sees them. `alike` is how long the two looked less than a ball
// apart, and `split` is where this pitch was then.
export function tunnel(play, previous) {
  const a = path(play), b = previous && path(previous)
  if (!a || !b) return null
  const eye = eyes(play)
  const decide = Math.min(a.at, b.at) - DECIDE_S
  let alike = 0
  while (alike < decide + DECIDE_S && gapSeen(eye, a, b, alike) <= 2 * BALL_RADIUS) alike += 0.005
  return {
    decide: gapSeen(eye, a, b, decide),
    plate: Math.hypot(a.x - b.x, a.z - b.z),
    alike, split: a.point(alike), decideAt: decide,
    at: a.end,
  }
}

const batPoint = ({ position, rotation }, along) =>
  new Vector3(along, 0, 0).applyQuaternion(rotation).add(position)

// The swing up to the ball, or for a miss up to where the bat came nearest to it. A swing that he
// held up has none.
export const swingNumbers = once((play) => {
  const [start, planned] = play.pitch?.swing ?? []
  const track = play.bat
  if (!isPitch(play) || start == null || !track?.length || track.at(-1)[0] < (play.pitch.contact ?? planned) + STOPPED_S) return null
  const line = path(play)
  let at = play.pitch.contact
  if (at == null) {
    let best = Infinity
    for (let t = Math.max(start, planned - 0.06); t <= planned + 0.06; t += 0.001) {
      const bat = batAt(track, t)
      if (!bat || !line) break
      const gap = line.point(t).distanceTo(batPoint(bat, SWEET_M))
      if (gap < best) [best, at] = [gap, t]
    }
  }
  if (at == null) return null
  const spot = (t) => batPoint(batAt(track, t), SWEET_M)
  const [from, to] = [at - 0.005, Math.min(at + 0.005, track.at(-1)[0])]
  const go = spot(to).sub(spot(from)).divideScalar(to - from)
  // The barrel moves on an arc, and the straight line between two points of it is a little shorter.
  const middle = spot(at)
  const turn = middle.clone().sub(spot(from)).angleTo(spot(to).sub(middle))
  if (turn > 1e-3) go.multiplyScalar(turn / Math.sin(turn))
  let length = 0
  let last = null
  for (let t = start; ; t = Math.min(at, t + 0.005)) {
    const head = batPoint(batAt(track, t), BAT_M)
    if (last) length += head.distanceTo(last)
    last = head
    if (t >= at) break
  }
  return {
    from: start, at, missed: play.pitch.contact == null,
    mph: go.length() * MPH,
    // Upward at the ball.
    attack: (Math.atan2(go.z, Math.hypot(go.x, go.y)) * 180) / Math.PI,
    feet: length * FEET,
  }
})

// The two edges of the ground that the barrel swept from the start of the swing up to `t`.
export function swingRibbon(play, t) {
  const swing = swingNumbers(play)
  if (!swing || t <= swing.from) return []
  // The follow-through goes on for a short time after the ball.
  const end = Math.min(t, swing.at + 0.06, play.bat.at(-1)[0])
  const edges = []
  for (let at = swing.from; ; at = Math.min(end, at + 0.004)) {
    const bat = batAt(play.bat, at)
    edges.push([batPoint(bat, BAT_M), batPoint(bat, BAT_M - 0.3), at])
    if (at >= end) break
  }
  return edges
}

// When a ball in flight first touched something. Air and gravity change its speed only slowly.
export function firstTouch(ball, after) {
  for (let i = ball.findIndex(([t]) => t > after + 1e-6) + 1; i > 0 && i < ball.length; i++) {
    const [from, p, v] = ball[i - 1]
    const [to, , next] = ball[i]
    // A glancing bounce may barely slow the ball. Its vertical speed still
    // changes from downward to level or upward, even on the raised mound.
    const rebounds = v[2] <= 0 && next[2] >= 0 && next[2] > v[2]
    if (!rebounds && Math.hypot(...next.map((n, k) => n - v[k])) <= 1 + 40 * (to - from)) continue
    // Between two points: where it falls to the ground, if it does.
    const fall = v[2] < 0 ? (p[2] - BALL_RADIUS) / -v[2] : Infinity
    return Math.min(to, from + Math.max(0, fall))
  }
  return Infinity
}

// The hit: off the bat, and then where it first came down, was caught or met a wall.
export const hitNumbers = once((play) => {
  const contact = contactTime(play)
  if (contact == null || !play.pitch || play.pitch.call === 'FoulTip') return null
  const off = exitMetrics(play, contact)
  if (!off) return null
  const first = play.catches?.find((c) => c.at > contact)
  const secured = first?.at ?? Infinity
  // The spin of each flight ends where the flight does. Older recordings do not have it.
  const flight = play.ballSpin?.find(([from, to]) => from >= contact - 1e-3 && to > contact)
  // In old saves the ball can slow just before it reaches the glove. A recorded
  // catch in the air gives its exact time. A pickup still needs the first bounce.
  const touch = flight?.[1] ?? (first?.caughtInAir ? secured : firstTouch(play.ball, contact))
  // A home run is measured down to the level of the field, as on its graphic (home-run-card.js).
  const gone = homeRunCallAt(play)
  const landed = gone ?? Math.min(secured, touch, play.ball.at(-1)[0])
  const spot = ballAt(play.ball, landed)
  let top = 0
  for (const [t, p] of play.ball) if (t >= contact && t <= landed) top = Math.max(top, p[2])
  return {
    at: contact, landed,
    mph: off.mph, angle: off.angleDeg,
    feet: gone ? homeRunDistanceFt(play, contact) : Math.hypot(spot.x, spot.y) * FEET,
    up: Math.max(top, spot.z) * FEET,
    hang: landed - contact,
    caught: landed === secured && first?.caughtInAir !== false,
  }
})

// A man's top speed so far in ft/s: the most ground he covers in one second, as Statcast measures it.
function topSpeed(track, from, to) {
  let best = 0
  for (let t = from; t + 1 <= to + 1e-6; t += 1 / 30) {
    best = Math.max(best, ground(track, t, t + 1))
  }
  return best * FEET
}

// The ground he covered along his way.
function ground(track, from, to) {
  let total = 0
  let last = poseAt(track, from).position
  for (const [t, p] of track) {
    if (t <= from) continue
    const next = t < to ? new Vector3(...p) : poseAt(track, to).position
    total += Math.hypot(next.x - last.x, next.y - last.y)
    last = next
    if (t >= to) break
  }
  return total
}

// The man who got to the ball first: how far he ran, how straight and how fast.
export const routeNumbers = once((play) => {
  const hit = hitNumbers(play)
  const first = hit && play.catches?.find((c) => c.at > hit.at)
  const man = first && play.actors.find((a) => a.id === first.id)
  if (!man) return null
  const track = man.recorded ?? man.track
  const ran = ground(track, hit.at, first.at)
  const [a, b] = [hit.at, first.at].map((t) => poseAt(track, t).position)
  const straight = Math.hypot(b.x - a.x, b.y - a.y)
  return {
    id: man.id, at: first.at, feet: ran * FEET,
    // A few steps have no route to speak of.
    direct: ran * FEET >= 15 ? straight / ran : null,
    speed: topSpeed(track, hit.at, first.at),
  }
})

// Each throw: who made it, how hard and how far.
export const throwNumbers = once((play) => {
  if (!play.catches || !play.pitch) return []
  return play.catches.flatMap((c, i) => {
    if (c.throwAt == null) return []
    const leaves = play.ball.findIndex(([t]) => t >= c.throwAt - 1e-4)
    if (leaves < 0) return []
    const released = play.ball[leaves]
    const next = play.catches.slice(i + 1).find((n) => n.at > c.throwAt)
    const [[x, y]] = [released[1]]
    const end = next ? ballAt(play.ball, next.at) : null
    // The recorded speed is of the step before each point, so the first ones still hold the arm's motion.
    const speed = Math.max(...play.ball.slice(leaves, leaves + 4).map(([, , v]) => Math.hypot(...v)))
    return [{
      id: c.id, at: c.throwAt, mph: speed * MPH,
      feet: end ? Math.hypot(end.x - x, end.y - y) * FEET : null, end: next?.at ?? null,
    }]
  })
})

// Top speed of each runner who ran for a second or more, up to `t`. A jog has none.
const RUNS_FPS = 18
export function runnerSpeeds(play, t) {
  const hit = hitNumbers(play)
  const from = hit?.at ?? 0
  const to = Math.min(t, play.recordedEnd ?? play.duration)
  return play.actors.filter((a) => !a.fielding).flatMap((a) => {
    const speed = topSpeed(a.recorded ?? a.track, from, to)
    return speed >= RUNS_FPS ? [{ id: a.id, speed }] : []
  })
}

// The pitches of this pitcher in the game up to and with this one, for the movement chart.
export function pitchesSoFar(plays, index) {
  const { pitcher } = plays[index].pitch ?? {}
  return plays.slice(0, index + 1).flatMap((play) => {
    const numbers = play.pitch?.pitcher === pitcher ? pitchNumbers(play) : null
    return numbers?.move ? [numbers] : []
  })
}
