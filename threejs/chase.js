import { Vector3 as V } from 'three'
import { bagDistance, ease, joint, point } from './motion.js'
import { profile } from './profiles.js'
import { poseAt } from './tracks.js'

// A fielder who chases a runner caught between two bases holds the ball up
// beside his ear in his bare hand, ready to throw (#244; MOTION-REFERENCES.md).
// The recording has only his route, the runner's and the throw. Metres and
// seconds. The sizes are estimates by eye.
const TAKEN_S = 0.42 // the ball is in his hand this long after the catch or the last tag
const THROW_S = 0.42 // his throw takes over this long before the release
export const RAISE_S = 0.28
const SHORTEST_S = 0.35 // up and down again takes longer than less of a chase
const RUNNING_MPS = 2
const OFF_BASE_M = 2
const FAR_M = 22
const TOWARD = 0.6 // cosine of the most he runs to the side of him
const DT = 0.05

const flat = (track, t) => poseAt(track, t).position.setZ(0)

const chases = new WeakMap()
// From when to when he goes after a runner with the ball in his hand, or null.
export function chaseOf(play, event, base) {
  if (chases.has(event)) return chases.get(event)
  const { actor, at, throwAt, tags = [] } = event
  let chase = null
  if (actor?.fielding && throwAt != null && !event.pickoff && !event.receive && !event.diving) {
    const from = Math.max(at, ...tags.map((tag) => tag.at)) + TAKEN_S
    const to = throwAt - THROW_S
    const runners = play.actors.filter((a) => !a.fielding)
    const after = (t) => {
      const spot = flat(actor.track, t)
      const run = flat(actor.track, t + 0.1).sub(flat(actor.track, t - 0.1)).divideScalar(0.2)
      if (run.length() < RUNNING_MPS) return false
      return runners.some(({ track }) => {
        const him = flat(track, t)
        const way = him.clone().sub(spot)
        return way.length() < FAR_M && way.dot(run) > TOWARD * way.length() * run.length() &&
          Math.min(bagDistance(him, base), him.length()) > OFF_BASE_M
      })
    }
    const times = []
    for (let t = from; t <= to; t += DT) if (after(t)) times.push(t)
    // Once it is up it stays up until he throws.
    if (times.length && to - times[0] > SHORTEST_S) chase = { from: times[0], to }
  }
  chases.set(event, chase)
  return chase
}

// Raise the hand that has the ball. The pose of the throw follows from there.
export function carryHigh(pose, play, event, t, base) {
  const chase = chaseOf(play, event, base)
  if (!chase) return
  const up = ease(t, chase.from, chase.from + RAISE_S) * (1 - ease(t, chase.to, chase.to + RAISE_S))
  if (!up) return
  const arm = pose.arms[1 - pose.gloveArm]
  const side = pose.gloveArm ? -1 : 1
  const { stature } = profile(event.actor)
  const high = point(pose.neck, pose.chest, side * 0.22 * stature, 0.01, 0.13 * stature)
  // Bent over as he runs, his shoulder can be as high as his neck.
  high.z = Math.max(high.z, arm.shoulder.z + 0.18 * stature)
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  pole.lerp(point(new V(), pose.chest, side * 0.75, -0.25, -0.6).normalize(), up)
  arm.hand.lerp(high, up)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, 0.343 * stature)
  arm.ballGrip = Math.max(arm.ballGrip ?? 0, up)
}
