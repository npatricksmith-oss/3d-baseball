import { canGather, gatherBall, gathersToss, gatherToss, takesItHimself } from './exchange.js'
import { Matrix4, Vector3 as V } from 'three'
import { shoulderCap, solveArm } from './arms.js'
import { asDrawn } from './bat-hold.js'
import { bodyTag, tagGlove } from './body-tag.js'
import { ballInHand, bareHanded } from './bare-hand.js'
import { carryHigh } from './chase.js'
import { across, angle, clamp, ease, fitToBase, forward, joint, lerp, point, turn } from './motion.js'
import { divesBack, stealSlide } from './field-slide.js'
import { prepareOpening, trackTransfer } from './glove-transfer.js'
import { solveLeg, withinReach } from './legs.js'
import { offTheWall } from './wall-room.js'
import { keepsInGlove, wallPlan } from './wall-play.js'
import { fittedBody, profile, sleeveScale } from './profiles.js'
import { poseAt } from './tracks.js'
import { playerPose } from './defense.js'
import { wristFor } from './wrist.js'

const gather = 0.12

// A held sample can jump to the fielder's centre in one tick. Use the
// recorded flight up to the catch and again from the instant of release.
// In between, the same pose drives both the player and the ball.
export function fieldingAt(play, events, t, contact, base = 27.432, park) {
  const event = events.find((e) => !e.reachOnly && t >= e.at - gather && t < (e.throwAt ?? Infinity))
  if (!event) return null
  const held = hold(play, events, event, t, contact, base, park)
  if (held.ball && event.throwAt != null) {
    trackTransfer(held.pose.glove, event, t, (at) => hold(play, events, event, at, contact, base, park).pose)
  }
  return held
}

// Spend a short slice of a running frame on the next handoff. Use the
// same ground-relative recording as momentAt when the pitcher fields it.
export function prepareTransfers(play, events, t, contact, park, mound) {
  for (const [i, e] of events.entries()) {
    if (e.throwAt == null || t >= e.throwAt || e.reachOnly || bareHanded(e)) continue
    const level = mound && e.actor === mound.actor
    const sequence = level ? mound.events : events
    const event = sequence[i]
    if (!event || event.actor !== e.actor || event.throwAt == null) continue
    if (prepareOpening(event, (at) =>
      hold(level ? mound.play : play, sequence, event, at, contact, park.base, park).pose)) break
  }
}

function hold(play, events, event, t, contact, base, park) {
  const { actor, at, throwAt, tags } = event
  const pose = playerPose(play, actor, t, contact, events, base)
  if (bareHanded(event)) return t < at ? { actor, pose } : { actor, pose, inMitt: false, ball: ballInHand(pose, event, t) }
  // The normal pickup pose leaves the pocket a little above the dirt.
  // Meet the incoming ball exactly, then lift it with the moving glove.
  const catchWeight = pose.received || pose.prone ? 0 : 1 - ease(Math.abs(t - at), 0, gather)
  if (catchWeight) {
    const point = poseAt(actor.track, t).position.sub(poseAt(actor.track, at).position).add(event.point)
    reach(pose, actor, point, catchWeight)
  }
  offTheWall(pose, actor, t, park, events, play, contact)
  if (t < at) return { actor, pose }

  sweep(play, event, t, pose, base, contact, events)
  const glove = pose.arms[pose.gloveArm].hand
  if (throwAt == null) return { actor, pose, inMitt: true, ball: glove }
  // With his free hand on a wall he leaves the ball in the glove for now.
  const taken = keepsInGlove(wallPlan(play, actor, park, events, contact), event)
  if (canGather(taken)) {
    const ball = gatherBall(pose, taken, t)
    if (!takesItHimself(taken)) carryHigh(pose, play, event, t, base)
    return { actor, pose, inMitt: t < pose.glove.exchangeAt, ball }
  }

  // Gather after the last tag. On a quick throw leave enough time for
  // the bare hand to wind up and meet the recorded release point.
  // After a dive the ball stays in the glove until he is up.
  const start = Math.max(tags.at(-1)?.at ?? taken.at, event.diving && event.riseAt ? Math.min(event.riseAt, throwAt - 0.5) : at)
  const transfer = start + Math.min(0.25, (throwAt - start) * 0.35)
  // A value of one tells the leather when the bare hand takes the ball.
  pose.glove.exchangeAt = transfer
  pose.glove.exchange = (t - start) / Math.max(1e-6, transfer - start)
  if (gathersToss(taken)) gatherToss(pose, taken, t)
  const span = Math.min(0.1, transfer - start)
  const weight = 1 - ease(Math.abs(t - transfer), 0, span)
  const arm = pose.arms[1 - pose.gloveArm]
  const turns = event.bag && !tags.length && !event.diving && !event.receive && (actor.id & 127) > 2
  if (turns) meetAtChest(pose, t, at, transfer, profile(actor).stature)
  if (weight) {
    const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
    // His elbow stays outside his shirt while the hand is in front of it.
    if (turns) pole.normalize().lerp(point(new V(), pose.chest, pose.gloveArm ? -0.85 : 0.85, -0.35, -0.4), weight)
    arm.hand.lerp(glove, weight)
    arm.elbow = joint(arm.shoulder, arm.hand, pole, 0.343 * profile(actor).stature)
  }
  carryHigh(pose, play, event, t, base)
  return { actor, pose, inMitt: t < transfer, ball: t < transfer ? glove : arm.hand }
}

// Turning at a base he brings the glove to the middle of his chest, a little to his throwing
// side, and takes the ball there. The throw opens his glove arm only after that. Otherwise the
// glove goes away across him, and the hand has to follow it through his chest.
const AT_CHEST = [0.07, 0.29, -0.13] // from his neck: to the throwing side, ahead and up, by stature
function meetAtChest(pose, t, at, transfer, stature) {
  const weight = ease(t, at, transfer - 0.015) * (1 - ease(t, transfer + 0.005, transfer + 0.14))
  if (!weight) return
  const side = pose.gloveArm ? -1 : 1
  const mitt = pose.arms[pose.gloveArm]
  const [aside, ahead, up] = AT_CHEST.map((x) => x * stature)
  const pole = mitt.elbow.clone().sub(mitt.shoulder.clone().lerp(mitt.hand, 0.5)).normalize()
  pole.lerp(point(new V(), pose.chest, -side * 0.8, -0.35, -0.6), weight)
  mitt.hand.lerp(point(pose.neck, pose.chest, side * aside, ahead, up), weight)
  mitt.elbow = joint(mitt.shoulder, mitt.hand, pole, 0.343 * stature)
}

// TagContact supplies the time and runner, but no glove track. Sweep from
// the recorded catch or carry to the near side of the runner. Work relative
// to the holder so a fielder chasing a runner keeps moving during the tag.
function sweep(play, event, t, pose, base, contact, events) {
  for (const [i, tag] of event.tags.entries()) {
    const laying = tagAim(play, event, i, t, pose, base, contact, events)
    if (!laying) continue
    const { actor } = event
    const { point, weight, plant, offset, out, laid } = laying
    const lunge = lungeAt(event, tag, play.actors.find((a) => a.id === tag.runner), t, contact, (at) => {
      const body = playerPose(play, actor, at, contact, events, base)
      const then = tagAim(play, event, i, at, body, base, contact, events)
      return then ? then.weight * short(body, actor, then.point) : 0
    })
    reach(pose, actor, point, weight, { plant, offset, step: weight * out, lunge: lunge * ease(weight, 0, 1) })
    layMitt(pose, actor, laid.arm, weight, laid.fingers)
    pose.glove.close = Math.max(pose.glove.close, weight)
    if (pose.twoHands) bothHands(pose, actor, weight * pose.twoHands)
    return
  }
}

// He tags with the bare hand at the back of the glove.
function bothHands(pose, actor, weight) {
  const arm = pose.arms[1 - pose.gloveArm]
  const length = 0.343 * profile(actor).stature
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  const at = pose.arms[pose.gloveArm].hand.clone()
    .add(point(new V(), pose.chest, pose.gloveArm ? -0.12 : 0.12, -0.1, 0.05)).sub(arm.shoulder).clampLength(0, 1.97 * length)
  arm.hand.lerp(at.add(arm.shoulder), weight)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, length)
}

// How far the glove is out of his arm's reach.
const short = (pose, actor, point) =>
  Math.max(0, point.distanceTo(pose.arms[pose.gloveArm].shoulder) - 0.686 * profile(actor).stature)

// The runner goes past in an instant, and with him the need to lean out to him.
// A fielder leans out in time for the tag and comes back after it.
const LUNGE_S = 0.24
const LUNGE_HZ = 60
const lunges = new WeakMap()
function lungeAt({ actor: { track } }, tag, runner, t, contact, needAt) {
  let known = lunges.get(tag)
  // The viewer's finished copy of a play can share the tag, with other routes.
  if (known?.contact !== contact || known.track !== track || known.runner !== runner.track)
    lunges.set(tag, (known = { contact, track, runner: runner.track, at: new Map() }))
  let most = 0
  for (let k = Math.ceil((t - LUNGE_S) * LUNGE_HZ); k <= (t + LUNGE_S) * LUNGE_HZ; k++) {
    if (!known.at.has(k)) known.at.set(k, needAt(k / LUNGE_HZ))
    most = Math.max(most, known.at.get(k) * (1 - ease(Math.abs(t - k / LUNGE_HZ), 0, LUNGE_S)))
  }
  return most
}

// Where the glove goes for one tag, and how much of the way it is there.
function tagAim(play, event, i, t, pose, base, contact, events) {
  const tag = event.tags[i]
  const previous = event.tags[i - 1]
  const next = event.tags[i + 1]
  const start = Math.max(previous ? (previous.at + tag.at) / 2 : event.at, tag.at - 0.28)
  const end = next ? (next.at + tag.at) / 2 : event.throwAt ?? Infinity
  // Lift the glove again before the diving runner pushes himself up.
  const runner = play.actors.find((a) => a.id === tag.runner)
  const steal = end === Infinity && stealSlide(play, runner)
  // Head first and on the bag, he is tagged on the arm like a man diving back.
  const onArm = steal?.headFirst && tag.at > steal.end + 0.001
  const slide = !onArm && steal
  const diving = onArm ||
    divesBack(play).some((d) => d.runner === tag.runner && tag.at >= d.leave && tag.at <= d.up)
  const upright = !slide && !diving
  const plan = upright && bodyTag(tag, event, runner, end, (at) => ({
    body: asDrawn(playerPose(play, runner, at, contact, events, base)),
    fielder: playerPose(play, event.actor, at, contact, events, base),
  }))
  if (upright && !plan) return null
  const held = plan && tagGlove(plan, t, pose, poseAt(event.actor.track, t).position)
  const weight = ease(t, start, tag.at) *
    (held ? held.weight : 1 - ease(t, tag.at + 0.14 * (pose.kneels ?? 0), Math.min(end, tag.at + 0.29 + 0.25 * (pose.kneels ?? 0))))
  if (!weight) return null
  const { actor } = event
  const plant = poseAt(actor.track, tag.at).position
  const offset = poseAt(runner.track, tag.at).position.sub(plant)
  const point = poseAt(actor.track, t).position
  let laid
  if (slide) {
    laid = slideTag(play, runner, tag.at, event, base, slide)
    point.copy(laid.target).add(laid.approach(tag.at - t))
    offset.copy(laid.target).sub(plant).setZ(0)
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
    offset.copy(plan.offset).setZ(0)
    point.add(held.point)
    laid = { arm: held.arm, fingers: 0 }
  }
  return { point, weight, plant, offset, out: held?.out ?? 1, laid }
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
// `stature` term is a small correction measured across the eight builds, for each hand.
// rig.test.js holds these to the millisecond on every build. Measured again when the sleeve
// became wider and longer and the arm thicker (MOTION-REFERENCES.md, "Real proportions").
// And again when its hem came 1 cm nearer the arm ("The side outline"), and when the hem
// became 44 cm round with its hem 6 cm above the elbow ("Trunk, neck, hair, cap and
// sleeves"), and when the sleeve stopped turning over on an arm that points to the side ("One
// cloth over the shoulder"), and when its hem went up to 10 cm above the elbow ("Sleeve
// length"): each case of the test then has 7 mm to spare on each side.
const TAG_OFF = [0.1831, 0.1731]
const TAG_OFF_SLEEVE = 0.0715
const TAG_OFF_STATURE = [-0.0151, -0.0255]
// The mitt's fingers lie across the arm, turned this far back toward
// the shoulder, in radians. Its web faces straight down onto the sleeve.
const TAG_FINGERS = 0.35

function diveTag(play, runner, at, event, base, gloveArm) {
  const pose = playerPose(play, runner, at, event.at, [event], base)
  const dive = asDrawn(pose)
  // He reaches back with his right hand, or his left one if he is drawn turned over.
  const side = pose.mirror < 0 ? -1 : 1
  const arm = dive.arms[side < 0 ? 0 : 1]
  const { stature, build } = profile(runner)
  const sleeve = sleeveScale(build, fittedBody(runner)) / 0.92
  // The rig fits the wrist and moves the elbow away from the pose guide.
  const cap = shoulderCap(dive, arm)
  solveArm(arm, cap, side, stature)
  const along = arm.elbow.clone().sub(cap).normalize()
  const across = along.clone().cross(new V(0, 0, 1)).normalize()
  const off = across.clone().cross(along)
  const target = arm.elbow
    .clone()
    .addScaledVector(across, TAG_ACROSS)
    .addScaledVector(along, TAG_ALONG[gloveArm])
    .addScaledVector(off, TAG_OFF[gloveArm] + TAG_OFF_SLEEVE * (sleeve - 1) + TAG_OFF_STATURE[gloveArm] * (stature - 1))
  return { heading: dive.chest, target, arm: new Matrix4().makeBasis(across, along, off) }
}

// The tag on a man sliding into second or third (#655). The back of the
// glove is toward him and the fingers point down. Out short of the bag, he
// slides his shoe, or his hand if he comes head first, into a glove that is
// already down in front of it. If he is on the bag first, the glove comes
// down on his shin at its front edge.
// How far the pocket is from his ankle, his wrist and his shin when the
// leather just touches, measured on the drawn players of every build.
const TAG_SHOE = 0.215
const TAG_HAND = 0.145
const TAG_SHIN = 0.155
function slideTag(play, runner, at, event, base, slide) {
  const him = playerPose(play, runner, at, event.at, [event], base)
  const leg = him.legs[profile(runner).sliding.leg]
  fitToBase(leg, base)
  const down = new V(0, 0, -1)
  if (at <= slide.end + 0.001) {
    const back = forward(slide.heading).negate().addScaledVector(down, -0.25).normalize()
    const fingers = down.clone().addScaledVector(back, -down.dot(back)).normalize()
    const [part, gap] = slide.headFirst ? [him.arms[1].hand, TAG_HAND] : [leg.ankle, TAG_SHOE]
    const target = part.clone().addScaledVector(forward(slide.heading), gap)
    target.z = slide.headFirst ? 0.14 : 0.2
    return {
      target, fingers: 0,
      arm: new Matrix4().makeBasis(fingers, back.clone().cross(fingers), back),
      // Down first. If he slides on, let the mitt give with the tag and
      // lift it clear as his arm or leg passes underneath.
      approach: (left) => {
        if (left >= 0 || at >= slide.end) return new V(0, 0, 0.2 * ease(left, 0.03, 0.16))
        const give = Math.min(0.45, (slide.end - at) * slide.speed)
        const lift = ease(-left, 0, 0.1)
        return forward(slide.heading).multiplyScalar(give * ease(-left, 0, 0.13))
          .addScaledVector(across(slide.heading), 0.25 * lift).setZ(0.38 * lift)
      },
    }
  }
  const along = leg.knee.clone().sub(leg.ankle).normalize()
  // By a late tag he is getting up over the bag. Reach his shin from the
  // fielder's side then, not down through his lap.
  const risen = ease(at - slide.end, 0.3, 0.8)
  const holder = playerPose(play, event.actor, at, event.at, [event], base)
  const hint = holder.pelvis.clone().sub(leg.knee).setZ(0).normalize().multiplyScalar(risen)
  hint.z = 1 - risen
  const normal = hint.addScaledVector(along, -along.dot(hint)).normalize()
  const tilt = 0.7 * (1 - risen)
  const back = normal.clone().multiplyScalar(Math.cos(tilt)).addScaledVector(along, Math.sin(tilt))
  const fingers = along.clone().multiplyScalar(Math.cos(tilt)).addScaledVector(normal, -Math.sin(tilt))
  if (fingers.z > 0.5) fingers.negate()
  const target = leg.ankle.clone().lerp(leg.knee, 0.46)
    .addScaledVector(normal, TAG_SHIN)
  return {
    target, fingers: 0,
    arm: new Matrix4().makeBasis(fingers, back.clone().cross(fingers), back),
    approach: (left) => normal.clone().multiplyScalar(0.24 * Math.tanh(18 * Math.abs(left))),
  }
}

// Lay the closed mitt on the runner's arm the same way on every tag,
// wherever the first baseman's shoulder happens to be: only his wrist
// turns to suit. Held at a set angle to his own forearm instead, the
// mitt met the arm with a different part of the leather on each play,
// early on some and not at all on others. `arm` holds the three
// directions of the runner's arm; `weight` runs 0 to 1 into the tag.
function layMitt(pose, actor, arm, weight, turned = TAG_FINGERS) {
  const side = pose.gloveArm ? 1 : -1
  const reach = pose.arms[pose.gloveArm]
  const glove = pose.glove
  const { stature } = profile(actor)
  // Swing the elbow out as before. A right-hand mitt needs more turn.
  const swing = lerp(glove.turn ?? 0, pose.gloveArm ? 1.365 : 0.82, weight)
  const fingers = new V(Math.cos(turned), -Math.sin(turned), 0)
  const web = new V(0, 0, 1)
  const laid = arm.clone().multiply(new Matrix4().makeBasis(web, fingers.clone().cross(web), fingers))
  const wrist = wristFor(pose, reach, side, stature, laid, glove, swing, weight)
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
  lean.setLength(Math.max(Math.max(0, lean.length() - 2 * length) * weight, tag?.lunge ?? 0))
  if (tag) tagStance(pose, tag, lean, stature)
  pose.neck.add(lean)
  arm.shoulder.add(lean)
  // His hips go along once his back is as long as it gets, and drop out of
  // the way when he bends down onto them for a low ball.
  const spine = pose.neck.clone().sub(pose.pelvis)
  const shortest = actor.beside ? 0.474 * stature : 0
  const over = spine.length() - clamp(spine.length(), shortest, 0.57 * stature)
  if (!tag && over) {
    const shift = spine.setLength(over)
    pose.pelvis.add(shift)
    for (const leg of pose.legs) {
      leg.hip.add(shift)
      solveLeg(leg)
    }
  }
  const other = pose.arms[1 - pose.gloveArm]
  other.shoulder.add(lean)
  other.hand.add(lean)
  other.elbow.add(lean)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, length)
}

// Bend from the waist, keeping the spine the same length. Carry the
// remaining reach through both hips and refit the knees over the prints.
const LOWEST_HIPS = 0.42
function tagStance(pose, { plant, offset, step: out }, lean, stature) {
  const stride = ease(offset.length() / stature, 1, 1.45)
  if (!stride && !lean.lengthSq()) return
  // Sink into a long stride so the back leg does not have to stretch.
  const step = ease(out, 0, 0.94)
  lean.z -= 0.14 * stature * stride * step
  const spine = pose.neck.clone().sub(pose.pelvis)
  const shifted = (most) => {
    const tilted = spine.clone().add(lean.clone().clampLength(0, most * stature)).setLength(spine.length())
    return spine.clone().add(lean).sub(tilted)
  }
  let shift = shifted(0.32)
  // He bends down farther before his hips go to the ground.
  if (pose.pelvis.z + shift.z < LOWEST_HIPS * stature) {
    let [less, most] = [0.32, 1.1]
    for (let i = 0; i < 12; i++) {
      const half = (less + most) / 2
      if (pose.pelvis.z + shifted(half).z < LOWEST_HIPS * stature) less = half
      else most = half
    }
    shift = shifted(most)
  }
  pose.pelvis.add(shift)

  // Step under a long tag. Fix the landing relative to the tag instant,
  // even if the receiver is still running. Land just before contact.
  if (stride) {
    const leg = pose.legs[pose.gloveArm]
    const heading = angle(offset)
    const side = pose.gloveArm ? 1 : -1
    const landing = point(plant, heading, side * 0.22, offset.length() - 0.6, 0.092)
    leg.print.lerp(landing, stride * step)
    leg.print.z += 0.12 * stride * Math.sin(Math.PI * step)
    leg.toe = turn(leg.toe, heading, stride * step)
    leg.pitch *= 1 - stride * step
  }
  for (const leg of pose.legs) {
    leg.hip.add(shift)
    // One who tags on the run comes to his landing no sooner than his hips allow,
    // and his back foot comes off the ground when they have gone too far on.
    if (stride) withinReach(leg.hip, leg.print, leg.length, 1, 1)
    leg.under = stride > 0
    solveLeg(leg)
    // A shoe that comes back from a long step goes round his hip, not under it, where
    // even a leg bent all the way is too long.
    const near = stride ? 0.32 * stature - leg.hip.distanceTo(leg.ankle) : 0
    if (near > 0) {
      const beside = leg.hip.clone().sub(pose.pelvis).setZ(0).normalize()
      leg.print.addScaledVector(beside, 2 * near)
      solveLeg(leg)
    }
  }
}
