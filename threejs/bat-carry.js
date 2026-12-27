import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { shoulderCap } from './arms.js'
import { across, basis, ease, forward, lerp } from './axes.js'
import { gripChain } from './bat-arm.js'
import { joint } from './motion.js'
import { BOTTOM_GRIP, batDepth, batReach, batSlant } from './grips.js'

// A hitter running out a swing does not leave his bat where the swing ends.
// His top hand lets go there. The bottom hand brings the bat down off his
// shoulder to his side, barrel behind, and opens a step or two up the line,
// so that it falls behind him (#204). These times are estimates, in seconds
// from the end of the swing: when he lets go, and when the bat is down.
export const CARRY_S = 0.36
const LOWER_S = 0.356

const UP = new V(0, 0, 1)
// The bat's handle in the frame of the hand that holds it (bat-arm.js).
function handle(slide) {
  const slant = lerp(...batSlant, slide)
  return new V(Math.sin(slant), Math.cos(slant), 0)
}
// At his side the arm hangs a little behind the hip and clear of it: out,
// forward and up from the shoulder, then the share of the arm's length.
const HANG = [0.4, -0.6, -0.7, 0.565]
// On the way there his arm opens wide, long and out to his side, and on behind him.
const WIDE = [0.8, -0.55, 0.05, 0.58]
// The bat then trails: where the barrel points, out, forward and up.
const TRAILS = [0.42, -0.9, -0.08]
// The hand hangs palm out, with the thumb turned back and away from his leg:
// how far the forearm turns the palm up, the wrist bends to the palm, and then
// to the thumb, in radians.
const HANGS = new Quaternion().setFromEuler(new Euler(1.45, 0, 0.1, 'XYZ'))
const swing = (from, to, u) => new Quaternion().slerp(new Quaternion().setFromUnitVectors(from, to), u)

// Which way his forearm points and where its elbow's hinge is.
const forearm = ({ cap, elbow, wrist }) => new Quaternion().setFromRotationMatrix(
  basis(wrist.clone().sub(elbow), cap.clone().sub(elbow)),
)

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
  const { slide = 1 } = start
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
  const wide = out.clone().multiplyScalar(WIDE[0]).addScaledVector(ahead, WIDE[1])
    .addScaledVector(UP, WIDE[2]).normalize()
  // Round to the side first, then down: one smooth curve between the two.
  const from0 = reach.clone().normalize()
  const over = swing(from0, wide, ease(u, 0, 0.75))
  const way = from0.clone().applyQuaternion(over)
  over.premultiply(swing(way, hang, ease(u, 0.3, 1)))
  const long = lerp(lerp(reach.length(), WIDE[3] * stature, ease(u, 0, 0.6)), HANG[3] * stature, ease(u, 0.5, 1))
  const wrist = from0.clone().applyQuaternion(over).multiplyScalar(long).add(cap)
  const pole = from.elbow.clone().sub(from.cap).applyQuaternion(turned)
  pole.addScaledVector(reach, -pole.dot(reach) / reach.lengthSq()).normalize()
  // The elbow stays on the same side of the arm as it swings round. So the arm does not twist.
  pole.applyQuaternion(over)

  // The bones go back to their own lengths (arms.js) after the swing's stretch.
  const elbow = bendElbow(cap, wrist, pole,
    lerp(from.elbow.distanceTo(from.cap), 0.315 * stature, u),
    lerp(from.wrist.distanceTo(from.elbow), 0.272 * stature, u))
  // The hand turns on his forearm, from how the swing left it to how it hangs,
  // and the bat goes with it. So neither the forearm nor the wrist goes
  // farther round than it can (#228).
  const held = forearm({ cap, elbow, wrist }).multiply(
    forearm(from).invert().multiply(new Quaternion().setFromRotationMatrix(from.palm)).slerp(HANGS, u))
  // The barrel stays behind him all the way down.
  const trails = out.clone().multiplyScalar(TRAILS[0]).addScaledVector(ahead, TRAILS[1])
    .addScaledVector(UP, TRAILS[2]).normalize()
  held.premultiply(new Quaternion().slerp(
    new Quaternion().setFromUnitVectors(handle(slide).applyQuaternion(held), trails), u ** 0.7))
  const grip = handle(slide).applyQuaternion(held)
  const hand = new V(lerp(...batReach, slide), 0, -batDepth).applyQuaternion(held).add(wrist)
  // The same arm as the rest of the pose has it, from shoulder joint to palm.
  const joints = start.shoulder.clone().sub(last.neck).applyQuaternion(turned).add(neck).lerp(shoulder, u)
  const bent = start.elbow.clone().sub(start.shoulder.clone().lerp(start.hand, 0.5)).applyQuaternion(turned)
    .normalize().lerp(pole, u)
  bent.projectOnPlane(hand.clone().sub(joints))
  return {
    shoulder: joints, elbow: joint(joints, hand, bent, 0.34 * stature), hand, grip, release: 0, slide,
    // How far the bat has turned since the swing, for the bat itself.
    turned: held.clone().multiply(new Quaternion().setFromRotationMatrix(from.palm).invert()),
    carry: {
      cap, elbow, wrist, palm: new Matrix4().makeRotationFromQuaternion(held),
      upper: elbow.clone().sub(cap).normalize(), fore: wrist.clone().sub(elbow).normalize(),
    },
  }
}
