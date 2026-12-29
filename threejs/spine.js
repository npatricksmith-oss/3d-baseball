// How a man's back bends between his belt and his neck. Every pose gives the two
// ends. Here the pelvis takes its part of the lean and the rest is spread over
// the back, most of it in the loin and least between the shoulder blades, as in
// a real spine (MOTION-REFERENCES.md, "The back and the build").
import { Euler, Quaternion, Vector3 as V } from 'three'
import { clamp, forward, sideOf } from './axes.js'

const UP = new V(0, 0, 1)
// The pelvis's part of a lean forward: three tenths of a small one and nearly four tenths
// of a deep one, because the loin goes first and the hips later (MOTION-REFERENCES.md).
const PELVIS = 0.28, DEEPER = 0.06, MOST = 0.6
// Leaning back, a spine gives this much at the most. The pelvis has the rest.
const ARCH = 0.38
// How far the chest leans past the line from belt to neck, as a share of the
// bend from the pelvis to that line: forward or back, and to the side. The
// shoulders are square to that line, so it is little to the side.
const PAST = 0.7, PAST_SIDE = 0.2
// How far the pelvis and the chest hold their own direction along the curve.
const LOIN = 0.27, RIBS = 0.3
// A back is not straight in a man who stands straight. The ribs are round to the back and
// the loin is hollow, and both stay as he bends (MOTION-REFERENCES.md). Radians on the
// skin of an athlete, how much of it the cloth shows, and where one goes over into the other.
const ROUND = 0.77, HOLLOW = 0.49
const SHOWS = 0.35, TURNS = 0.5
const TIPS = TURNS * HOLLOW / 2 + (1 - TURNS) * (HOLLOW - ROUND / 2)
// The lean of the back at `u` against a straight one, forward is more than 0, and how far
// it is behind that line, for each metre of its length.
export function resting(u) {
  const v = Math.max(0, u - TURNS), w = Math.min(u, TURNS)
  const lean = TIPS - HOLLOW * w / TURNS + ROUND * v / (1 - TURNS)
  const ahead = TIPS * u - HOLLOW * (w * w / 2 / TURNS + v) + ROUND * v * v / 2 / (1 - TURNS)
  return { lean: SHOWS * lean, behind: -SHOWS * ahead }
}

// How far the pelvis tips forward: what the pose asks for, or more if his back
// leans further than that.
export function pelvisPitch(p) {
  const own = p.hipPitch ?? 0.15 * (p.stride ?? 0)
  const back = p.neck.clone().sub(p.pelvis)
  const lean = Math.atan2(back.dot(forward(p.hips)), Math.max(0, back.z))
  if (lean <= 0) return own + lean + Math.min(-0.6 * lean, ARCH)
  const part = lean * Math.min(MOST, PELVIS + DEEPER * lean)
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
    const { lean, behind } = resting(u)
    point.addScaledVector(right.clone().cross(up), behind * length)
    up.applyAxisAngle(right, -lean)
    return { point, up, right, back: right.clone().cross(up), stretch }
  }
}

// How much of the tilt of the line of the shoulders is in the ribs, the most that they take
// (radians), and the tilt from which they take it: a man who stands has none.
const SHOULDER_ROLL = 0.65, ROLL_MOST = 0.3, ROLL_FROM = 0.04, ROLL_FULL = 0.14

// The top of the back with the lean of the ribs to the side. A man who throws has one
// shoulder high: the line of his shoulders is not square to his back. Most of that is in his
// ribs, which lean to the side below the neck, and the rest is the shoulder, which goes up on
// the ribs. `caps` are the two shoulders, left first (MOTION-REFERENCES.md, "Shoulders in a
// throw").
export function chestTop(curve, caps) {
  const place = curve(1)
  const tilt = Math.asin(clamp(caps[1].clone().sub(caps[0]).normalize().dot(place.up), -1, 1))
  const full = clamp((Math.abs(tilt) - ROLL_FROM) / (ROLL_FULL - ROLL_FROM), 0, 1)
  const roll = clamp(SHOULDER_ROLL * tilt * full * full * (3 - 2 * full), -ROLL_MOST, ROLL_MOST)
  if (roll) {
    place.up.applyAxisAngle(place.back, roll)
    place.right.applyAxisAngle(place.back, roll)
  }
  return place
}
