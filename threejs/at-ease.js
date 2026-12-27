import { Vector3 as V } from 'three'
import { inMirror } from './bat-hold.js'
import { moverMotion } from './change-steps.js'
import { handOver } from './defense.js'
import { clamp, lerp, turn } from './motion.js'
import { sideChangePose } from './side-change.js'

// When the play is over the recording leaves each fielder as he was at that moment,
// often bent and with his feet apart, until the next hitter comes. On film the men stand
// up, let their arms hang and turn to walk back to their places. This is the viewer's own.
// All the times are estimates.
// He goes on watching this long after the play, and one man a little longer than another, s.
const WATCHES_S = 0.3
const STAGGER_S = 0.09
// After his own throw, catch or tag he has finished with it, s.
const DONE_S = 0.85
// He brings his feet under him one after the other, s.
export const EASE_S = 0.95
const STILL_MPS = 0.3
// One who knows where to go turns this soon instead, s.
const TURNS_S = 0.05
// He does not walk to a place as near as this, m.
const STEPS_OVER_M = 1.2

const stand = (actor, at, heading, gloveArm, t, specs = []) => sideChangePose(
  { actor, from: at, to: at, depart: 0, arrive: 0, speed: 1, finalFacing: heading, gloveArm }, t + 1000, { specs })

// The last moment he moves over the ground.
function stillFrom(track) {
  for (let i = track.length - 1; i > 0; i--) {
    const [t, a] = track[i]
    const [t0, b] = track[i - 1]
    if (Math.hypot(a[0] - b[0], a[1] - b[1]) > STILL_MPS * (t - t0)) return t
  }
  return -Infinity
}

// When he stands up, or null if the play has nothing of this. After a pitch that nobody hits
// the men wait for the next one (prep-step.js).
const starts = new WeakMap()
export function restsFrom(play, actor, events) {
  if (!actor.fielding || play.pitch?.contact == null || !actor.track?.length) return null
  if (!starts.has(actor.track)) {
    const over = play.recordedEnd ?? play.duration
    const own = events.filter((e) => e.actor.id === actor.id)
    const busy = own.flatMap((e) => [(e.throwAt ?? e.at) + DONE_S, (e.riseAt ?? -Infinity) + 0.35, ...(e.tags ?? []).map((tag) => tag.at + DONE_S)])
    starts.set(actor.track, Math.max(over + WATCHES_S + STAGGER_S * ((actor.id & 127) * 4 % 9), stillFrom(actor.track) + 0.15, ...busy))
  }
  return starts.get(actor.track)
}

// `pose` is his body in the play. He keeps the way he faces.
export function atEase(play, actor, pose, t, events) {
  const from = restsFrom(play, actor, events)
  if (from == null || t <= from || pose.prone) return pose
  const { mirror, gloveArm, hips, pelvis } = pose
  const plain = mirror === 1
  const rest = inMirror(stand(actor, new V(pelvis.x * mirror, pelvis.y, 0), plain ? hips : Math.PI - hips,
    plain ? gloveArm : 1 - gloveArm, t), mirror)
  return t >= from + EASE_S ? { ...pose, ...rest } : { ...pose, ...handOver(pose, rest, (t - from) / EASE_S, 0) }
}

// From one body to another on the same side of the mirror: one foot, then the other.
const change = (from, to, u) => u <= 0 ? from : u >= 1 ? to
  : handOver(from, to, u, turn(0, to.hips - from.hips, 1))

// How long he takes to turn this far round, s.
const turnTime = (far) => lerp(0.4, 1, clamp(Math.abs(far) / Math.PI, 0, 1))

// The way he faces on the field, not in the mirror.
const facing = ({ hips, mirror }) => (mirror === 1 ? hips : Math.PI - hips)

// The break between two plays has its own men (`mover`), who stand ready to go. Let him go on
// from his body in the play instead: he turns with a step or two and then sets off.
// `bodyAt` is that body on the clock of the break.
export function setsOff(mover, bodyAt, specs) {
  const { actor, depart, from: at, to, finalFacing, gloveArm } = mover
  // He only steps over to a place this near.
  const way = at.distanceTo(to)
  const near = !mover.route && way < STEPS_OVER_M
  const course = near ? finalFacing : moverMotion(mover, depart).course
  // How long the turn takes depends on the way he faces, and that changes little now.
  const turning = (body) => turn(facing(body), course, 1) - facing(body)
  const turns = turnTime(turning(bodyAt(depart)))
  const leaves = depart - turns
  const time = near ? Math.max(turns, 0.5 + 0.75 * way) : turns
  const last = bodyAt(leaves)
  const { mirror } = last
  const from = facing(last)
  const far = turning(last)
  const walk = (t) => inMirror(near ? stand(actor, to, finalFacing, gloveArm, t, specs) : sideChangePose(mover, t, { specs }), mirror)
  const half = (t) => inMirror(stand(actor, at.clone().lerp(to, near ? 0.5 : 0), from + far / 2, gloveArm, t, specs), mirror)
  return {
    ...mover,
    leaves,
    arrive: near ? leaves + time : mover.arrive,
    pose(t) {
      const u = (t - leaves) / time
      if (u >= 1) return walk(t)
      if (u <= 0) return bodyAt(t)
      if (Math.abs(far) < 1.3 && !(near && way > 0.6)) return change(last, walk(t), u)
      return u < 0.5 ? change(last, half(t), 2 * u) : change(half(t), walk(t), 2 * u - 1)
    },
  }
}

// When he sets off that way, s after the end of the play as it is shown. One who does not
// have the ball goes before the others in the picture have come to a stop. `now` is the
// time of the break at which the next play was known.
export function goesAt(play, actor, events, course, hips, now) {
  const time = turnTime(turn(hips, course, 1) - hips)
  const rests = restsFrom(play, actor, events)
  const last = events.at(-1)
  const first = last?.actor.id === actor.id && last.throwAt == null ? Math.max(0, now) : now
  return Math.max(first, rests == null ? 0 : rests + TURNS_S - play.duration) + time + 0.02
}

// He is in his place before the next pitch, and there he takes up the pose in which it
// begins (`body`), so that nobody jumps as the picture goes on. `end` is the end of the break.
const SETS_S = 0.9
export function getsSet(mover, body, end, specs) {
  const steps = mover.pose ?? ((t) => sideChangePose(mover, t, { specs }))
  const done = end - 0.02 - 0.07 * ((mover.actor.id & 127) * 5 % 9)
  const from = Math.max(mover.arrive, done - SETS_S)
  const pose = (t) => {
    if (t <= from) return steps(t)
    return t >= end - 0.02 ? body : change(inMirror(steps(t), body.mirror), body, (t - from) / Math.max(0.3, Math.min(SETS_S, end - 0.02 - from)))
  }
  return { ...mover, pose }
}
