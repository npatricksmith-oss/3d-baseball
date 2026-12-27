import { Matrix4, Vector3 as V } from 'three'
import { across, angle, clamp, ease, forward, joint, lerp, turn } from './motion.js'
import { poseAt } from './tracks.js'
import { wristFor } from './wrist.js'

// "I got it": the first baseman has the ball and takes it to the bag himself
// (#189). The recording gives the moment he calls the pitcher off. He keeps
// the ball in his glove, holds his free arm out level toward the pitcher and shows
// him the open palm: "stay there" (Nathan, 2026-12-27).
//
// Seconds after the call: he comes up out of the scoop first, and the hand is
// out soon after the pitcher hears him (0.3 s, bb_game's CALL_HEARD_S). Four
// MLB first basemen on film have the arm out 0.25 to 0.5 s after they have the
// ball and bring it down 0.9 to 1.6 s after it.
const RISE = [0.12, 0.46]
const LOWER = 0.34
const DOWN = 1.35
// Shoulder to palm, as a share of his height scale: a soft elbow, not a locked one.
const LONG = 0.63
// How far (rad) the arm goes across his chest to a pitcher on his glove side.
const ACROSS = 0.45
const TIP = 0.35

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
  const down = Math.min(call.at + DOWN, next, turnsAway(play, actor, call.at + RISE[1]) + LOWER)
  // With no time to get a hand all the way up and down he only calls.
  if (down - call.at < RISE[1] + LOWER) return null
  return { from: call.at + RISE[0], up: call.at + RISE[1], lower: down - LOWER, down }
}

// A man with the glove on the pitcher's side who has to turn his back on the
// pitcher takes his arm in as he turns to run, not across his body behind him.
// He turns once he is up to about 2.2 m/s.
function turnsAway(play, actor, from) {
  const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  if (!pitcher) return Infinity
  for (let t = from; t < from + DOWN; t += 0.02) {
    const spot = poseAt(actor.track, t).position
    const run = poseAt(actor.track, t + 0.1).position.sub(poseAt(actor.track, t - 0.1).position).setZ(0)
    if (run.length() < 0.44) continue
    const off = turn(0, angle(poseAt(pitcher.track, t).position.sub(spot)) - angle(run), 1)
    if (actor.throwingSide * off < -1.5) return t
  }
  return Infinity
}

export function waveOffAt(wave, t) {
  return ease(t, wave.from, wave.up) * (1 - ease(t, wave.lower, wave.down))
}

export function drawWaveOff(pose, play, actor, event, t, { stature }) {
  const wave = waveOff(play, actor, event)
  const pitcher = wave && waveOffAt(wave, t) && play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  if (!pitcher) return
  const bare = 1 - pose.gloveArm
  const side = bare ? 1 : -1
  const arm = pose.arms[bare]
  const way = angle(poseAt(pitcher.track, t).position.sub(pose.neck))
  // The pitcher's place from straight ahead of his chest, toward the free arm.
  const off = turn(0, way - pose.chest, 1)
  const outward = side * off
  // No arm for a man right behind him, where left and right change places.
  const weight = waveOffAt(wave, t) * (1 - ease(Math.abs(outward), 2.3, 3))
  if (!weight) return
  // The arm goes toward the pitcher as far as the shoulder lets it. A hand that
  // points across him goes round the glove on the way out and back.
  const inner = lerp(0.6, -ACROSS, weight)
  const reach = pose.chest + side * clamp(outward, inner, 1.5)
  const out = across(pose.chest).multiplyScalar(side)
  // The arm is level and nearly straight, the hand a little under the shoulder.
  const target = arm.shoulder.clone().addScaledVector(forward(reach), LONG * stature)
  target.z -= 0.03 * stature
  const guide = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  arm.hand.lerp(target, weight)
  // Round the outside of the chest on the way out and back.
  const bow = lerp(0.08, 0.16, ease(-outward, 0, 0.5)) * stature * Math.sin(Math.PI * weight)
  arm.hand.addScaledVector(out, bow).addScaledVector(forward(pose.chest), 0.6 * bow)
  const pole = out.clone().setZ(-0.8).normalize()
  arm.elbow = joint(arm.shoulder, arm.hand, guide.lerp(pole, weight), 0.343 * stature)
  delete arm.guide
  arm.open = lerp(arm.open, 1, weight)
  // "Stay there": palm to the pitcher, fingers up and a little toward him, as
  // far as a wrist goes back on a level arm.
  const palm = forward(way).multiplyScalar(Math.cos(TIP)).setZ(-Math.sin(TIP))
  const fingers = forward(way).multiplyScalar(Math.sin(TIP)).setZ(Math.cos(TIP))
  const frame = new Matrix4().makeBasis(palm.clone().negate(), fingers.clone().cross(palm.clone().negate()), fingers)
  const wrist = { roll: arm.roll ?? 0, hinge: arm.hinge ?? 0, deviation: arm.deviation ?? 0 }
  Object.assign(arm, wristFor(pose, arm, side, stature, frame, wrist, 0, weight))
  // He looks at the man he is talking to.
  const eyes = pose.chest + clamp(off, -1.2, 1.2)
  pose.head = lerp(pose.head, turn(pose.head, eyes, 1), 0.85 * weight)
  pose.look = lerp(pose.look ?? 0, 0, 0.85 * weight)
}
