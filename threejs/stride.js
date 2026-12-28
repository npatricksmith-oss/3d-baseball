// How a man walks, jogs and sprints: the angles of his limbs through one
// stride, for each gait. The planted shoes and the time of each step come from
// gait.js. These curves only fill in what the body does in between.
//
// Walk and jog are averages of motion capture of real people (12 walking
// strides at 1.5 m/s, 6 running strides at 3.7 m/s). The arms of the walk swing
// farther to the front than in the recordings, as players' arms do on film. The
// data used in this project was obtained from mocap.cs.cmu.edu. The database was
// created with funding from NSF EIA-0196217. The sprint follows published sprint
// kinematics. See MOTION-REFERENCES.md.
import { Vector3 } from 'three'
import { clamp, ease, lerp } from './axes.js'

const UP = new Vector3(0, 0, 1)

const DEG = Math.PI / 180

// The swinging leg from toe-off (first number) to landing (last number), in
// degrees. thigh: ahead of straight down. knee: bend. foot: how far the toes
// point down from a flat shoe. wide: how far the ankle is outside the hip
// joint, as a share of stature.
const SWING = {
  walk: {
    thigh: [-15, -12, -7, -2, 3, 8, 12, 16, 19, 21, 23, 24, 25, 26, 26, 27, 27, 27, 27, 27, 27],
    knee: [30, 39, 48, 56, 62, 66, 68, 68, 66, 62, 56, 48, 40, 32, 24, 17, 11, 8, 7, 8, 10],
    foot: [42, 56, 67, 72, 69, 63, 55, 46, 36, 26, 17, 7, -2, -9, -14, -18, -20, -20, -19, -17, -14],
    wide: [-0.062, -0.051, -0.04, -0.032, -0.027, -0.023, -0.021, -0.019, -0.018, -0.017, -0.018, -0.018, -0.019, -0.021, -0.023, -0.026, -0.031, -0.039, -0.047, -0.052, -0.054],
  },
  jog: {
    thigh: [-21, -27, -30, -31, -30, -27, -22, -16, -9, -2, 5, 11, 16, 21, 24, 26, 27, 27, 27, 26, 25],
    knee: [20, 18, 23, 34, 49, 66, 83, 98, 109, 116, 119, 119, 116, 110, 101, 89, 74, 57, 40, 26, 17],
    foot: [52, 64, 73, 82, 91, 100, 107, 110, 110, 106, 99, 90, 78, 64, 50, 36, 22, 9, -2, -8, -8],
    wide: [-0.062, -0.045, -0.031, -0.022, -0.015, -0.01, -0.007, -0.005, -0.001, 0, -0.001, -0.004, -0.01, -0.017, -0.021, -0.024, -0.027, -0.036, -0.05, -0.062, -0.072],
  },
  sprint: {
    thigh: [-28, -36, -40, -39, -34, -26, -17, -6, 5, 16, 25, 36, 45, 52, 57, 59, 58, 54, 47, 40, 32],
    knee: [18, 24, 37, 55, 75, 94, 109, 120, 127, 130, 129, 126, 120, 111, 100, 88, 74, 60, 48, 38, 32],
    foot: [56, 68, 80, 92, 102, 110, 114, 114, 112, 106, 96, 82, 66, 50, 34, 20, 10, 3, 0, 3, 7],
    wide: [-0.06, -0.045, -0.032, -0.022, -0.014, -0.008, -0.004, -0.002, 0, 0, -0.001, -0.004, -0.01, -0.017, -0.024, -0.03, -0.036, -0.044, -0.054, -0.063, -0.07],
  },
}

// The trunk and the arm of one side through its whole stride, from the landing
// of the foot on that side, in 24 equal parts, in degrees.
// arm: upper arm ahead of straight down. out: away from the ribs. elbow: bend.
// fore: forearm away from the middle of the body.
// hips, chest: this side turned forward. list, droop: this hip and shoulder up.
// over: the trunk leaning to this side.
const CYCLE = {
  walk: {
    arm: [-20, -15, -9, -3, 3, 9, 14, 18, 20, 20, 18, 15, 10, 4, -2, -8, -12, -16, -20, -22, -24, -24, -24, -23],
    out: [7, 6, 6, 6, 6, 6, 6, 7, 8, 9, 9, 9, 9, 9, 8, 8, 7, 7, 6, 6, 6, 6, 7, 7],
    elbow: [15, 15, 16, 19, 24, 30, 37, 44, 50, 54, 56, 55, 52, 46, 39, 33, 28, 23, 20, 17, 16, 15, 15, 15],
    fore: [5, 5, 5, 4, 3, 2, 0, -2, -4, -5, -6, -7, -7, -6, -5, -3, -1, 1, 3, 4, 5, 5, 5, 5],
    // A quieter turn of the belt at a walk. Keep the counter-swing of the chest.
    hips: [4.3, 4, 3.6, 3.2, 2.4, 1.2, 0, -1.2, -2.5, -3.6, -4.4, -4.5, -4.3, -4, -3.6, -3.2, -2.4, -1.2, 0, 1.2, 2.5, 3.6, 4.4, 4.5],
    chest: [-5.5, -5.3, -4.7, -3.7, -2.4, -0.8, 0.8, 2.3, 3.6, 4.6, 5.3, 5.5, 5.5, 5.3, 4.7, 3.7, 2.4, 0.8, -0.8, -2.3, -3.6, -4.6, -5.3, -5.5],
    list: [-2.8, -0.6, 1.4, 2.4, 2.6, 2.7, 3, 3.6, 4.1, 4.6, 4.8, 4.4, 2.8, 0.6, -1.4, -2.4, -2.6, -2.7, -3, -3.6, -4.1, -4.6, -4.8, -4.4],
    droop: [-1.7, -2.2, -2.4, -2.2, -1.9, -1.4, -0.9, -0.5, -0.2, 0, 0.4, 1, 1.7, 2.2, 2.4, 2.2, 1.9, 1.4, 0.9, 0.5, 0.2, 0, -0.4, -1],
    over: [1.4, 1.3, 1, 0.7, 0.4, 0.1, -0.1, -0.4, -0.6, -0.8, -1.1, -1.4, -1.4, -1.3, -1, -0.7, -0.4, -0.1, 0.1, 0.4, 0.6, 0.8, 1.1, 1.4],
  },
  jog: {
    arm: [-44, -39, -33, -27, -22, -18, -15, -13, -12, -13, -15, -19, -23, -27, -31, -36, -40, -43, -46, -49, -50, -51, -50, -48],
    out: [15, 14, 12, 11, 10, 9, 9, 10, 11, 12, 12, 12, 12, 12, 12, 12, 13, 13, 14, 15, 16, 17, 17, 16],
    elbow: [94, 97, 100, 103, 106, 110, 114, 117, 118, 116, 111, 105, 98, 93, 90, 88, 87, 87, 88, 90, 92, 92, 94, 94],
    fore: [2, -4, -10, -18, -24, -31, -36, -40, -42, -42, -40, -36, -30, -24, -17, -12, -7, -3, 0, 3, 5, 6, 6, 5],
    hips: [-5.1, -5.9, -5, -3.6, -2.6, -1.9, -0.7, 0.9, 1.8, 1.9, 2.1, 3.3, 5.1, 5.9, 5, 3.6, 2.6, 1.9, 0.7, -0.9, -1.8, -1.9, -2.1, -3.3],
    chest: [-11, -10.2, -8.4, -5.5, -1.8, 2.2, 5.8, 8.6, 10.5, 11.7, 12.2, 11.9, 11, 10.2, 8.4, 5.5, 1.8, -2.2, -5.8, -8.6, -10.5, -11.7, -12.2, -11.9],
    list: [-1.7, 1, 3.2, 4.5, 5, 4.7, 4.1, 3.9, 4.2, 4.6, 4.5, 3.6, 1.7, -1, -3.2, -4.5, -5, -4.7, -4.1, -3.9, -4.2, -4.6, -4.5, -3.6],
    droop: [-1.7, -2.1, -2.4, -2.6, -2.6, -2.3, -1.7, -1.2, -0.7, -0.2, 0.4, 1.1, 1.7, 2.1, 2.4, 2.6, 2.6, 2.3, 1.7, 1.2, 0.7, 0.2, -0.4, -1.1],
    over: [1.4, 1.2, 0.9, 0.5, 0.4, 0.5, 0.7, 0.6, 0.1, -0.6, -1.1, -1.4, -1.4, -1.2, -0.9, -0.5, -0.4, -0.5, -0.7, -0.6, -0.1, 0.6, 1.1, 1.4],
  },
  sprint: {
    arm: [-50, -36, -21, -6, 6, 15, 20, 23, 24, 22, 17, 9, -2, -13, -25, -36, -45, -52, -58, -64, -68, -68, -66, -60],
    out: [19, 17, 15, 13, 12, 11, 11, 12, 13, 14, 14, 14, 14, 14, 14, 14, 15, 16, 17, 18, 19, 20, 21, 20],
    elbow: [72, 74, 77, 81, 86, 92, 98, 104, 108, 107, 99, 85, 71, 61, 56, 55, 56, 58, 61, 64, 66, 68, 69, 70],
    fore: [4, -2, -9, -17, -24, -30, -34, -34, -29, -21, -11, 0, 9, 14, 16, 16, 15, 14, 14, 13, 13, 12, 10, 8],
    hips: [-4, -5.5, -5.6, -4.6, -3, -1, 1, 2.6, 3.4, 3.6, 3.6, 3.7, 4, 5.5, 5.6, 4.6, 3, 1, -1, -2.6, -3.4, -3.6, -3.6, -3.7],
    chest: [-15, -13.6, -10.8, -6.8, -2, 3, 7.6, 11.4, 14.1, 15.7, 16.2, 15.9, 15, 13.6, 10.8, 6.8, 2, -3, -7.6, -11.4, -14.1, -15.7, -16.2, -15.9],
    list: [-1.5, 0.8, 2.6, 3.8, 4.2, 4, 3.6, 3.5, 3.7, 3.9, 3.8, 3, 1.5, -0.8, -2.6, -3.8, -4.2, -4, -3.6, -3.5, -3.7, -3.9, -3.8, -3],
    droop: [-2, -2.5, -2.8, -3, -2.9, -2.5, -1.9, -1.2, -0.6, 0, 0.7, 1.4, 2, 2.5, 2.8, 3, 2.9, 2.5, 1.9, 1.2, 0.6, 0, -0.7, -1.4],
    over: [0.9, 0.8, 0.6, 0.4, 0.3, 0.3, 0.4, 0.4, 0.1, -0.3, -0.7, -0.9, -0.9, -0.8, -0.6, -0.4, -0.3, -0.3, -0.4, -0.4, -0.1, 0.3, 0.7, 0.9],
  },
}

// Catmull-Rom through equally spaced samples.
function through(p, q, r, s, f) {
  return q + 0.5 * f * (r - p + f * (2 * p - 5 * q + 4 * r - s + f * (3 * (q - r) + s - p)))
}
function between(list, u) {
  const x = clamp(u, 0, 1) * (list.length - 1)
  const i = Math.min(Math.floor(x), list.length - 2)
  const at = (k) => k < 0 ? 2 * list[0] - list[1]
    : k >= list.length ? 2 * list.at(-1) - list.at(-2) : list[k]
  return through(at(i - 1), at(i), at(i + 1), at(i + 2), x - i)
}
function around(list, u) {
  const n = list.length
  const x = (u - Math.floor(u)) * n
  const i = Math.floor(x)
  const at = (k) => list[(k + n) % n]
  return through(at(i - 1), at(i), at(i + 1), at(i + 2), x - i)
}

// How much of each gait there is at a speed in m/s.
function gaits(speed) {
  const jog = ease(speed, 1.7, 2.7)
  const sprint = clamp((speed - 3.7) / 4.1, 0, 1)
  return { walk: 1 - jog, jog: jog - sprint, sprint }
}

function mix(table, speed, sample) {
  const share = gaits(speed)
  const out = {}
  for (const name in share) {
    if (!share[name]) continue
    for (const key in table[name])
      out[key] = (out[key] ?? 0) + share[name] * sample(table[name][key])
  }
  return out
}

// Where the ankle of the swinging leg is from its own hip joint, `u` of the way
// from toe-off to landing: ahead, up and wide in shares of stature. `heel` is
// the pitch of the shoe in radians, toes down.
const LINK = 0.443
export function swingLeg(u, speed) {
  const { thigh, knee, foot, wide } = mix(SWING, speed, (list) => between(list, u))
  const a = thigh * DEG
  const b = (thigh - knee) * DEG
  return {
    ahead: LINK * (Math.sin(a) + Math.sin(b)),
    up: -LINK * (Math.cos(a) + Math.cos(b)),
    wide,
    heel: foot * DEG,
  }
}

// The trunk and one arm at `u` of that side's stride, in radians.
export function strideBody(u, speed) {
  const body = mix(CYCLE, speed, (list) => around(list, u))
  for (const key in body) body[key] *= DEG
  return body
}

// The height of the hips through a running step, in metres from where they are
// as a foot lands or leaves. In the air they fall free. The leg that lands
// stops that fall and throws them up again, so both parts have the same speed
// where they meet. `before` and `after` are the times in the air on either side
// of the support, which lasts `hold`; `age` counts from the landing.
export function bounce(age, hold, before, after) {
  const g = 9.81
  if (age > hold) {
    const s = Math.min(age - hold, after)
    return 0.5 * g * s * (after - s)
  }
  const u = clamp(age / hold, 0, 1)
  const [down, up] = [-0.5 * g * Math.max(0, before) * hold, 0.5 * g * Math.max(0, after) * hold]
  return down * u * (1 - u) ** 2 - up * u * u * (1 - u)
}


// The shoe of the swinging leg, `u` of the way from the print it leaves to the
// one it lands on, `time` seconds in the air. The hip carries the leg through
// its cycle. What is left between that and the two prints is spread over the
// step, so that the shoe leaves and lands with the speed it has there.
// `hip(u)` gives the hip joint and the directions ahead, out and up along the
// body at that moment. He leans into a turn, and the leg swings in that plane.
// `leave` and `land` are { ankle, heel, velocity } at the two ends. `keepLow` is how
// much less the foot comes up, for a man who drives out of the box.
// A difference in speed at either end is over within the first or last part of
// the step: the higher this is, the sooner.
const SETTLE = 6
// In less time than this from toe-off to landing the foot cannot come up as high
// and still get down again. The first steps of a run are low for that reason.
const FULL_SWING_S = 0.33
// How much longer than in the recording the swinging leg can get, by stature.
const SLACK = 0.004
// And how much longer than in the recording as it reaches for the ground.
const REACH_SLACK = 0.01
// The longest it gets there, from the hip joint to the ankle, at a jog and in a
// sprint. A sprinter's knee is bent as his foot comes down.
const REACHES = 0.866
const SPRINT_REACHES = 0.845
// A shoe comes off the ground fast. It keeps only this much of its slow roll.
const OFF_THE_TOE = 0.4
export function swingShoe(u, time, speed, stature, hip, leave, land, keepLow = 0) {
  const [low, high] = [swingLeg(0, speed).up, swingLeg(1, speed).up]
  const rise = clamp(time / FULL_SWING_S, 0.5, 1) * (1 - keepLow)
  const at = (s) => {
    const { joint, ahead, out, up = UP } = hip(s)
    const leg = swingLeg(s, speed)
    leg.up = lerp(lerp(low, high, s), leg.up, rise)
    return joint.clone()
      .addScaledVector(ahead, leg.ahead * stature)
      .addScaledVector(out, leg.wide * stature)
      .addScaledVector(up, leg.up * stature)
  }
  const h = 0.02
  const [start, end] = [at(0), at(1)]
  const pace = (a, b, velocity) => velocity.clone().multiplyScalar(time).sub(b.sub(a).divideScalar(h))
  const first = pace(start, at(h), leave.velocity)
  const last = pace(at(1 - h), end.clone(), land.velocity)
  const left = leave.ankle.clone().sub(start)
  // A foot that pushed off from out wide comes in under the hip first.
  const { out } = hip(u)
  const ankle = at(u)
    .addScaledVector(left, (1 + 2 * u) * (1 - u) ** 2)
    .addScaledVector(out, 0.5 * left.dot(out) * ((1 + 3 * u) * (1 - u) ** 3 - (1 + 2 * u) * (1 - u) ** 2))
    .addScaledVector(first, OFF_THE_TOE * u * (1 - u) ** SETTLE)
    .addScaledVector(land.ankle.clone().sub(end), u * u * (3 - 2 * u))
    .addScaledVector(last, -(u ** SETTLE) * (1 - u))
  // Behind him the leg folds as it does in the recording. Left to trail a hip
  // that moves away, it would stay straight for a few frames and then snap.
  const { joint } = hip(u)
  const span = ankle.clone().sub(joint)
  const long = at(u).distanceTo(joint)
  const from = Math.max(long, leave.ankle.distanceTo(hip(0).joint))
  // Nor does it get longer again once the shoe is off the ground.
  const most = Math.min(from, lerp(from, long, ease(u, 0, 0.2))) + SLACK * stature
  const over = span.length() - most
  const trailing = 1 - ease(u, 0.25, 0.6)
  if (over > 0 && trailing)
    ankle.lerp(span.setLength(most + SLACK * stature * (1 - Math.exp(-over / (SLACK * stature)))).add(joint), trailing)
  // He opens the knee no sooner than in the recording. A foot that hurries to a
  // far print would lock the leg straight in front of him for a few frames.
  const opening = ease(u, 0.45, 0.65)
  if (opening) {
    const there = hip(1).joint
    const farther = Math.max(0, land.ankle.distanceTo(there) - end.distanceTo(there))
    const reach = ankle.clone().sub(joint)
    // Nor is it straighter in the air than as it takes his weight.
    const lands = land.ankle.distanceTo(there)
    const bent = Math.min(long + farther * ease(u, 0.6, 1), Math.max(long, Math.min(lands, lerp(REACHES, SPRINT_REACHES, ease(speed, 5, 7)) * stature)))
    // Whatever the reach, the shoe is on its print as it lands.
    const room = lerp(bent, Math.max(bent, Math.min(lands, 0.87 * stature)), ease(u, 0.8, 1))
    const past = reach.length() - room
    if (past > 0) ankle.lerp(reach.setLength(room + REACH_SLACK * stature * (1 - Math.exp(-past / (REACH_SLACK * stature)))).add(joint), opening)
  }
  const heel = swingLeg(u, speed).heel +
    (leave.heel - swingLeg(0, speed).heel) * (1 - ease(u, 0, 0.45)) +
    (land.heel - swingLeg(1, speed).heel) * ease(u, 0.6, 1)
  return { ankle, heel }
}
