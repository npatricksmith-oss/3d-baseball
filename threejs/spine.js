// How a man's back bends between his belt and his neck. Every pose gives the two
// ends. Here the pelvis takes its part of the lean and the rest is spread over
// the back, most of it in the loin and least between the shoulder blades, as in
// a real spine (MOTION-REFERENCES.md, "The back and the build").
import { Euler, Quaternion, Vector3 as V } from 'three'
import { clamp, forward, sideOf } from './axes.js'

const UP = new V(0, 0, 1)
// The pelvis's part of a lean forward. A man who bends over a ball bends his
// knees too, so it is more than the 0.4 of a man who touches his toes.
const PELVIS = 0.54
// Leaning back, a spine gives this much at the most. The pelvis has the rest.
const ARCH = 0.38
// How far the chest leans past the line from belt to neck, as a share of the
// bend from the pelvis to that line: forward or back, and to the side. The
// shoulders are square to that line, so it is little to the side.
const PAST = 0.7, PAST_SIDE = 0.2
// How far the pelvis and the chest hold their own direction along the curve.
const LOIN = 0.27, RIBS = 0.4

// How far the pelvis tips forward: what the pose asks for, or more if his back
// leans further than that.
export function pelvisPitch(p) {
  const own = p.hipPitch ?? 0.15 * (p.stride ?? 0)
  const back = p.neck.clone().sub(p.pelvis)
  const lean = Math.atan2(back.dot(forward(p.hips)), Math.max(0, back.z))
  if (lean <= 0) return own + lean + Math.min(-0.6 * lean, ARCH)
  // A hip closes only so far, and in the deepest bends the thigh is up already.
  const part = PELVIS * lean * (1 - 0.1 * lean)
  // The larger of the two, without a corner where they cross.
  return Math.max(own, part) + 0.5 * (Math.hypot(own - part, 0.02) - Math.abs(own - part)) * Math.min(1, lean / 0.1)
}

// The pelvis's own frame: X to his back, Y to his right, Z up.
export function pelvisTurn(p) {
  const belt = p.legs[1].hip.clone().sub(p.legs[0].hip)
  // (In a dive the roll of the whole body has that.)
  const tilt = Math.atan2(belt.z, Math.hypot(belt.x, belt.y)) * (1 - (p.prone ?? 0))
  const turned = new Quaternion().setFromEuler(new Euler(tilt, -pelvisPitch(p), -p.hips, 'ZYX'))
  if (p.roll) turned.premultiply(new Quaternion().setFromAxisAngle(p.neck.clone().sub(p.pelvis).normalize(), p.roll))
  return turned
}

// The curve from a point at the belt to the neck. `at(u)` is a point on it with
// the directions there, and `stretch`, metres of curve for each 1 of `u`.
export function backCurve(p, from = p.pelvis, turned = pelvisTurn(p)) {
  const chord = p.neck.clone().sub(from)
  const length = chord.length()
  const line = chord.clone().normalize()
  const low = UP.clone().applyQuaternion(turned)
  const chest = sideOf(p, p.chest)
  const past = line.clone().sub(low)
  const aside = past.dot(chest)
  past.multiplyScalar(PAST).addScaledVector(chest, (PAST_SIDE - PAST) * aside)
  const high = line.clone().add(past).normalize()
  const hip = new V(0, 1, 0).applyQuaternion(turned)
  const ends = [from, from.clone().addScaledVector(low, LOIN * length), p.neck.clone().addScaledVector(high, -RIBS * length), p.neck]
  return (u) => {
    const v = 1 - u
    const mix = (list, ...w) => list.reduce((sum, q, i) => sum.addScaledVector(q, w[i]), new V())
    const point = mix(ends, v * v * v, 3 * v * v * u, 3 * v * u * u, u * u * u)
    const along = mix(ends, -3 * v * v, 3 * v * v - 6 * v * u, 6 * v * u - 3 * u * u, 3 * u * u)
    const stretch = along.length()
    const up = along.normalize()
    // The turn of the ribs over the hips, spread up the back.
    const right = hip.clone().lerp(chest, clamp((u - 0.05) / 0.75, 0, 1))
    right.addScaledVector(up, -right.dot(up)).normalize()
    return { point, up, right, back: right.clone().cross(up), stretch }
  }
}
