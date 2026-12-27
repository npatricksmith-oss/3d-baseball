import { Vector3 as V } from 'three'
import { divesBack, stealSlide } from './field-slide.js'
import { poseAt } from './tracks.js'

// The recording can turn a runner on a base in one step: a home run trot goes
// round square corners, and a man who swung out to round first, then runs
// through it, turns back to the line on the bag itself. In the viewer's copy he
// comes round on a curve over the same base (#246). He is where the recording
// has him before the curve and after it, at the same times.
const SHARP = 0.35 // a turn this quick on the bag is drawn as a curve, in radians
const LOOK_S = 0.1
const MOVING_MPS = 2
const AT_BAG_M = 0.28
// How far before and after the base the curve may start and end, in metres.
// The one that asks least of his legs is drawn.
const IN_M = [2.5, 4, 6, 8, 10, 12]
// For one who starts from close to the base, when none of those will do.
const NEAR_IN_M = [0.8, 1.6]
const OUT_M = [1.2, 2, 3.5, 5, 7, 9]
// How far the curve keeps to its own way at each end, as a share of its length.
const EASY = 1.3
// He can hurry a little on the curve, as it is a longer way than the corner.
const HURRY = 1.15
const SLOWEST = 0.45
// At a base where the ball beats him or not, his moment there may not move.
const RACE_S = 1.5
const SAME_S = 0.05
const DT = 0.05
const PIECES = 24

const flat = (track, t) => poseAt(track, t).position.setZ(0)
const way = (track, a, b) => flat(track, b).sub(flat(track, a))

// The moment he crosses the base: the nearest his route comes to it at a run.
function crossings(track, bag) {
  const found = []
  let best = null
  for (let i = 1; i < track.length; i++) {
    const [[t0, a], [t1, b]] = [track[i - 1], track[i]]
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]]
    const long = dx * dx + dy * dy
    const u = long ? Math.min(1, Math.max(0, ((bag.x - a[0]) * dx + (bag.y - a[1]) * dy) / long)) : 0
    const off = Math.hypot(a[0] + u * dx - bag.x, a[1] + u * dy - bag.y)
    if (off < AT_BAG_M) {
      if (!best || off < best.off - 1e-6) best = { off, at: t0 + u * (t1 - t0) }
    } else if (best) {
      found.push(best.at)
      best = null
    }
  }
  if (best) found.push(best.at)
  return found
}

// When he was `metres` away from the base on his way in (step < 0) or out,
// if he ran all that way without a stop or a turn back.
function awayAt(track, at, step, metres) {
  const end = step < 0 ? track[0][0] : track.at(-1)[0]
  const first = way(track, at, at + step * LOOK_S).normalize()
  let gone = 0
  for (let t = at; step < 0 ? t > end : t < end; t += step * 0.02) {
    const move = way(track, t, t + step * 0.02)
    if (move.length() < 0.02 * MOVING_MPS || (gone > 0.5 && move.dot(first) < 0)) return null
    gone += move.length()
    if (gone >= metres) return t + step * 0.02
  }
  return null
}

const curve = (a, wayA, b, wayB) => {
  const long = EASY * a.distanceTo(b)
  return Array.from({ length: PIECES + 1 }, (_, i) => {
    const u = i / PIECES
    return a.clone().multiplyScalar((1 + 2 * u) * (1 - u) ** 2)
      .addScaledVector(b, u * u * (3 - 2 * u))
      .addScaledVector(wayA, long * u * (1 - u) ** 2)
      .addScaledVector(wayB, -long * u * u * (1 - u))
  })
}
const lengths = (points) => {
  const all = [0]
  for (let i = 1; i < points.length; i++) all.push(all[i - 1] + points[i].distanceTo(points[i - 1]))
  return all
}

// A curve from his place at `from` over the base to his place at `to`.
function bend(track, bag, at, from, to) {
  const [a, b] = [flat(track, from), flat(track, to)]
  const wayA = way(track, from - LOOK_S / 2, from + LOOK_S / 2).divideScalar(LOOK_S)
  const wayB = way(track, to - LOOK_S / 2, to + LOOK_S / 2).divideScalar(LOOK_S)
  const [v0, v2] = [wayA.length(), wayB.length()]
  const over = bag.clone().sub(a).normalize().add(b.clone().sub(bag).normalize())
  if (Math.min(v0, v2) < MOVING_MPS || over.length() < 0.7) return null
  over.normalize()
  const legIn = curve(a, wayA.normalize(), bag, over)
  const legOut = curve(bag, over, b, wayB.normalize())
  const [sIn, sOut] = [lengths(legIn), lengths(legOut)]
  const [L1, L2] = [sIn.at(-1), sOut.at(-1)]
  // His speed on the bag that brings him to the end of the curve on time.
  const took = (v) => (2 * L1) / (v0 + v) + (2 * L2) / (v + v2)
  let slow = SLOWEST * Math.min(v0, v2)
  let fast = HURRY * Math.max(v0, v2)
  if (took(fast) > to - from || took(slow) < to - from) return null
  for (let i = 0; i < 40; i++) {
    const v = (slow + fast) / 2
    if (took(v) > to - from) slow = v
    else fast = v
  }
  const v1 = (slow + fast) / 2
  const crossed = from + (2 * L1) / (v0 + v1)
  // Evenly faster or slower with the time on each side of the base.
  const spot = (t) => {
    const leaving = t > crossed
    const [points, s, u0, u1, long] = leaving ? [legOut, sOut, v1, v2, L2] : [legIn, sIn, v0, v1, L1]
    const time = (2 * long) / (u0 + u1)
    const dt = Math.min(time, Math.max(0, t - (leaving ? crossed : from)))
    const gone = u0 * dt + ((u1 - u0) * dt * dt) / (2 * time)
    let i = 1
    while (i < PIECES && s[i] < gone) i++
    return points[i - 1].clone().lerp(points[i], Math.min(1, (gone - s[i - 1]) / (s[i] - s[i - 1] || 1)))
  }
  let hardest = 0
  for (let t = from + LOOK_S; t < to - LOOK_S; t += 0.02)
    hardest = Math.max(hardest, spot(t - LOOK_S).add(spot(t + LOOK_S)).addScaledVector(spot(t), -2).length() / LOOK_S ** 2)
  return { from, to, crossed, spot, hardest }
}

function onCurve(track, { from, to, crossed, spot }) {
  const yaw = (t) => poseAt(track, t).yaw
  const count = Math.ceil((to - from) / DT)
  const times = [...Array.from({ length: count + 1 }, (_, i) => from + (i * (to - from)) / count), crossed]
    .sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4)
  return [
    ...track.filter(([t]) => t < from - 1e-4),
    ...times.map((t) => [t, spot(t).toArray(), yaw(t)]),
    ...track.filter(([t]) => t > to + 1e-4),
  ]
}

export function roundBases(play, base) {
  if (!play.actors || !play.pitch || !base) return play
  const d = base / Math.SQRT2
  const bags = [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0)]
  const swung = (play.bat?.at(-1)?.[0] ?? 0) + 0.6
  let changed = false
  const actors = play.actors.map((actor) => {
    const { id, fielding } = actor
    if (fielding || actor.track.length < 5 || play.pivotSlide?.runner === id || stealSlide(play, actor)) return actor
    // He slides, dives back or is tagged here: his way is the recording's.
    const kept = [
      ...divesBack(play).filter((e) => e.runner === id).map((e) => [e.leave, e.up]),
      ...(play.slides ?? []).filter((e) => e.runner === id).map((e) => [e.start, e.up]),
      ...(play.catches ?? []).flatMap((c) => c.tags ?? []).filter((e) => e.runner === id).map((e) => [e.at, e.at]),
    ]
    let { track } = actor
    bags.forEach((bag, i) => {
      const raced = (at) => play.catches?.some((c) =>
        [c, ...(c.touches ?? [])].some((e) => e.base === i + 1 && Math.abs(e.at - at) < RACE_S))
      for (const at of crossings(track, bag)) {
        const [before, after] = [way(track, at - LOOK_S, at), way(track, at, at + LOOK_S)]
        if (Math.min(before.length(), after.length()) < LOOK_S * MOVING_MPS || before.angleTo(after) < SHARP) continue
        let best = null
        for (const metres of [IN_M, NEAR_IN_M]) {
          if (best) break
          for (const from of metres.map((m) => awayAt(track, at, -1, m)))
            for (const to of OUT_M.map((m) => awayAt(track, at, 1, m))) {
              if (from == null || to == null || (id === play.batter && from < swung) || from < LOOK_S) continue
              if (kept.some(([a, b]) => a < to + 0.1 && b > from - 0.1)) continue
              const next = bend(track, bag, at, from, to)
              if (!next || (raced(at) && Math.abs(next.crossed - at) > SAME_S)) continue
              if (!best || next.hardest < best.hardest) best = next
            }
        }
        if (best) track = onCurve(track, best)
      }
    })
    if (track === actor.track) return actor
    changed = true
    return { ...actor, track }
  })
  return changed ? { ...play, actors } : play
}
