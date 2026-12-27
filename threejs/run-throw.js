// A throw on the run, with no time to set his feet: he takes a slow roller with his bare
// hand, or with the glove at a full run, and throws it in the next step. He does not stride at the target. He plants the
// foot on his throwing side, goes up on that leg and lets the ball go from it, side-arm,
// with the other foot still in the air. That foot comes down after the ball is gone. Read
// frame by frame from film: see MOTION-REFERENCES.md. Times are seconds from the release.
import { bareHanded } from './bare-hand.js'
import { ease } from './axes.js'
import { jumps, PLANT as TAKE_OFF } from './jump-throw.js'
import { poseAt } from './tracks.js'

const shares = new WeakMap()
// 1 for such a throw, 0 for all others. A slow, low one is an underhand toss (`isFlip` in defense.js).
const tossed = (event) => event.releaseHeight < 1.25 && event.releasePace < 20
// Metres per second as he lets it go. With the glove he sets his feet if he is slower.
const RUNNING = [3.4, 4.2]
const gloved = ({ actor, at, throwAt, height, caughtInAir, hurry }) => {
  const role = actor.id & 127
  if (!(role >= 3 && role <= 6) || caughtInAir || !(height < 0.7) || !(hurry > 0.6)) return 0
  const way = poseAt(actor.track, throwAt + 0.03).position.sub(poseAt(actor.track, throwAt - 0.03).position)
  return ease(way.length() / 0.06, ...RUNNING)
}
export function onTheRun(event) {
  if (jumps(event)) return 1
  if (!event || event.throwAt == null || event.throwAt - event.at > 0.85 || !event.target || event.bag || event.touches?.length || event.tags?.length ||
      event.riseAt || event.diving || event.reachOnly || event.pickoff || event.hop || tossed(event)) return 0
  if (!shares.has(event)) {
    const { at, throwAt, actor } = event
    const far = poseAt(actor.track, throwAt).position.distanceTo(poseAt(actor.track, at).position)
    const pace = far / (throwAt - at)
    shares.set(event, (1 - ease(throwAt - at, 0.72, 0.85)) * (bareHanded(event) ? ease(pace, 1.2, 2) : gloved(event)))
  }
  return shares.get(event)
}

// How many steps he has from the pickup to that foot: the next one, or more if it is far.
export const stepsTo = (event) => {
  const { actor, at, throwAt } = event
  if (jumps(event)) return Math.max(1, Math.round((throwAt + TAKE_OFF.land + 0.09 - at) / 0.24))
  const far = poseAt(actor.track, throwAt).position.distanceTo(poseAt(actor.track, at).position)
  return Math.max(far > 2.7 ? 2 : 1, Math.round((throwAt - at) / 0.24) - 1)
}

// As he comes off that foot it folds up under him: this far behind his hips and off the
// ground, by stature. Both feet are in the air for a moment.
export const FOLD = { behind: 0.2, up: 0.32 }

// The foot he throws from is down between these, and under him in the middle of it. The
// other one lands this long after the ball, that far in front of him.
export const PLANT = { land: -0.24, under: -0.02, off: 0.06, next: 0.19, ahead: 0.42, carries: 0.07 }

// On its way there it trails behind him, then swings out long and straight at the target.
// From his hips: toward the target, to the glove side, and up from the ground, by stature.
export const SWING = [
  [-0.4, -0.2, 0.16, 0.14], [-0.3, -0.18, 0.22, 0.26], [-0.2, 0.18, 0.2, 0.36], [-0.15, 0.46, 0.1, 0.44],
  [-0.1, 0.69, 0.11, 0.52], [-0.06, 0.81, 0.1, 0.53], [0, 0.82, 0.1, 0.46], [0.05, 0.76, 0.08, 0.36], [0.1, 0.66, 0.08, 0.24],
  [0.15, 0.54, 0.08, 0.12], [0.19, 0.44, 0.08, 0.06],
]
// How far the toes point down in it, in radians.
export const TOES = [[-0.4, 0.7], [-0.2, 0.9], [-0.1, 0.3], [-0.03, -0.1], [0.17, -0.2]]

// How far his hips and chest are closed from the target, in degrees.
export const HIPS = [
  [-0.5, 40], [-0.4, 62], [-0.3, 78], [-0.2, 82], [-0.12, 70], [-0.06, 42], [0, 14], [0.05, 2], [0.1, -4], [0.2, -10],
]
export const CHEST = [
  [-0.5, 58], [-0.4, 80], [-0.3, 96], [-0.2, 102], [-0.12, 90], [-0.07, 64], [-0.035, 38], [0, 16], [0.04, 2],
  [0.1, -7], [0.2, -12],
]

// His trunk, as the sines of its lean toward the target and to his glove side. It comes up
// out of the pickup over that leg, and leans back from the target as he throws.
export const TRUNK = [
  [-0.5, 0, -0.93], [-0.36, -0.1, -0.92], [-0.27, -0.13, -0.88], [-0.2, -0.13, -0.79], [-0.15, -0.12, -0.65],
  [-0.1, -0.12, -0.42], [-0.06, -0.14, -0.2], [0, -0.18, 0.04], [0.05, -0.2, 0.12], [0.12, -0.18, 0.14], [0.2, -0.13, 0.1],
  [0.34, 0.04, 0.05], [0.55, 0.12, 0], [0.85, 0.12, 0],
]
// With more time than that he is up from the ball first, and does not bow so low again.
export const stoops = (release, { at, throwAt }) =>
  1 - 0.5 * ease(throwAt - at, 0.55, 0.65) * (1 - ease(release, -0.2, -0.08))
// How high his hips are, by stature: up on that leg well before the ball goes.
export const HEIGHT = [[-0.42, 0.86], [-0.32, 0.92], [-0.22, 0.95], [-0.13, 0.97], [-0.05, 0.98]]
// That shoulder is lower than the other one until the arm comes through, by stature.
export const DROP = [[-0.5, 0], [-0.36, 0.05], [-0.14, 0.055], [0, 0.01], [0.15, 0]]
// His face stays down over the ball until then.
export const LOOKS = [-0.22, -0.06]
// When it leaves the bend of the pickup, seconds from the release.
export const rises = ({ at, throwAt, bare }) => {
  const from = -Math.min(0.5, throwAt - at - (bare ? 0.0 : 0.1))
  return [from, from + (bare ? 0.28 : 0.24)]
}

// His arm, in the angles of throw-arm.js. The hand goes from the ground straight out to the
// side, long. Level with his shoulder it comes round with the chest, never up beside his cap.
export const ARM = [
  [-0.5, 30, 24, -10, 24],
  [-0.4, 44, 12, -10, 12],
  [-0.32, 60, 0, 0, 10],
  [-0.24, 76, -14, 20, 14],
  [-0.18, 84, -20, 50, 34],
  [-0.14, 82, -16, 78, 80],
  [-0.1, 72, -8, 88, 108],
  [-0.07, 64, 0, 104, 98],
  [-0.045, 64, 8, 108, 72],
  [-0.02, 74, 20, 78, 40],
  [0, 76, 34, 44, 22],
  [0.02, 74, 52, 20, 18],
  [0.05, 76, 74, 10, 20],
  [0.1, 78, 94, 10, 20],
  [0.2, 66, 108, 6, 28],
  [0.32, 42, 110, 10, 44],
  [0.44, 18, 74, 16, 44],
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
  [-0.5, 78, 10, -6, 34],
  [-0.36, 86, 6, 0, 26],
  [-0.24, 94, 2, 0, 20],
  [-0.14, 94, 4, -4, 26],
  [-0.07, 66, 10, -14, 62],
  [0, 40, 16, -20, 82],
  [0.08, 30, 22, -16, 96],
  [0.2, 26, 28, -12, 98],
  [0.36, 20, 28, 0, 90],
]
