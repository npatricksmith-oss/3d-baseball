import { bases } from './events.js'
import { angle, clamp, ease } from './motion.js'
import { ballAt, poseAt } from './tracks.js'

// An outfielder's throw toward the plate, with a man in its way (#251). The
// catcher holds both hands up for it. When the ball is cut he calls it and points
// to the base where it goes on to. A man the throw is let through by shows his
// hands like any relay man, brings them to his shoulder as if he had cut the
// ball and was going to throw, and turns to watch it go. In the game the cutoff
// man decides by himself, so the call is only drawn: it comes just before he
// takes the ball. Sources in MOTION-REFERENCES.md. Metres and seconds, by eye.
const NEAR_HOME_M = 30
const OFF_LINE_M = 6
const CALL_S = 0.45 // before the ball is cut
const RAISE_S = 0.4
const POINT_S = 0.85
const LOWER_S = 0.4
const PASS_M = 2.6
const ON_BAG_M = 3
const STOPPED = 1.5
const RUNS = 3
const BESIDE_S = 0.9 // from the shoulder down again

const role = (actor) => actor.id & 127
const flat = (track, t) => poseAt(track, t).position.setZ(0)
const speed = (actor, t) => flat(actor.track, t + 0.05).distanceTo(flat(actor.track, t - 0.05)) / 0.1
const slow = (actor, t) => speed(actor, t) < STOPPED

// The first throw by an outfielder that goes at the plate, who takes it, and
// the moment of the catcher's call if that man cuts it off.
const homeThrows = new WeakMap()
export function homeThrow(play, events) {
  if (!homeThrows.has(events)) homeThrows.set(events, find(play, events))
  return homeThrows.get(events)
}
function find(play, events) {
  for (const [i, thrown] of events.entries()) {
    const taken = events[i + 1]
    if (thrown.throwAt == null || role(thrown.actor) < 7 || !taken || taken.reachOnly) continue
    const from = ballAt(play.ball, thrown.throwAt).setZ(0)
    const to = taken.point.clone().setZ(0)
    if (role(taken.actor) === 2) return to.length() < NEAR_HOME_M ? { thrown, taken, callAt: null } : null
    if (role(taken.actor) < 3 || role(taken.actor) > 6 || taken.bag || to.length() > NEAR_HOME_M) continue
    // How far the line of the throw goes by the plate.
    const line = to.clone().sub(from).normalize()
    const off = Math.abs(from.x * line.y - from.y * line.x)
    if (off < OFF_LINE_M && from.length() > to.length()) return { thrown, taken, callAt: Math.max(taken.at - CALL_S, thrown.throwAt + 0.2) }
  }
  return null
}

// The catcher on such a throw, or null. He has stopped before he shows his hands.
function catcherPlan(play, actor, events) {
  const home = homeThrow(play, events)
  if (!home) return null
  const { thrown, taken, callAt } = home
  const last = callAt ?? taken.at - 1.15
  let start = thrown.throwAt - 0.5
  while (start < last && !slow(actor, start)) start += 0.05
  // On a throw that gets away he has to run after all, and his hands come down first.
  let until = start
  while (until < last && speed(actor, until + LOWER_S) < RUNS) until += 0.05
  until = Math.min(until, last)
  if (until - start < RAISE_S + 0.2) return null
  // A ball that comes on to him after the cut needs no pointing: he waits for it.
  const toHim = events[events.indexOf(taken) + 1]?.actor === actor
  const to = until === last && taken.throwAt != null && taken.target && !toHim ? angle(taken.target) : null
  // He points with the arm on that side of him.
  const side = to != null && Math.sin(to - angle(taken.point)) < 0 ? -1 : 1
  const own = events.find((e) => e.actor === actor)
  // His hands are free again for a play of his own.
  const end = Math.min(until + (to == null ? 0 : POINT_S), (own?.at ?? Infinity) - 0.75 - LOWER_S)
  return { start, up: start + RAISE_S, until, end, side, to: end - until > 0.5 ? to : null }
}

// The man a throw goes by, near enough to have cut it.
function passedPlan(play, actor, events) {
  for (const [i, thrown] of events.entries()) {
    const taken = events[i + 1]
    if (thrown.throwAt == null || role(thrown.actor) < 7 || !taken || taken.reachOnly || thrown.actor === actor || taken.actor === actor) continue
    // Only a man who has nothing else to do in the play. One who reaches for the
    // throw and does not get it (wide-throw.js) has not let it through.
    if (events.some((e) => e.actor === actor) || play.reaches?.some((e) => e.id === actor.id)) return null
    // One who dives after the ball has no hands free to show (#908).
    if (play.missedDives?.some((dive) => dive.id === actor.id && dive.up > thrown.throwAt && dive.at < taken.at)) return null
    let pass = null
    let near = PASS_M
    for (let t = thrown.throwAt + 0.3; t < taken.at - 0.15; t += 1 / 60) {
      const ball = ballAt(play.ball, t)
      const off = Math.hypot(ball.x - poseAt(actor.track, t).position.x, ball.y - poseAt(actor.track, t).position.y)
      if (off < near && ball.z < PASS_M) [near, pass] = [off, t]
    }
    if (pass == null || !slow(actor, pass)) continue
    // A throw that gets by a man at a base was for him. A cutoff man stands well short of one.
    const { position: at } = poseAt(actor.track, pass)
    if (bases.some((bag) => bag && Math.hypot(bag.x - at.x, bag.y - at.y) < ON_BAG_M)) continue
    let stop = pass
    while (stop > 0 && slow(actor, stop)) stop -= 0.05
    const start = Math.max(stop, thrown.at - 0.4)
    if (pass - start < RAISE_S + 0.3) continue
    return { thrown, start, stop, pass, up: start + RAISE_S, throwAt: thrown.throwAt }
  }
  return null
}

const plans = new WeakMap()
export function cutPlan(play, actor, events) {
  if (!Array.isArray(events) || !actor.fielding || role(actor) < 2 || role(actor) > 6) return null
  let known = plans.get(actor)
  if (known?.events !== events)
    plans.set(actor, known = { events, plan: role(actor) === 2 ? catcherPlan(play, actor, events) : passedPlan(play, actor, events) })
  return known.plan
}

// The plan already made for this man.
export const plannedCut = (actor) => plans.get(actor)?.plan ?? null

// How far his hands are in the move (`weight`) and down in front of his chest
// (`drop`), how far the catcher's arm on that `side` points (`point`) toward `to`, and how
// far the hands of a man who lets it by are at his throwing shoulder (`fake`).
export function cutHands(plan, t) {
  const raised = ease(t, plan.start, plan.up)
  if (plan.pass != null) {
    const sign = plan.throwAt + 0.12 - plan.up > 0.15
    return {
      weight: raised * (1 - ease(t, plan.pass + 0.45, plan.pass + BESIDE_S)),
      drop: sign ? ease(t, plan.throwAt + 0.12, Math.min(plan.throwAt + 0.55, plan.pass)) : 1,
      fake: ease(t, plan.pass - 0.1, plan.pass + 0.22),
      point: 0,
    }
  }
  const lower = 1 - ease(t, plan.end, plan.end + LOWER_S)
  return {
    weight: raised * lower,
    drop: ease(t, plan.until, plan.until + LOWER_S),
    fake: 0,
    point: plan.to == null ? 0 : ease(t, plan.until + 0.05, plan.until + 0.35) * lower,
    to: plan.to,
    side: plan.side,
  }
}

// His arm goes that way as far as the shoulder lets it.
export const pointing = (to, chest, side) => {
  const out = Math.atan2(Math.sin(to - chest), Math.cos(to - chest)) * side
  return chest + side * clamp(out, -0.6, 1.5)
}
