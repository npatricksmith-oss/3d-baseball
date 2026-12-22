import { canGather, gatherBall } from './exchange.js'
import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { shoulderCap, solveArm } from './arms.js'
import { across, angle, ease, fitToBase, forward, joint, lerp, point, turn } from './motion.js'
import { stealSlide } from './field-slide.js'
import { solveLeg } from './legs.js'
import { fittedBody, profile, sleeveScale } from './profiles.js'
import { poseAt } from './tracks.js'
import { playerPose } from './defense.js'

// A held sample can jump to the fielder's centre in one tick. Use the
// recorded flight up to the catch and again from the instant of release.
// In between, the same pose drives both the player and the ball.
export function fieldingAt(play, events, t, contact, base = 27.432) {
  const gather = 0.12
  const event = events.find((e) => !e.reachOnly && t >= e.at - gather && t < (e.throwAt ?? Infinity))
  if (!event) return null
  const { actor, at, throwAt, tags } = event
  const pose = playerPose(play, actor, t, contact, events, base)
  // The normal pickup pose leaves the pocket a little above the dirt.
  // Meet the incoming ball exactly, then lift it with the moving glove.
  const catchWeight = 1 - ease(Math.abs(t - at), 0, gather)
  if (catchWeight) {
    const point = poseAt(actor.track, t).position.sub(poseAt(actor.track, at).position).add(event.point)
    reach(pose, actor, point, catchWeight)
  }
  if (t < at) return { actor, pose }

  sweep(play, event, t, pose, base)
  const glove = pose.arms[pose.gloveArm].hand
  if (throwAt == null) return { actor, pose, ball: glove }
  if (canGather(event)) return { actor, pose, ball: gatherBall(pose, event, t) }

  // Gather after the last tag. On a quick throw leave enough time for
  // the bare hand to wind up and meet the recorded release point.
  const start = tags.at(-1)?.at ?? at
  const transfer = start + Math.min(0.25, (throwAt - start) * 0.35)
  const span = Math.min(0.1, transfer - start)
  const weight = 1 - ease(Math.abs(t - transfer), 0, span)
  const arm = pose.arms[1 - pose.gloveArm]
  if (weight) {
    const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
    arm.hand.lerp(glove, weight)
    arm.elbow = joint(arm.shoulder, arm.hand, pole, 0.343 * profile(actor).stature)
  }
  return { actor, pose, ball: t < transfer ? glove : arm.hand }
}

// TagContact supplies the time and runner, but no glove track. Sweep from
// the recorded catch or carry to the near side of the runner. Work relative
// to the holder so a fielder chasing a runner keeps moving during the tag.
function sweep(play, event, t, pose, base) {
  for (const [i, tag] of event.tags.entries()) {
    const previous = event.tags[i - 1]
    const next = event.tags[i + 1]
    const start = Math.max(previous ? (previous.at + tag.at) / 2 : event.at, tag.at - 0.28)
    const end = next ? (next.at + tag.at) / 2 : event.throwAt ?? Infinity
    // Lift the glove again before the diving runner pushes himself up.
    const diving = play.dive?.runner === tag.runner
    const runner = play.actors.find((a) => a.id === tag.runner)
    const slide = end === Infinity && stealSlide(play, runner)
    const hold = !slide && !diving && end === Infinity && tag.at >= play.ball.at(-1)[0]
    const weight = ease(t, start, tag.at) *
      (hold ? 1 : 1 - ease(t, tag.at, Math.min(end, tag.at + 0.29)))
    if (!weight) continue
    const { actor } = event
    const plant = poseAt(actor.track, tag.at).position
    const offset = poseAt(runner.track, tag.at).position.sub(plant)
    const point = poseAt(actor.track, t).position
    let laid
    if (slide) {
      // Meet the top of the leading shin, not the centre of the bag.
      // Aim at the tag-time limb so the web intercepts a moving slide.
      const leg = playerPose(play, runner, tag.at, event.at, [event], base).legs[1]
      fitToBase(leg, base)
      const along = leg.knee.clone().sub(leg.ankle).normalize()
      const transverse = along.clone().cross(new V(0, 0, 1)).normalize()
      const normal = transverse.clone().cross(along)
      laid = { arm: new Matrix4().makeBasis(transverse, along, normal) }
      point.copy(leg.ankle).lerp(leg.knee, 0.46)
      // The closed mitt meets a thicker surface over a trouser cuff
      // than over a high sock. Approach along the moving shin normal.
      const { build, socks } = profile(runner)
      const depth = (socks ? 0.166 : 0.187) + 0.055 * (build - 1)
      point.addScaledVector(normal, depth + 0.23 * Math.tanh(22 * Math.abs(tag.at - t)))
      offset.copy(point).sub(plant).setZ(0)
    } else if (diving) {
      laid = diveTag(play, runner, tag.at, event, base, pose.gloveArm)
      const { target, heading } = laid
      offset.copy(target).sub(plant).setZ(0)
      // Approach from above, outside the arm, and toward the bag to clear the moving sleeve.
      // Cap the arc at 27 cm, finishing smoothly down into the tag.
      const lift = 0.27 * Math.tanh(10 * Math.max(0, tag.at - t) / 0.27)
      point
        .add(offset)
        .addScaledVector(forward(heading), 0.7 * lift)
        .addScaledVector(across(heading), 0.9 * lift)
        .setZ(target.z + lift)
    } else {
      offset.setLength(Math.max(0, offset.length() - 0.17))
      point.add(offset).setZ(event.terminal ? 0.52 : 0.9)
    }
    reach(pose, actor, point, weight, { plant, offset })
    if (laid) layMitt(pose, actor, laid.arm, weight)
    pose.glove.close = Math.max(pose.glove.close, weight)
    return
  }
}

// The tag is laid on the jersey sleeve of the runner's reaching arm, and
// everything about it is measured from that arm: across it away from his
// body, down it toward the elbow, and straight up off it. Measured from
// the ground instead, the same aim lands deeper or shallower as the arm
// tilts, and it tilts more on a runner tagged before his hand is down.
//
// Where the pocket goes, from his elbow, in metres. A mitt on the right
// hand is the mirror of one on the left and lies the other way along the
// arm, so it is aimed further up. Both come down on the sleeve clear of
// an elbow guard, which only some runners wear.
const TAG_ACROSS = 0.04
const TAG_ALONG = [-0.08, -0.18]
// How far off the arm the pocket stops with the leather just on the
// sleeve. The reference sleeve was fitted at 0.92 on a standard arm. The
// `stature` term is a small correction measured across the eight builds.
// rig.test.js holds these to the millisecond on every build.
const TAG_OFF = [0.1992, 0.1853]
const TAG_OFF_SLEEVE = 0.086
const TAG_OFF_STATURE = -0.015
// The mitt's fingers lie across the arm, turned this far back toward
// the shoulder, in radians. Its web faces straight down onto the sleeve.
const TAG_FINGERS = 0.35

function diveTag(play, runner, at, event, base, gloveArm) {
  const dive = playerPose(play, runner, at, event.at, [event], base)
  const arm = dive.arms[1]
  const { stature, build } = profile(runner)
  const sleeve = sleeveScale(build, fittedBody(runner)) / 0.92
  // The rig fits the wrist and moves the elbow away from the pose guide.
  const cap = shoulderCap(dive, arm)
  solveArm(arm, cap, 1, stature)
  const along = arm.elbow.clone().sub(cap).normalize()
  const across = along.clone().cross(new V(0, 0, 1)).normalize()
  const off = across.clone().cross(along)
  const target = arm.elbow
    .clone()
    .addScaledVector(across, TAG_ACROSS)
    .addScaledVector(along, TAG_ALONG[gloveArm])
    .addScaledVector(off, TAG_OFF[gloveArm] + TAG_OFF_SLEEVE * (sleeve - 1) + TAG_OFF_STATURE * (stature - 1))
  return { heading: dive.chest, target, arm: new Matrix4().makeBasis(across, along, off) }
}

// Lay the closed mitt on the runner's arm the same way on every tag,
// wherever the first baseman's shoulder happens to be: only his wrist
// turns to suit. Held at a set angle to his own forearm instead, the
// mitt met the arm with a different part of the leather on each play,
// early on some and not at all on others. `arm` holds the three
// directions of the runner's arm; `weight` runs 0 to 1 into the tag.
function layMitt(pose, actor, arm, weight) {
  const side = pose.gloveArm ? 1 : -1
  const reach = pose.arms[pose.gloveArm]
  const glove = pose.glove
  const { stature } = profile(actor)
  // Swing the elbow out as before. A right-hand mitt needs more turn.
  const swing = lerp(glove.turn ?? 0, pose.gloveArm ? 1.365 : 0.82, weight)
  // The frame the rig gives the forearm for a given turn of the wrist.
  const euler = ({ roll, hinge, deviation }) =>
    new Matrix4().makeRotationFromEuler(new Euler(-side * roll, -side * hinge, deviation, 'XYZ'))
  const forearm = (wrist) => {
    const trial = { ...reach, shoulder: reach.shoulder.clone(), hand: reach.hand.clone(), elbow: reach.elbow.clone() }
    solveArm(trial, shoulderCap(pose, reach), side, stature, { ...wrist, turn: swing })
    return trial.palm.multiply(euler(wrist).transpose())
  }
  const fingers = new V(Math.cos(TAG_FINGERS), -Math.sin(TAG_FINGERS), 0)
  const web = new V(0, 0, 1)
  const laid = arm.clone().multiply(new Matrix4().makeBasis(web, fingers.clone().cross(web), fingers))
  // glove.frame is the palm with its axes renamed (arms.js).
  const palm = laid.multiply(new Matrix4().makeBasis(new V(0, 0, side), new V(0, -side, 0), new V(1, 0, 0)).transpose())
  let wrist = { roll: glove.roll, hinge: glove.hinge, deviation: glove.deviation ?? 0 }
  const from = new Quaternion().setFromRotationMatrix(forearm(wrist).multiply(euler(wrist)))
  const held = new Matrix4().makeRotationFromQuaternion(
    from.slerp(new Quaternion().setFromRotationMatrix(palm), weight),
  )
  // The hand's offset from the wrist moves the forearm a little as the
  // wrist turns, so settle the two together.
  for (let i = 0; i < 4; i++) {
    const e = new Euler().setFromRotationMatrix(forearm(wrist).transpose().multiply(held), 'XYZ')
    wrist = { roll: -side * e.x, hinge: -side * e.y, deviation: e.z }
  }
  Object.assign(glove, wrist, { turn: swing })
}

// The glove model places the pocket at the hand. Lean with the reach,
// then solve the elbow again with the same arm length as the catch.
function reach(pose, actor, point, weight, tag) {
  const arm = pose.arms[pose.gloveArm]
  const { stature } = profile(actor)
  const length = 0.343 * stature
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  // At full reach use the exact same point throughout a held tag.
  if (weight === 1) arm.hand.copy(point)
  else arm.hand.lerp(point, weight)
  // Start shifting weight with the sweep instead of waiting until the
  // arm is straight. The glove and shoulder approach their targets together.
  const lean = (tag ? point : arm.hand).clone().sub(arm.shoulder)
  lean.setLength(Math.max(0, lean.length() - 2 * length) * weight)
  if (tag) tagStance(pose, tag, weight, lean, stature)
  pose.neck.add(lean)
  arm.shoulder.add(lean)
  const other = pose.arms[1 - pose.gloveArm]
  other.shoulder.add(lean)
  other.hand.add(lean)
  other.elbow.add(lean)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, length)
}

// Bend from the waist, keeping the spine the same length. Carry the
// remaining reach through both hips and refit the knees over the prints.
function tagStance(pose, { plant, offset }, weight, lean, stature) {
  const stride = ease(offset.length() / stature, 1, 1.45)
  if (!stride && !lean.lengthSq()) return
  const spine = pose.neck.clone().sub(pose.pelvis)
  const bend = lean.clone().clampLength(0, 0.32 * stature)
  const tilted = spine.clone().add(bend).setLength(spine.length())
  const shift = spine.add(lean).sub(tilted)
  pose.pelvis.add(shift)

  // Step under a long tag. Fix the landing relative to the tag instant,
  // even if the receiver is still running. Land just before contact.
  if (stride) {
    const leg = pose.legs[pose.gloveArm]
    const heading = angle(offset)
    const side = pose.gloveArm ? 1 : -1
    const landing = point(plant, heading, side * 0.22, offset.length() - 0.6, 0.092)
    const step = ease(weight, 0, 0.94)
    leg.print.lerp(landing, stride * step)
    leg.print.z += 0.12 * stride * Math.sin(Math.PI * step)
    leg.toe = turn(leg.toe, heading, stride * step)
    leg.pitch *= 1 - stride * step
  }
  for (const leg of pose.legs) {
    leg.hip.add(shift)
    solveLeg(leg)
  }
}
