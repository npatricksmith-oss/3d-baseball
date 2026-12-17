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
  const recover = ease(t, 0.32, 0.91)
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
    0.054 - 0.057 * lift + 0.124 * drive + 0.239 * brace + 0.094 * finish - 0.4 * recover,
    0.52 * style.stature - 0.092 * brace - 0.272 * finish + 0.34 * recover,
  )
  const split = stretch ? -0.39 : rocker ? -0.54 : -0.49
  const breakHands = ease(t, split - 0.23, split)
  const gather = point(
    neck,
    home,
    hand * (-0.086 + 0.095 * balance),
    0.326 - 0.095 * lift,
    (rocker ? -0.52 : -0.386) +
      (rocker ? 0.51 : stretch ? 0.019 : 0.224) * set +
      (stretch ? 0.217 : 0.156) * balance -
      (rocker ? 0.335 : 0.175) * breakHands,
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
  pose.glove.angle = turn(
    pose.glove.angle,
    home + hand * (2.65 - 2.24 * ease(t, split, -0.23) + 1.76 * brace),
    weight,
  )
  pose.glove.tilt = lerp(pose.glove.tilt, hand * (0.32 + 1.88 * brace), weight)
  pose.glove.close = lerp(pose.glove.close, 0.74 - 0.52 * lift, weight)

  for (const [i, side] of [-1, 1].entries()) {
    const back = side === hand
    const leg = pose.legs[i]
    const sweep = ease(t, 0.009, 0.51)
    const landing = back ? ease(t, 0.36, 0.685) : ease(t, 0.433, 0.903)
    const kick = ease(t, -0.022, 0.294) * (1 - landing)
    const heel = back
      ? (0.98 * ease(t, -0.34, -0.02) + 0.34 * kick) * (1 - landing)
      : 0.57 * lift + 0.23 * sink
    const sole = 0.092 * Math.cos(heel) + 0.177 * Math.sin(heel)
    const ankle = back
      ? at(
          0.147 + 0.29 * sweep,
          0.143 * drive + 0.179 * brace + 0.36 * sweep,
          sole + (stretch ? 0.696 : rocker ? 0.854 : 0.774) * kick,
        )
      : at(
          -0.15 + 0.24 * lift - 0.126 * rock - 0.078 * sink,
          (stretch ? 0.425 : 0.08) * (1 - balance) -
            0.207 * rock +
            0.107 * lift +
            (stretch ? 1.365 : 1.419) * stride,
          sole +
            (stretch ? 0.263 : rocker ? 0.617 : 0.508) * lift ** 1.48 +
            0.079 * Math.sin(Math.PI * step) * (1 - balance),
        )
    const footWeight = (1 - landing) * available
    leg.ankle.lerp(ankle, footWeight)
    if (!back) leg.ankle.z += 0.17 * Math.sin(landing * Math.PI) * available
    leg.toe = turn(
      leg.toe,
      home + hand * (back ? 0.23 + 1.26 * pivot - 1.29 * drive : 0.75 * lift - 0.092 + 0.38 * sink),
      footWeight,
    )
    leg.heel = lerp(leg.heel, heel, footWeight)
    leg.hip.copy(pose.pelvis).addScaledVector(across(pose.hips), side * 0.105 * style.build)
    const knee = forward(leg.toe).addScaledVector(across(leg.toe), side * 0.13)
    if (back) knee.z = -1.56 * ease(t, 0.078, 0.217) * (1 - recover)
    else knee.lerp(forward(home).addScaledVector(across(home), 0.91 * hand), lift)
    leg.knee.lerp(joint(leg.hip, leg.ankle, knee, 0.46 * style.stature), weight)

    const arm = pose.arms[i]
    const joined = gather.clone().addScaledVector(across(home), side * 0.049)
    const wrist = back
      ? path(t, [
          [split, joined],
          [stretch ? -0.278 : -0.323, at(0.353, 0.141, stretch ? 1.103 : 0.921)],
          [-0.212, at(0.524, 0.345, 1.263)],
          [-0.139, at(0.556, 0.644, rocker ? 1.736 : 1.642)],
          [-0.078, at(0.63, 0.887, rocker ? 1.864 : 1.777)],
          [-0.034, at(0.755, 1.162, 1.913)],
          [-0.012, release.clone().add(new V(-hand * 0.047, 0.307, 0.091))],
          [0, release],
          [0.017, at(0.567, 1.973, 1.685)],
          [0.078, at(0.067, 1.984, 1.052)],
          [0.189, at(-0.396, 1.724, 0.724)],
          [0.328, at(-0.385, 1.343, 0.722)],
          [0.72, at(0.38, 1.03, 0.93)],
        ])
      : path(t, [
          [split, joined],
          [-0.244, at(-0.235, 1.295, 1.426)],
          [-0.152, at(-0.297, 1.534, 1.413)],
          [0, at(-0.166, 1.534, 1.114)],
          [0.27, at(-0.41, 1.14, 1.03)],
          [0.72, at(-0.36, 1.09, 1.01)],
        ])
    const shoulder = neck.clone().addScaledVector(across(chest), side * 0.2 * style.build)
    shoulder.z += (back ? 1 : -1) * (0.124 * brace - 0.141 * finish)
    // The shoulder blade follows the reaching arm at full extension.
    // This never modifies the release anchor, even on a low arm slot.
    const reach = wrist.clone().sub(shoulder)
    shoulder.addScaledVector(reach.clone().normalize(), 0.082 * ease(reach.length(), 0.664, 0.804))
    arm.shoulder.lerp(shoulder, weight)
    arm.hand.lerp(wrist, weight)
    if (back) arm.open = lerp(arm.open, ease(t, -0.012, 0.039), weight)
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
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.35 * style.stature), weight)
  }
  return pose
}
