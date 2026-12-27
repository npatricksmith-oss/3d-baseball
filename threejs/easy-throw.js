// A soft overhand throw with time in hand, over a short way: he plays catch. He walks into
// it upright, the ball goes from his chest straight up past his ear, never down and behind
// him, and the arm drops at his side after it. His front foot is down long before the
// release, his back foot walks on through, and the glove hangs low in front of him all the
// time. Read frame by frame from film: see MOTION-REFERENCES.md. Times are seconds from the
// release, angles are those of throw-arm.js.
import { clamp } from './axes.js'
import { jumps } from './jump-throw.js'
import { onTheRun } from './run-throw.js'

// The game names the throw he chose. Without a name it is one if it is this soft, he had this
// long to make it and it leaves above his chest. Metres per second, seconds, metres.
const SOFT = 21
const UNHURRIED = 0.75
const OVER = 1.3
export const easy = (event) => {
  if (!event?.target || event.throwAt == null) return false
  const role = event.actor.id & 127
  if (role === 2 || role >= 7 || jumps(event) || onTheRun(event)) return false
  return event.kind ? event.kind === 'easy'
    : event.releasePace < SOFT && event.releaseHeight > OVER && event.throwAt - event.at > UNHURRIED
}

export const ARM = [
  [-0.7, 10, 34, 10, 86], [-0.5, 40, 44, 16, 118], [-0.4, 66, 46, 30, 138], [-0.33, 80, 42, 52, 146], [-0.27, 90, 36, 78, 148],
  [-0.2, 98, 30, 100, 146], [-0.13, 103, 30, 126, 138], [-0.08, 105, 34, 146, 122], [-0.04, 104, 40, 130, 84], [0, 100, 46, 92, 44],
  [0.04, 88, 60, 20, 20], [0.11, 70, 74, 0, 16], [0.17, 50, 76, 4, 20], [0.25, 28, 64, 10, 28], [0.42, 12, 34, 14, 34],
]
export const GLOVE = [
  [-0.7, 26, 50, 0, 70], [-0.5, 32, 46, -20, 48], [-0.3, 34, 42, -30, 40], [-0.1, 26, 32, -24, 44], [0.05, 18, 20, -10, 50], [0.3, 14, 18, 0, 48],
]
// How far his hips and chest are closed from the target, in degrees: half as far as in a hard throw.
export const HIPS = [[-0.7, 40], [-0.45, 46], [-0.3, 34], [-0.18, 18], [-0.08, 4], [0, -4], [0.12, -12], [0.3, -6], [0.6, 0]]
export const CHEST = [[-0.7, 48], [-0.45, 62], [-0.32, 54], [-0.2, 34], [-0.12, 14], [-0.06, 0], [0, -12], [0.08, -24], [0.2, -28], [0.6, 0]]
// His trunk stays upright. The sines of its lean toward the target and to the glove side.
export const TRUNK = [
  [-0.6, 0.1, 0], [-0.4, 0.04, 0], [-0.25, 0.02, 0.02], [-0.1, 0.06, 0.06], [0, 0.13, 0.1], [0.1, 0.17, 0.08], [0.25, 0.15, 0.03], [0.5, 0.12, 0], [0.85, 0.12, 0],
]
// His front foot is down this long before the release, and that far in front of his hips at
// the release. The back one is that far behind them, leaves the ground as the ball goes and
// comes down in front of him: he walks on.
export const STEP = { land: -0.38, ahead: -0.02, behind: 0.58, leaves: -0.06, through: 0.28, on: 0.2, trails: 0.4 }
// How high his hips are through it, by stature: he stays tall.
export const HEIGHT = { step: 0.925, least: 0.87, most: 0.965, after: [[0.14, 0.935], [0.3, 0.93], [0.5, 0.925]] }
export const height = (high, stature) => clamp(high, HEIGHT.least * stature, HEIGHT.most * stature)
// How far his hips go in the last 0.24 s, and in the 0.25 s after it, by stature.
export const DRIVE = [0.32, 0.4]
// His hands part this early, and the glove goes out low in front of him.
export const PART = [-0.62, -0.46]
