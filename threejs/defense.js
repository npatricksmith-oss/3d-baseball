import { restMotion } from './locomotion.js'
import { hipBend, prepStep, stanceHalf, stepBack, staysTall } from './prep-step.js'
import { curve, followThrough, loadStride, phaseLag, spring } from './kinetics.js'
import { catchGrip, segmentDistance, shoulderCap } from './arms.js'
import { asDrawn } from './bat-hold.js'
import { airborne, HIP_HALF, legTarget, overFeet, solveLeg, soleHeight, studShift, toeWithKnee, trails, withinReach } from './legs.js'
import { Vector3 as V } from 'three'
import { ballAt, groundDistance, poseAt } from './tracks.js'
import {
  across,
  angle,
  clamp,
  course,
  ease,
  faceAsOn,
  forward,
  joint,
  lerp,
  path,
  point,
  receiving,
  turn,
  watchBall,
} from './motion.js'
import { profile } from './profiles.js'
import { gait, matchFieldSteps, passThigh, runningArm, runningTorso, SETTLE_BACK, tipHips, turnLean, WATCH_SINK, shoulderTip, watchful } from './gait.js'

// How far a runner waiting between the bags turns his chest to the ball.
const WATCH_TURN = 0.8
// How far a runner on second turns his head to find the shortstop.
const SHORTSTOP_CHECK = 1.3
import { comesUp, coveringStance, receivingStance } from './footwork.js'
import { getSet, TAG_UP, tagFacing, tagUp } from './tag-up.js'
import { chestTurn, eyesAt, headTurn, NECK } from './eyes.js'
import { bareHanded, pickBare } from './bare-hand.js'
import { BELT, CHEST as JUMP_CHEST, highest, HIPS as JUMP_HIPS, jumps } from './jump-throw.js'
import { takesItHimself } from './exchange.js'
import { CHEST as EASY_CHEST, HIPS as EASY_HIPS, softness } from './easy-throw.js'
import { CHEST as FLIP_CHEST, firm, flips, GLOVE as FLIP_GLOVE, HIPS as FLIP_HIPS, pendulum, size as flipSize, stepOf as flipStep, swings } from './flip-throw.js'
import { CHEST as RUN_CHEST, DROP, HIPS as RUN_HIPS, LOOKS, onTheRun } from './run-throw.js'
import { kneelShare, kneelToTag, lowTag } from './low-tag.js'
import { stealCover, straddle } from './steal-cover.js'
import { diveBack, divesBack, feetFirst, goesDown, headFirst, slideIn, stealSlide } from './field-slide.js'
import { pickupSteps } from './field-steps.js'
import { HOME_S, delivery, freeLeg, holdSet, setBody } from './delivery.js'
import { playStart } from './swing.js'
import { bareMisses, fieldingEvents, poppedCatches, reachesFor } from './events.js'
import { diveAt, divesFor, drawDive, eventsAt, leaves, stands } from './fielder-dive.js'
import { HOP_RISE } from './crow-hop.js'
import { fieldingBody, fieldsFreely, staysBent } from './fielding-body.js'
import { highArm, leadArm, sideArm, slotOf, throwingArm } from './throw-arm.js'
import { cutHands, cutPlan, plannedCut, pointing } from './cut-call.js'
import { ARRIVE, plannedRelay, relayHands, relayPlan, toThrower } from './relay-ready.js'
import { catcherDown, chaseLow, receivePitch } from './catcher.js'
import { answerAt } from './signs.js'
import { plannedTarget, targetAt, targetPlan } from './throw-target.js'
import { CATCH, coverHand, lineUp, lookBack, stepToBall } from './catch-form.js'
import { bareAt, bareShare, flyHands, gloveAt, gloveShare } from './fly-hands.js'
import { drawWaveOff } from './wave-off.js'
import { holdRunner, holdsRunner, inHold } from './hold-runner.js'
import { withoutReturn } from './past-base.js'

// Between signs a catcher keeps moving his feet: he re-sets a shoe a
// few centimetres, comes up on the balls of his feet and settles. The
// feet take turns stepping from the first frame of the setup, then both
// stay planted from just before the pitcher's leg lift through the
// catch. Each catcher and pitch has its own order and sizes, and the
// same play always gives the same steps.
export const catcherQuiet = -1.27
const catcherHeel = 0.12
export function catcherSettle(seed, side, t, from) {
  const hash = (n) => {
    const x = Math.sin(seed * 12.9898 + n * 78.233) * 43758.5453
    return x - Math.floor(x)
  }
  const window = catcherQuiet - from
  // A setup that starts almost at the leg lift has no time for a step.
  if (window < 0.3) return { lateral: 0, ahead: 0, lift: 0, heel: catcherHeel }
  const count = clamp(Math.round(window / 0.75), 2, 5)
  const slot = window / count
  const span = Math.min(0.24, 0.85 * slot)
  const first = hash(1) < 0.5 ? -1 : 1
  // [start of step, sideways offset before it, forward offset before it]
  const steps = []
  for (let i = 0; i < count; i++) {
    if ((i % 2 ? -first : first) !== side) continue
    const at = from + slot * i + (slot - span) * hash(2 + i)
    const out = hash(10 + i) < 0.5 ? -1 : 1
    steps.push([at, out * (0.025 + 0.03 * hash(20 + i)), (hash(30 + i) - 0.4) * 0.08])
  }
  let lateral = 0,
    ahead = 0,
    lift = 0
  // Walk back from the final stance: each step carries the foot from
  // the offset it starts at to where the next step starts.
  for (let i = steps.length - 1; i >= 0; i--) {
    const [at, x, y] = steps[i]
    const u = ease(t, at, at + span)
    lateral = lerp(x, lateral, u)
    ahead = lerp(y, ahead, u)
    if (u > 0 && u < 1) lift = 0.032 * Math.sin(Math.PI * u)
  }
  // Rise onto the ball of the foot as it leaves the dirt, and keep
  // the heels a little up in the stance.
  return { lateral, ahead, lift, heel: catcherHeel + (0.2 * lift) / 0.032 }
}

export function fieldingWindow(play, contact) {
  return fieldingEvents(play, contact)[0]
}

// From a throw that got by him until he has turned after it.
const REACH_ENDS_S = 0.75
function eventFor(actor, events, t) {
  if (!Array.isArray(events)) return events?.actor === actor ? events : null
  const plays = events.filter((e) => e.actor === actor)
  plays.forEach((e, i) => ends.set(e, playEnds(e, plays[i + 1])))
  return plays.find((e) => ends.get(e) > t)
}
const ends = new WeakMap()
const INTO_NEXT_S = 0.25

// He comes all the way up from one play before he starts on the next, if he has
// the time.
function playEnds(event, next) {
  const last = event.throwAt ?? event.touches?.at(-1)?.at ?? event.at
  if (!next) return Infinity
  return last + clamp(next.at - 1.24 - last, event.reached ? REACH_ENDS_S : 0.5, event.reached ? REACH_ENDS_S : 0.95)
}

// Turn to the ball over the last steps, or on pulling up under a fly.
// Down in a squat for a low throw at a base he reaches out over the knee on his glove side.
// That knee opens outward, so that his arm has room beside it.
const OPENS = 0.5 // radians
function openKnee(pose, { bag, at, height, diving, form }, t) {
  if (!bag || diving || form?.kind !== 'one') return
  const weight = (1 - ease(height, 0.3, 0.6)) * ease(t - at, -0.45, -0.12) * (1 - ease(t - at, 0.05, 0.35))
  if (!weight) return
  const leg = pose.legs[pose.gloveArm]
  leg.opening = (leg.opening ?? 0) + (pose.gloveArm ? 1 : -1) * OPENS * weight
  solveLeg(leg)
}

// A pitcher finishes his delivery first, and a man on a bag turns with
// the steps of his stretch.
const squareFrom = (event) => {
  const waits = event.form && !event.bag && (event.actor.id & 127) !== 1
  return event.at - 0.87 + (waits ? Math.min(0, event.form.arrive - event.at + 0.45) : 0)
}

// The time of a tag he has to turn and reach for after a catch.
const tagAfter = (event) =>
  event?.throwAt == null && !event?.bag && event?.tagToward?.length() > 0.3 &&
    event.tags[0].at - event.at > 0.3 ? event.tags[0].at : null

// How far back from the ball a man at a base leans as he takes it, at most: 5 degrees.
const LEAN_BACK = 0.09
// With time in hand a man runs at his target with the ball before he lets it go, as a pitcher
// does with a ball hit back to him (#258). He turns and runs, he does not go there side-on:
// so do the pitchers in MLB video (docs/calibration/2026-12-26-pitcher-comebacker.md).
// Up to 3 m/s he shuffles into his throw side-on instead.
const RUN_AT_IT = { ground: [2, 3.5], pace: [3, 3.4], turn: [0.08, 0.62] }
const runsAtIt = new WeakMap()
function runsAtTarget(event) {
  if (event?.throwAt == null || !event.target || event.bag || event.pickoff || event.diving) return 0
  if (!runsAtIt.has(event)) {
    const at = (t) => poseAt(event.actor.track, t).position
    const time = event.throwAt - (event.riseAt ?? event.at)
    // Toward his target. He can start by moving away from it, so his pace is the one he comes to.
    const along = (from, to) => at(to).sub(at(from)).dot(forward(angle(event.target)))
    const pace = along(event.throwAt - 0.7, event.throwAt - 0.2) / 0.5
    runsAtIt.set(event, ease(time, 0.9, 1.2) * ease(along(event.at, event.throwAt), ...RUN_AT_IT.ground) *
      ease(pace, ...RUN_AT_IT.pace))
  }
  return runsAtIt.get(event)
}

// The way he goes when nothing else turns him.
function headingAlong(actor, contact, cover) {
  const initial = actor.fielding ? angle(new V(...actor.track[0][1]).negate()) : (3 * Math.PI) / 4
  return (at) => {
    const route = course(actor.track, at, 0.45)
    if (!route) return initial
    const first = route.watched ? route.first : turn(initial, route.first, 1)
    // He turns with his first step, but never before the ball is hit.
    const from = route.start < contact ? route.start - 0.15 : Math.max(contact, route.start - 0.15)
    return lerp(
      initial,
      first + (cover ? cover.facing(at) : route.heading) - route.first,
      ease(at, from, from + 0.41),
    )
  }
}

// How he faces to take the ball and then to throw it, counted on in one turn.
// He comes side-on first and then opens to his target: a relay man turns to his
// glove side for that, all in one direction. `sideways` is how far, in radians.
const SIDE_ON = 0.9
// Taking a toss on his way over a base he runs on with his hips along his way, and only
// turns this part of the way to the thrower.
const ON_THE_WAY = 0.2
// How far his body stays behind the toss, in metres: the recording has the ball at his middle.
const TOSS_BEHIND = 0.3
const tossOnTheWay = (event) =>
  event.actor.runOut != null && event.height > 0.9 && event.touches?.length && !event.reached && event.throwAt == null
function facings(actor, event, headingAt, incoming, outgoing, sideways) {
  const ready = headingAt(squareFrom(event) + 0.35)
  const receive = event.reached
    ? turn(ready, incoming - event.beyond, 1) + event.beyond
    : tossOnTheWay(event)
    ? lerp(ready, receiving(actor.track, event.at, incoming, ready), ON_THE_WAY)
    : receiving(actor.track, event.at, incoming, ready)
  return { receive, aim: turn(receive, outgoing + sideways, 1) - sideways }
}

function headingFor(actor, root, t, event, incoming, outgoing, cover, square, contact, sideways = 0) {
  const headingAt = headingAlong(actor, contact, cover)
  // Choose a turn direction at the start of each transition. Choosing it
  // afresh at every frame can jump by pi halfway through a moving pivot.
  let heading = headingAt(t)
  if (event && square) {
    const end = event.throwAt ?? event.riseAt ?? event.at
    const { receive, aim } = facings(actor, event, headingAt, incoming, outgoing, sideways)
    const reset = headingAt(end + 0.41)
    const returnTo = turn(aim, reset, 1) + heading - reset
    heading = lerp(heading, receive, square)
    if (event.throwAt != null) {
      const late = ease(t - end, Math.max(-0.73, event.at - end + 0.05), -0.08)
      const runs = runsAtTarget(event)
      const soon = runs && ease(t - (event.riseAt ?? event.at), ...RUN_AT_IT.turn)
      heading = lerp(heading, aim, lerp(late, Math.max(late, soon), runs))
    }
    // Watch a stationary throw all the way in before turning away. Count the
    // ground he has covered, not how far off he is: a loop can bring him back
    // to the spot, and he would spin round to the target again.
    // To go right round he needs longer: his shoes have to go round with him.
    const distance = Math.max(0, groundDistance(actor.track, t) - groundDistance(actor.track, end + 0.21))
    const round = ease(Math.abs(returnTo - heading), 1.8, 2.8)
    const resume = ease(t - end, 0.21, 0.68 + 0.3 * round) * ease(distance, 0.025, 1.25)
    heading = lerp(heading, returnTo, resume)
    // With the ball in hand and time before the tag, turn to the runner. With
    // little time he starts as he takes it, or his hips would whip round.
    const tag = tagAfter(event)
    if (tag) {
      const from = event.at + 0.08 * ease(tag - event.at, 0.3, 0.6)
      heading = lerp(heading, turn(receive, angle(event.tagToward), 1), ease(t, from, tag - 0.05))
    }
  }
  return heading
}

// From shares of stature toward one side, ahead and up to metres.
const at3 = ([x, y, z], side, stature) => [side * x * stature, y * stature, z * stature]

// How much of a leap a high ball away from the bags takes. He comes down after
// it even when the catch ends the play.
const leapOf = (event) =>
  event && !event.bag ? ease(event.height / profile(event.actor).stature, 2.38, 2.6) : 0

// How much of his full reach he needs for a ball over his head. He gets under
// it and straightens his arm, then goes up on his toes, and leaves the ground
// only for what is left (#254).
const TIPTOE = 0.8 // how far his heels come up, in radians: about 7 cm
const overHead = (event) =>
  event && !event.diving && !event.receive && !event.reached && event.riseAt == null
    ? ease(event.height / profile(event.actor).stature, 1.95, 2.15) : 0
// A batted ball in the air that he takes on his feet over his shoulders.
const aloft = (event) =>
  event?.caughtInAir && !event.diving && !event.receive && !event.reached && !event.bag && event.riseAt == null
    ? ease(event.height / profile(event.actor).stature, ...CATCH.shoulders) : 0
// On a bag he keeps his foot where it is and has his own way up (`tiptoe`).
const tallFor = (event) => event?.bag ? 0 : overHead(event)
const TOES_IN = 0.06 // metres
// How far his heel is up to stand this tall.
function heelFor(height) {
  let [low, high] = [0, TIPTOE]
  if (height >= soleHeight(high)) return high
  for (let i = 0; i < 20; i++) {
    const mid = (low + high) / 2
    if (soleHeight(mid) < height) low = mid
    else high = mid
  }
  return high
}

// At full stretch: the leg from the hip to the ankle, by stature, and how far his
// ankle is above and in front of its print once he is up on that toe on the bag, in
// metres. EDGE is what the roll onto the inside of the shoe takes from it. His hips
// do not go down between his feet below SITS_LEAST, by stature.
const REAR_LEG = 0.985
const TOE_RISE = 0.1
const TOE_ROLL = 0.1
const EDGE = 0.014
const LONGEST = 0.92
const SITS_LEAST = 0.64
const STAYS_HIGH = 0.05
// How far his neck stays above his hips at the least, by stature.
const HEAD_UP = 0.2
// How far his trunk still leans to the front foot when he has sat up from a long stretch, as a slope.
const SITS_UP = 0.5
const CHEST_DOWN = 0.07
const ARM_OUT = 0.765 // from his neck to the ball

// An underhand toss: his hand stays up at the target and he stays low this
// long after the ball has gone, in seconds from the release (#256).
const TOSS_UP = [0.4, 0.8]
// How far his chest goes out over his feet for it, in metres. Read from a slow replay of a
// second baseman's toss: his back stays halfway down to level, over legs that are not deeply bent.
const TOSS_BOW = 0.3

// Each envelope depends only on the clock and the selected defensive play.
// A throw can begin while the fielder is still finishing the exchange.
// He has the last ball of the play in the open. The recording leaves it where he
// took it, but he goes on with it in his glove and brings it in to his chest.
const keepsGoing = (event) =>
  event.terminal && !event.bag && !event.receive && !event.diving && !event.riseAt && !event.reachOnly && !event.tags?.length

function phases(event, t, flip) {
  const dt = event ? t - event.at : -10
  const release = event?.throwAt == null ? -10 : t - event.throwAt
  const down = !event?.standing && event?.riseAt ? ease(dt, -0.29, 0.08) : 0
  const slide = event?.riseAt
    ? down * (1 - ease(t, event.riseAt - 0.29, event.riseAt + 0.17))
    : down
  const overhead = ease(event?.height ?? 0, 1.54, 2.08)
  const hang = 0.032 * overhead
  const stay = event?.reachOnly || (event?.terminal && !keepsGoing(event))
  // On a long stretch the glove goes out last (footwork.js).
  const lastly = event?.bag && event.throwAt == null ? ease(event.stretchDistance, 1.1, 2.1) : 0
  // He comes up out of a squat for a low ball at a base with his whole body, and that takes
  // longer than to bring in his hands, if he has the time before he throws.
  const deep = event?.bag && !event.diving
    ? (1 - ease(event.height, 0.3, 0.7)) * (event.throwAt == null ? 1 : ease(event.throwAt - event.at, 0.55, 0.75)) : 0
  // At a base he waits behind the ball. With time before his throw he comes forward from there
  // over more of it, or his body leaps to catch up with his route.
  const leaves = event?.throwAt == null ? 0.272 : clamp(0.72 * (event.throwAt - event.at), 0.272, 0.38)
  const field =
    (event?.diving || event?.pickoff ? 0 : 1) *
    // The man who holds a runner goes for a throw over from his target, so he starts sooner.
    ease(dt, (event?.actor.hold?.ball ? -0.5 : -0.4) + 0.15 * lastly, -0.028 + 0.024 * lastly) *
    lerp(1 - ease(dt - hang, 0.025 + 0.095 * lastly, event?.bag ? leaves + 0.13 * Math.max(lastly, deep) : 0.33 + 0.036 * overhead), 1, stay ? 1 - Math.max(leapOf(event), tallFor(event)) : 0)
  const low = event?.receive ? 0 : field * (1 - ease(event?.height ?? 1, 0.35, 1.04))
  const high = field * ease(event?.height ?? 1, 1.55, 2.1)
  const reach = event?.reachOnly || (event?.bag && event.stretchDistance > 1.1) ? field : field * (event?.lunge ?? 0)
  // The outfielder has room for a gather step. Let him reach the
  // glove forward and drop the throwing hand before the stride.
  const gather =
    event?.throwAt && (event.actor.id & 127) >= 7 && !event.bag
      ? ease(event.throwAt - event.at, 0.64, 0.823)
      : 0
  const exchange =
    stay || event?.diving || event?.reached
      ? 0
      : ease(dt - hang, 0.035 + 0.05 * deep, 0.24 + 0.088 * overhead + 0.13 * deep) *
        (1 - ease(dt, 0.37, 0.72)) *
        (1 - ease(release, -0.34, -0.13))
  // A rushed throw must still let the glove reach the pickup first.
  const throwMove =
    ease(release, -0.4 - 0.167 * gather, -0.145 - 0.144 * gather) *
    ease(dt, 0, 0.12) *
    (1 - (flip ? ease(release, ...TOSS_UP) : ease(release, 0.21, 0.52)))
  const follow = ease(release, -0.078, 0.144)
  const hold =
    event?.heldAt == null
      ? 0
      : ease(t - hang, event.heldAt + 0.025 + 0.06 * deep, event.heldAt + 0.24 + 0.062 * overhead + 0.13 * deep) *
        (1 - ease(release, -0.32 - 0.144 * gather, -0.126 - 0.141 * gather))
  return { dt, release, slide, field, low, high, reach, exchange, throwMove, follow, hold, deep }
}

// A clean grounder gives the fielder a step to gather the ball.
// Reduce that step continuously for a quick feed. Tags, bag pivots
// and dives have their own constraints on both hands and feet.
function grounderMotion(event, dt, release) {
  const room = event?.throwAt != null && event.target && !event.pickoff && !event.bag && !event.diving &&
    !event.riseAt && !event.receive && !event.touches?.length && !event.tags?.length
    ? (1 - ease(event.height, 0.35, 0.83)) * ease(event.throwAt - event.at, 0.42, 0.73)
    : 0
  const gather = room * ease(dt, 0.092, 0.216) * (1 - ease(release, -0.41, -0.165))
  return {
    approach: room * ease(dt, -0.72, -0.395) * (1 - ease(dt, -0.39, -0.14)),
    gather,
    carry: gather * (1 - ease(dt, 0.24, 0.55)),
  }
}

// Low feeds turn the palm up for a short toss. Higher throws lead with
// the elbow, then snap forward. Both arcs go through the recorded knot.
function throwPath(release, releasePoint, aim, coil, flip, outfield, stature, drive, sideOn) {
  // The hand trails the turning chest before whipping through release.
  // From side-on it starts farther behind the elbow.
  // Retime the final arc with a continuous slope either side of zero.
  // Both the release knot and the outer keys stay exactly where they were.
  const lag = 1 - ease(Math.abs(release), 0, release < 0 ? 0.099 : 0.063)
  const sweep = release + 1.12 * drive * release * lag ** 2
  const slot = releasePoint.z - (1.435 * stature - 0.024)
  const reachScale = 0.2 + 0.8 * stature
  // A shorter fielder's shoulders can dip through the toss. Keep the
  // follow-through rising from the ball even as the torso comes down.
  const follow = (x, y, z, rise) => {
    const hand = aim(x, y, z)
    hand.z = Math.max(hand.z, releasePoint.z + rise)
    return hand
  }
  return flip
    ? path(release, [
        [-0.31, aim(0.19, 0.24, -0.3)],
        // The ball comes out of the glove low in front of his knees and goes straight from there.
        [-0.17, aim(0.3, 0.1, -0.55)],
        [-0.076, aim(0.32, 0.1, -0.56)],
        [0, releasePoint],
        // It goes on toward the target, below his face.
        [0.106, follow(0.27, 0.57, -0.3, 0.08)],
        [0.22, follow(0.26, 0.58, -0.34, 0.04)],
        [0.4, follow(0.25, 0.45, -0.42, -0.06)],
        [0.8, aim(0.19, 0.12, -0.5)],
      ])
    : path(sweep, [
        [outfield ? -0.487 : -0.38, coil(0.081, 0.378, -0.19)],
        [outfield ? -0.339 : -0.287, coil(0.174, 0.342, -0.316)],
        [-0.2, coil(0.477, 0.308, 0.044)],
        [-0.142, coil(0.571, 0.089, 0.302)],
        [-0.093, aim(0.403, -0.287 - 0.11 * sideOn, outfield ? 0.329 : 0.28)],
        // Start the last sweep early enough to carry the ball smoothly
        // into the recorded release, even on a long outfield throw.
        [-0.075, aim(0.43, -0.114 - 0.1 * sideOn, 0.24 + 0.348 * slot)],
        [-0.056, aim(0.484, 0.129 - 0.05 * sideOn, 0.226 + 0.59 * slot)],
        [0, releasePoint],
        [0.037, aim(0.159, (0.73 + 0.025 * sideOn) * reachScale, 0.055 + 0.233 * slot)],
        [0.092, aim(-0.068, 0.647 * reachScale, -0.138)],
        [0.192, aim(-0.305, 0.205, -0.45)],
        [0.52, aim(0.21, 0.07, -0.52)],
      ])
}

// How far the hips sit back over the rear leg before a set throw, as a
// share of stature.
const THROW_SHIFT = 0.3

// Turn of the hips and of the chest on a set overhand throw, in degrees from
// facing the target: positive is closed, the glove shoulder toward it. The
// angles at front-foot contact and release, the time of the fastest turn and
// the order (hips first) follow measured infielders. See MOTION-REFERENCES.md.
const throwHips = [
  [-0.45, 84],
  [-0.24, 86],
  [-0.175, 75],
  [-0.14, 59],
  [-0.103, 35],
  [-0.07, 16],
  [-0.035, 3],
  [0, -4],
  [0.1, -19],
  [0.2, -24],
]
const throwChest = [
  [-0.45, 88],
  [-0.24, 99],
  [-0.17, 100],
  [-0.14, 98],
  [-0.105, 85],
  [-0.071, 54],
  [-0.035, 27],
  [0, 9],
  [0.05, -4],
  [0.1, -15],
  [0.2, -34],
]

// An infielder turns farther: on film his back shows a little to the target's side while he
// still steps toward it. He starts to unwind sooner, as the front foot goes out.
const infieldHips = [
  [-0.5, 104],
  [-0.4, 118],
  [-0.32, 118],
  [-0.24, 102],
  [-0.175, 80],
  [-0.14, 60],
  [-0.103, 32],
  [-0.07, 11],
  [-0.035, 1],
  [0, -4],
  [0.1, -19],
  [0.2, -24],
]
const infieldChest = [
  [-0.6, 100],
  [-0.48, 128],
  [-0.38, 138],
  [-0.3, 138],
  [-0.24, 130],
  [-0.18, 116],
  [-0.14, 98],
  [-0.105, 75],
  [-0.071, 49],
  [-0.035, 18],
  [0, -4],
  [0.05, -15],
  [0.1, -23],
  [0.2, -36],
]

// How far a fielder turns side-on before he throws, and how hard the throw
// is. The harder it is, the bigger the turn and the step: a third baseman
// going across the diamond or an outfielder going for a base uses all of
// both, a short throw less. Not for a quick feed, an underhand flip, a pivot
// on a bag or a throw from the ground.
// How long after a pickup he starts to turn, if he has the time.
const RISE = 0.14
const throwForms = new WeakMap()
// How much of the soft throw of easy-throw.js it is.
const softly = (event) => (softness(event) && fieldsFreely(event) ? softness(event) : 0)
const noForm = { sideOn: 0, effort: 0, planted: 0, strides: 0, carry: 0, turnFrom: -0.5, turnTo: -0.25 }
function throwForm(play, event) {
  if (event?.throwAt == null || !event.target || event.pickoff || event.bag || event.diving ||
      event.riseAt || event.touches?.length)
    return noForm
  if (!throwForms.has(event)) {
    const { throwAt, actor } = event
    const at = (t) => poseAt(actor.track, t).position
    const release = ballAt(play.ball, throwAt)
    const move = at(throwAt + 0.1).sub(at(throwAt - 0.1)).setZ(0).divideScalar(0.2)
    // Set to throw, he goes at his target at up to 3 m/s: that is his step into
    // the throw, and he plants for it. Only what he moves to the side of it, away
    // from it or faster than that is running.
    const toward = forward(angle(event.target))
    const along = move.dot(toward)
    const stray = Math.hypot(move.dot(across(angle(event.target))), Math.min(0, along), Math.max(0, along - 3))
    const time = throwAt - event.at
    const hurry = event.hurry ?? 1 - ease(time, 0.42, 0.72)
    // From low down he throws side-arm: only a flip from under his knees has no turn or stride.
    const stands = ease(release.z, 0.85, 1.2)
    const planted = stands * (1 - ease(hurry, 0.15, 0.75)) * (1 - ease(stray, 0.5, 1.7))
    // In a hurry he skips the shuffle, but with time for one step he still strides and
    // follows through, unless he is running somewhere else.
    const strides = stands * Math.max(planted, ease(time, 0.5, 0.75) * (1 - ease(stray, 0.8, 2)),
      // A catcher's whole throw is one jump into a long step.
      (actor.id & 127) === 2 ? ease(time, 0.38, 0.5) * (1 - ease(stray, 0.8, 2)) : 0)
    const pace = lerp(move.length(), stray, planted)
    // How much of that throw he makes on the move at his target.
    const carry = planted * ease(along, 0.5, 2.2)
    // Metres per second off the hand.
    const effort = event.share != null ? ease(event.share, 0.6, 1) : ease(ballAt(play.ball, throwAt + 0.04).distanceTo(release) / 0.04, 22, 33)
    const sideOn = stands * ease(time, 0.4, 0.58) * (1 - 0.3 * hurry) *
      (1 - lerp(0.6, 0.3, effort) * ease(pace, 2, 5)) * lerp(0.5, 1, effort)
    // An infielder with the ball in hand early turns as he comes out of the
    // pickup, not at the last moment, and shuffles at the target from there.
    // Seconds before the release.
    const early = (actor.id & 127) <= 6 && sideOn
      ? lerp(clamp(throwAt - event.at - RISE, 0.5, 1.4), 0.5, runsAtTarget(event)) : 0.5
    const turnTime = lerp(0.25, 0.4, ease(early, 0.6, 1))
    throwForms.set(event, { sideOn, effort, planted, strides, carry, turnFrom: -early, turnTo: turnTime - early })
  }
  return throwForms.get(event)
}

// On a double-play or relay catch at a bag (within normal reach, not a stretch),
// orient between the incoming throw and outgoing target instead of chasing the
// ball's offset from the bag. That offset can sit beside or behind the fielder
// and spin him away from both the feed and the throw.
const relayEvents = new WeakMap()
export function relayEvent(event) {
  if (
    !event?.bag ||
    event.throwAt == null ||
    !event.target?.lengthSq() ||
    !event.incoming?.lengthSq() ||
    event.diving ||
    event.reachOnly ||
    event.receive ||
    event.touches?.length ||
    event.stretchDistance > 1.1
  )
    return event
  if (relayEvents.has(event)) return relayEvents.get(event)
  const feed = angle(event.incoming)
  const aim = angle(event.target)
  const side = event.throwingSide ?? event.actor.throwingSide ?? 1
  const off = event.point?.clone().sub(poseAt(event.actor.track, event.at).position).setZ(0)
  // Stay square to the feed when it arrives wide on the throwing side so the
  // glove arm does not cut back across the chest before the exchange.
  const room = off ? 1 - ease(off.dot(across(feed)) * side, 0.25, 0.55) : 1
  const maxOpen = (35 * Math.PI) / 180
  const receive = feed + clamp((turn(feed, aim, 1) - feed) * 0.5, -maxOpen, maxOpen) * room
  const adjusted = { ...event, facing: forward(receive) }
  relayEvents.set(event, adjusted)
  return adjusted
}

// On his way across the bag with a throw to make at once, he touches it with
// his glove-side foot. That leaves two steps: plant the other foot, then stride.
// From the throwing-side foot there are three, too many for the time.
const QUICK_TURN_S = 0.5
// Turning a play on a base: how much taller he stands at the release than at the catch, and how
// far his hips and shoulders go to the glove side (metres for a man of ordinary size).
const TURN_RISE = 0.09
const TURN_ASIDE = [0.04, 0.18]
const quickTurn = (event) =>
  event.throwAt != null && event.throwAt - event.at < QUICK_TURN_S && !event.tags?.length && !event.touches?.length

// Roll the wrist outward as the catcher presents the target. The arm
// solver mirrors this rotation for the opposite glove hand.
export function gloveRoll(catcher, hold) {
  return -0.47 + 1.71 * catcher + 0.31 * hold
}

// How long his bare hand stays down after a ball that it did not hold, s [E].
const FUMBLE_S = 0.12
// The ball is off his glove at once. His hands go with it to the second catch.
function afterPop(event, events) {
  const next = (event?.popped || event?.reached || event?.fumbled) && events.find((e) => e.actor === event.actor && e.at > event.at)
  // With nothing in the glove he turns after the throw.
  if (event?.reached) return { next, start: event.at + 0.1, end: Math.min(event.at + REACH_ENDS_S, (next?.at ?? Infinity) - 0.03) }
  // His hand was at the ball: he straightens up and looks for it first.
  if (event?.fumbled) return { next: next || null, start: event.at + FUMBLE_S, end: Math.min(event.at + FUMBLE_S + 0.45, (next?.at ?? Infinity) - 0.03) }
  return next ? { next, start: event.at + 0.02, end: Math.min(event.at + 0.4, next.at - 0.03) } : null
}

// The recording has a pitcher on the rubber until the ball is hit, and then where he landed,
// 1.25 m on, in one step of 0.02 s. That is no run: his body leaned as in a sprint for as long
// as the step counted in his speed, and then stood up in one picture.
const landings = new WeakMap()
function fromLanding(actor) {
  const { track } = actor
  if (!landings.has(track)) {
    const i = track.findIndex(([t, [x, y]], k) => {
      if (!k || t > 1.2) return false
      const [t0, [x0, y0]] = track[k - 1]
      return Math.hypot(x - x0, y - y0) > 12 * (t - t0)
    })
    landings.set(track, i < 0 ? track : track.map((s, k) => (k < i ? [s[0], track[i][1], ...s.slice(2)] : s)))
  }
  const landed = landings.get(track)
  return landed === track ? actor : { ...actor, track: landed }
}

// A man who steps off the bag after a force keeps his feet there while he is
// near it. If the recording then has him carry the ball in, he walks with it.
const walkOffs = new WeakMap()
function afterForce(event) {
  if (!event) return null
  if (!walkOffs.has(event)) {
    let change = null
    if (receivingStance(relayEvent(event))?.stepThrough) {
      const { track } = event.actor
      const settled = event.at + comesUp(event).times[1] + 0.02
      const spot = poseAt(track, settled).position
      const gone = (t) => poseAt(track, t).position.distanceTo(spot)
      for (let t = settled; t < track.at(-1)[0]; t += 0.05)
        if (gone(t) > 0.45) {
          // He walks off as his hips go, not when they have left his feet behind.
          let start = t
          while (start - 0.05 > settled && gone(start) > 0.1) start -= 0.05
          change = { next: null, start, end: start + 0.5 }
          break
        }
    }
    walkOffs.set(event, change)
  }
  return walkOffs.get(event)
}

// The turn of a double play is made on the spot, and his feet stay where the throw
// left them. The recording takes him off the bag right after it, or the viewer does
// to leave it to the runner. He finishes his throw first and then goes there.
const TURN_OFF_S = [0.26, 0.86]
const turnOffs = new WeakMap()
function afterPivot(event) {
  if (event?.throwAt == null) return null
  if (!turnOffs.has(event)) {
    let change = null
    if (receivingStance(relayEvent(event))?.pivot) {
      const { throwAt, actor } = event
      const spot = poseAt(actor.track, throwAt).position
      const [start, end] = TURN_OFF_S.map((s) => throwAt + s)
      if (poseAt(actor.track, end).position.distanceTo(spot) > 0.05) {
        const track = actor.track.filter(([t]) => t < throwAt)
        const [, , yaw] = track.at(-1)
        // The foot that swings through after the ball goes first, so that it does
        // not come down in front of a runner who slides in.
        change = { next: null, start, end, first: (event.throwingSide ?? 1) > 0 ? 1 : 0, stays: { ...actor, track: [...track, [throwAt, spot.toArray(), yaw]] } }
      }
    }
    turnOffs.set(event, change)
  }
  return turnOffs.get(event)
}

// The man who has tagged a runner diving back stands up and steps off, to the
// side of the bag he is already on, so that the runner can get up (#240).
const TAG_OFF_S = [0.04, 0.6]
const TAG_OFF_M = 1.05
const stepOffs = new WeakMap()
// He goes down on a knee for the tag (low-tag.js).
function kneelPlan(play, event, base) {
  const runner = event.tags?.length && play.actors.find((a) => a.id === event.tags.at(-1).runner)
  return runner ? lowTag(event, runner, (at) => asDrawn(playerPose(play, runner, at, event.at, [event], base))) : null
}

function afterTag(play, event, stanceAt, base) {
  const tag = event?.throwAt == null && event?.tags?.at(-1)
  if (!tag) return null
  if (!stepOffs.has(event)) {
    const dive = divesBack(play).find((d) => d.runner === tag.runner && tag.at >= d.leave && tag.at <= d.up)
    let change = null
    if (dive) {
      const [start, end] = TAG_OFF_S.map((s) => tag.at + s)
      const d = base / Math.SQRT2
      const to = new V(...dive.to).setZ(0)
      const bag = [new V(d, d), new V(0, 2 * d), new V(-d, d)].sort((a, b) => a.distanceTo(to) - b.distanceTo(to))[0]
      const body = new V(...dive.from).sub(new V(...dive.to)).setZ(0).normalize()
      const off = stanceAt(start).pelvis.clone().sub(bag).setZ(0).normalize()
      // Never on the side the runner lies on.
      off.addScaledVector(body, -Math.max(0, off.dot(body) + 0.2)).setLength(TAG_OFF_M)
      const actor = { ...event.actor, track: [[0, bag.add(off).toArray(), 0]], beside: true, hold: null }
      change = { next: null, start, end, actor, hold: true }
    }
    // One who tagged from his knee gets up where he is, not where the recording
    // has him: that can be on top of the runner.
    const knee = !dive && !stealCover(play, event.actor, event, base) && kneelPlan(play, event, base)
    if (knee) {
      const actor = { ...event.actor, track: [[0, knee.stands.toArray(), 0]], beside: true, hold: null }
      change = { next: null, start: knee.rises, end: knee.end, actor, hold: true }
    }
    stepOffs.set(event, change)
  }
  return stepOffs.get(event)
}

// How far a shin leans over a flat shoe before the heel has to leave the dirt.
const ANKLE_FLEX = 0.7

// Hand the body from one play to the next. The trunk turns the short
// way (chosen once, as `way`, or a half turn could change sides midway)
// and carries the arms round with it. The feet step across one after the
// other, so a foot planted in both stays planted. `first` is the leg that goes
// first, his glove side if it is not given.
export function handOver(from, to, k, way, first = to.gloveArm) {
  const u = ease(k, 0, 1)
  const turned = (a, b, by = u) => lerp(a, a + turn(way, b - a, 1), by)
  const pose = { ...to, pelvis: from.pelvis.clone().lerp(to.pelvis, u), hips: turned(from.hips, to.hips) }
  pose.chest = pose.hips + lerp(from.chest - from.hips, turn(0, to.chest - to.hips, 1), u)
  pose.head = pose.hips + lerp(from.head - from.hips, turn(0, to.head - to.hips, 1), u)
  for (const key of ['hipPitch', 'look', 'stride']) pose[key] = lerp(from[key] ?? 0, to[key] ?? 0, u)
  const local = (p, frame) => {
    const d = p.clone().sub(frame.pelvis)
    return new V(d.dot(across(frame.hips)), d.dot(forward(frame.hips)), d.z)
  }
  const mix = (a, b) => {
    const d = local(a, from).lerp(local(b, to), u)
    return pose.pelvis.clone().addScaledVector(across(pose.hips), d.x).addScaledVector(forward(pose.hips), d.y).setZ(pose.pelvis.z + d.z)
  }
  const numbers = (a, b) => {
    const out = { ...b }
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)]))
      if (typeof (a[key] ?? b[key]) === 'number') out[key] = lerp(a[key] ?? 0, b[key] ?? 0, u)
    return out
  }
  // Bend each limb about its own joint again: a blended knee or elbow
  // would shorten the limb halfway round.
  const bend = (a, b, mid, length) => joint(a, b, mid.clone().sub(a.clone().lerp(b, 0.5)), length)
  pose.neck = mix(from.neck, to.neck)
  pose.glove = { ...numbers(from.glove, to.glove), angle: turned(from.glove.angle, to.glove.angle) }
  pose.arms = to.arms.map((b, i) => {
    const a = from.arms[i]
    const arm = { ...numbers(a, b), shoulder: mix(a.shoulder, b.shoulder), hand: mix(a.hand, b.hand) }
    const length = lerp(a.shoulder.distanceTo(a.elbow), b.shoulder.distanceTo(b.elbow), u)
    arm.elbow = bend(arm.shoulder, arm.hand, mix(a.elbow, b.elbow), length)
    return arm
  })
  pose.legs = to.legs.map((b, i) => {
    const a = from.legs[i]
    const step = i === first ? ease(k, 0, 0.48) : ease(k, 0.45, 1)
    // A shoe turns as it goes through the air, not under his weight.
    const leg = { ...numbers(a, b), toe: turned(a.toe, b.toe, step), hip: mix(a.hip, b.hip) }
    const gap = Math.hypot(a.ankle.x - b.ankle.x, a.ankle.y - b.ankle.y)
    leg.ankle = a.ankle.clone().lerp(b.ankle, step)
    const lift = Math.sin(Math.PI * step) * ease(gap, 0.03, 0.2)
    leg.ankle.z = Math.max(leg.ankle.z + 0.13 * lift, soleHeight(leg.heel) + 0.06 * lift)
    // The hips can leave the trailing foot behind, but never by more than a straight leg.
    const reached = leg.ankle.clone()
    withinReach(leg.hip, leg.ankle, leg.length, 1, 0.2)
    // The print goes up and along with the shoe. One left on the dirt would slide, and
    // near a bag, where the leg is set again from its print, it would pull the foot back.
    if (a.print && b.print) {
      leg.print = a.print.clone().lerp(b.print, step).add(leg.ankle).sub(reached)
      leg.print.z += 0.13 * lift
    }
    // The knee points between the hips, which turn all the time, and the shoe.
    const out = ({ hip, knee, ankle }) => knee.clone().sub(hip.clone().lerp(ankle, 0.5))
    const pole = out(a).lerp(out(b), (u + step) / 2).add(leg.hip.clone().lerp(leg.ankle, 0.5))
    leg.knee = bend(leg.hip, leg.ankle, pole, lerp(a.hip.distanceTo(a.knee), b.hip.distanceTo(b.knee), u))
    // The heel comes up as the shin leans over the shoe. A flat one would bend the ankle too far.
    const shin = leg.knee.clone().sub(leg.ankle)
    leg.heel = Math.max(leg.heel, Math.atan2(shin.dot(forward(leg.toe)), shin.z) - ANKLE_FLEX)
    return leg
  })
  return pose
}

// Keep one event per throw, so that its footprints are planned once.
const pickoffEvents = new WeakMap()
function pickoffEvent(play, actor) {
  if (!pickoffEvents.has(play)) {
    const [throwAt, [, , height], velocity] = play.ball[0]
    const { front, back, hand } = setBody(play, actor, 0, profile(actor))
    const target = new V(...velocity)
    pickoffEvents.set(play, {
      actor, at: 0, throwAt, target, height,
      pickoff: { front, back, aim: pickoffAim(target, hand) },
    })
  }
  return pickoffEvents.get(play)
}

// How far ahead of the middle of his trunk a man at a bag holds the glove, so that his
// forearm is outside his shirt, in metres.
const HOLD_ROOM_M = 0.32

// How far the head turns from the chest while he looks in from the set.
const NECK_TURN = 1.4

// He turns from the plate to the base with his glove shoulder leading. For
// second base that is the long way for his chest, never over his arm side.
const plate = -Math.PI / 2
const pickoffAim = (target, throwingSide) => turn(plate - 0.5 * throwingSide, angle(target), 1)
const pickoffHeading = (aim, throwAt, t) => lerp(plate, aim, ease(t, 0, throwAt - 0.2))

// Until he takes the ball, or the last man in the play does, a fielder
// stepping about under it faces it. Straight over his head it gives no
// direction, so he keeps the last one.
const sights = new WeakSet()
function keepSight(play, actor, contact, events, track = actor.track) {
  if (sights.has(track)) return
  // His steps to a throw do not change which way he faces (wide-throw.js). Not
  // for a copy that moves him again.
  const { stepsFrom } = actor
  if (stepsFrom?.to === track) {
    keepSight(play, actor, contact, events, stepsFrom.track)
    if (sights.has(stepsFrom.track)) {
      sights.add(track)
      faceAsOn(stepsFrom.track, track)
    }
    return
  }
  const plays = Array.isArray(events) ? events : events ? [events] : []
  // The catcher stays down for a pitch. He watches a ball in play like the others.
  if ((actor.id & 127) === 2 && (!play.pitch || play.pitch.contact == null || play.pitch.call === 'Foul' || plays[0]?.receive)) return
  sights.add(track)
  const own = plays.find((e) => e.actor === actor)
  const until = (own ?? plays.at(-1))?.at ?? play.duration ?? Infinity
  const ready = angle(new V(...track[0][1]).negate())
  let last = ready
  const sight = (t) => {
    const to = ballAt(play.ball, Math.max(t, contact)).sub(poseAt(track, t).position)
    if (Math.hypot(to.x, to.y) > 1.5) last = angle(to)
    return last
  }
  const taking = own?.facing && !own.receive ? { heading: angle(own.facing) - (own.beyond ?? 0), from: squareFrom(own) } : null
  const throws = plays.filter((e) => e.actor === actor && e.throwAt != null && e.target && !e.receive)
    .map((e) => ({ heading: angle(e.target), start: e.throwAt, thrown: true }))
  const plan = relayPlan(actor, plays)
  const passed = plan ? null : cutPlan(play, actor, plays)
  const relay = plan ? { from: plan.stop - ARRIVE, stop: plan.stop, throwAt: plan.throwAt, sight: (t) => t < plan.throwAt ? toThrower(plan, t) : sight(t) }
    : passed?.pass != null ? { from: passed.stop - ARRIVE, stop: passed.stop, throwAt: passed.throwAt, sight, lets: true } : null
  watchBall(track, ready, sight, until, taking, contact, relay,
    { pitcher: (actor.id & 127) === 1, until: own ? until : play.duration ?? until }, throws)
}

// He dives for a ball: the dive is drawn over the pose he runs in with and the
// one he gets up into (fielder-dive.js).
function divePose(play, actor, t, contact, events, base, dives) {
  keepSight(play, actor, contact, events)
  const standing = (at) => upright(play, actor, at, contact, eventsAt(dives, at, events), base)
  const pose = standing(t)
  const dive = diveAt(dives, t)
  if (!dive) return pose
  const style = profile(actor)
  const side = pose.gloveArm ? -1 : 1
  const { event } = dive
  dive.ends ??= [leaves(dive), ...stands(dive)].map(standing)
  const draw = (own, at, grip) => drawDive(own, dive, play, at, style, side, dive.ends, grip)
  const grip = event.incoming?.lengthSq()
    ? catchGrip(event, () => draw(standing(event.at), event.at, null), style.stature)
    : null
  return draw(pose, t, grip)
}

export function playerPose(play, actor, t, contact, events, base) {
  const dives = divesFor(play, actor, events)
  return dives.length
    ? divePose(play, actor, t, contact, events, base, dives)
    : upright(play, actor, t, contact, events, base)
}

function upright(play, actor, t, contact, events, base) {
  // The first touch of a fly that popped off his glove joins his own catches
  // in the order they happen. So does a throw he reached for and did not get, and a
  // ball that his bare hand did not hold.
  const popped = [...poppedCatches(play), ...reachesFor(play), ...bareMisses(play)].filter((e) => e.actor === actor)
  if (popped.length && Array.isArray(events))
    events = [...events, ...popped].sort((a, b) => a.at - b.at)
  // The first baseman who holds the runner has his own way off the bag.
  const holding = holdsRunner(play, actor, base)
  if (holding) {
    events = inHold(holding, events)
    actor = holding.stand
  }
  // A pickoff starts with the ball already in the pitcher's hands.
  // Drive the ordinary throw from the step and recorded release.
  const event = actor.fielding && (actor.id & 127) === 1 && play.pitch?.call === 'Pickoff'
    ? pickoffEvent(play, actor)
    : eventFor(actor, events, t)
  relayPlan(actor, events)
  targetPlan(actor, events)
  cutPlan(play, actor, events)
  if (actor.fielding) keepSight(play, actor, contact, events)
  const change = (popped.length ? afterPop(event, events) : null) ?? (actor.fielding
    ? afterForce(event) ?? afterPivot(event) ?? afterTag(play, event, (at) => playPose(play, actor, at, contact, event, base), base) : null)
  const own = change?.stays ?? actor
  if (!change || t <= change.start) {
    const pose = playPose(play, own, t, contact, event, base)
    const last = actor.fielding && Array.isArray(events) && event ? events.filter((e) => e.actor === actor && e.at < event.at).at(-1) : null
    // He goes from the end of one play into the next in a moment, not in one picture.
    const begun = last?.throwAt == null ? Infinity : ends.get(last)
    const time = Math.min(INTO_NEXT_S, event?.at - begun - INTO_NEXT_S)
    if (!(t < begun + time)) return pose
    const from = playPose(play, own, t, contact, last, base)
    return handOver(from, pose, (t - begun) / time, turn(0, pose.hips - from.hips, 1))
  }
  const then = change.actor ?? actor
  const to = playPose(play, then, t, contact, change.next, base)
  if (t >= change.end) return to
  const [a, b] = [playPose(play, own, change.start, contact, event, base), playPose(play, then, change.start, contact, change.next, base)].map((e) => e.hips)
  const from = playPose(play, own, change.hold ? change.start : t, contact, event, base)
  // Both bodies turn on while he changes over, so the short way at the start can
  // grow past a half turn. Follow it from the start; do not choose again.
  const way = to.hips - from.hips + turn(0, b - a, 1) - (b - a)
  return handOver(from, to, (t - change.start) / (change.end - change.start), way, change.first)
}

// A foot braced for a throw or held on a bag stays where it is, so his
// weight has to come to it or the leg would be drawn longer than it is.
// He starts to sink into the stride before the foot lands and rises out of
// it afterwards, over SETTLE_S on each side. The need is worked out at fixed
// moments, so that a replay gives the same pose from wherever it is entered.
const SETTLE_S = 0.15
const MAX_SHIFT_M = 0.3
const SHIFT_HZ = 60
const braces = new WeakMap()
function braceShift(play, actor, t, contact, event, base, stepsAt, caught = null) {
  if (!actor.fielding || !event || event.pickoff || event.diving || event.riseAt) return null
  let kept = braces.get(event)
  if (kept?.play !== play || kept.track !== actor.track || kept.contact !== contact || kept.base !== base)
    braces.set(event, (kept = { play, track: actor.track, contact, base, at: new Map(), pinned: new Map() }))
  const needs = caught ? kept.pinned : kept.at
  // The largest need each way. Added up, they pass from one side to the other
  // without a jump.
  const [most, least] = [new V(), new V()]
  for (let k = Math.ceil((t - SETTLE_S) * SHIFT_HZ); k <= (t + SETTLE_S) * SHIFT_HZ; k++) {
    const time = k / SHIFT_HZ
    if (!needs.has(k)) {
      const steps = stepsAt(time)
      needs.set(k, poseFor(play, actor, time, contact, event, base, steps, steps?.rhythm, { probe: true, caught }))
    }
    const need = needs.get(k)
    const share = 1 - ease(Math.abs(t - time), 0, SETTLE_S)
    most.max(need.clone().multiplyScalar(share))
    least.min(need.clone().multiplyScalar(share))
  }
  return most.add(least)
}

// His pose as he takes off for a dive back, carried along with him.
function leaveFeet(pose, actor, leave, t, takeOff) {
  const off = takeOff(leave)
  const gone = poseAt(actor.track, t).position.sub(poseAt(actor.track, leave).position)
  for (const key of ['pelvis', 'neck']) pose[key].copy(off[key]).add(gone)
  for (const key of ['hips', 'chest', 'head', 'look', 'hipPitch', 'stride']) if (off[key] != null) pose[key] = off[key]
  for (const [i, arm] of off.arms.entries()) {
    for (const key of ['shoulder', 'elbow', 'hand']) arm[key].add(gone)
    Object.assign(pose.arms[i], arm)
  }
  for (const [i, leg] of off.legs.entries()) {
    for (const key of ['hip', 'knee', 'ankle', 'print']) leg[key]?.add(gone)
    pose.legs[i] = leg
  }
}

// Draw a runner down on his way into a base, over his running pose: a slide,
// or a dive back. `takeOff(at)` is the pose he left his feet in.
export function intoBase(pose, play, actor, t, takeOff) {
  const slideTagAt = ({ start }) => play.catches.flatMap((c) => c.tags ?? [])
    .find((e) => e.runner === actor.id && e.at >= start)?.at
  const drawSlide = (slide) => {
    if (!slide.headFirst) return feetFirst(pose, actor, slide, t, profile(actor))
    // He dives out of a full stride, like a runner going back to his base.
    const flat = slide.at ?? slide.end
    if (t > slide.start && t < flat) leaveFeet(pose, actor, slide.start, t, takeOff)
    headFirst(pose, actor, { ...slide, at: flat }, t, profile(actor))
  }
  if (play.pivotSlide?.runner === actor.id) feetFirst(pose, actor, play.pivotSlide, t, profile(actor))
  // A slide into second or third on a ball in play. A runner forced out on
  // the pivot is drawn by that slide alone.
  if (play.pivotSlide?.runner !== actor.id) {
    for (const slide of play.slides ?? []) {
      const drawn = slide.runner === actor.id && slideIn(actor, slide)
      if (drawn) drawSlide(drawn)
    }
  }
  // A steal has no recorded slide style. Its slide is read from the track.
  const steal = stealSlide(play, actor)
  if (steal) drawSlide({ ...steal, tag: slideTagAt(steal) })
  for (const dive of divesBack(play)) {
    if (dive.runner !== actor.id) continue
    // The recording stops his body as his hand gets to the bag. He leaves his
    // feet from a full stride, not from the braking step before a stop.
    if (dive !== play.dive && t > dive.leave && t < dive.end) leaveFeet(pose, actor, dive.leave, t, takeOff)
    diveBack(pose, dive, tagOn(play, dive)?.at, t, profile(actor), poseAt(actor.track, dive.up).position)
  }
}

const tagOn = (play, dive) => play.catches.flatMap((c) => c.tags ?? [])
  .find((e) => e.runner === dive.runner && e.at >= dive.leave && e.at <= dive.up)

// The hitter is drawn as a right-handed one, and turned over from side to side
// if he bats left (swing.js). Turn the play over for him too.
const over = ([x, ...rest]) => [-x, ...rest]
const turnedOver = new WeakMap()
export function hitterIntoBase(pose, play, actor, t, takeOff) {
  if (!goesDown(play, actor)) return pose
  if (pose.mirror < 0) {
    if (!turnedOver.has(actor)) turnedOver.set(actor, {
      actor: { ...actor, track: actor.track.map(([at, spot, yaw]) => [at, over(spot), yaw]) },
      play: {
        ...play,
        slides: play.slides?.map((e) => ({ ...e, away: -(e.away ?? 0), ...(e.spot && { spot: over(e.spot) }) })),
        divesBack: play.divesBack?.map((e) => ({ ...e, from: over(e.from), to: over(e.to) })),
      },
    })
    ;({ actor, play } = turnedOver.get(actor))
  }
  intoBase(pose, play, actor, t, takeOff)
  return pose
}

// His body on one defensive play, or on none.
function playPose(play, actor, t, contact, event, base) {
  const stepsAt = (time) => pickupSteps(
    event,
    time,
    (at, rhythm) => poseFor(play, actor, at, contact, event, base, null, rhythm),
    receivingStance(relayEvent(event)),
    base,
  )
  const steps = stepsAt(t)
  // Stepping through a throw he keeps his shoes where they stood at the
  // catch, so where he stood then counts in how far he has to sink.
  const caught = event && receivingStance(relayEvent(event))?.stepThrough
    ? braceShift(play, actor, event.at, contact, event, base, stepsAt)
    : null
  const shiftAt = (time) => braceShift(play, actor, time, contact, event, base, stepsAt, caught)
  const caughtAt = event && shiftAt(event.at)
  const atRelease = () => {
    const feet = stepsAt(event.throwAt)
    return poseFor(play, actor, event.throwAt, contact, event, base, feet, feet?.rhythm, { now: shiftAt(event.throwAt), caught: caughtAt, body: true })
  }
  let pose = poseFor(play, actor, t, contact, event, base, steps, steps?.rhythm, { now: shiftAt(t), caught: caughtAt, atRelease })
  intoBase(pose, play, actor, t, (leave) => poseFor(play, actor, leave, contact, null, base))
  const covering = stealCover(play, actor, event, base)
  if (covering) straddle(pose, covering, t, profile(actor))
  const kneels = !covering && event?.actor === actor && kneelPlan(play, event, base)
  const kneeling = kneels ? kneelShare(kneels, t) : 0
  if (kneeling) {
    const knee = kneelToTag(pose, kneels, t, profile(actor))
    if (kneeling < 1) {
      // He goes down from the catch itself. He does not first come up with the ball.
      if (kneels.start > event.at) {
        const feet = stepsAt(kneels.start)
        pose = poseFor(play, actor, kneels.start, contact, event, base, feet, feet?.rhythm, { now: shiftAt(kneels.start), caught: caughtAt })
      }
      pose = handOver(pose, knee, kneeling, turn(0, knee.hips - pose.hips, 1), kneels.far ? 1 - knee.gloveArm : knee.gloveArm)
    } else pose = knee
  }
  const atCatch = () => {
    const feet = stepsAt(event.at)
    return poseFor(play, actor, event.at, contact, event, base, feet, feet?.rhythm, { now: caughtAt, caught: caughtAt })
  }
  if (actor.hold) pose = holdRunner(pose, actor.hold, t, profile(actor), handOver, atCatch)
  if (pose.glove.weight && event?.incoming?.lengthSq() && !event.reachOnly) {
    const { glove } = pose
    const grip = catchGrip(
      event,
      () => {
        const caught = stepsAt(event.at)
        return poseFor(play, actor, event.at, contact, event, base, caught, caught?.rhythm, { now: shiftAt(event.at) })
      },
      profile(actor).stature,
    )
    glove.roll = lerp(glove.roll, grip.roll, glove.weight)
    glove.hinge = lerp(glove.hinge, grip.hinge, glove.weight)
    glove.turn = grip.turn * glove.weight
    glove.deviation = grip.deviation * glove.weight
  }
  if (event?.actor === actor && bareHanded(event)) pickBare(pose, event, t)
  if (event?.actor === actor) openKnee(pose, event, t)
  if (play.firstBaseCall) drawWaveOff(pose, play, actor, event, t, profile(actor))
  if (t < 0 && actor.fielding && (actor.id & 127) === 1) {
    // He nods at the catcher's sign, or shakes his head at it.
    const { down, side } = answerAt(play, t)
    pose.look -= down
    pose.head += side
  }
  if (actor.fielding && (actor.id & 127) === 2) {
    const settle = catcherFeet(play, actor, t)
    receivePitch(pose, play, actor, event, t, contact, profile(actor), settle)
    chaseLow(pose, play, actor, t)
  }
  return pose
}

function catcherFeet(play, actor, t) {
  const seed = (actor.playerId ?? actor.id) + 7.31 * (play.index ?? 0)
  return [-1, 1].map((side) => catcherSettle(seed, side, t, playStart(play)))
}

// Some plays cut to the next pitch at a steady jog. Give gait's
// velocity samples and the next airborne foot a landing beyond the cut.
// Only the stride planner sees this extra second, never the replay.
const continuations = new WeakMap()
function throughCut(actor) {
  const { track } = actor
  if (!continuations.has(actor)) {
    const [end, xyz, yaw] = track.at(-1)
    const last = new V(...xyz)
    const velocity = last.clone().sub(poseAt(track, end - 0.16).position).multiplyScalar(1 / 0.16)
    const next = [end + 1, last.add(velocity).toArray(), yaw]
    continuations.set(actor, velocity.length() > 0.4 ? { ...actor, track: [...track, next] } : actor)
  }
  return continuations.get(actor)
}

// The longest his back is drawn, from hips to neck, by stature.
const LONGEST_BACK = 0.595

// A back bends, so belt to neck can be a little shorter than when he stands,
// but it hardly stretches. Shares of stature: 0.51 is standing. First his hips
// follow his neck. Once they are set over his feet, his neck comes to them.
function hipsFollow(pelvis, neck, stature) {
  const spine = neck.clone().sub(pelvis)
  pelvis.copy(neck).sub(spine.setLength(clamp(spine.length(), 0.463 * stature, 0.59 * stature)))
}
function neckFollows(pelvis, neck, stature, long) {
  const spine = neck.clone().sub(pelvis)
  neck.copy(pelvis).add(spine.setLength(clamp(spine.length(), 0.474 * stature, long * stature)))
}

// A fielder's first step lands this long after contact at the soonest, so that
// his shoe does not leave the ground before the ball is hit (#164).
const FIRST_STEP_S = 0.2

// In a deep crouch the bare arm goes round the front of the knee on its own
// side: inside it when he takes the ball with both hands, outside it when that
// arm is out for balance. `loose` is how free the hand is to go along.
const LEG_ROOM = 0.15
function roundLeg(arm, { hip, knee, ankle }, hips, side, length, share, loose) {
  const { shoulder, hand } = arm
  const out = across(hips).multiplyScalar(side)
  const wide = ease(hand.clone().sub(knee).dot(out), -0.08, 0.12)
  const way = forward(hips).multiplyScalar(0.8).addScaledVector(out, lerp(-0.6, 0.8, wide)).normalize()
  const short = (at) => {
    let most = 0
    for (const [a, b] of [[hip, knee], [knee, ankle]]) {
      const bone = b.clone().sub(a)
      const off = at.clone().sub(a)
      off.addScaledVector(bone, -clamp(off.dot(bone) / bone.lengthSq(), 0, 1))
      const along = off.dot(way)
      const aside = off.addScaledVector(way, -along).length()
      const need = LEG_ROOM - along
      // From well behind the leg he does not go through it to the front.
      most = Math.max(most, 0.5 * (need + Math.hypot(need, 0.03)) * (1 - ease(aside, 0.6 * LEG_ROOM, 1.5 * LEG_ROOM)) * (1 - ease(-along, 0.12, 0.3)))
    }
    return most
  }
  const fore = short(arm.elbow.clone().lerp(hand, 0.55))
  const span = hand.distanceTo(shoulder)
  hand.addScaledVector(way, share * loose * Math.max(short(hand), 0.5 * fore))
  hand.sub(shoulder).clampLength(0, Math.max(1.98 * length, span)).add(shoulder)
  const push = Math.max(short(arm.elbow), 1.3 * fore, 1.3 * short(shoulder.clone().lerp(arm.elbow, 0.65)))
  const pole = arm.elbow.clone().addScaledVector(way, share * push).sub(shoulder.clone().lerp(hand, 0.5))
  arm.elbow = joint(shoulder, hand, pole, length)
}

// How his body is at the release. The arm that throws is planned back from it.
const releases = new WeakMap()
function released(actor, event, base, body) {
  const made = releases.get(event)
  if (made && made.base === base && made.track === actor.track) return made.pose
  const pose = body()
  releases.set(event, { base, track: actor.track, pose })
  return pose
}

// How far a loose shoulder hangs below one held ready, in metres.
export const LOOSE_SHOULDER = 0.05

// When his arms come down after he has stepped on the base with the ball, s [E].
const WALKS_ON = [0.8, 1.7]
// How far a man on the run looks down at the base he will step on, rad.
const LOOKS_AT_BAG = -0.5
// How far a man who walks back to his base looks down at the ground, rad.
const LOOKS_DOWN = 0.3
// How far the head goes down to look at something `down` radians below level.
const LOWEST_FACE = 0.28
const headDip = (up, lowest = LOWEST_FACE) => (up < 0 ? lowest * Math.tanh(up / lowest) : up)
// Stretched out to a backhand he looks down along his arm, by eye.
const BACKHAND_FACE = 0.75

// Nothing for this man to do after the pitch.
const noneHit = ({ pitch }) => pitch.contact == null || pitch.call === 'Foul' || pitch.call === 'FoulTip'
const staysPut = ([[, [x, y]], ...later]) => later.every(([, p]) => Math.hypot(p[0] - x, p[1] - y) < 0.05)

function poseFor(play, actor, t, contact, event, base, steps, rhythm = steps?.rhythm, weightShift = null) {
  const role = actor.fielding ? actor.id & 127 : 0
  const stanceEvent = relayEvent(event)
  const split = receivingStance(stanceEvent)
  const cover =
    split ??
    stealCover(play, actor, event, base) ??
    (!event && base && !actor.beside && role >= 2 && role <= 6 ? coveringStance(play, actor.track, base) : null)
  const brace = cover && !split ? cover.brace(t) : 0
  const style = profile(actor)
  // Step open with the foot on the side of the play, then drive
  // off the other. Keep the ready stance fixed until that first step.
  const route = actor.fielding ? course(actor.track, 0) : null
  const origin = actor.fielding ? new V(...actor.track[0][1]) : null
  const start = origin && angle(origin.clone().negate())
  const opening = route ? (route.watched ? route.first : turn(start, route.first, 1)) - start : 0
  const throwingSide =
    actor.throwingSide ??
    (role === 1 ? Math.sign(-play.ball[0][1][0]) || 1 : (event?.throwingSide ?? 1))
  // An immediate break off the mound begins on the glove side,
  // even on a turn toward the throwing arm. Shorten the recovery
  // when the ball comes straight back at the pitcher.
  const offMound = role === 1 && route?.start < 0.962
  const hurry = role === 1 && event ? 1 - ease(event.at, 1.04, 1.37) : 0
  const recovery = offMound ? lerp(0.809, 0.846, ease(route.start, 0.715, 0.79)) : 0.846
  const resetAt = lerp(recovery, 0.726, hurry)
  // A pitcher who breaks later waits until his recovery foot is down: the
  // other shoe lifts 0.21 s before the first step, and the recovery takes 0.175 s.
  const soonest = role === 1 ? resetAt + 0.385
    : role > 2 && route?.start >= contact ? contact + FIRST_STEP_S : -Infinity
  const first = offMound ? resetAt : route ? Math.max(soonest, route.start + 0.088) : -0.79 - (actor.id % 7) * 0.037
  const rightFirst = offMound ? throwingSide < 0 : opening > 0
  const returning = rhythm?.returning ?? 0
  const runner = returning && (steps === null || t <= actor.track.at(-1)[0]) ? throughCut(actor)
    : role === 1 ? fromLanding(actor) : actor
  // It also turns him to the next base, so it comes before his steps.
  const tagging = actor.fielding ? null : tagUp(play, actor, contact, base)
  const down = !actor.fielding && goesDown(play, actor)
  const run = actor.fielding
    ? gait(runner, t, first, { cover, stature: style.stature, opening, rightFirst })
    : gait(actor, t, actor.track[0][0] - 0.37, {
        base,
        pitch: play.pitch,
        duration: play.duration,
        leadUntil: contact,
        playIndex: play.index,
        stature: style.stature,
        down,
      })
  if (tagging) getSet(run, tagging, t, style.stature, (at) => gait(actor, at, actor.track[0][0] - 0.37, {
    base, pitch: play.pitch, duration: play.duration, leadUntil: contact, playIndex: play.index, stature: style.stature, down,
  }))
  // Once a catch sets the footfalls, use their clock for the hips,
  // counter-rotation and arms as well. The wrist trails the elbow.
  if (rhythm) matchFieldSteps(run, rhythm)
  const { root, speed, shuffle } = run
  const pace = clamp(speed / 5.8, 0, 1)
  // A routine pitch ends in the crouch. Only rise to field a live ball.
  const catcher = catcherDown(play, actor, event, t, contact)
  // A deeper squat goes with a wider base and a lower throwing slot.
  // Keep the style tied to the player even when he changes teams.
  const squat = role === 2 ? ((actor.playerId ?? 4 * style.team) % 5 - 2) / 2 : 0
  const rock = catcher && (1 - ease(t, -0.85, -0.12)) *
    Math.sin((3.6 + 0.4 * squat) * t + squat + (play.index ?? 0) * 1.7)
  const flip = flips(event)
  const { dt, release, slide, field, low, high, reach, exchange, throwMove, follow, hold: secured, deep } = phases(
    event,
    t,
    flip,
  )
  const scoop = grounderMotion(event, dt, release)
  // A running leap, unlike a jump off the bag, can draw the lead
  // knee up and leave the other cleat trailing under the hips.
  const jump = leapOf(event)
  const leap = high * jump
  // The replay stores a held ball at belt height on the route. After
  // the gather, fieldingAt carries it in the closed glove instead.
  // Past the base with the ball he is done: his arms come down as he walks on.
  const past = actor.runOut != null && event?.touches.length ? event.touches.at(-1).at : null
  const walksOn = past == null || event.throwAt != null ? 0 : ease(t, past + WALKS_ON[0], past + WALKS_ON[1])
  const hold = secured * (1 - returning) * (1 - walksOn)
  const jog = ease(speed, 1.55, 2.65)
  // Present the web before a chest-high throw or fly arrives. The
  // empty hand comes up later. Leave dives, stretches, grounders,
  // tags and the catcher at the plate on their own contact solves.
  const receive = role > 2 && event && !event.bag && !event.receive &&
    !event.diving && !event.riseAt && !event.reachOnly && !event.tags?.length
    ? ease(event.height, 0.68, 1.24) : 0
  // Under a fly his glove hangs until the ball is nearly down, then goes up in one move.
  const lifts = aloft(event)
  const present = receive * ease(dt, lerp(-0.71, -0.5, lifts), lerp(-0.27, -0.2, lifts)) * (1 - ease(dt, -0.028, 0.023))
  const cushion = receive * ease(dt, 0, 0.103) * (1 - ease(dt, 0.103, 0.257)) * (1 - throwMove)
  // Until the ball is hit he waits, bends and hops into his stance.
  // Before the pitcher commits, the other fielders cannot tell a
  // throw-over from a pitch. Keep their usual waiting stance for both.
  const pitched = role > 2 && !actor.hold && play.pitch && (play.pitch.call !== 'Pickoff' || t < contact)
  const prep = !pitched ? null
    : t < contact ? prepStep(actor.playerId ?? actor.id, role, throwingSide, t, contact,
      poseAt(actor.track, contact).position.distanceTo(origin) < 0.05)
    : !event && noneHit(play) && staysPut(actor.track) ? stepBack(actor.playerId ?? actor.id, role, throwingSide, t, contact)
    : null
  let ready = lerp(
    actor.fielding && role > 2
      ? (prep ? prep.ready : 0.23 + 0.77 * ease(t, -0.5, contact - 0.07)) *
          (1 - ease(t, contact + 0.07, contact + 0.43))
      : shuffle,
    0.61,
    brace,
  )
  const ball = t <= 0 ? new V(...play.ball[0][1]) : ballAt(play.ball, t)
  // The man who keeps it can slow down past the end of the recording
  // (ease-down.js). The ball goes with him. Left where the recording stopped,
  // it would draw both his arms out behind him.
  const lastBall = play.ball.at(-1)[0]
  if (event && !event.reachOnly && !event.reached && event.throwAt == null && t > Math.max(lastBall, event.at))
    ball.add(root).sub(poseAt(actor.track, Math.max(lastBall, event.at)).position)
  // Beside a base, or out of a runner's lane, he is not where the recording has him
  // (bag-room.js, tag-room.js). The ball he holds is with him, but he takes it and
  // lets it go where it was recorded.
  if (actor.own && event && !event.reachOnly && !event.reached && t > event.at && !(t > event.throwAt)) {
    const held = Math.min(t, Math.max(lastBall, event.at))
    const share = ease(t, event.at, event.at + 0.25) *
      (event.throwAt == null ? 1 : 1 - ease(t, event.throwAt - 0.25, event.throwAt))
    ball.addScaledVector(poseAt(actor.track, held).position.sub(poseAt(actor.own, held).position), share)
  }
  const pitchTarget = catcher ? ballAt(play.ball, contact) : null
  const towards = ball.clone().sub(root)
  const incoming = stanceEvent?.facing ? angle(stanceEvent.facing) : angle(towards)
  const outgoing = event?.target ? angle(event.target) : incoming
  const turnAt = event ? squareFrom(event) : 0
  // Not before the ball is hit. A throw over to hold a runner has no hit: its catch stands
  // in for one, and he faces the throw before he takes it.
  const hit = event && play.pitch?.contact == null ? Math.min(contact, event.at - 0.5) : contact
  const squareAt = (at) => !event || event.receive || event.pickoff ? 0 : ease(at, turnAt, turnAt + 0.77) * ease(at, hit, hit + 0.25)
  const square = squareAt(t)
  const faceBall = square * (1 - ease(dt, 0.15, 0.61))
  const faceThrow = ease(release, -0.5, -0.1) * (1 - ease(release, 0.25, 0.71))
  // How much of the set position is left once he steps to throw to a base.
  const setHold = event?.pickoff ? 1 - ease(t, 0, event.throwAt - 0.13) : 0
  const inSet = setHold ? setBody(play, actor, t, style) : null
  // How far the hips and the chest turn from side-on through a throw.
  const lag = phaseLag()
  const throws = event?.throwAt != null && !flip && !event.pickoff
  // An outfielder with time makes the long way round with his arm.
  const long = throws && role >= 7 ? ease(event.throwAt - event.at, 0.62, 0.9) : 0
  const hipCoil = 0.817 - 1.231 * ease(release, -0.214, 0.012)
  const coilAt = (delay) => 1.054 - 1.807 * ease(release - delay, -0.214, 0.005)
  const sideways = event?.target && !event.pickoff && !flip ? SIDE_ON * throwingSide : 0
  const aimed = sideways && actor.fielding ? facings(actor, event, headingAlong(actor, contact, cover), incoming, outgoing, sideways).aim : null
  const heading = event?.pickoff
    ? // Whole body together: his arms work from the chest he has turned so
      // far, not from the way he will face at the throw.
      lerp(
        pickoffHeading(event.pickoff.aim, event.throwAt, t),
        (inSet?.chest ?? 0) - throwingSide * throwMove * coilAt(1.38 * lag),
        setHold,
      )
    : actor.fielding
    ? headingFor(actor, root, t, event, incoming, outgoing, cover, square, contact, sideways)
    : // Waiting between the bags, he turns his chest part of the way to the
      // ball: most for a ball level with his shoulder, and not at all for
      // one straight behind him, where a turn either way is as far.
      run.face + WATCH_TURN * Math.sin(angle(towards) - run.face) * (run.watch ?? 0)
  const facing = (base, x, y, z) => point(base, heading, x, y, z)
  // Out for an outfielder's throw he shows both hands (relay-ready.js).
  const signal = plannedRelay(event)
  const cut = signal ? null : plannedCut(actor)
  const signs = signal ? relayHands(signal, t) : cut ? cutHands(cut, t) : null
  if (signs) ready = Math.max(ready, 0.3 * signs.weight * signs.drop)
  // He shows the thrower his glove (throw-target.js).
  const shown = plannedTarget(event)
  const target = shown ? targetAt(shown, t) : 0
  if (target) ready = Math.max(ready, 0.55 * target * (1 - field))
  // Carry the belt and shoulders with each step back from the lead.
  const stepTurn = 0.55 * run.walk + 0.45 * (run.lead?.back ?? 0)
  // Taking a feed at a base to throw it on, he holds his shoulders still.
  const steady = event?.bag && event.throwAt != null ? field : 0
  const rotation = lerp(pace, run.pace, stepTurn) * (1 - throwMove) * (1 - setHold) * (1 - steady)
  // On a long stretch, stride and lean from the bag with the back foot planted.
  const stretch = reach * ease(event?.stretchDistance ?? 0, 1.1, 2.1)
  const longStretch = reach * ease(event?.stretchDistance ?? 0, 1.2, 1.5)
  // A force needs a planted foot even when the catch needs no stretch.
  // Time a carry's final step separately from the original pickup.
  const touch = event?.touches?.findLast((c) => t >= c.at - 0.2)
  const bag = touch?.bag ?? event?.bag
  let plant = bag && !event.reachOnly ? field : 0
  if (plant && !split) plant *= 1 - ease(Math.abs(dt), 0.022, 0.176)
  const carry = touch && touch.at - event.at > 0.108
  const stop = carry && !event.throwAt && event.touches.at(-1) === touch && actor.runOut == null
  if (touch)
    plant =
      ease(t - touch.at, -0.176, -0.008) *
      (1 - ease(t - touch.at, stop ? 0.158 : 0.02, stop ? 0.342 : 0.192))
  const set = Math.max(reach, catcher, slide, event?.bag ? plant : 0)
  // Straighten out of the ready crouch even at a stroll.
  const motion = lerp(run.pace, ease(speed, 0.15, 1.06), returning)
  const moving = (1 - set) * (1 - field) * (1 - throwMove) * motion * (1 - shuffle)
  // Shorten the arm swing and settle the belt as the fielder squares
  // to the ball, before the glove has to reach across the knees.
  if (actor.fielding) {
    const settle = moving * (1 - ready) * (1 - ease(faceBall, 0, 0.5))
    run.stride *= settle
    run.hipPitch *= settle
  } else {
    run.hipPitch *= moving
  }
  // A walker vaults over the standing leg. A jogger compresses at
  // mid-stance and rises into flight. The shoulders follow the same
  // support foot in either gait.
  if (returning) {
    const loaded = Math.cos(2 * rhythm.phase)
    const rise = lerp(0.041 + 0.019 * loaded, 0.007 - 0.027 * loaded, jog)
    run.bob = lerp(run.bob, rise, returning)
    run.balance *= 1 - 0.55 * returning
  }
  const balance = run.balance * (actor.fielding ? moving : 1)
  const accelSink = 0.045 * Math.max(0, run.drive) * moving
  // A runner who has just stopped is still down on bent knees.
  const bob = (run.bob - 0.04 * Math.abs(run.drive)) * moving - accelSink -
    (actor.fielding ? 0 : run.sit * (1 - moving))
  // Take the ball with the knees bent and the hips back. For one between
  // the belt and the chest get lower still, to keep the fingers up.
  const form = event?.form
  // Up out of his crouch to throw, a catcher does not go down again for the ball he has.
  const crouched = role === 2 && event?.at < contact + 0.3
  const under = form && !split && !catcher && !crouched && form.kind !== 'dive' && form.kind !== 'shoulder' && !event.tags?.length
    ? (1 - low) * (1 - high) * ease(dt, -0.72, -0.12) * (1 - ease(dt, 0.16, 0.5)) * (1 - throwMove)
    : 0
  const stoop = under && form.fingers > 0 ? 1 - ease(form.height, 1.05, 1.4) : 0
  // Under a fly for the glove alone he stands nearly straight.
  const fly = flyHands(event)
  // On his way over a base to throw it on he keeps his hips up, and only his hands go down.
  const upright = event?.bag && event.throwAt != null ? 0.3 : 1
  // A toss that he takes on his way over a base he takes without a crouch, holds in both
  // hands at his chest until he is over the base, and stays bent over it for longer.
  const tossed = event && tossOnTheWay(event) ? 1 : 0
  const athletic = (1 - 0.7 * tossed) * upright * under * ((fly ? 0.02 : 0.075) + (fly ? 0.07 : 0.13) * stoop) * style.stature
  const bend = split?.pivot
    ? (split.straddle ? 0.17 : 0.088) * ease(dt, -0.46, -0.094) * (1 - ease(release, -0.219, 0.053))
    : 0
  // With time to set his feet he turns side-on to the target. The hips open
  // as the front foot comes down and the chest holds back until they have
  // started. He is side-on before his hands reach the top of the backswing.
  // His weight goes back first, so that the stride travels forward.
  // With his back to the target he has more than half a turn to make, so he
  // starts it sooner.
  const { sideOn, effort, planted: setFeet, strides, carry: throughIt, turnFrom, turnTo } = throwForm(play, event)
  const round = sideOn ? Math.abs(turn(0, outgoing - incoming, 1) + throwingSide * 1.73) : 0
  const turnStart = Math.min(turnFrom, -0.5 - 0.15 * ease(round, 3.2, 4.6))
  const turnDone = turnTo + 0.06 * ease(round, 2.6, 3.6)
  // Even a soft throw then takes the whole turn. Half of it would leave him
  // square to the target, with no shoulder to throw from.
  const whole = sideOn && turnFrom < -0.5 ? ease(round, 2.3, 2.9) : 0
  const runs = onTheRun(event)
  const leaps = jumps(event)
  // On his feet with a little time he swings a long arm (flip-throw.js). A quick feed comes straight from the glove.
  const swung = flip && role !== 2 && fieldsFreely(event) && event.throwAt - event.at >= 0.4 ? 1 : 0
  const soft = softly(event)
  const winds = swung ? ease(release, -0.45, -0.25) * ease(dt, 0.02, 0.2) * (1 - ease(release, 0.4, 0.8)) : runs * ease(release, runs ? -clamp(event.throwAt - event.at - 0.03, 0.5, 0.62) : -0.5, -0.24) * ease(dt, 0.02, 0.2) * (1 - ease(release, 0.21, 0.52)) + (1 - runs) * lerp(sideOn, 1, whole) * ease(release, turnStart, turnDone) * ease(dt, 0.02, 0.26) *
    (1 - ease(release, 0.21, 0.52))
  const windUp = lerp(winds, ease(release, -0.75, -0.42) * ease(dt, 0.02, 0.3) * (1 - ease(release, 0.4, 0.8)), soft)
  const loadBack = Math.max(throwMove, sideOn * ease(release, -0.62, -0.33) * ease(dt, 0.04, 0.3) *
    (1 - ease(release, 0.21, 0.52)))
  const releasePoint = loadBack || Math.abs(release) < (soft ? 0.8 : 0.6) ? ballAt(play.ball, event.throwAt) : null
  // Stay down for an underhand feed, and stay down after it. The belt and
  // shoulders turn much less than on the longer overhand return.
  const toss = flip ? throwMove : 0
  // A runner in his lead sits into a half-squat, by how much is his base's.
  const leadSquat = !actor.fielding && run.lead ? run.lead.sink * style.stature : 0.135
  const watch = actor.fielding ? 0 : (run.watch ?? 0)
  const crouch = (0.444 + 0.021 * squat) * catcher - 0.012 * rock ** 2
  const sink =
    0.15 * toss + leadSquat * Math.max(ready, run.low ?? 0) + (WATCH_SINK * watch + TAG_UP.sink * (run.set ?? 0)) * style.stature + crouch + 0.39 * low + bend + athletic
  const outfield = role >= 7
  const load = throwMove * (1 - ease(release, -0.178, 0.021))
  const stepThrough = throwMove * follow
  const rest = restMotion(actor.playerId ?? actor.id, t)
  // Finish the idle shift before the pitch reaches the plate. A
  // stationary root during a pickup still needs its exact plant.
  const waiting = actor.fielding && role > 2
    ? Math.max(1 - ease(t, contact - 0.54, contact - 0.04), prep?.waits ?? 0) * run.weights.idle *
      (1 - set) * (1 - field) * (1 - throwMove) * (1 - brace)
    : 0
  const sway = rest.shift * waiting * (1 - 0.75 * ready)
  // Set the eyes first, let the glove drop with its shoulder, then
  // bring the bare hand forward. Fade before any live contact.
  const loose = waiting * (1 - ready)
  const settleGlove = loose * (0.79 + 0.21 * rest.shift)
  // The shoulders of a man who walks, or stands with nothing to do, drop.
  // Those of one who has just run hard take a moment.
  const before = poseAt(actor.track, t - 0.36).position.distanceTo(poseAt(actor.track, t - 0.2).position) / 0.16
  const loosely = Math.max(run.weights.walk * (1 - shuffle), 0.6 * loose) *
    (1 - ready) * (1 - set) * (1 - field) * (1 - throwMove) * (1 - ease(before, 2.2, 4.5))
  // His hips are out between his feet before he reaches.
  const out = Math.max(stretch, split?.early && dt < 0
    ? ease(event.stretchDistance, 1.1, 2.1) * split.early * ease(dt, -0.5, -0.13) : 0)
  const pelvis = facing(
    root,
    0.038 * rock + 0.039 * sway + 0.064 * returning * balance,
    -0.13 * catcher -
      0.1 * low -
      0.045 * under +
      0.14 * reach +
      0.55 * out -
      0.086 * load +
      0.082 * stepThrough -
      SETTLE_BACK * run.settle * style.stature,
    lerp(
      0.92 * style.stature +
        (actor.fielding ? 0.025 * loosely * style.stature : 0.044 * run.stand) -
        sink -
        0.098 * reach -
        0.137 * out +
        0.047 * high +
        bob -
        0.069 * load -
        0.03 * stepThrough,
      0.29,
      slide,
    ),
  )
  // Into a turn the hips go over with the rest of him.
  const turned = turnLean(run, style.stature)
  const leaning = actor.fielding ? moving * (1 - ready) : moving
  pelvis.addScaledVector(across(heading), turned.inside * leaning)
  pelvis.z -= turned.drop * leaning
  // Preserve the delivery and release envelopes as the arms take over.
  const breath = lerp(0.008 * Math.sin(t * 3 + actor.id), 0.007 * rest.breath, waiting) *
    (1 - pace) * (1 - field)
  const runTorso = runningTorso(heading, run, style.stature)
  // A receiving catcher brings his chest out over his knees, about
  // 21 degrees from upright instead of 10, with his weight on the
  // balls of his feet. Turn the spine rather than lengthen it.
  const chestOver = { forward: 0.1 * catcher, drop: 0.027 * catcher }
  const fieldTorso = facing(
    new V(),
    run.bank * moving + 0.044 * balance - 0.016 * sway,
    chestOver.forward +
      0.095 +
      0.104 * run.drive * moving +
      0.085 * pace +
      0.085 * ready +
      0.28 * low +
      under * ((fly ? 0.03 : 0.075) + 0.05 * stoop) +
      0.11 * reach +
      0.19 * stretch +
      (outfield ? 0.229 : 0.172) * stepThrough,
    0.515 * style.stature +
      breath -
      chestOver.drop -
      0.2 * low -
      0.086 * slide -
      0.045 * ready -
      0.065 * reach -
      0.079 * stepThrough,
  )
  const neck = !actor.fielding
    ? pelvis.clone().add(runTorso)
    : pelvis.clone().add(fieldTorso.lerp(runTorso, moving * (1 - ready)))
  if (!actor.fielding) neck.z += breath
  // Turning a double play he bends at the hips over the ball until he throws.
  const turnTwo = event?.bag && event.throwAt != null && !event.receive && !event.tags?.length && role > 2
    ? Math.max(split?.straddle ? 0.9 * ease(dt, -0.42, -0.1) : 0,
      lerp(ease(dt, -0.42, -0.02), ease(dt, 0.04, 0.2), ease(event.height, 1.1, 1.35))) *
      (1 - ease(release, -0.4, -0.13)) * (1 - reach) * (1 - high) : 0
  // A feed at his shoulders he takes first, or his face would be in his arm.
  if (turnTwo) {
    const spine = neck.clone().sub(pelvis)
    const length = spine.length()
    neck.copy(pelvis).add(spine.addScaledVector(forward(heading), 0.42 * length * turnTwo).setLength(length))
    pelvis.addScaledVector(forward(heading), -0.05 * turnTwo)
    neck.addScaledVector(forward(heading), -0.05 * turnTwo)
  }
  const freeStride = (1 - set) * (1 - field) * (1 - throwMove) * (1 - shuffle)
  loadStride(run, pelvis, neck, heading, freeStride)
  // Let the glove-side hip and shoulder lead a long stretch. Staying
  // square here would pull the back shoe off the bag or lengthen the
  // spine to reach a wide throw.
  // Unwind the stretch as the back foot leaves first. A catch that
  // ends the recording otherwise holds the reaching twist forever.
  const up = split?.stepThrough ? comesUp(event) : null
  const recover = up ? ease(dt, ...up.times) : 0
  const sitsUp = up ? up.long * ease(dt, 0, 0.46) : 0
  // The eyes pick up the mound while the back foot is still airborne.
  // Follow with the sternum, then settle the hips between the prints.
  const reset = split?.stepThrough ? clamp(turn(incoming, split.mound, 1) - incoming, -1.1, 1.1) : 0
  // After a long one his chest stays turned with his hips until the back foot comes in.
  const turnedOut = up && dt > 0 ? lerp(stretch, ease(event.stretchDistance, 1.1, 2.1), up.long) : stretch
  const extend = event?.bag ? throwingSide * turnedOut * (1 - recover) : 0
  // His hips stay open to the bag for as long as his back foot is on it.
  const open = split?.stepThrough && dt > 0
    ? throwingSide * ease(event.stretchDistance, 1.1, 2.1) * (1 - recover)
    : extend
  const finish = throwMove * (1 - toss) * followThrough(release)
  const twist = (from, keys, delay, easyKeys) =>
    windUp
      ? lerp(from, (aimed ?? turn(heading, outgoing, 1)) + throwingSide * lerp(curve((release - delay) / (runs || swung ? 1 : lerp(1.3, 1, effort)), keys)[0] * (swung ? flipSize(event) : 1), curve(release - delay, easyKeys)[0], soft) * Math.PI / 180, windUp)
      : from
  const inside = role <= 6 && role !== 2
  // For a low arm he does not turn his back to the target: his chest goes down over the ball
  // instead. Nor does he turn as far for a high one.
  // His hips open a little sooner, over the long step.
  const squarer = event?.releaseHeight && inside && !runs
    ? Math.max(sideArm(slotOf(event.releaseHeight, style.stature)), 0.7 * highArm(event.releaseHeight, style.stature)) : 0
  // The harder he throws, the farther his hips and his chest go on past the target.
  const goesOn = (keys, most) => keys.map(([s, a]) => [s, s > 0 ? a * lerp(0.8, most, effort) : a])
  const closed = (keys, first = 0) => squarer ? keys.map(([s, a]) => [s, a - squarer * (0.75 * Math.max(0, a - 88) + first * ease(s, -0.4, -0.24) * (1 - ease(s, -0.18, -0.07)))]) : keys
  const hipTurn = twist(
    heading + 0.039 * sway +
    0.937 * open +
    run.body.hips * rotation +
    throwingSide * (throwMove - 0.68 * toss) * hipCoil +
    (inSet ? setHold * (inSet.hips - inSet.chest) : 0),
    swung ? FLIP_HIPS : leaps ? JUMP_HIPS : runs > 0.5 ? RUN_HIPS : inside ? goesOn(closed(infieldHips, 14), 1.4) : throwHips, 0, EASY_HIPS,
  )
  const hips = recover ? turn(hipTurn, split.stepHeading, recover) : hipTurn
  // Sample the same driving turn later at each link. Leave the recorded
  // wrist path on its own clock so the ball still meets the fingertips.
  const back = event ? lookBack(event) : null
  const watching = back ? ease(dt, -0.62, -0.16) * (1 - ease(dt, 0.03, 0.42)) * (1 - throwMove) : 0
  const eyes = eyesAt(play, actor, t, contact, base,
    actor.fielding ? (at) => headingFor(actor, root, at, null, null, null, cover, 0, contact)
      : tagging && tagFacing(tagging, (at) => course(withoutReturn(tagging.track, base), at, 0.486).heading), cover)
  const live = eyes ? ease(t, contact, contact + 0.3) * (1 - shuffle) : 0
  const gazing = live && !event ? live * chestTurn(heading, eyes) * (1 - ease(speed, 0.6, 3)) : 0
  // Going back for a fly an outfielder keeps his chest partly turned to it.
  const backward = live && outfield && event?.caughtInAir ? live * eyes.ball * 1.9 * chestTurn(heading, eyes) * ease(-dt, 0.1, 0.6) * ease(speed, 1, 3) : 0
  // On a backhand the glove shoulder goes ahead of him, and the other one back with its arm.
  const reaches = 0.55 * (event?.form?.backhand ?? 0) * ease(dt, -0.34, -0.06) * (1 - ease(dt, 0.08, 0.36)) * (1 - throwMove)
  const upperTurn = (delay) =>
    heading + gazing + backward - 0.058 * sway + (watching && back.chest * watching) +
    1.145 * extend + 0.67 * reset * ease(dt - (up?.late ?? 0), 0.21, 0.55) +
    run.body.chest * rotation +
    (!actor.fielding ? run.bank * 0.42 * (1 - shuffle) : 0) +
    throwingSide * (throwMove - 0.62 * toss) * coilAt(delay) + throwingSide * reaches
  // An outfielder with time turns his chest a little more away from the target
  // while his hips already open, and unwinds from there.
  const wind = long * windUp * throwingSide * 0.19 * ease(release, -0.36, -0.2) * (1 - ease(release, -0.16, -0.075))
  const chestKeys = swung ? FLIP_CHEST : leaps ? JUMP_CHEST : runs > 0.5 ? RUN_CHEST : inside ? goesOn(closed(infieldChest), 1.75) : throwChest
  const chest = twist(upperTurn(1.38 * lag), chestKeys, 1.38 * (lag - 0.06), EASY_CHEST) + wind
  const shoulders = twist(upperTurn(1.55 * lag), chestKeys, 1.55 * lag - 1.38 * 0.06, EASY_CHEST) + wind
  // Get the throwing shoulder to the side of a ground ball, leaving
  // room to bring the glove up under the eyes during the exchange.
  const gatherLow =
    event && !event.receive && !event.diving && !event.riseAt
      ? (1 - ease(event.height, 0.45, 1.05)) * ease(dt, -0.24, -0.035) * (1 - ease(dt, 0.24, 0.41))
      : 0
  const front = forward(heading)
  const himself = event && takesItHimself(event)
  // Once he runs with the ball his hips are over his steps, as those of any runner:
  // soon after a throw he takes at his chest, later if he comes up from the ground.
  const runsWithIt = event && !event.diving && !himself
    ? ease(speed, 1.5, 3) * ease(dt, ...(event.height > 0.9 ? [0, 0.18] : [0.3, 0.75])) * (event.throwAt == null ? 1 : ease(event.throwAt - t, 0.6, 1.1)) : 0
  // He looks for the base and leans that way, and comes up once he has stepped on it.
  const onto = (runsWithIt || tossed) && actor.runOut != null ? event.touches.at(-1)?.at : null
  const overBag = onto == null ? 0 : tossed ? ease(t, onto + 0.2, onto + 1.3) : ease(t, onto - 0.05, onto + 0.45)
  const findsBag = onto == null ? 0 : tossed ? 1.5 * ease(dt, -0.02, 0.1) * (1 - ease(t, onto + 0.2, onto + 0.7))
    : ease(t, onto - 1, onto - 0.6) * (1 - ease(t, onto, onto + 0.3))
  // Lean into a run while keeping the held ball in front of the chest.
  const lean = event && !event.bag && !event.diving ? 0.153 * run.pace * hold * (1 - field) * (1 - runsWithIt) : 0
  // Come forward off the heels again to reach for a runner.
  const tag = tagAfter(event)
  // Going at his target he is already back over his rear leg as the hands part.
  const cradling = !himself * hold * (tag ? 1 - ease(t, tag - 0.42, tag - 0.05) : 1) * (1 - throughIt * loadBack) * (1 - Math.max(runsWithIt, tossed))
  pelvis.addScaledVector(front, -0.226 * cradling - 0.155 * slide - lean)
  neck.addScaledVector(front, -(0.371 + 0.082 * pace) * cradling +
    (tossed ? 0.26 * ease(dt, -0.4, 0) : 0.09 * runsWithIt) * style.stature * (1 - overBag))
  if (himself) {
    // He runs there low, his chest over the ball, and steps on the base with his body over that foot.
    const { at, bag } = event.touches[0]
    const to = forward(angle(bag.clone().sub(poseAt(actor.track, event.at + 0.3).position)))
    const goes = ease(dt, 0.12, 0.45) * (1 - ease(release, -0.36, -0.12)) * style.stature
    const steps = ease(t - at, -0.32, -0.06) * (1 - ease(t - at, 0.04, 0.26)) * style.stature
    pelvis.addScaledVector(to, 0.1 * steps).z -= 0.04 * goes
    neck.addScaledVector(to, 0.08 * goes + 0.2 * steps).z -= 0.05 * goes
  }
  // On a base he goes back over that leg all the way from the catch to the throw,
  // however short the time is.
  const pivots = event?.bag && event.throwAt != null && !flip && !event.pickoff && release < 0
  const turns = event?.bag && event.throwAt != null && !flip && !event.pickoff
  const goesBack = pivots ? ease(release, Math.max(-0.5, event.at - event.throwAt + 0.03), 0) : loadBack
  if (loadBack || goesBack) {
    let setBack
    // Some releases sit directly over the root. Stay back on the
    // loading leg so that the hand can pass in front of the face.
    const offset = releasePoint.clone().sub(poseAt(actor.track, event.throwAt).position)
    const extent = offset.dot(forward(outgoing))
    // A feed swings forward from an elbow at the ribs, never from one held above the hand.
    if (flip) setBack = clamp(0.47 - extent, 0, 0.5)
    else {
      // Account for the height of the arm slot and the size of this
      // player before choosing a plant. The elbow should still have
      // a little bend when the wrist passes the release point.
      const lateral = offset.dot(across(outgoing)) - throwingSide * 0.192 * style.build
      const rise = offset.z - (1.435 * style.stature - 0.069)
      const span = 0.582 * style.stature + 0.098
      const reach = Math.sqrt(Math.max(0.089, span ** 2 - lateral ** 2 - rise ** 2))
      // Turned farther, the throwing shoulder also comes farther forward.
      setBack = clamp(reach + 0.164 + 0.085 * pace + (outfield ? 0.016 : 0) + 0.012 * sideOn - extent, -0.23, 0.878)
    }
    // The front leg takes up his pace. He does not leap back to his route.
    const behind = setBack * goesBack * (1 - ease(release, 0, flip ? 0.62 : lerp(0.283, 0.52, throughIt)))
    // Away from his target, not from where he looks: he would swing round the
    // ball as he turns.
    const away = forward(outgoing)
    pelvis.addScaledVector(away, -(flip ? 1 : 0.81) * behind)
    neck.addScaledVector(away, -behind)
    // He bends over the toss from the hips: the belt stays behind the ball
    // and the chest goes out over his front foot.
    if (flip) {
      const spine = neck.clone().sub(pelvis)
      const length = spine.length()
      spine.addScaledVector(front, TOSS_BOW * toss).setLength(length)
      pelvis.copy(neck).sub(spine)
    }
    // A throw is driven from the ground. The weight gathers over the
    // back leg as the stride starts, then travels onto the front foot
    // by the release, with the hips a little lower through the stride.
    // A player throwing on the run, flipping the ball, turning a play
    // on a base or getting up from a dive has no such step.
    const held = flip || event.pickoff || event.bag || event.touches?.length || event.diving
    const set = held ? 0 : 1 - ease(speed, 0.75, 3.9)
    const gathered =
      THROW_SHIFT * style.stature * set * (event.hop ? 0.35 : 1) * ease(dt, 0, 0.12) *
      ease(release, -0.4, -0.26) * (1 - ease(release, -0.22, -0.035)) *
      // Already far back for the release, he does not go back as much again.
      (1 - ease(behind, 0.3, 0.8))
    const toward = forward(outgoing)
    pelvis.addScaledVector(toward, -gathered)
    neck.addScaledVector(toward, -0.8 * gathered)
    // Turning a play on a base he comes up over his feet for the throw, and his shoulders tip
    // away from the arm.
    if (turns) {
      const rise = TURN_RISE * style.stature * ease(release, -0.26, -0.03) * (1 - ease(release, 0.26, 0.6)) * ease(dt, 0, 0.12)
      pelvis.z += rise
      neck.z += rise
      const aside = across(outgoing).multiplyScalar(-throwingSide * style.stature * ease(release, -0.22, 0) * (1 - ease(release, 0.12, 0.5)))
      // And he stays up: his chest does not go down over the front leg after the ball.
      const stays = style.stature * ease(release, -0.04, 0.12) * (1 - ease(release, 0.3, 0.7))
      pelvis.addScaledVector(away, 0.05 * stays)
      neck.addScaledVector(away, -0.13 * stays)
      pelvis.addScaledVector(aside, TURN_ASIDE[0])
      neck.addScaledVector(aside, TURN_ASIDE[1])
    }
    // He comes up over a firm front leg as the ball goes.
    const over = 0.08 * style.stature * set * ease(release, -0.03, 0.1) * (1 - ease(release, 0.24, 0.55))
    pelvis.z += over - 0.4 * gathered
    neck.z += over - 0.4 * gathered
  }
  const behind = event && lineUp(event)
  if (behind) {
    const step = stepToBall(dt) * (1 - throwMove)
    pelvis.addScaledVector(behind, step)
    neck.addScaledVector(behind, step)
  }
  if (gatherLow) {
    const side = across(heading).multiplyScalar(throwingSide * 0.171 * gatherLow)
    neck.z -= 0.036 * gatherLow
    pelvis.z -= 0.036 * gatherLow
    neck.add(side)
    pelvis.addScaledVector(side, 0.64)
  }
  // Sink into the last step. Come up behind the glove instead of
  // snapping upright to match the recorded chest-high possession.
  const sinkIn = 0.048 * scoop.approach + 0.084 * scoop.gather * ease(dt, 0.17, 0.295)
  pelvis.z -= sinkIn
  neck.z -= sinkIn
  if (event?.hop) {
    const rise = curve(release, HOP_RISE)[0] * style.stature * ease(dt, 0.05, 0.3)
    pelvis.z += rise
    neck.z += rise
  }
  if (slide) {
    // Leave space between the thigh and the chest for the pocket.
    pelvis.addScaledVector(across(heading), throwingSide * 0.059 * slide)
    neck.addScaledVector(across(heading), throwingSide * 0.055 * slide)
  }
  // An outfielder waits for the pitch bent over from the hips, his back flat and his
  // hands hanging by his knees.
  // An infielder is lower, with his back less flat. Some hardly bend.
  const staysUp = staysTall(actor.playerId ?? actor.id, role)
  const hinge = role > 2 ? (1 - (signs?.weight ?? 0)) * (1 - target) * hipBend(actor.playerId ?? actor.id, role) * ready * (1 - moving) * (1 - field) * (1 - throwMove) * (1 - brace) * style.stature : 0
  if (hinge) {
    neck.addScaledVector(front, 0.17 * hinge)
    neck.z -= 0.075 * hinge
    pelvis.addScaledVector(front, -0.075 * hinge)
    pelvis.z += (outfield ? 0.03 : -0.02) * hinge
    if (!outfield) neck.z -= 0.05 * hinge
  }
  if (prep) {
    const S = style.stature
    const spine = neck.clone().sub(pelvis)
    if (prep.bow) spine.applyAxisAngle(across(heading), -prep.bow)
    pelvis.addScaledVector(front, -(prep.back + prep.sit) * S)
    pelvis.addScaledVector(across(heading), prep.over * S)
    pelvis.z += prep.rise * S
    neck.copy(pelvis).add(spine)
  }
  const shoulderLift =
    0.075 * toss +
    (fly ? 0.1 : 0.06) * high +
    0.035 * stretch -
    0.075 * low +
    0.075 * gatherLow -
    0.082 * throwMove * (1 - ease(release, -0.124, 0.019))
  let shoulderFront = 0
  let armUp = 0
  const drop = runs && !leaps ? runs * style.stature * curve(release, DROP)[0] : 0
  const shoulderAt = (side) =>
    point(
      neck,
      shoulders,
      side * 0.203 * style.build,
      side === throwingSide ? 0 : shoulderFront,
      (side === throwingSide ? armUp - shoulderLift : shoulderLift - 0.6 * armUp) -
        side * 0.203 * (Math.sin(run.body.droop) * rotation + style.build * shoulderTip(run) * leaning) -
        (side === throwingSide ? 0.006 : 0.032) * settleGlove -
        LOOSE_SHOULDER * loosely -
        (side === throwingSide ? drop : -drop),
    )
  // On his way over a base he comes behind the toss over some steps, not in one.
  if (tossed) {
    const behind = TOSS_BEHIND * ease(dt, -0.9, -0.05) * (1 - ease(dt, 0, 0.45))
    pelvis.addScaledVector(front, -behind)
    neck.addScaledVector(front, -behind)
  }
  // Also after the catch is over: a slow turn takes longer than that, and his hips
  // must not go back in a jump.
  const overTheEdge = () => {
    if (!split?.straddle) return
    const beside = ease(dt, -0.5, -0.08) * (1 - ease(dt / (event.throwAt - event.at), 0, 0.9))
    pelvis.addScaledVector(split.straddle.shift, beside)
    neck.addScaledVector(split.straddle.shift, beside)
  }
  let pocket
  let receiveBack = 0
  if (!field) overTheEdge()
  else {
    pocket = event.point?.clone() ?? ball.clone()
    if (event.reachOnly) pocket.copy(facing(neck, -throwingSide * 0.12, 0.629, 0.035))
    else {
      // At a base, or on a slide, the ball stays where the recording leaves it.
      if (!event.terminal || dt < 0 || keepsGoing(event)) pocket.add(root).sub(poseAt(actor.track, event.at).position)
      // But one who runs on over the base with it (ease-down.js) does not leave his hands behind.
      else if (event.bag && !event.tags?.length && !event.diving && !event.riseAt) {
        const on = root.clone().sub(poseAt(actor.track, event.at).position)
        pocket.addScaledVector(on, ease(on.length(), 0.12, 0.4))
      }
      pocket.z = Math.max(0.131, pocket.z)
      // Many intercepts are recorded at or just behind the player's
      // centre. Set the body behind the web instead of reaching between
      // the knees or letting a chest-high fly disappear into the jersey.
      if (!event.riseAt) {
        // He stays behind it the way he faced at the catch. If he turns to throw
        // from a base, or to tag a runner, he would otherwise go round the ball in a circle.
        const ahead = (pivots || tag) && dt > 0 ? forward(headingFor(actor, poseAt(actor.track, event.at).position, event.at, event, incoming, outgoing, cover, square, contact, sideways)) : front
        const depth = pocket.clone().sub(neck).dot(ahead)
        // A fly over his shoulders he takes with a bent arm, the glove a little out in front of his cap.
        const space = (tossed ? 0.3 : event.bag ? 0.34 : 0.365 - 0.06 * low - 0.075 * aloft(event)) - 0.165 * overHead(event)
        receiveBack = clamp(space - depth, 0, 0.8) * field
        neck.addScaledVector(ahead, -receiveBack)
        pelvis.addScaledVector(ahead, -(tossed ? 0.8 : event.bag ? 0.75 : 0.88) * receiveBack)
      }
      // Behind the edge of the bag, over the foot he turns on.
      overTheEdge()
      // Carry the hips forward once the shoulder can no longer reach.
      const need = pocket.clone().sub(shoulderAt(-throwingSide))
      // He takes a low ball well away from him with a nearly straight arm.
      const arm = 0.686 + 0.026 * low * ease(event.offset ?? 0, 0.5, 0.65) * (event.bag || event.diving ? 0 : 1)
      const beyond = Math.max(0, need.length() - arm * style.stature)
      // Stretched far out for a throw before a tag, he needs longer to come back over his feet.
      const longer = tag ? 0.35 * ease(event.offset ?? 0, 1.2, 1.7) : 0
      const leave = gatherLow * ease(dt, 0.003 + 0.06 * deep, 0.15 + 0.2 * deep + longer)
      const lean = beyond * field * (1 - leave)
      neck.addScaledVector(need.normalize(), lean)
      // Far across his body at shoulder height, he brings that shoulder
      // round in front of him, so that the arm passes clear of his chin.
      const offArm = pocket.clone().sub(neck)
      shoulderFront = 0.15 * ease(offArm.dot(across(chest)) * throwingSide, 0.25, 0.45) * ease(offArm.z, -0.25, 0) * field * (1 - leave)
      hipsFollow(pelvis, neck, style.stature)
      neckFollows(pelvis, neck, style.stature, 0.56)
    }
  }
  // Let the chest start forward as the lead foot braces. Keep the
  // shoulder back enough to extend the elbow at the recorded release,
  // then carry the hips over the plant. Preserve the spine length.
  const overhand = throwMove && !flip && !event.pickoff && !event.bag && !event.diving &&
    !event.touches?.length && !event.tags?.length
  const fold = overhand
    ? ease(dt, 0, 0.12) * ease(release, -0.115, 0.151) * (1 - ease(release, 0.19, 0.495))
    : 0
  if (scoop.gather || fold) {
    const spine = neck.clone().sub(pelvis)
    const drive = (outfield ? 0.21 : 0.165) * fold
    const tilt = 0.172 * scoop.gather + 0.129 * scoop.carry + drive
    pelvis.addScaledVector(front, -0.8 * drive * (1 - ease(release, -0.01, 0.18)))
    const length = spine.length()
    spine.addScaledVector(front, tilt).setLength(length)
    neck.copy(pelvis).add(spine)
  }
  if (jump) {
    const loadUp = ease(dt, -0.401, -0.291) * (1 - ease(dt, -0.286, -0.153))
    const absorb = ease(dt, 0.16, 0.325) * (1 - ease(dt, 0.364, 0.525))
    const compress = jump * (0.107 * loadUp + 0.085 * absorb)
    pelvis.z -= compress
    neck.z -= compress
  }
  // Shift the belt toward the receiving foot on a short, high reach.
  // Otherwise the leg solver has to pull a planted print back under him.
  if (split?.short && dt <= 0) {
    const short = split.short * ease(dt, -0.32, -0.04)
    const load = split.stride(0, -throwingSide).lerp(split.anchor(throwingSide, 0), 0.47)
    // On a high extension, get underneath the reaching shoulder.
    load.lerp(neck, high * ease(event.stretchDistance, 0.55, 1))
    // Sit for a throw in the dirt, or his head goes below his belt.
    load.z = (0.87 + 0.10 * high - 0.39 * low) * style.stature
    pelvis.lerp(load, short)
    // Never sit out in front of the shoulders.
    pelvis.addScaledVector(front, -short * Math.max(0, pelvis.clone().sub(neck).dot(front)))
  }
  if (split?.infield && split.aside && dt <= 0) {
    const aside = split.aside * ease(dt, -0.32, -0.04)
    // On a throw from that side he keeps his chest behind the glove, and
    // his hips a little closer to the bag so that he does not lean back.
    const at = event.point.clone().sub(event.bag).dot(split.infield)
    const depth = event.point.clone().sub(neck).dot(front) - 0.32
    const free = Math.max(0, depth) / Math.max(0.01, split.infield.dot(front))
    const inside = pelvis.clone().sub(event.bag).dot(split.infield)
    const room = aside * Math.max(0, 0.42 - inside)
    const least = aside * (0.2 * ease(at, -0.4, 0) - inside)
    const hipRoom = Math.min(room, Math.max(least, free / 0.8, 0)) * (1 - split.near)
    pelvis.addScaledVector(split.infield, hipRoom)
    neck.addScaledVector(split.infield, Math.min(0.8 * hipRoom, free))
  }
  if (split?.aside && dt <= 0) hipsFollow(pelvis, neck, style.stature)
  // For a ball that comes close to his chest he brings his hips back under him.
  if (split?.stepThrough && dt <= 0) {
    const toward = forward(incoming)
    const back = pelvis.clone().sub(neck).dot(toward) - LEAN_BACK * (neck.z - pelvis.z)
    pelvis.addScaledVector(toward, -Math.max(0, back) * ease(dt, -0.32, -0.04))
  }
  // On a stretch he pushes his hips out toward the throw until the leg to the bag is
  // almost straight, with only the toe of that shoe on it.
  const opened = split?.stepThrough ? longStretch * (1 - recover) * ease(dt, -0.44, -0.12) : 0
  if (split?.stepThrough) {
    // He never sinks deeper than that on the way. For a ball in the dirt his arm goes down
    // more than his head does. With his chest below his hips he would fall over the front foot.
    const held = ease(event.stretchDistance, 1.2, 1.5) * (1 - recover) * ease(dt, -0.55, -0.3)
    pelvis.z += held * Math.max(0, SITS_LEAST * style.stature - STAYS_HIGH * opened * style.stature - pelvis.z)
    neck.z += held * Math.max(0, pelvis.z + (STAYS_HIGH * opened + HEAD_UP) * style.stature - neck.z)
  }
  if (opened) {
    const rear = split.anchor(throwingSide, 0)
    const way = split.stride(0, -throwingSide).sub(rear).setZ(0).normalize()
    const leg = REAR_LEG * style.stature
    // He stays high in the hips, so that his chest can go out over the front knee. For
    // a low ball it is the chest that goes down.
    pelvis.z += opened * STAYS_HIGH * style.stature
    // As his heel comes up on the longest ones his ankle rolls forward over the toe.
    const roll = ease(event.stretchDistance, 1.91, 2.06)
    rear.addScaledVector(way, TOE_ROLL * roll)
    rear.z += TOE_RISE + 0.06 * roll
    const from = pelvis.clone().sub(rear)
    const along = from.dot(way)
    const wide = Math.hypot(from.x, from.y) ** 2 - along ** 2
    const far = Math.sqrt(Math.max(0, leg ** 2 - from.z ** 2 - wide))
    const more = opened * clamp(far - along, 0, 0.5)
    pelvis.addScaledVector(way, more)
    // His back keeps its length: it leans out over the front foot, as far as his arm lets it.
    const back = 0.53 * style.stature
    neck.z -= opened * CHEST_DOWN * style.stature * ease(event.height, 1.3, 1.6)
    const rise = neck.z - pelvis.z
    const out = Math.sqrt(Math.max(0, back ** 2 - rise ** 2)) + pelvis.clone().sub(neck).dot(way)
    const room = event.point.clone().sub(neck).dot(way) - ARM_OUT * style.stature
    neck.addScaledVector(way, opened * Math.max(0, Math.min(out, room)))
  }
  if (inSet) {
    // He turns over his back foot first. Only then do the hips travel, so
    // that they do not run to the recorded root and back before the throw.
    const over = 1 - ease(t, 0.35 * event.throwAt, event.throwAt - 0.13)
    pelvis.lerp(inSet.pelvis, over)
    neck.lerp(inSet.neck, over)
  }
  // On the bag the cleat is fixed. Bend from the hips instead of
  // shortening that stride and sliding the foot off the base.
  // At full stretch his hips open toward the bag, which gives the leg a little more reach.
  const hipOffset = tipHips(across(hips).multiplyScalar((HIP_HALF + 0.017 * stretch) * style.build),
    run.body.list * rotation + turned.roll * leaning * Math.cos(hips - heading) - (leaps ? throwingSide * curve(release, BELT)[0] : 0))
  let anchor = split?.anchor(throwingSide, dt)
  let plantSide = throwingSide
  if (plant && !split) {
    // Choose the closer foot for a moving catch. A longer carry
    // can step into the force with the throwing-side foot.
    const offset = poseAt(actor.track, touch?.at ?? event.at).position.sub(bag)
    const aim = carry ? angle(offset) + Math.PI : incoming
    // Standing on the bag, use the throwing-side foot. Coming across it,
    // use the one that is nearer.
    const beside = -offset.dot(across(aim))
    plantSide = quickTurn(event) && !carry ? -throwingSide
      : carry || Math.abs(beside) < 0.12 ? throwingSide : Math.sign(beside)
    anchor = point(bag, aim, plantSide * 0.048, 0, 0.092).add(offset.clampLength(0, 0.102))
  }
  const bagHeight = (touch ?? event)?.base === 4 ? 0 : 0.09
  if (plant) {
    const span = pelvis.clone().addScaledVector(hipOffset, plantSide).sub(anchor)
    span.z -= bagHeight
    const excess = Math.max(0, span.length() - (split ? 1.01 : 0.934) * style.stature)
    pelvis.addScaledVector(span.normalize(), -excess * plant * (1 - 0.5 * tossed))
    if (!split) neck.addScaledVector(span, -excess * plant * (1 - 0.5 * tossed) * 0.688)
  }
  if (split?.stepThrough && dt > 0) {
    // The first held sample jumps back to the bag. Transfer weight
    // from the actual catch pose to the two new supports instead.
    const since = dt - up.late
    const u = ease(since, 0.06, 0.49)
    if (u < 1) {
      const caught = poseFor(play, actor, event.at, contact, event, base, null, rhythm)
      pelvis.copy(caught.pelvis)
      neck.copy(caught.neck)
      // His weight still goes out and down over the front foot as the ball hits the glove.
      const on = longStretch * ease(dt, 0, 0.13) * (1 - ease(dt, 0.16, 0.42))
      const way = split.stride(0, -throwingSide).sub(split.anchor(throwingSide, 0)).setZ(0).normalize()
      pelvis.addScaledVector(way, 0.05 * on * style.stature).z -= 0.035 * on * style.stature
      neck.addScaledVector(way, 0.05 * on * style.stature).z -= 0.03 * on * style.stature
      if (up.long) {
        // He pushes himself up and back off the front foot before the back one leaves the bag.
        const spine = neck.clone().sub(pelvis)
        pelvis.addScaledVector(way, -0.09 * style.stature * sitsUp)
        const upright = way.multiplyScalar(SITS_UP).setZ(1).setLength(spine.length())
        pelvis.z += 0.15 * style.stature * sitsUp
        neck.copy(pelvis).add(spine.lerp(upright, sitsUp).setLength(upright.length()))
      }
    }
    // Load the glove-side leg until the back foot lands, then share
    // the load. The glove-side print stays where it received the ball.
    const share = 0.3 + 0.16 * ease(since, 0.33, 0.58)
    const settled = split.stride(dt, -throwingSide).lerp(split.anchor(throwingSide, up.times[1]), share)
    // Rise over both prints once the trailing cleat is on the dirt, less far when they are wide apart.
    const rise = lerp(0.022, 0.047, split.short) * ease(since, 0.34, 0.58) - 0.038 * split.short * Math.sin(Math.PI * u)
    pelvis.lerp(settled.setZ((0.91 + rise) * style.stature), u)
    neck.lerp(settled.setZ((1.42 + rise) * style.stature).addScaledVector(front, 0.12), u)
  }
  // On an ordinary play one smooth line takes his body down to the ball, up with
  // it and through the throw. A toss keeps its own way to bend.
  const freely = role !== 2 && fieldsFreely(event)
  const lowBall = event ? 1 - ease(event.height ?? 1, 0.35, 1.04) : 0
  // How much he took it at his throwing-side foot: see besideBall.
  let beside = 0
  let takenAt = null
  if (freely && !weightShift?.raw) {
    const body = fieldingBody(event, t, {
      root, heading, bob, stature: style.stature, contact, side: throwingSide, effort, soft, track: actor.track,
      key: base, throws: event.throwAt != null && Boolean(event.target) && (!flip || swung > 0),
      ball: event.throwAt == null ? null : ballAt(play.ball, event.throwAt),
      until: ends.get(event) ?? Infinity,
      sample: (at) => poseFor(play, actor, at, contact, event, base, null, undefined, { raw: true }),
    })
    if (body) {
      // A pitcher has to come out of his finish first. A ball that is on him
      // sooner he takes as he is. For a low one he is still bent, and goes on down from there.
      const free = role === 1 ? lerp(ease(t, 0.85, 1.12) * ease(event.at, 1.1, 1.4), ease(t, 0.42, 0.88), staysBent(event, contact)) : 1
      const own = body.weight * free * (flip && !swung ? 1 - ease(dt, 0.05, 0.3) : 1)
      if (event.hop) {
        const rise = curve(release, HOP_RISE)[0] * style.stature * ease(dt, 0.05, 0.3)
        body.pelvis.z += rise
        body.neck.z += rise
      }
      beside = body.beside * own
      takenAt = body.pocket
      // His throwing shoulder comes up with that elbow as he takes the ball to his hip.
      armUp = 0.14 * style.stature * beside * ease(dt, 0.06, 0.24) * (1 - ease(release, -0.42, -0.2))
      pelvis.lerp(body.pelvis, own)
      neck.lerp(body.neck, own)
    }
  }
  if (fly?.over || fly?.high) {
    // Looking back for it his chest is behind his hips and over to the glove side. On
    // a high reach the glove shoulder goes up and he leans away under it from the hips.
    const arch = ease(dt, -0.6, -0.1) * (1 - ease(dt, fly.hang, fly.end + 0.25)) * (1 - throwMove) * style.stature
    const bare = across(heading).multiplyScalar(throwingSide)
    const long = neck.distanceTo(pelvis)
    neck.addScaledVector(front, -0.1 * fly.over * arch).addScaledVector(bare, ((0.13 + (0.08 + 0.12 * fly.across) * ease(dt, 0, 0.18)) * fly.high * (1 - fly.over) - 0.07 * fly.over) * arch)
    pelvis.addScaledVector(front, 0.05 * fly.over * arch).addScaledVector(bare, (0.02 + (0.09 * fly.across - 0.03) * ease(dt, 0, 0.18)) * fly.high * (1 - fly.over) * arch)
    neck.sub(pelvis).setLength(long).add(pelvis)
    // Never so far that his arm is too short for the ball.
    const near = ease(dt, -0.25, -0.03) * (1 - ease(dt, 0.02, 0.15))
    if (near) {
      const reach = pocket.clone().sub(shoulderAt(-throwingSide))
      const short = reach.clone().normalize().multiplyScalar(near * Math.max(0, reach.length() - 0.7 * style.stature))
      neck.add(short)
      pelvis.add(short)
    }
  }
  // Footprints sample the same hips as the rendered pose. Stop here
  // when laying out supports, before solving the legs and arms.
  if (steps === null)
    return {
      pelvis,
      neck,
      hips,
      heading,
      chest,
      shoulder: shoulderAt(throwingSide),
      gloveShoulder: shoulderAt(-throwingSide),
      pocket,
      stature: style.stature,
      throwingSide,
      speed,
      low,
      outfield,
      flip,
      steps: swung ? flipStep(event) : null,
      soft,
      sideOn,
      effort,
      planted: setFeet,
      strides,
      carry: throughIt,
      windUp,
      anchor,
      plantSide,
      phase: run.phase,
    }
  // Where the glove is at the catch, from his neck.
  if (fly && !fly.from) {
    const caught = t === event.at ? { neck, pocket, heading } : poseFor(play, actor, event.at, contact, event, base, null, rhythm)
    const off = caught.pocket.clone().sub(caught.neck).divideScalar(style.stature)
    fly.from = [-throwingSide * off.dot(across(caught.heading)), off.dot(forward(caught.heading)), off.z]
  }
  const feet = [-1, 1].map(run.foot)
  // Where his shoes stood as he took the throw he steps through.
  const planted = split?.stepThrough && dt > 0
    ? poseFor(play, actor, event.at, contact, event, base, steps, rhythm, { now: weightShift?.caught })
      .legs.map((leg) => leg.print)
    : null
  // A stationary pivot can have the release over the bag or a full
  // stride ahead. Set both prints once in the outgoing direction.
  const pivotDepth = split?.pivot
    ? 0.715 *
      clamp(0.598 - ballAt(play.ball, event.throwAt).sub(event.bag).dot(forward(outgoing)), 0, 0.57)
    : 0
  const sight = ball.clone().sub(neck)
  // A ball passing directly behind the player should not snap the neck
  // between its left and right limits, nor should a held ball aim at his feet.
  const distance = Math.hypot(sight.x, sight.y)
  const bearing = angle(sight) - heading
  const near = Math.sin(bearing) * (0.73 + 0.27 * Math.cos(bearing)) * ease(distance, 1.2, 4.4) *
    (actor.fielding ? 1.02 : 0.43 + 0.57 * shuffle)
  // Once the ball is hit his eyes have their own plan (eyes.js). The catcher
  // keeps his on the plate until then.
  // His chest swings with each stride, and his neck reaches no farther for it.
  const seen = live ? clamp(headTurn(heading, eyes, gazing + backward), chest - heading - NECK, chest - heading + NECK) : 0
  const glance = lerp(near, seen, live)
  let head =
    heading + (watching && back.head * watching) + reset * ease(dt, 0.085, 0.34) - 0.057 * throwingSide * finish + 0.094 * rest.shift * loose +
    (!actor.fielding ? run.bank * 0.9 * (1 - shuffle) : 0) +
    glance * (1 - faceThrow) * (1 - faceBall)
  // Up with the ball and in no hurry, he looks for the man he will throw it to.
  if (event?.target && event.throwAt != null && role > 2 && !outfield && !flip && !event.bag && !event.caughtInAir) {
    const looks = ease(event.throwAt - event.at, 1, 1.45) * ease(dt, 0.4, 0.8) * (1 - ease(release, -0.5, -0.1))
    const over = clamp(turn(0, angle(event.target) - heading, 1), chest - heading - NECK, chest - heading + NECK)
    head = lerp(head, heading + over, looks)
  }
  // Check the way back over the left shoulder.
  const checkBase = run.lead?.glance ?? 0
  head -= checkBase
  // On his way back after a pitch he keeps an eye on the catcher over his shoulder,
  // then looks where he walks.
  let looksDown = 0
  if (actor.turnsBack != null) {
    const wary = watchful(actor, t)
    looksDown = ease(t, actor.turnsBack + 1.3, actor.turnsBack + 1.9) * (1 - ease(t, actor.backOn, actor.backOn + 0.4))
    const off = Math.atan2(Math.sin(bearing), Math.cos(bearing))
    head += (heading + clamp(off, -1.1, 1.1) * (1 - ease(Math.abs(off), 2.4, 3)) - head) * wary
  }
  // The pitcher has his back to a runner on second. As he takes his lead
  // the runner looks over the shoulder nearer third for the shortstop,
  // then watches the pitcher.
  let check = 0
  if (!actor.fielding && run.lead?.from === 2) {
    const to = Math.min(run.lead.setAt + 0.25, run.lead.goAt - 0.3)
    const from = Math.max(actor.track[0][0] + 0.5, to - 1)
    check = ease(t, from, from + 0.22) * (1 - ease(t, to - 0.25, to)) * ease(to - from, 0.45, 0.6)
    const shortstop = check ? play.actors.find((a) => a.fielding && (a.id & 127) === 6) : null
    if (shortstop) {
      const bearing = angle(poseAt(shortstop.track, t).position.sub(neck)) - heading
      const round = bearing - 2 * Math.PI * Math.floor(bearing / (2 * Math.PI))
      head += (heading + clamp(round, 0.6, SHORTSTOP_CHECK) - head) * check
    } else check = 0
  }
  // Settle on the incoming height before the catch. The next recorded
  // ball sample can be over a metre higher as it switches to the holder.
  // Follow the hands back up smoothly and look out at the throw.
  // Under an easy fly most of it is his eyes. With his back to the ball, or one far
  // over him, he puts his head right back.
  const chinUp = fly ? lerp(0.45, 1.25, fly.back) : 0.8
  const trackBall = clamp(Math.atan2(sight.z - 0.18, Math.hypot(distance, 1.45)), -0.57, lerp(0.8, chinUp, ease(dt, -1.6, -0.9)))
  // He sees a fly all the way into the glove, however high he reaches for it.
  const overIt = event?.caughtInAir && !catcher ? ease(event.height, 1.3, 1.6) : 0
  const watchPocket = clamp(lerp(((event?.height ?? 1.5) - 1.54) * 0.52,
    Math.atan2((event?.height ?? 1.5) - neck.z - 0.18, 0.65), overIt) + (fly ? 0.65 * fly.over + 0.35 * fly.back * (1 - fly.over) : 0), -0.57, fly ? lerp(0.45, 1.2, fly.back) : 0.66)
  // Then he looks down at the ball as he brings it in.
  const checks = event?.caughtInAir && !catcher && !(event.throwAt - event.at < 0.7)
    ? 0.3 * (fly ? ease(dt, fly.hang, fly.hang + 0.35) * (1 - ease(dt, fly.end + 0.2, fly.end + 0.7))
      : ease(dt, 0.06, 0.24) * (1 - ease(dt, 0.4, 0.75))) : 0
  // After a backhand he looks at the ball until he has it in his hand.
  const downOnIt = event?.throwAt - event?.at > 0.9 ? event.form?.backhand ?? 0 : 0
  const facesHand = downOnIt * ease(dt, 0, 0.2) * (1 - ease(dt, 0.6, 0.9))
  // After an easy fly his head comes down as soon as the ball is in the glove.
  const easy = fly ? fly.up * (1 - fly.high) * (1 - fly.over) * (1 - fly.run) : 0
  const ballLook = lerp(
    // His eyes go down to a low ball more than his head does: the face stays up
    // against the flat back and dips only a little at the pickup.
    // Under a fly his face stays up until the ball is nearly in the glove.
    headDip(
      lerp(trackBall, watchPocket, event?.caughtInAir ? ease(dt, -0.17, 0.02) : ease(dt, -0.26, -0.054)),
      lerp(LOWEST_FACE, BACKHAND_FACE, (event?.form?.backhand ?? 0) * ease(dt, -0.5, -0.1) * (1 - ease(dt, 0.45, 0.8))),
    ),
    -0.08 - checks - 0.55 * Math.max(beside * (1 - ease(dt, 0.26, 0.5)), facesHand),
    // He watches a ground ball until it is at his hip.
    Math.max(faceThrow, catcher, fly ? ease(dt, lerp(0.5 * fly.hang, 0.04, easy), lerp(fly.hang + 0.32, 0.3, easy)) : ease(dt, lerp(0.018, 0.14, Math.max(beside, downOnIt)), lerp(0.328, 0.42, beside) + 0.35 * downOnIt)),
  )
  // Keep a runner's eyes up when a relay passes close behind him.
  // A man looking where he runs keeps it level too.
  // Under a fly his eyes stay on it into the glove, and on the glove until it comes down.
  const watched = fly ? ease(dt, -1.2, -0.8) * (1 - ease(dt, fly.hang, fly.hang + 0.35)) : 0
  const onBall = Math.max(watched, lerp(0.4 + 0.6 * shuffle, eyes?.ball ?? 0, live))
  const look = actor.fielding
    ? lerp(lerp(ballLook, -0.08, live * (1 - onBall) * (1 - faceBall) * (1 - faceThrow) * (1 - facesHand)), LOOKS_AT_BAG, findsBag)
    : lerp(lerp(-0.08, ballLook, onBall * ease(sight.length(), 1.6, 6)), -0.05, check) - 0.35 * checkBase - (eyes?.down ?? 0) * live - LOOKS_DOWN * looksDown

  // On the run he looks down past his hand, then up at the target.
  const lowered = runs * !leaps * ease(dt, -0.2, 0) * (1 - ease(release, ...LOOKS))
  head = lowered ? turn(head, chest, lowered) : head

  const still = { lateral: 0, ahead: 0, lift: 0, heel: 0 }
  const settle = role === 2 ? catcherFeet(play, actor, t) : [still, still]
  // Only a short man needs the last of this reach: he goes up on the toes of
  // the foot that holds the bag. So does anyone for a throw well over his head.
  const extent = split && !split.pivot && event.point && anchor ? anchor.distanceTo(event.point) / style.stature : 0
  const tiptoe = Math.max(ease(extent, 2.27, 2.45), overHead(event) * ease(extent, 2.1, 2.3)) * (1 - ease(dt, 0.08, 0.2))
  const tall = tallFor(event) * ease(dt, -0.4, -0.2) * (1 - ease(dt, 0.35, 0.6)) * (1 - throwMove)
  function legPose(side, step) {
    const own = settle[side > 0 ? 1 : 0]
    const glove = side !== throwingSide
    const approach = !route ? 0 : step.initial && !offMound ? step.travel : 1
    const running = actor.fielding ? approach : 1
    const hip = pelvis.clone().addScaledVector(hipOffset, side)
    const ankle =
      running < 1
        ? point(
            origin,
            start,
            side * (role === 2 ? 0.314 + 0.024 * squat + own.lateral
              : role > 2 ? style.stature * (prep?.feet[side].half ?? stanceHalf(actor.playerId ?? actor.id, role)) : 0.261),
            role === 2 ? 0.06 + own.ahead : -(prep?.feet[side].back ?? 0) * style.stature,
            0.092 + own.lift + (prep?.feet[side].lift ?? 0),
          ).lerp(step.ankle, running)
        : step.ankle.clone()
    if (approach > 0 && approach < 1) {
      const stepUp = Math.sin(Math.PI * approach)
      const pivot = ease(Math.abs(opening), 0.88, 2.79)
      ankle.lerp(facing(root, side * 0.233, 0, 0.092), pivot * stepUp ** 2)
      ankle.z += 0.123 * stepUp
    }
    if (!steps?.pickup && receiveBack && !event.bag)
      ankle.addScaledVector(forward(heading), -0.69 * receiveBack)
    if (!steps?.pickup && low) {
      const at = event.at + (glove ? 0.032 : -0.043)
      const plant = poseAt(actor.track, at).position
      const spread = point(
        plant,
        incoming,
        side * 0.34,
        (glove ? 0.084 : -0.068) - 0.81 * receiveBack,
        0.092,
      )
      const setFoot = ease(t, at - 0.17, at - 0.034) * (1 - ease(t, at + 0.038, at + 0.24))
      // Carry some of the running stride through a fast pickup.
      ankle.lerp(spread, low * setFoot * (1 - 0.26 * ease(speed, 3.1, 6.8)))
      ankle.z = lerp(ankle.z, 0.092, low * 0.83)
    }
    const stance = split ? split.plant(dt, glove) : 0
    const pivot = stance && split.pivot && split.pivot(dt, side, glove, pivotDepth)
    if (stance) {
      const arc = Math.sin(Math.PI * stance)
      ankle.lerp(pivot ? pivot.ankle : glove ? split.stride(dt, side) : anchor, stance)
      ankle.lerp(facing(root, side * 0.358, 0, 0.092), arc ** 2 * 0.69)
      ankle.z += 0.116 * arc
    } else if (reach) {
      const stepOut = glove ? 0.645 + 0.63 * stretch : -0.061
      ankle.lerp(facing(event.bag ?? root, side * 0.115, stepOut, 0.092), reach)
    }
    if (slide) {
      // Trail the rear shoe behind the hip, toes down. Bringing it
      // underneath a seated pelvis puts the bent knee through the dirt.
      const landing = facing(
        pelvis,
        side * (glove ? 0.34 : 0.28),
        glove ? 0.718 : -0.883 * style.stature,
        0,
      )
      ankle.lerp(landing.setZ(glove ? 0.101 : 0.214), glove ? slide : 1 - (1 - slide) ** 4)
    }
    // An early pickup can overlap the push out of ready. Keep
    // the original studs planted through the start of that step.
    const weight = steps && steps.blend(side, glove) * (route && steps?.pickup ? approach : 1)
    const print = weight && steps.foot(side, pelvis, hips)
    if (print) {
      // Lift into a new footprint instead of sliding a flat sole from
      // the last receiving step or stationary stance.
      const gap = ankle.distanceTo(print.ankle)
      ankle.lerp(print.ankle, weight)
      if (!steps.pickup) ankle.z += 0.079 * Math.sin(Math.PI * weight)
      else if (gap > 0.005) ankle.z += 0.068 * Math.sin(Math.PI * weight) * ease(gap, 0.005, 0.08)
    }
    // fitToBase will lift the cleat. Let that height contribute to
    // the reach before deciding whether a high catch needs a jump.
    const lift = (stance && !glove && !pivot ? stance : plantSide === side ? plant : 0) * bagHeight
    // Set for a stretch he comes down to a foot instead of lifting it.
    let toes = 0
    if (!weightShift?.probe || !stance) {
      let up = hip.z - 0.94 * style.stature - lift
      if (tall) {
        // As far as this leg is long, with his foot out to the side of the hip.
        const out = Math.hypot(ankle.x - hip.x, ankle.y - hip.y) / style.stature
        up = Math.max(up, hip.z - lift - style.stature * Math.sqrt(0.89 ** 2 - Math.min(out, 0.4) ** 2))
        if (up > ankle.z) toes = tall * heelFor(up)
      }
      ankle.z = Math.max(ankle.z, up)
    }
    if (leap) {
      const rise = ease(dt, -0.292, -0.067) * (1 - ease(dt, 0, 0.26))
      const through = ease(dt, -0.095, 0.226)
      const tuck = glove ? 0.13 + 0.12 * rise : 0.16 - 0.054 * rise
      const air = ease(hip.z / style.stature, 1, 1.28)
      const target = facing(
        hip,
        side * 0.047,
        glove ? 0.184 - 0.077 * through : -0.394 + 0.25 * through,
        (tuck - 0.862) * style.stature,
      )
      ankle.lerp(target, air * leap)
    }
    // Shorten an overextended step on a cut, preserving sole height.
    // Up on his toes for a high throw he keeps his feet where they are.
    // In a full stretch the leg to the bag goes nearly straight, so that the
    // shoe is not pulled along the bag.
    const back = stance && split && !glove && !pivot ? stance : 0
    const spread = event?.diving || event?.riseAt ? 1.01
      : lerp(lerp(lerp(0.915, 0.96, back), 1.01, ease(hip.z / style.stature, 0.9, 0.95)),
        // The bag and his toe hold the ankle higher than its print.
        1.12, back * opened)
    const span = ankle.clone().sub(hip).setZ(0)
    const pulled = new V()
    const maxStep = Math.sqrt(
      Math.max(0, (spread * style.stature) ** 2 - (hip.z - ankle.z - lift) ** 2),
    )
    if (!weightShift?.probe && span.length() > maxStep) {
      // The hips can go on past a foot he pushes off for a throw. It comes up
      // off its toe then, and is not pulled along the ground.
      const push = glove ? 0 : 0.06 * throwMove * ease(span.length() - maxStep, 0, 0.04)
      const landing = span.setLength(maxStep).add(hip)
      pulled.set(landing.x - ankle.x, landing.y - ankle.y, 0)
      ankle.set(landing.x, landing.y, ankle.z + push)
    }
    if (plant && plantSide === side && !split && !steps?.pickup) {
      ankle.lerp(anchor, plant)
      if (steps) ankle.z += 0.097 * Math.sin(Math.PI * plant)
    }
    let toe = step.toe
    if (actor.fielding) {
      toe = start + side * (role === 2 ? 0.48 : role > 2 ? 0.3 : 0.21)
      if (route) {
        // Unwrap the footprint and the hips on the same side of a turn.
        toe = lerp(toe, start + opening + step.toe - route.first, approach)
        // In open grass the print already has a fixed toe direction and
        // matching stud roll. Turning it with his slowing hips skates the toe.
        if (!cover && (event || role < 7)) {
          // On the run a shoe keeps its direction while it is on the ground.
          const held = step.faces == null ? 0 : ease(speed, 1, 2)
          const kept = held
            ? lerp(heading, headingFor(actor, root, step.faces, event, incoming, outgoing, cover, squareAt(step.faces), contact, sideways), held)
            : heading
          toe = lerp(toe, kept, ease(t - first, 0.22, 0.45))
        }
      }
    }
    if (stance) {
      // Plant across the throw to keep the heel down. Turn the toe
      // toward the ball only on a near-full stretch.
      const backToe = lerp(Math.PI / 2, 0.83, Math.max(tiptoe, 0.4 * ease(event.stretchDistance, 1.91, 2.06)))
      // Start no further round than he can step out of after the catch.
      const off = split.stepHeading + side * 0.17
      const planted = split.stepThrough
        ? off + clamp(turn(off, incoming + side * backToe, 1) - off, -1.9, 1.9)
        : incoming + side * backToe
      toe = turn(
        toe,
        pivot ? pivot.toe : glove ? split.stepHeading + side * (split.stepThrough ? 0.23 : 0.39) :
          turn(planted, off, recover),
        stance,
      )
    }
    let heel =
      (step.heel * running * (1 - stance) * (1 - low) * (1 - throwMove) +
        (glove ? 0 : throwMove * follow * 0.69)) *
      (glove ? 1 : 1 - plant)
    heel += own.heel * (1 - running) * catcher
    if (prep) heel += prep.feet[side].heel * (1 - running)
    if (leap)
      heel = lerp(heel, glove ? 0.284 : 0.849, leap * ease(hip.z / style.stature, 0.966, 1.24))
    if (slide) {
      heel = lerp(heel, glove ? -0.24 : 1.46, slide)
      toe = turn(toe, heading + side * (glove ? 0.28 : -0.14), slide)
    }
    if (print) {
      heel = lerp(heel, print.heel, weight)
      toe = turn(toe, print.toe, weight)
    }
    if (pivot?.heel) {
      ankle.addScaledVector(forward(toe), studShift(pivot.heel))
      heel = pivot.heel
    }
    if (toes && toes > heel) {
      const roll = forward(toe).multiplyScalar(studShift(toes) - studShift(heel))
      ankle.add(roll)
      // Reaching up for a fly rolls the ankle around the studs. The
      // print hasn't moved. Keep the incoming shoe clear until it lands.
      if (role >= 7 && event.terminal && event.caughtInAir) pulled.add(roll)
      heel = toes
    }
    if (tiptoe && !glove) {
      heel += 0.9 * tiptoe * stance
      // His toes point across the bag. They come in from its edge as the heel goes up.
      ankle.addScaledVector(forward(toe), (studShift(heel) - TOES_IN) * tiptoe * stance)
    }
    ankle.z = Math.max(ankle.z, soleHeight(heel))
    // A foot its stride has put out of reach comes up and trails. A foot
    // held on a base, braced for a stretch or a throw, set for a pickup,
    // or down in a slide or a dive stays where that move put it.
    const held = Math.max(
      stance,
      reach,
      plantSide === side ? plant : 0,
      slide || 0,
      leap || 0,
      low,
      // On the run the foot he throws from is not braced until it is under him.
      throwMove * (glove ? 1 : 1 - runs),
    )
    // The back foot has done its work as the ball leaves his hand, and as
    // he steps off first after a stretch. Let the front leg have his weight.
    const stepOff = !glove && split?.stepThrough ? ease(dt, up.times[0], up.times[0] + 0.05) : 0
    const pushed = glove ? 0 : throwMove * ease(release, -0.13, -0.03)
    const free = Math.max(1 - Math.min(1, held), airborne(ankle, heel), pushed)
    withinReach(hip, ankle, 0.443 * style.stature, free, Math.min(1, 2 * run.walk))
    // The back leg gives a little before the foot leaves the ground. Straight
    // up to the last moment, the knee would fold in a single frame.
    withinReach(hip, ankle, 0.435 * style.stature, pushed)
    // In the air it folds from nearly straight at a speed that a knee has. Throwing on the
    // run he goes off the toes of it, at its full length.
    trails(hip, ankle, 0.44 * style.stature, pushed * airborne(ankle, heel) * (1 - runs))
    // Nor is a leg quite straight that he has just taken off the ground to run.
    withinReach(hip, ankle, 0.432 * style.stature, airborne(ankle, heel) * (1 - Math.min(1, held)))
    // On his way up for a high throw off to a side his hips cannot come down over both
    // feet. The free one then lands no farther out than he can reach.
    if (glove && split?.stepThrough && weightShift?.now) withinReach(hip, ankle, 0.443 * style.stature, stance, 0.4)
    // His shoes stay where they were at the catch, the back one until it
    // steps off. At full stretch the shifting hips would drag them along.
    if (planted) {
      const from = planted[side > 0 ? 1 : 0]
      const pinned = glove ? 1 : 1 - ease(dt, 0.08, 0.2)
      ankle.x += (from.x - ankle.x) * pinned
      ankle.y += (from.y - ankle.y) * pinned
    }
    // Once he starts to step off he does not hold on to the bag with it.
    withinReach(hip, ankle, 0.443 * style.stature, stepOff)
    // Nor does a man who throws at a run hold on to the grass with the front one.
    if (glove && !stance) withinReach(hip, ankle, 0.443 * style.stature, throwMove * ease(release, 0.05, 0.12), 1)
    // Where his hips cannot go far enough over a planted foot, it gives way before the leg
    // gets longer than it is: after a dive he can step to his throw away from that foot.
    if (!weightShift?.probe) {
      ankle.z += lift
      withinReach(hip, ankle, 0.443 * style.stature, 1, 1)
      ankle.z -= lift
    }
    // The solver can pitch the toe down to fit a crouching shin. Keep
    // the whole sole of a swinging shoe off the dirt until it lands.
    // Only for a shoe that is where its stride put it: one held on a
    // plant, a base or a dive keeps the height that move gave it.
    const following = running * (1 - stance) * (1 - low) * (1 - throwMove) * (1 - (slide || 0))
    const strided = print ? step.ankle.clone().lerp(print.ankle, weight) : step.ankle
    const astray = ease(Math.hypot(ankle.x - strided.x - pulled.x, ankle.y - strided.y - pulled.y), 0.005, 0.05)
    const clear =
      (1 - astray) *
      (print
        ? lerp((step.clear ?? 0) * following, print.clear ?? 0, weight)
        : (step.clear ?? 0) * following)
    // On a long stride to the side, the lifted knee leads toward the target.
    const knock = glove ? side * 0.3 * throwMove * ease(ankle.clone().sub(hip).dot(across(hips)) * side, 0.35, 0.55) : 0
    const leg = legTarget(
      hip,
      ankle,
      toe,
      heel,
      hips,
      0.443 * style.stature,
      side * lerp(
        0.03 - 0.14 * run.walk * (1 - held) + 0.14 * catcher + (glove ? 0 : 0.184 * stretch),
        0.015,
        recover,
      ) - knock,
      clear,
      split?.stepThrough && !glove ? 1 - ease(dt, 0, 0.2) : 1,
    )
    if (actor.fielding) toeWithKnee(leg, following * ease(ankle.z, 0.1, 0.2))
    leg.lift = lift
    if (!glove && opened) leg.slack = EDGE * opened
    leg.grip = 1 - Math.max(pushed, stepOff)
    return leg
  }

  const stand = () => [legPose(-1, feet[0]), legPose(1, feet[1])]
  let legs = stand()
  // Lying or sliding on the ground he has no weight on his feet.
  if (weightShift?.probe)
    return overFeet(legs).clampLength(0, MAX_SHIFT_M).multiplyScalar(1 - (slide || 0))
  if (weightShift?.now?.lengthSq()) {
    pelvis.add(weightShift.now)
    neck.addScaledVector(weightShift.now, 0.8)
    // For a throw from high over his shoulder he stays tall as his hips
    // sink into the stride. The shoulder would drop out of reach otherwise.
    if (throwMove) {
      const above = ballAt(play.ball, event.throwAt).z - neck.z
      neck.z -= 0.8 * weightShift.now.z * throwMove * ease(above, 0.42 * style.stature, 0.52 * style.stature)
    }
    legs = stand()
  }
  neckFollows(pelvis, neck, style.stature, 0.56)
  if (longStretch && split?.stepThrough) {
    // His chest goes out until his arm reaches the ball.
    const out = event.point.clone().sub(shoulderAt(-throwingSide))
    const lack = out.length() - 0.67 * style.stature
    if (lack > 0) neck.add(out.setLength(1.15 * lack * ease(dt, -0.3, 0) * (1 - ease(dt, 0.06, 0.4)) * (1 - sitsUp)))
    // Nor does his back get shorter as his chest goes down to a low one: his hips give way.
    const least = neck.clone().sub(pelvis)
    const squeezed = Math.max(0, 0.475 * style.stature - least.length())
    pelvis.addScaledVector(least.normalize(), -squeezed)
    // His back does not get longer, so his hips go along.
    const spine = neck.clone().sub(pelvis)
    const over = spine.length() - 0.575 * style.stature
    if (over > 0) {
      spine.setLength(over)
      // Nor does the leg to the bag. On a long one that ankle is up on its toe there.
      const rear = legs[throwingSide > 0 ? 1 : 0]
      const onToe = 0.09 + TOE_RISE * ease(opened, 0, 0.5)
      const fromToe = rear.hip.clone().add(spine).sub(rear.ankle.clone().setZ(Math.max(rear.ankle.z, onToe)))
      const past = Math.max(0, fromToe.length() - LONGEST * style.stature)
      spine.addScaledVector(fromToe.normalize(), -past)
      // His hips do not go so far off his front foot that this leg gets longer. His chest comes down.
      const front = legs[throwingSide > 0 ? 0 : 1]
      const fromFront = front.hip.clone().add(spine).sub(front.ankle)
      const reach = Math.max(2.1 * front.length, front.hip.distanceTo(front.ankle))
      fromFront.setLength(Math.max(0, fromFront.length() - reach))
      spine.sub(fromFront)
      neck.sub(fromFront)
      pelvis.add(spine)
      for (const leg of legs) {
        leg.hip.add(spine)
        solveLeg(leg)
      }
      // With that leg at its full length his chest goes out no farther. The arm does the rest.
      if (past) {
        const back = neck.clone().sub(pelvis).clampLength(0, LONGEST_BACK * style.stature)
        neck.copy(pelvis).add(back)
      }
    }
  }
  if (weightShift?.body) return { pelvis, neck, chest, shoulder: shoulderAt(throwingSide) }
  if (!actor.fielding) for (const leg of legs) leg.runner = true
  // A rolled cleat can have its ankle above the bag but its studs off the edge.
  if (split?.stepThrough) legs[throwingSide > 0 ? 1 : 0].fitStuds = true
  const longArm = split?.stepThrough
    ? ease(event.stretchDistance, 1.2, 1.5) * ease(dt, -0.46, -0.2) * (1 - ease(dt, 0.2, 0.6)) : 0
  // He funnels a ground ball: the glove is down and open where the ball will be,
  // then both hands bring it in to his body, and up past the hip and ribs on his
  // throwing side to that shoulder.
  // With time an outfielder's hand goes a long way round, an infielder's a short one. For
  // that his hands part a tenth of a second sooner.
  const circle = throws && role > 2 && role < 7 ? ease(event.throwAt - event.at, 0.6, 0.85) : 0
  const parts = 0.1 * circle
  // With a long wait before the throw he holds the ball in the glove at his belt.
  const funnel = takenAt ? beside * ease(dt, -0.32, -0.16) * (1 - ease(release, -0.41 - parts, -0.165 - 1.6 * parts)) *
    (1 - ease(event.throwAt - event.at, 1, 1.45) * ease(dt, 0.45, 0.95)) : 0
  // The glove forearm crosses in front of that thigh and over it, not through it.
  function overThigh(at) {
    const { hip, knee } = legs[throwingSide > 0 ? 1 : 0]
    const thigh = knee.clone().sub(hip)
    const mid = at.clone().addScaledVector(across(heading), -throwingSide * 0.12 * style.stature)
    const near = hip.clone().addScaledVector(thigh, clamp(mid.clone().sub(hip).dot(thigh) / thigh.lengthSq(), 0, 1))
    const off = forward(heading).multiplyScalar(0.8).setZ(0.6)
    const short = 0.17 * style.stature - mid.sub(near).dot(off)
    return off.multiplyScalar(0.5 * (short + Math.hypot(short, 0.03)))
  }
  // His throwing arm through an overhand throw: `whip` is how much of it that is.
  // A catcher who throws from his crouch.
  const quick = throws && crouched ? 1 : 0
  // Turning a play on a base in little time he takes it straight to his ear, as a catcher does.
  const compact = Math.max(quick, himself ? 1 - ease(event.throwAt - event.touches.at(-1).at, 0.5, 0.75) : throws && turns ? 1 - ease(event.throwAt - event.at, 0.5, 0.75) : 0)
  // With the ball in his bare hand he has nothing to take it out of.
  const parted = event?.bare ? runs : 0
  const whips = throws ? himself ? ease(release, -0.34, -0.19) * (1 - ease(release, 0.24, 0.52)) : ease(release, lerp(-0.5, -0.6, long + 0.9 * circle), lerp(-0.24, -0.42, long + 0.9 * circle + 0.5 * quick + 0.5 * parted)) * ease(dt, 0, 0.12) * (1 - ease(release, 0.24, 0.52)) : 0
  const whip = lerp(whips, ease(release, -0.7, -0.48) * ease(dt, 0.05, 0.3) * (1 - ease(release, 0.4, 0.75)), soft)
  // The older hand path serves tosses, and the way back down after a throw.
  // Before an overhand throw the hand goes from the glove into the action.
  const eased = throwMove * (throws ? ease(release, -0.1, 0) : 1)
  function throwAction() {
    const hard = ease(ballAt(play.ball, event.throwAt + 0.04).distanceTo(releasePoint) / 0.04, 14, 33)
    const then = released(actor, event, base, weightShift?.atRelease ?? (() => ({ pelvis, neck, chest, shoulder: shoulderAt(throwingSide) })))
    const length = 0.343 * style.stature
    const short = (actor.id & 127) <= 6 ? 1 : 0
    const slot = short && !quick ? slotOf(releasePoint.z, style.stature) : 0
    const loads = ((actor.playerId ?? 4 * style.team) % 5 - 2) / 2
    const arm = (shoulder, pose) => ({ shoulder, spine: pose.neck.clone().sub(pose.pelvis), chest: pose.chest, side: throwingSide, length, soft, after: inside && !runs && !leaps ? effort : 0, own: loads, short, long, quick: compact, slot, high: short && !quick ? highArm(releasePoint.z - (leaps ? highest(releasePoint.z, style.stature) - 0.95 * style.stature : 0), style.stature) : 0, leaps, round: leaps ? 0 : circle, runs: leaps ? 0 : runs })
    const last = then.shoulder.clone()
    const own = shoulderAt(throwingSide)
    // The shoulder goes with the hand at the end of its reach.
    const far = releasePoint.clone().sub(last)
    far.setLength(clamp(far.length() - 1.92 * length, 0, 0.3))
    last.add(far)
    own.addScaledVector(far, release < 0 ? ease(release, -0.13, 0) : 1 - ease(release, 0.02, 0.16))
    return { shoulder: own, ...throwingArm(release, arm(own, { pelvis, neck, chest }), arm(last, then), releasePoint, hard) }
  }
  // And the arm with the glove.
  // After a pickup with the glove it stays at his chest until his hands part.
  const leads = himself ? ease(release, -0.36, -0.2) * (1 - ease(release, 0.26, 0.6)) : throws ? (runs && !parted && !leaps ? ease(release, -0.33, -0.15) : ease(release, lerp(-0.46, -0.56, long + 0.9 * circle + 0.8 * quick + parted), lerp(-0.26, -0.4, long + 0.9 * circle + 0.8 * quick + parted))) * ease(dt, 0, 0.12) * (1 - ease(release, 0.26, 0.6)) : 0
  const leading = lerp(leads, ease(release, -0.66, -0.46) * ease(dt, 0.05, 0.3) * (1 - ease(release, 0.3, 0.65)), soft)
  function leadAction(shoulder) {
    const hard = ease(ballAt(play.ball, event.throwAt + 0.04).distanceTo(releasePoint) / 0.04, 14, 33)
    return leadArm(release, { shoulder, spine: neck.clone().sub(pelvis), chest, side: -throwingSide, length: 0.343 * style.stature, soft, short: outfield ? 0 : 1, slot: outfield || quick ? 0 : slotOf(releasePoint.z, style.stature), runs: leaps ? 0 : runs, leaps }, hard, quick, turns ? 1 : 0)
  }
  // An underhand toss: how much of that swing it is, and the two hands.
  const swinging = swung * ease(release, -0.42, -0.26) * ease(dt, 0, 0.12) * (1 - ease(release, 0.4, 0.85))
  function tossHand(shoulder) {
    const then = released(actor, event, base, weightShift?.atRelease ?? (() => ({ pelvis, neck, chest, shoulder: shoulderAt(throwingSide) })))
    return pendulum(release, { shoulder, last: then.shoulder, ball: releasePoint, share: swings(event), firm: firm(event), aim: angle(event.target), side: throwingSide, stature: style.stature })
  }
  function tossGlove(side) {
    const [out, ahead, up] = curve(release, FLIP_GLOVE).map((a) => a * style.stature)
    return point(neck, angle(event.target), side * out, ahead, up)
  }
  function armPose(side) {
    const glove = side !== throwingSide
    const shoulder = shoulderAt(side)
    const action = whip && !glove ? throwAction() : null
    const lead = leading && glove ? leadAction(shoulder) : null
    const stroke = runningArm(shoulder, heading, side, run, style)
    if (!actor.fielding) return passThigh(stroke, legs[side > 0 ? 1 : 0], hips, side, style)
    const swing = motion * (1 - catcher)
    const hand = facing(neck, side * (0.287 - 0.065 * ready), 0.117 + 0.23 * ready - (glove ? 0.13 : 0.22) * hinge, -0.539).lerp(
      stroke.hand,
      swing,
    )
    // He swings his arms a little wide, so that a hand does not have to jump
    // out round the thigh each time it passes.
    hand.addScaledVector(across(heading), side * (glove ? 0.06 : 0.05) * swing)
    if (loose) {
      const shift = glove ? settleGlove : loose
      hand.addScaledVector(front, (glove ? -0.074 : -0.11) * shift)
      hand.addScaledVector(across(heading), side * (glove ? 0.048 : 0.012) * shift)
      hand.z -= (glove ? 0.081 : 0.043) * shift
    }
    // An infielder holds the open glove out beyond his knee, and the bare hand beside the
    // other one. A man who stays tall has both by his belt, with his elbows out.
    if (hinge && !outfield) {
      if (staysUp) hand.lerp(facing(neck, side * (glove ? 0.41 - 0.15 * (prep?.in ?? 0) : 0.15), glove ? 0.23 : 0.25, glove ? -0.39 : -0.36), Math.min(1, hinge / 0.3))
      else hand.addScaledVector(across(heading), side * (glove ? 0.1 : 0.02) * hinge).addScaledVector(front, (glove ? 0 : -0.1) * hinge)
    }
    if (prep?.together) hand.lerp(facing(neck, side * 0.07, 0.29, -0.33), prep.together)
    // The glove has more inertia than an empty hand. Keep the same
    // opposite-foot timing but shorten its stroke in open field. Give
    // the catch solver the whole arm well before it tracks the ball.
    if (glove && role > 2 && route) {
      const free = ease(t - first, 0.28, 0.56) * ease(run.speed, 1.1, 3.8) *
        (1 - Math.max(brace, field, hold, throwMove, slide)) *
        (event ? 1 - ease(dt, -1.2, -0.72) : 1)
      const carry = 0.19 + 0.055 * Math.sin(style.number)
      hand.lerp(facing(neck, side * 0.319, 0.098, -0.441), carry * free)
    }
    // Let the throwing hand pass the hip freely. The heavier, closed
    // glove stays just outside the thigh with a smaller arc.
    if (glove && returning) {
      hand.lerp(
        facing(shoulder, 0.122 * side, 0.091 + 0.08 * jog, -0.569 + 0.111 * jog),
        0.5 * returning,
      )
    } else if (returning) {
      const back = (1 - side * run.wristBeat) * 0.5
      // At a stroll let the arm hang from the shoulder, clear of
      // the two-handed ready pose that otherwise biases it forward.
      const stroll = motion * (1 - ease(speed, 0.75, 1.35))
      hand.addScaledVector(front, -returning * (0.163 * jog * back + 0.119 * stroll))
      hand.z -= 0.046 * returning * jog * back
    }
    // Carry the web ahead of the rising knee on the first step.
    if (glove && role > 2 && route) {
      const clear = ease(t - first, -0.314, -0.13) * (1 - ease(t - first, 0.163, 0.412))
      hand.addScaledVector(front, 0.098 * clear)
      hand.z += 0.089 * clear
    }
    // Unfold the glove in front of the near knee before the last
    // running arm stroke can lift it above the incoming grounder.
    if (scoop.approach) {
      // Both hands go out in front of him early, low and close together.
      const out = ease(dt, -0.78, -0.42) * low
      const ready = facing(neck, side * lerp(0.25, glove ? 0.1 : 0.17, out), lerp(glove ? 0.23 : 0.15, glove ? 0.4 : 0.3, out), glove ? -0.54 : -0.4)
      hand.lerp(ready, scoop.approach * (glove ? 0.89 : lerp(0.57, 0.8, out)))
    }
    // Bring the empty hand through before he bends, so it does not
    // have to cross the thigh on the way to a low ball.
    if (!glove && form && form.kind !== 'dive' && !event.bag && !event.tags?.length) {
      const bendDown = (1 - ease(form.height, 0.35, 1.04)) * ease(dt, -0.74, -0.42) * (1 - ease(dt, -0.1, 0.05))
      hand.lerp(facing(neck, side * 0.36, 0.2, -0.36), bendDown * (1 - scoop.approach))
    }
    // The glove is wider than a bare hand. Guide it past the
    // outside of the thigh before turning it toward a catch.
    const { hip, knee } = legs[side > 0 ? 1 : 0]
    const upper = knee.clone().sub(hip)
    const gap = hand.clone().sub(hip)
    gap.addScaledVector(upper, -clamp(gap.dot(upper) / upper.lengthSq(), 0, 1))
    const margin = lerp(glove ? 0.271 : 0.233, glove ? 0.21 : 0.165, swing) + 0.108 * (style.build - 1) - gap.length()
    const room = (margin + Math.hypot(margin, 0.025)) * 0.6
    hand.addScaledVector(across(hips), side * room)
    // He leans on his thighs just above the knees.
    if (prep?.knees) hand.lerp(knee.clone().lerp(hip, 0.17).addScaledVector(front, glove ? 0.1 : 0.06).add(new V(0, 0, 0.09)), prep.knees)
    if (catcher) {
      // Replays have no called location. Show a smaller, zone-limited
      // estimate before release, then track the full miss in flight.
      const show = ease(t, -2.1, -0.87)
      const shift = ease(t, 0, contact)
      const target = play.pitch?.call === 'Pickoff' ? 0 : 0.72 * show * (1 - shift)
      hand.lerp(
        glove
          ? facing(
              neck,
              -0.18 + 0.16 * show + clamp(pitchTarget.x, -0.21, 0.21) * (target + shift),
              // The chest lean moves the neck, not the target.
              0.38 + 0.125 * show - chestOver.forward,
              -0.47 +
                0.46 * show +
                chestOver.drop +
                clamp(pitchTarget.z - 1.05, -0.24, 0.135) * (target + shift),
            )
          : facing(pelvis, 0.28, 0, 0.016),
        catcher,
      )
    }
    if (signs?.weight) {
      const { weight, drop } = signs
      // Up beside his head, wide enough to see him from the outfield, then
      // together in front of his chest.
      const up = facing(neck, side * 0.37, 0.12, 0.45 * style.stature)
      const down = glove ? facing(neck, side * 0.2, 0.37, -0.15) : facing(neck, side * 0.17, 0.34, -0.2)
      // Both to the throwing shoulder, as if he was going to throw (cut-call.js).
      if (signs.fake) down.lerp(facing(neck, throwingSide * (glove ? 0.12 : 0.27), glove ? 0.27 : 0.2, -0.08), signs.fake)
      up.lerp(down, drop)
      if (signs.point && side === signs.side) {
        const way = pointing(signs.to, shoulders, side)
        up.lerp(shoulderAt(side).addScaledVector(forward(way), 0.54 * style.stature).setZ(neck.z), signs.point)
      }
      hand.lerp(up, weight)
      // Round the outside of the shoulder on the way up, and out in front of
      // the face on the way down.
      const rising = Math.sin(Math.PI * weight) * (1 - drop)
      hand.addScaledVector(across(heading), side * 0.12 * rising).addScaledVector(front, 0.12 * rising)
      hand.addScaledVector(front, 0.12 * Math.sin(Math.PI * drop) * weight)
    }
    if (target) {
      const up = glove ? facing(neck, side * 0.15, 0.42, -0.2) : facing(neck, side * 0.13, 0.36, -0.25)
      hand.lerp(up, target * (glove ? 1 : 0.85))
    }
    if (present) {
      // For a ball in the air over his shoulders the glove waits up beside his head, a little
      // under where the ball will come, and never in front of his face.
      const over = aloft(event)
      const height = clamp(event.height - neck.z - 0.14, -0.43, lerp(0.018, 0.2 * style.stature, over))
      const ready = glove
        // Before a long stretch the glove waits in front of his face.
        ? facing(neck, side * lerp(lerp(0.245, 0.27, over), 0.06, longArm), lerp(lerp(0.366, 0.3, over), 0.33, longArm), lerp(height, 0.09, longArm))
        : form?.kind === 'two'
          ? facing(neck, side * lerp(0.16, 0.2, over), lerp(0.33, 0.27, over), height - 0.05)
          : facing(neck, side * 0.181, 0.237, -0.271)
      const together = form?.kind === 'two' ? ease(dt, -0.68, -0.3) : 0.68 * ease(dt, -0.56, -0.33)
      hand.lerp(ready, present * (glove ? 1 : together))
    }
    if (field) {
      let target = pocket
      // Under a fly the glove is still on its way up when the ball comes into it.
      const rises = glove && lifts ? Math.min(field, lerp(field, ease(dt, -0.3, -0.012), lifts)) : field
      // Two hands on a ball he is square to. On the run or at full
      // reach the bare arm goes out the other way for balance.
      if (!glove) {
        if (form?.kind === 'two') target = coverHand(pocket, heading, side, low)
        else if (form?.kind === 'one' && !event.bag && !event.tags?.length)
          target = facing(neck, side * lerp(0.4, 0.42, form.backhand), lerp(0.06 + 0.16 * low, -0.7, form.backhand), lerp(-0.33, 0.24, form.backhand))
        else target = pocket.clone().lerp(facing(neck, 0.22 * side, 0.18, -0.23), 0.191 + 0.798 * (1 - low))
      }
      hand.lerp(target, rises)
    }
    // On a long stretch the free arm is out low to the side as he strides, and it
    // stays there until he comes off it.
    if (!glove && longArm) hand.lerp(facing(neck, 0.78 * side, -0.1, lerp(-0.32, -0.44, ease(dt, -0.3, 0.1))), longArm)
    if (leap && !glove) hand.lerp(facing(neck, side * 0.607, 0.151, -0.305), leap)
    if (exchange) hand.lerp(facing(neck, side * 0.069, 0.265, -0.19), exchange * (glove ? 0.59 : 1))
    if (hold) {
      // After a sliding stop the ball rises from knee to chest height
      // in one sample. Ease the arms through that change and brace with
      // the free hand. Only the pose is smoothed.
      const grasp = facing(ball, side * (glove ? 0.014 : 0.062), glove ? 0 : 0.038, -0.014)
      // Finish coming off a long stretch before bringing the glove
      // back to the first held sample at the centre of the bag. His belly is
      // ahead of his neck when he leans back to stop: the glove stays clear of both.
      if (event.bag) {
        const belly = pelvis.clone().lerp(neck, clamp((grasp.z - pelvis.z) / (neck.z - pelvis.z), 0, 1))
        const room = (from, least) => least - grasp.clone().sub(from).dot(front)
        grasp.addScaledVector(front, Math.max(0, room(neck, 0.24), room(belly, HOLD_ROOM_M)))
      }
      if (event.standing) grasp.z = event.holdAt ? ballAt(play.ball, event.holdAt).z - 0.014 : neck.z - 0.25
      else if (event.riseAt && t < event.riseAt + 0.17) {
        const up = ease(t, event.riseAt - 0.175, event.riseAt + 0.13)
        const lowBall = ballAt(play.ball, event.heldAt).z
        const highBall = ballAt(play.ball, event.riseAt).z
        grasp.z = lerp(lowBall, highBall, up) - 0.014
        if (!glove) grasp.lerp(facing(root, side * 0.404, -0.035, 0.118), slide)
      }
      // With nowhere to throw he brings the ball up to his belt as he rises. The
      // recording has it at the middle of his route from the first moment.
      const mine = freely && event.throwAt == null
      if (mine) grasp.copy(point(neck, chest, side * (glove ? 0.1 : 0.05), 0.33, -0.4 * style.stature))
      // On the run it goes along in front of his ribs, and comes a little with his arm.
      else if (runsWithIt)
        grasp.lerp(point(neck, chest, side * (glove ? 0.13 : 0.05), 0.32 * style.stature, -0.3 * style.stature).lerp(hand, glove && !tossed ? 0.5 : 0), runsWithIt)
      const up = mine ? ease(dt, 0.03, 0.3 + 0.22 * lowBall) : 1
      const cover = up * ease(dt, 0.06, 0.22) * (1 - 0.72 * pace * (1 - slide) * (1 - tossed)) * (1 - runsWithIt * (1 - tossed))
      hand.lerp(grasp, hold * (glove ? up : cover) * (1 - longArm))
    }
    if (scoop.gather) {
      // Both hands travel with the rib cage until they separate.
      // fieldingAt keeps the ball in the pocket through the handoff.
      const tuck = facing(neck, side * 0.056, 0.325, -0.205 - 0.085 * scoop.carry)
      hand.lerp(tuck, scoop.gather * (1 - (form?.backhand ?? 0)))
    }
    // Arc the web out in front of the face both up and down.
    if (glove && field) {
      if (high) {
        const lower = ease(dt, 0.014, 0.321)
        hand.addScaledVector(
          front,
          (0.74 + 1.28 * (1 - ease(dt, -0.349, -0.184))) * high * (1 - field) * (1 - hold) +
            0.193 * high * Math.sin(Math.PI * lower),
        )
      }
      // Route the web around the shoulder during the approach and
      // exchange. Preserve both the instant of the catch and any carry.
      const pass = ease(Math.abs(dt), 0.026, 0.115) * (1 - hold) * ease(field, 0, 0.19)
      const space = 1 - ease(hand.distanceTo(shoulder), 0.155, 0.346)
      const clear = neck.clone().sub(pelvis).cross(across(chest)).normalize()
      hand.addScaledVector(clear, 0.148 * space * pass)
    }
    // Give with the incoming ball as the elbow flexes. The ball is
    // attached to the web after contact. Gather it toward the ribs
    // before the transfer, even on a fly that ends the inning.
    if (receive && dt > 0) {
      if (glove) {
        hand.addScaledVector(front, -0.071 * cushion)
        hand.z -= 0.044 * cushion
      }
      const gather = event.terminal ? receive * ease(dt, 0.06, 0.46) :
        cushion * (glove ? 0 : 0.66)
      hand.lerp(facing(neck, side * 0.106, 0.322, -0.21), gather)
    }
    if (split?.stepThrough && glove && dt > 0) {
      const give = ease(dt, 0, 0.12) * (1 - ease(dt, 0.12, 0.33))
      hand.addScaledVector(front, -0.09 * give)
      hand.z -= 0.04 * give
    }
    // As he sits up his arms hang, with the glove low inside his front knee.
    if (sitsUp) hand.lerp(glove ? facing(neck, side * 0.1, 0.3, -0.52) : facing(neck, side * 0.26, 0.12, -0.52), sitsUp)
    if (recover) {
      const tuck = glove
        // Turned to the mound over open hips he keeps that elbow out of his side.
        ? point(neck, chest, side * (0.126 + 0.05 * Math.abs(reset)), 0.324, -0.23)
        : facing(neck, side * 0.236, 0.187, -0.415)
      hand.lerp(tuck, recover)
    }
    // On a low ball a little to one side, the shoulder of his empty hand
    // slides forward so the hand can still get down over the glove.
    if (!glove && field && form?.kind === 'two') {
      const down = hand.clone().sub(shoulder)
      const short = clamp(down.length() - 0.72 * style.stature, 0, 0.08)
      shoulder.addScaledVector(down.normalize(), short * field)
    }
    // Stretched out from the bag he has no more to give in the legs or
    // the trunk. A short man slides the shoulder blade out after the glove.
    if (glove && field && split) {
      const out = hand.clone().sub(shoulder)
      const short = clamp(out.length() - 0.72 * style.stature, 0, 0.08)
      shoulder.addScaledVector(out.normalize(), short * field)
    }
    if (field || slide || hold) {
      const reach = hand
        .clone()
        .sub(shoulder)
        .clampLength(
          0,
          (0.72 - 0.037 * slide * ease(-dt, 0.013, 0.076)) * style.stature,
        )
      hand.copy(shoulder).add(reach)
    }
    // On the way back from a full reach, fold the elbow before the
    // hand crosses the chest. At full extension even a small change
    // in reach can otherwise bend the elbow by 45° in one frame.
    if (
      event?.heldAt != null &&
      dt > 0 &&
      dt < 0.34 &&
      !event.riseAt &&
      !event.terminal &&
      !event.bag
    ) {
      const over = ease(event.height, 1.45, 2.2)
      const scoop =
        ease(dt, 0.033 * over, 0.202 + 0.085 * over) *
        (1 - ease(dt, 0.173 + 0.097 * over, 0.257 + 0.083 * over)) *
        (glove ? 1 : gatherLow)
      if (scoop) {
        const direction = hand.clone().sub(shoulder)
        const distance = direction.length()
        const limit = (0.721 - 0.359 * scoop) * style.stature
        const excess = distance - limit
        const radius = distance - 0.5 * (excess + Math.hypot(excess, 0.061 * scoop))
        hand.copy(shoulder).add(direction.setLength(radius))
      }
    }
    if (fly) {
      const S = style.stature
      if (glove) {
        const share = gloveShare(fly, dt, release)
        if (share) hand.lerp(facing(neck, ...at3(gloveAt(fly, dt, fly.from), side, S)), share)
        // He has it up beside his head before he reaches for a high one.
        const ready = fly.high * (1 - fly.over) * ease(dt, -0.52 - 0.12 * fly.run, -0.27 - 0.12 * fly.run) * (1 - ease(dt, -0.24, -0.03))
        if (ready) hand.lerp(facing(neck, side * 0.36 * S, 0.14 * S, 0.2 * S), 0.85 * ready)
        // Running at a low one he has it out in front, and runs up to it.
        const out = fly.low * ease(-dt, 0, 0.13) * (1 - ease(-dt, 0.3, 0.55)) * S
        if (out) hand.addScaledVector(front, 0.3 * out).z += 0.14 * out
      } else hand.lerp(facing(shoulder, ...at3(bareAt(fly, dt), side, S)), bareShare(fly, dt, release))
      hand.sub(shoulder).clampLength(0, 0.72 * S).add(shoulder)
    }
    if (throwMove || whip) {
      const aim = (x, y, z) => point(neck, heading, side * x, y, z)
      const coil = (x, y, z) => point(neck, chest, side * x, y, z - 0.055 * squat * x)
      const tuck = ease(release, -0.161, 0.051)
      const early = outfield ? 1 - ease(release, -0.347, -0.166) : 0
      // Carry the toss arc with the moving base of support. The
      // displacement is exactly zero at the release knot.
      const anchor = flip
        ? releasePoint.clone().add(root).sub(poseAt(actor.track, event.throwAt).position)
        : releasePoint
      const driveThrough = !flip && role > 2 && !event.bag && !event.touches?.length &&
        !event.tags?.length && !event.diving && !event.riseAt
        ? ease(event.throwAt - event.at, 0.42, 0.62) * (1 - ease(speed, 0.75, 3.92)) : 0
      const target = glove
        // For a toss it gets out of the way, so that the other man sees the ball.
        ? flip ? aim(0.24, 0.12, -0.6) : aim(
            -0.08 + 0.366 * tuck,
            0.58 + 0.084 * early - 0.444 * tuck + 0.2 * long * (1 - tuck),
            -0.08 + 0.099 * early - 0.201 * tuck,
          )
        : throwPath(release, anchor, aim, coil, flip, outfield, style.stature, driveThrough, sideOn)
      // Fold the lead elbow into the ribs as the throwing elbow
      // comes through. Then let the glove drop past the belt as the
      // back foot steps through. The throwing hand owns release.
      if (glove && !flip && role > 2 && !event.diving && !event.tags?.length) {
        const pull = ease(release, -0.21, -0.027) * (1 - ease(release, 0.086, 0.295))
        const drop = ease(release, 0.066, 0.31)
        target.addScaledVector(front, -0.053 * pull)
        target.z += 0.117 * pull - 0.132 * drop
        target.addScaledVector(across(heading), side * (0.069 * drop - 0.024 * pull))
      }
      hand.lerp(target, glove ? throwMove : eased)
      if (action) {
        shoulder.lerp(action.shoulder, whip)
        hand.lerp(action.hand, whip)
        // Down past the hip and back, not straight across the shoulder.
        hand.z -= 0.15 * style.stature * Math.sin(Math.PI * whip)
        if (whip < 1) hand.sub(shoulder).clampLength(0, 0.69 * style.stature).add(shoulder)
      }
      if (lead) hand.lerp(lead.hand, leading)
      if (swung) hand.lerp(glove ? tossGlove(side) : tossHand(shoulder), swinging)
    }
    const plain = glove ? 0 : eased * (1 - whip)
    if (plain) {
      const reach = hand.clone().sub(shoulder)
      const extend = 0.1 * ease(reach.length(), 0.7, 0.92)
      shoulder.addScaledVector(reach.normalize(), extend * plain)
    }
    // Straighten through release. An interpolated hand path alone
    // can go slack between two keys and bend the elbow a second time.
    // Both correction weights vanish at the recorded release.
    if (plain && !flip) {
      const load = ease(release, -0.094, -0.046) * (1 - ease(release, -0.021, 0))
      const whip = ease(release, 0, 0.013) * (1 - ease(release, 0.037, 0.093))
      const cap = shoulderCap({ pelvis, neck }, { shoulder })
      const span = hand.clone().sub(cap)
      const radius =
        0.434 +
        0.251 * ease(release, -0.085, 0.006) +
        0.027 * ease(release, 0, 0.023) -
        0.059 * ease(release, 0.021, 0.071)
      hand.lerp(cap.add(span.setLength(radius * style.stature)), (load + whip) * plain)
    }
    // During a low fielding crouch the knees rise ahead of the pelvis.
    // Keep both hands in front of the thighs/shins (never dragging back
    // behind the legs on approach or recovery) while leaving the exact
    // pickup and release points untouched. Gate by hand height relative
    // to the knee so elbows relax naturally as soon as the hands rise.
    const leg = legs[side > 0 ? 1 : 0]
    // The elbow comes back round slowly as the hands rise to his chest.
    const lowHand = lerp(1 - ease(hand.z - leg.knee.z, 0.12, 0.58), 1, 0.8 * ease(dt, -0.02, 0.03) * (1 - ease(dt, 0.1, 0.4)))
    const lowGrounder =
      actor.fielding && !catcher && !crouched && event && !event.riseAt && !event.bag && !event.tags?.length
        ? 1 - ease(event.height, 0.85, 1.35)
        : 0
    const crouch =
      lowGrounder *
      lowHand *
      (1 - ease(release, -0.32, -0.1)) *
      ease(dt, -0.52, -0.28) *
      (1 - ease(dt, 0.18, 0.44)) *
      (glove ? 1 : 1 - (form?.backhand ?? 0)) *
      // Bent over a low fly on the run, his arms swing past the outside of his legs.
      (1 - (fly?.low ?? 0) * ease(dt, 0, 0.06))
    const fwdH = forward(hips)
    const latH = across(hips)
    if (crouch) {
      const handClear = crouch * (1 - hold) * ease(Math.abs(dt), 0.015, 0.09)
      if (handClear) {
        for (const [isShin, a, b] of [
          [false, leg.hip, leg.knee],
          [true, leg.knee, leg.ankle],
        ]) {
          const seg = b.clone().sub(a)
          const near = a
            .clone()
            .addScaledVector(seg, clamp(hand.clone().sub(a).dot(seg) / seg.lengthSq(), 0, 1))
          const delta = hand.clone().sub(near)
          // Guide a thigh-close hand forward in front of the knee, and a
          // shin-close hand into the open lane between the wide knees/ankles.
          const ahead = isShin
            ? fwdH.clone().multiplyScalar(0.55).addScaledVector(latH, -side * 0.85).normalize()
            : fwdH.clone().addScaledVector(latH, -side * 0.35).normalize()
          const along = delta.dot(ahead)
          const perp = delta.clone().addScaledVector(ahead, -along).length()
          const radius = (glove ? (isShin ? 0.22 : 0.205) : isShin ? 0.19 : 0.185) * style.build
          // The farther behind the leg the hand is, the sooner it starts round.
          const behind = Math.max(0, -along)
          const lateralWeight = 1 - ease(perp, radius * 0.75, radius * 1.9 + 1.2 * behind)
          const margin = radius - along
          const push = (margin + Math.hypot(margin, 0.025)) * 0.5 * handClear * lateralWeight
          if (push > 0) {
            hand.addScaledVector(ahead, push)
            const span = hand.clone().sub(shoulder).clampLength(0, 0.72 * style.stature)
            hand.copy(shoulder).add(span)
          }
        }
      }
    }
    if (funnel) {
      // The bare hand is beside the glove, so that both arms are long and make a
      // triangle from his shoulders to the ball.
      const catching = glove ? takenAt.clone() : facing(takenAt, side * lerp(0.085, 0.02, ease(dt, 0, 0.08)), lerp(0.035, 0.06, ease(dt, 0, 0.08)), lerp(0.075, 0.09, ease(dt, 0, 0.08)))
      catching.z += 0.9 * Math.max(0, -dt)
      // Without a stop, for as long as he has until the hands part.
      const up = ease(dt, 0.1, Math.max(0.3, dt - release - 0.38 - parts))
      const body = facing(neck, throwingSide * lerp(0.31, 0.2, up), lerp(-0.2, 0.08, up), lerp(-0.35, -0.2, up))
      body.add(overThigh(body)).add(facing(new V(), side * 0.056, 0, 0))
      const way = catching.lerp(body, ease(dt, 0.01, 0.2)).sub(shoulder).clampLength(0, 0.72 * style.stature).add(shoulder)
      // On a backhand the bare hand stays behind him until he has the ball.
      hand.lerp(way, glove ? funnel : funnel * (1 - (form?.backhand ?? 0) * (1 - ease(dt, 0.1, 0.34))))
    }
    if (!glove && turnTwo) {
      // Bent over the feed he has the bare hand out ahead of his ribs until the ball is there.
      const ribs = pelvis.clone().lerp(neck, clamp((hand.z - pelvis.z) / (neck.z - pelvis.z), 0, 1))
      const short = 0.2 * style.stature - hand.clone().sub(ribs).dot(front)
      hand.addScaledVector(front, (short + Math.hypot(short, 0.03)) * 0.5 * turnTwo)
      hand.sub(shoulder).clampLength(0, 0.72 * style.stature).add(shoulder)
    }
    const pole = facing(new V(), side * lerp(0.86, 0.3, funnel), -0.75, -1)
    // The elbow of the bare arm goes up and out as the ball comes to his hip, so
    // that the hand is on top of the ball, ready to take it out of the glove. The
    // other forearm lies across his belly.
    const elbowUp = funnel * ease(dt, 0.05, 0.22)
    // Let go of the running stroke before the hands come up together.
    const raise = !glove && form?.kind === 'two' ? ease(dt, -0.78, -0.45) * (1 - ease(dt, 0.2, 0.5)) : 0
    const free = swing * (1 - field) * (1 - hold) * (1 - throwMove) * (1 - raise) * (1 - target)
    if (free) {
      const running = stroke.elbow.clone().sub(shoulder.clone().lerp(stroke.hand, 0.5))
      pole.lerp(running.setLength(1.51), free)
    }
    if (!glove && form?.kind === 'two') pole.lerp(facing(new V(), side * 0.6, 0.15, -1), lifts * field * (1 - throwMove))
    if (glove) {
      pole.lerp(
        facing(new V(), side * 1.28, -0.32 * high - 0.15, -0.59),
        field * (1 - 0.81 * high * ease(dt, 0.024, 0.19)),
      )
      // With both hands up over his cap his elbows are down in front of his shoulders, not out by his ears.
      if (!fly) pole.lerp(facing(new V(), side * 0.6, 0.15, -1), lifts * field * (1 - throwMove))
      // Under a fly his elbow is below the glove, not out to the side of it.
      // Down from over his head it bends out to his side and ahead, not behind his face.
      const above = (fly?.high ?? 0) * ease(hand.z - shoulder.z, 0.1, 0.4)
      // For one a little over his cap the arm is bent, with the elbow out at the height of his shoulder.
      // On the way up and down the elbow is under the glove.
      const bent = fly ? fly.up * (1 - fly.high) * (1 - fly.run) * ease(dt, -0.22, -0.04) * (1 - ease(dt, 0.04, 0.25)) : 0
      if (fly) pole.lerp(facing(new V(), side * lerp(lerp(0.45, 1, bent), 1, above), lerp(lerp(-0.2, 0.05, bent), 0.5, above), lerp(lerp(-1, -0.5, bent), -0.4, above)), ease(dt, -0.75, -0.45) * (1 - ease(dt, fly.end, fly.end + 0.3)) * (1 - throwMove))
      // Far across his body, the elbow hangs under the arm, clear of his chin.
      pole.lerp(facing(new V(), 0, 0.3, -1), Math.min(1, shoulderFront / 0.15) * (1 - above))
    } else if (flip) {
      const through = ease(release, -0.145, 0.008)
      const enter = 1 - ease(release, 0.4, 0.75)
      const pendulum = facing(new V(), side * (0.59 - 0.56 * through), -1.18, -0.6 - 0.8 * through)
      pole.lerp(pendulum, throwMove * enter)
    } else if (throwMove || whip) {
      // Keep the pole with the rib cage while turning. Drive the
      // elbow first, then straighten, pronate and finish across the body.
      const dir = (out, toward, up) => point(new V(), chest, side * out, toward, up)
      const drive = path(release - 0.18 * lag * (1 - ease(release, -0.18, -0.105)), [
        [-0.375, dir(0.91, -0.917, -1.025)],
        [-0.256, dir(0.931, -0.797, -0.885)],
        [-0.211, dir(0.717, -0.775, -0.991)],
        [-0.171, dir(0.651, -0.352, -1.11)],
        [-0.137, dir(0.493, 0.592, -0.969)],
        [-0.097, dir(0.37, 1.27, -0.445)],
        [-0.059, dir(0.42, 1.273, -0.054)],
        [-0.018, dir(0.845, 1.07, -0.086)],
        [0.042, dir(1.156, 0.568, -0.468)],
        [0.143, dir(0.659, -0.984, -1.04)],
        [0.247, dir(0.104, -0.925, -0.928)],
      ])
      pole.lerp(drive, eased)
      if (action) pole.normalize().lerp(action.pole.normalize(), whip)
    }
    if (lead) pole.normalize().lerp(lead.pole.normalize(), leading)
    if (elbowUp) pole.normalize().lerp(facing(new V(), side, glove ? -0.3 : -0.4, glove ? 0.1 : 0.35).normalize(), elbowUp)
    // The loose arm bends back at the elbow, not out like a wing.
    if (fly && !glove) pole.lerp(facing(new V(), side * 0.25, -1.3, -0.35), bareShare(fly, dt, release) * (1 - throwMove))
    if (recover) pole.lerp(facing(new V(), side * 0.29, -0.82, -1.1), recover)
    // Keep a full forearm even when folding the glove to the chest.
    const axis = hand.clone().sub(shoulder).normalize()
    pole.addScaledVector(axis, -axis.dot(pole)).normalize()
    if (lowGrounder && Math.abs(dt) < 0.55) {
      // Swing the elbow pole smoothly forward around the outside of the arm
      // without any atan2 branch cut or zero-crossing antipode flip. Fade out
      // as the arm rises toward horizontal so the elbow stays below shoulder.
      const out = latH.clone().multiplyScalar(side)
      const rotateToward = (current, target, weight) => {
        if (weight <= 0) return current
        const tProj = target.clone().addScaledVector(axis, -axis.dot(target))
        const tLen = tProj.length()
        if (tLen < 1e-4) return current
        tProj.divideScalar(tLen)
        const w = weight * Math.min(1, tLen * 2)
        const blended = current
          .clone()
          .lerp(tProj, w)
          .addScaledVector(out, 0.4 * Math.sin(Math.PI * w))
        blended.addScaledVector(axis, -axis.dot(blended))
        return blended.lengthSq() > 1e-6 ? blended.normalize() : current
      }
      const downward = ease(-axis.z, 0.2, 0.9)
      const frontPole = fwdH.clone().multiplyScalar(0.6).addScaledVector(latH, 0.8 * side)
      // The empty hand drops past the knee in a few frames as he bends on the
      // run. Its elbow takes longer to come round the arm.
      const bend = glove ? 1 : ease(dt, -0.34, -0.12)
      // A bare hand held out for balance keeps its elbow behind it.
      const both = glove || form?.kind === 'two' ? 1 : 0
      const turned = lowGrounder * ease(dt, -0.55, -0.12) * (1 - ease(dt, 0.08, 0.5)) * (1 - ease(release, -0.4, -0.1))
      const w = (1 - elbowUp) * both * turned * bend * downward * (flip ? 1 - ease(release, -0.25, -0.1) : 1)
      pole.copy(rotateToward(pole, frontPole, w))
    }
    // Scooping on the run, the near knee drives up past the glove arm as the
    // hands leave the ground. Keep that elbow tucked inside the knee.
    if (glove && lowGrounder) {
      const passing =
        lowGrounder *
        ease(dt, -0.02, 0.07) *
        (1 - ease(dt, 0.08, 0.3)) *
        ease(leg.knee.z - leg.hip.z, -0.3, 0.1) * (1 - elbowUp)
      const inside = latH.clone().multiplyScalar(-side)
      inside.addScaledVector(axis, -axis.dot(inside))
      // As the hand crosses the chest the arm points inside by itself.
      const tuck = passing * ease(inside.length(), 0.35, 0.9)
      if (tuck) {
        inside.normalize()
        // Turn by a share of the angle, always round the front of the arm,
        // so that the elbow never flips behind it on the way back out.
        const front = axis.clone().cross(inside)
        if (front.dot(fwdH) < 0) front.negate()
        let turn = Math.atan2(pole.dot(front), pole.dot(inside))
        if (turn < -Math.PI / 2) turn += 2 * Math.PI
        turn *= 1 - 0.5 * tuck * (1 - ease(Math.abs(turn - Math.PI / 2), 0.6 * Math.PI, Math.PI))
        pole.copy(inside).multiplyScalar(Math.cos(turn)).addScaledVector(front, Math.sin(turn))
      }
    }
    const open = lerp(
      lerp(0.37 + 0.54 * low, stroke.open, free),
      ease(release, -0.009, 0.089),
      Math.max(hold, throwMove),
    )
    const arm = { shoulder, hand, open, elbow: joint(shoulder, hand, pole, 0.343 * style.stature) }
    if (!glove && lowGrounder) {
      const share = lowGrounder * ease(dt, -0.6, -0.4) * (1 - ease(dt, 0.35, 0.6)) * (1 - ease(release, -0.4, -0.25))
      if (share) roundLeg(arm, leg, hips, side, 0.343 * style.stature, share, event.at === t ? 0 : ease(Math.abs(dt), 0, 0.06) * (1 - hold) * (1 - funnel))
    }
    if (throwMove && !glove && !flip) {
      arm.followThrough = finish
      arm.ballGrip = throwMove * (1 - spring(release, 0, 0.146))
      arm.thumbLift = 0.214 * ease(release, -0.045, -0.01) * (1 - ease(release, 0, 0.051))
      arm.roll =
        throwMove *
        (0.12 + 0.977 * ease(release, -0.15, 0.011) - 1.097 * ease(release, 0.042, 0.275))
      arm.hinge =
        throwMove *
        (0.461 - 0.761 * ease(release, -0.003, 0.068) + 0.3 * ease(release, 0.09, 0.231))
      if (long) {
        // His hand is on top of the ball as it goes down and back: the palm is to
        // the rear, and stays there until the forearm comes up.
        const over = long * ease(release, -0.52, -0.4) * (1 - ease(release, -0.29, -0.19))
        arm.roll += 0.85 * over
        // The wrist is bent back the most when he is turned the most.
        arm.hinge += long * 0.28 * ease(release, -0.27, -0.2) * (1 - ease(release, -0.17, -0.1)) - 0.4 * over
      }
    }
    // Waiting for the pitch he has the bare hand loosely closed.
    if (!glove && hinge) arm.open ??= 0.35 - 0.2 * hinge
    if (flip && throwMove && !glove) {
      // Turn the palm up and uncurl the throwing fingers as the
      // forearm comes through below belt height.
      arm.ballGrip = throwMove * (1 - ease(release, 0, 0.138))
      arm.roll = (-Math.PI / 2) * throwMove * (1 - ease(release, 0.35, 0.7))
      arm.hinge = -0.368 * throwMove * (1 - ease(release, 0.057, 0.18))
    }
    return arm
  }

  // Roll the web in toward the throwing hand after the catch. Open it
  // toward the flight before closing, including on the left-handed throw.
  const glove = {
    angle: heading,
    roll: gloveRoll(catcher, hold) + 0.25 * settleGlove + 0.58 * returning,
    hinge: 0.09 + 0.83 * catcher + 0.419 * hold + 0.21 * returning,
    deviation: 0,
    ...(leading ? { roll: -0.7 * leading, hinge: -0.5 * leading * ease(release, -0.17, -0.06) } : {}),
    weight: ease(dt, -0.42, -0.045) * (1 - ease(dt, 0.022 + 0.13 * longArm, 0.347 + 0.13 * longArm)),
    close: event?.reachOnly
      ? 0
      : Math.max(
          0.69 * secured,
          ease(dt, -0.012, 0.071) * (event?.terminal ? 1 : 1 - ease(dt, 0.29, 0.61)),
        ),
  }
  const pose = {
    mirror: 1,
    gloveArm: actor.fielding ? (throwingSide > 0 ? 0 : 1) : undefined,
    glove,
    pelvis,
    neck,
    hips,
    stride: run.stride,
    hipPitch: run.hipPitch + 0.17 * scoop.carry + 0.14 * fold,
    chest,
    // Until the ball goes his face is turned a little to the side his chest is on.
    head: leading ? head - throwingSide * 0.24 * leading * (1 - ease(release, -0.03, 0.08)) * (1 - runs) : head,
    look: look - 0.45 * lowered,
    // His head goes over to the glove side, out of the way of the arm that comes through.
    tip: leading ? -throwingSide * 0.48 * leading * ease(release, -0.13, -0.02) * (1 - ease(release, 0.08, 0.28)) : 0,
    arms: [armPose(-1), armPose(1)],
    legs,
    funnel,
  }
  if (event?.pickoff) {
    if (setHold) {
      holdSet(play, actor, t, style, pose, setHold)
      // His eyes find the base before his shoulders get there.
      if (t > 0) {
        const eyes = lerp(inSet.head, event.pickoff.aim, ease(t, 0, 0.45 * event.throwAt))
        pose.head = chest + clamp(eyes - chest, -NECK_TURN, NECK_TURN)
      }
    }
    // The ball is in his hand until the throw, on the mound's slope too.
    pose.releaseAt = event.throwAt
    if (t < event.throwAt) pose.heldBall = pose.arms[throwingSide > 0 ? 1 : 0].hand
    return pose
  }
  // With nothing to field and nowhere to go he holds his finish, then walks
  // back up the mound before the catcher's throw reaches him.
  const stay = role === 1 && !(route?.start < HOME_S + 0.3) && !(event?.at < HOME_S)
  const bent = role === 1 && !stay ? staysBent(event, contact) : 0
  // With more than one step to go to the side he brings that foot down at once and runs.
  const oneStep = bent > 0.5 && steps?.pickup &&
    Math.abs(poseAt(actor.track, event.at).position.x - poseAt(actor.track, 0.5).position.x) < 0.6
  const oneLeg = oneStep ? freeLeg(event.at, steps, throwingSide) : null
  const leaves = stay ? ease(t, 0.75, 1.25) : ease(t, 0.38, 1.04)
  const pitch = role === 1 ? (1 - (oneLeg ? ease(t, oneLeg.lands - 0.24, oneLeg.over) : leaves)) * (1 - faceBall) : 0
  // His feet and his hips finish their way back also when he already turns to a ball.
  const stepping = role === 1 && t > 0 && t < (oneLeg ? Math.max(oneLeg.follows, oneLeg.over) : 1.04)
  return pitch || stepping || (stay && t < HOME_S)
    ? delivery(play, actor, t, style, pose, pitch, {
        resetAt,
        hurry,
        fieldTurn: offMound ? opening : 0,
        stay,
        bent,
        oneLeg,
      })
    : pose
}
