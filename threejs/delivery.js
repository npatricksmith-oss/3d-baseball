import { Vector3 as V } from 'three'
import { across, ease, forward, joint, lerp, point, turn } from './motion.js'
import { poseAt } from './tracks.js'

const home = -Math.PI / 2
const rad = Math.PI / 180

// The pitch, from the set to the step through after release, built the way
// a pitcher's body moves (MOTION-REFERENCES.md, "Pitching delivery"). Zero
// is the recorded release. Keys are authored for a right-hander in pitcher
// space: x toward his throwing side, y toward home, z up. A left-hander is
// the same motion in a mirror.
//
// The legs and trunk follow the order of a real delivery: a balanced leg
// lift; the hips drift toward the plate before the knee comes down; a long,
// low stride lands about 0.14 s before release with the front knee bent; the
// hips open before the foot is down and the chest stays closed until after
// it; the front leg firms up while the trunk tilts forward and over to the
// glove side. The arms are driven by the angles a biomechanics lab measures
// at the shoulder and elbow, so the elbow stays near shoulder height, the
// forearm lays back and whips through, and every joint stays in a range a
// real arm reaches.

// Keys are [time, ...values]. Between keys the curve is a cubic with
// tangents from the neighbouring keys, flattened at a turning point so it
// never overshoots a held or extreme value.
function curve(t, keys) {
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

// The early part depends on the kind of delivery: a full windup with a rock
// step, a set with the hands at the chest, or the quicker stretch with men on.
function timing(style, stretch) {
  // With men on he shortens the lift toward a slide step.
  if (stretch) return { mode: 'stretch', lift: -0.98, top: -0.66, hold: -0.62, knee: 0.5, split: -0.5 }
  // The full windup carries a slightly higher kick than the set.
  const mode = style.delivery === 'rocker' ? 'windup' : 'set'
  return { mode, lift: -1.22, top: -0.82, hold: -0.64, knee: mode === 'windup' ? 1.15 : 1, split: -0.55 }
}

// From the end of the balance point to the finish, shared by every kind.
// Pelvis [x, y, z]: y and z in statures.
const pelvisKeys = [
  [-0.5, 0.0, 0.16, 0.875],
  [-0.4, 0.01, 0.33, 0.835],
  [-0.3, 0.02, 0.52, 0.795],
  [-0.22, 0.03, 0.68, 0.765],
  [-0.14, 0.04, 0.83, 0.75],
  [-0.07, 0.07, 1.0, 0.8],
  [0, 0.1, 1.17, 0.87],
  [0.08, 0.1, 1.24, 0.87],
  [0.2, 0.1, 1.28, 0.88],
  [0.35, 0.16, 1.31, 0.88],
  [0.55, 0.21, 1.3, 0.88],
  [0.8, 0.21, 1.3, 0.905],
]
// Turn of the hips and of the chest, degrees: 0 square to the plate, 90
// side on, chest toward his throwing side.
const hipKeys = [
  [-0.5, 98],
  [-0.36, 93],
  [-0.26, 82],
  [-0.2, 70],
  [-0.14, 54],
  [-0.08, 26],
  [-0.03, 7],
  [0, 0],
  [0.08, -17],
  [0.2, -26],
  [0.4, -17],
  [0.6, -3],
  [0.8, 0],
]
const chestKeys = [
  [-0.36, 103],
  [-0.2, 100],
  [-0.14, 93],
  [-0.09, 75],
  [-0.05, 49],
  [-0.02, 23],
  [0, 7],
  [0.05, -17],
  [0.12, -40],
  [0.25, -49],
  [0.45, -26],
  [0.65, -6],
  [0.8, 0],
]
// Trunk tilt toward the plate and over to the glove side, degrees.
const tiltKeys = [
  [-0.4, -6, -3],
  [-0.22, -7, -4],
  [-0.14, -3, -3],
  [-0.07, 12, 9],
  [-0.03, 24, 19],
  [0, 33, 26],
  [0.07, 50, 18],
  [0.15, 60, 7],
  [0.28, 54, 3],
  [0.45, 29, 0],
  [0.65, 10, 0],
  [0.8, 6, 0],
]
// Front ankle: down from the lift and out low over the ground to the plant.
const strideKeys = (k) => [
  [-0.5, 0.24, 0.12, 0.09 + 0.25 * k],
  [-0.4, 0.16, 0.4, 0.09 + 0.15 * k],
  [-0.3, 0.08, 0.8, 0.175],
  [-0.22, 0.03, 1.18, 0.14],
  [-0.17, 0.01, 1.42, 0.112],
  [-0.14, 0, 1.52, 0.092],
]
// Back ankle: on the rubber until the hips open, dragged forward on its toe,
// then up behind him as the trunk folds and round to land beside the plant.
const driveKeys = [
  [-0.2, 0.02, -0.07, 0.092],
  [-0.14, 0.02, 0.06, 0.125],
  [-0.07, 0.04, 0.3, 0.16],
  [0, 0.06, 0.56, 0.2],
  [0.07, 0.1, 0.72, 0.32],
  [0.15, 0.18, 0.86, 0.46],
  [0.25, 0.3, 1.1, 0.43],
  [0.35, 0.4, 1.31, 0.27],
  [0.45, 0.43, 1.42, 0.13],
  [0.52, 0.44, 1.44, 0.092],
]
// Throwing arm: [abduction, horizontal angle, external rotation, elbow
// flexion], degrees, measured from the trunk. Abduction 90 holds the upper
// arm out level with the shoulders; the horizontal angle is positive in
// front of the chest; rotation 0 points the bent forearm forward, 90 up and
// 180 back. Foot strike, full lay-back and release follow published
// measurements of professional pitchers.
const throwKeys = (split) => [
  [split, 20, 72, -5, 112],
  [split + 0.07, 26, 32, -35, 62],
  [-0.4, 36, -14, -55, 26],
  [-0.31, 60, -38, -42, 36],
  [-0.23, 80, -38, -10, 62],
  [-0.14, 92, -24, 48, 92],
  [-0.08, 95, -12, 112, 98],
  [-0.04, 95, -3, 163, 95],
  [-0.025, 96, 2, 170, 86],
  [0, 106, 22, 104, 20],
  [0.03, 100, 30, 55, 30],
  [0.08, 95, 60, 15, 45],
  [0.15, 76, 84, 0, 56],
  [0.25, 50, 90, 0, 66],
  [0.4, 30, 70, 10, 80],
  [0.6, 20, 35, 5, 75],
  [0.8, 14, 22, 0, 40],
]
// Glove arm: out toward the plate as the hands split, then pulled in to the
// chest as the chest turns over it.
const gloveKeys = (split) => [
  [split, 20, 72, 10, 112],
  [split + 0.07, 34, 44, 30, 92],
  [-0.4, 58, 20, 55, 76],
  [-0.3, 76, 12, 60, 62],
  [-0.14, 86, 6, 45, 52],
  [-0.07, 80, -4, 40, 72],
  [0, 55, -10, 40, 105],
  [0.1, 42, 18, -10, 120],
  [0.25, 34, 22, -20, 125],
  [0.5, 30, 26, 0, 115],
  [0.8, 25, 40, 20, 100],
]

// The early keys for each kind of delivery, up to the balance point.
function early({ mode, lift, top, hold, knee: k }) {
  const windup = mode === 'windup'
  const stretch = mode === 'stretch'
  const set = -2.3
  // From the windup he faces the plate, feet together, and rocks back.
  const pelvis = windup
    ? [
        [set, 0, -0.04, 0.905],
        [-1.95, 0, -0.07, 0.905],
        [-1.7, 0, -0.13, 0.895],
        [-1.45, 0.01, -0.06, 0.9],
      ]
    : [[set, 0, stretch ? 0.17 : 0.15, 0.9]]
  pelvis.push([lift, 0.01, stretch ? 0.15 : 0.08, 0.9], [top, 0, -0.01, 0.915], [hold, 0, 0.03, 0.905])
  const hips = windup ? [[set, 0], [-1.6, 0], [-1.32, 88]] : [[set, 86]]
  hips.push([lift, 88], [top, 100], [hold, 100])
  const chest = windup ? [[set, 0], [-1.55, 0], [-1.28, 86]] : [[set, 84]]
  chest.push([lift, 87], [top, 103], [hold, 103])
  const tilt = [
    [set, 3, 0],
    [lift, 2, -2],
    [top, -1, -4],
    [hold, -3, -4],
  ]
  const front = windup
    ? [
        [set, -0.14, -0.02, 0.092],
        [-2.0, -0.14, -0.02, 0.092],
        [-1.78, -0.12, -0.24, 0.13],
        [-1.65, -0.11, -0.28, 0.092],
        [lift, -0.11, -0.28, 0.092],
      ]
    : [
        [set, -0.01, 0.42, 0.092],
        [lift, -0.01, 0.42, 0.092],
      ]
  // The knee comes up to the belt with the shin hanging under it.
  front.push(
    [lift + 0.16, 0.12, 0.18, 0.09 + 0.18 * k],
    [top, 0.3 * k, 0.02, 0.09 + 0.33 * k],
    [hold, 0.29 * k, 0.04, 0.09 + 0.32 * k],
  )
  // Back foot: square to the plate in the windup, then turned in front of
  // and along the rubber.
  const back = windup
    ? [
        [set, 0.14, -0.07, 0.092],
        [-1.62, 0.14, -0.07, 0.092],
        [-1.5, 0.08, -0.07, 0.125],
        [-1.38, 0.03, -0.07, 0.092],
      ]
    : [[set, 0.03, -0.07, 0.092]]
  return { pelvis, hips, chest, tilt, front, back }
}

// Unit vectors of the trunk: chest forward, throwing side and up the spine.
function trunk(pelvis, neck, chest, hand) {
  const up = neck.clone().sub(pelvis).normalize()
  const fwd = forward(chest)
  fwd.addScaledVector(up, -fwd.dot(up)).normalize()
  const side = across(chest).multiplyScalar(hand)
  side.addScaledVector(up, -side.dot(up)).addScaledVector(fwd, -side.dot(fwd)).normalize()
  return { fwd, side, up }
}

// Elbow and wrist from shoulder angles in degrees. sideSign picks the arm,
// so the same angles mean the same thing for either one.
export function limb(shoulder, axes, sideSign, [ab, hz, er, fl], upper, lower) {
  const { fwd, up } = axes
  const side = axes.side.clone().multiplyScalar(sideSign)
  const a = ab * rad,
    h = hz * rad,
    r = er * rad,
    f = fl * rad
  const out = side.clone().multiplyScalar(Math.cos(h)).addScaledVector(fwd, Math.sin(h))
  const front = fwd.clone().multiplyScalar(Math.cos(h)).addScaledVector(side, -Math.sin(h))
  const arm = out.clone().multiplyScalar(Math.sin(a)).addScaledVector(up, -Math.cos(a))
  const lift = out.clone().multiplyScalar(Math.cos(a)).addScaledVector(up, Math.sin(a))
  const bend = front.multiplyScalar(Math.cos(r)).addScaledVector(lift, Math.sin(r))
  const fore = arm.clone().multiplyScalar(Math.cos(f)).addScaledVector(bend, Math.sin(f))
  const elbow = shoulder.clone().addScaledVector(arm, upper)
  return { elbow, hand: elbow.clone().addScaledVector(fore, lower) }
}

// The body before the reach to the recorded release point.
function body(play, actor, t, style, stretch) {
  const origin = poseAt(actor.track, 0).position
  const release = new V(...play.ball[0][1])
  const hand = actor.throwingSide ?? (Math.sign(-release.x) || 1)
  const s = style.stature
  const at = ([x, y, z]) => point(origin, home, hand * x, y * s, z * s)
  const heading = (deg) => home + hand * deg * rad
  const m = timing(style, stretch)
  const e = early(m)
  const pelvis = at(curve(t, [...e.pelvis, ...pelvisKeys]))
  const hips = heading(curve(t, [...e.hips, ...hipKeys])[0])
  const chest = heading(curve(t, [...e.chest, ...chestKeys])[0])
  const [lean, over] = curve(t, [...e.tilt, ...tiltKeys]).map((d) => d * rad)
  const spine = point(new V(), home, -hand * Math.sin(over), Math.sin(lean), Math.cos(lean) * Math.cos(over))
  const neck = pelvis.clone().addScaledVector(spine.normalize(), 0.52 * s)
  return { release, hand, at, heading, m, e, lean, pelvis, hips, chest, neck }
}

function shoulders(b, style) {
  const axes = trunk(b.pelvis, b.neck, b.chest, b.hand)
  const at = (sign) =>
    b.neck
      .clone()
      .addScaledVector(axes.side, sign * 0.2 * style.build)
      .addScaledVector(axes.up, -0.035)
  return { axes, throwing: at(1), glove: at(-1) }
}

// Move the trunk toward the release point: the hips carry most of the
// distance along the ground; the spine leans the rest of the way.
function place(b, style, shift, amount) {
  if (!amount) return b
  const pelvis = b.pelvis.clone().addScaledVector(new V(shift.x, shift.y, 0), 0.6 * amount)
  const reach = b.neck.clone().addScaledVector(shift, amount).sub(pelvis)
  const neck = pelvis.clone().add(reach.setLength(0.52 * style.stature))
  return { ...b, pelvis, neck }
}

// The throwing arm by its joint angles. Through release the shoulder blade
// reaches forward with the arm, a few centimetres of real extension.
function throwingArm(b, style, t) {
  const sh = shoulders(b, style)
  const upper = 0.35 * style.stature
  const fk = limb(sh.throwing, sh.axes, 1, curve(t, throwKeys(b.m.split)), upper, upper)
  const reach = fk.hand
    .clone()
    .sub(sh.throwing)
    .setLength(0.07 * style.stature * ease(t, -0.1, -0.005) * (1 - ease(t, 0.04, 0.2)))
  return { sh, shoulder: sh.throwing.add(reach), elbow: fk.elbow.add(reach), hand: fk.hand.add(reach) }
}

// How far the trunk carries the throwing shoulder so that the arm reaches
// the recorded release point, and what the hand itself still has to make
// up. The release point is the pitcher's aim from the start of the motion.
const reachCache = new WeakMap()
function reachFor(play, actor, style, stretch) {
  let cache = reachCache.get(play)
  if (!cache) reachCache.set(play, (cache = new Map()))
  if (cache.has(actor.id)) return cache.get(actor.id)
  const b = body(play, actor, 0, style, stretch)
  const shift = new V()
  const residual = b.release.clone().sub(throwingArm(b, style, 0).hand)
  // Moving the trunk also tilts it, so settle the move in a few steps.
  for (let i = 0; i < 4; i++) {
    shift.add(residual).clampLength(0, 0.3)
    residual.copy(b.release).sub(throwingArm(place(b, style, shift, 1), style, 0).hand)
  }
  const result = { shift, residual }
  cache.set(actor.id, result)
  return result
}

export function delivery(play, actor, t, style, pose, weight) {
  const stretch = play.actors.some((a) => !a.fielding && a.id !== play.batter)
  const { shift, residual } = reachFor(play, actor, style, stretch)
  // From before the front foot lands the hips and trunk carry the arm out
  // to the release point; afterwards they settle over the front leg.
  const carry = ease(t, -0.32, -0.02) * (1 - ease(t, 0.12, 0.5))
  const b = place(body(play, actor, t, style, stretch), style, shift, carry)
  const { hand, at, heading, m, e } = b
  const s = style.stature
  pose.pelvis.lerp(b.pelvis, weight)
  pose.neck.lerp(b.neck, weight)
  pose.chest = turn(pose.chest, b.chest, weight)
  pose.hips = turn(pose.hips, b.hips, weight)
  // Eyes on the target through the stride; the head turns with the chest
  // only after release.
  const look = curve(t, [
    [-2.3, 14],
    [m.lift, 10],
    [m.top, 22],
    [-0.3, 10],
    [-0.14, 4],
    [0, 0],
    [0.15, -24],
    [0.4, -14],
    [0.8, 0],
  ])[0]
  pose.head = turn(pose.head, heading(look), weight)
  pose.look = lerp(pose.look, -0.065 - 0.18 * ease(t, 0, 0.31) + 0.14 * ease(t, 0.31, 0.8), weight)

  const lifted = ease(t, m.lift, m.top) * (1 - ease(t, m.hold, -0.14))
  const stride = ease(t, m.split, -0.14)
  const drive = ease(t, -0.66, 0.02)
  pose.glove.angle = turn(pose.glove.angle, home + hand * (2.45 - 2.24 * stride + 1.8 * drive), weight)
  pose.glove.tilt = lerp(pose.glove.tilt, hand * (0.36 + 1.77 * drive), weight)
  pose.glove.close = lerp(pose.glove.close, 0.74 - 0.52 * lifted, weight)

  const windup = m.mode === 'windup'
  const frontPath = [...e.front, ...strideKeys(m.knee)]
  const backPath = [...e.back, ...driveKeys]
  for (const [i, side] of [-1, 1].entries()) {
    const back = side === hand
    const leg = pose.legs[i]
    const ankle = at(curve(t, back ? backPath : frontPath))
    // Back toe along the rubber, then turned toward the plate as the heel
    // comes up behind the opening hips. Front toe closed in the air and a
    // little closed where it lands.
    const toe = back
      ? curve(t, [
          [-2.3, windup ? 0 : 92],
          [-1.62, windup ? 0 : 92],
          [-1.38, 92],
          [-0.2, 92],
          [-0.07, 60],
          [0, 38],
          [0.15, 10],
          [0.52, 4],
        ])[0]
      : curve(t, [
          [-2.3, windup ? 6 : 78],
          [m.lift, windup ? 14 : 78],
          [m.top, 72],
          [-0.3, 80],
          [-0.17, 40],
          [-0.14, 20],
        ])[0]
    const heel = back
      ? curve(t, [
          [-0.22, 0],
          [-0.1, 0.9],
          [0, 1.15],
          [0.15, 0.55],
          [0.45, 0.15],
          [0.52, 0],
        ])[0]
      : curve(t, [
          [m.lift, 0],
          [m.top, 0.45],
          [-0.3, 0.3],
          [-0.17, 0.12],
          [-0.14, 0],
        ])[0]
    leg.ankle.lerp(ankle, weight)
    leg.toe = turn(leg.toe, heading(toe), weight)
    leg.heel = lerp(leg.heel, heel, weight)
    leg.hip.copy(pose.pelvis).addScaledVector(across(pose.hips), side * 0.105 * style.build)
    // Knees over the toes; the lifted knee up in front of him; the back knee
    // turning in and down toward the plate as he drives.
    const knee = forward(leg.toe)
    if (back) knee.lerp(forward(home).setZ(-0.9), ease(t, -0.3, -0.05) * (1 - ease(t, 0.3, 0.55)))
    else knee.lerp(forward(heading(75)).setZ(0.8), lifted)
    leg.knee.lerp(joint(leg.hip, leg.ankle, knee, 0.46 * s), weight)
  }

  // Hands together at the chest until they split, then each arm by its own
  // joint angles.
  const sh = shoulders(b, style)
  const gather = b.neck.clone().addScaledVector(sh.axes.fwd, 0.25).addScaledVector(forward(home), 0.05)
  gather.z +=
    -0.33 * s +
    (m.mode === 'stretch' ? 0.05 * lifted - 0.09 : 0.1 * lifted) +
    (windup ? 0.22 * ease(t, -2.0, -1.75) * (1 - ease(t, -1.45, -1.05)) : 0)
  const free = ease(t, m.split, m.split + 0.09)
  const upper = 0.35 * s
  for (const [i, side] of [-1, 1].entries()) {
    const throwing = side === hand
    const arm = pose.arms[i]
    const fk = throwing
      ? throwingArm(b, style, t)
      : { shoulder: sh.glove, ...limb(sh.glove, sh.axes, -1, curve(t, gloveKeys(m.split)), upper, upper) }
    // The last few centimetres to the recorded release point: all of it as
    // the ball goes, none once the arm is past.
    if (throwing) fk.hand.addScaledVector(residual, ease(t, -0.16, 0) * (1 - ease(t, 0, 0.07)))
    const wrist = gather
      .clone()
      .addScaledVector(sh.axes.side, (throwing ? 1 : -1) * 0.045)
      .lerp(fk.hand, free)
    const pole = fk.elbow.clone().sub(fk.shoulder.clone().lerp(fk.hand, 0.5))
    if (free < 1) pole.lerp(sh.axes.side.clone().multiplyScalar(throwing ? 1 : -1).setZ(-1), 1 - free)
    arm.shoulder.lerp(fk.shoulder, weight)
    arm.hand.lerp(wrist, weight)
    // The arm may straighten a little past its drawn length at release.
    const length = Math.max(upper, arm.shoulder.distanceTo(arm.hand) / 2 + 0.002)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, length), weight)
    if (throwing && t < 0 && t >= m.split) pose.ball = arm.hand.clone()
  }
  return pose
}
