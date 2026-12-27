// The throwing arm of a fielder in an overhand throw, as angles at the shoulder
// and the elbow measured from the chest. The order and the timing follow motion
// capture of a baseball throw (subject 124 of the CMU database, mocap.cs.cmu.edu)
// and measured throws: see MOTION-REFERENCES.md. The elbow comes up first, the
// forearm lays back as the chest turns, then the elbow straightens and the
// forearm turns over, all in the last 0.04 s before the release.
import { Vector3 as V } from 'three'
import { across, ease, forward, lerp } from './axes.js'
import { curve } from './kinetics.js'
import { ARM as SOFT, GLOVE as SOFT_GLOVE } from './easy-throw.js'
import { ARM as IN_THE_AIR, FOLLOW, GLOVE as OFF_GLOVE } from './jump-throw.js'
import { ARM, GLOVE, lowArm } from './run-throw.js'

const deg = Math.PI / 180
// Seconds from the release, then degrees: the upper arm from straight down (90
// is level), the upper arm ahead of the line of the shoulders, the forearm laid
// back (0 forward, 90 up, 180 back) and the bend of the elbow.
const ACTION = [
  [-0.4, 24, 18, 12, 112],
  [-0.31, 40, 2, 20, 98],
  [-0.24, 63, -17, 36, 78],
  [-0.18, 84, -23, 64, 76],
  [-0.13, 95, -21, 86, 96],
  [-0.09, 99, -14, 112, 112],
  [-0.062, 101, -4, 156, 108],
  [-0.042, 102, 5, 176, 94],
  [-0.028, 102, 10, 168, 73],
  [-0.014, 101, 13, 143, 48],
  [0, 100, 15, 115, 30],
  [0.017, 99, 23, 64, 24],
  [0.035, 88, 50, -2, 38],
  [0.075, 80, 72, -10, 28],
  [0.12, 68, 90, -6, 20],
  [0.19, 50, 114, 4, 26],
  [0.28, 35, 114, 14, 44],
  [0.42, 25, 74, 16, 44],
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
  [-0.24, 52, -33, 38, 11],
  [-0.2, 74, -34, 58, 16],
  [-0.17, 88, -31, 74, 42],
  [-0.145, 95, -26, 86, 80],
  [-0.12, 98, -20, 99, 108],
  [-0.09, 99, -14, 116, 118],
]
// An infielder with time to set himself makes a small circle of it: the hand drops
// from the glove past his back hip, still behind him when his front foot comes down,
// then goes up beside his ear in a tenth of a second. Read from side-on films of four
// infielders.
const ROUND = [
  [-0.5, 22, 30, 10, 116],
  [-0.42, 20, 0, -6, 80],
  [-0.36, 26, -26, -14, 50],
  [-0.3, 42, -40, -8, 42],
  [-0.24, 58, -42, 4, 50],
  [-0.19, 76, -38, 34, 70],
  [-0.155, 89, -32, 66, 94],
  [-0.125, 97, -22, 92, 110],
  [-0.09, 99, -14, 112, 112],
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
const SLOWEST = 1.8

// How each man loads: `own` is -1 for a high elbow with the hand well up and 1
// for a low, short arm. It is gone before the arm comes through.
const LOAD = [-8, -24, 10] // upper arm, forearm, bend, in degrees

// An infielder's arm is shorter through the ball: the elbow stays level with
// his shoulders, still bent as he lets go, and the hand passes beside his cap
// and not over it. On the way up the hand stays near his head too.
const SHORT = [-14, 22, 6] // upper arm, bend at the release, bend on the way up, in degrees

// From lower than the first height the arm drops as well: 1 at the second. In
// metres for a man of ordinary size.
const SLOT = [1.8, 0.95]
const DROPPED = [-26, 14] // upper arm, bend on the way up, in degrees
export const slotOf = (height, stature) => Math.min(1, Math.max(0, (SLOT[0] * stature - height) / ((SLOT[0] - SLOT[1]) * stature)))

// From well below his shoulder he does not reach down for it: he stands up as he unwinds,
// and his arm comes round beside him. The elbow leads at the height of his ribs, the forearm
// lies back level with it, and the hand passes his belt far out to the side and finishes
// across his chest. Read frame by frame from six MLB infielders: see MOTION-REFERENCES.md.
const SIDE = [
  [-0.42, 40, 4, -30, 84],
  [-0.36, 66, -14, -40, 92],
  [-0.3, 92, -24, -34, 100],
  [-0.24, 106, -27, 8, 112],
  [-0.19, 106, -25, 56, 121],
  [-0.155, 101, -22, 82, 122],
  [-0.125, 94, -17, 98, 120],
  [-0.09, 84, -11, 120, 98],
  [-0.055, 70, -6, 156, 66],
  [-0.036, 60, 6, 156, 38],
  [-0.017, 58, 18, 112, 22],
  [0, 62, 32, 46, 18],
  [0.02, 70, 58, 10, 18],
  [0.05, 78, 86, 10, 30],
  [0.1, 80, 106, 30, 48],
  [0.2, 64, 112, 28, 54],
  [0.32, 42, 110, 10, 46],
  [0.44, 24, 76, 16, 44],
]
// And one that leaves far above his cap: his arm is long then, and the ball away from his head.
export const highArm = (height, stature) => ease(height / stature, 1.68, 1.88)
// It opens as soon as it is laid back, a long line up and back from his shoulder, and is
// nearly straight when the ball leaves.
const HIGH = [
  [-0.11, 97, -17, 100, 110],
  [-0.085, 99, -13, 120, 104],
  [-0.06, 106, -8, 146, 78],
  [-0.042, 113, -2, 158, 50],
  [-0.028, 119, 5, 148, 34],
  [-0.014, 125, 13, 126, 20],
  [0, 128, 24, 98, 13],
  [0.017, 122, 40, 56, 14],
  [0.035, 106, 60, 8, 26],
  [0.075, 84, 80, 0, 38],
]
// The lowest ones leave at his belt: the elbow comes down closer to his ribs.
const LOWEST = [-20, 0, -24, 0]
// From a little below the shoulder the elbow is as high as the shoulder, not under it.
const HIGHEST = [22, 0, 8, 0]
// How much of a throw that is, from its slot: all of it below about 1.2 m.
export const sideArm = (slot) => ease(slot, 0.12, 0.42)

// A softer throw is slower through the ball. The way up to it takes as long as ever.
const paced = (release, hard) => {
  const slow = 1 + (SLOWEST - 1) * (1 - hard)
  return release < JOIN[1] * slow ? release - JOIN[1] * (slow - 1) : release / slow
}

// After the hardest throws an infielder's arm goes on, long, down past his other knee. After softer
// ones it stays nearer to him (upper arm and bend, in degrees).
const PAST = [-14, -12]

function reach(release, { after = 0, shoulder, spine, chest, side, length, soft = 0, own = 0, short = 0, long = 0, quick = 0, slot = 0, round = 0, runs = 0, high = 0, leaps = false }, hard) {
  // On film an infielder's arm takes a little longer to come down past his chest.
  const at = paced(release, hard) * (1 - lerp(0.58, 0.34, after) * short * !leaps * ease(release, 0, 0.04) * (1 - ease(release, 0.07, 0.4)))
  const load = own * ease(at, -0.4, -0.24) * (1 - ease(at, -0.14, -0.05))
  const wide = long * (1 - ease(at, ...JOIN))
  const angles = curve(at, ACTION)
  if (wide) curve(at, LONG).forEach((a, i) => (angles[i] = lerp(angles[i], a, wide)))
  const circle = round * (1 - ease(at, ...JOIN))
  if (circle) curve(at, ROUND).forEach((a, i) => (angles[i] = lerp(angles[i], a, circle)))
  const near = quick * (1 - ease(at, ...LATE_JOIN))
  if (near) curve(at, QUICK).forEach((a, i) => (angles[i] = lerp(angles[i], a, near)))
  const up = leaps ? 1 - ease(at, -0.03, -0.006) : 0
  if (up) curve(at, IN_THE_AIR).forEach((a, i) => (angles[i] = lerp(angles[i], a, up)))
  const lower = ease(release, -0.34, -0.2) * (1 - ease(release, 0.03, 0.16))
  const low = short * lower
  const bent = short * (0.3 + 0.7 * hard) * ease(at, -0.05, -0.012) * (1 - ease(at, -0.012, 0.022))
  const folded = short * (1 - quick) * ease(release, lerp(-0.36, -0.24, round), lerp(-0.22, -0.14, round)) * (1 - ease(release, -0.09, -0.05))
  const [raise, ahead, laid, bend] = [
    angles[0] + LOAD[0] * load + SHORT[0] * low + DROPPED[0] * slot * lower,
    angles[1],
    angles[2] + LOAD[1] * load,
    angles[3] + LOAD[2] * load + SHORT[1] * bent + (SHORT[2] + DROPPED[1] * slot) * folded,
  ]
  const back = laid - 0.35 * (1 - hard) * Math.max(0, laid - 115)
  const made = [raise, ahead, back, bend]
  const past = after * ease(release, 0.03, 0.12)
  // The softer the throw, the more his arm goes the short way.
  if (soft) curve(release, SOFT).forEach((a, i) => (made[i] = lerp(made[i], a, soft)))
  const beside = sideArm(slot) * (1 - quick) * ease(release, -0.42, -0.28) * (1 - soft * ease(release, 0.04, 0.16))
  if (beside) {
    const near = ease(release, -0.14, -0.02) * (1 - ease(release, 0, 0.07))
    const low = LOWEST.map((a, i) => near * (a * ease(slot, 0.65, 1) + HIGHEST[i] * (1 - ease(slot, 0.3, 0.65))))
    curve(at, SIDE).forEach((a, i) => (made[i] = lerp(made[i], a + low[i], beside)))
  }
  made[0] += PAST[0] * past
  // Then the elbow bends again, and the hand comes up in front of his belt.
  made[1] += 34 * after * ease(release, 0.16, 0.42)
  made[3] = Math.max(8, made[3] + PAST[1] * past) + 50 * after * ease(release, 0.2, 0.4)
  const over = high * (1 - quick) * ease(at, leaps ? -0.03 : -0.11, leaps ? -0.002 : -0.07) * (1 - ease(at, 0.03, 0.075))
  if (over) curve(at, HIGH).forEach((a, i) => (made[i] = lerp(made[i], a, over)))
  if (leaps) {
    // In the air the ball goes with the hand still a little behind his cap.
    const behind = ease(at, -0.03, -0.004) * (1 - ease(at, 0.002, 0.03))
    made[1] -= 14 * behind
    made[2] += 20 * behind
    const on = (0.4 + 0.6 * high) * ease(at, 0, 0.035)
    curve(at, FOLLOW).forEach((a, i) => (made[i] = lerp(made[i], a, on)))
  }
  if (runs) {
    const low = lowArm(release, slot)
    curve(release, ARM).forEach((a, i) => (made[i] = lerp(made[i], a + low[i], runs)))
  }
  return placed({ shoulder, spine, chest, side, length }, made)
}

// An arm from its four angles in degrees, on the side of the chest that `side` gives.
export function placed({ shoulder, spine, chest, side, length }, angles) {
  const [raise, ahead, laid, bend] = angles.map((a) => a * deg)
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
    .addScaledVector(on, Math.sin(bend) * Math.cos(laid))
    .addScaledVector(over, Math.sin(bend) * Math.sin(laid))
  const elbow = shoulder.clone().addScaledVector(upper, length)
  return { elbow, hand: elbow.clone().addScaledVector(fore, length) }
}

// The arm with the glove, in the same angles (a forearm at -90 hangs down). It
// goes out long at the height of his shoulder toward the target, then the glove
// turns over and falls, and the elbow comes down to his ribs while his chest
// opens. The glove stays there, beside his body, until the ball is gone. Read
// frame by frame from five outfielders: see MOTION-REFERENCES.md.
const LEAD = [
  [-0.56, 36, 40, -10, 116],
  [-0.46, 58, 26, -8, 102],
  [-0.38, 86, 6, -16, 62],
  [-0.32, 100, -4, -40, 30],
  [-0.26, 103, -6, -68, 28],
  [-0.21, 99, -4, -84, 44],
  [-0.17, 87, 0, -82, 70],
  [-0.13, 71, 2, -64, 88],
  [-0.09, 52, -3, -46, 98],
  [-0.05, 38, 0, -30, 104],
  [0, 29, 12, -16, 108],
  [0.08, 26, 32, -6, 110],
  [0.2, 26, 40, -2, 108],
  [0.36, 20, 28, -8, 86],
]
// A catcher brings his mitt in to his chest, where the hands part, then gets it out in
// front of him and keeps it there until his front foot is down.
const LEAD_QUICK = [
  [-0.5, 36, 58, 34, 126],
  [-0.4, 42, 56, 34, 128],
  [-0.34, 56, 34, 18, 112],
  [-0.28, 70, 12, 0, 78],
  [-0.22, 74, 4, -8, 58],
  [-0.16, 70, 2, -18, 66],
  [-0.115, 54, -2, -28, 90],
  [-0.075, 38, -2, -26, 106],
  [-0.03, 28, 6, -18, 110],
]
// Turning a play on a base he has no time to reach out: the elbow comes up at the target
// and the glove stays folded in front of that shoulder.
const LEAD_FOLD = [
  [-0.4, 42, 56, 34, 122],
  [-0.28, 60, 30, 20, 120],
  [-0.2, 74, 6, 10, 118],
  [-0.13, 72, -4, 4, 122],
  [-0.07, 58, -2, -2, 122],
  [-0.03, 42, 6, -8, 116],
]
// An infielder turned that far has the glove out in front of his chest, on the far side from
// the target, and brings the elbow round as he unwinds.
const LEAD_TURNED = [
  [-0.56, 38, 46, -6, 112],
  [-0.46, 58, 58, -10, 66],
  [-0.4, 70, 62, -16, 36],
  [-0.3, 80, 58, -22, 24],
  [-0.24, 76, 50, -28, 34],
  [-0.18, 74, 32, -34, 64],
  [-0.13, 69, 12, -46, 88],
  [-0.09, 52, -3, -46, 98],
]
// Low, he keeps it out long at the target, at the height of his belt, until he has unwound.
const LEAD_BESIDE = [
  [-0.42, 46, 40, 0, 84],
  [-0.33, 56, 26, -10, 56],
  [-0.25, 66, 14, -14, 34],
  [-0.18, 74, 8, -16, 26],
  [-0.12, 70, 8, -18, 34],
  [-0.06, 56, 14, -20, 52],
  [0, 46, 24, -10, 68],
  [0.08, 38, 34, 0, 84],
]
export function leadArm(release, body, hard = 1, quick = 0, fold = 0) {
  const at = paced(release, hard)
  const angles = curve(at, LEAD)
  const near = quick * (1 - ease(at, -0.03, 0.03))
  if (near) curve(at, LEAD_QUICK).forEach((a, i) => (angles[i] = lerp(angles[i], a, near)))
  const folded = fold * (1 - ease(at, -0.03, 0.03))
  if (folded) curve(at, LEAD_FOLD).forEach((a, i) => (angles[i] = lerp(angles[i], a, folded)))
  const turned = (body.short ?? 0) * (1 - quick) * (1 - fold) * (1 - ease(at, -0.13, -0.09))
  if (turned) curve(at, LEAD_TURNED).forEach((a, i) => (angles[i] = lerp(angles[i], a, turned)))
  const low = sideArm(body.slot ?? 0) * (1 - quick) * (1 - fold) * ease(at, -0.42, -0.3)
  // An outfielder leads with a high elbow and lets the glove hang from it.
  const hangs = 1 - (body.short ?? 0)
  const high = hangs * ease(at, -0.46, -0.34) * (1 - ease(at, -0.24, -0.14))
  angles[2] -= 16 * high
  angles[3] += 34 * high
  // An infielder has it higher, in front of his chest, until the ball is gone.
  const held = (1 - hangs) * ease(at, -0.18, -0.1) * (1 - ease(at, 0.02, 0.12))
  angles[0] += 13 * held
  angles[2] += 16 * held
  angles[3] += 20 * held
  if (low) curve(at, LEAD_BESIDE).forEach((a, i) => (angles[i] = lerp(angles[i], a, low * (1 - ease(at, 0.02, 0.1)))))
  // An infielder and a catcher finish with the glove up in front of the chest.
  const up = Math.max(quick, fold, body.short ?? 0) * ease(release, 0.02, 0.16) * (1 - ease(release, 0.3, 0.5))
  angles[2] += 40 * up
  angles[3] += 16 * up
  if (body.soft) curve(release, SOFT_GLOVE).forEach((a, i) => (angles[i] = lerp(angles[i], a, body.soft)))
  if (body.leaps) curve(release, OFF_GLOVE).forEach((a, i) => (angles[i] = a))
  if (body.runs) curve(release, GLOVE).forEach((a, i) => (angles[i] = lerp(angles[i], a, body.runs)))
  const { hand, elbow } = placed(body, angles)
  return { hand, pole: elbow.sub(body.shoulder.clone().lerp(hand, 0.5)) }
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
  const share = release < 0 ? ease(release, -0.07 - 0.05 * (body.slot ?? 0), 0) : 1 - ease(release, 0.02, 0.16)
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
