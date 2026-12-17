import { Vector3 as V, MathUtils } from 'three'
import { poseAt, batAt } from './tracks.js'

const ease = MathUtils.smoothstep
const forward = (a) => new V(-Math.cos(a), Math.sin(a), 0)
const across = (a) => new V(Math.sin(a), Math.cos(a), 0)

// In-play pitches have two ball knots at the collision. Look for the first rapid knob descent
// in the last 220 ms, excluding the earlier, slower bat waggle.
export function swingTiming(play) {
  const contact = play.ball.find(
    ([t], i) => i && t === play.ball[i - 1][0],
  )?.[0]
  if (contact == null || play.bat.length < 2) return null
  let launch = contact - 0.15
  for (let i = 1; i < play.bat.length; i++) {
    const [t, knob] = play.bat[i],
      [prev, before] = play.bat[i - 1]
    if (t >= contact) break
    if (
      t > contact - 0.22 &&
      t > prev &&
      (before[2] - knob[2]) / (t - prev) > 0.65
    ) {
      launch = prev
      break
    }
  }
  return { launch, contact, finish: play.bat.at(-1)[0] }
}

// Project a bend direction onto the plane normal to the limb. Soften the
// last few cm of extension to avoid locking the elbow at maximum reach.
export function joint(a, b, pole, length) {
  const axis = b.clone().sub(a)
  const half = axis.length() / 2
  axis.normalize()
  pole.addScaledVector(axis, -pole.dot(axis)).normalize()
  const bend = Math.sqrt(Math.max(0.0016, length ** 2 - half ** 2))
  return a.clone().lerp(b, 0.5).addScaledVector(pole, bend)
}

// Solve in a common space with the batter on +X, then mirror the whole rig.
export function swingPose(play, actor, t, { launch, contact, finish }) {
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const local = (v) => new V(mirror * v.x, v.y, v.z)
  const root = local(poseAt(actor.track, t).position)
  const start = local(poseAt(actor.track, 0).position)
  const load = ease(t, 0, launch - 0.09)
  const stride = ease(t, launch - 0.13, launch - 0.012)
  const turn = ease(t, launch - 0.035, contact + 0.06)
  const unwind = ease(t, launch + 0.025, contact + 0.115)
  const rise = ease(t, contact, finish)
  const exit = ease(t, finish - 0.09, finish + 0.19)
  const motion = (at) => poseAt(actor.track, at + 0.03).position.sub(
    poseAt(actor.track, at - 0.03).position,
  )
  const delta = motion(t)
  const pace = Math.min(1, delta.length() / 0.36)
  const direction = (delta) =>
    delta.lengthSq() > 1e-10
      ? Math.atan2(delta.y, -mirror * delta.x)
      : Math.atan2(1, -mirror)
  const heading = direction(delta)
  // Start the rear leg first. Sample each support point once in replay
  // space, so the body advances over a stationary foot even on a seek.
  const beat = Math.PI / 18
  const first = finish + 0.13
  const step = (t - first) * 18 - Math.PI / 2
  // Limit the distance covered during stance as the runner accelerates.
  function supportTime(at) {
    const speed = motion(at).length() / 0.06
    return Math.min(0.145, 0.82 / Math.max(speed, 1))
  }
  function footprint(at, side) {
    const center = local(poseAt(actor.track, at + supportTime(at) / 2).position)
    return center.addScaledVector(across(direction(motion(at))), side * 0.103).setZ(0.092)
  }
  const hips = MathUtils.lerp(
    0.08 - 0.31 * load + 2.14 * turn,
    heading + 0.14 * Math.sin(step) * pace,
    exit,
  )
  const chest = MathUtils.lerp(
    -0.04 - 0.29 * load + 2.35 * unwind + 0.37 * rise,
    heading - 0.2 * Math.sin(step) * pace,
    exit,
  )
  // Drive low out of the box, then rise as the first strides lengthen.
  const drive = ease(t, contact + .085, finish + .16) * (1 - ease(t, finish + .22, finish + .85))
  const pelvis = root
    .clone()
    .add(
      new V(
        0,
        (-0.085 * load +
          0.22 * stride -
          0.065 * ease(t, contact + 0.03, contact + 0.16)) *
          (1 - exit),
        0.91 - .088 * drive -
          0.08 * load +
          0.035 * stride +
          0.045 * rise +
          0.036 * pace * Math.cos(step * 2),
      ),
    )
  const neck = pelvis.clone().add(
    new V(-0.09, 0.02, 0.51 - 0.045 * turn + 0.075 * rise).lerp(
      forward(heading)
        .multiplyScalar(0.19 * pace)
        .setZ(0.5),
      exit,
    ),
  )
  neck.addScaledVector(forward(heading), .16 * drive)
  neck.z -= .065 * drive
  const bat = batAt(play.bat, Math.min(t, finish))
  const legs = [],
    arms = []
  for (const side of [-1, 1]) {
    const lead = side === 1
    const hip = pelvis.clone().addScaledVector(across(hips), side * 0.118)
    const phase = side * Math.sin(step)
    const landing = first + (lead ? beat : 0)
    const cycle = Math.floor((t - landing) / (2 * beat))
    const last = landing + cycle * 2 * beat
    const initial = t < landing
    const off = initial ? landing - 0.21 : last + supportTime(last)
    const next = initial ? landing : last + 2 * beat
    const travel = ease(t, off, next)
    const lift = Math.sin(Math.PI * travel)
    let toe = lead ? 0.22 + 0.4 * stride : 1.38 * turn
    let heel = lead ? 0 : turn * 0.61
    const ankle = start.clone()
    if (lead) {
      ankle.add(new V(
        0.035 * stride,
        0.24 - 0.065 * load + 0.295 * stride,
        0.092 + 0.16 * Math.sin(Math.PI * ease(t, launch - 0.21, launch - 0.012)),
      ))
    } else {
      // Rotate around the ball of the shoe while lifting the back heel.
      ankle.add(new V(-0.13, -0.30, 0.092 * Math.cos(heel) + 0.13 * Math.sin(heel)))
      ankle.addScaledVector(forward(toe), -0.13 * Math.cos(heel) + 0.092 * Math.sin(heel))
    }
    if (!initial) ankle.copy(footprint(last, side))
    if (t > off) ankle.lerp(footprint(next, side), travel)
    ankle.z += (initial ? 0.145 : 0.24 * pace) * lift
    toe = MathUtils.lerp(initial ? toe : direction(motion(last)), direction(motion(next)), travel)
    heel = (initial ? heel * (1 - travel) : 0) + lift * 0.65 * pace
    const knee = joint(
      hip,
      ankle,
      forward(toe).addScaledVector(across(toe), side * 0.15),
      0.45,
    )
    legs.push({
      hip,
      knee,
      ankle,
      toe,
      heel,
    })

    const shoulder = neck.clone().addScaledVector(across(chest), side * 0.202)
    shoulder.z += side * (0.075 * turn - 0.115 * rise) * (1 - exit)
    const hand = local(
      new V(lead ? 0.077 : 0.177, 0, 0)
        .applyQuaternion(bat.rotation)
        .add(bat.position),
    )
    const pump = neck
      .clone()
      .addScaledVector(across(heading), side * 0.255)
      .addScaledVector(forward(heading), 0.14 - 0.36 * phase * pace)
    pump.z -= 0.36 + 0.17 * phase * pace
    const release = ease(t, finish, finish + 0.23)
    hand
      .lerp(pump, release)
      .addScaledVector(
        across(heading),
        side * 0.12 * Math.sin(Math.PI * release),
      )
      .addScaledVector(
        forward(heading),
        0.17 * Math.sin(Math.PI * release),
      )
    const pole = across(chest)
      .multiplyScalar(side)
      .addScaledVector(forward(chest), lead ? 0.9 : -0.6)
    pole.z = lead ? -1.35 : -0.35 - 1.4 * ease(t, launch, contact)
    if (!lead)
      pole.lerp(
        new V(-0.4, 1.6, -0.15),
        ease(t, contact + 0.015, contact + 0.1),
      )
    pole.lerp(
      forward(heading)
        .negate()
        .setZ(-1)
        .addScaledVector(across(heading), lead ? 0.32 : -1.05),
      exit,
    )
    arms.push({ shoulder, elbow: joint(shoulder, hand, pole, 0.337), hand })
  }
  return {
    mirror,
    pelvis,
    neck,
    hips,
    chest,
    legs,
    arms,
    head: MathUtils.lerp(1.32 + 0.28 * turn + 0.24 * rise, heading, ease(t, finish + .04, finish + .38)),
  }
}
