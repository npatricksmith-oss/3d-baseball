import { Vector3 as V } from 'three'
import { poseAt } from './tracks.js'

// The centre-field view reverses the diamond. First belongs on screen left.
// Keep the two bag cameras through the delivery only. The director takes
// back the entire canvas for high home, pickoffs, steals and close plays.
export const PANEL_VIEW = 'broadcast-panels'

// With nobody aboard the two empty pictures more than double the draw
// calls. Keep the ordinary full-size duel until a runner reaches base.
export function runnersAboard(play) {
  const bases = play.pitch?.before?.bases
  return bases ? bases.some(id => id != null) : play.actors.some(a => !a.fielding && a.id !== play.batter)
}

function runnerAt(play, base, d, t) {
  const bases = play.pitch?.before?.bases
  // Reels may lack a scorecard. Identify the occupied bag at setup, never
  // from where a runner happens to be later in the play.
  const actor = play.actors.find(a => !a.fielding && a.id !== play.batter &&
    (bases ? a.id === bases[base - 1] : 2 - Math.round(a.track[0][1][0] / d) === base))
  return actor && poseAt(actor.track, t).position
}

const degrees = tangent => 360 / Math.PI * Math.atan(tangent)

// Same 130 m tower distance as Broadcast. The small extra height separates
// the runner's cap from the pitcher's torso as he crosses the sight line.
// The usual 100 m near plane would remove second (roughly 92 m away).
function pitchFrame(runner, aspect) {
  const position = new V(-7.6, 130, 13.1)
  const target = new V(-1.45, 19, .5)
  // No motion for a normal lead. Open the lens only if the runner actually
  // breaks beyond it. Don't tip a steal by looking ahead along his track.
  const extra = Math.max(0, -(runner?.x ?? 0) - 5.5)
  const fov = Math.max(3.94, degrees((5.2 + extra * 1.15) / (111 * aspect)))
  // At narrow aspects the bottom ray hits turf closer to the camera.
  const down = Math.atan2(position.z - target.z, position.y - target.y)
  // Allow a shortstop to charge from behind second without his glove
  // crossing the clipping plane ahead of the rest of his body.
  const near = Math.min(80, position.z / Math.sin(down + fov * Math.PI / 360) - 1)
  return { position, target, fov, near }
}

// Keep the runner through his lead. On a live advance (e.g. a walk),
// drop him once he breaks for home and show a new runner reaching third.
// Use the replay clock so a seek needs no history and reveals no outcome.
function atThird(play, d, t, second) {
  const third = runnerAt(play, 3, d, t)
  const gap = p => Math.hypot(p.x + d, p.y - d)
  if (third && gap(third) <= 8) return third
  return second && gap(second) <= 1.5 ? second : null
}

function cornerFrame(runner, d, start, box) {
  const side = 2 - start
  const bag = new V(side * d, d, 0)
  // Look across the base path, with room for a normal lead even when
  // the bag is empty. Open up for a break without dropping the bag.
  const position = bag.clone().add(new V(17, 17, 12))
  const reach = Math.max(5.4, runner?.setZ(0).distanceTo(bag) ?? 0)
  const target = bag.addScaledVector(new V(-side, side, 0), reach / Math.SQRT2 / 2).setZ(.85)
  const span = Math.max(4.4, (reach + 2.5) * box.h / box.w)
  return { ...box, start, position, target, far: 55, fov: degrees(span / (2 * position.distanceTo(target))) }
}

export function broadcastPanels(play, t, base, width, height, scoreBottom = 0, panels = []) {
  const d = base / Math.SQRT2
  // In portrait reserve a strip under the field. In landscape put the
  // lenses out on the shoulders, clear of the lead towards third.
  const second = runnerAt(play, 2, d, t)
  const third = atThird(play, d, t, second)
  const stacked = width < 1.7 * height
  const w = stacked ? Math.floor(width / 2) : Math.floor(Math.min(width * .20, height * .66))
  const h = Math.max(1, Math.round(stacked ? Math.min(w / 1.65, height * .31) : w / 1.7))
  const gap = stacked ? 0 : Math.min(12, Math.round(height * .03))
  const y = stacked ? 0 : Math.max(gap, height - h - gap - scoreBottom)
  const left = { x: gap, y, w: stacked && !third ? width : w, h }
  const right = stacked ? { x: w, y, w: width - w, h } : { x: width - w - gap, y, w, h }
  // Let Tracking, Ratings or a saved note take precedence over an inset.
  // Never move a base to the other side or cover the pitch to make room.
  const free = ({ x, y, w, h }) => !panels.some(p =>
    p.left < x + w && p.right > x && p.top < height - y && p.bottom > height - y - h)
  const wanted = third ? [left, right] : [left]
  const boxes = w < 80 || h < 48 ? [] : wanted.filter(free)
  const insets = stacked && boxes.length < wanted.length ? [] : boxes.map(box =>
    box === left ? cornerFrame(runnerAt(play, 1, d, t), d, 1, box) : cornerFrame(third, d, 3, box))
  const bottom = stacked && insets.length ? h : 0
  return {
    bottom,
    main: pitchFrame(second, width / (height - bottom)),
    insets,
  }
}
