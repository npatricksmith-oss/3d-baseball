import { Vector3 as V } from 'three'
import { ease, forward, across, joint, lerp, path, point, turn } from './motion.js'
import { poseAt } from './tracks.js'

const home = -Math.PI / 2

// Author in pitcher space (throwing side, toward home, up). Zero is the
// absolute release knot. The last step merges back into the actor track.
export function delivery(play, actor, t, style, pose, weight) {
  const origin = poseAt(actor.track, 0).position
  const release = new V(...play.ball[0][1])
  const hand = actor.throwingSide ?? (Math.sign(-release.x) || 1)
  const at = (x, y, z) => point(origin, home, hand * x, y, z)
  const stretch = play.actors.some((a) => !a.fielding && a.id !== play.batter)
  const rocker = style.delivery === 'rocker' && !stretch
  const set = ease(t, -2.3, -1.68)
  const rock = rocker ? Math.sin(Math.PI * ease(t, -2.15, -1.15)) : 0
  const balance = ease(t, stretch ? -0.85 : -1.48, stretch ? -0.47 : -0.76)
  const stride = ease(t, stretch ? -0.48 : -0.68, -0.13)
  const drive = ease(t, -0.657, 0.022)
  const finish = ease(t, 0, 0.31)
  const recover = ease(t, 0.31, 0.8)
  const lift = balance * (1 - stride)
  const coil = (rocker ? 0.22 : 0.93) + (rocker ? 1.31 : 0.57) * balance
  const hips = home + hand * (coil * (1 - ease(t, -0.48, -0.04)) - 0.46 * drive)
  const chest = home + hand * (coil * (1 - ease(t, -0.31, 0)) - 0.33 * drive - 0.68 * finish)
  const pelvis = at(
    0.06 + 0.074 * lift - 0.075 * rock,
    (stretch ? 0.16 : 0.06) * (1 - balance) -
      0.085 * rock +
      0.94 * drive +
      0.23 * finish -
      0.53 * recover,
    0.93 * style.stature + 0.055 * lift - 0.092 * drive + 0.07 * recover,
  )
  const neck = point(
    pelvis,
    home,
    hand * (0.15 * drive - 0.21 * finish + 0.04 * recover),
    0.055 + 0.32 * drive + 0.14 * finish - 0.4 * recover,
    0.52 * style.stature - 0.087 * drive - 0.258 * finish + 0.33 * recover,
  )
  const gather = point(
    neck,
    home,
    -hand * 0.08,
    0.31,
    (rocker ? -0.48 : -0.35) +
      (rocker ? 0.39 : 0.08) * set +
      (stretch ? 0.075 : 0.2) * balance -
      0.07 * stride,
  )
  pose.pelvis.lerp(pelvis, weight)
  pose.neck.lerp(neck, weight)
  pose.chest = lerp(pose.chest, chest, weight)
  pose.hips = lerp(pose.hips, hips, weight)
  pose.head = lerp(pose.head, home + hand * (0.11 * lift - 0.18 * finish), weight)
  pose.look = lerp(pose.look, -0.065 - 0.18 * finish + 0.14 * recover, weight)
  pose.glove.angle = turn(
    pose.glove.angle,
    home + hand * (2.45 - 2.24 * stride + 1.8 * drive),
    weight,
  )
  pose.glove.tilt = lerp(pose.glove.tilt, hand * (0.36 + 1.77 * drive), weight)
  pose.glove.close = lerp(pose.glove.close, 0.74 - 0.52 * lift, weight)

  for (const [i, side] of [-1, 1].entries()) {
    const back = side === hand
    const leg = pose.legs[i]
    const sweep = ease(t, 0.015, 0.445)
    const landing = ease(t, 0.59, 1.03)
    const heel = back ? 1.07 * drive * (1 - recover) : 0.53 * lift
    const sole = 0.092 * Math.cos(heel) + 0.16 * Math.sin(heel)
    const ankle = back
      ? at(
          0.16 + 0.22 * sweep,
          0.19 * drive + 0.613 * sweep,
          sole + (rocker ? 0.764 : 0.824) * finish * (1 - ease(t, 0.34, 0.66)),
        )
      : at(
          -0.18 + 0.19 * lift - 0.12 * rock,
          (stretch ? 0.41 : 0.08) * (1 - balance) + 0.14 * lift - 0.16 * rock + 1.46 * stride,
          0.092 + (stretch ? 0.32 : rocker ? 0.665 : 0.585) * lift + 0.052 * rock,
        )
    const footWeight = back ? weight : Math.min(weight, 1 - landing)
    leg.ankle.lerp(ankle, footWeight)
    leg.ankle.z += 0.145 * Math.sin(landing * Math.PI) * (back ? 0 : weight)
    leg.toe = turn(
      leg.toe,
      home + hand * (back ? 1.44 - 1.3 * drive : 0.74 * lift - 0.09),
      footWeight,
    )
    leg.heel = lerp(leg.heel, heel, footWeight)
    leg.hip.copy(pose.pelvis).addScaledVector(across(pose.hips), side * 0.105 * style.build)
    const knee = forward(leg.toe).addScaledVector(across(leg.toe), side * 0.13)
    if (back) knee.z = -1.56 * ease(t, 0.078, 0.217) * (1 - recover)
    else knee.lerp(forward(home).addScaledVector(across(home), 0.55 * hand), lift)
    leg.knee.lerp(joint(leg.hip, leg.ankle, knee, 0.46 * style.stature), weight)

    const arm = pose.arms[i]
    const split = stretch ? -0.425 : -0.57
    const joined = gather.clone().addScaledVector(across(home), side * 0.049)
    const wrist = back
      ? path(t, [
          [split, joined],
          [-0.32, at(0.33, 0.12, 1.04)],
          [-0.2, at(0.58, 0.49, 1.49)],
          [-0.123, at(0.68, 0.843, rocker ? 1.81 : 1.68)],
          [-0.07, at(0.78, 1.135, rocker ? 1.89 : 1.793)],
          [-0.032, at(0.777, 1.484, 1.994)],
          [0, release],
          [0.072, at(0.14, 1.95, 1.22)],
          [0.188, at(-0.36, 1.79, 0.78)],
          [0.32, at(-0.4, 1.42, 0.77)],
          [0.72, at(0.38, 1.03, 0.93)],
        ])
      : path(t, [
          [split, joined],
          [-0.26, at(-0.27, 1.21, 1.42)],
          [-0.14, at(-0.36, 1.44, 1.38)],
          [0, at(-0.21, 1.38, 1.13)],
          [0.27, at(-0.41, 1.14, 1.03)],
          [0.72, at(-0.36, 1.09, 1.01)],
        ])
    const shoulder = neck.clone().addScaledVector(across(chest), side * 0.2 * style.build)
    shoulder.z += (back ? 1 : -1) * (0.105 * drive - 0.125 * finish)
    arm.shoulder.lerp(shoulder, weight)
    arm.hand.lerp(wrist, weight)
    const cocked = back ? ease(t, split, -0.21) * (1 - ease(t, -0.035, 0.11)) : 0
    const pole = point(
      new V(),
      home,
      side * (0.59 + 0.5 * cocked),
      -0.29 + 1.21 * cocked,
      -1 + 0.67 * cocked,
    )
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.35 * style.stature), weight)
  }
  return pose
}
