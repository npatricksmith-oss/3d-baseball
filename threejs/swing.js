import { Vector3 as V, MathUtils, Quaternion } from 'three'
import { poseAt, batAt } from './tracks.js'
import { armDrive, gait } from './gait.js'
import { across, ease, forward, joint, turn as angleMix } from './motion.js'
import { profile } from './profiles.js'

export { joint }

// In-play pitches have two ball knots at the collision. Look for the first rapid knob descent
// in the last 220 ms, excluding the earlier, slower bat waggle.
export function swingTiming(play) {
  const contact = play.ball.find(([t], i) => i && t === play.ball[i - 1][0])?.[0]
  if (contact == null || play.bat.length < 2) return null
  let launch = contact - 0.15
  for (let i = 1; i < play.bat.length; i++) {
    const [t, knob] = play.bat[i],
      [prev, before] = play.bat[i - 1]
    if (t >= contact) break
    if (t > contact - 0.22 && t > prev && (before[2] - knob[2]) / (t - prev) > 0.65) {
      launch = prev
      break
    }
  }
  return { launch, contact, finish: play.bat.at(-1)[0] }
}

// No pitch or bat samples precede release. In the labelled setup only, roll
// the barrel about the hands. At and after the first knot read the reel as-is.
export const setupStart = -2.4
export function swingBat(play, actor, t) {
  if (!play.bat.length || t > play.bat.at(-1)[0]) return null
  const bat = batAt(play.bat, t)
  if (t >= play.bat[0][0]) return bat
  const { stance } = profile(actor)
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const weight = 1 - ease(t, -0.59, 0)
  const rhythm = t * stance.rate
  const tip = (stance.rake + Math.sin(rhythm) * stance.tip) * weight
  const grip = new V(0.127, 0, 0).applyQuaternion(bat.rotation).add(bat.position)
  // Tilt back over the shoulder, then roll around the hands. The offset
  // between these rhythms gives the barrel an oval path in setup.
  const roll = 0.124 * Math.cos(rhythm) * weight
  bat.rotation.premultiply(new Quaternion().setFromAxisAngle(new V(1, 0, 0), tip))
  bat.rotation.premultiply(new Quaternion().setFromAxisAngle(new V(0, mirror, 0), roll))
  bat.position.copy(grip).sub(new V(0.127, 0, 0).applyQuaternion(bat.rotation))
  bat.position.x -= mirror * (0.049 + 0.014 * Math.sin(rhythm)) * weight
  bat.position.y += (0.032 * Math.sin(rhythm * 0.5) - 0.036) * weight
  bat.position.z += (stance.hands + 0.024 * Math.cos(rhythm * 0.5)) * weight
  return bat
}

// Solve in a common space with the batter on +X, then mirror the whole rig.
export function swingPose(play, actor, t, { launch, contact, finish }, base) {
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const local = (v) => new V(mirror * v.x, v.y, v.z)
  const run = gait(actor, t, finish + 0.13, mirror, base)
  const { root, heading, sprint, pace, bank, bob, swing } = run
  const start = local(poseAt(actor.track, 0).position)
  const { stance, stature, build } = profile(actor)
  const setup = 1 - ease(t, -0.5, 0)
  const settle = Math.sin(stance.rate * 0.5 * t) * setup
  const tap = stance.tap * (0.5 * setup + 0.5 * settle)
  const checkPlate = (1 - ease(t, -2.32, -1.68)) * (0.48 - stance.tap)
  const load = ease(t, 0, launch - 0.09)
  const stride = ease(t, launch - 0.13, launch - 0.012)
  const turn = ease(t, launch - 0.035, contact + 0.06)
  const unwind = ease(t, launch + 0.025, contact + 0.115)
  const rise = ease(t, contact, finish)
  const exit = ease(t, finish - 0.09, finish + 0.19)
  const hips = angleMix(
    0.08 + stance.open * (1 - load) - 0.31 * load + 2.14 * turn,
    heading + 0.14 * swing * pace,
    exit,
  )
  const chest = angleMix(
    -0.04 + 0.086 * settle - 0.29 * load + 2.35 * unwind + 0.37 * rise,
    heading + (-0.2 * swing * pace + bank * 0.48),
    exit,
  )
  // Drive low out of the box, then rise as the first strides lengthen.
  const drive =
    ease(t, contact + 0.085, finish + 0.16) * (1 - ease(t, finish + 0.22, finish + 0.85))
  const pelvis = root
    .clone()
    .add(
      new V(
        0,
        (-0.036 * settle -
          0.085 * load +
          0.22 * stride -
          0.065 * ease(t, contact + 0.03, contact + 0.16)) *
          (1 - exit),
        0.93 * stature -
          stance.sink * (1 - stride) +
          0.02 * settle -
          0.088 * drive -
          0.08 * load +
          0.035 * stride +
          0.045 * rise +
          (bob - 0.044 * Math.abs(run.drive)) * exit,
      ),
    )
  const neck = pelvis.clone().add(
    new V(
      -0.09 - stance.sink * (1 - turn),
      0.02,
      0.51 * stature - 0.045 * turn + 0.075 * rise,
    ).lerp(
      forward(heading)
        .multiplyScalar(0.046 + 0.115 * sprint + 0.106 * run.drive)
        .addScaledVector(across(heading), bank)
        .setZ(0.51 * stature - 0.025 * sprint - 0.16 * Math.abs(bank)),
      exit,
    ),
  )
  neck.addScaledVector(forward(heading), 0.16 * drive)
  neck.z -= 0.065 * drive
  const bat = swingBat(play, actor, Math.min(t, finish))
  // On a low outside pitch let the shoulders go after the handle. The
  // bat does not move to accommodate either the arm span or the stance.
  const leadGrip = local(new V(0.077, 0, 0).applyQuaternion(bat.rotation).add(bat.position))
  const offset = leadGrip.sub(neck).addScaledVector(across(chest), -0.201 * build)
  offset.z -= (0.075 * turn - 0.115 * rise) * (1 - exit)
  const reach = 0.2 * ease(offset.length(), 0.684, 0.965) * (1 - ease(t, finish, finish + 0.06))
  neck.addScaledVector(offset.normalize(), reach)
  pelvis.addScaledVector(offset, reach * 0.26)
  const legs = [],
    arms = []
  for (const side of [-1, 1]) {
    const lead = side === 1
    const hip = pelvis.clone().addScaledVector(across(hips), side * 0.111 * build)
    const step = run.foot(side)
    let toe = lead ? 0.22 + 0.4 * stride : 1.38 * turn
    let heel = lead ? 0 : turn * 0.61
    const ankle = start.clone()
    if (lead) {
      ankle.add(
        new V(
          MathUtils.lerp(stance.open, 0.035, stride),
          MathUtils.lerp(stance.width - 0.065 * load, 0.47, stride),
          0.092 + stance.lift * Math.sin(Math.PI * ease(t, launch - 0.21, launch - 0.012)),
        ),
      )
      // Rock over the toe without moving its contact point.
      if (tap) {
        heel = tap
        ankle.addScaledVector(forward(toe), 0.16 * (1 - Math.cos(heel)) + 0.092 * Math.sin(heel))
        ankle.z += 0.16 * Math.sin(heel) + 0.092 * (Math.cos(heel) - 1)
      }
    } else {
      // Rotate around the ball of the shoe while lifting the back heel.
      ankle.add(new V(-0.13, -0.3, 0.092 * Math.cos(heel) + 0.13 * Math.sin(heel)))
      ankle.addScaledVector(forward(toe), -0.13 * Math.cos(heel) + 0.092 * Math.sin(heel))
    }
    if (step.initial) {
      const lift = Math.sin(Math.PI * step.travel)
      ankle.lerp(step.ankle, step.travel)
      ankle.z += 0.163 * lift
      toe = angleMix(toe, step.toe, step.travel)
      heel = heel * (1 - step.travel) + lift * 0.69
    } else {
      ankle.copy(step.ankle)
      toe = step.toe
      heel = step.heel
    }
    const knee = joint(
      hip,
      ankle,
      forward(toe).addScaledVector(across(toe), side * 0.15),
      0.45 * stature,
    )
    legs.push({
      hip,
      knee,
      ankle,
      toe,
      heel,
    })

    const shoulder = neck.clone().addScaledVector(across(chest), side * 0.201 * build)
    shoulder.z += side * (0.075 * turn - 0.115 * rise) * (1 - exit)
    const hand = local(
      new V(lead ? 0.077 : 0.177, 0, 0).applyQuaternion(bat.rotation).add(bat.position),
    )
    const pump = armDrive(neck, heading, side, step.stride, sprint, pace)
    // The upper hand peels away first. The lower one trails the finish
    // for a beat before both arms drive opposite the running legs.
    const release = ease(t, finish + (lead ? 0.055 : 0), finish + (lead ? 0.3 : 0.205))
    hand
      .lerp(pump, release)
      .addScaledVector(across(heading), side * 0.12 * Math.sin(Math.PI * release))
      .addScaledVector(forward(heading), (lead ? -0.075 : 0.2) * Math.sin(Math.PI * release))
    // Allow a small amount of shoulder protraction on a fully extended
    // swing without relaxing the grip constraint.
    const span = hand.clone().sub(shoulder)
    shoulder.addScaledVector(span.clone().normalize(), 0.088 * ease(span.length(), 0.673, 0.875))
    const pole = across(chest)
      .multiplyScalar(side)
      .addScaledVector(forward(chest), lead ? 1.0 : -1.45)
    pole.z = lead
      ? -1.35
      : -0.36 + stance.flare * setup - 1.38 * ease(t, launch - 0.078, contact - 0.035)
    if (!lead) pole.lerp(new V(-0.4, 1.6, -0.15), ease(t, contact + 0.015, contact + 0.1))
    // Solve both elbow planes before blending. Blending the pole itself
    // can run it straight through the wrist axis and invert the elbow.
    const runPole = forward(heading)
      .negate()
      .setZ(-1)
      .addScaledVector(across(heading), side * 0.54)
    const elbow = joint(shoulder, hand, pole, 0.34 * stature).lerp(
      joint(shoulder, pump, runPole, 0.34 * stature),
      release,
    )
    const grip = local(new V(1, 0, 0).applyQuaternion(bat.rotation))
    arms.push({ shoulder, elbow, hand, grip, release })
  }
  return {
    mirror,
    pelvis,
    neck,
    hips,
    chest,
    legs,
    arms,
    head: angleMix(
      1.34 - 0.87 * checkPlate + 0.037 * settle - 0.3 * turn + 0.61 * rise,
      heading + bank * 1.35,
      ease(t, finish + 0.04, finish + 0.38),
    ),
    look:
      -0.065 -
      checkPlate +
      0.025 * settle -
      0.38 * ease(t, launch, contact) +
      0.46 * rise -
      0.1 * drive,
  }
}
