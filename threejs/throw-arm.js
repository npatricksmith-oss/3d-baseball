// The throwing arm of a fielder in an overhand throw, as angles at the shoulder
// and the elbow measured from the chest. The order and the timing follow motion
// capture of a baseball throw (subject 124 of the CMU database, mocap.cs.cmu.edu)
// and measured throws: see MOTION-REFERENCES.md. The elbow comes up first, the
// forearm lays back as the chest turns, then the elbow straightens and the
// forearm turns over, all in the last 0.04 s before the release.
import { Vector3 as V } from 'three'
import { across, ease, forward, lerp } from './axes.js'
import { curve } from './kinetics.js'

const deg = Math.PI / 180
// Seconds from the release, then degrees: the upper arm from straight down (90
// is level), the upper arm ahead of the line of the shoulders, the forearm laid
// back (0 forward, 90 up, 180 back) and the bend of the elbow.
const ACTION = [
  [-0.4, 24, 18, 12, 112],
  [-0.31, 40, 2, 20, 98],
  [-0.24, 63, -17, 36, 78],
  [-0.18, 84, -23, 64, 76],
  [-0.13, 95, -20, 86, 86],
  [-0.09, 99, -11, 112, 96],
  [-0.062, 101, 1, 150, 97],
  [-0.042, 102, 12, 167, 87],
  [-0.028, 102, 18, 162, 70],
  [-0.014, 101, 22, 143, 48],
  [0, 100, 24, 115, 30],
  [0.017, 99, 30, 64, 24],
  [0.035, 97, 42, 24, 30],
  [0.07, 91, 66, 10, 34],
  [0.12, 77, 90, 18, 34],
  [0.18, 61, 102, 26, 36],
  [0.28, 42, 98, 24, 48],
  [0.42, 27, 70, 18, 44],
]

// With time and a long way to throw, the arm makes a longer way round. The hand
// goes down past the hip and back, the elbow opens until the arm is almost
// straight behind him, and only then does the forearm come up. It is long when
// he is turned the most, just before his hips and chest unwind. Read frame by
// frame from outfielders' throws: see MOTION-REFERENCES.md.
const LONG = [
  [-0.56, 14, 42, 4, 122],
  [-0.49, 12, 34, 2, 108],
  [-0.42, 8, 18, 2, 70],
  [-0.365, 7, 2, 4, 34],
  [-0.32, 11, -16, 12, 16],
  [-0.28, 31, -28, 26, 11],
  [-0.24, 56, -33, 46, 11],
  [-0.2, 81, -34, 70, 18],
  [-0.17, 91, -30, 82, 38],
  [-0.145, 96, -23, 88, 62],
  [-0.12, 98, -18, 97, 83],
  [-0.09, 99, -11, 112, 96],
]
// A catcher has no time for either. The ball goes from his chest straight up to
// his ear, with the elbow bent and the hand never far behind his mask. Read from
// a slow replay of a throw to second: see MOTION-REFERENCES.md.
const QUICK = [
  [-0.42, 34, 26, 58, 128],
  [-0.34, 52, 8, 78, 126],
  [-0.26, 74, -8, 92, 128],
  [-0.19, 90, -16, 99, 121],
  [-0.14, 98, -12, 106, 126],
  [-0.09, 105, -5, 124, 127],
  [-0.062, 105, 3, 150, 116],
  [-0.042, 102, 12, 167, 92],
  [-0.028, 102, 18, 162, 70],
]
// They join where the forearm is up.
const JOIN = [-0.11, -0.09]
// A catcher keeps the ball by his ear longer.
const LATE_JOIN = [-0.046, -0.028]

// A soft throw takes the arm along the same way, slower and with less layback.
const SLOWEST = 1.7

// How each man loads: `own` is -1 for a high elbow with the hand well up and 1
// for a low, short arm. It is gone before the arm comes through.
const LOAD = [-8, -24, 10] // upper arm, forearm, bend, in degrees

// An infielder's arm is shorter through the ball: the elbow stays level with
// his shoulders, still bent as he lets go, and the hand passes beside his cap
// and not over it. On the way up the hand stays near his head too.
const SHORT = [-14, 34, 24] // upper arm, bend at the release, bend on the way up, in degrees

// From lower than the first height the arm drops as well: 1 at the second. In
// metres for a man of ordinary size.
const SLOT = [1.75, 0.95]
const DROPPED = [-26, 22] // upper arm, bend on the way up, in degrees
export const slotOf = (height, stature) => Math.min(1, Math.max(0, (SLOT[0] * stature - height) / ((SLOT[0] - SLOT[1]) * stature)))

function reach(release, { shoulder, spine, chest, side, length, own = 0, short = 0, long = 0, quick = 0, slot = 0 }, hard) {
  const slow = 1 + (SLOWEST - 1) * (1 - hard)
  const load = own * ease(release / slow, -0.4, -0.24) * (1 - ease(release / slow, -0.14, -0.05))
  const wide = long * (1 - ease(release / slow, ...JOIN))
  const angles = curve(release / slow, ACTION)
  if (wide) curve(release / slow, LONG).forEach((a, i) => (angles[i] = lerp(angles[i], a, wide)))
  const near = quick * (1 - ease(release / slow, ...LATE_JOIN))
  if (near) curve(release / slow, QUICK).forEach((a, i) => (angles[i] = lerp(angles[i], a, near)))
  const lower = ease(release, -0.34, -0.2) * (1 - ease(release, 0.03, 0.16))
  const low = short * lower
  const bent = short * (0.3 + 0.7 * hard) * ease(release / slow, -0.075, -0.03) * (1 - ease(release / slow, -0.025, 0.018))
  const folded = short * (1 - quick) * ease(release, -0.36, -0.22) * (1 - ease(release, -0.09, -0.05))
  const [raise, ahead, laid, bend] = [
    angles[0] + LOAD[0] * load + SHORT[0] * low + DROPPED[0] * slot * lower,
    angles[1],
    angles[2] + LOAD[1] * load,
    angles[3] + LOAD[2] * load + SHORT[1] * bent + (SHORT[2] + DROPPED[1] * slot) * folded,
  ].map((a) => a * deg)
  const back = laid - 0.35 * (1 - hard) * Math.max(0, laid - 115 * deg)
  const up = spine.clone().normalize()
  const front = forward(chest)
  front.addScaledVector(up, -front.dot(up)).normalize()
  const out = up.clone().cross(front)
  if (out.dot(across(chest)) * side < 0) out.negate()
  const level = out.clone().multiplyScalar(Math.cos(ahead)).addScaledVector(front, Math.sin(ahead))
  const upper = level.clone().multiplyScalar(Math.sin(raise)).addScaledVector(up, -Math.cos(raise))
  // Forward and up at the elbow, square to the upper arm.
  const on = front.clone().multiplyScalar(Math.cos(ahead)).addScaledVector(out, -Math.sin(ahead))
  const over = level.multiplyScalar(Math.cos(raise)).addScaledVector(up, Math.sin(raise))
  const fore = upper.clone().multiplyScalar(Math.cos(bend))
    .addScaledVector(on, Math.sin(bend) * Math.cos(back))
    .addScaledVector(over, Math.sin(bend) * Math.sin(back))
  const elbow = shoulder.clone().addScaledVector(upper, length)
  return { elbow, hand: elbow.clone().addScaledVector(fore, length) }
}

// Where the hand is at the release if nothing corrects it.
export const freeHand = (body, hard = 1) => reach(0, body, hard).hand

// `body(at)` is { shoulder, spine, chest, side, length } at a time from the
// release. The ball leaves the hand at `ball`: a small correction, gone soon
// before and after, takes the hand there.
// `hard` is 0 for a lob and 1 for a throw across the diamond.
export function throwingArm(release, body, atRelease, ball, hard = 1) {
  const now = reach(release, body, hard)
  const off = ball.clone().sub(freeHand(atRelease, hard))
  const share = release < 0 ? ease(release, -0.07, 0) : 1 - ease(release, 0.02, 0.16)
  const { hand, elbow } = now
  const open = hand.distanceTo(body.shoulder)
  hand.addScaledVector(off, share)
  elbow.addScaledVector(off, 0.3 * share)
  const span = hand.clone().sub(body.shoulder)
  // The arm goes on straightening through the ball. It does not fold as the
  // correction goes.
  span.setLength(lerp(span.length(), Math.max(span.length(), open), ease(release, 0, 0.02)))
  hand.copy(body.shoulder).add(span.clampLength(0, 1.97 * body.length))
  return { hand, pole: elbow.sub(body.shoulder.clone().lerp(hand, 0.5)), off: off.length() }
}
