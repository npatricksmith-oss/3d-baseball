// What an outfielder does with both arms, his back and his chin round a fly he
// takes with the glove alone. Read from MLB replays (see MOTION-REFERENCES.md): the
// glove goes up beside his head, stays there a moment with the ball in it, comes
// down past his shoulder and only then to his belt. The other arm is not part of
// it. It hangs at a walk, and at a run it is out to the side for balance.
// Seconds, and shares of stature. They are estimates by eye.
import { clamp, ease, lerp } from './axes.js'
import { curve } from './kinetics.js'

// The glove stays where it took the ball this long.
const HANG = 0.3
const HANG_OVER = 0.42 // over the shoulder: his eyes and the glove stay up longer
const DOWN = 0.62 // from there to his belt
// With a throw to make both hands are at his chest this long before the ball goes.
const HANDS_S = 0.52

const plans = new WeakMap()

// How he takes this one, or null when it is not a fly for the glove alone.
export function flyHands(event) {
  if (!event?.form) return null
  if (!plans.has(event)) plans.set(event, plan(event))
  return plans.get(event)
}

function plan(event) {
  const { actor, form, at, throwAt } = event
  if ((actor.id & 127) < 7 || !event.caughtInAir || event.diving || event.riseAt != null || event.standing || event.bag ||
      event.receive || event.reachOnly || event.reached || event.popped || event.tags?.length)
    return null
  if (form.kind !== 'one' && form.kind !== 'shoulder') return null
  const over = form.kind === 'shoulder' ? 1 : 0
  const run = Math.max(over, ease(form.speed, 2.5, 5.5))
  const time = throwAt == null ? Infinity : throwAt - at
  const calm = { hang: over ? HANG_OVER : HANG, end: (over ? HANG_OVER : HANG) + DOWN + 0.2 * over }
  // With a throw to make he does all of it sooner.
  const pace = clamp((time - HANDS_S) / calm.end, 0, 1)
  // Low, on the run: his back goes flat over it, the glove swings on under him and
  // comes up in front.
  const low = (1 - ease(form.height, 0.85, 1.15)) * ease(form.speed, 2, 4.5)
  const high = ease(form.height, 1.75, 2.05)
  return { over, run, low, high, throws: time < Infinity, hang: calm.hang * pace, end: calm.end * pace, pace }
}

// The glove hand from his neck: to the glove side, ahead and up. `from` is where
// it took the ball, all by stature.
export function gloveAt(plan, dt, from) {
  const { hang, end, low, throws } = plan
  const down = end - hang
  const last = throws ? [0.1, 0.3, -0.21] : [0.17, 0.29, -0.36]
  const high = curve(dt, [
    [0, ...from],
    [Math.max(0.05, 0.6 * hang), from[0] + 0.005, from[1] - 0.02, from[2] - 0.03],
    [hang + 0.4 * down, 0.31, 0.27, Math.min(from[2], -0.03)],
    [Math.max(end, 0.1), ...last],
  ])
  if (!low) return high
  // He is bent over, so his hand is far under his neck.
  const under = curve(dt, [
    [0, ...from], [0.12, from[0], 0.02, -0.6], [0.25, 0.24, -0.2, -0.6], [0.4, 0.25, 0.1, -0.52],
    [0.58, 0.24, 0.42, -0.2], [0.8, 0.22, 0.38, -0.16], [1.15, ...last],
  ])
  const share = throws ? 0 : low
  return high.map((v, i) => lerp(v, under[i], share))
}

// How much of the glove arm is drawn this way.
export function gloveShare(plan, dt, release) {
  if (!plan.pace) return 0
  const end = plan.low && !plan.throws ? 1.15 : plan.end
  return ease(dt, 0, 0.05) * (1 - ease(dt, end, end + 0.35)) * (1 - ease(release, -0.6, -0.42))
}

// The bare hand from its shoulder: out to its side, ahead and up, by stature.
export function bareAt(plan, dt) {
  const { over, run, low, high } = plan
  const hang = [0.09, 0.05, -0.59]
  const balance = [lerp(0.27, 0.53, over), lerp(-0.13, -0.04, over), lerp(-0.5, -0.24, over)]
  // Under a ball far over his head it comes up in front of him.
  const reach = [0.2, 0.26, -0.36]
  const back = [0.13, -0.42, -0.36]
  const swing = low * ease(dt, -0.2, 0.05)
  return hang.map((v, i) => lerp(lerp(lerp(v, balance[i], run), reach[i], high * (1 - over) * (1 - 0.6 * run)), back[i], swing))
}

export function bareShare(plan, dt, release) {
  const until = plan.throws ? 0.75 * plan.end : plan.end + 0.05
  return ease(dt, -0.72, -0.4) * (1 - ease(dt, until, until + 0.42)) * (1 - ease(release, -0.72, -0.5))
}

// His chin stays up as long as the glove does.
export const chinShare = (plan, dt) => ease(dt, -0.05, 0.02) * (1 - ease(dt, 0.6 * plan.hang, plan.hang + 0.3))
