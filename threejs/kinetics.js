import { carryWeight } from './locomotion.js'
import { ease, forward } from './axes.js'

// Unit mass, seconds. The defaults give critical damping (c = 2 sqrt(k)).
// Edit here and reload so cached footprints and arm plans use the same tuning.
export const motionConfig = {
  stiffness: 100,
  damping: 20,
  phaseLagMs: 60,
  leanFactor: 1,
}

export const phaseLag = () => motionConfig.phaseLagMs / 1000

// Closed-form step response from rest, independent of render history.
// Limit an underdamped response to the target: only the free limbs
// should overshoot, never a planted shoe or a hand gripping the bat.
function response(t) {
  const { stiffness, damping } = motionConfig
  const a = damping / 2
  const d = a * a - stiffness
  if (Math.abs(d) < 1e-6) return 1 - (1 + a * t) * Math.exp(-a * t)
  const w = Math.sqrt(Math.abs(d))
  if (d < 0) {
    t = Math.min(t, Math.PI / w)
    return Math.min(1, 1 - Math.exp(-a * t) * (Math.cos(w * t) + a / w * Math.sin(w * t)))
  }
  return 1 - ((a + w) * Math.exp((w - a) * t) - (a - w) * Math.exp((-w - a) * t)) / (2 * w)
}

// Fit the spring to a fixed replay window. Blend out the small residual
// with smoothstep so both endpoints have zero angular velocity.
export function spring(t, start, end) {
  if (t <= start) return 0
  if (t >= end) return 1
  const x = response(t - start)
  return x + (1 - x) * ease(t, start, end)
}

// Look ahead one loading step. The second difference of ground position
// includes sideways acceleration even on a constant-speed cut. Ignore Z.
export function weightShift(center, t) {
  const h = 0.16
  const now = center(t)
  const next = center(t + h)
  const before = center(t - h)
  const acceleration = next.clone().add(before).addScaledVector(now, -2).setZ(0)
    .divideScalar(h * h).clampLength(0, 9)
  const push = center(t + 2 * h).sub(next).setZ(0)
  const incoming = now.clone().sub(before).setZ(0)
  const change = push.clone().sub(incoming)
  // Load for a launch or a cut, not for the entire acceleration ramp.
  const start = (1 - ease(incoming.length() / h, 0.2, 1.8)) * ease(push.length() / h, 0.25, 1.6)
  // Sample the same loss of momentum once at the plant and again
  // a step later. This also works on a replay ending in a hard stop.
  const brake = ease((incoming.length() - push.length()) / h, 0.65, 3.7)
  const settle = (1 - ease(incoming.length() / h, 0.15, 1.4)) *
    ease(before.clone().sub(center(t - 2 * h)).setZ(0).length() / h, 0.65, 3.7)
  const pivot = ease(incoming.length() / h, 0.5, 2) * ease(push.length() / h, 0.5, 2) *
    ease(1 - incoming.normalize().dot(push.normalize()), 0.06, 0.85)
  const load = Math.max(start, pivot)
  const tilt = acceleration.multiplyScalar(0.004).addScaledVector(change.normalize(), 0.035 * load)
  return { brake, settle, dip: 0.032 * load, tilt: tilt.multiplyScalar(motionConfig.leanFactor) }
}

// Shift the centre of mass before solving the legs. The horizontal tilt
// is in replay space, including the mirrored batter's box.
export function loadStride(run, pelvis, neck, heading, weight) {
  if (!weight) return
  const { dip, tilt } = run.shift
  const spine = neck.clone().sub(pelvis)
  const length = spine.length()
  pelvis.z -= dip * weight
  neck.copy(pelvis).add(spine.addScaledVector(tilt, weight).setLength(length))
  carryWeight(run, neck, heading, weight * (1 - run.shuffle))
  run.hipPitch += 0.45 * weight * tilt.dot(forward(heading))
}

// The free hand and gaze continue past the finish, then settle.
export function followThrough(release) {
  const start = 0.08 + phaseLag()
  return spring(release, start, start + 0.12) * (1 - ease(release, start + 0.12, start + 0.32))
}

// Keys are [time, ...values]. Between keys the curve is a cubic with
// tangents from the neighbouring keys, flattened at turning points.
export function curve(t, keys) {
  const n = keys.length
  if (t <= keys[0][0]) return keys[0].slice(1)
  if (t >= keys[n - 1][0]) return keys[n - 1].slice(1)
  let i = 1
  while (keys[i][0] <= t) i++
  const a = keys[i - 1],
    b = keys[i]
  const h = b[0] - a[0],
    u = (t - a[0]) / h
  const slope = (k, j) => {
    const p = keys[k - 1],
      q = keys[k],
      r = keys[k + 1]
    if (!p || !r) return 0
    if ((q[j] - p[j]) * (r[j] - q[j]) <= 0) return 0
    return (r[j] - p[j]) / (r[0] - p[0])
  }
  const h00 = 2 * u ** 3 - 3 * u * u + 1,
    h10 = u ** 3 - 2 * u * u + u,
    h01 = -2 * u ** 3 + 3 * u * u,
    h11 = u ** 3 - u * u
  return a
    .slice(1)
    .map(
      (_, j) =>
        h00 * a[j + 1] + h10 * h * slope(i - 1, j + 1) + h01 * b[j + 1] + h11 * h * slope(i, j + 1),
    )
}
