import { isFoul } from './foul-read.js'
import { divesBack, stealSlide } from './field-slide.js'
import { clamp, lerp } from './motion.js'
import { poseAt } from './tracks.js'

// The simulator puts a runner at rest the moment he reaches a base he is not
// going past. A hitter who gets to first with his fly still in the air stops
// from a run in one step. In the viewer's copy he starts to slow down
// a few steps sooner and comes onto the bag a little later (#204).

// How hard he brakes, in m/s2. The first is the simulator's own limit for a
// man who stops as fast as he can on his feet (bb_agents, BRAKE_MPS2). The
// others are for one who has less time on the bag before he moves again.
const BRAKE = [4.75, 6, 7.5, 9.5]
// The hardest stop the recording may keep.
const HARD = 14
// Slower than this he steps onto the bag at a walk.
const RUN_MPS = 3
// How long he then has on the bag before he goes again, in seconds.
const REST_S = 0.12
// If even the hardest stop leaves less, he may go on at once, while the recording
// still has him this near the bag (m).
const LEAVES_M = 0.1
const DT = 0.05
// A man who walks back to his base slows down over his last steps (m/s2).
const WALK_BRAKE = 2.2
const WALKING_MPS = 0.3

const gap = (a, b) => Math.hypot(b[1][0] - a[1][0], b[1][1] - a[1][1])
const pace = (a, b) => (b[0] > a[0] ? gap(a, b) / (b[0] - a[0]) : 0)

// The knot where he comes to rest on a bag after a run, if he does it too
// quickly for his legs.
function hardStop(track, bags, near = 0.01) {
  for (let k = 3; k < track.length - 1; k++) {
    // Two samples close together on a base he runs over are not a stop (bag-turn.js).
    if (gap(track[k], track[k + 1]) > (k + 2 === track.length ? near : 0.01) || pace(track[k], track[k + 1]) > (k + 2 === track.length ? near * 30 : WALKING_MPS)) continue
    if (gap(track[k - 1], track[k]) < 0.01) continue
    const [t, [x, y]] = track[k]
    if (!bags.some(([bx, by]) => Math.hypot(x - bx, y - by) < 0.05)) continue
    for (let i = k; i > 1 && track[i][0] > t - 0.4; i--) {
      const speed = pace(track[i - 1], track[i])
      const left = t - (track[i - 1][0] + track[i][0]) / 2
      if (speed > RUN_MPS && speed / left > HARD) return k
    }
  }
  return null
}

// A foul ends the play just as he gets to the bag. He runs on over it, and
// ease-down.js slows him down from there and walks him back.
function runThrough(track, k) {
  const [[t0, a], [t1, b, yaw]] = track.slice(k - 2, k)
  const [end] = track.at(-1)
  return [...track.slice(0, k), [end, b.map((v, axis) => v + ((v - a[axis]) * (end - t1)) / (t1 - t0)), yaw]]
}

// A foul is still in the air as he gets home from third, and the recording stops
// him dead on the plate. He slows down on the way there, harder if the play is
// nearly over. If it ends before he has stopped, ease-down.js takes him on from
// there. After it he walks back (#247).
function brakeHome(track, k, bat) {
  const [end] = track.at(-1)
  const slower = brakeOnto(track, k, bat, true, true)
  const cut = slower.findIndex(([t]) => t >= end)
  if (slower === track) return slower
  // At rest a moment before the end: he stays there until it.
  if (cut < 0) return [...slower, [end, ...slower.at(-1).slice(1)]]
  const { position, yaw } = poseAt(slower, end)
  return [...slower.slice(0, cut), [end, position.toArray(), yaw]]
}

function brakeOnto(track, k, most, foul, home = false) {
  const stop = track[k][0]
  let go = k
  while (go + 1 < track.length && gap(track[k], track[go + 1]) < 0.01) go++
  // If he does not move again before his recording ends, he has all the time he
  // needs. After a foul he does move again: he walks back to the plate.
  const stays = go === track.length - 1
  const rested = stays && !foul ? Infinity : track[go][0] - REST_S
  let near = go
  while (!stays && near + 1 < track.length && gap(track[k], track[near + 1]) < LEAVES_M) near++
  for (const brake of BRAKE) {
    const free = !stays && !foul && brake === BRAKE.at(-1) ? Math.max(rested, track[near][0]) : rested
    // Back along his way to where his legs have the room to stop him.
    let left = 0
    let i = k
    let speed = 0
    for (; i > 1; i--) {
      left += gap(track[i - 1], track[i])
      speed = pace(track[i - 2], track[i - 1])
      // He never gets there ahead of the recording, also if it slowed him early.
      if (left >= (speed * speed) / (2 * brake) && track[i - 1][0] + (2 * left) / speed > stop) break
    }
    if (i <= 1 || speed <= 0) return track
    const from = i - 1
    const start = track[from][0]
    // Never into the swing or the lead before it. A harder stop starts later.
    if (start < most) continue
    const time = (2 * left) / speed
    if (start + time > free && brake !== BRAKE.at(-1)) continue
    if (start + time > free && stays && !home) return runThrough(track, k)
    if (start + time > free && !home || start + time <= stop) return track
    const knots = slowed(track, from, k, start, time, left)
    const rest = track.slice(k + 1).filter(([t]) => t > start + time + 0.01)
    return [...track.slice(0, from + 1), ...knots, ...rest]
  }
  return track
}

// He stops for a moment only and goes on, too soon for any stop on his feet. He
// slows down as he comes, passes the bag, and speeds up again, on the same way.
function slowOver(track, k, most) {
  const far = [0]
  for (let i = 1; i < track.length; i++) far.push(far[i - 1] + gap(track[i - 1], track[i]))
  const at = (t) => {
    const i = Math.max(1, track.findIndex(([time]) => time >= t))
    const [a, b] = [track[i - 1], track[i]]
    return lerp(far[i - 1], far[i], (t - a[0]) / (b[0] - a[0] || 1))
  }
  for (let to = k + 1; to < track.length - 1 && track[to][0] < track[k][0] + 1.5; to++) {
    if (track[to][0] < track[k][0] + 0.4) continue
    for (let from = k - 1; from > 1 && track[from][0] > Math.max(most, track[k][0] - 1.5); from--) {
      const time = track[to][0] - track[from][0]
      const [v0, v1] = [pace(track[from - 1], track[from]), pace(track[to], track[to + 1])]
      const mean = (far[to] - far[from]) / time
      // An even change of his speed, from the one to the other: a cubic in time.
      const speed = (u) => v0 + u * (6 * mean - 4 * v0 - 2 * v1) + u * u * (3 * v0 + 3 * v1 - 6 * mean)
      const gone = (u) => time * (u * v0 + (u * u * (6 * mean - 4 * v0 - 2 * v1)) / 2 + u ** 3 * (v0 + v1 - 2 * mean))
      const steps = Math.ceil(time / DT)
      const us = Array.from({ length: steps - 1 }, (_, n) => (n + 1) / steps)
      const hardest = Math.max(4 * v0 + 2 * v1 - 6 * mean, 4 * v1 + 2 * v0 - 6 * mean) / time
      if (hardest > BRAKE.at(-1) || us.some((u) => speed(u) < 0.5)) continue
      // Never ahead of the recording.
      if (us.some((u) => far[from] + gone(u) > at(track[from][0] + u * time) + 0.02)) continue
      let j = from
      const knots = us.map((u) => {
        const s = far[from] + gone(u)
        while (j < to - 1 && far[j + 1] < s) j++
        const [a, b] = [track[j], track[j + 1]]
        const f = clamp((s - far[j]) / (far[j + 1] - far[j] || 1), 0, 1)
        return [track[from][0] + u * time, a[1].map((v, axis) => lerp(v, b[1][axis], f)), a[2]]
      })
      return [...track.slice(0, from + 1), ...knots, ...track.slice(to)]
    }
  }
  return track
}

// His recording can end at the moment he walks onto the base he keeps. He
// slows down over the last steps and stays on it, a little later, instead of
// walking on over it toward the base he came from (#246).
function walkOnto(track, bags) {
  const [end, [x, y]] = track.at(-1)
  if (!bags.some(([bx, by]) => Math.hypot(x - bx, y - by) < 0.05)) return track
  let from = track.length - 1
  let left = 0
  // The very last sample can be a centimetre or less after the one before it.
  while (from > 1 && end - track[from - 1][0] < DT && gap(track[from - 1], track[from]) < 0.05)
    left += gap(track[from - 1], track[from--])
  const speed = pace(track[from - 1], track[from])
  if (speed < WALKING_MPS || speed > RUN_MPS) return track
  let fast = speed
  while (from > 1 && left < (fast * fast) / (2 * WALK_BRAKE)) {
    // Only back to where he turned round.
    const before = pace(track[from - 1], track[from])
    if (before < WALKING_MPS || before > RUN_MPS) break
    left += gap(track[from - 1], track[from])
    fast = before
    from--
  }
  const [start] = track[from]
  const time = (2 * left) / fast
  if (left < 0.05 || start + time <= end) return track
  return [...track.slice(0, from + 1), ...slowed(track, from, track.length - 1, start, time, left)]
}

// The rest of his way from knot `from` to `k`, run at an even braking.
function slowed(track, from, k, start, time, left) {
  const knots = []
  let j = from
  let gone = 0
  const steps = Math.ceil(time / DT)
  for (let n = 1; n <= steps; n++) {
    const u = n / steps
    const s = left * u * (2 - u)
    while (j < k - 1 && gone + gap(track[j], track[j + 1]) < s) gone += gap(track[j], track[++j])
    const [a, b] = [track[j], track[j + 1]]
    const f = Math.min(1, (s - gone) / (gap(a, b) || 1))
    knots.push([start + u * time, a[1].map((v, axis) => v + f * (b[1][axis] - v)), a[2]])
  }
  knots.at(-1)[1] = track[k][1]
  return knots
}

export function stopOnBases(play, base) {
  if (!play.actors || !play.pitch) return play
  const d = base / Math.SQRT2
  const bags = [[d, d], [0, 2 * d], [-d, d]]
  const down = [
    ...divesBack(play).map((e) => [e.runner, e.leave, e.up]),
    ...(play.slides ?? []).map((s) => [s.runner, s.start, s.up]),
    ...(play.pivotSlide ? [[play.pivotSlide.runner, -Infinity, Infinity]] : []),
  ]
  // The ball on its way to him, or to his base, means that he has to beat it.
  const raced = (id, bag, at) => play.catches?.some((c) =>
    c.tags?.some((e) => e.runner === id) ||
    [c, ...(c.touches ?? [])].some((e) => e.base === bag && e.at > at - 1.5 && e.at < at + 1.5))
  let changed = false
  function stopOf(actor) {
    const { track, id } = actor
    const bat = (play.bat?.at(-1)?.[0] ?? 0) + 1
    if (isFoul(play)) {
      // The last two samples can both be on the plate, a few centimetres apart.
      const plate = hardStop(track, [[0, 0]], 0.05)
      if (plate != null) return brakeHome(track, plate, bat)
    }
    const k = hardStop(track, bags)
    if (k == null) return track
    const [at, [x, y]] = track[k]
    const bag = bags.findIndex(([bx, by]) => Math.hypot(x - bx, y - by) < 0.05) + 1
    if (down.some(([runner, from, to]) => runner === id && at > from - 0.2 && at < to + 0.2) || raced(id, bag, at))
      return track
    const next = brakeOnto(track, k, bat, isFoul(play))
    return next === track && !isFoul(play) ? slowOver(track, k, bat) : next
  }
  const actors = play.actors.map((actor) => {
    const { track, fielding, id } = actor
    if (fielding || track.length < 5 || stealSlide(play, actor)) return actor
    let next = stopOf(actor)
    if (next === track && play.pitch.after?.bases.includes(id) && !isFoul(play)) next = walkOnto(track, bags)
    if (next === track) return actor
    changed = true
    return { ...actor, track: next }
  })
  return changed ? { ...play, actors } : play
}
