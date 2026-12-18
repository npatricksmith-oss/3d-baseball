import { legTarget, soleHeight } from './legs.js'
import { Vector3 as V } from 'three'
import { ease, forward, across, joint, lerp, path, point, turn } from './motion.js'
import { poseAt } from './tracks.js'

const home = -Math.PI / 2
const up = new V(0, 0, 1)

// Author in pitcher space (throwing side, toward home, up). Zero is the
// absolute release knot. The last step merges back into the actor track.
export function delivery(play, actor, t, style, pose, weight, { resetAt, hurry, fieldTurn }) {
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
  const stride = ease(t, stretch ? -0.49 : -0.73, stretch ? -0.132 : -0.17)
  const drive = ease(t, stretch ? -0.49 : -0.71, -0.015)
  const brace = ease(t, -0.17, 0.046)
  const finish = ease(t, 0, stretch ? 0.316 : rocker ? 0.213 : 0.251)
  const over = 0.096 * brace * (1 - finish)
  const recover = ease(t, 0.431, 0.941)
  const lift = balance * (1 - stride)
  // Start opening the belt while the lead shoulder still points
  // at home. The chest follows as the stride foot takes the weight.
  const coil =
    (rocker ? 0.08 + 0.88 * pivot : stretch ? 1.26 : 1.04) +
    (stretch ? 0.142 : rocker ? 0.605 : 0.45) * balance
  const hips =
    home +
    hand *
      (coil * (1 - ease(t, stretch ? -0.255 : -0.292, -0.033)) - 0.376 * ease(t, -0.254, -0.04))
  const split = stretch ? -0.39 : rocker ? -0.54 : -0.49
  const load = (stretch ? 0.364 : 0.237) * ease(t, split - 0.166, split + 0.043)
  const opening = ease(t, stretch ? -0.182 : -0.208, -0.017)
  const chest = home + hand * ((coil + load) * (1 - opening) - 0.34 * brace - 0.635 * finish)
  const sink = Math.sin(Math.PI * stride)
  // Load the front knee on landing. Moving the belt under the throwing
  // shoulder lets the elbow stay out as the trunk tips toward the glove.
  const transfer = ease(t, stretch ? -0.286 : -0.356, -0.029) * (1 - ease(t, 0.018, 0.342))
  const compression =
    0.119 *
    ease(t, stretch ? -0.366 : -0.44, stretch ? -0.169 : -0.215) *
    (1 - ease(t, -0.147, -0.009))
  const pelvis = at(
    0.035 + 0.101 * lift + 0.209 * transfer - 0.08 * rock,
    (stretch ? 0.19 : 0.07) * (1 - balance) -
      0.12 * rock +
      0.91 * drive +
      0.023 * transfer +
      over +
      0.23 * finish -
      0.68 * recover,
    0.935 * style.stature +
      0.056 * lift -
      0.109 * drive +
      0.05 * transfer -
      0.071 * sink -
      compression +
      0.071 * recover,
  )
  // The hips get down the mound first. Save the chest tilt for the
  // front-foot plant and let the head stay over the stride line.
  const neck = point(
    pelvis,
    home,
    hand * (0.065 * lift + 0.16 * brace - 0.278 * transfer - 0.24 * finish + 0.05 * recover),
    0.054 - 0.057 * lift + 0.124 * drive + 0.239 * brace - over + 0.094 * finish - 0.4 * recover,
    0.52 * style.stature +
      0.013 * drive * (1 - brace) -
      0.009 * transfer -
      0.092 * brace -
      0.272 * finish +
      0.34 * recover,
  )
  neck
    .sub(pelvis)
    .setLength(0.53 * style.stature)
    .add(pelvis)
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
  // On a hit back up the middle the pitcher may turn through 180°.
  // Interpolating the two shoulder locations across that turn would
  // collapse them into the neck. Carry each arm with its rib cage.
  const fieldNeck = pose.neck.clone()
  const fieldChest = pose.chest
  pose.pelvis.lerp(pelvis, weight)
  pose.neck.lerp(neck, weight)
  pose.chest = lerp(pose.chest, chest, weight)
  pose.hips = lerp(pose.hips, hips, weight)
  pose.head = lerp(
    pose.head,
    home +
      hand *
        ((0.202 * balance + load) * (1 - ease(t, -0.219, -0.116)) +
          0.034 * lift -
          0.12 * finish +
          (stretch ? 0.31 * (1 - set) : 0)),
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

  const drop = ease(hand * fieldTurn, 0.615, 1.53)
  for (const [i, side] of [-1, 1].entries()) {
    const back = side === hand
    const leg = pose.legs[i]
    const sweep = ease(t, 0.009, 0.51)
    // The trail foot comes down ahead of the rubber before the lead
    // foot leaves the dirt. Finish with a short back step to the track.
    const landing = ease(t, 0.314, 0.536)
    const reset = back
      ? ease(t, resetAt - 0.006, resetAt + 0.175)
      : ease(t, 0.54 - 0.037 * hurry, resetAt)
    const kick = ease(t, stretch ? 0.027 : 0, stretch ? 0.339 : 0.281) * (1 - landing)
    const heel = back
      ? (0.98 * ease(t, -0.34, -0.02) + 0.34 * kick) * (1 - landing)
      : 0.57 * lift - 0.226 * sink
    // As the driving heel rises, support rolls from the front studs
    // onto the bevel and finally to the tip of the shoe.
    const sole = soleHeight(heel)
    const push = ease(t, stretch ? -0.36 : -0.398, -0.122)
    const ankle = back
      ? at(
          0.147 + 0.29 * sweep + (rocker ? 0.332 : 0.169) * kick - (0.22 - 0.124 * drop) * landing,
          0.143 * push +
            0.179 * brace +
            0.061 * transfer +
            over +
            0.36 * sweep +
            0.084 * kick -
            0.253 * landing,
          sole + (stretch ? 0.714 : rocker ? 0.925 : 0.841) * kick,
        )
      : at(
          -0.15 +
            0.263 * stride +
            (stretch ? 0.326 : rocker ? 0.415 : 0.378) * lift -
            0.126 * rock +
            0.173 * sink,
          (stretch ? 0.425 : 0.08) * (1 - balance) -
            0.207 * rock +
            (stretch ? 0.256 : rocker ? 0.372 : 0.308) * lift +
            (stretch ? 1.365 : 1.394) * stride,
          sole +
            (stretch ? 0.263 : rocker ? 0.567 : 0.465) * lift ** 1.48 +
            0.079 * Math.sin(Math.PI * step) * (1 - balance),
        )
    const footWeight = 1 - reset
    leg.ankle.lerp(ankle, footWeight)
    // Swing around the other shoe on the way back. With a throw
    // behind him, the pitcher has to turn while crossing the mound.
    const liftStep = Math.sin(reset * Math.PI)
    const arc = back
      ? 0.076 + 0.17 * ease(Math.abs(pose.hips - home), 0.22, 1.33)
      : 0.081 + 0.143 * drop
    leg.ankle.addScaledVector(across(home), side * arc * liftStep)
    leg.ankle.z += (back ? 0.137 : 0.162) * liftStep
    leg.toe = turn(
      leg.toe,
      home +
        hand *
          (back
            ? 0.23 + 1.26 * pivot - 1.29 * ease(t, stretch ? -0.44 : -0.51, -0.027) - 0.535 * kick
            : 1.237 * lift - 0.092 + 0.422 * sink),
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
    // The back hand drops past the hip, folds behind the elbow, then
    // whips through. All three deliveries meet the recorded ball at zero.
    const target = back
      ? path(t, [
          [split, joined],
          [stretch ? -0.329 : -0.437, at(0.348, stretch ? 0.12 : 0.096, stretch ? 0.893 : 0.811)],
          [stretch ? -0.283 : -0.344, at(0.223, stretch ? 0.019 : 0.074, stretch ? 0.762 : 0.706)],
          [-0.237, at(0.303, stretch ? 0.021 : 0.128, stretch ? 1.097 : 1.168)],
          [-0.186, at(0.436, stretch ? 0.192 : 0.289, stretch ? 1.477 : 1.512)],
          [-0.137, at(0.547, stretch ? 0.431 : 0.49, stretch ? 1.659 : 1.697)],
          [-0.091, at(0.54, 0.756, stretch ? 1.696 : 1.728)],
          [-0.055, at(0.561, 0.984, stretch ? 1.721 : 1.753)],
          [-0.034, at(0.702, 1.225, stretch ? 1.812 : 1.822)],
          [-0.012, at(0.746, 1.504, 1.891)],
          // Guide the fingers along the departing pitch for the instant
          // they peel off. A tangent aimed at the later follow-through
          // pulls them down through the ball before it clears the hand.
          [0, release, new V(...(play.ball[0][2] ?? [0, -1, 0])).setLength(19.7)],
          [0.018, at(0.574, 1.969, 1.681)],
          [0.045, at(0.332, 2.052, 1.392)],
          [stretch ? 0.097 : 0.086, at(stretch ? 0.069 : -0.07, 1.989, stretch ? 1.041 : 0.939)],
          [stretch ? 0.211 : 0.141, at(-0.373, 1.762, 0.644)],
          [0.328, at(-0.376, 1.603, 0.584)],
          [0.482, at(-0.052, 1.65, 0.617)],
          [0.72, at(0.38, 1.03, 0.93)],
        ])
      : path(t, [
          [split, joined],
          [stretch ? -0.283 : -0.366, at(0.371, stretch ? 0.917 : 1.171, 0.975)],
          [-0.242, at(0.32, stretch ? 1.163 : 1.416, 1.083)],
          [-0.166, at(0.088, 1.608, 1.169)],
          [0, at(-0.19, 1.535, 0.996)],
          [0.125, at(-0.281, 1.351, 0.915)],
          [0.27, at(-0.428, 1.255, rocker ? 0.828 : 0.763)],
          [0.49, at(-0.441, 1.462, 0.826)],
          [0.72, at(-0.36, 1.09, 1.01)],
        ])
    // Drop the ball with the hips. Keep the glove up as a counterweight.
    if (back) target.z -= compression
    const shoulder = neck.clone().addScaledVector(across(chest), side * 0.2 * style.build)
    shoulder.z += (back ? 1 : -1) * (0.124 * brace - 0.141 * finish)
    // The shoulder blade follows the reaching arm at full extension.
    // This never modifies the release anchor, even on a low arm slot.
    const reach = target.clone().sub(shoulder)
    shoulder.addScaledVector(reach.clone().normalize(), 0.093 * ease(reach.length(), 0.64, 0.807))
    const fieldBend = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
    const fieldTurn = fieldChest - pose.chest
    const pitchTurn = chest - pose.chest
    if (weight < 1) {
      for (const v of [arm.shoulder, arm.hand])
        v.sub(fieldNeck).applyAxisAngle(up, fieldTurn).add(pose.neck)
      for (const v of [shoulder, target]) v.sub(neck).applyAxisAngle(up, pitchTurn).add(pose.neck)
      fieldBend.applyAxisAngle(up, fieldTurn)
    }
    arm.shoulder.lerp(shoulder, weight)
    arm.hand.lerp(target, weight)
    if (back) {
      // Keep the index and middle finger on the seams through the release
      // knot. Turn the palm toward home, then let it roll over and down.
      arm.open = lerp(arm.open, ease(t, 0, 0.117), weight)
      arm.ballGrip = 1 - ease(t, 0, 0.117)
      arm.thumbLift = 0.24 * ease(t, -0.054, -0.013) * (1 - ease(t, 0.005, 0.039))
      arm.roll =
        (1.025 * ease(t, -0.156, -0.005) + 0.422 * ease(t, 0.004, 0.118)) *
        (1 - ease(t, 0.066, 0.299))
      arm.hinge = 0.51 * arm.ballGrip - 0.321 * ease(t, 0, 0.101) * (1 - ease(t, 0.065, 0.273))
      if (t < 0 && play.ball[0][0] === 0) pose.heldBall = arm.hand
    }
    const axis = arm.hand.clone().sub(arm.shoulder).normalize()
    const pole = across(chest)
      .multiplyScalar(side * 0.73)
      .addScaledVector(forward(chest), 0.13)
      .setZ(-1)
    // Steer the elbow independently of the hand. The pole stays off
    // the arm axis even as the wrist crosses the elbow at release.
    const direction = (out, toward, height) => point(new V(), home, side * out, toward, height)
    if (back) {
      // Take the elbow back past the ribs first. A forward pole here
      // winds the upper arm backwards while the hand is below the hip.
      pole.lerp(
        path(t, [
          [split, direction(0.262, -1.22, -0.52)],
          [stretch ? -0.31 : -0.397, direction(-0.245, -1.12, 0.081)],
          [-0.283, direction(-0.915, -1.02, 0.166)],
          [-0.222, direction(-1.24, -1.098, -0.634)],
          [-0.164, direction(-0.19, -0.04, -1.316)],
          [-0.116, direction(0.92, 1.09, -0.7)],
          [-0.052, direction(1.046, 1.11, -0.17)],
          [-0.018, direction(1.023, 1.046, -0.229)],
          [0.034, direction(0.37, 0.665, -0.822)],
          [0.147, direction(0.61, -0.376, -1.16)],
        ]),
        ease(t, split - 0.076, split + 0.102),
      )
    } else {
      const lead = direction(0.393, 1.27, -0.288)
      pole.lerp(lead, ease(t, split - 0.12, split + 0.083))
      pole.lerp(direction(0.94, 0.976, 0.255), ease(t, split + 0.081, -0.151))
      pole.lerp(direction(0.82, -1.09, -0.386), ease(t, -0.185, 0.113))
      pole.lerp(direction(0.9, -1.09, -0.95), ease(t, 0.332, 0.643))
    }
    pole.applyAxisAngle(up, pitchTurn).lerp(fieldBend, 1 - weight)
    pole.addScaledVector(axis, -pole.dot(axis)).normalize()
    arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, (0.343 + 0.007 * weight) * style.stature))
  }
  return pose
}
