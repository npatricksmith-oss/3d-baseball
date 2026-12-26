import { angle, ease } from './motion.js'
import { poseAt } from './tracks.js'

// An infielder who goes out for an outfielder's throw stops, turns to the man
// with the ball and holds both hands up over his head, so that the outfielder
// can see where to throw (#192). Once the ball is on its way he brings them
// down in front of his chest and waits for it. Coaches teach the raised hands
// (see MOTION-REFERENCES.md). The times are estimates by eye.
//
// Seconds. He puts his hands up a little before the outfielder has the ball,
// and takes RAISE to do it. They come down from DROP after the ball leaves the
// hand. The ordinary catch takes over at CATCH before the ball arrives.
const BEFORE_PICKUP = 0.4
const RAISE = 0.4
const DROP = [0.12, 0.55]
// They are in front of his chest this long after the throw.
export const LOWERED = DROP[1]
const CATCH = [-0.78, -0.4]
const LEAVE = 0.4
// A man slower than this (m/s) has got to his spot.
const STOPPED = 1.5
// He turns to the outfielder over his last steps, for this long.
export const ARRIVE = 0.35

const role = (actor) => actor.id & 127
const plans = new WeakMap()

// The outfielder's throw this man is out there for, or null.
export function relayPlan(actor, events) {
  if (!Array.isArray(events) || role(actor) < 3 || role(actor) > 6) return null
  const i = events.findIndex((e) => e.actor === actor && !e.missed)
  const event = events[i]
  if (!event) return null
  if (plans.has(event)) return plans.get(event)
  const from = events.slice(0, i).findLast((e) => !e.missed)
  let plan = null
  if (from?.throwAt != null && role(from.actor) >= 7 && !event.bag && !event.diving && !event.reachOnly) {
    const { throwAt } = from
    const at = (t) => poseAt(actor.track, t).position
    const slow = (t) => at(t).distanceTo(at(t - 0.1)) < 0.1 * STOPPED
    let stop = throwAt
    while (stop > 0 && slow(stop)) stop -= 0.05
    // Still running when the ball is thrown, he has no time for a sign.
    if (stop < throwAt) {
      // When he has to run for the ball his arms go back to the run.
      let go = throwAt
      while (go < event.at && slow(go)) go += 0.05
      const start = Math.max(stop, from.at - BEFORE_PICKUP)
      plan = {
        event, stop, start, throwAt, go, thrower: from.actor,
        up: start + RAISE,
        // Too late for a sign, or with the ball on him too soon after the
        // throw, he only gets his hands ready.
        sign: throwAt + DROP[0] - start - RAISE > 0.15 && event.at + CATCH[0] > throwAt,
      }
    }
  }
  plans.set(event, plan)
  return plan
}

// The plan already made for one of his plays.
export const plannedRelay = (event) => plans.get(event) ?? null

// The way from him to the man with the ball.
export function toThrower(plan, t) {
  const time = Math.min(t, plan.throwAt)
  return angle(poseAt(plan.thrower.track, time).position.sub(poseAt(plan.event.actor.track, time).position))
}

// How far his hands are in the move, and how far down again in front of him.
export function relayHands(plan, t) {
  const dt = t - plan.event.at
  return {
    weight: ease(t, plan.start, plan.up) * (1 - ease(dt, ...CATCH)) * (1 - ease(t, Math.max(plan.go - 0.1, plan.throwAt), plan.go + LEAVE)),
    drop: plan.sign ? ease(t, plan.throwAt + DROP[0], plan.throwAt + DROP[1]) : 1,
  }
}
