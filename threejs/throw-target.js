import { ease } from './motion.js'
import { LOWERED, relayPlan } from './relay-ready.js'
import { poseAt } from './tracks.js'

// A man who waits for a throw shows the thrower where to throw. As soon as he is
// at his place he holds the glove open in front of his chest, with the bare hand
// beside it, and sits a little on his knees. At a base he stretches only when he
// sees the ball (see MOTION-REFERENCES.md). The times are estimates by eye.
//
// Seconds. The hands need RAISE to come up. They are up at the latest LATEST before
// the ball arrives, also when he still runs, and not sooner than EARLY before
// the throw.
const RAISE = 0.32
const LATEST = 0.42
const EARLY = 0.3
// A throw lower than this away from a base (m) is a ball to pick up.
const LOW = 0.68
// A man slower than this (m/s) has got to his place.
const STOPPED = 3

const plans = new WeakMap()

// The throw that this man waits for, or null.
export function targetPlan(actor, events) {
  if (!Array.isArray(events) || !actor.fielding || (actor.id & 127) === 2) return null
  const i = events.findIndex((e) => e.actor === actor && !e.missed)
  const event = events[i]
  if (!event || event.diving || event.riseAt || event.reachOnly || (!event.bag && event.height < LOW)) return null
  if (plans.has(event)) return plans.get(event)
  const from = events.slice(0, i).findLast((e) => !e.missed)
  let plan = null
  if (from?.throwAt != null && from.actor !== actor && from.throwAt < event.at) {
    const at = (t) => poseAt(actor.track, t).position
    const slow = (t) => at(t).distanceTo(at(t - 0.1)) < 0.1 * STOPPED
    let stop = event.at
    while (stop > from.throwAt - EARLY && slow(stop)) stop -= 0.05
    // One who held both hands up for an outfielder brings them down first.
    const free = relayPlan(actor, events)?.sign ? from.throwAt + LOWERED : -Infinity
    const start = Math.max(free, Math.min(stop, event.at - LATEST - RAISE))
    plan = { event, start, up: start + RAISE }
  }
  plans.set(event, plan)
  return plan
}

export const plannedTarget = (event) => plans.get(event) ?? null

// How far his hands are up: 1 from when he is set until the ball is in the glove.
export const targetAt = (plan, t) =>
  ease(t, plan.start, plan.up) * (1 - ease(t - plan.event.at, -0.028, 0.023))
