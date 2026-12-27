import { Quaternion, Vector3 } from 'three'
import { ease } from './axes.js'

// Find the last sample at or before t, including the outgoing knot at contact.
export function interval(track, t) {
  let lo = 0,
    hi = track.length
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (track[mid][0] <= t) lo = mid + 1
    else hi = mid
  }
  const a = track[Math.max(0, lo - 1)]
  const b = track[Math.min(lo, track.length - 1)]
  return [a, b, a === b ? 0 : (t - a[0]) / (b[0] - a[0])]
}

// Match bb_timeline_sample's cubic Hermite curve, in metres and seconds.
export function ballAt(track, t) {
  const [a, b, u] = interval(track, t)
  const h = b[0] - a[0]
  return new Vector3(...a[1])
    .lerp(new Vector3(...b[1]), u * u * (3 - 2 * u))
    .addScaledVector(new Vector3(...a[2]), h * u * (1 - u) ** 2)
    .addScaledVector(new Vector3(...b[2]), -h * u * u * (1 - u))
}

export function poseAt(track, t) {
  const [a, b, u] = interval(track, t)
  const position = new Vector3(...a[1]).lerp(new Vector3(...b[1]), u)
  return { position, yaw: u < 0.5 ? a[2] : b[2] }
}

// Back on his base a runner can go a few centimetres past the middle of it, back
// again and forward before he stands there. Each time his path turns round, and
// his feet would run a full turn for it. He stands on it the first time.
const ROCKS_M = 0.12
const steady = new WeakMap()
function steadyOnBase(track, base) {
  const cached = steady.get(track)
  if (cached?.base === base) return cached.track
  const d = base / Math.SQRT2
  let calm = track
  for (const [x, y] of [[d, d], [0, 2 * d], [-d, d]]) {
    const off = ([, at]) => Math.hypot(at[0] - x, at[1] - y)
    let on = 0
    while (on < track.length) {
      if (off(track[on]) >= ROCKS_M) { on++; continue }
      let end = on
      while (end < track.length && off(track[end]) < ROCKS_M) end++
      let rest = on
      while (rest < end && off(track[rest]) > 0.005) rest++
      let first = on
      while (first + 1 < rest && off(track[first + 1]) < off(track[first])) first++
      if (rest < end && turnsRound(track, on, rest) > 1)
        calm = calm.map((key, i) => i >= first && i < rest ? [key[0], [x, y, key[1][2]], key[2]] : key)
      on = end
    }
  }
  steady.set(track, { base, track: calm })
  return calm
}

// How many times the path from sample `from` to sample `to` turns back on itself.
function turnsRound(track, from, to) {
  let turns = 0
  let way = null
  for (let i = from; i < to; i++) {
    const [[x, y], [u, v]] = [track[i][1], track[i + 1][1]]
    const [dx, dy] = [u - x, v - y]
    if (Math.hypot(dx, dy) < 0.004) continue
    if (way && way[0] * dx + way[1] * dy < 0) turns++
    way = [dx, dy]
  }
  return turns
}

// A credited advance can end on a line parallel to the base path,
// several strides wide of the destination. Ease that final approach
// onto the bag, leaving the recorded track and earlier turns intact.
const approaches = new WeakMap()
export function approachTrack({ track, id, fielding }, base, pitch) {
  if (!fielding && base) track = steadyOnBase(track, base)
  if (!pitch?.after?.bases || !base || track.length < 2) return track
  const destination = pitch.after.bases.indexOf(id) + 1
  if (destination <= pitch.before.bases.indexOf(id) + 1) return track
  const cached = approaches.get(track)
  if (cached?.base === base && cached.destination === destination) return cached.track
  const d = base / Math.SQRT2
  const [endX, endY] = track.at(-1)[1]
  const targetX = (2 - destination) * d
  const targetY = (destination === 2 ? 2 : 1) * d
  const dx = targetX - endX
  const dy = targetY - endY
  let route = track
  if (!track.some(([, [x, y]]) => Math.hypot(x - targetX, y - targetY) <= 0.28)) {
    route = track.map(([at, [x, y, z], yaw]) => {
      const weight = 1 - ease(Math.hypot(x - endX, y - endY), 0, 9)
      return [at, [x + weight * dx, y + weight * dy, z], yaw]
    })
  }
  approaches.set(track, { base, destination, track: route })
  return route
}

export function batAt(track, t) {
  if (!track.length || (track.length > 1 && t > track.at(-1)[0] + 0.25))
    return null
  const [a, b, u] = interval(track, t)
  return {
    position: new Vector3(...a[1]).lerp(new Vector3(...b[1]), u),
    rotation: new Quaternion(...a[2]).slerp(new Quaternion(...b[2]), u),
  }
}

// Integrate horizontal speed once per immutable route. Use path length,
// not displacement: reversing direction must not rewind the stride.
const distances = new WeakMap()
export function groundDistance(track, t) {
  if (!distances.has(track)) {
    const metres = new Map()
    let total = 0
    for (const [i, key] of track.entries()) {
      const [x, y] = key[1]
      if (i && key[0] > track[i - 1][0]) {
        const [px, py] = track[i - 1][1]
        total += Math.hypot(x - px, y - py)
      }
      metres.set(key, total)
    }
    distances.set(track, metres)
  }
  const metres = distances.get(track)
  const [a, b, u] = interval(track, t)
  return metres.get(a) + u * (metres.get(b) - metres.get(a))
}

// When a pitch that nobody hit came to the catcher, or got away from him.
export const pitchEnd = (play, events) => play.pitch?.loose?.at ?? events[0]?.at
