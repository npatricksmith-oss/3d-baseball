import { angle, clamp, ease, turn } from './motion.js'
import { ballAt, poseAt } from './tracks.js'

// How coaches, umpires and the men on the bench follow the ball. All of it is
// a function of the play and the clock, so a seek shows the same picture.

// Shortest turn from one heading to another, in (-pi, pi].
export const between = (from, to) => turn(from, to, 1) - from

// A person's eyes trail the ball a little. The mean heading over the last
// `lag` seconds keeps his head from spinning when it flies right past him.
const LAG_S = 0.35
// Close enough together that a ball straight over his head, which turns the
// heading half round between two of them, does not jerk his head.
const LOOKS = 40
export function gazeAt(play, t, spot, rest, lag = LAG_S) {
  const toss = play?.returnThrow
  const track = play?.reset && toss && t >= toss.from ? toss.thrown.ball : play?.ball
  if (!track?.length) return { heading: angle(rest.clone().sub(spot)), point: rest.clone() }
  const [first, last] = [track[0][0], track.at(-1)[0]]
  // Before the pitch he watches the pitcher, who has the ball.
  const at = (time) => ballAt(track, clamp(time, first, last))
  const point = at(t)
  // If the ball has been still for a long wait, check the returning
  // runner before looking back. Leave short pauses alone.
  const from = last + lag, until = play.duration - 0.05
  if (play.reset && until - from > 2 && t > from && t < until) {
    const runner = play.actors.find(a => a.id === play.pitch.before.bases[0])
    if (runner) {
      const watch = angle(poseAt(runner.track, t).position.sub(spot))
      const glance = Math.sin(Math.PI * (t - from) / (until - from))
      return { heading: turn(angle(point.clone().sub(spot)), watch, 0.35 * glance * glance), point }
    }
  }
  if (t <= first || t - lag >= last) return { heading: angle(point.clone().sub(spot)), point }
  let heading = 0
  let sum = 0
  for (let i = 0; i < LOOKS; i++) {
    const next = angle(at(t - lag * (1 - i / (LOOKS - 1))).sub(spot))
    heading = i ? turn(heading, next, 1) : next
    sum += heading
  }
  return { heading: sum / LOOKS, point }
}

// How far he can turn from the way his body faces. With the ball straight
// behind him either side is as good, so he looks ahead there instead of
// flipping from one shoulder to the other.
export function neckTurn(facing, heading, most) {
  const d = between(facing, heading)
  return facing + clamp(d, -most, most) * (1 - ease(Math.abs(d), 1.8, Math.PI))
}

// Part of the way toward another heading, without a flip when it is opposite.
export function partTurn(from, to, share) {
  const d = between(from, to)
  return from + d * share * (1 - ease(Math.abs(d), 2.1, Math.PI))
}
