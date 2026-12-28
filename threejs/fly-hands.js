// What an outfielder does with both arms, his back and his chin round a fly he
// takes with the glove alone. Read from MLB replays (see MOTION-REFERENCES.md): the
// glove goes up beside his head, stays there a moment with the ball in it, comes
// down past his shoulder and only then to his belt. The other arm is not part of
// it. It hangs at a walk, and at a run it is out to the side for balance.
// Seconds, and shares of stature. They are estimates by eye.
import { clamp, ease, lerp } from './axes.js'
import { curve } from './kinetics.js'

// The glove stays where it took the ball this long.
const HANG = 0.4
const HANG_RUN = 0.58 // on the run he keeps it there until he slows down
const HANG_OVER = 0.55 // over the shoulder his eyes stay up longer too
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
  const stay = over ? HANG_OVER : lerp(HANG, HANG_RUN, run)
  const calm = { hang: stay, end: stay + DOWN + 0.2 * over }
  // With a throw to make he does all of it sooner.
  const pace = clamp((time - HANDS_S) / calm.end, 0, 1)
  // Low, on the run: his back goes flat over it, the glove swings on under him and
  // comes up in front.
  const low = (1 - ease(form.height, 0.85, 1.15)) * ease(form.speed, 2, 4.5)
  // Far over his head. One a little over his cap is the usual fly: he takes that with a bent arm
  // and stands straight under it.
  const high = ease(form.height, 2.05, 2.3)
  // Over his shoulders at all.
  const up = ease(form.height, 1.45, 1.75)
  // The ball carries a glove far over his head on across it. On the run it stays up,
  // and with a quick throw to make there is no time for it.
  const across = high * (1 - over) * (1 - 0.7 * ease(run, 0.55, 1)) * ease(pace, 0.3, 0.8)
  // How far back he puts his head: more for a ball that comes down steeply.
  const back = Math.max(over, high * lerp(1, 0.7, ease(run, 0.55, 1)), 0.12 * up * ease(form.fall, 30, 60))
  return { over, run, low, high, up, across, back, throws: time < Infinity, hang: calm.hang * pace, end: calm.end * pace, pace }
}

// The glove hand from his neck: to the glove side, ahead and up. `from` is where
// it took the ball, all by stature.
export function gloveAt(plan, dt, from) {
  const { hang, end, low, over, throws } = plan
  const down = end - hang
  const last = throws ? [0.1, 0.3, -0.21] : [0.17, 0.29, -0.36]
  const on = plan.across
  // How far down: to the height of his eyes, 0.14 of his stature over the base of his neck.
  const give = plan.up * (1 - plan.over) * (1 - on) * clamp(from[2] - 0.2, 0, 0.16)
  // A quick throw squeezes the times, but they stay in order.
  const gives = Math.min(0.09 + 0.03 * (give > 0), 0.4 * hang + 0.03)
  const stays = Math.max(gives + 0.05, 0.75 * hang)
  const falls = Math.max(stays + 0.08, hang + 0.4 * down)
  const high = curve(dt, [
    [0, ...from],
    // It gives with the ball: from over his cap down beside his face, and nearer to it.
    [gives, from[0] + 0.005 - 0.12 * on + 0.3 * give, from[1] - 0.03 - 0.02 * give, from[2] - 0.03 - 0.02 * on - 0.6 * give],
    [stays, lerp(from[0] + 0.01 + 0.08 * over + 0.6 * give, -0.27, on), lerp(from[1] - 0.035 + 0.05 * over - 0.04 * give, 0.17, on), lerp(from[2] - 0.035 - give, 0.49, on)],
    [falls, 0.31, 0.27, Math.min(from[2], -0.03)],
    [Math.max(falls + 0.12, end), ...last],
  ])
  if (!low) return high
  // He is bent over, so his hand is far under his neck.
  const under = curve(dt, [
    [0, ...from], [0.11, Math.max(from[0], 0.24), -0.08, -0.62], [0.25, 0.31, -0.46, -0.5], [0.37, 0.3, 0.02, -0.52],
    [0.51, 0.24, 0.42, -0.22], [0.8, 0.22, 0.38, -0.16], [1.15, ...last],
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
  // Loose: a little out from his side, with the elbow not quite straight.
  const hang = [0.12, 0.09, -0.55]
  const balance = [lerp(0.36, 0.58, over), lerp(-0.12, -0.04, over), lerp(-0.54, -0.12, over)]
  // Under a ball far over his head it comes up in front of his face, goes down as the
  // glove goes up, and is at his chest when the glove comes to it.
  const reach = high && curve(dt, [
    [-0.7, ...hang], [-0.3, 0.08, 0.36, 0.02], [-0.04, 0.16, 0.4, -0.18], [0.2, 0.14, 0.2, -0.46], [0.5, 0.06, 0.34, -0.3],
  ])
  // As the glove goes up the other hand comes out from his hip a little, for balance.
  const out = plan.up * (1 - high) * ease(dt, -0.5, -0.15) * (1 - ease(dt, 0.15, 0.6))
  hang[0] += 0.1 * out
  hang[1] += 0.05 * out
  hang[2] += 0.05 * out
  const back = [0.16, -0.58, -0.16]
  const swing = low * ease(dt, -0.2, 0.05)
  // As he slows down it bends and comes round in front of him.
  const front = [0.2, lerp(0.32, 0.42, low), lerp(-0.25, -0.02, low)]
  const slows = run * (1 - high) * (1 - over) * ease(dt, lerp(0.3, 0.32, low), lerp(0.7, 0.56, low))
  return hang.map((v, i) =>
    lerp(lerp(lerp(lerp(v, balance[i], run), high ? reach[i] : 0, high * (1 - over) * (1 - 0.85 * ease(run, 0.55, 1))), back[i], swing), front[i], slows))
}

export function bareShare(plan, dt, release) {
  const until = plan.throws ? 0.75 * plan.end : lerp(plan.end + 0.05, plan.hang + 0.2, plan.over)
  return ease(dt, -0.72, -0.4) * (1 - ease(dt, until, until + 0.42)) * (1 - ease(release, -0.72, -0.5))
}
