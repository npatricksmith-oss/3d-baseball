import { legTarget, soleHeight } from './legs.js'
import { Vector3 as V } from 'three'
import { ease, forward, across, joint, lerp, path, point, turn } from './motion.js'
import { poseAt } from './tracks.js'

const home = -Math.PI / 2

// Author in pitcher space (throwing side, toward home, up). Zero is the
// absolute release knot. The last step merges back into the actor track.
export function delivery(play, actor, t, style, pose, weight, available) {
  const origin = poseAt(actor.track, 0).position
  const release = new V(...play.ball[0][1])
  const hand = actor.throwingSide ?? (Math.sign(-release.x) || 1)
  const at = (x, y, z) => point(origin, home, hand * x, y, z)
  const stretch = play.actors.some((a) => !a.fielding && a.id !== play.batter)
  const rocker = style.delivery === 'rocker' && !stretch
  // Separate the rocker step from the turn on the rubber. With a
  // runner on, wait in a side-on set and skip the step entirely.
  const set = ease(t, rocker ? -1.87 : -2.28, rocker ? -0.91 : -1.66)
  const step = rocker ? ease(t, -2.06, -1.65) : 0
  const pivot = rocker ? ease(t, -1.74, -1.34) : 1
  const balance = ease(t, stretch ? -0.89 : rocker ? -1.36 : -1.57, stretch ? -0.46 : -0.74)
  const rock = step * (1 - balance)
  const stride = ease(t, stretch ? -0.49 : -0.69, -0.135)
  const drive = ease(t, stretch ? -0.49 : -0.71, -0.015)
  const brace = ease(t, -0.17, 0.046)
  const finish = ease(t, 0, 0.29)
  const over = 0.096 * brace * (1 - finish)
  const recover = ease(t, 0.431, 0.941)
  const lift = balance * (1 - stride)
  const coil =
    (rocker ? 0.08 + 0.88 * pivot : stretch ? 1.26 : 1.04) +
    (stretch ? 0.24 : rocker ? 0.82 : 0.57) * balance
  const hips = home + hand * (coil * (1 - ease(t, stretch ? -0.39 : -0.47, -0.06)) - 0.42 * drive)
  const chest = home + hand * (coil * (1 - ease(t, -0.27, -0.006)) - 0.39 * brace - 0.67 * finish)
  const sink = Math.sin(Math.PI * stride)
  const pelvis = at(
    0.035 + 0.101 * lift - 0.08 * rock,
    (stretch ? 0.19 : 0.07) * (1 - balance) -
      0.12 * rock +
      0.91 * drive +
      over +
      0.23 * finish -
      0.68 * recover,
    0.935 * style.stature + 0.056 * lift - 0.109 * drive - 0.071 * sink + 0.071 * recover,
  )
  // The hips get down the mound first. Save the chest tilt for the
  // front-foot plant and let the head stay over the stride line.
  const neck = point(
    pelvis,
    home,
    hand * (0.065 * lift + 0.16 * brace - 0.24 * finish + 0.05 * recover),
    0.054 - 0.057 * lift + 0.124 * drive + 0.239 * brace - over + 0.094 * finish - 0.4 * recover,
    0.52 * style.stature - 0.092 * brace - 0.272 * finish + 0.34 * recover,
  )
  const split = stretch ? -0.39 : rocker ? -0.54 : -0.49
  const breakHands = ease(t, split - 0.23, split)
  // Bring both hands around with the turn into the set. Holding them
  // directly toward home here would pull the back arm through the ribs.
  const gathered = home + hand * 0.61 * coil
  const gather = point(
    neck,
    gathered,
    -0.046 * hand,
    0.326 - 0.028 * lift,
    (rocker ? -0.52 : -0.386) +
      (rocker ? 0.51 : stretch ? 0.019 : 0.224) * set +
      (stretch ? 0.217 : 0.156) * balance -
      (rocker ? 0.251 : 0.175) * breakHands,
  )
  pose.pelvis.lerp(pelvis, weight)
  pose.neck.lerp(neck, weight)
  pose.chest = lerp(pose.chest, chest, weight)
  pose.hips = lerp(pose.hips, hips, weight)
  pose.head = lerp(
    pose.head,
    home + hand * (0.088 * lift - 0.12 * finish + (stretch ? 0.31 * (1 - set) : 0)),
    weight,
  )
  pose.look = lerp(pose.look, -0.051 - 0.062 * rock - 0.09 * finish + 0.087 * recover, weight)
  // Lead the stride with the glove elbow, then turn the web down and
  // carry the pocket under the throwing arm, outside the front knee.
  const extend = ease(t, split, -0.238)
  const turnOver = rocker ? 1 - ease(t, -2.02, -1.32) : 0
  pose.glove.angle = turn(
    pose.glove.angle,
    home +
      hand *
        (2.65 -
          1.65 * extend -
          1.16 * turnOver -
          0.98 * ease(t, 0.04, 0.24) +
          0.74 * ease(t, 0.32, 0.63)),
    weight,
  )
  pose.glove.roll = lerp(
    pose.glove.roll,
    0.14 - 1.68 * extend + 0.42 * brace - 0.25 * finish,
    weight,
  )
  pose.glove.hinge = lerp(
    pose.glove.hinge,
    0.29 + 0.19 * extend + 0.24 * brace - 0.427 * finish,
    weight,
  )
  pose.glove.deviation = lerp(pose.glove.deviation, -0.197 + 0.262 * extend, weight)
  pose.glove.close = lerp(pose.glove.close, 0.74 - 0.52 * lift, weight)

  for (const [i, side] of [-1, 1].entries()) {
    const back = side === hand
    const leg = pose.legs[i]
    const sweep = ease(t, 0.009, 0.51)
    // The trail foot comes down ahead of the rubber before the lead
    // foot leaves the dirt. Finish with a short back step to the track.
    const landing = back ? ease(t, 0.314, 0.536) : ease(t, 0.54, 0.841)
    const reset = back ? ease(t, 0.845, 1.04) : landing
    const kick = ease(t, -0.022, 0.294) * (1 - landing)
    const heel = back
      ? (0.98 * ease(t, -0.34, -0.02) + 0.34 * kick) * (1 - landing)
      : 0.57 * lift + 0.23 * sink
    // As the driving heel rises, support rolls from the front studs
    // onto the bevel and finally to the tip of the shoe.
    const sole = soleHeight(heel)
    const push = ease(t, stretch ? -0.36 : -0.398, -0.122)
    const ankle = back
      ? at(
          0.147 + 0.29 * sweep - 0.22 * landing,
          0.143 * push + 0.179 * brace + over + 0.36 * sweep - 0.253 * landing,
          sole + (stretch ? 0.714 : rocker ? 0.925 : 0.841) * kick,
        )
      : at(
          -0.15 + (stretch ? 0.326 : rocker ? 0.415 : 0.378) * lift - 0.126 * rock - 0.078 * sink,
          (stretch ? 0.425 : 0.08) * (1 - balance) -
            0.207 * rock +
            (stretch ? 0.256 : rocker ? 0.372 : 0.308) * lift +
            (stretch ? 1.365 : 1.419) * stride,
          sole +
            (stretch ? 0.263 : rocker ? 0.567 : 0.465) * lift ** 1.48 +
            0.079 * Math.sin(Math.PI * step) * (1 - balance),
        )
    const footWeight = (1 - reset) * available
    leg.ankle.lerp(ankle, footWeight)
    leg.ankle.z += (back ? 0.077 : 0.162) * Math.sin(reset * Math.PI) * available
    leg.toe = turn(
      leg.toe,
      home +
        hand *
          (back
            ? 0.23 + 1.26 * pivot - 1.29 * ease(t, stretch ? -0.44 : -0.51, -0.027)
            : 1.237 * lift - 0.092 + 0.54 * sink),
      footWeight,
    )
    leg.heel = lerp(leg.heel, heel, footWeight)
    leg.hip
      .copy(pose.pelvis)
      .addScaledVector(across(pose.hips), side * (0.109 - 0.004 * weight) * style.build)
    const stepSpan = leg.ankle.clone().sub(leg.hip)
    const span = Math.sqrt(Math.max(0, (1.006 * style.stature) ** 2 - stepSpan.z ** 2))
    if (stepSpan.setZ(0).length() > span)
      leg.ankle.copy(stepSpan.setLength(span).add(leg.hip).setZ(leg.ankle.z))
    // Turn the knee with the foot, even when the heel rises above the hip.
    pose.legs[i] = legTarget(
      leg.hip,
      leg.ankle,
      leg.toe,
      leg.heel,
      pose.hips,
      (0.444 + 0.009 * weight) * style.stature,
      side * 0.04,
    )

    const arm = pose.arms[i]
    const joined = gather.clone().addScaledVector(forward(pose.glove.angle), back ? 0.021 : -0.021)
    const wrist = back
      ? path(t, [
          [split, joined],
          [stretch ? -0.278 : -0.323, at(0.353, 0.141, stretch ? 1.103 : 0.921)],
          [-0.212, at(0.524, 0.345, 1.263)],
          [-0.139, at(0.556, 0.644, rocker ? 1.736 : 1.642)],
          [-0.078, at(0.63, 0.887, rocker ? 1.864 : 1.777)],
          [-0.034, at(0.755, 1.162, 1.913)],
          [-0.012, release.clone().add(new V(-hand * 0.047, 0.307, 0.091))],
          // Guide the fingers along the departing pitch for the instant
          // they peel off. A tangent aimed at the later follow-through
          // pulls them down through the ball before it clears the hand.
          [0, release, new V(...(play.ball[0][2] ?? [0, -1, 0])).setLength(16)],
          [0.017, at(0.567, 1.973, 1.685)],
          [0.078, at(0.067, 1.984, 1.052)],
          [0.189, at(-0.373, 1.762, 0.644)],
          [0.328, at(-0.376, 1.603, 0.584)],
          [0.482, at(-0.052, 1.65, 0.617)],
          [0.72, at(0.38, 1.03, 0.93)],
        ])
      : path(t, [
          [split, joined],
          [-0.244, at(-0.193, 1.384, 1.21)],
          [-0.152, at(-0.254, 1.617, 1.236)],
          [0, at(-0.19, 1.535, 1.021)],
          [0.125, at(-0.281, 1.351, 0.915)],
          [0.27, at(-0.428, 1.255, rocker ? 0.828 : 0.763)],
          [0.49, at(-0.441, 1.462, 0.826)],
          [0.72, at(-0.36, 1.09, 1.01)],
        ])
    const shoulder = neck.clone().addScaledVector(across(chest), side * 0.2 * style.build)
    shoulder.z += (back ? 1 : -1) * (0.124 * brace - 0.141 * finish)
    // The shoulder blade follows the reaching arm at full extension.
    // This never modifies the release anchor, even on a low arm slot.
    const reach = wrist.clone().sub(shoulder)
    shoulder.addScaledVector(reach.clone().normalize(), 0.082 * ease(reach.length(), 0.664, 0.804))
    const fieldBend = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
    arm.shoulder.lerp(shoulder, weight)
    arm.hand.lerp(wrist, weight)
    if (back) {
      // Keep the index and middle finger on the seams through the release
      // knot. Turn the palm toward home, then let it roll over and down.
      arm.open = lerp(arm.open, ease(t, 0, 0.042), weight)
      arm.ballGrip = 1 - ease(t, 0, 0.041)
      arm.thumbLift = 0.24 * ease(t, -0.022, -0.002) * (1 - ease(t, 0.004, 0.056))
      arm.roll =
        (1.08 * ease(t, -0.14, -0.004) + 0.41 * ease(t, 0, 0.057)) * (1 - ease(t, 0.066, 0.299))
      arm.hinge = 0.51 * arm.ballGrip - 0.32 * ease(t, 0, 0.061) * (1 - ease(t, 0.065, 0.273))
      if (t < 0 && play.ball[0][0] === 0) pose.heldBall = arm.hand
    }
    const cocked = back ? ease(t, split, -0.205) * (1 - ease(t, -0.012, 0.119)) : 0
    // Keep the elbow wide through hand separation. A downward pole
    // here would line up with the passing wrist and flip the forearm.
    const wide = back ? Math.sin(Math.PI * ease(t, split - 0.075, -0.219)) : 0
    const pole = point(
      new V(),
      home,
      side * (0.59 + 0.08 * cocked + 1.09 * wide),
      -0.29 + 1.76 * cocked,
      -1 + 0.98 * cocked + 0.33 * wide,
    )
    pole.lerp(
      across(chest)
        .multiplyScalar(side * 0.73)
        .addScaledVector(forward(chest), 0.13)
        .setZ(-1),
      1 - ease(t, split - 0.084, split + 0.112),
    )
    // The glove passes near the shoulder in recovery. Keep the bend
    // normal to the arm here so the forearm does not shorten as it folds.
    const axis = arm.hand.clone().sub(arm.shoulder).normalize()
    if (!back) {
      pole.lerp(point(new V(), home, side * 1.1, -0.32, 0.64), ease(t, split - 0.016, -0.224))
      pole.lerp(point(new V(), home, side * 0.82, -1.09, -0.386), ease(t, -0.21, 0.146))
      pole.lerp(point(new V(), home, side * 0.9, -1.09, -0.95), ease(t, 0.332, 0.643))
    }
    pole.lerp(fieldBend, 1 - weight)
    pole.addScaledVector(axis, -pole.dot(axis)).normalize()
    arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, (0.343 + 0.007 * weight) * style.stature))
  }
  return pose
}
