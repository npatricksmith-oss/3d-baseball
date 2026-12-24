import { angle, clamp, course, ease, lerp } from './motion.js'
import { between } from './crew-look.js'
import { ballAt, poseAt } from './tracks.js'
import { coachBox } from './third-coach.js'

// Where a player looks once the ball is hit (#227). The answer is an angle
// from the way he is heading, worked out once for the whole play at fixed
// moments, so that a seek shows the same head as playing through.

// How far a head turns from the chest. Healthy young men turn 155 degrees
// from one side to the other (Ferrario et al. 2002, J Orthop Res 20:122).
export const NECK = 1.35
// His eyes do the rest, so a man running hard turns his head less.
const NECK_RUNNING = 1.05
// The quickest a head turns, rad/s. Healthy people average about 348 degrees
// a second in a fast turn, and nobody needs all of it here.
const NECK_SPEED = 5.2
const FOLLOW = 11
const STEP_S = 1 / 30
// A fielder running with the ball behind him, or a runner with it far to one
// side, looks where he is going and glances over his shoulder. These two
// lengths are our choice, with no source.
const GLANCE_S = 0.5
const AHEAD_S = 0.8
// Baserunning coaches: find the ball with a quick look on the third step out
// of the box, then look at the base again (Horton, "Baserunning", JUGS).
const PEEK_S = 0.45
const THIRD_STEP_S = 0.62
// The last metres to a bag he looks at the bag.
const FIND_BAG = 4.5
// A ball this far from home has gone through the infield.
const THROUGH = 45

const bags = (base) => {
  const d = base / Math.SQRT2
  return [[0, 0], [d, d], [0, 2 * d], [-d, d]]
}

// The next bag on a runner's way, and how far off it is. He has to be going to it.
function nextBag(track, t, base) {
  const { position: here } = poseAt(track, t)
  const then = poseAt(track, t + 0.15).position
  let best = null
  for (const [i, [x, y]] of bags(base).entries()) {
    const away = Math.hypot(here.x - x, here.y - y)
    if (away - Math.hypot(then.x - x, then.y - y) > 0.8 * here.distanceTo(then) && (!best || away < best.away))
      best = { i, away }
  }
  return best
}

const plans = new WeakMap()

function plan(play, actor, contact, base) {
  const { track } = actor
  const batter = actor.id === play.batter
  const start = Math.min(contact, 0)
  const end = Math.max(play.duration ?? 0, track.at(-1)[0]) + 0.5
  const over = play.recordedEnd ?? Infinity
  const ahead = (t) => course(track, t, actor.fielding ? 0.45 : 0.486)?.heading ??
    (actor.fielding ? angle(poseAt(track, 0).position.negate()) : null)
  const out = []
  let at = 0
  let glancing = null
  for (let t = start; t <= end; t += STEP_S) {
    const here = poseAt(track, t).position
    const speed = poseAt(track, t - 0.1).position.distanceTo(poseAt(track, t + 0.1).position) / 0.2
    const ball = ballAt(play.ball, clamp(t, play.ball[0][0], play.ball.at(-1)[0]))
    const heading = ahead(t)
    const off = Math.hypot(ball.x - here.x, ball.y - here.y)
    let to = 0
    let onBall = 0
    if (heading != null && t < over + 0.3) {
      const far = between(heading, angle(ball.clone().sub(here)))
      const most = lerp(NECK, NECK_RUNNING, ease(speed, 3, 6))
      // With the ball behind him he keeps looking over the same shoulder.
      const side = Math.abs(far) > 2.7 && at * far < 0 && Math.abs(at) > 0.3 ? -Math.sign(far) : Math.sign(far)
      const see = side * Math.min(Math.abs(far), most)
      let watch = off > 1.2
      const running = speed > 3
      if (running && t > contact) {
        // Glance only as often as he needs to.
        const hard = Math.abs(far) > (actor.fielding ? 1.95 : 1.1)
        if (!hard) glancing = null
        else {
          glancing ??= t
          const turnOf = (t - glancing) % (GLANCE_S + AHEAD_S)
          watch &&= turnOf < GLANCE_S && Math.abs(far) < 2.75
        }
        if (!actor.fielding && base) {
          const next = nextBag(track, t, base)
          const leaving = t - contact
          if (batter && next?.i === 1) {
            const peek = leaving > THIRD_STEP_S && leaving < THIRD_STEP_S + PEEK_S
            watch = peek || (watch && leaving > THIRD_STEP_S && Math.hypot(ball.x, ball.y) > THROUGH)
          }
          if (next && next.away < FIND_BAG) watch = false
          // With the ball behind him the third-base coach is his eyes, from
          // two thirds of the way to second (Swenson, "Base running", 2015).
          else if (!watch && hard && (next?.i === 3 || (next?.i === 2 && next.away < base / 3))) {
            const coach = between(heading, angle(coachBox(base).sub(here)))
            if (Math.abs(coach) < 1.2) to = coach
          }
        }
      } else glancing = null
      if (watch) {
        to = see
        onBall = 1
      }
    }
    const last = out.at(-1)
    if (last) {
      at += clamp((to - at) * FOLLOW * STEP_S, -NECK_SPEED * STEP_S, NECK_SPEED * STEP_S)
      onBall = lerp(last[1], onBall, Math.min(1, FOLLOW * STEP_S))
    } else at = to
    out.push([(heading ?? 0) + at, onBall, clamp(Math.atan2(ball.z - 1.7, Math.max(off, 1.45)), -0.5, 0.8)])
  }
  return { start, out, contact, ball: play.ball, base }
}

// Where he looks at `t`: a heading, how much of his attention the ball has,
// from 0 to 1, and how far above his eyes the ball is, in radians. Null before the play is live or when nothing is hit.
export function eyesAt(play, actor, t, contact, base) {
  if (play.pitch?.contact == null || !play.ball?.length || !actor.track?.length) return null
  let kept = plans.get(actor.track)
  if (kept?.ball !== play.ball || kept.contact !== contact || kept.base !== base) {
    kept = plan(play, actor, contact, base)
    plans.set(actor.track, kept)
  }
  const { start, out } = kept
  const i = clamp((t - start) / STEP_S, 0, out.length - 1)
  const [a, b] = [out[Math.floor(i)], out[Math.ceil(i)]]
  return { heading: lerp(a[0], b[0], i % 1), ball: lerp(a[1], b[1], i % 1), up: lerp(a[2], b[2], i % 1) }
}

// Turn from `facing` toward where he looks, as far as a neck goes, and with
// his chest already turned `chest` that way, so much farther.
export function headTurn(facing, eyes, chest = 0) {
  const off = between(facing, eyes.heading)
  return clamp(off, chest - NECK, chest + NECK) * (1 - ease(Math.abs(off), 2.9, Math.PI))
}

// A man standing still brings his shoulders some of the way round too.
const SHOULDERS = 0.42
export function chestTurn(facing, eyes) {
  const off = between(facing, eyes.heading)
  return clamp(0.32 * off, -SHOULDERS, SHOULDERS) * (1 - ease(Math.abs(off), 2.7, Math.PI))
}
