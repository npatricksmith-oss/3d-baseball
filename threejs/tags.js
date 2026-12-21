import { shoulderCap, solveArm } from './arms.js'
import { across, angle, ease, forward, joint, lerp, point, turn } from './motion.js'
import { solveLeg } from './legs.js'
import { profile } from './profiles.js'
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
    const hold = !diving && end === Infinity && tag.at >= play.ball.at(-1)[0]
    const weight = ease(t, start, tag.at) *
      (hold ? 1 : 1 - ease(t, tag.at, Math.min(end, tag.at + 0.29)))
    if (!weight) continue
    const runner = play.actors.find((a) => a.id === tag.runner)
    const { actor } = event
    const plant = poseAt(actor.track, tag.at).position
    const offset = poseAt(runner.track, tag.at).position.sub(plant)
    const point = poseAt(actor.track, t).position
    if (diving) {
      const { target, heading } = diveTag(play, runner, tag.at, event, base)
      offset.copy(target).sub(plant).setZ(0)
      // Approach from above, outside the arm, and toward the bag to clear the moving sleeve.
      // Cap the arc at 27 cm, finishing smoothly down into the tag.
      const lift = 0.27 * Math.tanh(10 * Math.max(0, tag.at - t) / 0.27)
      point
        .add(offset)
        .addScaledVector(forward(heading), 0.7 * lift)
        .addScaledVector(across(heading), 0.9 * lift)
        .setZ(target.z + lift)
      // Roll the closed web inward. A right-hand mitt needs more turn.
      pose.glove.roll = lerp(pose.glove.roll, pose.gloveArm ? 1.085 : 0.93, weight)
      pose.glove.hinge = lerp(pose.glove.hinge, 0.735, weight)
      pose.glove.turn = lerp(pose.glove.turn ?? 0, pose.gloveArm ? 1.365 : 0.82, weight)
    } else {
      offset.setLength(Math.max(0, offset.length() - 0.17))
      point.add(offset).setZ(event.terminal ? 0.52 : 0.9)
    }
    reach(pose, actor, point, weight, { plant, offset })
    pose.glove.close = Math.max(pose.glove.close, weight)
    return
  }
}

// Aim the closed leather at the outside of the elbow. The rig fits
// the wrist and moves the elbow away from the original pose guide.
// Leave room for the mitt between the pocket and the arm, measured
// along the dive so the same grip works on either side of the diamond.
function diveTag(play, runner, at, event, base) {
  const dive = playerPose(play, runner, at, event.at, [event], base)
  const arm = dive.arms[1]
  const { stature } = profile(runner)
  solveArm(arm, shoulderCap(dive, arm), 1, stature)
  const heading = dive.chest
  return { heading, target: point(arm.elbow, heading, 0.06, 0.047, 0.13 * stature) }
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
