import { breakLength } from './inning.js'
import { dugoutSpecs } from './dugouts.js'
import { angle, clamp } from './motion.js'
import { SCORER_ROOM_M, SCORER_WALK_MPS, wayOff } from './scorer-finish.js'
import { poseAt } from './tracks.js'

// The recording lets go of a batter when his fly ball is caught, wherever he is.
// He stood there until the next pitch, and the runner who went back to first ran
// through him (Nathan, 96951/23). In MLB clips the batter keeps on at a jog, clear
// of that runner, and leaves for his dugout. Only the viewer's copy changes.
// The times and speeds are estimates.
export const FLY_JOG_MPS = 3.2
const LEAST_JOG_M = 6
// He sees the catch before he does anything about it.
const SEES_S = 0.25
// One who has hardly left the box has his own way off (hitter-walk.js).
const NEAR_HOME_M = 8
const MOVING_MPS = 0.5
// How far he may go on before he turns to his dugout, in metres.
const STRAIGHT = [0, 1.5, 3, 5, 8]
// He goes no farther than this into the outfield if he can help it, in metres from
// the line through first and second.
const OUTFIELD_M = 4.5
// And how far he bears off to the side on it to get round a man, in radians.
const VEER = [0, -0.35, 0.35, -0.8, 0.8, -1.3, 1.3]
// So much more room than others get he leaves to a runner who goes back, in metres,
// and so much when that would send him far round.
const WIDE_M = 1.6
const LESS_WIDE_M = 0.6
// How long he may stand and let the runner go by, in seconds.
const WAIT = [0.7, 1.4, 2.1, 3]
const LAST_WAIT_S = 2.4

// The catch that put the batter out, if the half goes on after it. After the
// third out both clubs leave together (side-change.js).
export function flyOut(play) {
  const { before, after } = play.pitch ?? {}
  if (!before || !after || after.inning !== before.inning || after.top !== before.top || after.outs > 2) return null
  const taken = play.catches?.[0]
  return taken?.caughtInAir && !after.bases.includes(play.batter) ? taken : null
}

// He jogs at first and walks the rest, so that he comes to the dugout in the time he has.
const jogFor = (far, time) => clamp(
  (far / SCORER_WALK_MPS - time) / (1 / SCORER_WALK_MPS - 1 / FLY_JOG_MPS), LEAST_JOG_M, far)

export function leaveAfterFly(play, park, nextPlay) {
  const taken = play.actors && flyOut(play)
  const batter = taken && play.actors.find((a) => a.id === play.batter && !a.fielding)
  const dugout = batter && dugoutSpecs(park)[(batter.id >> 8) & 1]
  if (!dugout || batter.track.length < 2 || batter.scoredAt != null) return play
  const at = taken.at + SEES_S
  const from = poseAt(batter.track, at).position.setZ(0)
  if (from.length() < NEAR_HOME_M) return play
  const velocity = from.clone().sub(poseAt(batter.track, at - 0.1).position.setZ(0)).divideScalar(0.1)
  const speed = velocity.length()
  const to = dugout.threshold.clone().setZ(0)
  const end = (play.recordedEnd ?? play.duration) + (nextPlay ? breakLength([play, nextPlay], 0) : LAST_WAIT_S)
  const yaw = batter.track.at(-1)[2]
  const base = park?.base ?? 27.432
  const standing = speed < MOVING_MPS
  const way = (wait, { wide = WIDE_M, far = OUTFIELD_M } = {}) => ({ wait, ...wayOff(play, park, batter, {
    from, speed, gone: 0, at: at + wait, yaw,
    heading: angle(standing ? to.clone().sub(from) : velocity),
    jog: { speed: FLY_JOG_MPS, far: jogFor(from.distanceTo(to), end - at - wait) },
  }, to, end, {
    straights: STRAIGHT, veers: VEER, wide, within: ([x, y]) => (x + y) / Math.SQRT2 - base < far,
  }) })
  // One who had stopped may let the runner go by first.
  let best = way(0)
  for (const wait of standing ? WAIT : []) {
    if (best.room >= SCORER_ROOM_M) break
    const later = way(wait)
    if (later.room > best.room + 0.1) best = later
  }
  for (const other of [{ wide: LESS_WIDE_M }, { wide: LESS_WIDE_M, far: Infinity }]) {
    if (best.room >= SCORER_ROOM_M) break
    const next = way(0, other)
    if (next.room >= SCORER_ROOM_M || next.room > best.room + WIDE_M - LESS_WIDE_M) best = next
  }
  const { knots, wait } = best
  if (!knots.length) return play
  // `recorded` keeps the cameras and the score box on the simulator's route.
  const leaves = { ...batter, recorded: batter.recorded ?? batter.track, leavesAt: at,
    track: [...batter.track.filter(([t]) => t < at - 0.01), [at, from.toArray(), yaw],
      ...(wait ? [[at + wait, from.toArray(), yaw]] : []), ...knots] }
  return { ...play, actors: play.actors.map((a) => (a === batter ? leaves : a)) }
}
