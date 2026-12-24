import { Matrix4, Vector3 as V } from 'three'
import { across, angle, clamp, ease, forward, joint, lerp, turn } from './motion.js'
import { poseAt } from './tracks.js'
import { wristFor } from './wrist.js'

// "I got it": the first baseman has the ball and takes it to the bag himself
// (#189). The recording gives the moment he calls the pitcher off. He keeps
// the ball in his glove and shows the pitcher the open palm of his free hand.
//
// Seconds after the call: he comes up out of the scoop first, and the hand is
// up soon after the pitcher hears him (0.3 s, bb_game's CALL_HEARD_S). These
// times are estimates by eye.
const RISE = [0.12, 0.46]
const LOWER = 0.34
const DOWN = 1.35

// When his hand goes up and is down again, or null if this man never calls.
export function waveOff(play, actor, event) {
  const call = play.firstBaseCall
  if (!call || call.id !== actor.id || event?.actor !== actor) return null
  if (call.at < event.at - 1e-3 || call.at >= (event.throwAt ?? Infinity)) return null
  // The arm is free again for whatever he does next with the ball.
  const next = Math.min(
    ...event.touches.filter(({ at }) => at > call.at).map(({ at }) => at - 0.04),
    ...event.tags.filter(({ at }) => at > call.at).map(({ at }) => at - 0.3),
    event.throwAt == null ? Infinity : event.throwAt - 0.6,
  )
  const down = Math.min(call.at + DOWN, next)
  // With no time to get a hand all the way up and down he only calls.
  if (down - call.at < RISE[1] + LOWER) return null
  return { from: call.at + RISE[0], up: call.at + RISE[1], lower: down - LOWER, down }
}

export function waveOffAt(wave, t) {
  return ease(t, wave.from, wave.up) * (1 - ease(t, wave.lower, wave.down))
}

export function drawWaveOff(pose, play, actor, event, t, { stature }) {
  const wave = waveOff(play, actor, event)
  const weight = wave ? waveOffAt(wave, t) : 0
  const pitcher = weight && play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  if (!pitcher) return
  const bare = 1 - pose.gloveArm
  const side = bare ? 1 : -1
  const arm = pose.arms[bare]
  const way = angle(poseAt(pitcher.track, t).position.sub(pose.neck))
  // His arm goes toward the pitcher as far as the shoulder lets it, less
  // across his chest than out to its own side.
  const off = turn(0, way - pose.chest, 1)
  // With the pitcher right behind him the short way round changes sides.
  // The hand and the eyes come back to the middle before that, not across.
  const outward = -side * off
  const reach = pose.chest - side *
    (outward > 0 ? Math.min(outward, 1.5) : lerp(Math.max(outward, -0.1), 1.5, ease(-outward, 1.9, Math.PI)))
  const out = across(pose.chest).multiplyScalar(side)
  const target = arm.shoulder.clone()
    .addScaledVector(forward(reach), 0.2 * stature)
    .addScaledVector(out, 0.07 * stature)
  target.z += 0.36 * stature
  // Beside his head, not in front of his face.
  const beside = target.clone().sub(pose.neck).dot(out)
  target.addScaledVector(out, Math.max(0, 0.27 * stature - beside))
  const guide = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  arm.hand.lerp(target, weight)
  // Round the outside of the chest and chin on the way up and down.
  const bow = 0.12 * stature * Math.sin(Math.PI * weight)
  arm.hand.addScaledVector(out, bow).addScaledVector(forward(pose.chest), 0.6 * bow)
  const pole = out.clone().multiplyScalar(0.7).addScaledVector(forward(pose.chest), 0.35).setZ(-1).normalize()
  arm.elbow = joint(arm.shoulder, arm.hand, guide.lerp(pole, weight), 0.343 * stature)
  delete arm.guide
  arm.open = lerp(arm.open, 1, weight)
  // Fingers up, palm to the pitcher.
  const palm = forward(way)
  const fingers = new V(0, 0, 1)
  const frame = new Matrix4().makeBasis(palm.clone().negate(), fingers.clone().cross(palm.clone().negate()), fingers)
  const wrist = { roll: arm.roll ?? 0, hinge: arm.hinge ?? 0, deviation: arm.deviation ?? 0 }
  Object.assign(arm, wristFor(pose, arm, side, stature, frame, wrist, 0, weight))
  // He looks at the man he is talking to.
  const eyes = pose.chest + clamp(off, -1.2, 1.2) * (1 - ease(Math.abs(off), 1.9, Math.PI))
  pose.head = lerp(pose.head, turn(pose.head, eyes, 1), 0.85 * weight)
  pose.look = lerp(pose.look ?? 0, 0, 0.85 * weight)
}
