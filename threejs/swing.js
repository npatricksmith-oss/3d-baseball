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

// Keep the heel of each hand clear of the shoulder and move the head
// out of the path of the barrel. These corrections affect the pose only.
function makeRoom(neck, pelvis, front, knob, grip, pulling, loading) {
  const handle = knob.clone().addScaledVector(grip, 0.127)
  const gap = 0.166 + pulling * 0.052 - handle.sub(neck).dot(front)
  // Soften both ends of the correction as the grip sweeps past the chest.
  neck.addScaledVector(front, -0.255 * Math.tanh((gap + Math.hypot(gap, 0.042)) / 0.51))

  const head = neck.clone().addScaledVector(neck.clone().sub(pelvis).normalize(), 0.106)
  head.z += 0.094
  const along = MathUtils.clamp(head.clone().sub(knob).dot(grip), 0, 0.864)
  const away = head.sub(knob).addScaledVector(grip, -along)
  const radius = 0.184
  if (away.length() >= radius) return
  if (loading) {
    // Lean toward the pitcher until the head is outside a cylinder
    // around the bat. This avoids ducking down as the barrel tips.
    const lean = new V(-0.08, 1, -0.11).normalize()
    const dot = away.dot(lean)
    const slope = Math.max(0.2, 1 - grip.dot(lean) ** 2)
    const shift = (Math.sqrt(dot * dot + slope * (radius ** 2 - away.lengthSq())) - dot) / slope
    neck.addScaledVector(lean, Math.min(0.165, shift))
  } else {
    neck.add(away.setLength(radius - away.length()))
  }
}

// The shoulder can come close to the wrist in the gather. Keep the
// elbow bend perpendicular to that axis even on a very tight fold.
function elbowAt(shoulder, hand, pole, stature) {
  const axis = hand.clone().sub(shoulder).normalize()
  pole.addScaledVector(axis, -axis.dot(pole)).normalize()
  return joint(shoulder, hand, pole, 0.34 * stature)
}

const up = new V(0, 0, 1)
const releaseEnd = 0.31

// Interpolate arm directions in the turning chest frame. Blending
// elbow positions would shorten the bones on the way out of the box.
function letGo(last, chest, neck, arm, side) {
  const lead = side === 1
  const start = last.arms[Number(lead)]
  const { shoulder, elbow, hand, release } = arm
  const rotate = (v) => v.applyAxisAngle(up, last.chest - chest)
  const out = across(chest).multiplyScalar(side)
  function arc(a, b, reach, width, height) {
    const length = MathUtils.lerp(a.length(), b.length(), release)
    const through = forward(chest).multiplyScalar(reach).addScaledVector(out, width).setZ(height)
    return rotate(a)
      .normalize()
      .multiplyScalar((1 - release) ** 2)
      .addScaledVector(through, 2 * release * (1 - release))
      .addScaledVector(b.normalize(), release ** 2)
      .setLength(length)
  }
  const upper = arc(
    start.elbow.clone().sub(start.shoulder),
    elbow.clone().sub(shoulder),
    lead ? -0.21 : 1.35,
    lead ? 0.74 : 0.32,
    -0.92,
  )
  const forearm = arc(
    start.hand.clone().sub(start.elbow),
    hand.clone().sub(elbow),
    lead ? 0.85 : 1.45,
    lead ? 0.4 : 0.18,
    lead ? 0.41 : -0.61,
  )
  shoulder.lerp(rotate(start.shoulder.clone().sub(last.neck)).add(neck), 1 - release)
  elbow.copy(shoulder).add(upper)
  hand.copy(elbow).add(forearm)
  arm.finishGrip = start
}

// Both hands stay on the recorded handle. When a forearm nearly lines
// up with it, that arm alone gives an unstable direction for the palm.
// Use the other arm to guide the roll through extension and the wrap.
function wrap(arms, dt) {
  const radial = arms.map(({ hand, elbow, grip }) => hand.clone().sub(elbow).projectOnPlane(grip))
  const turn =
    2.12 -
    0.55 * ease(dt, -0.207, -0.1) +
    1.65 * ease(dt, -0.095, 0.024) +
    1.6 * ease(dt, 0.004, 0.12) +
    1.72 * ease(dt, 0.108, 0.35)
  for (const [i, arm] of arms.entries()) {
    const other = radial[1 - i].clone().applyAxisAngle(arm.grip, i ? turn : -turn)
    const help = 0.78 * (1 - ease(radial[i].length(), 0.09, 0.25))
    arm.radial = radial[i].clone().addScaledVector(other, help).normalize()
  }
}

// At most one additional pose is needed, only during the first step.
// Always take it at the last bat sample, including on backward seeks.
export function swingPose(play, actor, t, timing, base) {
  const { finish } = timing
  const last =
    t > finish && t < finish + releaseEnd ? pose(play, actor, finish, timing, base) : null
  return pose(play, actor, t, timing, base, last)
}

// Solve in a common space with the batter on +X, then mirror the whole rig.
function pose(play, actor, t, { launch, contact, finish }, base, last) {
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const local = (v) => new V(mirror * v.x, v.y, v.z)
  const run = gait(actor, t, finish + 0.13, { mirror, base })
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
  const unwind = ease(t, Math.max(launch + 0.025, contact - 0.105), contact + 0.092)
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
    ease(t, finish - 0.026, finish + 0.245),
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
  const bat = swingBat(play, actor, t)
  const knob = bat && local(bat.position)
  const grip = bat && local(new V(1, 0, 0).applyQuaternion(bat.rotation))
  const front = forward(chest)
  const pulling =
    ease(t, Math.min(launch - 0.034, contact - 0.114), contact - 0.061) *
    (1 - ease(t, contact - 0.052, contact + 0.032))
  const tilt = (0.075 * turn - 0.115 * rise) * (1 - exit)
  if (bat) {
    // Let the shoulders follow the handle on a low outside pitch.
    const offset = knob
      .clone()
      .addScaledVector(grip, 0.077)
      .sub(neck)
      .addScaledVector(across(chest), -0.201 * build)
    offset.z -= tilt
    const reach = 0.2 * ease(offset.length(), 0.684, 0.965)
    neck.addScaledVector(offset.normalize(), reach)
    pelvis.addScaledVector(offset, reach * 0.26)
    makeRoom(neck, pelvis, front, knob, grip, pulling, t < contact)
  } else if (last) {
    // Carry the finish with the advancing runner. The old handle
    // position is already behind him by the time both arms are free.
    const anchor = local(poseAt(actor.track, finish).position)
    const carried = last.neck.clone().sub(anchor).add(root)
    neck.lerp(carried, 1 - ease(t, finish, finish + 0.22))
  }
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
    if (!bat) {
      const hand = armDrive(neck, heading, side, step.stride, sprint, pace)
      const pole = forward(heading)
        .negate()
        .setZ(-1)
        .addScaledVector(across(heading), side * 0.54)
      const elbow = elbowAt(shoulder, hand, pole, stature)
      // The upper hand leaves first. Let the lower hand trail the finish.
      const release = ease(t - finish, lead ? 0.036 : 0, lead ? releaseEnd : 0.243)
      const arm = { shoulder, elbow, hand, release }
      if (last && release < 1) letGo(last, chest, neck, arm, side)
      arms.push(arm)
      continue
    }
    const hand = knob.clone().addScaledVector(grip, lead ? 0.077 : 0.177)
    shoulder.z += side * tilt
    // Allow a small amount of shoulder protraction on a fully extended
    // swing without relaxing the grip constraint.
    if (lead) {
      shoulder.addScaledVector(front, 0.073 * pulling)
      shoulder.z -= 0.051 * pulling
    }
    const span = hand.clone().sub(shoulder)
    shoulder.addScaledVector(span.clone().normalize(), 0.088 * ease(span.length(), 0.673, 0.875))
    const pole = across(chest)
      .multiplyScalar(side * 1.34)
      .addScaledVector(forward(chest), lead ? 0.51 : -0.54)
    pole.z = lead
      ? -1.35
      : -0.72 + stance.flare * setup - 1.38 * ease(t, launch - 0.078, contact - 0.035)
    if (lead)
      pole.lerp(
        front.clone().multiplyScalar(1.9).addScaledVector(across(chest), 0.77).setZ(-0.31),
        pulling,
      )
    if (!lead) pole.lerp(new V(0.82, 1.18, -0.82), ease(t, contact + 0.015, contact + 0.116))
    const elbow = elbowAt(shoulder, hand, pole, stature)
    // Bring the lead elbow up as the barrel loads. Turn the forearms
    // over in the finish, rotating about the shoulder-to-grip axis so
    // neither segment stretches and neither hand leaves its anchor.
    const dt = t - contact
    const roll =
      (lead ? -0.64 * (1 - ease(dt, -0.088, 0.038)) : 0) +
      (lead ? 0.55 : -0.42) * ease(dt, 0.02, 0.158)
    const axis = hand.clone().sub(shoulder).normalize()
    elbow.sub(shoulder).applyAxisAngle(axis, roll).add(shoulder)
    arms.push({ shoulder, elbow, hand, grip, release: 0 })
  }
  if (bat) wrap(arms, t - contact)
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
