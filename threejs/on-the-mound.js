import { moundHeight } from './mound.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Poses are worked out on level ground, and the picture then raises a man who
// stands on the mound. The recording has the ball's true height. So a pitcher
// who fields a ball on the mound has to reach for it from the dirt he stands on:
// for him the ball is lower by the height of the mound under his feet.
const kept = new WeakMap()

// The play as he sees it from there, or null if he fields no ball on the mound.
export function fromTheMound(play, events, contact, park) {
  if (!park?.moundRadius) return null
  if (kept.has(play)) return kept.get(play)
  let seen = null
  const event = events.find(({ actor, at }) => actor.fielding && (actor.id & 127) === 1 && at > 0 && under(actor, at, park) > 0.01)
  if (event && play.pitch?.call !== 'Pickoff') {
    const { actor } = event
    // The pitch itself left his hand from this same mound: see fitMound.
    // While he holds the ball its height stays as it was when he took it. If it changed as he
    // walks down the slope, the ball would look like one that comes up with a man who was down.
    const { heldAt = Infinity, throwAt } = event
    const dirt = (t) => under(actor, t >= heldAt && t < (throwAt ?? Infinity) ? heldAt : t, park)
    const ball = play.ball.map(([t, [x, y, z], ...rest]) => [t, [x, y, t > contact ? z - dirt(t) : z], ...rest])
    const level = { ...play, ball }
    // He gets up when the ball in his glove comes up. The slope under him moves it
    // up and down a little too, so that moment comes from the recording.
    const own = review(level).events
    own.forEach((e, i) => { e.riseAt = events[i]?.riseAt })
    seen = { actor, play: level, events: own }
  }
  kept.set(play, seen)
  return seen
}

function under(actor, t, park) {
  const { x, y } = poseAt(actor.track, t).position
  return moundHeight(x, y, park)
}
