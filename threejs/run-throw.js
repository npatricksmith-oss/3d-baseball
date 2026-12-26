// A throw on the run, with no time to set his feet: he takes a slow roller with his bare
// hand and throws it in the next step. He does not stride at the target. He plants the
// foot on his throwing side, goes up on that leg and lets the ball go from it, side-arm,
// with the other foot still in the air. That foot comes down after the ball is gone. Read
// frame by frame from film: see MOTION-REFERENCES.md. Times are seconds from the release.
import { bareHanded } from './bare-hand.js'
import { ease } from './axes.js'
import { poseAt } from './tracks.js'

const shares = new WeakMap()
// 1 for such a throw, 0 for all others. A slow, low one is an underhand toss (`isFlip` in defense.js).
const tossed = (event) => event.releaseHeight < 1.25 && event.releasePace < 20
export function onTheRun(event) {
  if (!bareHanded(event) || event.throwAt == null || !event.target || event.bag || event.touches?.length || event.riseAt || tossed(event)) return 0
  if (!shares.has(event)) {
    const { at, throwAt, actor } = event
    const far = poseAt(actor.track, throwAt).position.distanceTo(poseAt(actor.track, at).position)
    const pace = far / (throwAt - at)
    shares.set(event, (1 - ease(throwAt - at, 0.62, 0.72)) * ease(pace, 1.2, 2))
  }
  return shares.get(event)
}

// The foot he throws from is down between these, and under him in the middle of it. The
// other one lands this long after the ball, that far in front of him.
export const PLANT = { land: -0.24, under: -0.02, off: 0.06, next: 0.13, ahead: 0.42 }

// On its way there it trails behind him, then swings out long and straight at the target.
// From his hips: toward the target, to the glove side, and up from the ground, by stature.
export const SWING = [
  [-0.4, -0.2, 0.16, 0.14], [-0.3, -0.18, 0.24, 0.24], [-0.2, -0.08, 0.36, 0.34], [-0.13, 0.12, 0.34, 0.33],
  [-0.07, 0.38, 0.22, 0.3], [-0.03, 0.51, 0.14, 0.29], [0, 0.56, 0.1, 0.27], [0.05, 0.58, 0.08, 0.19], [0.12, 0.48, 0.08, 0.06],
]
// How far the toes point down in it, in radians.
export const TOES = [[-0.4, 0.7], [-0.2, 0.9], [-0.07, 0.35], [0.02, -0.15], [0.12, -0.2]]

// How far his hips and chest are closed from the target, in degrees.
export const HIPS = [
  [-0.5, 40], [-0.4, 62], [-0.3, 78], [-0.2, 82], [-0.12, 70], [-0.06, 42], [0, 14], [0.05, 2], [0.1, -4], [0.2, -10],
]
export const CHEST = [
  [-0.5, 50], [-0.4, 80], [-0.3, 96], [-0.2, 102], [-0.12, 90], [-0.07, 64], [-0.035, 38], [0, 16], [0.04, 2],
  [0.1, -7], [0.2, -12],
]

// His trunk, as the sines of its lean toward the target and to his glove side. It comes up
// out of the pickup over that leg, and leans back from the target as he throws.
export const TRUNK = [
  [-0.5, 0, -0.9], [-0.36, -0.15, -0.86], [-0.27, -0.22, -0.78], [-0.2, -0.26, -0.62], [-0.13, -0.28, -0.4],
  [-0.07, -0.29, -0.15], [0, -0.29, 0.08], [0.05, -0.28, 0.13], [0.12, -0.23, 0.14], [0.2, -0.13, 0.1], [0.34, 0.04, 0.05],
  [0.55, 0.12, 0], [0.85, 0.12, 0],
]
// How high his hips are, by stature: up on that leg well before the ball goes.
export const HEIGHT = [[-0.32, 0.88], [-0.22, 0.93], [-0.13, 0.96], [-0.05, 0.97]]
// That shoulder is lower than the other one until the arm comes through, by stature.
export const DROP = [[-0.5, 0], [-0.36, 0.05], [-0.14, 0.055], [0, 0.01], [0.15, 0]]
// His face stays down over the ball until then.
export const LOOKS = [-0.26, -0.08]
// When it leaves the bend of the pickup, seconds from the release.
export const RISES = [-0.5, -0.3]

// His arm, in the angles of throw-arm.js. The hand goes from the ground straight out to the
// side, long. Level with his shoulder it comes round with the chest, never up beside his cap.
export const ARM = [
  [-0.5, 30, 24, -10, 24],
  [-0.4, 44, 12, -10, 12],
  [-0.32, 60, 0, 0, 10],
  [-0.24, 74, -14, 10, 12],
  [-0.17, 82, -20, 30, 20],
  [-0.11, 85, -15, 66, 36],
  [-0.065, 82, -8, 90, 48],
  [-0.035, 79, 6, 92, 44],
  [-0.014, 77, 22, 70, 33],
  [0, 76, 34, 44, 22],
  [0.02, 74, 52, 20, 18],
  [0.05, 76, 74, 10, 20],
  [0.1, 90, 92, 20, 28],
  [0.2, 102, 104, 24, 38],
  [0.32, 82, 102, 24, 50],
  [0.44, 28, 74, 16, 44],
]
// About one throw in ten leaves lower than that. The elbow comes down to his ribs for it and
// the forearm goes round below it. In the same angles, for a ball that leaves at his belt.
// `slot` is the one of throw-arm.js.
const LOW = [-42, 0, -62, 14]
export function lowArm(release, slot) {
  const share = ease(slot, 0.35, 0.95) * ease(release, -0.14, -0.02) * (1 - ease(release, 0.02, 0.14))
  return LOW.map((a) => a * share)
}
// The glove is as far out on the other side, and comes in as he turns.
export const GLOVE = [
  [-0.5, 66, 14, -10, 40],
  [-0.36, 86, 6, 0, 26],
  [-0.24, 94, 2, 0, 20],
  [-0.14, 94, 4, -4, 26],
  [-0.07, 72, 10, -14, 66],
  [0, 48, 16, -20, 88],
  [0.08, 34, 22, -16, 96],
  [0.2, 26, 28, -12, 98],
  [0.36, 20, 28, 0, 90],
]
