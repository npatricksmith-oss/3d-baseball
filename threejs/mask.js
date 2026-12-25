import { Quaternion, Vector3 as V } from 'three'
import { headCentre, headTurnOf, helmetPivot } from './head.js'
import { across, clamp, ease, forward, joint, lerp } from './motion.js'
import { profile } from './profiles.js'
import { ballAt } from './tracks.js'

// A catcher takes his mask off for a pop-up so that he can see it (#233).
// Seconds after contact, from seven clips of catchers under pop-ups in July
// and August 2026: his bare hand is at the mask after 0.85 to 1.55 s, and he
// lets go of it after 1.25 to 1.8 s. MOTION-REFERENCES.md has the clips.
export const MASK = Object.freeze({
  reach: 0.62,
  grab: 0.95,
  toss: 1.36,
  down: 1.75,
  // Each man is up to this much later than that.
  later: 0.3,
  // He keeps it on for a ball that is up for less time than this, comes down
  // farther from the plate, or reaches him too soon after he throws it off.
  up: 2.6,
  near: 25,
  spare: 0.9,
})
const G = 9.81
// The middle of the mask, and where the hand takes it, in the frame of the head.
const MIDDLE = new V(-0.1, 0, -0.025)
const CHIN = new V(-0.17, 0, -0.11)
// Its middle is this far off the ground when it lies on its side bars.
const LIES = 0.05
// On its back, the bars up.
const FLAT = new Quaternion().setFromUnitVectors(new V(-1, 0, 0), new V(0, 0, 1))

const role = (actor) => (actor.fielding ? actor.id & 127 : 0)
const plans = new WeakMap()

// When he takes it off on this play, or null.
export function maskPlan(play, events, contact) {
  if (play.pitch?.contact == null || !play.ball?.length) return null
  const kept = plans.get(play)
  if (kept && kept.contact === contact) return kept.plan
  const made = plan(play, events, contact)
  plans.set(play, { contact, plan: made })
  return made
}
function plan(play, events, contact) {
  const catcher = play.actors.find((a) => role(a) === 2)
  if (!catcher) return null
  // Where the ball comes down: in a glove, or on the ground.
  const first = events[0]
  const until = first && !first.receive ? first.at : play.ball.at(-1)[0]
  const bounce = play.ball.find(([t, p]) => t > contact + 0.3 && t < until && p[2] < 0.06)?.[0] ?? until
  if (bounce - contact < MASK.up) return null
  const spot = ballAt(play.ball, bounce)
  if (Math.hypot(spot.x, spot.y) > MASK.near) return null
  const id = catcher.playerId ?? catcher.id
  const late = contact + MASK.later * ((Math.imul(id ^ 0x3d1f, 0x9e3779b1) >>> 16) / 65536)
  const mine = events.find((e) => role(e.actor) === 2)
  if (mine && mine.at - (late + MASK.toss) < MASK.spare) return null
  return { catcher, reach: late + MASK.reach, grab: late + MASK.grab, toss: late + MASK.toss, down: late + MASK.down }
}

const wornAt = (pose) => {
  const turned = headTurnOf(pose)
  return { turned, position: headCentre(helmetPivot(pose), turned) }
}
const scaled = (v, style) => v.clone().multiply(new V(0.87, 0.81 + (style.jaw - 1) * 0.2, 0.81))

// The bare arm and the mask at `t`, over the pose he has without it. `poseAt`
// gives that pose at any other time: where he let go of it does not depend on
// the frame that asks.
export function takeMaskOff(pose, plan, t, poseAt) {
  if (!plan || t < plan.reach) return pose
  const style = profile(plan.catcher)
  if (t < plan.down) reachFor(pose, plan, t, style)
  if (t < plan.grab) return pose
  if (t < plan.toss) {
    pose.mask = inHand(pose, plan, t, style)
    return pose
  }
  pose.mask = maskThrown(plan, t, poseAt)
  return pose
}

function reachFor(pose, plan, t, style) {
  const bare = 1 - pose.gloveArm
  const side = bare ? 1 : -1
  const arm = pose.arms[bare]
  const weight = ease(t, plan.reach, plan.grab) * (1 - ease(t, plan.toss, plan.down))
  const worn = wornAt(pose)
  const chin = scaled(CHIN, style).applyQuaternion(worn.turned).add(worn.position)
  const front = forward(pose.chest), out = across(pose.chest).multiplyScalar(side)
  // Up to the bars from below, then forward and up off his face, and out to
  // his own side to let it go.
  const pulled = chin.clone().addScaledVector(front, 0.13).add(new V(0, 0, 0.1))
  const thrown = arm.shoulder.clone().addScaledVector(out, 0.36 * style.stature)
    .addScaledVector(front, 0.26 * style.stature).add(new V(0, 0, 0.04))
  const u = clamp((t - plan.grab) / (plan.toss - plan.grab), 0, 1.25)
  const hand = u < 1
    ? chin.clone().multiplyScalar((1 - u) ** 2).addScaledVector(pulled, 2 * u * (1 - u)).addScaledVector(thrown, u * u)
    : thrown
  hand.lerpVectors(arm.hand, hand, weight)
  const reach = hand.clone().sub(arm.shoulder).clampLength(0, 0.66 * style.stature)
  arm.hand.copy(arm.shoulder).add(reach)
  const natural = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
  const pole = natural.normalize().lerp(out.clone().multiplyScalar(0.8).add(new V(0, 0, -0.7)), weight)
  arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, 0.343 * style.stature))
  arm.fist = 0
  arm.open = lerp(arm.open ?? 0.35, t < plan.grab ? 0.45 : 0.1, weight)
}

function inHand(pose, plan, t, style) {
  const worn = wornAt(pose)
  const chin = scaled(CHIN, style).applyQuaternion(worn.turned).add(worn.position)
  // The top strap comes off over his helmet: the mask tips forward as it goes.
  const u = ease(t, plan.grab, plan.toss)
  const turned = worn.turned.clone().multiply(new Quaternion().setFromAxisAngle(new V(0, 1, 0), -0.7 * u))
  const hand = pose.arms[1 - pose.gloveArm].hand
  // Keep the bars in his fingers: on his face the hand is a little in front of them.
  const held = hand.clone().lerp(chin, 1 - ease(t, plan.grab, plan.grab + 0.08))
  return { turned, position: held.sub(scaled(CHIN, style).applyQuaternion(turned)) }
}

// Thrown to his side, it comes down, hops once and lies there on its back.
export function maskThrown(plan, t, poseAt) {
  plan.throw ??= letGo(plan, poseAt)
  const { from, v, turned, axis, spin, land, rest, style } = plan.throw
  const s = t - plan.toss
  const middle = from.clone()
  let u = clamp(s / rest, 0, 1)
  if (s < land) middle.addScaledVector(v, s).add(new V(0, 0, -0.5 * G * s * s))
  else {
    middle.addScaledVector(v, land).setZ(LIES)
    // The hop, then a short slide.
    const hop = rest - land
    const w = clamp((s - land) / hop, 0, 1)
    middle.addScaledVector(new V(v.x, v.y, 0), 0.4 * hop * (w - w * w / 2))
    middle.z += 0.5 * G * hop * hop / 2 * w * (1 - w)
  }
  u = 1 - (1 - u) ** 1.5
  const now = turned.clone().slerp(FLAT.clone().premultiply(new Quaternion().setFromAxisAngle(new V(0, 0, 1), spin)), u)
    .premultiply(new Quaternion().setFromAxisAngle(axis, 2 * Math.PI * u))
  return { turned: now, position: middle.sub(scaled(MIDDLE, style).applyQuaternion(now)) }
}
function letGo(plan, poseAt) {
  const style = profile(plan.catcher)
  const dt = 0.03
  const at = (t) => {
    const pose = poseAt(t)
    reachFor(pose, plan, t, style)
    const { turned, position } = inHand(pose, plan, t, style)
    return { turned, middle: scaled(MIDDLE, style).applyQuaternion(turned).add(position) }
  }
  const [before, now] = [at(plan.toss - dt), at(plan.toss)]
  // It keeps the speed of his hand, never more than an easy toss.
  const v = now.middle.clone().sub(before.middle).divideScalar(dt).clampLength(0, 4)
  v.z = clamp(v.z, 0, 1.2)
  const land = (v.z + Math.sqrt(v.z * v.z + 2 * G * Math.max(0, now.middle.z - LIES))) / G
  const flat = new V(v.x, v.y, 0)
  return {
    style, from: now.middle, v, turned: now.turned, land, rest: land + 0.32,
    axis: flat.lengthSq() > 0.01 ? new V(-v.y, v.x, 0).normalize() : new V(0, 1, 0),
    spin: Math.atan2(v.y, v.x),
  }
}
