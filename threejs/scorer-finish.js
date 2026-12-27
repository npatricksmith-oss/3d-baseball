import { Vector3 as V } from 'three'
import { breakLength } from './inning.js'
import { dugoutSpecs } from './dugouts.js'
import { angle, clamp, forward } from './motion.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'
import { umpireSignals, umpireSpot } from './umpires.js'

// The recording stops a runner dead on home plate. In the viewer he runs
// through it, slows to a walk and goes to his own dugout: the home club
// toward first base, the visitors in a long arc behind the plate umpire
// toward third (Nathan, #641). One who slid across the plate (#135) finishes
// his slide, gets up and walks from there. Only the viewer's copy changes.
export const SCORER_WALK_MPS = 1.65
export const SCORER_ROOM_M = 0.9
const BRAKE = 4 // m/s2, as client/ brakes a scorer past home
const TURN = 7 // m/s2, the sideways grip of an average player (agent-models §5.3)
const SPEED_UP = 1.5
const DT = 0.05
// How far he keeps straight on before he turns, and the tightest curve he
// walks, in metres. The first pair that keeps him clear of everyone wins.
const STRAIGHT = [[2.5, 3.5, 4.5, 6, 7.5], [0.5, 1.5, 2.5, 3.5, 4.5, 6]]
const RADIUS = [3, 4, 2]
// He starts to slow at the plate, or this many metres past it to get by a
// fielder who is running across behind home.
const RUN_ON = [0, 2, 4]
// He may also bear off to one side of that fielder, in radians.
const VEER = [0, -0.35, 0.35]
// After the last pitch there is no next batter to wait for.
const LAST_WAIT_S = 2.4
const AT_HOME = 0.05

// His slide across the plate, if he slid home safely.
const slideHome = (play, id) => play.slides?.find((s) => s.runner === id && s.base === 4 && s.at != null)

const reachedHome = (play, { id, track }) => {
  if (slideHome(play, id)) return true
  const [x, y] = track.at(-1)[1]
  return Math.hypot(x, y) < 0.3 && track.some(([, [a, b]]) => Math.hypot(a, b) > 10)
}

// A tag on him, or a forced touch of the plate, as he gets there.
const metAtHome = (play, { id }, at) => play.catches?.some((c) =>
  c.tags?.some((tag) => tag.runner === id && tag.at > at - 1) ||
  [c, ...(c.touches ?? [])].some((e) => e.base === 4 && Math.abs(e.at - at) < 1))

export function scorers(play) {
  const { before, after } = play.pitch ?? {}
  if (!before || !after) return []
  const side = before.top ? 0 : 1
  const runs = after.score[side] - before.score[side]
  const there = play.actors.filter((a) => !a.fielding && a.track.length > 1 && reachedHome(play, a))
  // The run that ends a game leaves the bases as they were before the play.
  const off = there.filter((a) => !after.bases.includes(a.id))
  const home = off.length < runs ? there : off
  // Everyone who got there scored, unless there are fewer runs than men.
  return home.length <= runs ? home : home.filter((a) => !metAtHome(play, a, slideHome(play, a.id)?.at ?? arrival(a.track)[0]))
}

const arrival = (track) => {
  let i = track.length - 1
  while (i && Math.hypot(...track[i - 1][1].slice(0, 2)) < AT_HOME) i--
  return track[i]
}

// The end of his slide across the plate. The play can end before it does:
// the dirt slows him evenly to the place where the simulation has him stop.
function slidOut(slide, track) {
  // The recorded track, if it goes on that far, has the exact place.
  const to = new V(...(track.find(([t]) => t >= slide.end)?.[1] ?? slide.to))
  const keep = track.filter(([t]) => t <= slide.end)
  const [t0, xyz, yaw] = keep.at(-1)
  const from = new V(...xyz)
  const left = slide.end - t0
  const steps = Math.ceil(left / DT)
  for (let i = 1; i <= steps; i++) {
    const u = i / steps
    keep.push([t0 + u * left, from.clone().lerp(to, u * (2 - u)).toArray(), yaw])
  }
  keep.push([slide.up, to.toArray(), yaw])
  return { keep, at: slide.up, from: to, heading: angle(to), speed: 0, yaw, gone: to.length() }
}

// Where the recording lets go of him: his last knot before the plate at a
// walk or faster. A tag that comes later holds him on the plate until then.
function letGo(play, { id, track }) {
  const slide = slideHome(play, id)
  if (slide) return slidOut(slide, track)
  const tagged = Math.max(-Infinity, ...(play.catches ?? []).flatMap((c) => c.tags ?? [])
    .filter((tag) => tag.runner === id).map((tag) => tag.at))
  const there = track.indexOf(arrival(track))
  const yaw = track[there][2]
  if (tagged > track[there][0] - 0.3) {
    const at = Math.max(tagged, track[there][0]) + 0.3
    return { keep: track.filter(([t]) => t < at), at, from: new V(), heading: angle(new V(1, -1, 0)), speed: 0, yaw }
  }
  for (let i = there - 1; i > 0; i--) {
    const [t, a] = track[i]
    const [t0, b] = track[i - 1]
    const speed = Math.hypot(a[0] - b[0], a[1] - b[1]) / (t - t0)
    if (t <= t0 || speed < SCORER_WALK_MPS) continue
    const from = new V(a[0], a[1], 0)
    return { keep: track.slice(0, i + 1), at: t, from, heading: angle(from.clone().negate()), speed, yaw }
  }
  return null
}

// `jog` is for a man who does not walk from the start: how fast he goes, and how far.
function route({ from, heading, speed, at, yaw, gone = -from.length(), jog = null }, to, straight, radius, runOn, veer, end) {
  const p = from.clone()
  const knots = []
  let way = heading
  for (let t = at + DT; t <= end + 1e-9; t += DT) {
    const left = p.distanceTo(to)
    const usual = jog && gone < jog.far ? jog.speed : SCORER_WALK_MPS
    if (left < 0.05) break
    // Only a man who comes in at a run can run on. One who starts slowly walks off.
    const pace = runOn && gone < runOn && speed > usual ? speed : speed > usual
      ? Math.max(usual, speed - BRAKE * DT)
      : Math.min(usual, speed + SPEED_UP * DT)
    speed = Math.min(pace, Math.sqrt(2 * SPEED_UP * left))
    if (gone >= straight || veer) {
      const aim = (gone >= straight ? angle(to.clone().sub(p)) : heading + veer) - way
      const most = Math.min(speed / radius, TURN / speed) * DT
      way += clamp(Math.atan2(Math.sin(aim), Math.cos(aim)), -most, most)
    }
    const step = Math.min(left, speed * DT)
    p.addScaledVector(forward(way), step)
    gone += step
    knots.push([t, p.toArray(), yaw])
  }
  return knots
}

// Where one of the umpires is, each moment looked up once.
function umpireAt(play, base, role) {
  const { events } = review(play)
  const signals = umpireSignals(play, events, base)
  const spots = new Map()
  return (t) => {
    if (!spots.has(t)) spots.set(t, umpireSpot(role, play, t, events, signals, base).position)
    return spots.get(t)
  }
}

// The first way to his dugout that keeps clear of everyone, or the clearest. All of it
// must lie `within` where he may go.
function clearRoute(actors, actor, start, to, straights, end, umpires, { veers = VEER, wide = 0, within = () => true } = {}) {
  let best = null
  for (const veer of veers) for (const runOn of RUN_ON) for (const radius of RADIUS) for (const straight of straights) {
    const knots = route(start, to, straight, radius, runOn, veer, end)
    if (!knots.every(([, xyz]) => within(xyz))) continue
    let room = Infinity
    for (const [t, xyz] of knots) {
      const p = new V(...xyz)
      // The plate itself is the simulator's business.
      if (p.length() < 1) continue
      for (const umpire of umpires) room = Math.min(room, p.distanceTo(umpire(t)))
      for (const other of actors)
        if (other.id !== actor.id)
          room = Math.min(room, p.distanceTo(poseAt(other.track, t).position) - (other.fielding ? 0 : wide))
    }
    if (!best || room > best.room) best = { knots, room }
    if (room >= SCORER_ROOM_M) return best
  }
  return best ?? { knots: [], room: -Infinity }
}

// A man who is out on the bases goes to his dugout from where he got up or slowed down.
// `straights` are the ways he may keep on first, in metres, and `veers` how far he may bear
// off to the side on them, in radians. He keeps `wide` metres more from a runner. `room` is how near he comes to anyone.
export function wayOff(play, park, actor, start, to, end, { straights = [0], ...ways } = {}) {
  const base = park?.base ?? 27.432
  return clearRoute(play.actors, actor, start, to, straights, end, [1, 2, 3].map((role) => umpireAt(play, base, role)), ways)
}

export const walkOff = (...args) => wayOff(...args).knots

export function finishScorers(play, park, nextPlay) {
  const men = scorers(play)
    .map((actor) => ({ actor, start: letGo(play, actor) }))
    .filter((m) => m.start)
    .sort((a, b) => a.start.at - b.start.at)
  if (!men.length) return play
  const base = park?.base ?? 27.432
  const specs = dugoutSpecs(park)
  // He is still walking while the viewer waits for the next batter.
  const end = (play.recordedEnd ?? play.duration) + (nextPlay ? breakLength([play, nextPlay], 0) : LAST_WAIT_S)
  const moved = new Map()
  const plate = [umpireAt(play, base, 0)]
  for (const { actor, start } of men) {
    const team = (actor.id >> 8) & 1
    const dugout = specs[team]
    if (!dugout) continue
    const others = play.actors.map((a) => moved.get(a.id) ?? a)
    const { knots } = clearRoute(others, actor, start, dugout.threshold.clone().setZ(0), STRAIGHT[team], end, plate)
    // `recorded` keeps the cameras and the score box on the simulator's route.
    moved.set(actor.id, { ...actor, recorded: actor.track, scoredAt: start.at,
      track: [...start.keep, ...knots] })
  }
  return { ...play, actors: play.actors.map((a) => moved.get(a.id) ?? a) }
}

// How long the picture must run for the men still on their way.
export function scorersDone(play) {
  return Math.max(0, ...play.actors.filter((a) => a.scoredAt != null).map((a) => a.track.at(-1)[0]))
}
