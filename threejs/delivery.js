import { curve, followThrough, motionConfig, phaseLag, spring } from './kinetics.js'
import { airborne, HIP_HALF, legTarget, overFeet, soleHeight, withinReach } from './legs.js'
import { Vector3 as V } from 'three'
import { clamp } from './axes.js'
import { across, ease, forward, joint, lerp, point, turn } from './motion.js'
import { COME_SET_S, setTime } from './swing.js'
import { poseAt } from './tracks.js'

const home = -Math.PI / 2
const up = new V(0, 0, 1)
const rad = Math.PI / 180

// Adapted from the pitching study in PR #76. See MOTION-REFERENCES.md.
// Zero is the recorded release. Keys are authored for a right-hander in pitcher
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
// forearm lays back and the hand whips through.

// From the first move out of the set, when the hands start up, until the
// front shoe leaves the dirt.
const FIRST_MOVE_S = 0.1
// The usual lift with men on, for a recording that does not say when he
// started. A throw to a base keeps it too.
const USUAL_LIFT = -0.98
const SPLIT = -0.5
const PLANT = -0.14 // front foot down

// With empty bases each man has his own clock and leg lift (pitchingForm in
// profiles.js): some step back first, most lift from a side-on set.
// With men on he starts when the recording says he did, so his leg goes up
// before the runner reads it. The stride after the hands split takes the
// same time for every pitch. A quick delivery has less time before that,
// so the knee comes up less and the hips turn and load less: with very
// little time it is a slide step. `share` is that time against the usual.
function timing({ delivery: form }, stretch, commit) {
  if (stretch) {
    const lift = commit == null ? USUAL_LIFT : clamp(commit + FIRST_MOVE_S, -1.3, SPLIT - 0.12)
    const span = SPLIT - lift
    const share = span / (SPLIT - USUAL_LIFT)
    // Below his own full lift, and in the same order as the other pitchers'.
    const knee = 0.35 * form.knee * Math.min(share, 1.3)
    return {
      mode: 'stretch', lift, start: lift - FIRST_MOVE_S, top: lift + 0.667 * span,
      hold: lift + 0.75 * span, knee, kick: 0, split: SPLIT, share: Math.min(share, 1),
    }
  }
  const { lift, top, knee, kick } = form
  return {
    mode: form.windup === 'rocker' ? 'windup' : 'side', lift, start: lift - (form.windup === 'rocker' ? 0.19 : FIRST_MOVE_S),
    top, hold: Math.min(top + 0.18, -0.58), knee, kick, split: -0.55, share: 1,
  }
}

// The game stands him 0.15 m in front of the rubber's front edge. His back
// shoe is this far from the ankle to its side, so it rests along that edge.
const TO_RUBBER_M = 0.1524
const SHOE_SIDE_M = 0.046
const rubberSide = (s) => (SHOE_SIDE_M - TO_RUBBER_M) / s

// From the end of the balance point to the finish, shared by every kind.
// Pelvis [x, y, z]: y and z in statures.
const pelvisKeys = [
  [-0.5, 0.0, 0.16, 0.875],
  [-0.4, 0.02, 0.32, 0.83],
  [-0.3, 0.05, 0.49, 0.785],
  // Build speed before the plant, then brake through release as the leg firms.
  [-0.22, 0.07, 0.665, 0.755],
  [-0.14, 0.08, 0.865, 0.81],
  [-0.07, 0.1, 1.0, 0.85],
  [0, 0.12, 1.1, 0.916],
  // Up and out over the front leg, which carries him alone until the
  // trailing foot is down.
  [0.08, 0.12, 1.175, 0.958],
  [0.2, 0.13, 1.26, 0.972],
  [0.4, 0.16, 1.28, 0.968],
]
// Then over both feet, or back up the mound at once.
const pelvisAfter = {
  stay: [[0.55, 0.26, 1.2, 0.9], [0.8, 0.27, 1.17, 0.9]],
  // Falling off to his glove side.
  spun: [[0.55, 0.07, 1.24, 0.9], [0.8, 0.02, 1.2, 0.9]],
  hurry: [[0.55, 0.25, 1.05, 0.872], [0.8, 0.21, 0.52, 0.89]],
}
// Turn of the hips and of the chest, degrees: 0 square to the plate, 90
// side on, chest toward his throwing side.
const hipKeys = [
  [-0.5, 98],
  [-0.36, 93],
  [-0.26, 82],
  [-0.2, 67],
  [-0.14, 38],
  [-0.08, 20],
  [-0.03, 8],
  [0, 0],
  // His back leg follows the hips round, so they turn well past the plate.
  [0.08, -21],
  [0.2, -46],
  [0.32, -56],
  [0.43, -40],
  [0.6, -8],
  [0.8, 0],
]
// The swinging leg pulls him round until he has his side to the plate.
const spinKeys = [[0.32, -66], [0.43, -80], [0.53, -72], [0.8, -40]]
const chestKeys = [
  [-0.36, 103],
  [-0.2, 103],
  [-0.155, 90],
  [-0.095, 47],
  [-0.05, 25],
  [-0.02, 14],
  [0, 7],
  [0.071, -17],
  [0.146, -46],
  [0.25, -66],
  [0.36, -62],
  [0.48, -34],
  [0.65, -7],
  [0.8, 0],
]
// Trunk tilt toward the plate and over to the glove side, degrees.
const tiltKeys = [
  [-0.4, -6, -3],
  [-0.22, -7, -4],
  [-0.14, -3, -3],
  [-0.07, 14, 9],
  [-0.03, 24, 18],
  [0, 31, 24],
  [0.09, 48, 25],
  [0.18, 55, 25],
  [0.32, 49, 22],
  [0.46, 38, 10],
  [0.65, 16, 0],
  [0.8, 6, 0],
]
// Front ankle: down from the lift and out low over the ground to the plant.
// The less time the lift had, the less he drew the foot back before it.
const strideKeys = ({ knee: k, share }, { stride, closed }) => [
  [-0.5, lerp(0.1, 0.24, share), lerp(0.33, 0.12, share), 0.09 + 0.25 * k],
  [-0.4, lerp(0.1, 0.16, share), lerp(0.48, 0.4, share), 0.09 + 0.11 * k],
  [-0.3, 0.12 + 0.5 * closed, 0.76, 0.165],
  [-0.22, 0.12 + 0.8 * closed, 1.1 * stride, 0.14],
  [-0.17, 0.13 + closed, 1.31 * stride, 0.112],
  [-0.14, 0.13 + closed, 1.375 * stride, 0.092],
]
// Back ankle: on the rubber until the hips open, dragged forward on its toe,
// then up behind him as the trunk folds. The hips carry it round on the side
// of his throwing arm, about as high as his belt, and down beside the plant.
// A man who spins off lets it swing on across in front of him, and it lands
// past the other foot on his glove side.
const driveKeys = (rubber, stay, { kickUp, spinsOff }) => [
  [-0.2, 0.02, rubber, 0.092],
  [-0.14, 0.02, 0.04, 0.125],
  [-0.07, 0.04, 0.27, 0.16],
  [0, 0.07, 0.5, 0.2],
  [0.07, 0.15, 0.62, 0.33],
  [0.16, 0.38, 0.7, 0.68 * kickUp],
  [0.255, 0.7, 0.86, 0.96 * kickUp],
  ...(stay && spinsOff
    ? [
        [0.325, 0.8, 1.2, 0.9 * kickUp],
        [0.4, 0.52, 1.44, 0.62],
        [0.47, 0.16, 1.54, 0.3],
        [0.53, -0.09, 1.46, 0.092],
      ]
    : [
        [0.325, 0.82, 0.99, 0.98 * kickUp],
        [0.4, 0.76, stay ? 1.12 : 1, 0.71],
        [0.485, 0.55, stay ? 1.18 : 0.7, 0.22],
        [0.53, stay ? 0.47 : 0.4, stay ? 1.16 : 0.55, 0.092],
      ]),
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
  [-0.14, 92, -9, 71, 92],
  [-0.095, 95, 19, 142, 104],
  [-0.075, 95, 20, 159, 104],
  [-0.05, 96, 15, 170, 95],
  [-0.028, 98, 6, 155, 78],
  [0, 106, 22, 91, 25],
  [0.048, 100, 30, 55, 30],
  [0.106, 94, 64, 9, 35],
  [0.178, 73, 78, -34, 39],
  [0.258, 65, 68, -46, 32],
  [0.37, 68, 46, -35, 28],
  [0.51, 48, 16, -12, 34],
  [0.655, 26, 24, 5, 60],
  [0.8, 14, 22, 0, 40],
]
// Glove arm: out toward the plate as the hands split, then pulled in to the
// chest as the chest turns over it.
const gloveKeys = (split, lead) => [
  [split, 20, 72, 10, 112],
  [split + 0.07, 34, 44, 30, 92],
  [-0.4, 58 + lead, 20, 55, 76],
  [-0.3, 73 + lead, 12, -5, 60],
  [-0.21, 78 + lead, 12, -21, 56],
  [-0.14, 88 + 0.5 * lead, 6, 20, 52],
  [-0.07, 59, 10, 35, 98],
  [0, 28, 1, 30, 130],
  [0.12, 19, 18, 4, 138],
  [0.285, 14, 32, -5, 133],
  [0.51, 23, 37, -12, 106],
  [0.8, 25, 40, 20, 100],
]

// After most pitches nothing comes back at him. His back foot then lands
// about 0.74 s after release (0.6 to 1.05 s on MLB clips), he stays there a
// moment and walks back up. When he has to go after a ball or cover a base
// the recording needs him there sooner, so the finish keeps to 0.53 s.
const LANDS = 0.53
const SLOW = [0.08, 0.24]
// The clock the keys are read by. It runs slower once the ball is gone.
function finishClock(t, lands) {
  const [a, b] = SLOW
  const slowBy = (lands - LANDS) / (lands - (a + b) / 2)
  if (t <= a) return t
  const behind = t < b ? (t - a) ** 2 / (2 * (b - a)) : t - (a + b) / 2
  return t - slowBy * behind
}
// The walk back: front foot part of the way, back foot home, front foot home.
const WALK = { front: [[1, 1.3], [1.6, 1.9]], back: [[1.3, 1.6]], half: 0.58, from: 0.95 }
// A man who spun off has his back foot in front, so that one goes first.
const SPUN_WALK = { front: [[1.23, 1.6]], back: [[0.94, 1.21], [1.62, 1.91]], half: 0.54, from: 0.97 }
export const HOME_S = 1.92
// How far one foot is on its way home, how high in its step, and its hold.
function walkBack(t, back, walk) {
  const steps = back ? walk.back : walk.front
  let gone = 0, swing = 0, grip = 1
  steps.forEach(([from, to], i) => {
    const u = ease(t, from, to)
    gone = lerp(gone, i === steps.length - 1 ? 1 : walk.half, u)
    swing += Math.sin(u * Math.PI) ** 0.75
    grip -= ease(t, from - 0.02, from + 0.02) * (1 - ease(t, to - 0.02, to + 0.02))
  })
  return { gone, swing, grip }
}

// With men on he looks in for the sign standing tall, his hands apart, then
// draws the front foot in as the hands meet and stops until the leg lift.
// `come` and `stop` bound the move to the set. He stops when the recording
// says so (`at`): the runners leave their bases just after that moment (#241).
// See MOTION-REFERENCES.md.
function comingSet(at, lift) {
  const stop = Math.min(at, lift - 0.3)
  return { come: stop - COME_SET_S, stop }
}

// When the pitcher stops looking in for the sign and starts to move: into his
// set with men on or for a throw to a base, into his windup or his leg lift.
export function leavesSign(play, actor, style) {
  const throwOver = play.pitch?.call === 'Pickoff'
  const stretch = throwOver || play.actors.some((a) => !a.fielding && a.id !== play.batter)
  const m = timing(style, stretch, throwOver ? null : play.deliveryCommit)
  if (stretch) {
    const early = throwOver ? LIFT : 0
    return comingSet(setTime(play) + early, m.lift).come - early
  }
  return m.mode === 'windup' ? m.lift - 0.78 * style.delivery.pace : m.start
}

// The early keys for each kind of delivery, up to the balance point.
function early({ mode, lift, top, hold, knee: k, kick, share }, { come, stop }, rubber, { pace, width, coil }) {
  // Less of the lift's turn and load, back to where the stride starts.
  const part = (from, to) => from.map((v, i) => lerp(v, to[i], share))
  const windup = mode === 'windup'
  const stretch = !windup
  // The steps of the windup lead up to the lift, at his own pace.
  const at = (t) => lift + pace * (t + 1.22)
  const set = at(-2.3)
  const middle = (width - 0.1) / 2
  const wind = coil * share
  // From the windup he faces the plate, feet together, and rocks back.
  const pelvis = windup
    ? [
        [set, 0, -0.04, 0.905],
        [at(-1.95), 0, -0.07, 0.905],
        [at(-1.7), 0, -0.13, 0.895],
        [at(-1.45), 0.01, -0.06, 0.9],
      ]
    : [
        [come, 0, 0.205, 0.968],
        [stop, 0, middle + 0.01, 0.97],
      ]
  pelvis.push(
    stretch ? [lift, 0, middle + 0.01, 0.97] : [lift, 0.01, 0.08, 0.9],
    [top, ...part([0, 0.16, 0.875], [0, -0.028, 0.952])],
    // The set has almost no balance point, so there he only starts to drift.
    [hold, ...part([0, 0.16, 0.875], stretch ? [0, 0.01, 0.936] : [0, 0.051, 0.928])],
  )
  const hips = windup ? [[set, 0], [at(-1.6), 0], [at(-1.32), 88]] : [[come, 86], [stop, 88]]
  hips.push([lift, 88], [top, ...part([98], [111 + wind])], [hold, ...part([98], [107 + 0.7 * wind])])
  const chest = windup ? [[set, 0], [at(-1.55), 0], [at(-1.28), 86]] : [[come, 84], [stop, 87]]
  chest.push([lift, 87], [top, ...part([103], [118 + wind])], [hold, ...part([103], [114 + 0.7 * wind])])
  const tilt = [
    ...(windup ? [[set, 3, 0]] : [[come, 5, 0], [stop, 2, -2]]),
    [lift, 2, -2],
    [top, ...part([-4.5, -3.5], [4, -7])],
    [hold, ...part([-4.5, -3.5], [-3, -4])],
  ]
  const front = windup
    ? [
        [set, -0.14, -0.02, 0.092],
        [at(-2.0), -0.14, -0.02, 0.092],
        [at(-1.78), -0.12, -0.24, 0.13],
        [at(-1.65), -0.11, -0.28, 0.092],
        [lift, -0.11, -0.28, 0.092],
      ]
    : [
        [come, -0.01, 0.535, 0.092],
        [(come + stop) / 2, -0.01, (0.535 + width) / 2, 0.125],
        [stop, -0.01, width, 0.092],
        [lift, -0.01, width, 0.092],
      ]
  // The knee comes up with the shin hanging under it, or swinging out.
  front.push(
    [windup ? lift + 0.16 : (lift + top) / 2, ...part([0.05, 0.38], [0.12, 0.18]), 0.09 + 0.18 * k],
    [top, 0.3 * k + kick, lerp(0.33, 0.02, share), 0.09 + 0.414 * k + 0.25 * kick],
    [hold, 0.29 * k + 0.4 * kick, lerp(0.33, 0.04, share), 0.09 + 0.37 * k],
  )
  // Back foot: square to the plate in the windup, then turned in front of
  // and along the rubber.
  const back = windup
    ? [
        [set, 0.14, rubber, 0.092],
        [at(-1.62), 0.14, rubber, 0.092],
        [at(-1.5), 0.08, rubber, 0.125],
        [at(-1.38), 0.03, rubber, 0.092],
      ]
    : [[-2.3, 0.02, rubber, 0.092]]
  return { at, pelvis, hips, chest, tilt, front, back }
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
function limb(shoulder, axes, sideSign, [ab, hz, er, fl], upper, lower) {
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

// A throw over starts from the same sign and set as a pitch. Its step at
// zero comes where the leg lift would, so read the delivery that much
// earlier and stop just before the hands start up with the knee.
const LIFT = USUAL_LIFT
const throwOverClock = (t) => Math.min(t + LIFT, LIFT - 0.2)

// The body before the reach to the recorded release point.
function body(play, actor, t, style, stretch, throwOver, stay, { tilt = 24, sink = 0 } = {}) {
  const origin = poseAt(actor.track, 0).position
  const release = new V(...play.ball[0][1])
  const hand = actor.throwingSide ?? (Math.sign(-release.x) || 1)
  const s = style.stature
  const at = ([x, y, z]) => point(origin, home, hand * x, y * s, z * s)
  const heading = (deg) => home + hand * deg * rad
  const m = timing(style, stretch, throwOver ? null : play.deliveryCommit)
  // With nobody on he is in his set before the picture starts.
  const sign = m.mode === 'side' ? { come: -9, stop: -8 }
    : comingSet(setTime(play) + (throwOver ? LIFT : 0), m.lift)
  const form = style.delivery
  const e = early(m, sign, rubberSide(s), form)
  const spins = stay && form.spinsOff
  const joined = stretch ? ease(t, sign.come, sign.stop) : 1
  const pelvis = at(curve(t, [...e.pelvis, ...pelvisKeys, ...pelvisAfter[spins ? 'spun' : stay ? 'stay' : 'hurry']]))
  pelvis.z += sink * s * ease(t, -0.24, PLANT) * (1 - 0.6 * ease(t, PLANT, 0)) * (1 - ease(t, 0, 0.2))
  const hips = heading(curve(t, [...e.hips, ...(spins ? [...hipKeys.filter(([at]) => at < 0.32), ...spinKeys] : hipKeys)])[0])
  // These keys already have 50 ms of separation. Fade additional lag
  // before release, where the hand and the ball have a shared constraint.
  const lag = phaseLag()
  const free = ease(t, m.hold, -0.28) * (1 - ease(t, -0.26, -0.135))
  const chestTime = t - (lag - 0.05) * free
  const turns = [...e.chest, ...chestKeys]
  const chest = heading(curve(chestTime, turns)[0])
  const shoulderTurn = heading(curve(chestTime - 0.2 * lag * free, turns)[0])
  const load = m.share * spring(t, m.hold, -0.47) * (1 - ease(t, -0.47, -0.25))
  pelvis.z -= 0.021 * s * load
  // How far he leans to his glove side goes with his arm slot: slotFor.
  const [lean, over] = curve(t, [...e.tilt, ...tiltKeys.map(([at, l, o]) => [at, l, o > 0 ? o * tilt / 24 : o])])
    .map((d) => d * rad)
  const spine = point(
    new V(), home, -hand * Math.sin(over),
    Math.sin(lean) + 0.038 * load * motionConfig.leanFactor,
    Math.cos(lean) * Math.cos(over),
  )
  const neck = pelvis.clone().addScaledVector(spine.normalize(), 0.52 * s)
  return { release, hand, at, heading, m, e, form, spins, joined, pelvis, hips, chest, shoulderTurn, neck }
}

function shoulders(b, style) {
  const axes = trunk(b.pelvis, b.neck, b.shoulderTurn, b.hand)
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
  const pelvis = b.pelvis.clone().addScaledVector(new V(shift.x, shift.y, 0), 0.85 * amount)
  const reach = b.neck.clone().addScaledVector(shift, amount).sub(pelvis)
  const neck = pelvis.clone().add(reach.setLength(0.52 * style.stature))
  return { ...b, pelvis, neck }
}

// The throwing arm by its joint angles. Through release the shoulder blade
// reaches forward with the arm, a few centimetres of real extension.
function throwingArm(b, style, t, raise = 0) {
  const sh = shoulders(b, style)
  const upper = 0.35 * style.stature
  // Keep layback and extension independent of the upper arm. Catch up
  // before the release knot, trail across the body once the trunk slows.
  const keys = throwKeys(b.m.split)
  const angles = curve(t, keys)
  const trail = phaseLag() * 0.18 * (1 - ease(t, -0.2, -0.12) + ease(t, 0.045, 0.16))
  const [, , rotation, bend] = curve(t - trail, keys)
  angles[0] += raise * ease(t, -0.16, -0.012) * (1 - ease(t, 0.05, 0.2))
  angles[1] += 4 * followThrough(t)
  angles[2] = rotation
  angles[3] = bend
  const fk = limb(sh.throwing, sh.axes, 1, angles, upper, upper)
  const reach = fk.hand
    .clone()
    .sub(sh.throwing)
    .setLength(0.07 * style.stature * ease(t, -0.1, -0.005) * (1 - ease(t, 0.04, 0.2)))
  return { shoulder: sh.throwing.add(reach), elbow: fk.elbow.add(reach), hand: fk.hand.add(reach) }
}

// A high arm slot is mostly a trunk leaned over to the glove side, and a
// sidearm pitcher stands up straighter: 34, 30 and 24 degrees for arms 46, 32
// and 15 degrees above level, 288 professionals (PMC10601404, Table 2). His
// lean follows from the recorded release point, and the upper arm goes up or
// down from the trunk for the rest of the height.
const leanFor = (arm, own) => clamp(24 + 0.32 * (arm - 15) - 0.4 * Math.max(0, 20 - arm), 12, 38) + own
function slotFor(play, actor, style, stretch, sink) {
  const { side } = style.delivery
  let tilt = leanFor(32, side), raise = 0
  for (let i = 0; i < 8; i++) {
    const b = body(play, actor, 0, style, stretch, false, false, { tilt, sink })
    const { shoulder, hand } = throwingArm(b, style, 0, raise)
    const out = Math.hypot(hand.x - shoulder.x, hand.z - shoulder.z)
    raise = clamp(raise + (b.release.z - hand.z) / out / rad, -42, 14)
    const now = throwingArm(b, style, 0, raise)
    const arm = Math.atan2(now.hand.z - now.shoulder.z, Math.abs(now.hand.x - now.shoulder.x)) / rad
    tilt = lerp(tilt, leanFor(arm, side), 0.7)
  }
  return { tilt, raise }
}

// How far the trunk carries the throwing shoulder so that the arm reaches
// the recorded release point, and what the hand itself still has to make
// up. The release point is the pitcher's aim from the start of the motion.
function settle(play, actor, style, stretch, sink) {
  const { tilt, raise } = slotFor(play, actor, style, stretch, sink)
  const b = body(play, actor, 0, style, stretch, false, false, { tilt, sink })
  const shift = new V()
  const residual = b.release.clone().sub(throwingArm(b, style, 0, raise).hand)
  // Moving the trunk also tilts it, so settle the move in a few steps.
  for (let i = 0; i < 4; i++) {
    shift.add(residual).clampLength(0, 0.3)
    residual.copy(b.release).sub(throwingArm(place(b, style, shift, 1), style, 0, raise).hand)
  }
  return { shift, residual, tilt, raise, sink }
}

// From before the front foot lands the hips and trunk carry the arm out to
// the release point; afterwards they settle over the front leg.
const carried = (t) => ease(t, -0.38, -0.02) * (1 - ease(t, 0.005, 0.39))
// The front foot lands on the slope, this far below the ground he stands on.
const LANDS_LOWER_M = 0.045
const SHANK = 0.4545

const reachCache = new WeakMap()
function reachFor(play, actor, style, stretch) {
  let cache = reachCache.get(play)
  if (!cache) reachCache.set(play, (cache = new WeakMap()))
  if (cache.has(actor)) return cache.get(actor)
  let result = settle(play, actor, style, stretch, 0)
  // With his foot down, how far his hips must rise or sink for that knee.
  const s = style.stature
  const b = place(body(play, actor, PLANT, style, stretch, false, false, result), style, result.shift, carried(PLANT))
  const [x, y] = strideKeys(b.m, b.form).at(-1).slice(1)
  const apart = b.at([x, y, 0]).sub(b.pelvis).addScaledVector(across(b.hips), 0.105 * b.hand * style.build)
  const long = 2 * SHANK * s * Math.cos(b.form.bent * rad / 2)
  const height = Math.sqrt(Math.max(0, long ** 2 - apart.x ** 2 - apart.y ** 2)) - LANDS_LOWER_M + 0.092
  const sink = clamp((height - b.pelvis.z) / s, -0.05, 0.05)
  result = settle(play, actor, style, stretch, sink)
  cache.set(actor, result)
  return result
}

// Turn of the head from the plate, degrees.
const lookKeys = (m) => [
  [-2.3, 14],
  [m.lift, 10],
  [m.top, 22],
  [-0.3, 10],
  [-0.14, 4],
  [0, 0],
  [0.15, -24],
  [0.4, -14],
  [0.8, 0],
]
const toeInSet = { back: 92, front: 78 }

// Trunk and footprints of the set before a throw to a base, for the
// throwing motion to start from.
export function setBody(play, actor, t, style) {
  const clock = throwOverClock(t)
  const b = body(play, actor, clock, style, true, true)
  const print = ([[, x, y]], toe) => ({ ankle: b.at([x, y, 0]).setZ(0.092), toe: b.heading(toe) })
  return {
    ...b,
    head: b.heading(curve(clock, lookKeys(b.m))[0]),
    back: print(b.e.back.slice(-1), toeInSet.back),
    front: print(b.e.front.filter(([at]) => at === LIFT), toeInSet.front),
  }
}

// The sign and the set before a throw to a base. The caller has already
// given the trunk its share of the set and steps the feet from its prints.
export function holdSet(play, actor, t, style, pose, weight) {
  return delivery(play, actor, throwOverClock(t), style, pose, weight, {
    throwOver: true, stepping: t > 0,
  })
}

// `stay` is a pitch after which he has nowhere to go: see finishClock.
export function delivery(play, actor, now, style, pose, weight,
  { resetAt, hurry, fieldTurn = 0, throwOver = false, stepping = false, stay = false }) {
  const t = stay ? finishClock(now, style.delivery.lands) : now
  const stretch = throwOver || play.actors.some((a) => !a.fielding && a.id !== play.batter)
  const reach = reachFor(play, actor, style, stretch)
  const { residual, raise: armUp } = reach
  const b = place(body(play, actor, t, style, stretch, throwOver, stay, reach), style, reach.shift, carried(t))
  const { hand, at, heading, m, e, form } = b
  const s = style.stature
  // The recording has him on the rubber the whole time. Stand him where he
  // finished until he has walked back.
  if (stay && now > 0.3) {
    const [x, y] = pelvisAfter[b.spins ? 'spun' : 'stay'].at(-1).slice(1)
    const there = at([x, y, 0]).sub(pose.pelvis).setZ(0)
      .multiplyScalar(1 - ease(now, (b.spins ? SPUN_WALK : WALK).from, HOME_S - 0.05))
    for (const v of [pose.pelvis, pose.neck, ...pose.arms.flatMap((arm) => [arm.shoulder, arm.elbow, arm.hand])]) v.add(there)
  }
  const fieldNeck = pose.neck.clone()
  const fieldChest = pose.chest
  // Let the waistband tip with the lower back during the finish.
  const fold = ease(t, -0.055, 0.205) * (1 - ease(t, 0.26, 0.62))
  pose.hipPitch = lerp(pose.hipPitch ?? 0, 0.08 * fold, weight)
  if (!throwOver) {
    pose.pelvis.lerp(b.pelvis, weight)
    pose.neck.lerp(b.neck, weight)
    pose.chest = lerp(pose.chest, b.chest, weight)
    pose.hips = lerp(pose.hips, b.hips, weight)
  }
  // He steps back out of the finish low, and stands up once his feet are
  // under him again.
  if (!throwOver) {
    const low = s * (stay
      ? (b.spins ? 0.07 : 0.03) * ease(now, 0.7, 1.1) * (1 - ease(now, 1.55, HOME_S))
      : 0.06 * ease(t, 0.54, 0.8) * (1 - ease(t, 0.86, 1.03)))
    pose.pelvis.z -= low
    pose.neck.z -= low
  }
  // Eyes on the target through the stride; the head turns with the chest
  // only after release.
  const look = curve(t, lookKeys(m))[0]
  pose.head = lerp(pose.head, heading(look - 3 * followThrough(t)), weight)
  pose.look = lerp(pose.look, -0.065 - 0.18 * ease(t, 0, 0.31) + 0.14 * ease(t, 0.31, 0.8), weight)

  const lifted = ease(t, m.lift, m.top) * (1 - ease(t, m.hold, -0.14))
  const stride = ease(t, m.split, -0.14)
  const drive = ease(t, -0.66, 0.02)
  pose.glove.angle = turn(pose.glove.angle, home + hand * (2.45 - 2.24 * stride + 1.8 * drive), weight)
  const finish = ease(t, 0, 0.251)
  const brace = ease(t, -0.17, 0.046)
  // Until the hands meet the glove hangs from its wrist as he stands.
  const held = weight * b.joined
  pose.glove.roll = lerp(pose.glove.roll, 0.14 - 1.68 * stride + 0.42 * brace - 0.25 * finish, held)
  pose.glove.hinge = lerp(pose.glove.hinge, 0.29 + 0.19 * stride + 0.24 * brace - 0.427 * finish, held)
  pose.glove.deviation = lerp(pose.glove.deviation, -0.197 + 0.262 * stride, held)
  pose.glove.close = lerp(pose.glove.close, 0.74 - 0.52 * lifted, weight)

  const windup = m.mode === 'windup'
  const drop = ease(hand * fieldTurn, 0.615, 1.53)
  const frontPath = [...e.front, ...strideKeys(m, form)]
  const backPath = [...e.back, ...driveKeys(rubberSide(s), stay, form)]
  const length = (0.444 + 0.009 * weight) * style.stature
  const legPose = (side, stood) => {
    const back = side === hand
    const leg = { ...stood, hip: stood.hip.clone(), ankle: stood.ankle.clone() }
    const ankle = at(curve(t, back ? backPath : frontPath))
    // Back toe along the rubber, then turned toward the plate as the heel
    // comes up behind the opening hips. Front toe closed in the air and a
    // little closed where it lands.
    const toe = back
      ? curve(t, [
          [-2.3, windup ? 0 : toeInSet.back],
          [windup ? e.at(-1.62) : -1.62, windup ? 0 : toeInSet.back],
          [windup ? e.at(-1.38) : -1.38, toeInSet.back],
          [-0.46, toeInSet.back],
          [-0.23, 49],
          [-0.07, 35],
          [0, 24],
          // The shoe goes round with the hips and is square again to land.
          [0.15, -6],
          ...(b.spins ? [[0.3, -50], [0.4, -72], [0.53, -66]] : [[0.3, -38], [0.4, -24], [0.53, 4]]),
        ])[0]
      : curve(t, [
          [-2.3, windup ? 6 : toeInSet.front],
          [m.lift, windup ? 14 : toeInSet.front],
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
          [0.145, 1.14],
          [0.28, 0.47],
          [0.41, 0.82],
          [0.53, 0],
        ])[0]
      : curve(t, [
          [m.lift, 0],
          [m.top, 0.45],
          [-0.3, 0.3],
          [-0.17, 0.12],
          [-0.14, 0],
        ])[0]
    // Keep the sole at dirt height through toe-off and the front print
    // fixed through follow-through, independent of the torso blend.
    ankle.z = soleHeight(heel) + Math.max(0, ankle.z - 0.092 * s) * (back ? ease(t, -0.14, 0.12) : 1)
    if (back) ankle.addScaledVector(across(home), hand * 0.124 * drop * ease(t, 0.25, 0.5))
    const walk = stay ? walkBack(now, back, b.spins ? SPUN_WALK : WALK) : null
    const reset = throwOver ? 0 : walk ? walk.gone : back
      ? ease(t, resetAt - 0.006, resetAt + 0.175)
      : ease(t, 0.54 - 0.037 * hurry, resetAt)
    const footWeight = 1 - reset
    leg.ankle.lerp(ankle, footWeight)
    // Swing around the other shoe on the way back. With a throw
    // behind him, the pitcher has to turn while crossing the mound.
    const liftStep = walk ? walk.swing : Math.sin(reset * Math.PI)
    const arc = walk ? 0.04 : back
      ? 0.076 + 0.17 * ease(Math.abs(pose.hips - home), 0.22, 1.33)
      : 0.081 + 0.143 * drop
    leg.ankle.addScaledVector(across(home), side * arc * liftStep)
    // Under low hips the shoe stays near the dirt. Higher up it would come beside the
    // hip, and the knee would flip over to its other side in one picture.
    const room = walk ? 1 : ease(pose.pelvis.z / s, 0.45, 0.8)
    leg.ankle.z += (back ? 0.137 : 0.162) * liftStep * lerp(0.2, 1, room)
    leg.toe = turn(leg.toe, heading(toe), footWeight)
    leg.heel = lerp(leg.heel, heel, footWeight)
    leg.hip
      .copy(pose.pelvis)
      .addScaledVector(across(pose.hips), side * HIP_HALF * style.build)
    // The hips pull the back toe off the rubber and along the dirt once
    // that leg is straight. Nothing moves the front shoe while it is down.
    if (back && t < 0.1) {
      const stepSpan = leg.ankle.clone().sub(leg.hip)
      const span = Math.sqrt(Math.max(0, (2.015 * length) ** 2 - stepSpan.z ** 2))
      if (stepSpan.setZ(0).length() > span)
        leg.ankle.copy(stepSpan.setLength(span).add(leg.hip).setZ(leg.ankle.z))
    }
    // Once the back foot is down he takes his weight off the front one and
    // picks it up, then does the same with the back one.
    const grip = walk ? walk.grip : back ? 1 - ease(t, resetAt - 0.1, resetAt + 0.05) : 1 - ease(t, 0.515 - 0.185 * hurry, 0.555 + 0.045 * hurry)
    const lifted = walk ? 1 - grip : back ? ease(t, resetAt, resetAt + 0.05) : ease(t, 0.54 - 0.2 * hurry, 0.57 + 0.04 * hurry)
    if (back && !walk && grip < 1) {
      // As he lets go of it, his hips pull the shoe along the dirt.
      const drag = leg.ankle.clone().sub(leg.hip)
      const span = Math.sqrt(Math.max(0, (2.015 * length) ** 2 - drag.z ** 2))
      const over = drag.setZ(0).length() - span
      // It holds until the leg is at its full length, then its heel comes up and the toe slides.
      const slid = Math.max(0, over - 0.03) * (1 - grip)
      leg.ankle.addScaledVector(drag.normalize(), -slid)
      leg.heel += Math.min(4 * slid, 0.3)
      leg.ankle.z = Math.max(leg.ankle.z, soleHeight(leg.heel))
    }
    withinReach(leg.hip, leg.ankle, length, Math.max(lifted, airborne(leg.ankle, leg.heel)))
    // Turn the knee with the foot as the heel lifts.
    return {
      ...legTarget(leg.hip, leg.ankle, leg.toe, leg.heel, pose.hips, length, side * 0.04), grip,
    }
  }
  if (!stepping) {
    const stood = pose.legs
    const stand = () => stood.map((leg, i) => legPose(i ? 1 : -1, leg))
    pose.legs = stand()
    // He settles over the braced front leg instead of stretching it.
    for (let i = 0; i < 3; i++) {
      const shift = overFeet(pose.legs)
      if (shift.length() < 0.001) break
      pose.pelvis.add(shift)
      for (const neck of [pose.neck, b.neck]) neck.addScaledVector(shift, 0.8)
      b.pelvis.add(shift)
      pose.legs = stand()
    }
  }

  if (!weight) return pose
  // Hands together at the chest until they split, then each arm by its own
  // joint angles.
  const sh = shoulders(b, style)
  const gather = b.neck.clone().addScaledVector(sh.axes.fwd, 0.25).addScaledVector(forward(home), 0.05)
  // Bring the joined hands up with the knee. Start them down before
  // the split so the throwing arm can swing down into its backswing.
  const raise = ease(t, m.start, m.top) * (1 - ease(t, m.top, m.split + 0.055))
  gather.z += s * lerp(form.setHands, form.raise, raise * (stretch ? 0.5 : 1))
  const free = ease(t, m.split, m.split + 0.09)
  const upper = 0.35 * s
  for (const [i, side] of [-1, 1].entries()) {
    const throwing = side === hand
    const arm = pose.arms[i]
    const fk = throwing
      ? throwingArm(b, style, t, armUp)
      : { shoulder: sh.glove, ...limb(sh.glove, sh.axes, -1, curve(t, gloveKeys(m.split, form.lead)), upper, upper) }
    const pole = fk.elbow.clone().sub(fk.shoulder.clone().lerp(fk.hand, 0.5))
    // The last few centimetres to the recorded release point: all of it as
    // the ball goes, none once the arm is past.
    if (throwing) {
      fk.hand.addScaledVector(residual, ease(t, -0.16, 0) * (1 - ease(t, 0, 0.07)))
      // Fingers peel off in the pitch direction. Let the hand follow
      // that tangent briefly before the arm drops across the body.
      const peel = 1 - ease(Math.abs(t), 0.002, t < 0 ? 0.026 : 0.009)
      if (peel) {
        const speed = lerp(28, 19.7, ease(t, -0.01, 0))
        const v = new V(...(play.ball[0][2] ?? [0, -1, 0])).setLength(speed)
        fk.hand.lerp(b.release.clone().addScaledVector(v, t), peel)
      }
      // The shoulder blade can travel a little farther on a high release.
      const reach = fk.hand.clone().sub(fk.shoulder)
      fk.shoulder.addScaledVector(reach, 0.03 * ease(reach.length() / s, 0.702, 0.775))
    }
    const outward = sh.axes.side.clone().multiplyScalar(throwing ? 1 : -1)
    const wrist = gather.clone().addScaledVector(outward, 0.045)
    const bend = outward.clone().setZ(-1)
    if (b.joined < 1) {
      // The glove hangs by the front thigh and the ball by the back hip.
      // Both hands come up around the front of the body, not through it.
      const apart = 1 - b.joined
      const hang = fk.shoulder
        .clone()
        .addScaledVector(sh.axes.up, -0.62 * s)
        .addScaledVector(outward, 0.09 * s)
        .addScaledVector(sh.axes.fwd, (throwing ? 0.02 : 0.13) * s)
      wrist.lerp(hang, apart).addScaledVector(sh.axes.fwd, 0.5 * s * apart * b.joined)
      bend.lerp(outward.clone().multiplyScalar(0.5).sub(sh.axes.fwd), apart)
    }
    wrist.lerp(fk.hand, free)
    if (free < 1) pole.lerp(bend, 1 - free)
    // Carry each arm with the rib cage through the turn to the ball.
    // A straight interpolation would shrink the shoulders on a half turn.
    if (weight < 1) {
      const fromField = fieldChest - pose.chest
      const fromPitch = b.chest - pose.chest
      const fieldBend = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
      for (const v of [arm.shoulder, arm.hand])
        v.sub(fieldNeck).applyAxisAngle(up, fromField).add(pose.neck)
      for (const v of [fk.shoulder, wrist])
        v.sub(b.neck).applyAxisAngle(up, fromPitch).add(pose.neck)
      pole.applyAxisAngle(up, fromPitch).lerp(fieldBend.applyAxisAngle(up, fromField), 1 - weight)
    }
    arm.shoulder.lerp(fk.shoulder, weight)
    arm.hand.lerp(wrist, weight)
    const axis = arm.hand.clone().sub(arm.shoulder).normalize()
    pole.addScaledVector(axis, -pole.dot(axis)).normalize()
    arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, (0.343 + 0.007 * weight) * style.stature))
    if (throwing) {
      // Keep the index and middle finger on the seams through the release
      // knot. Turn the palm toward home, then let it roll over and down.
      arm.followThrough = followThrough(t) * weight
      arm.open = lerp(arm.open, ease(t, 0, 0.117), weight)
      arm.ballGrip = 1 - spring(t, 0, 0.117)
      arm.thumbLift = 0.24 * ease(t, -0.054, -0.013) * (1 - ease(t, 0.005, 0.039))
      arm.roll =
        (1.025 * ease(t, -0.156, -0.005) + 0.422 * ease(t, 0.004, 0.118)) *
        (1 - ease(t, 0.066, 0.299))
      arm.hinge = 0.51 * arm.ballGrip - 0.321 * ease(t, 0, 0.101) * (1 - ease(t, 0.065, 0.273))
      const snap = ease(t, -0.1, -0.003) * (1 - ease(t, 0.01, 0.085))
      arm.roll -= 0.15 * snap
      arm.hinge += 0.3 * snap
      arm.deviation = -0.33 * snap
      if (t < 0 && play.ball[0][0] === 0) pose.heldBall = arm.hand
    }
  }
  return pose
}
