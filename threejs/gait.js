// All step times come from the immutable root track. A seek chooses the
// same support foot even when the viewer skips a whole stride.
import { across, clamp, course, ease, forward, lerp, point, turn } from './motion.js'
import { poseAt } from './tracks.js'

const schedules = new WeakMap()
function speedAt(track, t) {
  const before = poseAt(track, t - 0.102).position
  return before.distanceTo(poseAt(track, t + 0.102).position) / 0.204
}

// Fit a support interval over each bag the runner actually crosses.
// Spread the time correction over several strides without moving the root.
function timeBagSteps(track, steps, base) {
  const d = base / Math.SQRT2
  for (const [x, y] of [
    [d, d],
    [0, 2 * d],
    [-d, d],
  ]) {
    for (let i = 1; i < track.length; i++) {
      const [start, a] = track[i - 1]
      const [end, b] = track[i]
      const dx = b[0] - a[0],
        dy = b[1] - a[1]
      const length2 = dx * dx + dy * dy
      if (length2 < 0.0001 || end <= start) continue
      const u = ((x - a[0]) * dx + (y - a[1]) * dy) / length2
      if (u < 0 || u > 1 || Math.hypot(a[0] + u * dx - x, a[1] + u * dy - y) > 0.14) continue
      const at = lerp(start, end, u)
      const speed = speedAt(track, at)
      if (speed < 2.2) continue
      const plant = at - 0.36 / speed
      const k = steps.reduce(
        (best, t, j) => (Math.abs(plant - t) < Math.abs(plant - steps[best]) ? j : best),
        0,
      )
      if (k < 5) continue
      const shift = plant - steps[k]
      for (let j = Math.max(2, k - 6); j < steps.length; j++)
        steps[j] += shift * ease(j, Math.max(1, k - 7), k)
      break
    }
  }
}

function schedule(track, first, base) {
  const cached = schedules.get(track)
  if (cached?.first === first && cached.base === base) return cached.steps
  const steps = [first]
  // Two quick steps out of the box. Then lengthen the stride as the runner
  // gets upright. At a jog, each shoe spends longer on the ground.
  while (steps.at(-1) < track.at(-1)[0] + 1 || steps.length < 4) {
    const t = steps.at(-1)
    const speed = speedAt(track, t + 0.12)
    const beat = lerp(0.317, 0.213, ease(speed, 0.6, 7.9))
    steps.push(t + lerp(Math.PI / 18, beat, ease(t - first, 0, 0.63)))
  }
  if (base) timeBagSteps(track, steps, base)
  schedules.set(track, { first, steps, base })
  return steps
}

export function gait(actor, t, first, mirror = 1, base) {
  const { track } = actor
  const speed = speedAt(track, t)
  const pace = ease(speed, 0, 2.2)
  const sprint = clamp(speed / 8, 0, 1)
  const drive = clamp((speedAt(track, t + 0.21) - speedAt(track, t - 0.21)) / 3, -1, 1)
  const direction = (at) => {
    const a = course(track, at, actor.fielding ? 0.2 : 0.486)?.heading ?? Math.PI * 0.75
    return mirror === 1 ? a : Math.PI - a
  }
  const center = (at) => {
    const v = poseAt(track, at).position
    v.x *= mirror
    return v
  }
  const root = center(t)
  const heading = direction(t)
  const bend = Math.sin(direction(t + 0.28) - direction(t - 0.28)) * sprint
  const bank = clamp(bend * 0.39, -0.17, 0.17)
  const steps = schedule(track, first, base)
  let index = steps.findLastIndex((at) => at <= t)
  index = Math.max(0, Math.min(index, steps.length - 3))
  const beat = steps[index + 1] - steps[index]
  const phase = index + clamp((t - steps[index]) / beat, -1, 1)
  const swing = Math.cos(Math.PI * (phase + 0.21))
  const bob = -0.033 * sprint * Math.cos(2 * Math.PI * (phase - 0.23))

  function footprint(at, side) {
    const speed = speedAt(track, at)
    const walk = 1 - ease(speed, 1.1, 2.64)
    const hold = Math.min(
      lerp(0.137, 0.392, ease(at - first, 0.22, 0.95)),
      clamp(0.646 / Math.max(1, speed), 0.082, 0.26 + 0.132 * walk),
    )
    const mid = at + hold / 2
    const facing = direction(mid)
    const settling = speedAt(track, mid)
    const toe = facing + side * 0.13 * (1 - ease(settling, 1.2, 5))
    const width = lerp(0.159, 0.082, ease(settling, 0.5, 5))
    const ankle = point(
      center(mid),
      facing,
      side * width,
      side * 0.063 * (1 - ease(settling, 1.1, 2.64)),
      0.092,
    )
    return { ankle, toe, hold }
  }

  function foot(side) {
    const lead = side > 0
    const i = index - (index % 2 === Number(lead) ? 0 : 1)
    const initial = t < steps[Number(lead)]
    const next = steps[initial ? Number(lead) : i + 2]
    const from = initial ? null : footprint(steps[i], side)
    const to = footprint(next, side)
    const off = initial ? next - 0.21 : steps[i] + from.hold
    const u = clamp((t - off) / (next - off), 0, 1)
    const travel = ease(u, 0, 1)
    const stride = -side * swing
    if (initial) return { ...to, initial, travel, stride, heel: 0 }

    if (u === 0) return { ...from, heel: 0, stride }

    // Fold the heel back early, bring the knee through, then reach out
    // and sweep the cleat back into a fixed footprint. During flight
    // measure reach from the moving hip, not the chord between prints.
    const lift = Math.sin(Math.PI * u)
    const recovery = Math.sin(Math.PI * (u + 0.17 * lift)) ** 2
    const flight = point(
      root,
      heading,
      side * 0.103,
      (0.125 + 0.295 * sprint) * -Math.cos(Math.PI * u),
      0.092 + (0.08 + 0.285 * sprint) * recovery + 0.135 * lift,
    )
    const ankle = from.ankle
      .clone()
      .lerp(flight, ease(u, 0, 0.185))
      .lerp(to.ankle, ease(u, 0.825, 1))
    const toe = turn(from.toe, to.toe, travel)
    const heel = (0.54 + 0.65 * sprint) * recovery + 0.31 * Math.sin(Math.PI * Math.min(1, 2 * u))

    // Keep a bend in the leg through toe-off and the sweep into contact.
    // A high running hip can otherwise pull the shin beyond full length.
    const span = ankle.clone().sub(root).dot(forward(heading))
    ankle.z += 0.07 * ease(Math.abs(span), 0.335, 0.53) * lift ** 0.5
    // At a walk the foot travels between fixed prints. Fade the arc
    // with the length of that step, even when the track ends abruptly.
    // Moving a planted foot toward the slowing hip makes it slide.
    const step = from.ankle.distanceTo(to.ankle)
    const walk = 1 - ease(step, 0.54, 1.17)
    let tilt = heel
    if (walk) {
      const turnAway = Math.abs(turn(from.toe, to.toe, 1) - from.toe)
      const liftStep = ease(step + turnAway * 0.12, 0, 0.28)
      const short = from.ankle.lerp(to.ankle, travel)
      short.addScaledVector(across(toe), side * 0.103 * lift * ease(turnAway, 0.52, 2))
      short.z += 0.102 * lift ** 2 * liftStep
      if (walk === 1) {
        ankle.copy(short)
        tilt = 0.258 * recovery * liftStep
      } else {
        ankle.lerp(short, walk)
        tilt = lerp(heel, 0.258 * recovery * liftStep, walk)
      }
    }
    ankle.z = Math.max(ankle.z, 0.092 * Math.cos(tilt) + 0.178 * Math.sin(tilt))
    return { ankle, toe, heel: tilt, stride }
  }
  return { root, heading, speed, pace, sprint, drive, bank, bob, swing, foot }
}

// Lift the cuff toward the sternum on the forward stroke and drive
// the elbow behind the ribs on the return. Let both arms hang at rest.
export function armDrive(neck, heading, side, stride, sprint, pace) {
  const hand = neck.clone()
  hand.addScaledVector(across(heading), side * (0.253 - 0.069 * Math.max(0, -stride) * sprint))
  hand.addScaledVector(forward(heading), 0.088 + pace * (0.075 - (0.23 + 0.156 * sprint) * stride))
  hand.z -= 0.56 - pace * (0.25 - 0.195 * stride)
  return hand
}
