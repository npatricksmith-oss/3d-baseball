import { Vector3 as V } from 'three'
import { solveLeg } from './legs.js'
import { across, ease, joint, lerp, point } from './motion.js'
import { profile } from './profiles.js'
import { onTheRun } from './run-throw.js'
import { poseAt } from './tracks.js'

// An infielder who has no time for his glove picks up a slow roller with his bare
// hand (`bare` on a catch). The ball is outside his throwing-side foot. That arm hangs
// straight down to it, with that shoulder low. The glove stays out on the other side
// for balance until he throws. See MOTION-REFERENCES.md. Times are seconds, sizes
// metres, by eye.
const DOWN = [-0.34, -0.04]
const OUT = [-0.5, -0.16]
const BESIDE = 0.12 // the ball is this far outside his shoulder
const MOST = 0.4 // how far his body goes over for that
const HIPS = 0.45 // the share of it his hips go
const TILT = 0.085
// His hips stay high: he bends at the waist over nearly straight legs. Their height by
// stature, and when they start and stop to be up there.
const HIGH = 0.82
const LATE = 0.45 // how much taller he runs up to it, in radians
const DOWN_LOOK = -0.45
const UP = [-0.45, -0.2]
const ARM = 0.69 // his longest reach, by stature
const PALM = 0.05 // his palm is this far above the middle of the ball

export const bareHanded = (event) => Boolean(event?.bare) && !event.diving && !event.reachOnly && !event.tags?.length

// The place where he took it, which goes with him.
const placeOf = ({ actor, at, point: taken }, t) =>
  poseAt(actor.track, t).position.sub(poseAt(actor.track, at).position).add(taken)

// Where the ball is from then on: his fingers close round it.
export const ballInHand = (pose, event, t) =>
  placeOf(event, t).lerp(pose.arms[1 - pose.gloveArm].hand, ease(t - event.at, 0, 0.09))

export function pickBare(pose, event, t) {
  const { actor, at, throwAt } = event
  const { stature } = profile(actor)
  const dt = t - at
  const span = throwAt == null ? 1.2 : throwAt - at
  const down = ease(dt, ...DOWN) * (1 - ease(dt, 0.05, Math.min(0.42, 0.62 * span)))
  // His hand is on its way out to the side before he is up.
  const grips = onTheRun(event) ? ease(dt, ...DOWN) * (1 - ease(dt, -0.02, 0.55 * span)) : down
  const out = ease(dt, ...OUT) * (1 - ease(dt, ...(onTheRun(event) ? [0, 0.62 * span] : [0.4 * span, 0.85 * span])))
  if (!down && !out && dt < UP[0]) return pose
  const side = pose.gloveArm ? -1 : 1
  const hand = pose.arms[1 - pose.gloveArm]
  const mitt = pose.arms[pose.gloveArm]
  const lateral = across(pose.chest).multiplyScalar(side)
  const ball = placeOf(event, t)

  // He runs up to it tall and folds late.
  const tall = LATE * ease(dt, -0.55, -0.32) * (1 - ease(dt, -0.24, -0.06))
  const rises = pose.neck.clone()
  pose.neck.sub(pose.pelvis).applyAxisAngle(across(pose.chest), tall).add(pose.pelvis)
  rises.sub(pose.neck).negate()
  for (const arm of pose.arms) for (const v of [arm.shoulder, arm.elbow, arm.hand]) v.add(rises)
  // His eyes are on the ball, not on the plate.
  pose.look = lerp(pose.look, Math.min(pose.look, DOWN_LOOK), ease(dt, -0.6, -0.35) * (1 - ease(dt, 0.08, 0.3)))
  highHips(pose, HIGH * stature, ease(dt, ...UP) * (1 - ease(dt, 0.2, Math.min(0.5, 0.9 * span))))
  const over = Math.max(-MOST, Math.min(MOST, ball.clone().sub(hand.shoulder).dot(lateral) - BESIDE)) * down
  const move = lateral.clone().multiplyScalar(over)
  pose.pelvis.addScaledVector(move, HIPS)
  pose.neck.add(move)
  for (const arm of pose.arms) for (const v of [arm.shoulder, arm.elbow, arm.hand]) v.add(move)
  for (const leg of pose.legs) leg.hip.addScaledVector(move, HIPS)
  // As far as his planted feet let his hips go.
  for (const leg of [...pose.legs, pose.legs[0]]) {
    const way = leg.ankle.clone().sub(leg.hip)
    const more = Math.max(0, way.length() - 2.015 * leg.length) * down
    way.setLength(more)
    for (const v of [pose.pelvis, ...pose.legs.map((l) => l.hip)]) v.add(way)
  }
  pose.legs.forEach((leg) => solveLeg(leg))
  hand.shoulder.z -= TILT * stature * down
  mitt.shoulder.z += TILT * stature * down

  bring(hand, ball.setZ(ball.z + PALM + 0.7 * Math.max(0, -dt)), grips, point(new V(), pose.chest, side * 0.5, -0.8, 0.1), stature)
  const away = mitt.shoulder.clone().add(point(new V(), pose.chest, -side * 0.22 * stature, 0.02, -0.42 * stature))
  bring(mitt, away, out, point(new V(), pose.chest, -side, -0.5, 0.35), stature)
  hand.ballGrip = Math.max(hand.ballGrip ?? 0, ease(dt, -0.02, 0.08) * (throwAt == null ? 1 : 1 - ease(t, throwAt - 0.12, throwAt)))
  return pose
}

// Lifts his hips over his feet and lets his chest hang from them. His neck stays where it
// is, and his back keeps its length.
function highHips({ pelvis, neck, legs }, height, weight) {
  const lift = Math.max(0, height - pelvis.z) * weight
  if (!lift) return
  const back = pelvis.clone().sub(neck)
  const long = back.length()
  const rise = Math.max(-0.96 * long, Math.min(0.96 * long, back.z + lift))
  const level = back.clone().setZ(0).setLength(Math.sqrt(long * long - rise * rise))
  const move = level.setZ(rise).sub(back)
  for (const v of [pelvis, ...legs.map((leg) => leg.hip)]) v.add(move)
}

function bring(arm, to, weight, outward, stature) {
  if (!weight) return
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  pole.lerp(outward.normalize(), weight)
  // On the way between two places his arm keeps its length.
  const long = lerp(arm.hand.distanceTo(arm.shoulder), to.distanceTo(arm.shoulder), weight)
  arm.hand.lerp(to, weight)
  const reach = arm.hand.clone().sub(arm.shoulder)
  reach.setLength(Math.min(long, ARM * stature))
  arm.hand.copy(arm.shoulder).add(reach)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, 0.343 * stature)
}
