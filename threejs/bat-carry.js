import { Matrix4, Quaternion, Vector3 as V } from 'three'
import { shoulderCap } from './arms.js'
import { across, ease, forward, lerp, turn } from './axes.js'
import { gripChain } from './bat-arm.js'
import { joint } from './motion.js'
import { batDepth, batReach, batSlant } from './grips.js'

// A hitter running out a swing does not leave his bat where the swing ends.
// His top hand lets go there. The bottom hand brings the bat down off his
// shoulder to his side, barrel behind, and opens a step or two up the line,
// so that it falls behind him (#204). These times are estimates, in seconds
// from the end of the swing: when he lets go, and when the bat is down.
export const CARRY_S = 0.42
const LOWER_S = 0.34
// Knob to the middle of the bottom hand, in metres.
export const BOTTOM_GRIP = 0.077

const UP = new V(0, 0, 1)
// The bat's handle in the frame of the hand that holds it (bat-arm.js).
const HANDLE = new V(Math.sin(batSlant), Math.cos(batSlant), 0)
// At his side the arm hangs a little behind the hip and clear of it: out,
// forward and up from the shoulder, then the share of the arm's length.
const HANG = [0.3, -0.24, -0.92, 0.54]
// The hand hangs thumb back. How far the wrist lets the barrel trail up
// behind him, and out away from his legs, in radians.
const TRAIL = 0.42
const CLEAR = 0.24

const swing = (from, to, u) =>
  new V(1, 0, 0).applyQuaternion(new Quaternion().slerp(new Quaternion().setFromUnitVectors(from, to), u)
    .multiply(new Quaternion().setFromUnitVectors(new V(1, 0, 0), from)))

// The way his hand hangs with the bat down, for a man running toward +X.
const HUNG = (() => {
  const ahead = forward(Math.PI)
  const fingers = ahead.clone().multiplyScalar(-Math.sin(TRAIL)).addScaledVector(UP, -Math.cos(TRAIL))
  const thumb = ahead.clone().multiplyScalar(-Math.cos(TRAIL)).addScaledVector(UP, Math.sin(TRAIL))
  return new Quaternion().setFromRotationMatrix(
    new Matrix4().makeBasis(fingers, thumb, new V().crossVectors(fingers, thumb)),
  ).premultiply(new Quaternion().setFromAxisAngle(UP, CLEAR))
})()

// Part of the turn from one way of holding the bat to the other. `slerp` takes
// the shorter way round, which can change sides while his body turns under
// the bat. This keeps to the side it is given.
function turnTo(from, to, u) {
  const half = Math.acos(Math.max(-1, Math.min(1, from.dot(to))))
  const all = Math.sin(half)
  if (all < 1e-6) return from.clone()
  const [a, b] = [Math.sin((1 - u) * half) / all, Math.sin(u * half) / all]
  return new Quaternion(
    a * from.x + b * to.x, a * from.y + b * to.y, a * from.z + b * to.z, a * from.w + b * to.w,
  ).normalize()
}

// Two bones of the drawn arm between a shoulder and a wrist.
function bendElbow(cap, wrist, pole, upper, lower) {
  const axis = wrist.clone().sub(cap)
  const reach = axis.length()
  axis.normalize()
  const along = (upper ** 2 - lower ** 2 + reach ** 2) / (2 * reach)
  const out = pole.clone().addScaledVector(axis, -pole.dot(axis)).normalize()
  return cap.clone().addScaledVector(axis, along)
    .addScaledVector(out, Math.sqrt(Math.max(0, upper ** 2 - along ** 2)))
}

// His bottom arm `since` seconds after the swing, with the bat in it. `last`
// is his pose as the swing ends, and the rest is where his body is now.
export function carryArm(last, { neck, pelvis, chest, heading, shoulder, stature }, since) {
  const start = last.arms[1]
  const from = gripChain(start, 1, stature)
  const turned = new Quaternion().setFromAxisAngle(UP, last.chest - chest)
  const u = ease(since, 0, LOWER_S)
  const cap = from.cap.clone().sub(last.neck).applyQuaternion(turned).add(neck)
    .lerp(shoulderCap({ neck, pelvis }, { shoulder }), u)
  const ahead = forward(heading)
  const out = across(heading)

  const reach = from.wrist.clone().sub(from.cap).applyQuaternion(turned)
  const hang = out.clone().multiplyScalar(HANG[0]).addScaledVector(ahead, HANG[1])
    .addScaledVector(UP, HANG[2]).normalize()
  const wrist = swing(reach.clone().normalize(), hang, u)
    .multiplyScalar(lerp(reach.length(), HANG[3] * stature, u)).add(cap)
  const pole = from.elbow.clone().sub(from.cap).applyQuaternion(turned)
  pole.addScaledVector(reach, -pole.dot(reach) / reach.lengthSq()).normalize()
  pole.lerp(out.clone().multiplyScalar(0.5).addScaledVector(ahead, -1).normalize(), u)

  const palm = new Quaternion().setFromRotationMatrix(from.palm).premultiply(turned)
  // Both ways of holding it are counted from the chest as the swing ended,
  // so the bat goes round on the same side however he turns meanwhile.
  const first = new Quaternion().setFromAxisAngle(UP, Math.PI - last.chest).multiply(HUNG)
  if (first.dot(new Quaternion().setFromRotationMatrix(from.palm)) < 0) first.set(-first.x, -first.y, -first.z, -first.w)
  const down = first.premultiply(new Quaternion().setFromAxisAngle(UP, -turn(0, heading - last.chest, 1)))
  const held = turnTo(palm, down, u)
  const grip = HANDLE.clone().applyQuaternion(held)
  const hand = new V(batReach, 0, -batDepth).applyQuaternion(held).add(wrist)
  // The bones go back to their own lengths (arms.js) after the swing's stretch.
  const elbow = bendElbow(cap, wrist, pole,
    lerp(from.elbow.distanceTo(from.cap), 0.315 * stature, u),
    lerp(from.wrist.distanceTo(from.elbow), 0.272 * stature, u))
  // The same arm as the rest of the pose has it, from shoulder joint to palm.
  const joints = start.shoulder.clone().sub(last.neck).applyQuaternion(turned).add(neck).lerp(shoulder, u)
  const bent = start.elbow.clone().sub(start.shoulder.clone().lerp(start.hand, 0.5)).applyQuaternion(turned)
    .normalize().lerp(pole, u)
  bent.projectOnPlane(hand.clone().sub(joints))
  return {
    shoulder: joints, elbow: joint(joints, hand, bent, 0.34 * stature), hand, grip, release: 0,
    // How far the bat has turned since the swing, for the bat itself.
    turned: held.clone().multiply(new Quaternion().setFromRotationMatrix(from.palm).invert()),
    carry: {
      cap, elbow, wrist, palm: new Matrix4().makeRotationFromQuaternion(held),
      upper: elbow.clone().sub(cap).normalize(), fore: wrist.clone().sub(elbow).normalize(),
    },
  }
}
