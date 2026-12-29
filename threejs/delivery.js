import { curve, followThrough, motionConfig, phaseLag, spring } from './kinetics.js'
import { airborne, HIP_HALF, legTarget, overFeet, soleHeight, withinReach } from './legs.js'
import { Vector3 as V } from 'three'
import { clamp } from './axes.js'
import { across, ease, forward, joint, lerp, point, turn } from './motion.js'
import { COME_SET_S, setTime } from './swing.js'
import { poseAt } from './tracks.js'
import { moundHeight, PITCHERS_MOUND } from './mound.js'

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
const SPLIT = -0.54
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
    top, hold: Math.min(top + 0.07, -0.63), knee, kick, split: -0.58, share: 1,
  }
}

// The game stands him 0.15 m in front of the rubber's front edge. His back
// shoe is this far from the ankle to its side, so it rests along that edge.
const TO_RUBBER_M = 0.1524
const SHOE_SIDE_M = 0.046
const rubberSide = (s) => (SHOE_SIDE_M - TO_RUBBER_M) / s
// Where he stands to throw. Once the ball is hit or a runner goes, the recording
// has him where the pitch leaves him: 1.25 m nearer home (#984).
const RUBBER = new V(0, 60 * 0.3048, 0)
const past = ({ track: [[, [x, y]]] }) => Math.abs(Math.hypot(x, y - RUBBER.y) - 1.25) < 0.4
export const pitchesFrom = (actor) => (past(actor) ? RUBBER.clone() : poseAt(actor.track, 0).position)

// From the end of the balance point to the finish, shared by every kind.
// Pelvis [x, y, z]: y and z in statures.
const pelvisKeys = [
  [-0.5, -0.06, 0.13, 0.885],
  [-0.4, -0.13, 0.25, 0.81],
  [-0.3, -0.17, 0.39, 0.75],
  // Build speed before the plant, then brake through release as the leg firms.
  [-0.22, -0.13, 0.535, 0.7],
  [-0.14, -0.02, 0.73, 0.66],
  [-0.07, 0.03, 0.86, 0.7],
  [0, 0.06, 0.97, 0.78],
  // Out over the front leg, which carries him alone until the trailing foot
  // is down. His hips stay behind that shoe. How high: frontKnee.
  [0.08, 0.08, 1.05, 0.86],
  [0.2, 0.13, 1.13, 0.92],
  [0.4, 0.19, 1.19, 0.92],
]
// Then over both feet, or back up the mound at once.
const pelvisAfter = {
  stay: [[0.55, 0.25, 1.25, 0.9], [0.8, 0.26, 1.23, 0.9]],
  // Falling off to his glove side.
  spun: [[0.55, 0.07, 1.24, 0.9], [0.8, 0.02, 1.2, 0.9]],
  hurry: [[0.55, 0.25, 1.05, 0.872], [0.8, 0.21, 0.52, 0.89]],
}
// A man who goes on from there ends his finish where the recording has him.
const goesOn = (away) => [[0.55, 0.2, away, 0.872], [0.8, 0.08, away, 0.89]]
// Turn of the hips and of the chest, degrees: 0 square to the plate, 90
// side on, chest toward his throwing side.
const hipKeys = [
  [-0.5, 98],
  [-0.36, 95],
  [-0.26, 86],
  [-0.2, 72],
  [-0.14, 43],
  [-0.08, 20],
  [-0.03, 6],
  [0, -2],
  // His back leg follows the hips round, so they turn well past the plate.
  [0.08, -21],
  [0.2, -46],
  [0.32, -60],
  [0.43, -48],
  [0.6, -14],
  [0.8, 0],
]
// The swinging leg pulls him round until he has his side to the plate.
const spinKeys = [[0.32, -66], [0.43, -80], [0.53, -72], [0.8, -40]]
const chestKeys = [
  [-0.36, 105],
  [-0.2, 105],
  [-0.15, 98],
  [-0.1, 74],
  [-0.06, 41],
  [-0.03, 17],
  [0, 3],
  [0.05, -22],
  [0.11, -48],
  [0.17, -60],
  [0.25, -60],
  [0.36, -48],
  [0.48, -32],
  [0.65, -12],
  [0.8, 0],
]
// With nothing to field he does not square up to the plate again. He comes out
// of the finish slowly, still turned to his glove side, and walks from there.
const easyHips = [[0.43, -54], [0.6, -50], [0.8, -44]]
const easyChest = [[0.36, -52], [0.48, -54], [0.65, -54], [0.8, -50]]
const easyTilt = [[0.5, 37, 13], [0.65, 28, 6], [0.8, 16, 1]]
// His hands stay in front of him.
const easyArm = [[0.51, 46, 72, 0, 34], [0.655, 32, 52, 6, 58], [0.8, 18, 36, 6, 74]]
const until = (keys, end) => [...keys.filter(([at]) => at < end[0][0]), ...end]
// Trunk tilt toward the plate and over to the glove side, degrees.
const tiltKeys = [
  [-0.4, -8, -17],
  [-0.3, -11, -22],
  [-0.22, -11, -19],
  [-0.14, -6, -8],
  [-0.07, 7, 9],
  [-0.035, 19, 19],
  [0, 32, 24],
  [0.04, 45, 27],
  [0.08, 55, 29],
  [0.12, 61, 29],
  [0.19, 60, 29],
  [0.27, 53, 27],
  [0.37, 43, 22],
  [0.5, 37, 13],
  [0.65, 23, 4],
  [0.8, 12, 0],
]
// Front ankle: down from the lift and out low over the ground to the plant.
// The less time the lift had, the less he drew the foot back before it.
const strideKeys = ({ knee: k, share }, form, { shorter, aside }) => {
  const stride = form.stride - shorter
  const closed = form.closed + aside
  return [
    [-0.5, lerp(0.24, 0.58, share), lerp(0.33, 0.18, share), 0.1 + 0.11 * k],
    [-0.4, lerp(0.42, 0.68, share), lerp(0.48, 0.42, share), 0.115 + 0.02 * k],
    [-0.3, 0.57 + 0.4 * closed, 0.78, 0.125],
    [-0.22, 0.36 + 0.7 * closed, 1.13 * stride, 0.13],
    [-0.17, 0.17 + 0.95 * closed, 1.4 * stride, 0.112],
    [-0.14, 0.13 + closed, 1.47 * stride, 0.092],
  ]
}
// Back ankle: on the rubber until the hips open, dragged forward on its toe,
// then up behind him as the trunk folds. The hips carry it round on the side
// of his throwing arm, about as high as his belt, and down beside the plant.
// A man who spins off lets it swing on across in front of him, and it lands
// past the other foot on his glove side.
const driveKeys = (rubber, stay, { kickUp, spinsOff, trail }, shorter, on) => [
  [-0.19, 0.02, rubber, 0.092],
  [-0.14, 0.02, rubber + 0.015, 0.11],
  [-0.07, 0.02 + 0.5 * trail, 0.06, 0.13],
  [0, 0.02 + trail, 0.33, 0.15],
  [0.05, 0.05 + trail, 0.42, 0.21],
  [0.12, 0.2 + 0.7 * trail, 0.42, 0.42 * kickUp],
  [0.18, 0.5, 0.35, 0.78 * kickUp],
  [0.25, 0.68, 0.34, 1.04 * kickUp],
  ...(stay && spinsOff
    ? [
        [0.325, 0.8, 1.2 - shorter, 0.9 * kickUp],
        [0.4, 0.52, 1.44 - shorter, 0.62],
        [0.47, 0.16, 1.54 - shorter, 0.3],
        [0.53, -0.09, 1.46 - shorter, 0.092],
      ]
    : [
        [stay ? 0.315 : 0.33, 0.78, 0.5, 1.02 * kickUp],
        [stay ? 0.38 : 0.41, 0.74, stay || on ? 0.88 : 0.78, 0.7],
        // With nowhere to go he lets it swing on into a step.
        [stay ? 0.45 : 0.485, stay ? 0.49 : 0.52, stay ? 1.3 - shorter : on ? 1.12 - shorter : 0.7, 0.21],
        [0.53, stay ? 0.42 : 0.4, stay ? 1.29 - shorter : on ? 1.16 - shorter : 0.55, 0.092],
      ]),
]
// Throwing arm: [abduction, horizontal angle, external rotation, elbow
// flexion], degrees, measured from the trunk. Abduction 90 holds the upper
// arm out level with the shoulders; the horizontal angle is positive in
// front of the chest; rotation 0 points the bent forearm forward, 90 up and
// 180 back. Foot strike, full lay-back and release follow published
// measurements of professional pitchers.
const throwKeys = (split, cocks = 0) => [
  [split, 20, 72, -5, 112],
  [split + 0.07, 33, 30, -35, 62],
  // Some have the hand up early, some late.
  [-0.4 + 0.6 * cocks, 40, -14, -55, 26],
  [-0.31 + cocks, 66, -38, -50, 40],
  [-0.23 + cocks, 94, -40, -16, 64],
  [-0.14 + 0.35 * cocks, 104, -26, 66, 95],
  [-0.095, 104, -2, 118, 106],
  [-0.075, 103, 10, 148, 109],
  [-0.05, 102, 21, 174, 105],
  [-0.028, 103, 28, 162, 78],
  [0, 104, 28, 90, 25],
  [0.045, 98, 68, 34, 23],
  // It folds a little as it comes across, then hangs long by the front leg.
  [0.09, 92, 86, -20, 34],
  [0.17, 73, 85, -39, 52],
  [0.25, 57, 76, -42, 44],
  [0.36, 50, 70, -18, 34],
  [0.51, 48, 52, 10, 58],
  [0.655, 34, 32, 10, 58],
  [0.8, 14, 22, 0, 40],
]
// Glove arm: out toward the plate as the hands split, then pulled in to the
// chest as the chest turns over it.
const gloveKeys = (split, { lead, show, flies }) => [
  [split, 20, 72, 10, 112],
  [split + 0.07, 34, 44, 30, 92],
  [-0.4, 52 + 0.6 * lead, 40, 0.5 * show, 74],
  [-0.3, 88 + lead, 14, -36 + show, 48],
  [-0.205, 96 + 0.8 * lead, 4, -36 + show, 54],
  [-0.165, 74 + 0.4 * lead, -2, -32 + 0.4 * show, 100],
  [-0.125, 48, -10, -6, 134],
  [0, 42, -2, 14, 138],
  [0.12, 26 + 8 * flies, 40, 14 - 20 * flies, 130 - 34 * flies],
  // Some keep it on the chest, some let it swing out to balance the leg.
  [0.285, 30 + 34 * flies, 50 - 32 * flies, 14 - 14 * flies, 128 - 86 * flies],
  [0.42, 34 + 42 * flies, 48 - 36 * flies, 10 - 6 * flies, 122 - 78 * flies],
  [0.6, 28 + 22 * flies, 40 - 10 * flies, 8, 112 - 46 * flies],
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
const WALK = { front: [[1, 1.27], [1.6, 1.9]], back: [[1.3, 1.6]], half: 0.58, from: 0.95 }
// The drive leg takes his weight. Turn and bring the stride foot under him.
const SPUN_WALK = { front: [[0.85, 1.21], [1.62, 1.91]], back: [[1.23, 1.6]], half: 0.435, from: 1.115 }
// Where the recording has him go on from his finish he only sets his feet under him.
const SETTLE = { front: [[1, 1.27]], back: [[1.3, 1.6]], half: 1, from: 0.95 }
const walkOf = (actor, spins) => (past(actor) ? SETTLE : spins ? SPUN_WALK : WALK)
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
        [set, 0, -0.04, 0.955],
        [at(-1.95), 0, -0.07, 0.955],
        [at(-1.7), 0, -0.13, 0.94],
        [at(-1.45), 0.01, -0.06, 0.945],
      ]
    : [
        [come, 0, 0.205, 0.96],
        [stop, 0, middle + 0.01, 0.972],
      ]
  pelvis.push(
    stretch ? [lift, 0, middle + 0.01, 0.972] : [lift, 0.01, 0.08, 0.95],
    [top, ...part([0, 0.16, 0.875], [0, -0.05, 0.985])],
    // The set has almost no balance point, so there he only starts to drift.
    [hold, ...part([0, 0.16, 0.875], stretch ? [-0.01, 0.0, 0.965] : [-0.01, 0.035, 0.96])],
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
    [top, 0.3 * k + kick, lerp(0.33, 0.02, share), 0.09 + 0.5 * k + 0.3 * kick],
    [hold, 0.29 * k + 0.4 * kick, lerp(0.33, 0.04, share), 0.09 + 0.36 * k],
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
function body(play, actor, t, style, stretch, throwOver, stay, { tilt = 24, sink = 0, rise = 0, raised = 0, shorter = 0 } = {}) {
  const origin = pitchesFrom(actor)
  const on = past(actor)
  // The mound raises him at release, but not the recorded ball. He aims
  // for the ball from the ground that he stands on.
  const release = new V(...play.ball[0][1])
  release.z -= raised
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
  const pelvis = at(curve(t, [...e.pelvis, ...pelvisKeys, ...(on && !stay ? goesOn((origin.y - actor.track[0][1][1]) / s) : pelvisAfter[spins ? 'spun' : stay ? 'stay' : 'hurry'])]))
  // The pitch carries him off to his glove side.
  pelvis.addScaledVector(across(home), -hand * form.falls * ease(t, 0.12, 0.4) * (1 - ease(t, 0.42, 0.55)))
  // After a short stride he goes over a nearer foot.
  pelvis.addScaledVector(forward(home), -s * shorter * ease(t, 0, 0.3) * (stay ? 1 : 1 - ease(t, 0.4, 0.7)))
  pelvis.z += s * lerp(sink, rise, ease(t, PLANT, 0)) * ease(t, -0.4, PLANT) * (1 - ease(t, 0.03, 0.25))
  const hips = heading(curve(t, [...e.hips, ...(spins ? until(hipKeys, spinKeys) : stay ? until(hipKeys, easyHips) : hipKeys)])[0])
  // These keys already have 50 ms of separation. Fade additional lag
  // before release, where the hand and the ball have a shared constraint.
  const lag = phaseLag()
  const free = ease(t, m.hold, -0.28) * (1 - ease(t, -0.26, -0.135))
  const chestTime = t - (lag - 0.05) * free
  const turns = [...e.chest, ...(stay ? until(chestKeys, easyChest) : chestKeys)]
  const chest = heading(curve(chestTime, turns)[0])
  const shoulderTurn = heading(curve(chestTime - 0.2 * lag * free, turns)[0])
  const load = m.share * spring(t, m.hold, -0.47) * (1 - ease(t, -0.47, -0.25))
  pelvis.z -= 0.021 * s * load
  // How far he leans to his glove side goes with his arm slot: slotFor.
  const [lean, over] = curve(t, [...e.tilt, ...(stay ? until(tiltKeys, easyTilt) : tiltKeys).map(([at, l, o]) => [at, l, o > 0 ? o * tilt / 24 : o])])
    .map((d) => d * rad)
  const spine = point(
    new V(), home, -hand * Math.sin(over),
    Math.sin(lean) + 0.038 * load * motionConfig.leanFactor,
    Math.cos(lean) * Math.cos(over),
  )
  const neck = pelvis.clone().addScaledVector(spine.normalize(), 0.52 * s)
  return { release, hand, at, heading, m, e, form, stay, spins, joined, pelvis, hips, chest, shoulderTurn, neck }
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
  const pelvis = b.pelvis.clone().add(new V(0.75 * shift.x, 0.85 * shift.y, 0).multiplyScalar(amount))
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
  const all = throwKeys(b.m.split, style.delivery.cocks)
  const keys = b.stay ? until(all, easyArm) : all
  const angles = curve(t, keys)
  const trail = phaseLag() * 0.18 * (1 - ease(t, -0.2, -0.12) + ease(t, 0.045, 0.16))
  const [, , rotation, bend] = curve(t - trail, keys)
  angles[0] += raise * ease(t, -0.075, -0.005) * (1 - ease(t, 0.05, 0.2))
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
const leanFor = (arm, own) => clamp(22 + 0.32 * (arm - 15) - 0.1 * Math.max(0, 20 - arm), 10, 34) + own
function slotFor(play, actor, style, stretch, legs, raised, more) {
  const side = style.delivery.side + more
  let tilt = leanFor(32, side), raise = 0
  for (let i = 0; i < 8; i++) {
    const b = body(play, actor, 0, style, stretch, false, false, { tilt, raised, ...legs })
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
function settle(play, actor, style, stretch, legs, raised) {
  let more = 0, got
  for (let i = 0; i < 4; i++) {
    got = carry(play, actor, style, stretch, legs, raised, more)
    // The move to the ball straightens him up or leans him farther. Take it back.
    more = clamp(more + leanFor(got.arm, style.delivery.side) - got.lean, -12, 16)
  }
  return got
}
function carry(play, actor, style, stretch, legs, raised, more) {
  let { tilt, raise } = slotFor(play, actor, style, stretch, legs, raised, more)
  const b = body(play, actor, 0, style, stretch, false, false, { tilt, raised, ...legs })
  const shift = new V()
  const residual = new V()
  // Moving the trunk also tilts it, which takes his shoulder lower. So settle
  // the move in a few steps, and get the height from his upper arm.
  for (let i = 0; ; i++) {
    const { shoulder, hand } = throwingArm(place(b, style, shift, 1), style, 0, raise)
    residual.copy(b.release).sub(hand)
    if (i === 8) break
    shift.add(residual).setZ(0).clampLength(0, 0.32)
    raise = clamp(raise + residual.z / Math.hypot(hand.x - shoulder.x, hand.z - shoulder.z) / rad, -42, 16)
  }
  const { pelvis, neck } = place(b, style, shift, 1)
  const { shoulder, hand } = throwingArm({ ...b, pelvis, neck }, style, 0, raise)
  return {
    shift, residual, tilt, raise, ...legs, raised, hand: b.hand, stands: height(pelvis),
    lean: Math.atan2((pelvis.x - neck.x) * Math.sign(hand.x - shoulder.x), neck.z - pelvis.z) / rad,
    arm: Math.atan2(hand.z - shoulder.z, Math.abs(hand.x - shoulder.x)) / rad,
  }
}

// From before the front foot lands the hips and trunk carry the arm out to
// the release point; afterwards they settle over the front leg.
const carried = (t) => ease(t, -0.38, -0.02) * (1 - ease(t, 0.005, 0.39))
const height = ({ x, y }) => moundHeight(x, y, PITCHERS_MOUND)
const SHANK = 0.4545
// The front knee straightens this much from the plant to the release (Oi 2019).
const FIRMS = 8
// The straightest front knee to land on.
const LEAST_BENT = 34

// The belt tips to the side with his trunk, by this share of it.
const SIDE_SHARE = 0.36
const beltTip = (b) => b.hand * SIDE_SHARE * Math.asin(b.neck.clone().sub(b.pelvis).normalize().dot(across(b.hips)))
// Where his front hip is from the print of that foot: along the ground, and up.
function overPrint(b, [, x, y], style, roll = beltTip(b)) {
  const print = b.at([x, y, 0])
  const apart = b.pelvis.clone().sub(print).addScaledVector(across(b.hips), -HIP_HALF * b.hand * style.build).setZ(0)
  // That foot is on the slope, lower than the ground under his hips.
  const up = height(b.pelvis) - height(print) + b.pelvis.z - 0.092 + HIP_HALF * style.build * Math.sin(roll)
  return { along: apart.length(), up }
}
// The bend of the front knee there in degrees, and how far his hips must go up for another bend.
const kneeAt = ({ along, up }, s) => 2 * Math.acos(Math.min(1, Math.hypot(along, up) / (2 * SHANK * s))) / rad
const overKnee = ({ along, up }, bent, s) => Math.sqrt(Math.max(0, (2 * SHANK * s * Math.cos(bent * rad / 2)) ** 2 - along ** 2)) - up
// The knee is 28 degrees just after the release (Oi 2019) and then almost straight.
// From the landing it gives a little, then it firms up to the release.
const frontKnee = (release) => [[PLANT, release + FIRMS], [-0.09, release + FIRMS + 2], [-0.045, release + 0.7 * FIRMS], [0, release], [0.04, Math.min(28, release - 4)], [0.18, 14], [0.4, 14], [0.55, 24]]

// The least bend of the back knee while that leg is up behind him.
const KICK_BEND = [[0.05, 30], [0.16, 58], [0.25, 1], [0.35, 1], [0.44, 55]]

const reachCache = new WeakMap()
function reachFor(play, actor, style, stretch) {
  let cache = reachCache.get(play)
  if (!cache) reachCache.set(play, (cache = new WeakMap()))
  if (cache.has(actor)) return cache.get(actor)
  const s = style.stature
  // The mound is about this high under his hips at release.
  let result = settle(play, actor, style, stretch, { sink: 0, rise: 0 }, 0.18)
  // With his foot down, how far his hips must rise or sink for the bend of
  // his front knee: his own at the plant, a little less at release.
  // The ball leaves the hand of some men much nearer the rubber. They stride less.
  const shorter = clamp(0.05 + result.shift.y, 0, 0.27) / 1.47
  const hip = (t, legs, print) =>
    overPrint(place(body(play, actor, t, style, stretch, false, false, { ...result, ...legs }), style, result.shift, carried(t)), print, style)
  for (let i = 0; i < 2; i++) {
    // When the ball leaves the hand far out to his throwing side, he strides some way over there.
    const aside = clamp(-0.4 * result.hand * result.shift.x, 0, 0.1)
    const print = strideKeys(timing(style, stretch, play.deliveryCommit), style.delivery, { shorter, aside }).at(-1)
    const { bent } = style.delivery
    // He does not drop onto that leg: a man who must sink far for it lands with a straighter knee.
    const over = hip(PLANT, { sink: 0, rise: 0 }, print)
    const sink = clamp(overKnee(over, bent, s) / s, Math.min(-0.055, overKnee(over, LEAST_BENT, s) / s), 0.1)
    // A man who strides very far lands with a straighter knee.
    result.release = Math.min(bent, kneeAt(hip(PLANT, { sink, rise: 0 }, print), s)) - FIRMS
    const rise = clamp(overKnee(hip(0, { sink: 0, rise: 0 }, print), result.release, s) / s, -0.1, 0.12)
    result = { ...settle(play, actor, style, stretch, { sink, rise }, result.stands), release: result.release, shorter, aside }
  }
  cache.set(actor, result)
  return result
}

// Turn of the head from the plate, degrees.
const lookKeys = (m) => [
  [-2.3, 14],
  [m.lift, 24],
  [m.top, 40],
  [-0.4, 38],
  [-0.3, 32],
  [-0.14, 13],
  [0, 0],
  [0.15, -24],
  [0.4, -14],
  [0.8, 0],
]
// How much of the trunk's forward tilt is in the pelvis. The rest is in the spine.
const PELVIS_SHARE = 0.5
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
const STILL_BENT = 55 * rad
// With a ball coming right back at him the foot behind him stays up, and comes through to
// where he stands for the ball. When it lands, when his body has gone over to the ball,
// and when the front foot, which waits for it, is down again.
export function freeLeg(ballAt, steps, side) {
  const lands = Math.max(clamp(ballAt - 0.34, 0.62, 0.92), steps.landed(side, ballAt - 0.02)?.land ?? 0)
  const follows = Math.max(lands + 0.22, steps.standsAfter(-side, lands + 0.2)?.land ?? 0)
  return { lands, over: Math.min(ballAt, lands + 0.28), follows }
}

// Keep the shoulders with the turn through the first step. The arms
// follow the shoulders, then swing opposite the legs as he steps back.
function walkArms(pose, now, hand) {
  const [yaw, swing] = curve(now, [
    [0.73, 0, 0], [1.02, -27, 4], [1.21, -16, 10],
    [1.42, 0, -1], [1.6, 4, -10], [1.81, 0, 4], [HOME_S, 0, 0],
  ])
  const turnBy = hand * yaw * rad
  pose.chest += turnBy
  pose.head += 0.65 * turnBy
  pose.glove.angle += turnBy
  const axis = across(pose.chest)
  for (const [i, arm] of pose.arms.entries()) {
    for (const joint of [arm.shoulder, arm.elbow, arm.hand])
      joint.sub(pose.neck).applyAxisAngle(up, -turnBy).add(pose.neck)
    const wind = (i ? -hand : hand) * swing * rad
    for (const joint of [arm.elbow, arm.hand])
      joint.sub(arm.shoulder).applyAxisAngle(axis, wind).add(arm.shoulder)
  }
}

export function delivery(play, actor, now, style, pose, weight,
  { resetAt, hurry, fieldTurn = 0, throwOver = false, stepping = false, stay = false, bent = 0, oneLeg = null }) {
  const t = stay ? finishClock(now, style.delivery.lands) : now
  const stretch = throwOver || play.actors.some((a) => !a.fielding && a.id !== play.batter)
  const reach = reachFor(play, actor, style, stretch)
  const { residual, raise: armUp } = reach
  const b = place(body(play, actor, t, style, stretch, throwOver, stay, reach), style, reach.shift, carried(t))
  const { hand, at, heading, m, e, form } = b
  const walkPlan = stay && walkOf(actor, b.spins)
  const spun = walkPlan === SPUN_WALK && t > 0.3
  // With a ball coming right back at him he does not come up out of his finish.
  if (bent) {
    const up = b.neck.clone().sub(b.pelvis)
    const more = bent * Math.max(0, STILL_BENT - up.angleTo(new V(0, 0, 1))) * ease(t, 0.2, 0.36)
    if (more) b.neck.copy(b.pelvis).add(up.applyAxisAngle(new V(0, 0, 1).cross(forward(home)).normalize(), more))
  }
  // He is still on his front leg then, with the other one up behind him. It comes
  // through and lands on the way down to the ball, and only then does the front foot move.
  const lands = oneLeg?.lands
  const hangs = oneLeg && t > 0.3 ? 0.3 + (t - 0.3) * 0.12 / (lands - 0.44) : t
  const s = style.stature
  // He bends at the hip joints, so the belt tips with the trunk.
  const spine = b.neck.clone().sub(b.pelvis).normalize()
  pose.hipPitch = lerp(pose.hipPitch ?? 0, PELVIS_SHARE * Math.asin(spine.dot(forward(b.hips))), weight)
  // The raised back leg takes its side of the belt up with it.
  const beltRoll = weight * hand * (spun ? 1 - ease(t, 0.48, 0.56) : 1) * (beltTip(b) -
    0.3 * ease(t, 0.06, 0.24) * (1 - ease(t, 0.34, 0.53)))
  // From the landing on he goes up over the braced front leg.
  const braced = ease(t, PLANT, PLANT + 0.025) * (1 - ease(t, 0.42, 0.55))
  if (braced) {
    const rise = braced * overKnee(overPrint(b, strideKeys(m, form, reach).at(-1), style, hand * beltRoll), curve(t, frontKnee(reach.release))[0], s)
    b.pelvis.z += rise
    b.neck.z += rise
  }
  // The recording has him in one place the whole time: on the rubber, or near
  // his finish. Stand him where he finished until his feet have taken him there.
  if (stay && now > 0.3) {
    const [x, y] = pelvisAfter[b.spins ? 'spun' : 'stay'].at(-1).slice(1)
    const there = at([x, y - reach.shorter, 0]).sub(pose.pelvis).setZ(0)
      .multiplyScalar(1 - ease(now, walkPlan.from, HOME_S - 0.05))
    for (const v of [pose.pelvis, pose.neck, ...pose.arms.flatMap((arm) => [arm.shoulder, arm.elbow, arm.hand])]) v.add(there)
  }
  // So does a man with the ball coming right back at him: he goes from there to the ball.
  if (oneLeg && t > 0.3) {
    const there = b.pelvis.clone().sub(pose.pelvis).setZ(0).multiplyScalar(1 - ease(t, Math.min(lands - 0.06, oneLeg.over - 0.36), oneLeg.over))
    for (const v of [pose.pelvis, pose.neck, ...pose.arms.flatMap((arm) => [arm.shoulder, arm.elbow, arm.hand])]) v.add(there)
  }
  const fieldNeck = pose.neck.clone()
  const fieldChest = pose.chest
  if (!throwOver) {
    pose.pelvis.lerp(b.pelvis, weight)
    pose.neck.lerp(b.neck, weight)
    pose.chest = lerp(pose.chest, b.chest, weight)
    pose.hips = lerp(pose.hips, b.hips, weight)
    if (spun) {
      // Let the turn carry his weight onto the drive leg. Rise into the
      // first step and stay tall over the supporting foot on the way up.
      // Seconds, lateral metres, depth and height scaled by stature, degrees.
      const [x, depth, height, yaw] = curve(now, [
        [0.67, 0.08, 1.52, 0.943, -66],
        [0.86, 0.049, 1.55, 0.945, -66],
        [1.02, -0.05, 1.48, 0.927, -50],
        [1.21, -0.101, 1.312, 0.842, -21],
        [1.40, -0.1, 0.89, 0.898, -4],
        [1.60, 0, 0.45, 0.845, 3],
        [1.77, 0.012, 0.15, 0.92, 0],
        [HOME_S, 0, 0, 0.92, 0],
      ])
      const load = ease(t, 0.395, 0.54)
      const follow = 1 - ease(now, 0.89, 1.32)
      const lateral = x + (form.closed + reach.aside) * follow
      const along = depth + 1.47 * (form.stride - 1) * follow - reach.shorter * (1 - ease(now, 0.9, 1.6))
      const shift = at([lateral, along, height])
        .sub(pose.pelvis).multiplyScalar(load * (1 - ease(now, 1.72, HOME_S)))
      for (const v of [pose.pelvis, pose.neck, b.pelvis, b.neck]) v.add(shift)
      const facing = heading(lerp(-89, yaw, ease(t, 0.425, 0.53)))
      pose.hips = lerp(pose.hips, facing, ease(t, 0.3, 0.435) * (1 - ease(now, 1.7, HOME_S)))
    }
  }
  // He steps back out of the finish low, and stands up once his feet are
  // under him again.
  let low = 0
  if (!throwOver && !spun) {
    low = s * (stay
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

  // The head goes some way over with the trunk.
  pose.tip = -0.65 * Math.asin(pose.neck.clone().sub(pose.pelvis).normalize().dot(across(pose.head))) * weight

  const lifted = ease(t, m.lift, m.top) * (1 - ease(t, m.hold, -0.14))
  const stride = ease(t, m.split, -0.14)
  const drive = ease(t, -0.66, 0.02)
  pose.glove.angle = turn(pose.glove.angle, home + hand * (2.45 - 2.24 * stride + 1.8 * drive), weight)
  const finish = ease(t, 0, 0.251)
  const brace = ease(t, -0.17, 0.046)
  // Until the hands meet the glove hangs from its wrist as he stands.
  const held = weight * b.joined
  // As he reaches out he turns the thumb down, and the glove hangs from its wrist.
  const shows = ease(t, -0.56, -0.32) * (1 - ease(t, -0.23, -0.08))
  // The whole arm rolls in for that, elbow up, and the forearm goes on from there.
  pose.glove.turn = lerp(pose.glove.turn ?? 0, -1.6 * shows, held)
  pose.glove.roll = lerp(pose.glove.roll, -0.75 - 0.79 * stride + 2.95 * shows + 1.2 * brace - 0.25 * finish, held)
  pose.glove.hinge = lerp(pose.glove.hinge, 0.5 - 0.02 * stride - 0.42 * brace - 0.6 * shows, held)
  pose.glove.deviation = lerp(pose.glove.deviation, 0.065 * stride, held)
  pose.glove.close = lerp(pose.glove.close, 0.74 - 0.52 * lifted, weight)

  const windup = m.mode === 'windup'
  const drop = ease(hand * fieldTurn, 0.615, 1.53)
  const frontPath = [...e.front, ...strideKeys(m, form, reach)]
  const backPath = [...e.back, ...driveKeys(rubberSide(s), stay, form, reach.shorter, past(actor))]
  const length = (0.444 + 0.009 * weight) * style.stature
  const legPose = (side, stood) => {
    const back = side === hand
    const leg = { ...stood, hip: stood.hip.clone(), ankle: stood.ankle.clone() }
    const ankle = at(curve(back ? hangs : t, back ? backPath : frontPath))
    // Back toe along the rubber, then turned toward the plate as the heel
    // comes up behind the opening hips. Front toe closed in the air and a
    // little closed where it lands.
    const toe = back
      ? curve(hangs, [
          [-2.3, windup ? 0 : toeInSet.back],
          [windup ? e.at(-1.62) : -1.62, windup ? 0 : toeInSet.back],
          [windup ? e.at(-1.38) : -1.38, toeInSet.back],
          [-0.46, toeInSet.back],
          [-0.2, 84],
          [-0.14, 62],
          [-0.07, 44],
          [0, 26],
          // The shoe goes round with the hips and is square again to land.
          [0.15, -6],
          ...(b.spins ? [[0.3, -50], [0.4, -72], [0.53, -66]] : [[0.3, -38], [0.4, stay ? -32 : -24], [0.53, stay ? -26 : 4]]),
        ])[0]
      : curve(t, [
          [-2.3, windup ? 6 : toeInSet.front],
          [m.lift, windup ? 14 : toeInSet.front],
          [m.top, 72],
          [-0.3, 80],
          [-0.17, 32],
          [-0.14, 12],
        ])[0]
    const heel = back
      ? curve(hangs, [
          [-0.18, 0],
          [-0.14, 0.24],
          [-0.08, 0.76],
          [0, 1.45],
          // Behind him the toe points on along the shin.
          [0.12, 1.65],
          [0.24, 2.55],
          [0.33, 2.55],
          [0.42, 1.6],
          [0.53, 0],
        ])[0]
      : curve(t, [
          [m.lift, 0],
          [m.top, 0.4],
          [-0.5, 0.16],
          [-0.3, 0.2],
          [-0.17, 0.12],
          [-0.14, 0],
        ])[0]
    if (spun && back) {
      // Carry the swinging shin past the plate side of the planted shoe
      // before it comes down. Follow this pitcher's actual stride length.
      const around = ease(t, 0.315, 0.395)
      const pastFront = frontPath.at(-1)[2] + Math.max(0.30 / s, 0.29)
      ankle.y = lerp(ankle.y, at([0, pastFront, 0]).y, around)
      ankle.x = lerp(ankle.x, at([frontPath.at(-1)[1] - 0.15, 0, 0]).x, ease(t, 0.43, 0.53))
    }
    // Keep the sole at dirt height through toe-off and the front print
    // fixed through follow-through, independent of the torso blend.
    ankle.z = soleHeight(heel) + Math.max(0, ankle.z - 0.092 * s) * (back ? ease(t, -0.14, 0.12) : 1)
    if (back) ankle.addScaledVector(across(home), hand * 0.124 * drop * ease(t, 0.25, 0.5))
    const walk = stay ? walkBack(now, back, walkPlan) : null
    const steps = back
      ? ease(t, resetAt - 0.006, resetAt + 0.175)
      // Down again before the hips pull at the back one.
      : ease(t, 0.54 - 0.037 * hurry, resetAt - 0.03)
    const reset = throwOver ? 0 : walk ? walk.gone : !oneLeg ? steps
      : back ? ease(t, lands - 0.26, lands) : ease(t, lands + 0.01, oneLeg.follows)
    const footWeight = 1 - reset
    leg.ankle.lerp(ankle, footWeight)
    if (spun && !back) {
      // Only depth is partway home. Step the full width out on the
      // glove side and hold that print until the last step.
      const [first, last] = walkPlan.front
      const wide = at([-0.21, 0, 0]).x
      leg.ankle.x = lerp(lerp(ankle.x, wide, ease(now, ...first)), stood.ankle.x, ease(now, ...last))
    }
    // Swing around the other shoe on the way back. With a throw
    // behind him, the pitcher has to turn while crossing the mound.
    const liftStep = walk ? walk.swing : back && oneLeg ? 0 : Math.sin(reset * Math.PI)
    const arc = spun ? 0 : walk ? 0.04 : back
      ? 0.076 + 0.17 * ease(Math.abs(pose.hips - home), 0.22, 1.33)
      : 0.081 + 0.143 * drop
    leg.ankle.addScaledVector(across(home), side * arc * liftStep)
    // Under low hips the shoe stays near the dirt. Higher up it would come beside the
    // hip, and the knee would flip over to its other side in one picture.
    const room = walk ? 1 : ease(pose.pelvis.z / s, 0.45, 0.8)
    // Clear the dirt early on the low steps, before the shoe travels back.
    leg.ankle.z += spun ? 0.045 * liftStep ** 0.8 : (back ? 0.137 : 0.162) * liftStep * lerp(0.2, 1, room)
    leg.heel = lerp(leg.heel, heel, footWeight)
    if (!spun) {
      leg.toe = turn(leg.toe, heading(toe), footWeight)
    } else if (back) {
      leg.toe = turn(heading(lerp(toe, -36, ease(t, 0.43, 0.52))), stood.toe, reset)
    } else {
      const [first, last] = walkPlan.front
      const [swing] = curve(now, [[first[0], -15], [1.01, -48], [first[1], -10]])
      leg.toe = turn(heading(lerp(toe, swing, ease(t, 0.3, 0.41))), stood.toe, ease(now, ...last))
    }
    leg.hip
      .copy(pose.pelvis)
      .addScaledVector(across(pose.hips), side * HIP_HALF * style.build * Math.cos(beltRoll))
    leg.hip.z -= side * HIP_HALF * style.build * Math.sin(beltRoll)
    // The hips pull the back toe off the rubber and along the dirt once
    // that leg is straight. Nothing moves the front shoe while it is down.
    // In the finish that knee stays bent and lower than the hip, and the shin kicks up from it.
    if (back && t > 0.05 && !throwOver) {
      const folded = curve(hangs, KICK_BEND.map(([at, d]) => [at, d === 1 ? form.kickBend : d]))[0] * weight * rad
      const swung = leg.ankle.clone().sub(leg.hip)
      swung.clampLength(0, lerp(swung.length(), Math.min(swung.length(), 2 * SHANK * s * Math.cos(folded / 2)), ease(t, 0.05, 0.12) * (1 - ease(hangs, 0.46, 0.52))))
      leg.ankle.copy(leg.hip).add(swung)
    }
    if (back && t < 0.1) {
      const stepSpan = leg.ankle.clone().sub(leg.hip)
      const span = Math.sqrt(Math.max(0, (2.015 * length) ** 2 - stepSpan.z ** 2))
      if (stepSpan.setZ(0).length() > span)
        leg.ankle.copy(stepSpan.setLength(span).add(leg.hip).setZ(leg.ankle.z))
    }
    // Once the back foot is down he takes his weight off the front one and
    // picks it up, then does the same with the back one.
    const lets = back ? 1 - ease(t, resetAt - 0.1, resetAt + 0.05) : 1 - ease(t, 0.515 - 0.185 * hurry, 0.555 + 0.045 * hurry)
    const goes = back ? ease(t, resetAt, resetAt + 0.05) : ease(t, 0.54 - 0.2 * hurry, 0.57 + 0.04 * hurry)
    const off = back ? 0 : ease(t, lands - 0.1, lands + 0.06)
    const grip = walk ? walk.grip : oneLeg ? Number(!back) - off : lets
    const lifted = walk ? 1 - grip : oneLeg ? off : goes
    const swinging = !back && t < PLANT ? 1 : airborne(leg.ankle, leg.heel)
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
    withinReach(leg.hip, leg.ankle, length, Math.max(lifted, swinging))
    let opening = side * 0.04
    if (spun) {
      // Relax the knee guides as the drive foot comes down. Let the toes
      // steer each knee once the leg is free to swing.
      opening += hand * (back
        ? lerp(0.5, 0.29, ease(t, 0.43, 0.52)) * ease(t, 0.4, 0.5) * (1 - ease(now, 1, 1.4))
        : -lerp(1.18, 0.32, ease(t, 0.43, 0.53)) * ease(t, 0.3, 0.42) * (1 - ease(now, 0.85, 1.05)))
    }
    return {
      ...legTarget(leg.hip, leg.ankle, leg.toe, leg.heel, pose.hips, length, opening), grip,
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

  if (!weight) {
    // The pitching motion ends before the walk back does. Keep both arms
    // with the collar as he steps low and settles over his feet, just as
    // the blend below does. A man fielding a ball needs his glove on it.
    const shift = pose.neck.clone().sub(fieldNeck)
    for (const { shoulder, elbow, hand } of pose.arms) {
      shoulder.add(shift)
      elbow.addScaledVector(shift, stay ? 1 : 0.5)
      if (stay) hand.add(shift)
    }
    if (spun) walkArms(pose, now, hand)
    return pose
  }
  // Hands together at the chest until they split, then each arm by its own
  // joint angles.
  const sh = shoulders(b, style)
  const gather = b.neck.clone().addScaledVector(sh.axes.fwd, 0.25).addScaledVector(forward(home), 0.05)
  // Bring the joined hands up with the knee. Start them down before
  // the split so the throwing arm can swing down into its backswing.
  const raise = ease(t, m.start, m.top) * (1 - ease(t, lerp(m.top, m.split, 0.5), m.split + 0.07))
  gather.z += s * lerp(form.setHands, form.raise, raise * (stretch ? 0.5 : 1))
  const free = ease(t, m.split, m.split + 0.09)
  const upper = 0.35 * s
  for (const [i, side] of [-1, 1].entries()) {
    const throwing = side === hand
    const arm = pose.arms[i]
    const fk = throwing
      ? throwingArm(b, style, t, armUp)
      : { shoulder: sh.glove, ...limb(sh.glove, sh.axes, -1, curve(t, gloveKeys(m.split, form)), upper, upper) }
    const pole = fk.elbow.clone().sub(fk.shoulder.clone().lerp(fk.hand, 0.5))
    // The last few centimetres to the recorded release point: all of it as
    // the ball goes, none once the arm is past.
    if (throwing) {
      fk.hand.addScaledVector(residual, ease(t, -0.16, 0) * (1 - ease(t, 0, 0.07)))
      // Fingers peel off in the pitch direction. Let the hand follow
      // that tangent briefly before the arm drops across the body.
      const peel = 1 - ease(Math.abs(t), 0.002, t < 0 ? 0.026 : 0.014)
      if (peel) {
        const speed = lerp(28, 19.7, ease(t, -0.01, 0))
        const v = new V(...(play.ball[0][2] ?? [0, -1, 0])).setLength(speed)
        fk.hand.lerp(b.release.clone().addScaledVector(v, t), peel)
      }
      const reach = fk.hand.clone().sub(fk.shoulder)
      // The straight arm pulls the hand off that line.
      const span = reach.length()
      reach.clampLength(0, Math.max((t < 0 ? 0.728 : 0.718) * s, span * (1 - 0.2 * ease(t < 0 ? -t : t - 0.002, 0, 0.006))))
      fk.hand.copy(fk.shoulder).add(reach)
      // The shoulder blade can travel a little farther on a high release.
      fk.shoulder.addScaledVector(reach, 0.03 * ease(reach.length() / s, 0.702, 0.775))
    }
    const outward = sh.axes.side.clone().multiplyScalar(throwing ? 1 : -1)
    const wrist = gather.clone().addScaledVector(outward, 0.03)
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
    if (weight < 1 || low) {
      const fromField = fieldChest - pose.chest
      const fromPitch = b.chest - pose.chest
      const fieldBend = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
      for (const v of [arm.shoulder, arm.hand])
        v.sub(fieldNeck).applyAxisAngle(up, fromField).add(pose.neck)
      // As he reaches for a hit, the hand leaves the moving chest for
      // its fielding target. At zero weight it must be on that target.
      if (!stay) arm.hand.z += low * (1 - weight)
      for (const v of [fk.shoulder, wrist])
        v.sub(b.neck).applyAxisAngle(up, fromPitch).add(pose.neck)
      pole.applyAxisAngle(up, fromPitch).lerp(fieldBend.applyAxisAngle(up, fromField), 1 - weight)
    }
    arm.shoulder.lerp(fk.shoulder, weight)
    arm.hand.lerp(wrist, weight)
    const axis = arm.hand.clone().sub(arm.shoulder).normalize()
    pole.addScaledVector(axis, -pole.dot(axis)).normalize()
    arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, (0.343 + 0.007 * weight) * style.stature))
    if (spun && throwing && t < 0.57) {
      // As the drive knee comes around, let the loose arm swing clear
      // toward the plate. Move the whole arm about the shoulder.
      const clear = 0.6 * ease(t, 0.3, 0.39) * (1 - ease(t, 0.45, 0.57))
      for (const point of [arm.elbow, arm.hand])
        point.sub(arm.shoulder).applyAxisAngle(across(home), clear).add(arm.shoulder)
    }
    if (throwing) {
      // Keep the index and middle finger on the seams through the release
      // knot. Turn the palm toward home, then let it roll over, thumb down.
      arm.followThrough = followThrough(t) * weight
      arm.open = lerp(arm.open, 0.5 * ease(t, 0, 0.03) - 0.25 * ease(t, 0.05, 0.16), weight)
      arm.ballGrip = 1 - spring(t, 0, 0.07)
      arm.thumbLift = 0.24 * ease(t, -0.012, -0.001) * (1 - ease(t, 0.005, 0.039))
      arm.roll =
        (1.025 * ease(t, -0.156, -0.005) - 0.9 * ease(t, 0.004, 0.06)) *
        (1 - ease(t, 0.2, 0.42))
      arm.hinge = 0.4 * arm.ballGrip - 0.75 * ease(t, 0.004, 0.04) * (1 - ease(t, 0.1, 0.32))
      const snap = ease(t, -0.1, -0.003) * (1 - ease(t, 0.006, 0.04))
      arm.roll -= 0.15 * snap
      arm.hinge += 0.3 * snap
      arm.deviation = -0.33 * snap
      if (t < 0 && play.ball[0][0] === 0) pose.heldBall = arm.hand
      // fitMound lifts the man but not the pitch: it takes this much off the
      // hand again. Give it the elbow that goes with the hand as drawn.
      const lifted = throwOver ? 0 : reach.raised * weight * (1 - ease(Math.abs(t), 0, 0.12))
      if (lifted) {
        arm.elbowOnMound = arm.elbow
        arm.hand.z += lifted
        arm.elbow = joint(arm.shoulder, arm.hand, pole, 0.35 * s)
      }
    }
  }
  if (spun && now > 0.73) walkArms(pose, now, hand)
  return pose
}
