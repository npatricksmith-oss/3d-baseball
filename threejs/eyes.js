import { angle, clamp, course, ease, lerp } from './motion.js'
import { between } from './crew-look.js'
import { withoutReturn } from './past-base.js'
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
// A fielder who turns to go back for a ball does need it, or he loses the ball.
const NECK_BACK = 6
const FOLLOW = 11
const STEP_S = 1 / 30
// A fielder running with the ball behind him, or a runner with it far to one
// side, looks where he is going and glances over his shoulder. These two
// lengths are our choice, with no source.
const GLANCE_S = 0.5
const AHEAD_S = 0.8
// As he turns to go back for it a fielder keeps his eyes on the ball over his
// shoulder first, and only then runs to where it comes down.
const FIRST_LOOK_S = 1.1
const LOOK_BACK = 0.6
// Baserunning coaches: find the ball with a quick look on the third step out
// of the box, then look at the base again (Horton, "Baserunning", JUGS).
const PEEK_S = 0.45
const THIRD_STEP_S = 0.62
// The last metres to a bag he looks at the bag.
const FIND_BAG = 4.5
// On the last steps he drops his chin to see it, at most this much (rad).
const CHIN_DOWN = 0.22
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

function plan(play, actor, contact, base, facing) {
  const { track } = actor
  const batter = actor.id === play.batter
  const start = Math.min(contact, 0)
  const end = Math.max(play.duration ?? 0, track.at(-1)[0]) + 0.5
  const over = play.recordedEnd ?? Infinity
  const faced = actor.fielding ? track : withoutReturn(track, base)
  const ahead = facing ?? ((t) => course(faced, t, 0.486)?.heading ?? null)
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
    let down = 0
    if (heading != null && t < over + 0.3) {
      const far = between(heading, angle(ball.clone().sub(here)))
      // On his first steps away from it he looks right back over it, with his chest turned too.
      const back = actor.fielding ? LOOK_BACK * (1 - ease(t - contact, FIRST_LOOK_S, FIRST_LOOK_S + 0.4)) : 0
      const most = lerp(NECK, NECK_RUNNING, ease(speed, 3, 6) * (back > 0 ? 0.3 : 1)) + back
      // With the ball behind him he keeps looking over the same shoulder.
      const side = Math.abs(far) > 2.7 && at * far < 0 && Math.abs(at) > 0.3 ? -Math.sign(far) : Math.sign(far)
      const see = side * Math.min(Math.abs(far), most)
      let watch = off > 1.2
      const running = speed > 3
      // He finds the bag before he looks for the ball again.
      const bag = !actor.fielding && base && speed > 0.5 && t > contact ? nextBag(track, t, base) : null
      if (bag && bag.away < FIND_BAG) {
        watch = false
        down = CHIN_DOWN * ease(-bag.away, -FIND_BAG, -1.5) * (1 - ease(speed, 5.5, 7))
      }
      if (running && t > contact) {
        // Glance only as often as he needs to.
        const hard = Math.abs(far) > (actor.fielding ? 1.95 : 1.1)
        if (!hard) glancing = null
        else {
          glancing ??= t
          const since = t - glancing
          const first = actor.fielding ? FIRST_LOOK_S : 0
          if (since >= first) watch &&= (since - first + (first ? GLANCE_S : 0)) % (GLANCE_S + AHEAD_S) < GLANCE_S && Math.abs(far) < 2.75
        }
        if (!actor.fielding && base) {
          const next = nextBag(track, t, base)
          const leaving = t - contact
          if (batter && next?.i === 1) {
            const peek = leaving > THIRD_STEP_S && leaving < THIRD_STEP_S + PEEK_S
            watch = peek || (watch && leaving > THIRD_STEP_S && Math.hypot(ball.x, ball.y) > THROUGH)
          }
          // With the ball behind him the third-base coach is his eyes, from
          // two thirds of the way to second (Swenson, "Base running", 2015).
          if (!watch && hard && next?.away >= FIND_BAG && (next?.i === 3 || (next?.i === 2 && next.away < base / 3))) {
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
      const most = STEP_S * (actor.fielding && t - contact < FIRST_LOOK_S ? NECK_BACK : NECK_SPEED)
      at += clamp((to - at) * FOLLOW * STEP_S, -most, most)
      onBall = lerp(last[3], onBall, Math.min(1, FOLLOW * STEP_S))
      down = lerp(last[5], down, Math.min(1, FOLLOW * STEP_S))
    } else at = to
    const way = heading ?? 0
    // What he would look at if his body pointed some other way than planned.
    const seen = way + at + between(way + at, angle(ball.clone().sub(here))) * onBall
    out.push([way, at, last ? last[2] + between(last[2], seen) : seen, onBall, clamp(Math.atan2(ball.z - 1.7, Math.max(off, 1.45)), -0.5, 0.8), down])
  }
  return { start, out, contact, ball: play.ball }
}

// Where he looks at `t`: how far he turns his head from the way his body was
// planned to point, the heading of what he looks at, how much of his attention
// the ball has, from 0 to 1, how far above his eyes it is, in radians, and how far
// he drops his chin to see a bag he comes to. Null before
// the play is live or when nothing is hit. A fielder brings `facing`, the way
// his body points at any time, and `cover`, the stance at a bag it comes from.
export function eyesAt(play, actor, t, contact, base, facing = null, cover = null) {
  if (play.pitch?.contact == null || !play.ball?.length || !actor.track?.length) return null
  if (!plans.has(actor.track)) plans.set(actor.track, new Map())
  const kinds = plans.get(actor.track)
  let kept = kinds.get(cover)
  if (kept?.ball !== play.ball || kept.contact !== contact) {
    kept = plan(play, actor, contact, base, facing)
    kinds.set(cover, kept)
  }
  const { start, out } = kept
  const i = clamp((t - start) / STEP_S, 0, out.length - 1)
  const [a, b] = [out[Math.floor(i)], out[Math.ceil(i)]]
  const [planned, turned, heading, ball, up, down] = a.map((v, k) => lerp(v, b[k], i % 1))
  return { facing: planned, turned, heading, ball, up, down }
}

// How far off to one side he looks from `facing`. That is the planned turn while
// his body points as planned. A catch or a throw can leave it pointing some
// other way: then he looks at the same thing from there, or straight ahead if
// it is right behind him, so that his head never flips from side to side.
function aside(facing, eyes) {
  const off = between(facing, eyes.heading)
  const fresh = clamp(off, -NECK, NECK) * (1 - ease(Math.abs(off), NECK + 0.2, Math.PI))
  return lerp(eyes.turned, fresh, ease(Math.abs(between(facing, eyes.facing)), 0.2, 2))
}

// Turn his head from `facing` toward where he looks, as far as a neck goes from
// a chest already turned `chest` that way.
export const headTurn = (facing, eyes, chest = 0) => clamp(aside(facing, eyes), chest - NECK, chest + NECK)

// A man standing still brings his shoulders some of the way round too.
const SHOULDERS = 0.42
export const chestTurn = (facing, eyes) => clamp(0.32 * aside(facing, eyes), -SHOULDERS, SHOULDERS)
