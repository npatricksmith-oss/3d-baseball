// An underhand toss: the short, soft throw a fielder makes to a man close by. His hand
// takes the ball down out of the glove and back past his thigh on a long arm, his front
// foot steps at the target, and the arm swings through beside that knee and on up at the
// target. It is one pendulum, with no bent elbow at his side and no wind-up. Read frame by
// frame from film: see MOTION-REFERENCES.md. Times are seconds from the release.
import { across, clamp, ease, forward, lerp } from './axes.js'
import { curve } from './kinetics.js'

// The game names the throw he chose. Without a name a low, slow one is a toss: a hard ball
// from as low is thrown side-arm. Metres, and metres per second.
const LOW = 1.25
const SLOW = 20
export const flips = (event) => Boolean(event?.target) && event.throwAt != null &&
  (event.kind ? event.kind === 'flip' : event.releaseHeight < LOW && event.releasePace < SLOW)

// How much of the swing he has the time for, from the catch to the release.
const TIME = [0.3, 0.5]
export const swings = (event) => ease(event.throwAt - event.at, ...TIME) * lerp(0.35, 1, firm(event))

// A softer toss is a smaller one: the arm goes back and up less far, he turns less and his
// step is shorter. From the share of his full throw that he puts into it.
const FIRM = [0.3, 0.55]
export const firm = (event) => (event.share == null ? 1 : ease(event.share, ...FIRM))
const SOFTER = 0.6

// Where the arm hangs, in degrees from straight down toward the target, and how long it
// is, by stature.
const SWING = [
  [-0.42, 32], [-0.34, 14], [-0.27, -10], [-0.2, -30], [-0.14, -36], [-0.09, -26], [-0.05, -6], [-0.025, 14], [0, 38],
  [0.03, 54], [0.07, 66], [0.12, 76], [0.2, 84], [0.3, 78], [0.42, 60], [0.6, 24], [0.8, 8],
]
const LENGTH = [
  [-0.42, 0.46], [-0.34, 0.52], [-0.27, 0.6], [-0.2, 0.65], [-0.05, 0.655], [0, 0.645], [0.07, 0.655], [0.24, 0.64], [0.4, 0.6], [0.8, 0.58],
]
// How far it is out from the shoulder, away from his body, so that it clears the thigh.
const OUT = [[-0.42, -0.1], [-0.3, 0.02], [-0.2, 0.05], [0, 0.03], [0.1, -0.02], [0.4, 0.02], [0.8, 0.04]]
// As he lets it go, for a ball that leaves at the usual height.
export const LETS_GO = { angle: 38, length: 0.645, out: 0.03 }

const deg = Math.PI / 180
function hangs(angle, length, out, { aim, side, stature }) {
  return forward(aim).multiplyScalar(length * stature * Math.sin(angle * deg))
    .addScaledVector(across(aim), side * out * stature)
    .setZ(-length * stature * Math.cos(angle * deg))
}
// From his shoulder to the ball at the release.
export const atRelease = (body) => hangs(LETS_GO.angle, LETS_GO.length, LETS_GO.out, body)

// His hand on that swing. The ball leaves it at `ball`, with his shoulder at `last` then:
// the swing gives way to it just before and after. `share` is how far back it goes.
export function pendulum(release, { shoulder, last, ball, share, firm = 1, ...body }) {
  const to = ball.clone().sub(last)
  const on = to.dot(forward(body.aim))
  const near = release < 0 ? ease(release, -0.2, 0) : 1 - ease(release, 0.02, 0.2)
  const angle = Math.atan2(on, -to.z) / deg
  const swing = curve(release, SWING)[0]
  const back = release < 0 ? lerp(Math.max(swing, 8), swing, share)
    : Math.min(swing, lerp(LETS_GO.angle + SOFTER * (swing - LETS_GO.angle), swing, firm))
  const hand = hangs(
    back + near * (angle - LETS_GO.angle),
    curve(release, LENGTH)[0] + near * (Math.hypot(on, to.z) / body.stature - LETS_GO.length),
    curve(release, OUT)[0] + near * (body.side * to.dot(across(body.aim)) / body.stature - LETS_GO.out),
    body,
  )
  hand.clampLength(0, 0.68 * body.stature)
  // Exactly on the ball as it leaves.
  if (release === 0) hand.copy(to)
  return hand.add(shoulder)
}

// How far his hips and his chest are closed from the target, in degrees. That shoulder goes
// back with the arm and comes through with it.
export const HIPS = [[-0.45, 34], [-0.3, 38], [-0.2, 28], [-0.1, 8], [0, -6], [0.1, -14], [0.25, -14], [0.6, 0]]
export const CHEST = [[-0.45, 30], [-0.3, 38], [-0.2, 30], [-0.12, 12], [-0.05, -8], [0, -20], [0.08, -30], [0.2, -32], [0.6, 0]]

// His trunk, as the sine of its lean at the target. It stays over his front leg as his hand
// passes that knee, and comes up as he walks on after the ball.
export const TRUNK = [
  [-0.5, 0.7, 0], [-0.3, 0.72, 0], [-0.13, 0.72, 0], [0, 0.66, 0], [0.12, 0.57, 0], [0.3, 0.4, 0], [0.55, 0.16, 0], [0.85, 0.12, 0],
]
// How high his hips are then, by stature: low through the step, and up over the front leg.
export const HEIGHT = { step: 0.75, least: 0.75, most: 0.9, after: [[0.14, 0.87], [0.3, 0.925], [0.5, 0.925]] }
// How far his hips go at the target in the last 0.24 s, and in the 0.25 s after it, by stature.
export const DRIVE = [0.52, 0.44]
// His front foot is down this long before the release, that far in front of his hips at the
// release. The back one is that far behind them, leaves the ground with the ball and comes
// down again after it.
const STEP = { land: -0.13, ahead: 0.36, behind: 0.58, leaves: -0.01, through: 0.38, on: 0.16, trails: 1.1 }
// How big the step, the turn and the way of his hips are in this toss.
// With little time it is a small one.
export const size = (event) => lerp(SOFTER, 1, firm(event)) * lerp(0.4, 1, ease(event.throwAt - event.at, ...TIME))
export const stepOf = (event) => ({ ...STEP, ahead: STEP.ahead * size(event), behind: STEP.behind * size(event), on: STEP.on * size(event) })
// The glove goes with the front shoulder, out of the way of the ball. From the neck: out to
// that side, ahead and up, by stature.
export const GLOVE = [
  [-0.45, 0.04, 0.32, -0.42], [-0.3, 0.16, 0.34, -0.36], [-0.15, 0.27, 0.26, -0.36], [0, 0.35, 0.08, -0.44], [0.12, 0.38, -0.06, -0.48], [0.35, 0.36, 0, -0.52], [0.8, 0.3, 0.12, -0.54],
]
// The hips are `lower` than the arm would have them: how much nearer the ball he has to be for
// the arm to stay as long.
export const closer = (lower, stature) => {
  const { angle, length } = LETS_GO
  const down = clamp(length * Math.cos(angle * deg) + lower / stature, 0, length)
  return (length * Math.sin(angle * deg) - Math.sqrt(length ** 2 - down ** 2)) * stature
}
export const height = (z, stature) => clamp(z, HEIGHT.least * stature, HEIGHT.most * stature)
