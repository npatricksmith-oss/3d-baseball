import { HOP } from './crow-hop.js'
import { across, angle, bagDistance, clamp, ease, forward, lerp, point, stepTurn, turn } from './motion.js'
import { curve } from './kinetics.js'
import { HIP_HALF, soleHeight, studShift } from './legs.js'
import { highArm, sideArm, slotOf } from './throw-arm.js'
import { BELT, flight, HANG, HANG_TOES, highest, jumps, KICK, KICK_OUT, KICK_TOES, PLANT as TAKE_OFF } from './jump-throw.js'
import { STEP as EASY_STEP } from './easy-throw.js'
import { takesItHimself } from './exchange.js'
import { flips } from './flip-throw.js'
import { FOLD, onTheRun, PLANT, stepsTo, SWING, TOES } from './run-throw.js'
import { swingShoe } from './stride.js'
import { steadyBeat } from './gait.js'
import { bareHanded } from './bare-hand.js'
import { setBase, throwsFromIt } from './fielding-body.js'
import { groundDistance, poseAt } from './tracks.js'

// Keep alternating from the catch through the turn. Once the play is
// over the infielder has time to walk or jog the ball back in. Sample
// the route ahead of each step so the first few can build up speed.
function walkIn(event, last) {
  const { actor, heldAt, throwAt, tags, terminal, diving, riseAt } = event
  const track = actor.track
  if (heldAt == null || throwAt != null || terminal || diving || riseAt || (actor.id & 127) <= 2)
    return Infinity
  const start = Math.max(last.at, heldAt, tags?.at(-1)?.at ?? 0)
  const end = track.at(-1)[0]
  return groundDistance(track, end) - groundDistance(track, start) > 1.5 ? start : Infinity
}

function returnBeat(track, t) {
  const end = Math.min(t + 0.35, track.at(-1)[0])
  const speed = (groundDistance(track, end) - groundDistance(track, end - 0.35)) / 0.35
  const walk = clamp(0.6 - 0.07 * speed, 0.44, 0.56)
  const jog = lerp(0.363, 0.215, ease(speed, 2, 7.5))
  return lerp(walk, jog, ease(speed, 1.48, 2.58))
}

// From a set pickup to a throw close by in place and time he takes one step.
const ONE_STEP = { time: 0.96, way: 1.65 }
export function onceUp(event, taken) {
  const { at, throwAt, actor } = event
  if (!throwsFromIt(event) || throwAt - at > ONE_STEP.time || setBase(event, taken.low, taken.speed) < 0.9) return false
  return poseAt(actor.track, at).position.distanceTo(poseAt(actor.track, throwAt).position) < ONE_STEP.way
}

const speedOver = (track, from, to) =>
  poseAt(track, from).position.distanceTo(poseAt(track, to).position) / (to - from)

// Set a print at each recorded force and on the glove side at
// release. Share the same step when the bag touch is only a few
// ticks after securing the ball. Alternate feet between these keys.
function footfalls(event, sample, sooner = 0) {
  const { at, throwAt, touches = [] } = event
  const { throwingSide, stature } = sample(at)
  const keys = [event, ...touches]
  if (!event.bag && touches.length && touches[0].at - at < 0.108) keys.shift()
  const stop = throwAt == null && keys.length > 1 && event.actor.runOut == null
  const beats = []
  for (const key of keys) {
    const { plantSide, anchor } = key.bag ? sample(key.at) : {}
    beats.push({ at: key.at, side: plantSide, anchor })
  }
  // An outfielder's crow hop goes from the front foot to the back one.
  const hop = event.hop && !event.bag && !touches.length && throwAt - at > 0.6
  if (hop) beats.push({ at: Math.max(at + 0.02, throwAt + HOP.push - 0.13), side: -throwingSide, hops: true })
  // On the run he throws from the foot he has just planted, not from a stride.
  const runs = onTheRun(event) > 0.5
  if (jumps(event)) {
    // He goes up from the foot on his glove side and comes down on it again.
    beats.push({ at: throwAt + TAKE_OFF.under, side: -throwingSide, runs })
    beats.push({ at: throwAt + flight(highest(event.releaseHeight, stature), stature).lands, side: -throwingSide, lands: true })
  } else if (runs) beats.push({ at: throwAt + PLANT.under, side: throwingSide, runs })
  else if (throwAt != null) beats.push({ at: throwAt, side: -throwingSide, release: true })

  const prints = [beats[0]]
  for (const target of beats.slice(1)) {
    if (target.lands) {
      prints.push(target)
      continue
    }
    const prev = prints.at(-1)
    // From the set he turns on the back foot and strides with the front.
    let count = event.pickoff || prev.hops ? 2 : Math.max(
      target.release ? 2 : 1,
      Math.round((target.at - prev.at) / (target.release ? 0.218 : 0.216)),
    )
    // Set over the ball with little ground to cover, he does not patter: one
    // quick step up with the foot he pushes off, then the stride.
    if (target.release && onceUp(event, sample(at))) count = 2
    if (target.runs) count = stepsTo(event)
    if (!prev.side) prev.side = count % 2 ? -target.side : target.side
    else if ((count % 2 ? -prev.side : prev.side) !== target.side) count++
    // An infielder with time does not patter. He comes out of the pickup on
    // a quick step, shuffles side-on, then plants and strides as quickly.
    const time = target.at - prev.at
    const patient = target.release && !event.bag && !touches.length && !event.pickoff &&
      (event.actor.id & 127) <= 6 && sample(target.at).sideOn > 0 && time / (count - 2) < 0.37
    if (patient && count > 5) count -= 2
    // On a soft throw the front foot is down early, and all the steps before it are too.
    const beat = (time - (target.release ? sooner : 0)) / (count + (patient ? 0.5 * (count - 2) : 0))
    let next = prev.at
    for (let j = 1; j < count; j++) {
      next += beat * (patient && j > 1 ? 1.5 : 1)
      prints.push({ at: prev.hops ? throwAt + HOP.land + 0.14 : next, side: j % 2 ? -prev.side : prev.side })
    }
    prints.push(target)
  }
  const first = prints[0]
  first.side ??= -throwingSide
  const last = prints.at(-1)
  // After a hard throw across the infield he stays on the front foot until the other one is
  // down again, and does not hop: the harder he throws, the longer the free leg is behind him.
  const thrown = last.release && !jumps(event) && !event.bag && !touches.length && !event.pickoff && [1, 3, 4, 5, 6].includes(event.actor.id & 127) ? sample(throwAt) : null
  const goes = thrown ? sample(throwAt + 0.25).pelvis.distanceTo(thrown.pelvis) / 0.25 : 0
  const braced = thrown && !thrown.flip ? (1 - ease(goes, 1.7, 3.2)) * (thrown.sideOn ?? 0) * (thrown.planted ?? 0) * (thrown.effort ?? 0) * (1 - (thrown.soft ?? 0)) : 0
  const end = Math.max(last.at + 0.92, event.actor.track.at(-1)[0] + 0.67)
  // Match the approach to the foot already in support. Blend in
  // phase, or a handoff between opposite strides lifts both boots.
  const join = at - 1.075
  const { phase } = sample(join)
  let interval = 0.216
  if (phase != null) {
    // Mid-stance in gait() comes .29 of a beat after heel strike.
    // Add only whole pairs of steps to reach the requested foot.
    const remaining = (first.side > 0 ? 1.29 : 0.29) - phase
    const pairs = (beat) => ((first.at - join) / beat - remaining) / 2
    // On the run under a fly he keeps his long steps, up to a sixth longer.
    const speed = speedOver(event.actor.track, join, at)
    const count = remaining + 2 * (event.caughtInAir && !event.bag && speed > 3.5
      ? Math.min(Math.round(pairs(interval)), Math.ceil(pairs(1.17 * steadyBeat(speed))))
      : Math.round(pairs(interval)))
    interval = (first.at - join) / count
  }
  const leadIn = 10
  const endIndex = prints.length - 1 + leadIn
  const resume = walkIn(event, last)
  for (let i = 1; prints.at(-1).at < end; i++) {
    const prev = prints.at(-1)
    const relax = ease(prev.at - resume, 0.24, 0.72)
    const time = relax
      ? prev.at + lerp(0.225, returnBeat(event.actor.track, prev.at), relax)
      : last.at + i * 0.225 + (i > 1 ? 0.26 * braced : 0)
    prints.push({ at: time, side: -prev.side, returning: ease(time - resume, 0.32, 0.94) })
  }
  // Previous landing for both feet before the approach blends in.
  for (let i = 1; i <= leadIn; i++)
    prints.unshift({ at: first.at - i * interval, side: i % 2 ? -first.side : first.side })
  return {
    prints,
    braced,
    join,
    releaseIndex: throwAt == null || runs ? Infinity : endIndex,
    finalPlant: stop ? endIndex : Infinity,
  }
}

// The straight run is timed from heel strike. Here the footfalls
// are centred on mid-stance, when the opposite leg is passing.
function rhythm(prints, t, weight) {
  const i = clamp(
    prints.findLastIndex((p) => p.at <= t),
    0,
    prints.length - 2,
  )
  const a = prints[i]
  const u = (t - a.at) / (prints[i + 1].at - a.at)
  const phase = Math.PI * (u + (a.side > 0 ? 1 : 0))
  const returning = lerp(a.returning ?? 0, prints[i + 1].returning ?? 0, clamp(u, 0, 1))
  return { phase, weight, returning }
}

const heelStrike = (print) => -0.19 * print.rolling * (1 - 0.78 * print.jog)

// As the heel comes up the back shoe turns toward the target with the hips.
// It turns just behind the ball of the foot, which stays where it was planted.
const BALL = 0.1
function onTheBall(print, t) {
  const toe = print.toe + print.pivot * ease(t, Math.max(print.land, print.off - 0.137), print.off)
  const ankle = print.ankle.clone()
    .addScaledVector(forward(print.toe), BALL)
    .addScaledVector(forward(toe), -BALL)
  return { ...print, toe, ankle }
}

// How far in front of the foot he took off from he lands in a crow hop, in metres.
const HOP_PAST = 0.24

// His front foot is down this long before an underhand toss leaves his hand, in seconds.
const TOSS_STEP = 0.09

// How long he takes to go round the other shoe once it is down, and to stop once it leaves.
const ROUND_S = 0.16
// The shortest stride of a set throw at the target, in shares of his stature scale.
const LEAST_STRIDE = 0.96
const SET_STRIDE = [0.74, 0.96] // an infielder's, on a soft and on a hard throw
const MOST_STRIDE = 1.3

// How far one leg's stride is a plain step of a run or a walk, and where his hip
// goes during it. A step into a throw, off a bag or in a deep crouch has a path
// of its own.
function plainStride(a, b, side, sample) {
  const time = b.land - a.off
  const [from, middle, to] = [a.off, (a.off + b.land) / 2, b.land].map(sample)
  const travel = to.pelvis.clone().sub(from.pelvis).setZ(0)
  const pace = travel.length() / time
  const way = angle(travel)
  const special = [a, b].some((s) => s.drive || s.hop || s.stride || s.anchored) || a.brace || a.hops || b.brace
  const weight = special ? 0 : ease(pace, 0.9, 2) *
    (1 - Math.max(a.near, b.near)) *
    ease(Math.min(from.pelvis.z, middle.pelvis.z, to.pelvis.z) / from.stature, 0.7, 0.82) *
    ease(Math.cos(way - middle.heading), 0.5, 0.85) *
    (1 - ease(Math.abs(turn(0, b.toe - a.toe, 1)), 0.7, 1.3))
  const hip = (s) => {
    const at = from.pelvis.clone().multiplyScalar((1 - s) * (1 - 2 * s))
      .addScaledVector(middle.pelvis, 4 * s * (1 - s)).addScaledVector(to.pelvis, s * (2 * s - 1))
    return {
      joint: at.addScaledVector(across(way), side * HIP_HALF * from.stature),
      ahead: forward(way),
      out: across(way).multiplyScalar(side),
    }
  }
  return { weight, pace, time, hip, stature: from.stature }
}

// Set for a ground ball: when each of the two feet comes down and leaves, from
// the catch (s), and where they stand from his hips (shares of stature): out to the
// side, and ahead for the foot under the glove and for the other one.
const SET_FEET = { first: [-0.25, 0.06], last: [-0.15, 0.15] }
const SET_SQUARE = { glove: [0.44, 0.36], throwing: [0.44, 0.06] }
// With a throw to make he is over the throwing-side foot, the other leg out wide.
const SET_BESIDE = { glove: [0.55, 0.4], throwing: [0.36, 0.2] }
// How far his hips may be from that foot as he lets go, if he throws off it.
const PLANTED_STRIDE = 0.95

// The two legs of a jump throw in the air, and how soon each is on its path and leaves it again (s).
const HANGS = { path: HANG, toes: HANG_TOES, joins: 0.05, down: 0.2 }
const KICKS = { path: KICK, toes: KICK_TOES, out: KICK_OUT, joins: 0.1, down: 0.12 }

// After a running catch, finish on two prints under the resting hips. The
// upper body goes on turning to watch the play. Sampling those hips for
// another print every beat would have both shoes shuffle after the stop.
function finishFly(event, steps, sample) {
  const { actor, at, terminal, caughtInAir, throwAt, diving, riseAt } = event
  if (!terminal || !caughtInAir || throwAt != null || diving || riseAt || actor.leavesAt != null ||
      (actor.id & 127) < 7) return
  const stop = actor.track.at(-1)[0]
  // A replay cut mid-stride has no standing pose to plan.
  if (stop <= at || speedOver(actor.track, stop - 0.08, stop) > 0.65) return
  // He can still be leaning back to take the ball when the route ends.
  // Follow that recovery with the last step, not with two trailing legs.
  const { pelvis, hips, stature } = sample(stop + 0.75)
  let settled = stop
  while (settled < stop + 0.65 && sample(settled).pelvis.distanceTo(pelvis) > 0.1) settled += 0.05
  for (const [k, list] of steps.entries()) {
    const side = k ? 1 : -1
    const last = list.findIndex(p => p.land >= settled - 0.25)
    if (last < 1) continue
    list.length = last + 1
    const stand = list[last]
    stand.ankle = point(pelvis, hips, side * 0.19 * stature, side * 0.045, 0).setZ(0.092)
    stand.toe = hips + side * 0.16
    // The final, shorter steps go straight to the new print. One shoe
    // keeps his weight while the other comes through and settles.
    for (let i = last; i >= 1 && list[i].land > stop - 0.55; i--) {
      const a = list[i - 1], b = list[i]
      b.braking = true
      const other = steps[1 - k].findLast(p => p.land < b.land)
      if (other && b.land - other.land < 0.25 && a.off > other.land - 0.04)
        a.off = Math.max(a.off, Math.min(other.land + 0.015, b.land - 0.18))
    }
  }
}

const pickups = new WeakMap()
// Between a soft throw and a full one his feet are between those two as well.
function plan(event, pose, base) {
  const full = footwork(event, pose, base)
  const { soft } = full
  if (!soft) return flips(event) || takesItHimself(event) ? unhurried(full, event) : ontoBackFoot(full)
  const easy = footwork(event, pose, base, EASY_STEP)
  const same = full.steps.every((list, k) => list.length === easy.steps[k].length)
  if (soft === 1 || !same) return soft < 0.5 ? full : unhurried(easy, event)
  const [most, other, share] = soft < 0.5 ? [full, easy, soft] : [easy, full, 1 - soft]
  const between = (a, b) => {
    const print = { ...a, ankle: a.ankle.clone().lerp(b.ankle, share), toe: turn(a.toe, b.toe, share) }
    for (const key of ['land', 'off', 'push', 'pivot', 'throws', 'stride', 'glides', 'early', 'late']) print[key] = lerp(a[key], b[key], share)
    return print
  }
  return unhurried({ ...most, steps: most.steps.map((list, k) => list.map((print, i) => between(print, other.steps[k][i]))) }, event)
}
// Turning round on the run to throw, he picks that shoe up sooner for a long step onto it.
const FASTEST_SHOE_MPS = 8.5
function ontoBackFoot(plan) {
  for (const list of plan.steps) {
    const k = list.findIndex((s) => s.drive)
    if (k < 1) continue
    const [a, b] = [list[k - 1], list[k]]
    const swing = a.ankle.distanceTo(b.ankle) / FASTEST_SHOE_MPS
    if (b.land - a.off < swing) a.off = Math.max(b.land - swing, Math.min(a.off, a.land + 0.06))
  }
  return plan
}
// In a toss, a soft throw, or a throw after a run to the base, each shoe has the time to
// swing to its next print: it leaves the last one sooner, or comes down later.
function unhurried(plan, { at, throwAt }) {
  for (const list of plan.steps)
    for (let k = 0; k + 1 < list.length; k++) {
      const [a, b] = [list[k], list[k + 1]]
      if (b.land < at || a.off > throwAt) continue
      const swing = 0.16 + 0.16 * ease(a.ankle.distanceTo(b.ankle), 0.3, 1.7)
      a.off = Math.max(Math.min(a.off, b.land - swing), Math.min(a.off, a.land + 0.06))
      b.land = Math.max(b.land, Math.min(a.off + swing, b.off - 0.06))
      if (!a.plain) continue
      // A running step does not reach out as far as a step into a throw.
      const reach = b.ankle.distanceTo(a.plain.hip(1).joint) / a.plain.stature
      a.plain = { ...a.plain, time: b.land - a.off, weight: a.plain.weight * (1 - ease(reach, 0.8, 0.87)) }
    }
  return plan
}
function footwork(event, pose, base, own = null) {
  const { throwAt } = event
  const { prints, braced, releaseIndex, finalPlant, join } = footfalls(event, pose, own?.sooner)
  const sample = (at) => pose(at, rhythm(prints, at, 1))
  const release = throwAt != null && event.target ? sample(throwAt) : null
  // Film of throws from well below the shoulder and from far above the cap: the front foot is
  // down sooner, and the back one is off the ground before the ball is.
  const slots = [release?.stature ?? 1].flatMap((tall) => [sideArm(slotOf(event.releaseHeight ?? 1.7, tall)), highArm(event.releaseHeight ?? 1.7, tall)])
  const ownSlot = release && [1, 3, 4, 5, 6].includes(event.actor.id & 127) ? Math.max(...slots) : 0
  // How much sooner that front foot goes, when he has the time.
  const sooner = 0.028 * ownSlot * ease(throwAt - event.at, 0.65, 0.9)
  const way = release && (own ?? release.steps)
  const throwStep = release !== null && !release.flip && !way && releaseIndex < Infinity
  // With time he plants his front foot, and the hips ride over it. Hurried or
  // on the run he takes the short step that comes next.
  const planted = throwStep ? release.strides ?? release.planted ?? 0 : 0
  // For an underhand toss he steps at the target too, short and low, and
  // follows the ball. At a full run, or going across the toss or away from it,
  // he tosses it in stride. How far his hips go at the target in the step:
  const tossed = way ? -way.land : TOSS_STEP
  const gained = release?.flip || way
    ? release.pelvis.clone().sub(sample(throwAt - tossed).pelvis).dot(forward(angle(event.target))) : 0
  const stepsIn = release?.flip || way
    ? (1 - ease(release.speed, 3.8, 6.5)) * (1 - ease(release.speed - gained / tossed, 1.5, way ? 5 : 4)) : 0
  const tossStep = stepsIn
  const plant = throwStep
    ? Math.max(planted, 1 - ease(release.speed, 0.75, 3.92)) : 0
  const steps = [[], []]
  // Both feet are down, wide apart, as he takes a ball on the ground.
  const catching = prints.findIndex((p) => p.at === event.at)
  const taken = sample(event.at)
  const setting = catching > 0 ? setBase(event, taken.low, taken.speed) : 0
  for (const [i, { at: t, side, anchor, returning = 0 }] of prints.entries()) {
    const frame = sample(t)
    const { hips, pelvis, heading, speed, low, outfield } = frame
    const run = ease(speed, 1.25, 6.5)
    // A rotating, crouching player can shift faster than his root.
    // Step off before the hip outruns the support, including on a
    // reversal where the average velocity would be nearly zero.
    const before = sample(t - 0.09),
      after = sample(t + 0.09)
    const sideSpeed = (f) => Math.abs(f.pelvis.clone().sub(pelvis).dot(across(f.hips))) / 0.09
    const lateral = Math.max(sideSpeed(before), sideSpeed(after))
    const rate = Math.abs(Math.sin(before.hips - after.hips)) / 0.18
    const rateAt = (f) => f.pelvis.clone().sub(pelvis).setZ(0).length() / 0.09
    const speedAt = Math.max(rateAt(before), rateAt(after))
    const support = clamp(
      Math.min(
        0.475 / Math.max(1, speedAt),
        0.283 / Math.max(1, lateral),
        0.806 / Math.max(1, rate),
      ),
      0.052,
      0.233,
    )
    // Low hips put more ground within reach of a bent leg, so a player
    // scooping on the move takes long, planted strides: each shoe stays
    // down while the hips travel over it and the other one swings past.
    // Only while the hips are still down: a player rising out of the
    // scoop has less reach, and that foot has to come through sooner.
    const stride = ease(speedAt, 1.6, 3.6)
    const early = (0.2 * stride * Math.min(low, before.low)) / Math.max(1, speedAt)
    const late = (0.4 * stride * Math.min(low, after.low) ** 2) / Math.max(1, speedAt)
    let land = t - support / 2 - early
    let off = t + support / 2 + late
    // Spread the feet for a slow pivot. Keep a sprinting foot under
    // its own hip even if the shoulders are already turning to field.
    const width =
      lerp(0.204, 0.128, run) +
      0.116 * low +
      (1 - 0.88 * run) * (0.092 * ease(lateral, 0.32, 2.7) + 0.031 * ease(rate, 1.5, 5.1))
    const ankle = point(pelvis, hips, side * width, side * 0.054 * (1 - run) + 0.248 * low, 0).setZ(
      0.092,
    )
    // At a run his shoes point the way he goes, however low he is.
    let toe = heading + side * (0.166 + 0.375 * low * (1 - run))
    // Walk with overlapping supports. At a jog there is a brief flight.
    // Centre the print slightly behind the hips so the rear leg has
    // room to extend as the heel rises over the front studs.
    const jog = ease(speed, 1.55, 2.65)
    const rolling = returning * ease(speed, 0.12, 0.94)
    if (returning) {
      const beat = t - prints[i - 1].at
      const duration = Math.min(beat * lerp(1.19, 0.72, jog), 0.81 / Math.max(1, speedAt))
      land = lerp(land, t - duration * 0.5, returning)
      off = lerp(off, t + duration * 0.5, returning)
      const lane = lerp(0.165, 0.079 - 0.024 * jog, rolling)
      const center = point(pelvis, heading, side * lane, -(0.043 + 0.032 * jog) * rolling, 0)
      ankle.lerp(center.setZ(0.092), returning)
      toe = lerp(toe, heading + side * (0.084 - 0.047 * jog), returning)
    }
    const sideOn = throwStep ? release.sideOn ?? 0 : 0
    // Once he is side-on his shoes point across the throw too, a little
    // farther apart, and he shuffles from one to the other.
    if (throwStep && t > event.at && i < releaseIndex - 1 && frame.windUp) {
      const sideways = angle(event.target) + release.throwingSide * (side === release.throwingSide ? 1.35 : 0.95)
      toe = turn(toe, sideways, frame.windUp)
      ankle.addScaledVector(across(hips), side * 0.06 * frame.windUp)
    }
    if (i === releaseIndex && event.target) {
      const aim = angle(event.target)
      // A harder throw takes a longer step. Running, he is already moving.
      const longer = (0.05 + 0.1 * (release.effort ?? 0)) * sideOn * (1 - 0.6 * (1 - planted) * ease(speed, 0.75, 3.4))
      const brace = point(pelvis, aim, side * 0.17, (outfield ? 0.368 : 0.318) + longer - 0.13 * (release?.carry ?? 0), 0).setZ(0.092)
      ankle.lerp(brace, 1 - (throwStep ? 0.35 : 1) * (1 - planted) * ease(speed, 0.55, 3.4))
      // A set man strides at his target even if his hips drift across the throw.
      const pushOff = steps[side > 0 ? 0 : 1].at(-1)
      if (sideOn && pushOff) {
        const stride = ankle.clone().sub(pushOff.ankle).dot(forward(aim))
        // An outfielder who comes round on the spot has no pace to stride out with.
        const goes = pelvis.clone().sub(sample(t - 0.4).pelvis).dot(forward(aim))
        const strides = sideOn * planted * (outfield ? ease(goes, 0.1, 0.4) : 1)
        // An infielder throws over a tall front leg: he steps out less far.
        const catcher = (event.actor.id & 127) === 2
        // But at a run it still comes down in front of his hips.
        const under = release.pelvis.clone().sub(ankle).dot(forward(aim)) + 0.14 * release.stature
        const add = outfield || catcher ? clamp((catcher ? 1.04 : LEAST_STRIDE) * release.stature - stride, 0, 0.34)
          : Math.min(Math.max(clamp(lerp(...SET_STRIDE, release.effort ?? 0) * release.stature - stride, -0.3, 0.34), under) * strides, MOST_STRIDE * release.stature - stride)
        ankle.addScaledVector(forward(aim), outfield || catcher ? strides * add : add)
      }
      off += 0.067 * (1 - run) * (1 - ease(lateral, 0.34, 1.7))
    }
    if (tossStep && !anchor && i === releaseIndex) {
      // Moving at the target he lands on a bent knee, not on a long straight leg.
      const aim = angle(event.target)
      const ahead = point(pelvis, aim, side * 0.15, way ? way.ahead * release.stature : clamp(0.44 - gained, 0, 0.3), 0)
      ankle.lerp(ahead.setZ(0.092), tossStep)
      toe = turn(toe, aim + side * 0.2, tossStep)
      land = lerp(land, throwAt - tossed, tossStep)
      const far = (at) => sample(at).pelvis.distanceTo(ankle.clone().setZ(pelvis.z))
      // When he comes in fast, the foot is down as soon as his leg reaches that far.
      while (way && land < throwAt - 0.12 && far(land) > 0.6 * release.stature) land += 0.01
      let until = throwAt + 0.06
      // Walking on, he keeps it down until the other one is.
      const [last, most] = way ? [way.through + 0.05, 0.5] : [0.24, 0.42]
      while (until < throwAt + last && far(until + 0.03) < most) until += 0.03
      off = lerp(off, until, tossStep)
    }
    if (way && !anchor && i === releaseIndex - 1) {
      const aim = angle(event.target)
      // That foot needs time to get there.
      const tossStep = stepsIn * ease(throwAt - event.at, 0.4, 0.6)
      ankle.lerp(point(release.pelvis, aim, side * 0.13, -way.behind * release.stature, 0).setZ(0.092), tossStep)
      toe = turn(toe, aim + side * 0.5, tossStep)
      land = lerp(land, Math.min(land, throwAt - 0.34), tossStep)
      off = lerp(off, throwAt + way.leaves, tossStep)
    }
    if (way && !anchor && i === releaseIndex + 1) {
      land = lerp(land, throwAt + way.through, tossStep)
      off = Math.max(off, land + 0.08)
      const under = sample((land + off) / 2).pelvis.sub(pelvis).setZ(0)
      ankle.addScaledVector(under.addScaledVector(forward(angle(event.target)), way.on * release.stature), tossStep)
    }
    // On the run that foot is down as long as his leg lets it be.
    const far = (at) => sample(at).pelvis.distanceTo(ankle.clone().setZ(pelvis.z)) > (event.jump ? 0.7 : 0.5) * frame.stature
    if (prints[i].runs) {
      const down = event.jump ? TAKE_OFF : PLANT
      if (event.jump) {
        ankle.copy(point(pelvis, angle(event.target), side * 0.05, -0.17 * frame.stature, 0).setZ(0.092))
        toe = turn(toe, hips + side * 0.2, 1)
      }
      land = throwAt + down.land
      off = throwAt + down.off
      while (land < t - 0.05 && far(land)) land += 0.01
      while (off > t + 0.05 && far(off)) off -= 0.01
    }
    // The other foot is off the ground before that.
    if (event.jump && prints[i + 1]?.runs) off = Math.min(off, throwAt + TAKE_OFF.land - 0.08)
    if (prints[i].lands) {
      land = t
      ankle.copy(point(sample(land + 0.08).pelvis, angle(event.target), side * 0.1, TAKE_OFF.ahead * frame.stature, 0).setZ(0.092))
      off = land + 0.1
      while (off < land + 0.22 && sample(off).pelvis.distanceTo(ankle.clone().setZ(pelvis.z)) < 0.45 * frame.stature) off += 0.01
      toe = turn(toe, angle(event.target) + side * 0.1, 0.7)
    } else if (prints[i - 1]?.runs) {
      land = throwAt + PLANT.next
      // In front of him at the target, and on the way that he runs.
      const [now, then] = [land, land + PLANT.carries].map((at) => sample(at).pelvis)
      ankle.copy(point(then, angle(event.target), side * 0.1, PLANT.ahead * frame.stature - then.clone().sub(now).dot(forward(angle(event.target))), 0).setZ(0.092))
      toe = turn(toe, angle(event.target) + side * 0.2, 0.7)
      off = Math.max(off, land + 0.1)
    }
    // Stay on the push-off foot until the front cleat lands. A
    // moving throw needs an earlier push and a shorter follow-through.
    const drive = throwStep && i === releaseIndex - 1
    const hops = drive && prints[i - 1]?.hops
    // He plants the back foot across the line of the throw and pushes off
    // its inside edge. The front foot lands a little closed.
    if (sideOn && (drive || i === releaseIndex)) {
      const aim = turn(heading, angle(event.target), 1)
      toe = lerp(toe, aim + release.throwingSide * (drive ? 1.2 : 0.3), sideOn)
    }
    if (drive) {
      const still = Math.max(planted,
        (1 - ease(lateral, 0.58, 2.65)) *
        (1 - ease(rate, 1.29, 6.65) * (1 - sideOn)) *
        (1 - ease(speed, 0.8, 3.25)))
      // His back toe drags until the ball is about to go.
      // With a low or a high arm it is off the ground before that.
      off = lerp(off, throwAt + (outfield ? -0.01 : 0.015 - 0.08 * ownSlot), still)
      // Get it down in time to stand on while the other foot strides.
      land = lerp(land, Math.min(land, throwAt - 0.34), sideOn)
      // Hips that go on toward the target need this foot farther out in front of them.
      if (!hops && !outfield) {
        const way = forward(angle(event.target))
        const left = release.pelvis.clone().sub(ankle).dot(way) - 1.12 * (release.stature ?? 1)
        ankle.addScaledVector(way, sideOn * planted * clamp(left, 0, 0.45))
      }
      if (hops) {
        // He lands in front of the foot he took off from.
        land = throwAt + HOP.land
        const toward = forward(angle(event.target))
        const last = steps[side > 0 ? 0 : 1].at(-1).ankle
        const past = ankle.clone().sub(last).dot(toward)
        // Not so far that no stride is left before the throw.
        const room = release.pelvis.clone().sub(last).dot(toward) - 0.45
        ankle.addScaledVector(toward, Math.max(0, clamp(room, 0.05, HOP_PAST) - past))
      }
    }
    if (prints[i].hops) {
      off = throwAt + HOP.push
      // A man who comes to it fast leaves this foot sooner, before it drags behind him.
      const far = (at) => Math.hypot(...['x', 'y'].map((k) => sample(at).pelvis[k] - ankle[k]))
      while (off > land + 0.06 && off > throwAt + HOP.push - 0.06 && far(off) > 0.58) off -= 0.01
    }
    if (throwStep && i === releaseIndex) {
      off = Math.max(off, throwAt + 0.24 * plant)
      // He holds it until his hips are leaving it behind, not for a set time: a man who is
      // off to somewhere else as he lets go would drag a leg longer than his own.
      const far = (at) => sample(at).pelvis.distanceTo(ankle.clone().setZ(pelvis.z))
      const reach = Math.max(0.46, far(throwAt) + 0.02)
      for (let at = throwAt + 0.03; at < off; at += 0.03) if (far(at) > reach) off = at
      // A set throw used to plant at most 97 ms before release,
      // after peak hip speed. Brace before the shoulders open. Keep
      // the short step on hurried feeds, pivots and running throws.
      const time = throwAt - event.at
      const set = event.bag || event.touches?.length || event.diving
        ? 0
        : Math.max(plant * ease(time, 0.42, 0.62), 0.5 * sideOn)
      land = lerp(Math.max(land, throwAt - 0.097), throwAt - ((event.actor.id & 127) === 2 ? 0.16 : 0.14 + sooner), set)
    }
    if (throwStep && i === releaseIndex + 1) {
      land = lerp(throwAt + 0.17, throwAt + (outfield ? 0.5 : 0.4 + 0.12 * braced), plant)
      off = Math.max(off, land + 0.082)
      // It comes down later than the beat. A man who is off to somewhere else
      // by then puts it down under himself, not where he was.
      ankle.add(sample((land + off) / 2).pelvis.sub(pelvis).setZ(0))
    }
    if (throwStep && i === releaseIndex + 2) {
      land += 0.119 * plant
      off = Math.max(off, land + 0.08)
    }
    // The back foot came down late from the throw. Its next step needs time as well.
    if (throwStep && !anchor && i === releaseIndex + 3) {
      const left = steps[side > 0 ? 1 : 0].at(-1).off
      land = Math.max(land, lerp(land, left + 0.24, plant))
      off = Math.max(off, land + 0.08)
    }
    // The front foot that held through a toss needs its time to come through.
    const infielder = throwStep && !anchor && !outfield && (event.actor.id & 127) !== 2
    if (infielder && i === releaseIndex) {
      const far = (at) => sample(at).pelvis.distanceTo(ankle.clone().setZ(pelvis.z))
      let until = off
      while (until < throwAt + lerp(0.26, 0.54, braced) && far(until + 0.02) < 0.6 * release.stature) until += 0.01
      off = until
    }
    // Moving faster, he is on the other foot at once.
    if (infielder && i === releaseIndex + 1) {
      const sooner = Math.max(throwAt + 0.17, Math.min(land, steps[side > 0 ? 0 : 1].at(-1).off + 0.05))
      ankle.add(sample(sooner).pelvis.sub(sample(land).pelvis).setZ(0))
      land = sooner
    }
    // The next steps wait for each other.
    if (braced && !anchor && i === releaseIndex + 1) off = lerp(off, Math.max(off, prints[i + 1].at + 0.03), braced)
    if (braced && !anchor && i === releaseIndex + 3) {
      land = Math.max(land, steps[side > 0 ? 1 : 0].at(-1).off + 0.18)
      off = Math.max(off, land + 0.08)
    }
    if (tossStep && !anchor && i === releaseIndex + 2) {
      const left = steps[side > 0 ? 1 : 0].at(-1).off
      land = Math.max(land, lerp(land, left + 0.24, tossStep))
      off = Math.max(off, land + 0.08)
    }
    // Leave the other cleat enough room on either side of a touch.
    const nextTo = prints[i - 1]?.anchor ?? prints[i + 1]?.anchor
    if (nextTo && !drive && !anchor) {
      off = lerp(off, t + 0.016, ease(speedAt, 1.71, 4.2))
      const away = across(hips).multiplyScalar(side)
      const room = ankle.clone().sub(nextTo).dot(away)
      ankle.addScaledVector(
        away,
        Math.max(0, 0.26 - room) *
          (1 - ease(speedAt, 1.85, 4.38)) *
          (1 - ease(ankle.distanceTo(nextTo), 0.22, 0.46)),
      )
    }
    if (anchor) {
      ankle.copy(anchor)
      // On a running force the fielder may already be leaving the
      // bag. Do not pull a straight leg across it for a full stride.
      const room = (f) => 1 - ease(f.pelvis.clone().sub(ankle).setZ(0).length(), 0.24, 0.64)
      land = lerp(t - 0.005, land, room(before))
      off = lerp(t + 0.005, off, room(after))
      if (i === finalPlant) off = t + 0.152
    }
    if (i === finalPlant + 2) land = prints[finalPlant].at + 0.465
    if (event.pickoff) {
      const { front, back } = event.pickoff
      if (i === releaseIndex - 2) {
        ankle.copy(front.ankle)
        toe = front.toe
        off = 0.17 * throwAt
      } else if (i === releaseIndex - 3) {
        ankle.copy(back.ankle)
        toe = back.toe
        off = 0
      } else if (drive) {
        land = 0.38 * throwAt
        // Push off it until the ball is on its way.
        off = throwAt - 0.026
        // Along the way he will throw from, side-on to the base.
        toe = event.pickoff.aim + side * 1.15
      }
    }
    if (setting && (i === catching || i === catching - 1)) {
      let [down, up] = i === catching ? SET_FEET.last : SET_FEET.first
      // The other foot stays until the pushing foot is down again.
      if (i === catching && onceUp(event, taken)) up = Math.max(up, throwAt - event.at - 0.42)
      const glove = side !== taken.throwingSide
      const [wide, ahead] = (throwsFromIt(event) ? SET_BESIDE : SET_SQUARE)[glove ? 'glove' : 'throwing']
      ankle.lerp(point(taken.pelvis, taken.heading, side * wide * taken.stature,
        ahead * taken.stature, 0).setZ(0.092), setting)
      toe = turn(toe, taken.heading + side * 0.35, setting)
      land = lerp(land, event.at + down, setting)
      off = lerp(off, event.at + up, setting)
      // Hips that go on fast leave a foot behind: it comes up before the leg is stretched.
      const span = (at) => {
        const now = sample(at)
        return now.pelvis.clone().addScaledVector(across(now.hips), side * HIP_HALF).distanceTo(ankle)
      }
      for (let at = event.at; at < off; at += 0.02) if (span(at) > 0.93 * taken.stature) off = Math.max(land + 0.05, at)
    }
    // Set to throw across the infield he keeps the front foot down until the short, quick step.
    if (throwStep && i === releaseIndex - 2 && !outfield && !prints[i].hops && (event.actor.id & 127) !== 2) {
      const past = (at) => sample(at).pelvis.sub(ankle).dot(forward(angle(event.target))) / release.stature
      const late = lerp(off, throwAt - 0.36 - 1.75 * sooner, sideOn * planted)
      while (off < late && Math.abs(past(off + 0.01) + 0.1) < 0.5) off += 0.01
    }
    // A long stride takes his hips away from the foot he pushes off. It leaves
    // before that leg is stretched, up on its toe, and not in a hurry after the throw.
    if (drive && !hops && throwsFromIt(event) && setBase(event, sample(event.at).low, sample(event.at).speed) > 0.5) {
      const onToe = ankle.clone().addScaledVector(forward(toe), studShift(0.8)).setZ(soleHeight(0.8))
      for (let at = land + 0.05; at < off; at += 0.02) {
        const now = sample(at)
        if (now.pelvis.clone().addScaledVector(across(now.hips), side * HIP_HALF).distanceTo(onToe) > 0.95 * now.stature) off = at
      }
    }
    const near = 1 - ease(bagDistance(ankle, base), 0.437, 0.824)
    // With no time to shuffle he pushes off the foot he took the ball at.
    const own = steps[side > 0 ? 1 : 0].at(-1)
    if (drive && !hops && own && setting > 0.9 && throwsFromIt(event) && throwAt - event.at < 0.7 && own.set) {
      const step = release.pelvis.clone().sub(own.ankle).setZ(0)
      if (step.length() < PLANTED_STRIDE * release.stature) {
        own.off = Math.max(own.off, off)
        own.drive = true
        own.pivot = clamp(turn(own.toe, toe, 1) - own.toe - 0.7 * sideOn * release.throwingSide, -1.6, 1.6)
        continue
      }
    }
    steps[side > 0 ? 1 : 0].push({
      set: setting && (i === catching || i === catching - 1),
      ankle,
      toe,
      land,
      off,
      run,
      low,
      // After a soft throw he walks on: that foot stays near the ground.
      glides: way && !anchor && i === releaseIndex - 1 ? (way.glides ?? 0) * tossStep : 0,
      drive,
      hop: drive && hops,
      anchored: Boolean(anchor),
      runs: prints[i].runs,
      swings: Boolean(prints[i - 1]?.runs && !event.jump),
      springs: Boolean(event.jump && prints[i].runs),
      flies: prints[i].lands ? HANGS : event.jump && prints[i - 2]?.runs ? KICKS : null,
      stature: frame.stature,
      ownSlot,
      braced,
      // After a soft throw his feet stay near the ground.
      quiet: release && !outfield && i === releaseIndex ? release.soft ?? 0 : 0,
      hops: prints[i].hops,
      pivot: drive ? -0.7 * sideOn * release.throwingSide : 0,
      push: drive && !event.bag && !event.touches?.length && !event.tags?.length &&
        !event.diving && !event.riseAt
        ? plant * (1 - near) * ease(throwAt - event.at, 0.42, 0.62)
        : way && !anchor && i === releaseIndex - 1 ? way.trails * tossStep : 0,
      // Hips that go far past this foot take its heel high up before it leaves.
      throws: drive && throwStep ? ease(release.pelvis.clone().sub(ankle).setZ(0).length() / (release.stature ?? 1), 0.12, 0.36) : 0,
      catcher: (event.actor.id & 127) === 2,
      outfield,
      near,
      early,
      late,
      returning,
      rolling,
      jog,
      stride: i === releaseIndex ? sideOn : 0,
      turns: throwStep && i === releaseIndex && Boolean(event.bag) && !event.pickoff,
      brace: (throwStep && i === releaseIndex) || i === finalPlant,
    })
  }
  // With his bare hand he takes the ball beside the foot on that side.
  if (bareHanded(event)) {
    const side = taken.throwingSide
    const print = steps[side > 0 ? 1 : 0].find((s) => s.land < event.at + 0.05 && s.off > event.at - 0.05)
    if (print) {
      const beside = event.point.clone().setZ(print.ankle.z)
        .addScaledVector(across(taken.chest), -side * BARE_BESIDE).addScaledVector(forward(taken.chest), -BARE_BEHIND)
      print.ankle.add(beside.sub(print.ankle).clampLength(0, BARE_MOST))
    }
    // The foot under him comes down late, so that his hips are near it and stay high.
    const under = steps.flat().find((s) => s.land < event.at && s.off > event.at)
    if (under) under.land = Math.max(under.land, Math.min(under.land + 0.06, event.at - 0.02, under.off - 0.1))
  }
  // On a backhand the glove is out past the foot he stands on.
  if (event.form?.backhand)
    for (const print of steps.flat()) {
      if (print.land > event.at + 0.05 || print.off < event.at - 0.05) continue
      const ahead = forward(taken.chest)
      const short = BACKHAND_PAST - event.point.clone().sub(print.ankle).dot(ahead)
      print.ankle.addScaledVector(ahead, -event.form.backhand * Math.max(0, Math.min(BARE_MOST, short)))
    }
  // The other one has only just left the ground, and trails far behind him.
  if (event.form?.backhand && !event.bag)
    for (const [k, list] of steps.entries()) {
      const i = list.findIndex((print, n) => print.off < event.at + TRAILS && list[n + 1]?.land > event.at)
      if (i < 0) continue
      const [print, next] = [list[i], list[i + 1]]
      const hip = (at) => {
        const now = sample(at)
        return now.pelvis.clone().addScaledVector(across(now.hips), (k ? 1 : -1) * HIP_HALF)
      }
      // The step before the lunge is short: the leg is stretched out behind him at the ball, and
      // not already on its way past.
      const there = hip(event.at)
      const go = there.clone().sub(hip(event.at - 0.1)).setZ(0)
      const pace = go.length() / 0.1
      go.normalize()
      const nearer = clamp(there.clone().sub(print.ankle).dot(go) - LUNGE * taken.stature, 0, 0.6) *
        event.form.backhand * ease(pace, 1.5, 3)
      if (nearer) {
        print.ankle.addScaledVector(go, nearer)
        print.land = Math.min(print.land + nearer / pace, event.at - 0.1)
        print.off = Math.max(print.off, print.land + 0.06)
      }
      let off = print.off
      while (off < event.at + TRAILS && hip(off).distanceTo(print.ankle) < 0.95 * taken.stature) off += 0.01
      off = lerp(print.off, off, event.form.backhand)
      // The step after it has to wait for that leg: a little later, and so farther on.
      const after = list[i + 2]?.land ?? Infinity
      const wait = clamp(off + 0.28 - next.off, 0, Math.min(0.12, Math.max(0, after - next.off - 0.15))) * event.form.backhand
      next.ankle.addScaledVector(go, wait * pace)
      next.off += wait
      const land = Math.min(Math.max(next.land, off + 0.2), next.off - 0.08)
      if (land - off < 0.17) continue
      print.off = off
      next.land = land
    }
  finishFly(event, steps, sample)
  // The longer stance of a low stride must still leave that foot time
  // to swing to its next print. Give back the extra time where it does not.
  for (const list of steps)
    for (let k = 0; k + 1 < list.length; k++) {
      const a = list[k],
        b = list[k + 1]
      // A long step out of a crouch needs more of it.
      const swing = 0.16 + 0.07 * ease(a.ankle.distanceTo(b.ankle), 0.7, 1)
      const short = swing - (b.land - a.off)
      if (short <= 0) continue
      const back = Math.min(a.late, short * (a.late / (a.late + b.early || 1)))
      // The shoe has to land before it can leave again.
      a.off = Math.max(a.off - back, Math.min(a.off, a.land + 0.06))
      b.land = Math.max(b.land, Math.min(b.land + b.early, b.land + short - back, b.off - 0.06))
    }
  // A plain stride between two of these prints swings as any other stride does.
  for (const [k, list] of steps.entries())
    for (let i = 0; i + 1 < list.length; i++) {
      const [a, b] = [list[i], list[i + 1]]
      if (a.off < join - 0.5 || b.land <= a.off || b.braking) continue
      const plain = plainStride(a, b, k ? 1 : -1, sample)
      if (plain.weight && !b.swings) a.plain = plain
    }
  // Change each leg's stride only while it is recovering, with the
  // opposite foot in support. A flat print never slides into another.
  const switchAt = [-1, 1].map((side) =>
    prints
      .filter((p) => p.side !== side)
      .reduce((best, p) => (Math.abs(p.at - join) < Math.abs(best - join) ? p.at : best), Infinity),
  )
  return { steps, prints, base, switchAt, soft: release?.soft ?? 0 }
}

// How far a man takes the lead foot out of its way before his step into a throw, in metres
// for each second that the foot is off the ground. By eye.
const QUICK_LIFT = 1.7

// Into a crow hop he goes up off the toes of the front foot (heel pitch in radians, by eye).
// A flat shoe is left behind by a man who runs into the hop, and drags over the grass.
const HOP_TOES = 0.6

// The ball is this far outside that foot and past its ankle, and the foot goes at most
// this far from where his stride would put it (m). By eye from the same films.
const BARE_BESIDE = 0.2
const BARE_BEHIND = 0.12
const BARE_MOST = 0.42
const BACKHAND_PAST = 0.45
const LUNGE = 0.62 // how far that foot is behind his hip at the ball (m)
const TRAILS = 0.01 // when his back foot leaves the ground, from the catch (s)

export function pickupSteps(event, t, sample, split, base) {
  if (!event || split || event.receive || event.reachOnly || t < event.at - 1.48) return
  const pickup =
    (event.terminal ||
      event.bag ||
      event.touches?.length ||
      event.height <= 0.45 ||
      event.heldAt != null) &&
    !event.diving &&
    !event.riseAt
  if (!pickup && event.throwAt == null) return
  if (event.pickoff && t < 0) return
  const start = event.riseAt ? event.riseAt + 0.226 : event.at
  // Up from a dive he has to stand on the foot he put down before he steps to throw.
  const begin = Math.max(Math.min(event.throwAt - 0.662, start + 0.046), event.riseAt ? event.riseAt + 0.1 : -Infinity)
  const step = pickup ? 0 : t - begin
  const weight = event.pickoff ? 1 : pickup
    ? ease(t - event.at, -1.24, -0.91)
    : event.bag
      ? ease(t - event.at, 0.042, 0.206)
      : ease(step, 0, 0.177)
  if (!weight && !pickup) return
  if (!pickups.has(event) || pickups.get(event).base !== base)
    pickups.set(event, plan(event, sample, base))
  const { steps, prints, switchAt } = pickups.get(event)
  return {
    pickup,
    rhythm: rhythm(prints, t, weight),
    // Move into the throw one foot at a time. A hurried relay and a
    // ground pickup already key off the instant of the catch.
    blend(side, glove) {
      if (event.pickoff) return 1
      if (!pickup) return glove || event.bag ? weight : ease(step, 0.165, 0.342)
      return ease(t - switchAt[side > 0 ? 1 : 0], -0.105, 0.105)
    },
    // His last footprint on that side by a time, or the first that he still stands on after it.
    landed: (side, by) => steps[side > 0 ? 1 : 0].findLast((s) => s.land <= by),
    standsAfter: (side, at) => steps[side > 0 ? 1 : 0].find((s) => s.off > at),
    foot(side, pelvis, hips) {
      const own = this.ownFoot(side, pelvis, hips)
      const { from, to, plain, roll } = own
      if (!plain) return own
      const u = clamp((t - from.off) / plain.time, 0, 1)
      const shoe = (heel) => ({
        ankle: from.ankle.clone().addScaledVector(forward(from.toe), studShift(heel)).setZ(soleHeight(heel)),
        heel,
      })
      const last = shoe(roll(from.off))
      const velocity = last.ankle.clone().sub(shoe(roll(from.off - 0.01)).ankle).multiplyScalar(100)
      const strike = heelStrike(to)
      const end = to.ankle.clone().addScaledVector(forward(to.toe), studShift(strike)).setZ(soleHeight(strike))
      const down = -0.8 * ease(plain.pace, 1.7, 3) - 0.3
      const swung = swingShoe(u, plain.time, plain.pace, plain.stature, plain.hip, { ...last, velocity },
        { ankle: end, heel: strike, velocity: forward(to.toe).multiplyScalar(0.16 * plain.pace).setZ(down) },
        // The foot he threw from comes after him low.
        from.runs ? 0.35 : Math.max(from.glides, 0.6 * from.quiet))
      own.ankle.lerp(swung.ankle, plain.weight)
      own.heel = lerp(own.heel, swung.heel, plain.weight)
      const gap = (print) => Math.hypot(own.ankle.x - print.ankle.x, own.ankle.y - print.ankle.y)
      own.clear = Math.min(0.3 * Math.min(gap(from), gap(to)), 0.05)
      return own
    },
    ownFoot(side, pelvis, hips) {
      const list = steps[side > 0 ? 1 : 0]
      const i = Math.max(
        0,
        list.findLastIndex((s) => t >= s.land),
      )
      const b = list[i + 1]
      const a = b && list[i].pivot ? onTheBall(list[i], t) : list[i]
      // Roll over the ball of the rear foot as the hips move toward
      // the brace. The front studs hold their original world position.
      // A shortened support interval also shortens the push.
      // A shoe turning on its ball always has the heel a little off the dirt.
      const push = Math.max(
        (lerp(0.414, 0.95, a.throws) * a.push + a.rolling * (0.46 + 0.3 * a.jog)) * ease(a.off - a.land, 0.04, 0.13),
        0.12 * ease(Math.abs(a.pivot), 0, 0.2),
        a.hops ? HOP_TOES * ease(a.off - a.land, 0.04, 0.13) : 0,
        a.springs ? HANG_TOES[0][1] : 0,
        a.flies === HANGS ? HOP_TOES * ease(a.off - a.land, 0.04, 0.13) : 0,
      )
      // In a quick shuffle he stays on the ball of his foot. The shoe
      // starts to roll as soon as it is down.
      const quick = 1 - ease(a.off - a.land, 0.2, 0.3)
      const roll = lerp(Math.max(a.land, a.off - lerp(0.137, 0.2, a.throws)), a.land, quick)
      const heelAt = (at) => push * ease(at, roll, a.off) +
        heelStrike(a) * (1 - ease(at, a.land, a.land + 0.089))
      if (!b || t <= a.off) {
        const heel = heelAt(t)
        if (!heel) return { ankle: a.ankle, toe: a.toe, heel: 0 }
        const ankle = a.ankle.clone().addScaledVector(forward(a.toe), studShift(heel))
        return { ankle: ankle.setZ(soleHeight(heel)), toe: a.toe, heel }
      }
      const swing = { from: a, to: b, plain: a.plain, roll: heelAt }
      const u = clamp((t - a.off) / (b.land - a.off), 0, 1)
      if (b.braking) {
        const travel = ease(u, 0, 1)
        const lift = Math.sin(Math.PI * u)
        const ankle = a.ankle.clone().lerp(b.ankle, travel)
        const toe = stepTurn(a.toe, b.toe, u, travel)
        const length = a.ankle.distanceTo(b.ankle)
        const clear = lift * lerp(0.045, 0.105, ease(length, 0.12, 0.95)) * ease(length, 0, 0.08)
        const heel = 0.32 * ease(length, 0.08, 0.6) * lift ** 2 * Math.cos(Math.PI * u)
        ankle.addScaledVector(forward(toe), studShift(heel)).setZ(soleHeight(heel) + clear)
        return { ankle, toe, heel, clear }
      }
      if (b.flies) {
        const release = t - event.throwAt
        const [ahead, aside, up] = curve(release, b.flies.path)
        const share = ease(t, a.off, a.off + b.flies.joins) * (1 - ease(t, b.land - b.flies.down, b.land))
        const hip = pelvis.clone().addScaledVector(across(hips), side * HIP_HALF * b.stature)
        const tip = Math.sin(curve(release, BELT)[0]) * HIP_HALF * (b.flies.out ? 1 : -1)
        const out = point(hip, angle(event.target), side * aside * b.stature, ahead * b.stature, 0).setZ(pelvis.z + (up + tip) * b.stature)
        const from = t < (a.off + b.land) / 2 ? a : b
        const pitch = lerp(from === a ? push : heelStrike(b), curve(release, b.flies.toes)[0], share)
        const ankle = from.ankle.clone().addScaledVector(forward(from.toe), studShift(pitch)).setZ(soleHeight(pitch)).lerp(out, share)
        // Down on the other foot, he keeps this one off the ground until its next step.
        const kept = b.flies.out ? 0.13 * b.stature * ease(release, 0.1, 0.24) * (1 - ease(t, b.land - 0.09, b.land)) : 0
        ankle.z = Math.max(ankle.z, soleHeight(pitch) + kept)
        let toe = stepTurn(a.toe, b.toe, u, ease(u, 0, b.flies.out ? 0.45 : 0.32))
        if (b.flies.out) toe = turn(toe, hips + side * curve(release, b.flies.out)[0], ease(release, -0.36, -0.26) * (1 - ease(release, -0.08, 0.06)))
        return { ...swing, ankle, toe, heel: pitch }
      }
      if (b.swings) {
        const release = t - event.throwAt
        const [ahead, aside, up] = curve(release, SWING)
        const [heel] = curve(release, TOES)
        const share = ease(t, a.off, a.off + 0.14) * (1 - ease(t, b.land - 0.11, b.land))
        const out = point(pelvis, angle(event.target), side * aside * b.stature, ahead * b.stature, 0).setZ(up * b.stature)
        const from = t < (a.off + b.land) / 2 ? a : b
        const pitch = lerp(from === a ? push : heelStrike(b), heel, share)
        const ankle = from.ankle.clone().addScaledVector(forward(from.toe), studShift(pitch)).setZ(soleHeight(pitch)).lerp(out, share)
        return { ...swing, ankle, toe: stepTurn(a.toe, b.toe, u, ease(u, 0.2, 0.9)), heel: pitch }
      }
      // After a crow hop the front leg comes through at once and reaches out low,
      // and stays out in front of him until the hips have caught up.
      const reaches = ease(b.stride, 0, 0.6) * (a.hops || b.catcher ? 1 : 0.7)
      // An infielder brings it in beside the back foot first, and steps out in a quarter of a second.
      const outAt = a.hops || b.catcher ? 0 : ease(b.stride, 0, 0.6) * Math.max(0, 1 - 0.25 / (b.land - a.off))
      // A long way in little time takes all of the time.
      const early = Math.max(0.7, a.ankle.distanceTo(b.ankle) / (b.land - a.off) / 8)
      const travel = ease(u, outAt, a.hops || b.catcher ? lerp(1, Math.min(1, early), reaches) : 1)
      if (a.returning === 1 && b.returning === 1 && !a.near && !b.near) {
        // The heel folds up behind first. The knee then passes the
        // support leg, and the shoe unrolls into the next heel strike.
        const toe = stepTurn(a.toe, b.toe, u, travel)
        const jog = lerp(a.jog, b.jog, travel)
        const lift = ease(a.ankle.distanceTo(b.ankle), 0, 0.23)
        const swinging = Math.sin(Math.PI * u) * lift
        const fold = Math.sin(Math.PI * (u + 0.18 * swinging)) ** 2 * lift
        const heel = lerp(push, heelStrike(b), ease(u, 0.18, 0.79)) +
          (0.22 + 0.27 * jog) * fold - 0.035 * swinging
        const ankle = a.ankle.clone().lerp(b.ankle, travel)
        ankle.addScaledVector(forward(toe), studShift(heel))
        const clear = (0.039 + 0.105 * jog) * fold + (0.021 + 0.064 * jog) * swinging
        return { ...swing, ankle: ankle.setZ(soleHeight(heel) + clear), toe, heel, clear }
      }
      const run = lerp(a.run, b.run, travel)
      const low = Math.max(lerp(a.low, b.low, travel), 1 - ease(pelvis.z, 0.545, 0.763))
      const distance = a.ankle.distanceTo(b.ankle)
      // A foot that moves only a little hardly lifts. But he picks the lead foot
      // up to step into a throw, even if it already stands where it will land.
      const shift = a.drive ? 1 : Math.max(ease(distance, 0, 0.226), ease(b.stride, 0, 0.4))
      const lift = Math.sin(Math.PI * u)
      const recovery = Math.sin(Math.PI * (u + 0.135 * lift)) ** 2
      const ankle = a.ankle.clone().lerp(b.ankle, travel)
      // Swing by the outside of the hip, not straight between two
      // footprints that may be on opposite sides of a turn.
      // In a crow hop the knee comes up and the shoe goes over in front of the
      // foot he pushes off from.
      const sweep = b.hop
        ? point(pelvis, angle(event.target), -side * 0.2, 0.12, 0)
        : a.drive
        ? point(
            pelvis,
            turn(hips, angle(event.target), ease(u, 0.19, 0.588)),
            side * 0.246,
            -0.276 + 0.19 * u,
            0,
          )
        : point(
            pelvis,
            hips,
            side * (0.212 + low * 0.156),
            -(0.19 + 0.177 * run) * Math.cos(Math.PI * u) + low * 0.213,
            0,
          )
      sweep.z = 0.092
      // Before a throw he picks the lead foot up in front of the back leg,
      // on the side his chest faces, then steps out with it at the target.
      if (b.stride) {
        const lifted = point(pelvis, angle(event.target), -side * 0.18, 0.02, 0)
        sweep.lerp(lifted.setZ(0.092), b.stride)
        // With little time, and when it comes down near where it was, he brings it only part
        // of the way back to that leg. A long stride goes past that leg anyway.
        const detour = sweep.clone().sub(ankle).setZ(0).length()
        const time = QUICK_LIFT * (b.land - a.off)
        const near = 1 - ease(distance, 0.4, 0.9)
        if (detour > time) sweep.lerp(ankle.clone().setZ(sweep.z), b.stride * near * (1 - time / detour))
        sweep.lerp(ankle.clone().setZ(sweep.z), 0.95 * reaches * (outAt ? ease(u, 0.6 * outAt, lerp(outAt, 1, 0.4)) : 1))
      }
      const leave = lerp(0.39, 0.291, run)
      // Start a long step back into the throwing drive early, and a long
      // or hurried stride at the target too, so the knee does not snap out.
      const hurry = ease(distance / (b.land - a.off), 3, 5)
      const land = b.drive || b.push ? 0.33 : lerp(0.61, 0.5 - 0.22 * hurry, b.stride)
      ankle.lerp(sweep, ease(u, 0, leave) * (1 - ease(u, land, 1)) * shift * (a.brace || a.flies === HANGS ? 0.39 : 1))
      const out = across(hips).multiplyScalar(side)
      const edge = ankle.clone().sub(pelvis).dot(out)
      // A long outfield return turns the hips across the support
      // leg. Carry the moving shoe a little wider through that turn.
      // The arc goes to zero at both ends so neither print slides.
      const lane = a.outfield && event.throwAt != null && b.land > event.at && a.off < event.throwAt ? 0.2 : 0.16
      const space = Math.max(0, lane - edge) * lift
      ankle.addScaledVector(out, space)
      // His shoe goes round the other one, and never over the top of it. Each print of the
      // other foot counts little by little once that foot is down, and less once it leaves.
      for (const stand of steps[side > 0 ? 0 : 1]) {
        const there = event.hop && b.stride
          // In the air in a crow hop there is no such shoe until the back foot is down.
          ? (stand.hop && (stand.off == null || t < stand.off) ? ease(t, stand.land, stand.land + 0.1) : 0)
          : ease(t, stand.land, stand.land + ROUND_S) * (stand.off == null ? 1 : 1 - ease(t, stand.off, stand.off + ROUND_S))
        if (!there) continue
        const from = ankle.clone().sub(stand.ankle)
        // Any other step passes on that leg's own side.
        if (!b.stride) {
          const beside = 0.22 * (1 - ease(Math.abs(from.dot(forward(hips))), 0.06, 0.3))
          ankle.addScaledVector(out, Math.max(0, beside - from.dot(out)) * ease(lift, 0, 0.4) * there)
          continue
        }
        // Stepping at the target, the lead shoe goes round on the side where it will land.
        const aim = angle(event.target)
        const beside = across(aim).multiplyScalar(Math.sign(b.ankle.clone().sub(stand.ankle).dot(across(aim))) || side)
        const level = 1 - ease(Math.abs(from.dot(forward(aim))), 0.08, 0.32)
        const margin = 0.21 - from.dot(beside)
        ankle.addScaledVector(beside, 0.5 * (margin + Math.hypot(margin, 0.03)) * level * ease(lift, 0, 0.6) * b.stride * there)
      }
      // A swinging shoe clears the dirt even from a crouch. Skimming
      // it along the ground at a run reads as sliding.
      // The stride into a throw reaches out low.
      const reaching = (1 - 0.55 * b.stride * ease(u, 0.28, 0.7)) * (1 - 0.95 * reaches) * (b.turns ? 0.35 : 1)
      // After a hard throw that shoe drags off the ground late, and goes up with the leg.
      const drags = a.drive ? 1 - 0.75 * a.braced * (1 - ease(t - event.throwAt, 0.02, 0.2)) : 1
      ankle.z += drags * (0.111 + 0.245 * run) * (1 - 0.795 * low * (1 - 0.45 * run)) * recovery * shift * reaching
      // Clear a nearby base before the studs reach the raised edge.
      ankle.z += (0.144 - 0.069 * run) * Math.max(a.near, b.near) * lift * shift
      if (b.hop) ankle.z += 0.15 * lift ** 2
      if (a.drive) ankle.z += drags * (a.outfield ? 0.252 : 0.175) * lift ** 2 * (1 - 0.53 * run)
      // After a set throw the trailing leg counterbalances the trunk. The heel
      // follows the throw, then swings out and down to the original print. On film the knee
      // comes up beside the front one before the shoe kicks up behind it.
      // Leave running feeds and bags alone.
      const finish = a.push && !a.runs && !event.pickoff
        ? a.push * ease(b.land - event.throwAt, 0.18, 0.31) *
          ease(t - event.throwAt, -0.02 + 0.05 * a.braced - 0.08 * (a.ownSlot ?? 0), 0.2 + 0.08 * a.braced - 0.08 * (a.ownSlot ?? 0)) * (1 - ease(t, event.throwAt + (a.outfield ? 0.25 : 0.22 + 0.11 * a.braced), b.land)) *
          ease(u, 0, 0.29)
        : 0
      if (a.runs) {
        const folds = ease(t, a.off, a.off + 0.1) * (1 - ease(u, 0.4, 0.95))
        ankle.lerp(point(pelvis, angle(event.target), side * 0.1, -FOLD.behind * b.stature, 0).setZ(FOLD.up * b.stature), folds)
      }
      if (finish) {
        const aim = angle(event.target)
        ankle.addScaledVector(forward(aim), (a.outfield ? -0.36 : -0.4 + 0.14 * (a.ownSlot ?? 0) - 0.42 * a.braced) * finish)
        ankle.addScaledVector(across(aim), side * 0.096 * finish)
        ankle.z += (a.outfield ? 0.44 : 0.54 - 0.3 * (a.ownSlot ?? 0) + 0.3 * a.braced) * finish
      }
      const toe = stepTurn(a.toe, b.toe, u, travel)
      const heel = 0.264 * finish - 0.4 * reaches * ease(u, 0.3, 0.6) * (1 - ease(u, 0.86, 1)) +
        (a.drive ? 0.722 + 0.25 * run : 0.365 + 0.73 * run) * recovery * shift * (1 - 0.67 * low)
      // Come down onto the next print, and lift away from the last one,
      // along a slope. A shoe that is still travelling fast is clear of
      // the dirt even when a deep crouch has pitched its toe down.
      const here = (print) => Math.hypot(ankle.x - print.ankle.x, ankle.y - print.ankle.y)
      const clear = Math.min(0.3 * Math.min(here(a), here(b)), 0.05 + 0.07 * run) * shift
      // Carry the same toe-off angle into the airborne arc. Fade the
      // pivot offset only after evaluating clearance from the print.
      if (b.rolling && u > 0.65) {
        const pitch = heelStrike(b) * ease(u, 0.65, 1)
        ankle.addScaledVector(forward(b.toe), studShift(pitch))
        ankle.z += soleHeight(pitch) - soleHeight(0)
        return { ...swing, ankle, toe, heel: heel + pitch, clear }
      }
      if (push && u < 0.48) {
        const residual = push * (1 - ease(u, 0, 0.48))
        ankle.addScaledVector(forward(a.toe), studShift(residual))
        ankle.z += soleHeight(residual) - soleHeight(0)
        return { ...swing, ankle, toe, heel: heel + residual, clear }
      }
      return { ...swing, ankle, toe, heel, clear }
    },
  }
}
