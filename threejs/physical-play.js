// Live Rust evidence is optional. No summary, catch marker, score or
// umpire signal is an input to this sampler.
import { Vector3 } from 'three'
import { ballAt, interval } from './tracks.js'
import { physicalGeometry } from './physical-geometry.js'

const cache = new WeakMap()
const vec = v => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite)
const roles = ['receiver', 'runner']
export const sides = ['left', 'right']
const direction = v => vec(v) && Math.hypot(...v) > 0
const player = p => p?.joints?.length === 14 && p.joints.every(vec) &&
  sides.every(s => vec(p[s]?.sole) && vec(p[s].forward) && Math.hypot(...p[s].forward.slice(0, 2)) > 0 &&
    Number.isFinite(p[s].gap) && Number.isFinite(p[s].load) && typeof p[s].planted === 'boolean')

function prepare(r) {
  if (r.version !== 1 || !vec(r.origin) || !Number.isFinite(r.release) ||
      !r.frames?.length || !r.flight?.length || !r.events?.length) return null
  const shapes = physicalGeometry(r.geometry)
  for (const role of roles) {
    const p = r[role]
    if (!Number.isInteger(p.id) || p.capsules?.length !== 13 ||
        !p.capsules.every(([, radius]) => Number.isFinite(radius) && radius > 0)) return null
    shapes.body(p.height, p.armScale)
  }
  const samples = r.frames.map(f => [f.t, f])
  const times = new Set(samples.map(([t]) => t))
  const events = new Set(r.events.map(([t]) => t))
  const required = [r.release, r.hop, r.hit?.t, r.control, r.receiverTouch, r.runnerTouch, r.tag, r.missed, r.recovery?.[0]]
  if (r.receiver.id === r.runner.id || r.flight[0][0] !== r.release ||
      required.some(t => t != null && !events.has(t))) return null
  if (samples.some(([t, f], i) => !Number.isFinite(t) || i && t <= samples[i - 1][0] ||
        typeof f.held !== 'boolean' || typeof f.inPocket !== 'boolean' ||
        !roles.every(role => player(f[role])) || !vec(f.ball) || !vec(f.pocket) || !direction(f.normal) ||
        !['receiver', 'runner', 'depth', 'offset', 'tag'].every(k => Number.isFinite(f.measure?.[k]))) ||
      r.flight.some(([t, p, v, w], i) => !Number.isFinite(t) || i && t < r.flight[i - 1][0] || !vec(p) || !vec(v) || !vec(w)) ||
      r.events.some(([t, label]) => !times.has(t) || typeof label !== 'string') || !times.has(r.release)) return null
  // A hop is one instant with two velocities. Without both samples
  // a smoothed flight would erase the bounce.
  if (r.hop != null && !r.flight.some(([t], i) =>
    t === r.hop && i > 0 && r.flight[i - 1][0] === t)) return null
  const spin = []
  for (let i = 1; i < r.flight.length; i++) {
    const a = r.flight[i - 1], b = r.flight[i]
    if (a[0] < b[0]) spin.push([a[0], b[0], mix(a[3], b[3], 0.5)])
  }
  return { samples, shapes, spin }
}

export function evidence(play) {
  const r = play?.physicalFirst
  if (!r || typeof r !== 'object') return null
  if (!cache.has(r)) {
    try { cache.set(r, prepare(r)) } catch { cache.set(r, null) }
  }
  return cache.get(r) && roles.every(role => play.actors.some(a => a.id === r[role].id &&
    (a.playerId == null || r[role].playerId == null || a.playerId === r[role].playerId))) ? r : null
}

export const mix = (a, b, u) => a.map((x, i) => x + (b[i] - x) * u)
export function blend(a, b, u) {
  const body = { joints: a.joints.map((p, i) => mix(p, b.joints[i], u)) }
  for (const side of sides) {
    const p = a[side], q = b[side]
    const [x, y] = p.forward, [v, w] = q.forward
    const angle = Math.atan2(y, x) + u * Math.atan2(x * w - y * v, x * v + y * w)
    body[side] = { sole: mix(p.sole, q.sole, u), forward: [Math.cos(angle), Math.sin(angle), 0] }
  }
  return body
}

export function physicalAt(play, t) {
  const r = evidence(play)
  if (!r || t < r.frames[0].t || t > r.frames.at(-1).t || r.nextRelease != null && t >= r.nextRelease) return null
  const { samples, shapes, spin } = cache.get(r)
  const [[, a], [, b], u] = interval(samples, t)
  // Rust splits the chords at pocket entry, closure, touches and tags.
  // The free ball alone follows the dense Hermite physics knots.
  const frame = u === 0 ? a : {
    t, held: a.held, inPocket: a.inPocket,
    receiver: blend(a.receiver, b.receiver, u), runner: blend(a.runner, b.runner, u),
    normal: mix(a.normal, b.normal, u), pocket: mix(a.pocket, b.pocket, u),
    // Rust keeps a controlled ball in the pocket up to the next
    // release. The first point of the next throw can be at a
    // different hand position. Never blend it into possession.
    ball: a.held && a.inPocket ? mix(a.pocket, b.pocket, u)
      : t >= r.flight[0][0] && t < r.flight.at(-1)[0]
        ? ballAt(r.flight, t).toArray() : mix(a.ball, b.ball, u),
  }
  return { r, shapes, frame, spin, ball: new Vector3(...frame.ball).add(new Vector3(...r.origin)) }
}

// Camera coordinates stay in the same field frame as Broadcast.
export function inspectionCamera(physical, view) {
  if (!physical || !view) return null
  const { r, frame } = physical
  const target = new Vector3(...r.origin)
  const position = target.clone()
  if (view === 'mitt') {
    target.add(new Vector3(...frame.pocket))
    position.copy(target).addScaledVector(new Vector3(...frame.normal).normalize(), 0.8)
  } else if (view === 'feet') {
    target.z += r.geometry.bag.height
    position.add(new Vector3(0.85, -0.85, 0.34))
  } else {
    // Hold a steady view of first while the receiver is there. Follow
    // his reach when he leaves, so an off-base tag stays in the shot.
    const j = frame.receiver.joints
    const hips = new Vector3(...j[2]).lerp(new Vector3(...j[5]), 0.5)
    // A swipe can reach past the edge of the picture even when his hips
    // are still close to first. Give the glove half a metre of free motion.
    const reach = Math.hypot(frame.pocket[0], frame.pocket[1])
    const away = Math.max(Math.hypot(hips.x, hips.y), reach - 0.5)
    const u = Math.min(1, Math.max(0, (away - 0.5) / 0.8))
    const focus = hips.lerp(new Vector3(...frame.pocket), 0.75).setZ(0)
    target.addScaledVector(focus, u * u * (3 - 2 * u))
    // Look back across the bag from the mound when the receiver's
    // torso hides the ball from the first-base seats.
    const side = view === 'infield' ? -1 : 1
    position.copy(target).add(new Vector3(3.6 * side, -3.6 * side, 1.32))
    target.z += 0.88
  }
  return { target, position, fov: 32, near: 0.015, far: 500 }
}
