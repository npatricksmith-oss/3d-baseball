import { Vector3 } from 'three'

// Rules for how the ball reads on screen: its glint and its motion trail.
// All of them are pure functions of the play clock, so a seek in either
// direction gives the same picture.

// A regulation ball is 9 to 9 1/4 in around (OBR 3.01): 0.0363 to 0.0373 m radius.
export const BALL_RADIUS = 0.037

// How much flight the trail shows behind the ball, in seconds. A 90 mph
// pitch covers about 3 m in this time, a throw about 2.5 m.
export const TRAIL_SPAN = 0.08

// The flight the ball is in at `t`, or null while a player holds it or it
// has stopped. `pitch` is true from the release to the swing or the
// catcher's glove. `start` is when this flight began.
export function ballFlight(play, t, { timing, events = [] } = {}) {
  const track = play.ball
  if (!track?.length || t < track[0][0] || t > track.at(-1)[0]) return null
  if (events.some((e) => !e.reachOnly && t >= e.at && t < (e.throwAt ?? Infinity))) return null
  const thrown = events.findLast((e) => e.throwAt != null && e.throwAt <= t)?.throwAt
  if (thrown != null) return { start: thrown, pitch: false }
  const contact = timing?.contact
  if (contact != null && t >= contact) return { start: contact, pitch: false }
  // A pickoff track starts at the pitcher's throw, not a pitch.
  return { start: track[0][0], pitch: play.pitch?.call !== 'Pickoff' }
}

// Action and Broadcast follow the pitch on its own. The streak would hide
// the ball's movement. Every other camera shows each flight.
export function trailShown(flight, mode) {
  if (!flight) return false
  return !(flight.pitch && /^(action|broadcast|fielder)/.test(mode))
}

// The soft glint behind a far ball. `truePx` is the ball's real diameter on
// screen. The glint keeps a far ball at least `min` px across, fades out as
// the real ball grows to 2 px, and is never wider than the ball after that.
export function ballGlint(truePx, birdsEye = false, height = 0) {
  // At fly-ball heights add a fine dark edge around a white core for cloud crossings.
  const lift = smooth((height - 5) / 9)
  const min = (birdsEye ? 3 : 2.5) + 1.75 * lift
  const opacity = 1 - smooth((truePx - 1 - 2 * lift) / (1 + lift))
  // The bright core of the sprite is about 60% of its width.
  return { px: Math.max(truePx, min) / 0.6, core: Math.max(truePx, min), opacity }
}

// The ball's real diameter in pixels at `distance` metres. `fovScale` is the
// height of the view at 1 m (2 tan(fov / 2)).
export function ballPixels(distance, fovScale, height) {
  return (2 * BALL_RADIUS * height) / (Math.max(distance, 1e-3) * fovScale)
}

// Head-to-tail weights for the trail's width and opacity, u = 1 at the ball.
export function trailShape(u) {
  return { width: u ** 0.6, alpha: 0.8 * u ** 1.6 }
}

// Fill `out` (a position attribute with 2 vertices per point) with a ribbon
// along `points`, tail first, that faces `eye`. Its half-width is `head`
// at the last point and narrows to 0 at the first.
const along = new Vector3()
const view = new Vector3()
export function trailRibbon(points, eye, head, out) {
  const n = points.length
  for (let i = 0; i < n; i++) {
    const p = points[i]
    along.subVectors(points[Math.min(i + 1, n - 1)], points[Math.max(i - 1, 0)])
    view.subVectors(p, eye)
    along.cross(view)
    const length = along.length()
    along.multiplyScalar(length > 1e-9 ? (head * trailShape(i / (n - 1)).width) / length : 0)
    out.setXYZ(2 * i, p.x + along.x, p.y + along.y, p.z + along.z)
    out.setXYZ(2 * i + 1, p.x - along.x, p.y - along.y, p.z - along.z)
  }
}

function smooth(x) {
  const u = Math.min(1, Math.max(0, x))
  return u * u * (3 - 2 * u)
}
