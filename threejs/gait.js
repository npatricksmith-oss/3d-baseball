// All step times come from the immutable root track. A seek chooses the
// same support foot even when the viewer skips a whole stride.
import {
  across,
  bagDistance,
  bagOffset,
  clamp,
  course,
  ease,
  forward,
  lerp,
  point,
  stepTurn,
  turn,
} from './motion.js'
import { HIP_HALF, soleHeight, studShift } from './legs.js'
import { cleatRise } from './cleat.js'
import { TAG_UP } from './tag-up.js'
import { locomotion } from './locomotion.js'
import { phaseLag, weightShift } from './kinetics.js'
import { bounce, strideBody, swingShoe } from './stride.js'
import { pastBases, withoutReturn } from './past-base.js'
import { approachTrack, groundDistance, poseAt } from './tracks.js'

// One step is pi radians. Lead with the belt, then reverse the chest
// and upper arms in turn. Delay most at the ends of the stroke so the
// elbows still pass the hips when the legs cross. Keep the wrist trailing.
function stroke(angle, run, beat, freeSwing = 0) {
  const hipBeat = Math.cos(angle)
  // Compress the chain into the current half-stride. At sprint cadence
  // there is only time for part of a throwing windup's separation.
  const lag = Math.PI * Math.min(0.32, phaseLag() / beat)
  // Let a runner's hand trail longer at each reversal, but recover
  // before the feet cross. Keep the glove on its pickup schedule.
  const delay = lag * run * hipBeat ** 2
  const wristLag = lag * (0.24 + 0.2 * freeSwing * hipBeat ** 2)
  return {
    hipBeat,
    chestBeat: Math.cos(angle - 0.25 * delay),
    shoulderBeat: Math.cos(angle - 0.34 * delay),
    swing: Math.cos(angle - 0.44 * delay),
    wristBeat: Math.cos(angle - 0.44 * delay - wristLag),
  }
}

// How far the heel comes up (rad) as a man standing by a bag starts his next step.
const HEEL_ROLL = 0.14
// Beside a base the toe must also stay clear of its edge as the heel comes up this far.
const ROLLS_OFF = [HEEL_ROLL, 0.3, 0.45]

// A runner who has stopped on a base keeps the foot that is on it where it came
// down (#247), if the print of his next step there is this near (m) and turned no
// more than this (rad), and his other shoe leaves it this much room (m).
const KEEP_NEAR = 0.45
const KEEP_TURN = 0.35
const KEEP_APART = 0.24
// How far his body turns over a foot on the base before he turns the shoe, rad.
const TURNS_OVER = 0.8

const schedules = new WeakMap()
const prints = new WeakMap()

// More time over the support leg at walking speed. Smoothly shorten
// the step on the way into a jog, or a quick change of direction.
const walking = (speed) => 1 - ease(speed, 1.54, 2.59)

// A hitter who has run through first can walk back briskly. Once he
// has turned toward the bag, keep the longer support and rolling heel
// until he actually breaks into a jog. Keep the sprint and pivot clock.
function walkWeight(speed, track, at, box, base) {
  if (!box || speed <= 1.54 || speed >= 2.64) return walking(speed)
  const along = t => {
    const p = poseAt(track, t).position
    return (p.x + p.y) / Math.SQRT2
  }
  const here = along(at)
  const returning = ease(here - base, 0.2, 0.75) * ease(here - along(at + 0.16), 0.06, 0.21)
  return lerp(walking(speed), 1 - ease(speed, 2.19, 2.64), returning)
}

// On either side of the ball, settle into the same stride between
// the first hard push and the braking steps.
const runningStride = (speed, drive) =>
  ease(speed, 3.4, 4.8) * (1 - ease(Math.abs(drive), 0.25, 0.85))
// The lean of a trot is complete a little sooner: the long steps of a steady
// jog swing the hips farther over the feet, forward and back.
const trotStride = (speed, drive) =>
  ease(speed, 3.4, 4.5) * (1 - ease(Math.abs(drive), 0.25, 0.85))

// Seconds from one landing to the next at a steady run, by speed in m/s:
// 1.27, 1.31 and 1.47 strides a second at 2.06, 3.48 and 5.03 m/s, two
// steps to a stride (Dorn, Schache & Pandy 2012, J Exp Biol 215:1944;
// Schache et al. 2014, JOSPT 44:813, figure 1). A man jogging covers the
// ground with longer steps, not quicker ones. Someone gaining or losing
// speed or turning keeps his quicker feet. At full speed players on film take
// 0.21 to 0.24 s for a step (MOTION-REFERENCES.md, "Runners beside real players").
const BEATS = [[2.06, 0.394], [3.48, 0.382], [5.03, 0.34], [7, 0.27], [9, 0.222]]
const QUICKEST = 0.222
export function steadyBeat(speed) {
  const i = clamp(BEATS.findIndex(([at]) => speed < at), 1, BEATS.length - 1)
  const [a, b] = speed >= BEATS.at(-1)[0] ? [BEATS.at(-1), BEATS.at(-1)] : [BEATS[i - 1], BEATS[i]]
  return lerp(a[1], b[1], clamp((speed - a[0]) / (b[0] - a[0] || 1), 0, 1))
}
function steadyRun(track, t, speed) {
  const change = Math.max(
    Math.abs(speedAt(track, t + 0.5) - speed),
    Math.abs(speed - speedAt(track, t - 0.25)),
  )
  return ease(speed, 2.1, 3) * (1 - ease(change, 0.25, 0.9))
}

function speedAt(track, t) {
  const before = poseAt(track, t - 0.102).position
  return before.sub(poseAt(track, t + 0.102).position).setZ(0).length() / 0.204
}

// Fit a support interval over each bag the runner actually crosses.
// When rounding a base (turning past it), choose the inside foot so the
// runner plants his inside cleat on the bag and drives into the next line.
// Spread the time correction over several strides without moving the root.
function timeBagSteps(track, steps, base, mirror, rightFirst) {
  const d = base / Math.SQRT2
  const turns = []
  for (const [x, y] of [
    [d, d],
    [0, 2 * d],
    [-d, d],
    [0, 0],
  ]) {
    let best = null
    for (let i = 1; i < track.length; i++) {
      const [start, a] = track[i - 1]
      const [end, b] = track[i]
      const dx = b[0] - a[0],
        dy = b[1] - a[1]
      const length2 = dx * dx + dy * dy
      if (length2 < 0.0001 || end <= start) continue
      const u = ((x - a[0]) * dx + (y - a[1]) * dy) / length2
      if (u < -0.0001 || u > 1.0001) continue
      const distance = Math.hypot(a[0] + u * dx - x, a[1] + u * dy - y)
      if (distance > 0.28) continue
      const at = lerp(start, end, u)
      const speed = Math.max(speedAt(track, at), speedAt(track, at - 0.1))
      if (speed < 1.8) continue
      if (!best || distance < best.distance) best = { at, distance, speed }
    }
    if (!best) continue
    const { at, distance, speed } = best
    const plant = at - 0.36 / speed
    // Detect whether the runner is rounding this base (curved turn through the bag).
    const before = course(track, at - 0.45, 0.486)?.heading
    const after = course(track, at + 0.45, 0.486)?.heading
    const turnDelta =
      before != null && after != null && speedAt(track, at + 0.25) > 1.5
        ? turn(before, after, 1) - before
        : 0
    let wantParity = null
    if (Math.abs(turnDelta) > 0.25) {
      const insideSide = Math.sign(turnDelta) * mirror
      wantParity = Number(rightFirst ? insideSide < 0 : insideSide > 0)
    }
    // First anchor the nearest beat, independently of which foot lands.
    // A later turn or near miss must inherit this same clock.
    const k = steps.reduce(
      (bestIdx, t, j) => (Math.abs(plant - t) < Math.abs(plant - steps[bestIdx]) ? j : bestIdx),
      0,
    )
    if (k < 5) continue
    const shift = plant - steps[k]
    if (distance > 0.14) {
      // A sampled corner can skirt the centre of the bag. Align the
      // nearest landing but recover the beat before the next turn.
      for (let j = k - 3; j < Math.min(steps.length, k + 4); j++)
        steps[j] += shift * (1 - ease(Math.abs(j - k), 0, 4))
    } else {
      for (let j = Math.max(2, k - 6); j < steps.length; j++)
        steps[j] += shift * ease(j, Math.max(1, k - 7), k)
    }
    if (wantParity !== null && k % 2 !== wantParity) turns.push(k)
  }

  // Only change sides when necessary. Bring the next inside step forward
  // one beat at the bag, then rejoin the anchored schedule before the
  // next turn. Interpolate between adjacent beats to keep their tempo.
  if (!turns.length) return
  const anchored = steps.slice()
  for (const k of turns) {
    const start = Math.max(1, k - 9)
    for (let j = start + 1; j < Math.min(steps.length, k + 8); j++) {
      const weight = ease(j, start, k + 1) * (1 - ease(j, k + 2, k + 8))
      steps[j] = Math.min(steps[j], lerp(anchored[j], anchored[j - 1], weight))
    }
  }
}

// A runner who stops on a base puts his last shoe down as he comes to rest. The
// clock of a walk would leave it in the air after his body has stopped. Only the
// swing of that shoe is quicker: where it lands and every other step stay as
// planned. A man who turns round as he stops needs the longer step for the turn.
const LAST_STEP = 0.24
function landAsHeStops(track, steps, base, after) {
  const slow = (t) => speedAt(track, t) < 0.25
  for (let j = 1; j < steps.length; j++) {
    if (steps[j - 1] < after || slow(steps[j - 1]) || !slow(steps[j])) continue
    if (bagDistance(poseAt(track, steps[j]).position, base) > 0.1 || turnRate(track, steps[j - 1], null, base)) continue
    let at = steps[j - 1] + LAST_STEP
    while (at < steps[j] && !slow(at)) at += 0.01
    if (at < steps[j]) (steps.early ??= {})[j] = at
  }
}

function turnRate(track, t, cover, base) {
  const way = cover ? null : withoutReturn(track, base)
  const facing = (at) => (cover ? cover.facing(at) : (course(way, at, 0.486)?.heading ?? 0))
  const delta = facing(t + 0.34) - facing(t)
  return ease(Math.abs(delta), 0.32, 1.3)
}

// If a baserunner accelerates to sprint speed well before leadUntil (a steal),
// pivot out of the lead when that break starts instead of shuffling sideways.
function breakTime(track, leadUntil) {
  if (leadUntil == null) return null
  let sprintAt = null
  for (const [at] of track) {
    if (at >= leadUntil - 0.15) break
    if (speedAt(track, at) > 3.5) {
      sprintAt = at
      break
    }
  }
  if (sprintAt == null) return leadUntil
  let go = track[0][0]
  for (let i = track.length - 1; i >= 0; i--) {
    const at = track[i][0]
    if (at > sprintAt) continue
    if (speedAt(track, at) < 0.35) {
      go = at
      break
    }
  }
  // A man who steals third is on the move before he goes. He is low, with his
  // chest to the plate, until he drives (MLB clips of 2025: Carroll, Peña).
  if (sprintAt - go > CREEP_TIME)
    for (let at = sprintAt; at > go; at -= 0.02)
      if (speedAt(track, at) < CREEP_SPEED) {
        go = at
        break
      }
  return Math.min(leadUntil, go + 0.18)
}
// He creeps off second no faster than this, m/s, and a man who runs from a
// standing start is at a sprint sooner than this, s.
const CREEP_SPEED = 1.15
const CREEP_TIME = 1

// How a runner off a base is drawn until he turns and runs (owner,
// 2026-12-21). He leads with his chest to the infield and his feet along
// the line, the right foot toward the next base. STANCE is half the
// distance between his ankles in metres at standard stature, wider than
// his shoulders. TOE_OUT is how far each shoe opens from square, and
// LEAD_TOE how much more the shoe nearer the next base does, in radians.
export const LEAD_STANCE = 0.38
const LEAD_TOE_OUT = 0.13
const LEAD_TOE = 0.17
// He keeps that stance while he moves no faster than a hard shuffle.
// Above RUN_SPEED (m/s) he has turned to run, whichever way he is going.
// A man shuffling fast keeps his feet under him: the stance narrows by
// STANCE_SPEED metres for each m/s. A side step lands no nearer than
// FEET_APART metres to where the other shoe is planted, so the faster he
// goes the quicker his feet are, down to one step every QUICK_STEP s.
const STANCE_SPEED = 0.045
const FEET_APART = 0.32
const QUICK_STEP = 0.165
// Making room for the step after it may not push a side step farther than
// FEET_WIDEST metres, at standard stature, from the shoe planted before it.
const FEET_WIDEST = 1.3
// He shuffles in a gallop, not a march: the foot nearer the way he is
// going reaches out, and the other one closes up behind it this much of
// a step early. Both feet then travel nearly together and his legs never
// have to split. HOP is the shortest time either shoe is in the air.
const CLOSE_UP = 0.4
const HOP = 0.16
// He takes his first steps off the bag slower and evenly, to lift each
// shoe clear of its edge: BAG_STEP seconds each, within BAG_ROOM metres.
const BAG_STEP = 0.24
const BAG_ROOM = 1.2
const atBag = (track, t, base) => bagDistance(poseAt(track, t).position, base) < BAG_ROOM
// Half the gap between the shoes of a runner who has stopped between the
// bags to watch the ball, and how far he sits and leans while he waits.
const WATCH_STANCE = 0.27
export const WATCH_SINK = 0.09
const WATCH_LEAN = 0.1
const leadStance = (speed) => LEAD_STANCE - STANCE_SPEED * Math.min(speed, 3.5)
const SHUFFLE_SPEED = 3.1
const RUN_SPEED = 3.45
// How the lead looks from each base (owner, 2026-12-21).
// - open: how far the chest turns from square toward the next base, rad.
// - sink: how far the hips drop from standing, as a share of stature.
// - lean: how far the neck is ahead of the hips, as a share of stature.
// First is taut and square, ready to dive back. Second is loose, with the
// chest opened to home. Third is not held at all: he stands tall, half turned
// to home, and drops into this crouch only as the pitch arrives (TALL_LEAD).
export const LEADS = [
  { open: 0, sink: 0.16, lean: 0.27 },
  { open: 0.3, sink: 0.115, lean: 0.245 },
  { open: 0.5, sink: 0.14, lean: 0.24 },
]
const TALL_LEAD = { sink: 0.06, lean: 0.14 }
const plans = new WeakMap()

// A man on third does not shuffle with the pitch, he walks: one foot passes
// the other, and he comes down wide and low as the pitch arrives (17 men on
// MLB film, docs/calibration/2026-12-26-leads-off-third.md). How much he walks
// at the time `at`: his chest stays STROLL_OPEN of the way between the lead
// and the way he goes. A step of that walk takes STROLL_STEP seconds.
const STROLL = 0.85
const STROLL_OPEN = 0.2
const STROLL_STEP = 0.55
const lands = (plan, at) => ease(at, plan.leadUntil - 0.35, plan.leadUntil)
const strolls = (plan, at) =>
  plan.from === 3 && !plan.stealing
    ? STROLL * ease(at, plan.goAt - 0.05, plan.goAt + 0.25) * (1 - lands(plan, at))
    : 0

// Where a runner leads from and when, if ever, he turns out of his lead.
// The pitch reaches the plate at `leadUntil`. Until then he only shuffles
// (unless he steals). After it he reads the play: he stays sideways while
// he brakes and returns, and turns only when the recording has him run or
// set off again for the next base. `breakAt` is Infinity when he never
// does, as on a pitch that is not hit.
function leadPlan(track, base, leadUntil, turnsBack = null) {
  const cached = plans.get(track)
  if (cached?.leadUntil === leadUntil && cached.base === base && cached.turnsBack === turnsBack) return cached
  const d = base / Math.SQRT2
  const bags = [
    [d, d],
    [0, 2 * d],
    [-d, d],
    [0, 0],
  ]
  const [x, y] = track[0][1]
  let from = 0
  for (let i = 1; i < 3; i++)
    if (Math.hypot(x - bags[i][0], y - bags[i][1]) < Math.hypot(x - bags[from][0], y - bags[from][1]))
      from = i
  const dx = bags[from + 1][0] - bags[from][0]
  const dy = bags[from + 1][1] - bags[from][1]
  const line = Math.atan2(dy, -dx)
  const progress = (at) => {
    const p = poseAt(track, at).position
    return ((p.x - bags[from][0]) * dx + (p.y - bags[from][1]) * dy) / base
  }
  const steal = breakTime(track, leadUntil)
  const stealing = steal < leadUntil
  let backAt = null
  let breakAt = steal
  if (!stealing) {
    breakAt = Infinity
    const end = track.at(-1)[0]
    const landed = progress(leadUntil)
    let peak = landed
    let stopped = false
    for (let at = leadUntil; at <= end; at += 0.02) {
      const speed = speedAt(track, at)
      if (speed < 0.35) stopped = true
      const ahead = progress(at + 0.1) - progress(at - 0.1) > 0.12
      const distance = progress(at)
      if (distance > peak) {
        peak = distance
        backAt = at
      }
      if (speed > RUN_SPEED || (stopped && ahead) || distance - landed > 2.6) {
        // Go back to where that run began.
        let go = at
        while (go > leadUntil && speedAt(track, go) > (stopped ? 0.35 : SHUFFLE_SPEED)) go -= 0.02
        breakAt = go + 0.1
        break
      }
    }
    // Only a real retreat from the secondary lead, never a break up
    // the line, a stop on an award or a few cm of noise at the brake.
    if (Number.isFinite(breakAt) || peak - progress(end) < 0.5) backAt = null
    // Nobody has hit it: he turns and walks to his base (back-to-base.js).
    if (turnsBack != null) breakAt = turnsBack
  }
  // The course's heading is unwrapped and can be a whole turn away from
  // the line. Take the lead's facing on the same turn as the heading he
  // breaks to, so that he turns the short way and his shoes do not spin.
  const at = Number.isFinite(breakAt) ? breakAt + 0.3 : track[0][0] + 0.5
  const ref = course(track, at, 0.486)?.heading ?? line
  const face = turn(ref, line - Math.PI / 2, 1)
  // When he starts for the next base as the pitcher goes home (`goAt`),
  // and when he reached the lead he held until then (`setAt`).
  let goAt = leadUntil
  while (goAt > track[0][0] && speedAt(track, goAt) > 0.25) goAt -= 0.02
  // A man who creeps off second goes when he drives, not when he creeps.
  if (stealing && breakAt - goAt > CREEP_TIME / 2) goAt = breakAt - 0.18
  let setAt = goAt
  while (setAt > track[0][0] && speedAt(track, setAt) > 0.25) setAt -= 0.02
  while (setAt > track[0][0] && speedAt(track, setAt) <= 0.25) setAt -= 0.02
  const plan = {
    leadUntil, base, turnsBack, from: from + 1, breakAt, stealing, face, along: face + Math.PI / 2,
    goAt, setAt, backAt, style: LEADS[from],
    // A dive back on a throw over starts as fast as a steal, but the other way.
    jumps: stealing && progress(breakAt + 0.4) > progress(goAt),
  }
  plans.set(track, plan)
  return plan
}

// A batter leaves the box with a crossover: the back foot comes through
// and lands toward first while the front foot stays down and pushes.
// On film it lands 0.83 to 1.0 s after contact, when his hips have gone
// about a step (CROSS_M, metres) or, for a slow start, CROSS_S seconds
// after the bat has come round. That takes longer than a running step, so
// the front foot's own first landing comes late too, and he makes the time
// up with the next quick steps. BOX_LATE is how late each of these landings
// is, in seconds. BOX_HOLD is how long the crossover foot stays down, and
// BOX_SWING how long the front foot is then in the air.
const BOX_LATE = [0.045, 0.02, 0.005]
const BOX_HOLD = 0.21
const BOX_SWING = 0.36
const CROSS_S = 0.34
const CROSS_M = 0.95
// From the +X box first base is behind the hitter's front shoulder, and
// his front foot is planted in the lane the back foot needs. BOX_OPEN is
// the angle that foot spins open to, a little short of the line to
// first. The back foot's first print is measured from that foot's ankle
// along and across that angle, in metres: BOX_AHEAD is past its toe with
// room for a heel, BOX_BESIDE to the stepping foot's own side.
// BOX_APART is how wide of that ankle it passes on the way.
const BOX_BESIDE = 0.19
const BOX_AHEAD = 0.3
export const BOX_OPEN = 2.2
export const BOX_APART = 0.36
// A hitter given first base walks out of the box: his first step is in
// the air this long, in seconds.
export const EASY_SWING = 0.4

// Bring the trailing foot of each fast side step toward the next base in
// early. The wide landing as the pitch arrives is held: nothing closes up
// behind it. On the way back to his base he steps evenly.
function closeUp(steps, track, plan, rightFirst, until, landing = -1) {
  const even = steps.slice()
  const stop = Math.min(until, plan.backAt ?? Infinity)
  for (let j = 1; j < steps.length && even[j] < stop; j++) {
    const right = (j + Number(rightFirst)) % 2 === 1
    if (!right && j !== landing + 1 && !atBag(track, even[j], plan.base))
      steps[j] -= (1 - strolls(plan, even[j])) * CLOSE_UP * ease(speedAt(track, even[j]), 0.6, 1.8) * (even[j] - even[j - 1])
  }
  return steps
}

// A runner taking his lead first stands on his base while the pitcher comes
// set. The clock of his steps starts LEAVE_LATE seconds later, so that no
// shoe lifts before the set (#241). He makes the time up over his first
// LEAVE_STEPS steps, and every step after that keeps its own time.
const LEAVE_LATE = 0.25
const LEAVE_STEPS = 7
const waitsOnBase = (track, base) => {
  const [[, from], next] = track
  return next && next[0] < 0 && bagDistance({ x: from[0], y: from[1] }, base) < 0.3 &&
    Math.hypot(next[1][0] - from[0], next[1][1] - from[1]) < 0.001
}

// The last step of the move toward the next base lands as the pitch
// reaches the plate, with the foot nearer that base, so the runner is
// wide and set to go either way when the ball can be hit. LAND_EARLY is
// how long before the plate that shoe comes down, in seconds. Only the
// few steps around it change their timing.
const LAND_EARLY = 0.07
// Returns the index of that step, or -1 when he makes no move to time.
function landWide(track, steps, leadUntil, rightFirst) {
  if (speedAt(track, leadUntil - 0.15) < 0.5) return -1
  const target = leadUntil - LAND_EARLY
  const right = Number(!rightFirst)
  let k = -1
  for (let j = right; j < steps.length; j += 2)
    if (k < 0 || Math.abs(steps[j] - target) < Math.abs(steps[k] - target)) k = j
  if (k < 4) return -1
  const shift = target - steps[k]
  // He stands in his lead before he goes, and a step taken on the spot
  // moves nothing. Slide the whole move from the last such step, so
  // that its rhythm is kept. Without a stand, retime the nearest steps.
  let g = k
  while (g > 1 && speedAt(track, steps[g]) > 0.25) g--
  if (g > 1 && g < k && steps[g + 1] + shift - steps[g] > 0.12)
    for (let j = g + 1; j < steps.length; j++) steps[j] += shift
  else
    for (let j = Math.max(1, k - 3); j < Math.min(steps.length, k + 4); j++)
      steps[j] += shift * (1 - ease(Math.abs(j - k), 0, 4))
  return k
}

// The steps of a lead, then the steps of the run that follows it. The run
// keeps the timing it would have had with no lead at all (`run`), so that
// every later bag, turn and slide is stepped as before. Between the last
// timed step of the lead and the first step taken from the run, he takes
// as many even steps as fit, landing on the foot the run expects next.
// Returns null when none fit.
function joinRun(side, run, anchor, breakAt) {
  let a = anchor
  if (a < 0 || side[a] > breakAt) a = side.findLastIndex((at) => at <= breakAt - 0.25)
  if (a < 1) return null
  let best = null
  const from = run.findIndex((at) => at >= Math.max(breakAt - 0.05, side[a] + 0.16))
  if (from < 0) return side
  for (let r = from; r < Math.min(run.length, from + 4); r++) {
    const gap = run[r] - side[a]
    for (let n = 1; n <= 6; n++) {
      if ((a + n) % 2 !== r % 2) continue
      const beat = gap / n
      if (beat < 0.15 || beat > 0.31) continue
      const cost = Math.abs(beat - 0.22) + 0.02 * (r - from)
      if (!best || cost < best.cost) best = { r, n, beat, cost }
    }
  }
  if (!best) return null
  const steps = side.slice(0, a + 1)
  for (let i = 1; i < best.n; i++) steps.push(side[a] + best.beat * i)
  return steps.concat(run.slice(best.r))
}

// The jump of a runner who steals (#243), from MLB clips of 2025 (Carroll and
// Peña stealing third, seen from behind the plate at 60 frames a second) and
// Kato's count of first steps, where 48 of 52 top base stealers jab. He sinks in
// his lead before he goes. With his left shoe still wide behind him his hips
// start for the base, and the right shoe takes a short step back in under them,
// turned up the line. Then he drives off the left one, which crosses over and
// comes down past the right.
// JUMP is how far his hips have come when that left shoe lands, JAB how far in
// front of his hips the right one comes down, and JUMP_STEP how far past it the
// left one is. JUMP_WIDE is how much wider the left one is than in a
// common lead. All are shares of stature. JUMP_SWING is how long before that
// landing he pushes off the left shoe and JAB_LEAD how long before it the right
// one is down, after JAB_SWING in the air. JUMP_TURN is how long the right one takes to turn the rest, s.
// The steps after it get back to their own time over the next JUMP_FADE.
const JUMP = 1
const JAB = 0.15
const JUMP_WIDE = 0.1
const JUMP_STEP = 0.7
const JUMP_SWING = 0.25
const JAB_LEAD = 0.27
const JAB_SWING = 0.16
const JUMP_TURN = 0.2
const JUMP_FADE = 6
// How high the heels come up as he pushes off the left and then the right, rad.
const JUMP_HEEL = [0.6, 0.85]
// He keeps his hips down this long after he has turned to run, in seconds.
const JUMP_LOW = 1.1
// How far he sinks and leans over his knees before he goes, as shares of
// stature, and how long before it he starts to, s.
const JUMP_SINK = 0.2
const JUMP_LEAN = 0.36
const COIL = 0.8
const BALL_AHEAD = 0.13 // from his ankle to the studs he turns on, m
function jump(track, steps, plan, rightFirst, stature) {
  const go = plan.goAt
  const right = (j) => (j + Number(rightFirst)) % 2 === 1
  const from = poseAt(track, go).position
  const end = track.at(-1)[0]
  let land = go + 0.3
  while (land < end && poseAt(track, land).position.distanceTo(from) < JUMP * stature) land += 0.01
  const near = steps.reduce((k, at, j) =>
    (right(j) || k >= 0 && Math.abs(steps[k] - land) <= Math.abs(at - land) ? k : j), -1)
  // The last step of his walk out to the lead. He needs time to stand there.
  const last = steps.findLastIndex((at) => at <= plan.setAt + 0.1)
  if (land > go + 0.9 || last < 0 || near < last + 2 || go - steps[last] < 0.5) return steps
  const still = go - 0.06
  // The left shoe comes to rest last, wide of the right one.
  const wanted = Math.round((still - steps[last]) / 0.32)
  const count = Math.max(1, right(last + wanted) ? wanted - 1 || 2 : wanted)
  const beat = (still - steps[last]) / count
  const next = steps.slice(0, last + 1)
  for (let i = 1; i <= count; i++) next.push(steps[last] + beat * i)
  next.push(land - JAB_LEAD, land)
  for (let j = near + 1; j < steps.length; j++)
    next.push(steps[j] + (land - steps[near]) * Math.max(0, 1 - (j - near) / JUMP_FADE))
  next.jump = last + count + 2
  next.waits = last - 1
  return next
}

function schedule(track, first, base, leadUntil, mirror = 1, rightFirst = false, box = false, easy = false, stature = 1, turnsBack = null) {
  const cached = schedules.get(track)
  if (
    cached?.first === first &&
    cached.box === box &&
    cached.easy === easy &&
    cached.base === base &&
    cached.leadUntil === leadUntil &&
    cached.turnsBack === turnsBack &&
    cached.mirror === mirror &&
    cached.rightFirst === rightFirst
  )
    return cached.steps
  const breakAt = breakTime(track, leadUntil)
  const stealStart = breakAt != null && breakAt < leadUntil ? breakAt - 0.18 : null
  // Wait for the hips to travel into the crossover step before planting it,
  // so slower momentum-building starts land flat without stretching the leg
  // while faster archived recordings still plant on time.
  let crossAt = first
  if (box) {
    const origin = poseAt(track, 0).position
    const end = Math.min(first + CROSS_S, track.at(-1)[0])
    while (crossAt < end && poseAt(track, crossAt).position.distanceTo(origin) < CROSS_M)
      crossAt = Math.min(end, crossAt + 0.005)
  }
  // `sideUntil` is when the side steps of a lead end.
  function timed(sideUntil) {
    const steps = [crossAt]
    // Drive out of the box (or out of a steal break) with powerful, slightly
    // longer push steps, then settle into full stride cadence as speed builds.
    while (steps.at(-1) < track.at(-1)[0] + 1 || steps.length < 4) {
      const t = steps.at(-1)
      // A runner losing speed still needs quick steps into the stop.
      const speed = Math.max(speedAt(track, t + 0.12), base ? speedAt(track, t) : 0)
      // A check and turn needs quick little steps even at zero speed.
      const pivot = base ? turnRate(track, t + 0.1, null, base) : 0
      const forwardStep = breakAt == null ? 1 : ease(t, breakAt + 0.05, breakAt + 0.48)
      const walk =
        walking(Math.max(speed, speedAt(track, t + 0.359))) *
        ease(speed, 0.19, 0.84) *
        (1 - pivot) *
        forwardStep
      let beat =
        lerp(0.317, QUICKEST, Math.max(ease(speed, 0.6, 7.9), pivot)) + walk * (0.21 - 0.048 * speed)
      const steady = t < sideUntil ? 0 : steadyRun(track, t, speed) * (1 - pivot) * forwardStep
      if (steady) beat = lerp(beat, steadyBeat(speed), steady)
      // A side step may not land past the other shoe. The faster he
      // shuffles, the quicker his feet have to be. A runner who steals
      // shuffles out to his lead in the same way.
      if (t < sideUntil)
        beat = lerp(
          Math.min(beat, clamp((2 * leadStance(speed) - FEET_APART) / Math.max(speed, 0.5), atBag(track, t, base) ? BAG_STEP : QUICK_STEP, 0.4)),
          STROLL_STEP,
          strolls(plan, t) / STROLL,
        )
      // A man jogging to a base he was given starts at his own pace.
      const launch = easy
        ? 1
        : stealStart != null && t >= stealStart - 0.05
          ? ease(t - stealStart, 0, 0.58)
          : ease(t - first, 0, 0.63)
      const launchBeat = box ? 0.245 : Math.PI / 18
      steps.push(t + lerp(launchBeat, beat, launch))
    }
    return steps
  }
  const plan = leadUntil != null && base && mirror === 1 ? leadPlan(track, base, leadUntil, turnsBack) : null
  let steps
  if (!plan) steps = timed(-Infinity)
  else {
    const stop = (plan.stealing ? stealStart : plan.breakAt) - 0.25
    const shuffled = () => closeUp(timed(stop), track, plan, rightFirst, stop)
    if (plan.stealing) steps = plan.jumps ? jump(track, shuffled(), plan, rightFirst, stature) : shuffled()
    else {
      const side = timed(Infinity)
      const landing = landWide(track, side, leadUntil, rightFirst)
      closeUp(side, track, plan, rightFirst, stop, landing)
      steps = Number.isFinite(plan.breakAt)
        ? joinRun(side, timed(-Infinity), landing, plan.breakAt) ??
          joinRun(side, timed(-Infinity), -1, plan.breakAt) ??
          shuffled()
        : side
    }
  }
  if (plan && waitsOnBase(track, base))
    for (let j = 0; j < LEAVE_STEPS && j < steps.length; j++) steps[j] += LEAVE_LATE * (1 - j / LEAVE_STEPS)
  if (box)
    BOX_LATE.forEach((late, k) => {
      if (k + 2 < steps.length) steps[k + 1] += late
    })
  if (base) timeBagSteps(track, steps, base, mirror, rightFirst)
  if (base) landAsHeStops(track, steps, base, breakAt ?? first)
  schedules.set(track, { first, steps, base, leadUntil, turnsBack, mirror, rightFirst, box, easy })
  return steps
}

// How far the hips travel over a planted foot, as a share of stature.
const OVER_FOOT = 0.98
// And where he brakes hard: that foot goes down ahead of him and leaves soon.
const BRAKE_OVER = 0.72
// The farthest ahead of his hips that a leg can still put it down, by stature.
const FAR_AHEAD = 0.33
const MOST_AHEAD = 0.36
// How much lower the hips are as he stops hard, as a share of stature.
const BRAKE_SINK = 0.1
// And how much lower his free foot passes.
const STOP_LOW = 0.6
// Players trot on a long, quiet leg: their hips rise and fall less than those of
// a man who trains his run, in this share.
const TROT_BOUNCE = 0.7
// How low he sits on the step he stops with, and how far his chest is over it.
const SETTLE_SINK = 0.21
const SETTLE_LEAN = 0.2
// His hips are then back behind his shoes, by this share of stature.
export const SETTLE_BACK = 0.09
// How far behind the hips the studs can still be on the ground, as a
// share of stature: upright at speed, and low in the first hard steps.
// PUSH_HEEL is the heel angle at toe-off, in radians.
const REACH_BEHIND = 0.62
const REACH_LOW = 0.69
const PUSH_HEEL = 0.92
// The longest the pushing leg gets, hip to ankle by stature, and the most its
// heel comes up for that.
const TOE_OFF_REACH = 0.879
const TOE_OFF = 1.25
// What is over a limit, with a soft start `soft` on either side of it.
const excess = (over, soft) => over <= -soft ? 0 : over >= soft ? over : (over + soft) ** 2 / (4 * soft)
// How much farther back the runner places and recovers his foot on
// a steady trot, in metres at standard stature.
const TROT_SHIFT = 0.03
// How much nearer his hips his foot lands on a trot, by stature. He leans from
// the ground up, so his feet work behind him (#393).
const TROT_LEAN = 0.02
// How the swinging foot's path opens out at speed, in metres: farther
// behind the hips after the push, farther ahead before landing, and
// lower through the front half so the knee drives forward, not up.
const OPEN_BACK = 0.3
const OPEN_FRONT = 0.14
const OPEN_KNEE = 0.07
// How much higher the heel kicks up behind the runner straight after
// the push, in metres. The shin whips up toward the seat while the
// thigh is still trailing, and only then does the knee come through.
const KICK = 0.1
// How evenly the swinging foot travels from behind the hips to ahead of
// them at speed: 0 eases in and out, 1 moves at a constant rate.
const SWEEP = 0.4
// Offset the runner's foot path outwards by this fraction of the
// shoulders' inward bank. Use the same line for landing and recovery.
const RUNNER_BANK = 1.05
// How far the belt rolls into a turn, as a share of the body's lean from the
// shoe. A sprinter on a bend tips his pelvis about three quarters as far as his
// body (Churchill, Salo & Trewartha 2011, Table 1: lean of the body less the
// spread of the hips). MOTION-REFERENCES.md, "Leaning into a turn".
const BELT_ROLL = 0.75
// How far the legs lean from shoe to hip, as a share of the trunk's lean.
const LEG_LEAN = 0.9

// Half the distance between the lines of his left and right shoes, in metres.
// A man who stands or shuffles has them apart. A walker's are about 10 cm from
// each other, a jogger's 4 cm and a sprinter's 8 cm, and he is wider while he
// drives up to speed. MOTION-REFERENCES.md, "How close the legs pass".
const HALF_WIDTH = [[0.4, 0.159], [1.2, 0.055], [1.8, 0.05], [3, 0.022], [5, 0.016], [8, 0.036]]
function halfWidth(speed, gain) {
  const i = HALF_WIDTH.findIndex(([at]) => speed < at)
  const [a, b] = i < 0 ? [HALF_WIDTH.at(-1), HALF_WIDTH.at(-1)] : [HALF_WIDTH[Math.max(0, i - 1)], HALF_WIDTH[i]]
  return lerp(a[1], b[1], ease(speed, a[0], b[0] + 1e-9)) + 0.07 * ease(gain, 1, 4.5) * ease(speed, 0.4, 1.8)
}

// How far his neck leans into a turn, by stature, at `speed` in m/s with
// `omega` the turn in rad/s: as far as the pull of the turn asks for.
const bankFor = (speed, omega) =>
  clamp(0.44 * Math.sin(Math.atan2(speed * omega, 9.81) * ease(speed, 1.4, 3.8)), -0.24, 0.24)

// How much a man who has turned for his base after a pitch still watches the catcher.
export const watchful = ({ turnsBack }, t) =>
  turnsBack == null ? 0 : ease(t, turnsBack - 0.1, turnsBack + 0.3) * (1 - ease(t, turnsBack + 1.2, turnsBack + 1.9))

export function gait(
  actor,
  t,
  first,
  {
    mirror = 1, base, pitch, duration, leadUntil, playIndex = 0, cover,
    stature = 1, opening = 0, rightFirst = opening > 0, hit = true, plant, down = false,
  } = {},
) {
  const track = approachTrack(actor, base, pitch)
  const center = (at) => {
    if (cover) return cover.center(at)
    const v = poseAt(track, at).position
    v.x *= mirror
    return v
  }
  const velocity = (at) => center(at - 0.102).sub(center(at + 0.102)).setZ(0).length() / 0.204
  const speed = velocity(t)
  // The recorded change of speed, in m/s². The legs have to produce it.
  // A runner the game stops dead on a bag would need far more than a
  // leg can give, so cap it at a hard start and a hard stop.
  const speedChange = (at) => velocity(at + 0.21) - velocity(at - 0.21)
  const change = (at) => speedChange(at) / 0.42
  const driveAt = (at) => clamp(speedChange(at) / 3, -1, 1)
  const accel = (at) => clamp(change(at), -6.5, 7)
  // A recording can also put a standing runner straight into a jog (a
  // walk-in after a hit batter, the trot after a home run). No push from
  // the ground explains that, so the stride does not pretend to make one.
  const possible = (at) => 1 - ease(change(at), 8, 10.5)
  // A runner taking a secondary lead shuffles sideways, then turns
  // up the line on contact. A runner stealing breaks smoothly as soon as
  // his sprint acceleration begins instead of shuffling sideways.
  const plan = leadUntil != null && base && !cover && mirror === 1 ? leadPlan(track, base, leadUntil, actor.turnsBack ?? null) : null
  const breakAt = plan ? plan.breakAt : null
  const stealing = plan?.stealing
  const sideways = (at, speed) =>
    breakAt == null
      ? 0
      : stealing
        ? 1 - ease(at, breakAt - 0.18, breakAt + 0.18)
        : (1 - ease(at, breakAt - 0.14, breakAt + 0.2)) * (1 - ease(speed, RUN_SPEED, 4.4)) *
          (1 - strolls(plan, at))
  const shuffle = sideways(t, speed)
  const gallop = (at) => plan != null && at < (plan.backAt ?? Infinity) && !atBag(track, at, base)
  // After an unhit pitch, rise out of the brake and settle back into
  // the primary lead. Vary the timing and posture by runner and pitch,
  // so a replay seek gives the same step even in a bases-loaded inning.
  const retreat = plan?.backAt != null && pitch && pitch.contact == null && pitch.call !== 'Pickoff' && pitch.call !== 'InPlay'
  const seed = retreat ? (actor.playerId ?? actor.id) * 2.4 + playIndex * 1.73 : null
  const easeBack = (at) => retreat
    ? ease(at - plan.backAt, 0, 0.46 + 0.12 * Math.sin(seed)) *
      ease(track.at(-1)[0] - at, 0, 0.5 + 0.12 * Math.cos(seed)) *
      // Once he has turned for his base he walks like any other man.
      (plan.turnsBack == null ? 1 : 1 - ease(at, plan.turnsBack - 0.1, plan.turnsBack + 0.35))
    : 0
  const back = easeBack(t)
  // Until he turns for his base he can still have to dive back, so he comes up slowly.
  const wary = plan?.turnsBack == null ? 1 : ease(t, plan.backAt + 0.1, plan.turnsBack + 0.25)
  const rise = back ? back * wary * (0.74 + 0.26 * Math.cos(seed * 1.7)) : 0
  // Once he has left his lead, on the pitch or after it, a runner who stops
  // between the bags to see whether a ball is caught or gets through waits
  // ready to go either way: feet apart, knees bent, chest toward the ball.
  const still = (at) => 1 - ease(velocity(at), 0.25, 1.2)
  // Caught at full speed by the third out, he stops dead. Turn him to the
  // ball over the next third of a second, not in the two frames that takes.
  // Setting off again is as quick as before.
  const settled = (at) =>
    Math.min(still(at), Array.from({ length: 8 }, (_, i) => still(at - 0.05 * i)).reduce((a, b) => a + b) / 8)
  const watching = (at) =>
    plan && Number.isFinite(breakAt)
      ? ease(at, breakAt + 0.4, breakAt + 0.9) *
        settled(at) *
        ease(Math.min(bagDistance(center(at), base), Math.hypot(center(at).x, center(at).y)), 1, 1.8)
      : 0
  const watch = watching(t)
  const pace = ease(speed, 0, 2.2)
  const sprint = clamp(speed / 8, 0, 1)
  const drive = driveAt(t)
  // An overrun has room to coast, unlike a hard check at another bag.
  // Only soften the upper body. The stride clock, heel roll and loading
  // of the forward leg still follow the actual change of speed.
  const root = center(t)
  const runOut = actor.runOut != null ? ease(t, actor.runOut - 0.32, actor.runOut) :
    base && pitch?.after?.bases?.[0] === actor.id && hit && !actor.fielding && leadUntil == null
      ? ease((root.x * mirror + root.y) / Math.SQRT2 - base, -0.5, 0.5) : 0
  // One who goes back to the base he has stopped just past does not turn round.
  const way = cover || actor.fielding ? track : withoutReturn(track, base)
  const pastBase = cover || actor.fielding ? [] : pastBases(track, base)
  const direction = (at) => {
    if (cover) return cover.facing(at)
    const a = course(way, at, actor.fielding ? 0.2 : 0.486)?.heading ?? Math.PI * 0.75
    // The man who walks off third goes straight down the line, whatever he does next.
    const walks = plan ? strolls(plan, at) / STROLL : 0
    if (walks) return turn(plan.along, a, 1 - walks)
    // Back on his base after a pitch he turns to the infield again.
    if (plan && actor.backOn != null)
      return lerp(a, turn(a, plan.face + plan.style.open, 1), ease(at, actor.backOn - 0.2, actor.backOn + 0.5))
    return mirror === 1 ? a : Math.PI - a
  }
  const heading = direction(t)
  // How fast he turns, in rad/s. His course, and the way he faces on his way to a base,
  // count the whole turn. Taken the short way round, a turn back of more than half a
  // circle would throw his weight to the other side in one frame.
  const turningAt = (at) => (direction(at + 0.24) - direction(at - 0.24)) / 0.48
  // Physical bank lean into a curve scales with centripetal acceleration v * omega / g.
  const omega = turningAt(t)
  const bank = bankFor(speed, omega)
  const offBag = (place) => base ? ease(bagDistance(place, base), 0.5, 2.4) : 1
  // A batter who is running out a ball he has hit, not one who has taken
  // a pitch, missed it or fouled it off and stays at the plate, and not
  // one jogging to a base he was given (`hit` false).
  const box =
    hit &&
    Boolean(base) &&
    leadUntil == null &&
    !actor.fielding &&
    speedAt(track, Math.min(first + 0.25, track.at(-1)[0] - 0.102)) > 0.8
  const steps = schedule(track, first, base, leadUntil, mirror, rightFirst, box, !hit, stature, actor.turnsBack ?? null)
  const jumpAt = steps.jump ?? null
  let index = steps.findLastIndex((at) => at <= t)
  index = Math.max(0, Math.min(index, steps.length - 3))
  const beat = steps[index + 1] - steps[index]
  // The procedural equivalent of clip playback speed is metres per
  // second divided by metres per step. Preserve the scheduled contacts
  // and use the event clock for pivots, push-off and the last settling step.
  const progress = (start, end, recovery = false) => {
    const elapsed = (t - start) / (end - start)
    if (cover || elapsed <= 0 || elapsed >= 1) return elapsed
    const origin = groundDistance(track, start)
    const span = groundDistance(track, end) - origin
    // Retain the planned flight over a raised bag and the double
    // support of a walk. Abrupt recorded stops also need a full step.
    const speed = span / (end - start)
    const landing = base ? ease(bagDistance(center(end), base), 0.6, 1.5) : 1
    const moving = landing * ease(speed, recovery ? 2.6 : 1.4, recovery ? 4.2 : 2.5) *
      ease(Math.min(velocity(start), velocity(end)), 0.4, 1.8)
    if (!moving) return elapsed
    return lerp(elapsed, (groundDistance(track, t) - origin) / span, moving)
  }
  const phase = index + Number(rightFirst) + clamp(progress(steps[index], steps[index + 1]), -1, 1)
  const weights = locomotion(speed)
  const shift = weightShift(center, t)
  // The heel settles before the hips pass above the supporting shoe.
  // Let the belt tip and the weight travel over that side. Keep both
  // the replay root and the supporting studs in their recorded places.
  // A runner crossing the walking speed range in a sudden stop still
  // has a running foot in the air. Finish the step before changing gait.
  const walk =
    walkWeight(speed, track, t, box, base) *
    ease(speed, 0.19, 1.06) *
    (1 - shuffle) *
    (1 - ease(Math.abs(drive), 0.48, 0.91))
  const run = ease(speed, 1.76, 4.2) * (1 - shuffle)
  const freeSwing = actor.fielding ? 0 : run
  const beats = stroke(
    Math.PI * (phase + 0.21 - 0.219 * walk),
    Math.max(run, 0.46 * walk),
    beat,
    freeSwing,
  )
  const walkStep = Math.min(1, 1.5 * walk)
  const balance =
    -(walkStep + 0.68 * back) * Math.cos(Math.PI * (phase - 0.491)) -
    0.645 * run * Math.cos(Math.PI * (phase - 0.216))
  // Compress over the planted shoe, then extend through toe-off.
  // The time in contact varies even at the same cadence. Use the
  // same planned print as foot(), including the opening crossover.
  const side = (index + Number(rightFirst)) % 2 ? 1 : -1
  const age = t - steps[index]
  const contact = age >= 0 && age < beat && sprint > 0 && walkStep < 1
    ? spacedPrint(index, side)
    : null
  const support = Math.min(beat, contact?.hold ?? beat)
  const loaded = Math.sin(Math.PI * clamp(age / (0.78 * support), 0, 1)) ** 2
  // On a brisk walk the supporting leg keeps extending until just
  // before the other heel lands. Delay the crest without moving that
  // contact or adding flight. Compress as the heel accepts the load.
  const brisk = walk * ease(speed, 1.64, 2.06)
  const supportWave = Math.cos(2 * Math.PI * (phase - 0.123 - 0.105 * brisk))
  const flight = (j) => j < 0 || steps[j + 1] == null ? 0
    : steps[j + 1] - steps[j] - spacedPrint(j, j === index ? side : -side).hold
  // To stop he sits down behind the feet that hold him, and comes up again
  // over the next quarter of a second. No man in a lead or beside a ball.
  const free = cover ? 0 : plan ? ease(t, plan.breakAt + 0.8, plan.breakAt + 1.8) : 1
  const braking = !free ? 0 : free * Math.max(0, ...[0, 0.08, 0.16, 0.24, 0.32].map((late) =>
    ease(-driveAt(t - late), 0.35, 1) * ease(velocity(t - late), 0.8, 2.6) * (1 - late / 0.4)))
  // On his last step and for most of a second after it he still sits over bent
  // knees with his chest forward. One who jogs in stops upright, and one who slides
  // in has his own way to get up (field-slide.js). One who is caught between two bases
  // stays on his feet.
  const here = center(t)
  const d = base / Math.SQRT2
  const atBase = base ? ease(-Math.min(...[[0, 0], [d, d], [0, 2 * d], [-d, d]].map(([x, y]) => Math.hypot(here.x - x, here.y - y))), -2.5, -1.2) : 1
  const settle = !free || down || actor.fielding ? 0
    : atBase * free * ease(velocity(t - 1.3), 3.2, 4.8) * (1 - ease(speed, 0.5, 2.8)) * (1 - shuffle) * (1 - runOut)
  const sit = stature * Math.max(BRAKE_SINK * braking * (1 - runOut), SETTLE_SINK * settle)
  const bob = -sit + lerp(
    ease(speed, 0.8, 2) * lerp(TROT_BOUNCE, 1, ease(speed, 5, 7.5)) * (contact ? bounce(age, contact.hold, flight(index - 1), flight(index)) : 0),
    -(0.019 + 0.006 * brisk) * supportWave - 0.013,
    walkStep,
  )

  // The turn of the hips and chest, and the arms, follow the same stride. A man
  // driving out of a start pumps his arms as he does at full speed.
  // Taken over a third of a second, so that his hands come up in one movement.
  // After a dead stop they come down more slowly than he stops.
  const armPace = Math.max(0.5 * velocity(t - 0.3), [-0.15, -0.09, -0.03, 0.03, 0.09, 0.15].reduce((sum, d, i) => {
    const pace = velocity(t + d)
    const hard = Math.max(pace, lerp(pace, 7, 0.75 * ease(driveAt(t + d), 0.1, 0.8) * ease(pace, 0.3, 2)))
    return sum + hard * [1, 2, 3, 3, 2, 1][i] / 12
  }, 0))

  function footprint(j, side) {
    const at = steps[j]
    const speed = velocity(at)
    const pivot = base || cover ? turnRate(track, at, cover, base) : 0
    const landing = Math.max(speed, velocity(at + 0.115), velocity(at + 0.23))
    // The faster he goes over a base, the sooner his shoe has to leave it: held
    // down longer, the leg stretches straight behind him and then snaps.
    const fastTurn = ease(landing, 6, 7)
    const slow = walkWeight(landing, track, at, box, base) * ease(speed, 0.16, 0.8) * (1 - sideways(at, speed))
    // Steps on and beside a base, through a sharp turn, and across a
    // jump in the recording that no legs could make keep their own timing.
    const real = possible(at) * possible(at + 0.2)
    const landingSpot = center(at + 0.04)
    const openGround = base
      ? ease(Math.min(bagDistance(landingSpot, base), Math.hypot(landingSpot.x, landingSpot.y)), 1.2, 2.2)
      : 1
    // At a steady trot land closer under the belt and carry the hips
    // past that fixed print. A sprinter already uses all the rear reach.
    const accelAt = driveAt(at)
    const driveThrough = hit
      ? trotStride(speed, accelAt) * (1 - ease(speed, 5, 6.6)) * openGround * (1 - pivot) * real
      : 0
    const leavingBox = base && leadUntil == null && at < first + 1.5
    // The batter's first step carries him until the front leg has
    // finished pushing and come through.
    const crossover = box && j === 0
    // Turning back at a walk he keeps the foot down until the other lands.
    const slowly = box ? Math.max(slow, pivot * ease(walking(landing), 0.4, 0.8)) : slow
    const slowSupport = 0.26 + 0.132 * (1 - ease(landing, 1.1, 2.64)) + 0.174 * slowly
    const support = crossover ? BOX_HOLD : Math.min(
      lerp(box && j === 1 ? 0.19 : 0.137, 0.392 + 0.174 * slowly, ease(at - first, 0.22, 0.95)),
      // The hips travel about 0.9 m over a planted foot, at a jog as in a
      // sprint. He lands on a leg that reaches ahead of him, and the foot
      // stays down until the leg has straightened behind him. On film a
      // jogger has a foot down for three quarters of each step.
      clamp(
        (lerp(
          actor.fielding ? 0.6 : 0.62,
          lerp(OVER_FOOT, BRAKE_OVER, ease(-accelAt, 0.55, 0.95)) * stature,
          ease(landing, 2, 3.6) * openGround * (1 - pivot) * real,
        ) +
          0.092 * slow) /
          Math.max(1, landing),
        box && base && bagDistance(landingSpot, base) < 0.65 ? lerp(0.152, 0.082, fastTurn) : 0.082,
        slowSupport,
      ),
      lerp(
        0.392 + 0.174 * slow,
        Math.max(
          0.241,
          Math.min((steps[j + 1] ?? at + 1) - at + 0.015, (steps[j + 2] ?? at + 1) - at - 0.22) *
            ease(walking(landing), 0.4, 0.8),
        ),
        pivot,
      ),
      // A check can be followed by a sprint or a turn. Reserve enough
      // time for the sole to clear the ground and turn into the next step.
      j < 2 && !(box && j === 1)
        ? 0.137
        : Math.max(
            box && base && bagDistance(landingSpot, base) < 0.65 ? lerp(0.152, 0.118, fastTurn) : 0.082,
            (steps[j + 2] ?? at + 1) - at - lerp(0.243 + 0.008 * ease(landing, 2.5, 4.5), HOP, gallop(at) ? sideways(at, speed) : 0),
          ),
    )
    // Let the trailing foot leave early in the shuffle so there's
    // room for the lead foot to open into the first running stride.
    // Going back to his base he always has one foot down.
    let hold = lerp(support, Math.min(support, gallop(at) ? (side < 0 ? 0.15 : 0.2) : side < 0 ? 0.205 : 0.29), sideways(at, speed))
    // Returning from an overrun, let the trailing shoe share the load
    // through the next heel strike. Leave room to swing through and
    // shorten the overlap before reaching the bag or breaking into a jog.
    if (box && speed < 1.93 && j + 2 < steps.length) {
      const here = center(at)
      const beyond = (mirror * here.x + here.y) / Math.SQRT2 - base
      const delta = here.sub(center(at + 0.2))
      const returning = ease(beyond, 0.48, 1.1) * ease(mirror * delta.x + delta.y, 0.09, 0.28)
      const share = returning * (1 - ease(speed, 1.58, 1.93)) * (1 - pivot)
      const overlap = Math.min(steps[j + 1] - at + 0.065, steps[j + 2] - at - 0.24, 0.92 / Math.max(1, landing))
      hold = lerp(hold, Math.max(hold, overlap), share)
    }
    // The last steps of a man who comes to a base and stops on it: one foot
    // stays down until the other has landed.
    if (base && !box && j + 2 < steps.length) {
      const easy = ease(-accelAt, 0.15, 0.45) * (1 - ease(-accelAt, 0.75, 0.95)) *
        (1 - ease(velocity(steps[j + 1]), 2, 2.5)) * (1 - pivot) * (1 - sideways(at, speed))
      hold = lerp(hold, Math.max(hold, Math.min(steps[j + 1] - at + 0.02, steps[j + 2] - at - 0.24)), easy)
    }
    // In sprinting, contact is asymmetric: the cleat strikes closer to
    // under the hip and spends more of stance driving behind it. When
    // braking, plant further in front of the hips to absorb momentum.
    // Keep bag-edge footprints on their exact planned clearance spot.
    const approxMid = center(at + hold / 2)
    const clearOfBag = base ? ease(Math.min(bagDistance(approxMid, base), Math.hypot(approxMid.x, approxMid.y)), 0.45, 0.9) : 1
    const runStrike =
      ease(speed, 1.8, 5.2) * (1 - slow) * (1 - sideways(at, speed)) * (1 - pivot) * clearOfBag
    const bagTurn = box && base && clearOfBag < 0.01 ? lerp(0.58, 0.5, fastTurn) : 0.5
    const contactBias = lerp(
      bagTurn,
      clamp(0.43 - 0.08 * Math.max(0, accelAt) + 0.12 * Math.max(0, -accelAt), 0.35, 0.56),
      runStrike,
    )
    // If the runner brakes within a shoe of this print, land in the
    // final stance now instead of shuffling a few cm after stopping.
    // The crossover lands close under him, so that he drives over it
    // and is not left sitting between his feet.
    let mid = at + hold * (crossover ? 0.3 : contactBias)
    const end = at + hold + 0.11
    if (speed < 4 && !pivot && velocity(end) < 0.01 && center(mid).distanceTo(center(end)) < 0.115)
      mid = end
    const facing = direction(mid)
    const settling = velocity(mid)
    const lead = sideways(mid, settling)
    let toe = facing + side * 0.13 * (1 - ease(settling, 1.2, 5))
    // In his lead the shoes stay square to the line whichever way he
    // moves along it, the one nearer the next base opened a little more.
    if (lead)
      toe = lerp(toe, plan.face + LEAD_TOE + side * LEAD_TOE_OUT + 0.6 * plan.style.open, lead)
    // The step that brings him to a stop lands where he is going to wait.
    const waiting = watching(velocity(end) < 0.01 ? mid + 0.4 : mid)
    const width =
      lerp(halfWidth(settling, accel(mid) * possible(mid)), WATCH_STANCE * stature, waiting) +
      0.108 * pivot * clearOfBag
    const straighten = base
      ? 1 - Math.max(pivot, turnRate(track, mid, cover, base), turnRate(track, end, cover, base))
      : 1 - pivot
    const line = slow * straighten * ease(settling, 0.4, 0.97)
    // On a banked curve, shift off-bag footprints slightly toward the outside
    // so the whole body leans from the cleat into the turn rather than hinging at the waist.
    const omegaAt = turningAt(mid)
    const bankAt = bankFor(settling, omegaAt)
    const running = runningStride(settling, accelAt)
    const curveShift = -lerp(0.12, RUNNER_BANK, running) * bankAt * clearOfBag * (1 - pivot) * (1 - lead)
    // A foot pushes the body the way the ground pushes back. To gain
    // speed the push has to come from behind the hips, so the foot lands
    // under them and leaves far behind. To lose speed it lands ahead and
    // the leg takes the weight. The offset is the height of the hips
    // times the acceleration over gravity, within reach of the leg: at
    // toe-off the heel is up and the leg is straight, and a runner
    // leaning into his start has lower hips and so a longer push.
    const gain = accel(mid) * possible(mid) * real
    const travel = settling * hold
    // The push finishes through the ankle: the heel comes well up as
    // the leg straightens behind a runner who is driving or at speed.
    // A foot that stays flat cannot be left nearly as far behind.
    const room = leavingBox
      ? ease(bagDistance(approxMid, base), 0.45, 0.9)
      : clearOfBag
    const heelUp =
      (j > 0 ? ease(at - first, 0.1, 0.17) : crossover ? 1 : 0) *
      (1 - lead) *
      (1 - pivot) *
      (1 - ease(slow, 0.1, 0.4)) *
      room *
      real *
      Math.max(ease(gain, 0.6, 1.8) * ease(speed, 1.2, 3), ease(speed, 2.2, 4.6), driveThrough)
    const low = ease(gain, 1.2, 4.5) * (1 - ease(settling, 3, 5.5))
    const reachBehind = stature * lerp(lerp(0.28, 0.38, low), lerp(REACH_BEHIND, REACH_LOW, low), heelUp)
    // A shorter reach in front puts more of the push behind the hip.
    const reachAhead = stature * lerp(0.27 + 0.02 * running * openGround - TROT_LEAN * driveThrough, 0.35, ease(-gain, 1.5, 5))
    // Where he brakes, his hips go farther to it than the speed there says.
    const braked = ease(-gain, 2.6, 5)
    const landing0 = lerp(contactBias * travel, Math.max(contactBias * travel, center(at).distanceTo(center(mid))), braked)
    // Move the print only as far as the leg can follow it: back while
    // there is reach left behind the hips at toe-off, forward while
    // there is reach left ahead of them at landing. A walk keeps its
    // own heel-to-toe step, and a foot landing in the final stance of a
    // stop stays where the player comes to rest.
    const pushBack =
      clamp(
        (0.9 * stature * gain) / 9.81 + Math.max(0, landing0 - reachAhead),
        landing0 < reachAhead ? landing0 - reachAhead : braked * Math.max(0, landing0 - FAR_AHEAD * stature),
        Math.max(0, reachBehind - (travel - landing0)),
      ) *
      (1 - lead) *
      (1 - pivot) *
      room *
      (1 - slow) *
      ease(settling, 0.4, 1.4) *
      // The first print belongs to the stance the player starts from.
      (j === 0 ? 0 : 1)
    const ankle = point(
      center(mid),
      facing,
      side * lerp(width, 0.052, line) + curveShift,
      side * 0.063 * (1 - ease(settling, 1.1, 2.64)) * (1 - pivot) * (1 - line) - pushBack,
      0.092,
    )
    // A recording can stop in the middle of a stride. The leg then has less way to go.
    if (braked) {
      const ahead = ankle.clone().sub(center(at)).setZ(0)
      const over = ahead.length() - MOST_AHEAD * stature
      if (over > 0) ankle.addScaledVector(ahead.normalize(), -over * braked * (1 - lead) * (1 - pivot))
    }
    if (base && !lead && settling > 1.5 && bagDistance(center(mid), base) < 0.28) {
      const delta = bagOffset(ankle, base)
      const reach = Math.hypot(delta.x, delta.y)
      const extent = (Math.abs(delta.x) + Math.abs(delta.y)) / Math.SQRT2
      const scale = Math.min(1, reach > 0.17 ? 0.17 / reach : 1, extent > 0.17 ? 0.17 / extent : 1)
      if (scale < 1) {
        ankle.x -= delta.x * (1 - scale)
        ankle.y -= delta.y * (1 - scale)
      }
    }
    // From the +X box the back cleat passes the planted front heel.
    // Land farther outside, or shorten the step when the track ends
    // before the runner can even leave the box.
    if (j === 0 && base && leadUntil == null && mirror === 1) {
      if (track.at(-1)[0] < first) ankle.y -= 0.12
      else if (plant) {
        // The front foot he pushes off is planted where his stance or
        // his stride put it. Landing across it would cross his legs, and
        // they would have to pass through each other to get there. Land
        // past its toe, on this foot's own side of it.
        const own = across(BOX_OPEN).multiplyScalar(side)
        const beside = ankle.clone().sub(plant).dot(own)
        if (beside < BOX_BESIDE) ankle.addScaledVector(own, BOX_BESIDE - beside)
        const ahead = ankle.clone().sub(plant).dot(forward(BOX_OPEN))
        if (ahead < BOX_AHEAD) ankle.addScaledVector(forward(BOX_OPEN), BOX_AHEAD - ahead)
      } else ankle.x += 0.055
    } else if (j === 0 && box && mirror === -1 && plant) {
      const along = forward(facing)
      const ahead = ankle.clone().sub(plant).dot(along)
      if (ahead < 0.2) ankle.addScaledVector(along, 0.2 - ahead)
    }
    // Drop the opening foot back on a reversal. A full sideways
    // stride at the new heading would land on the supporting foot.
    if (j === 0 && opening) {
      const drop = ease(Math.abs(opening), 0.44, 2.6)
      ankle.lerp(point(center(mid), facing - 0.275 * opening, side * 0.202, 0, 0.092), drop)
      toe -= 0.282 * opening * drop
    }
    if (lead) {
      // Bow the line of prints a few inches either way, staying on the
      // recorded route through the chalk at third. Sample at mid-stance
      // so a planted shoe never drifts with the changing weight.
      const arc = retreat ? 0.095 * Math.sin(seed * 0.8) * easeBack(mid) : 0
      ankle.lerp(point(center(mid), plan.along, side * 0.069 + arc, side * leadStance(settling) * stature, 0.092), lead)
    }
    if (cover)
      ankle.lerp(
        point(center(mid), facing, side * 0.27, side * 0.095, 0.092),
        cover.brace(mid) * (1 - ease(settling, 0.8, 3.3)),
      )
    // Keep the first two starts, checks, shuffles and stops flat. From step 2
    // onward engage forefoot push-off during acceleration, and roll heel-to-toe at a walk.
    const weight = ease(at - first, 0.22, 0.585) * (1 - lead) * (1 - pivot)
    // Land on the forward studs at speed. A base touch has its own
    // fixed print, timed to the crossing even when the runner cuts hard.
    const raised = bagDistance(ankle, base)
    const distance = base ? Math.min(raised, Math.hypot(ankle.x, ankle.y)) : Infinity
    const fast = ease(distance, 0.49, 0.819) * ease(speed, 2.34, 6.41)
    const accelPush =
      ease(distance, 0.49, 0.819) *
      ease(Math.max(0, accelAt), 0.35, 0.85) *
      ease(speed, 2.0, 4.2)
    const edge =
      ease(raised, 0.203, 0.388) * (1 - ease(raised, 0.526, 0.748)) * ease(speed, 0.86, 2.63)
    // Keep the studs flat while supporting the runner beside a bag.
    // Even a slight roll can sweep a low heel through the vertical wall.
    const rollRoom = ease(raised, 0.46, 0.55)
    const flatStrike = weight * (0.214 * fast - 0.194 * ease(slow, 0, 0.55) * ease(speed, 0.18, 1.15) * rollRoom)
    // Keep a push-off as the runner or fielder accelerates through jogging
    // speed. On the bases leave the checking step flat to brake.
    const driveFactor = Math.max(fast, accelPush)
    const roll = actor.fielding ? 0.311 + 0.027 * driveFactor + 0.25 * slow : 0.338 * driveFactor + 0.56 * slow
    const rise = PUSH_HEEL * heelUp * rollRoom
    const push = Math.max(weight * roll * ease(velocity(at + hold), 0.22, 1.26) * rollRoom, rise)
    // A foot that lands under or behind the hips never puts its heel
    // down: the heel is already as high as the leg's reach needs.
    const off = travel - landing0 + pushBack
    // On a print that landed well ahead of him the heel has less room to
    // rise in, so it starts sooner rather than snapping up.
    const heelStart = Math.min(0.08 * stature, off - 0.26)
    const landed = rise * ease(pushBack - landing0, heelStart, off)
    ankle.addScaledVector(forward(facing), -0.026 * weight * fast)
    // A rounded route can graze a bag without entering the timing
    // window. Bring the print onto the top if the runner is over it, or
    // passes over it during this step and runs on. A man coming back to
    // the bag ends his step there and keeps this foot on the dirt.
    const offBag = (u) => bagDistance(center(at + u * hold), base)
    const over = () => {
      if (bagDistance(center(mid), base) < 0.32) return true
      const least = Math.min(...[0.1, 0.3, 0.7, 0.9].map(offBag))
      return least < 0.28 && Math.min(offBag(0), offBag(1)) > least + 0.05
    }
    if (base && speed > 1.8 && over()) {
      const offset = bagOffset(ankle, base)
      const extent = (Math.abs(offset.x) + Math.abs(offset.y)) / Math.SQRT2
      if (extent > 0.21) ankle.addScaledVector(offset, 0.21 / extent - 1)
    }
    // A man who is going to steal waits with his left shoe a little wider.
    if (jumpAt != null && side < 0 && j >= steps.waits && j < jumpAt)
      ankle.addScaledVector(forward(plan.along), side * JUMP_WIDE * stature)
    // The jab comes down just in front of his hips, half turned up the line.
    if (jumpAt != null && j === jumpAt - 1) {
      ankle.copy(point(center(at), plan.along, side * 0.069, JAB * stature, 0.092))
      toe = turn(plan.face + LEAD_TOE + LEAD_TOE_OUT, direction(at + 0.3), 0.5)
    }
    // The crossover comes down past the shoe he turned on.
    if (j === jumpAt) {
      const past = point(center(steps[j - 1]), plan.along, 0, (JAB + JUMP_STEP) * stature, 0)
      const short = past.sub(ankle).dot(forward(plan.along))
      if (short > 0) ankle.addScaledVector(forward(plan.along), short)
    }
    const strike = Math.max(flatStrike, landed)
    return { ankle, toe, hold, lead, speed, strike, flat: flatStrike, push, fast, edge, rise, off, heelStart, driveThrough }
  }

  function spacedPrint(j, side) {
    if (!base) return footprint(j, side)
    // A preview can sample the same schedule without the batter's
    // planted shoe. Its first landing must not replace the actual one.
    let cached = prints.get(steps)
    if (
      !cached ||
      cached.seed !== seed ||
      cached.stature !== stature ||
      cached.opening !== opening ||
      cached.cover !== cover ||
      cached.x !== plant?.x ||
      cached.y !== plant?.y
    ) {
      cached = { seed, stature, opening, cover, x: plant?.x, y: plant?.y, list: [] }
      prints.set(steps, cached)
    }
    const print = (cached.list[j] ??= offPlanted(keepBase(jumpOff(planPrint(j, side), j), j, side), j, side))
    return { ...print, ankle: print.ankle.clone() }
  }

  // He stops on a base with a foot already on it. Only the other foot still
  // steps up beside it. A second step on the spot would drag it over the bag.
  // A man who slid or dived onto it (`down`) gets up in his own way.
  function keepBase(print, j, side) {
    if (j < 2 || cover || down || print.lead) return print
    // His body goes on past the base and comes back over the foot that is on it.
    if (pastBase.some(({ over, back }) => steps[j] > over && steps[j] < back + 0.3)) {
      const { ankle, toe } = spacedPrint(j - 2, side)
      if (cleatRise({ ankle, toe, heel: 0, bank: 0 }, bagOffset(ankle, base)) >= 0.08)
        // If he turns there, that shoe turns too, on the same spot.
        return Math.abs(turn(toe, print.toe, 1) - toe) < TURNS_OVER ? { ...print, ankle, toe, stays: true } : { ...print, ankle }
    }
    if (velocity(steps[j]) > 0.25) return print
    const spot = center(steps[j])
    if (bagDistance(spot, base) > 0.1 || center(steps[j] + 0.3).distanceTo(spot) > 0.03) return print
    const { ankle, toe } = spacedPrint(j - 2, side)
    if (ankle.distanceTo(print.ankle) > KEEP_NEAR || Math.abs(turn(toe, print.toe, 1) - toe) > KEEP_TURN) return print
    if (ankle.distanceTo(spacedPrint(j - 1, -side).ankle) < KEEP_APART) return print
    if (cleatRise({ ankle, toe, heel: 0, bank: 0 }, bagOffset(ankle, base)) < 0.08) return print
    return { ...print, ankle, toe, stays: true }
  }

  // A shoe that comes down turned, as he stops and goes back, can have its toe
  // on the shoe already planted. It lands just beside it.
  function offPlanted(print, j, side) {
    if (j < 1 || print.lead || print.stays) return print
    const planted = spacedPrint(j - 1, -side)
    const [way, gap] = betweenShoes(print, planted)
    if (gap >= SHOE_WIDTH) return print
    const ankle = print.ankle.clone().addScaledVector(way, SHOE_WIDTH - gap)
    // On a base or at the side of it, only if it then stands as high as before.
    const height = (at) => cleatRise({ ankle: at, toe: print.toe, heel: 0, bank: 0 }, bagOffset(at, base))
    if (bagDistance(print.ankle, base) < 0.78 && Math.abs(height(ankle) - height(print.ankle)) > 0.005) return print
    return { ...print, ankle }
  }

  // The two shoes he goes from stay down until they push off.
  function jumpOff(print, j) {
    if (jumpAt == null || j < jumpAt - 3 || j >= jumpAt) return print
    // The right one stays where it is until the quick jab.
    if (j === jumpAt - 3) return { ...print, hold: Math.max(print.hold, steps[jumpAt - 1] - JAB_SWING - steps[j]) }
    const leads = j === jumpAt - 1
    const up = leads ? steps[jumpAt] - 0.02 : Math.max(steps[jumpAt - 1] + 0.02, steps[jumpAt] - JUMP_SWING)
    const heel = JUMP_HEEL[Number(leads)]
    return { ...print, hold: up - steps[j], push: heel, rise: heel, flat: 0, heelStart: leads ? 0 : (0.4 + JUMP_WIDE) * stature,
      off: (leads ? 0.36 : 0.58 + JUMP_WIDE) * stature, turns: leads ? steps[j] : null }
  }

  // The right shoe turns the rest of the way to the next base on its studs.
  function onStuds(print, at) {
    const u = ease(at, print.turns, print.turns + JUMP_TURN)
    if (!u) return print
    const toe = turn(print.toe, direction(print.turns + JUMP_TURN + 0.2), u)
    const ankle = print.ankle.clone().addScaledVector(forward(print.toe), BALL_AHEAD).addScaledVector(forward(toe), -BALL_AHEAD)
    return { ...print, toe, ankle, lead: print.lead * (1 - u), tilt: 0.1 * ease(u, 0, 0.1) }
  }

  // Two side steps `short` metres too close split the correction. The first
  // of them gives only what its distance from the step before it allows.
  function roomShare(j, k, side, short) {
    const first = Math.min(j, k)
    if (first < 1) return 0.5
    const own = first === j ? side : -side
    const wide = footprint(first, own).ankle.distanceTo(footprint(first - 1, -own).ankle)
    const share = Math.min(0.5, Math.max(0, FEET_WIDEST * stature - wide) / short)
    return first === j ? share : 1 - share
  }

  function planPrint(j, side) {
    const print = footprint(j, side)
    // A checking step can land beside a shoe still pointing up the old
    // line. Reserve space for both forefeet as well as the ankles. Move
    // the print once, not the planted shoe as the other foot swings past.
    let offset = 0
    let stagger = 0
    const apart = print.ankle.clone().setScalar(0)
    print.restart = 0
    const out = across(print.toe).multiplyScalar(side)
    for (const k of [j - 1, j + 1]) {
      if (steps[k] == null) continue
      const other = footprint(k, -side)
      const gap = print.ankle.clone().sub(other.ankle)
      const ankles = gap.length()
      const ahead = forward(print.toe)
      const next = forward(other.toe)
      // Accelerating out of a stop or walk can carry the first swing
      // across the supporting toe. Set it back on a short crossover.
      if (j > 1 && k > j) {
        print.restart = (1 - ease(print.speed, 1.5, 2.6)) * ease(other.speed - print.speed, 1, 3.4)
        stagger = 0.15 * print.restart * (1 - ease(ankles, 0.35, 0.55))
      }
      const shuffling = print.lead * other.lead
      const give = (short) => short * (shuffling && short > 0 ? lerp(0.5, roomShare(j, k, side, short), shuffling) : 0.5)
      // A short stride can put the leading heel over the trailing toe
      // even with a full shoe length between the two ankles.
      const heelToToe = gap.clone()
        .addScaledVector(ahead, j > k ? -0.07 : 0.15)
        .addScaledVector(next, j > k ? -0.15 : 0.07)
      offset = Math.max(offset, give((0.2 - heelToToe.length()) * 1.2))
      // A short crossover can put the next print on the wrong side
      // of the supporting ankle. Split the correction between the feet.
      const close = 1 - ease(ankles, 0.23, 0.32)
      const parallel = 1 - ease(Math.abs(print.toe - other.toe), 0.1, 0.45)
      // In a fast shuffle the hips can carry a shoe past the planted one.
      // It never crosses: it lands beside it, however far that is.
      offset = Math.max(
        offset,
        give(lerp(0.18, 0.22, shuffling) - gap.dot(out)) * lerp(close * parallel, 1, shuffling),
      )
      const away = gap.clone().setZ(0).normalize()
      const toes = gap.addScaledVector(ahead, 0.13).addScaledVector(next, -0.13)
      const distance = Math.min(ankles, toes.length())
      // On a pivot the two outward directions diverge. Leave extra
      // room for the inturned toe as the trailing heel lifts.
      const pivot = ease(Math.abs(print.toe - other.toe), 0.25, 0.8)
      // He turns on the spot with his feet close: sideways of one shoe is then
      // along the other. Take the two straight apart.
      // Beside a bag the prints have their own room.
      const open = base ? ease(bagDistance(print.ankle, base), 0.53, 0.78) : 1
      apart.addScaledVector(away, 0.9 * open * pivot * Math.max(0, 0.3 - ankles))
      const extra = 0.048 * pivot * (1 - ease(distance, 0.32, 0.54))
      offset = Math.max(offset, give((0.34 - distance) * 1.2) + extra)
    }
    print.ankle.addScaledVector(out, offset).add(apart)
    // A short track can end during the first plant. The next running
    // print is then a poor guide to the front shoe still in the box.
    // Keep the back ankle at least 22 cm outside swing.js's planted
    // front ankle. Plan this once so the foot stays fixed on the dirt.
    if (j === 0 && !actor.fielding && leadUntil == null && mirror === 1) {
      const end = track.at(-1)[0]
      if (end >= first && end < first + print.hold) {
        const frontX = track[0][1][0] + 0.035
        print.ankle.x = Math.max(print.ankle.x, frontX + 0.22)
      }
    }
    if (stagger) print.ankle.addScaledVector(forward(print.toe), -stagger)
    // A long side step to meet the pitch reaches hardly any farther, as long
    // as the other foot still has room to land beside it.
    if (print.lead && j > 0) {
      const before = footprint(j - 1, -side)
      const span = print.ankle.clone().sub(before.ankle)
      const over = span.length() - 1.03 * FEET_WIDEST * stature
      const room = steps[j + 1] == null ? over : footprint(j + 1, -side).ankle.distanceTo(print.ankle) - 0.2 * stature
      const back = clamp(over, 0, Math.max(0, room))
      print.ankle.addScaledVector(span.normalize(), -back * print.lead * before.lead)
    }
    // A flat shoe can stand clear of the bag and still tip its toe into the
    // edge as the heel comes up to leave. The edge then lifts it in one step.
    // Stand it far enough off to roll.
    if (bagDistance(print.ankle, base) < 0.58) {
      const away = bagOffset(print.ankle, base).setZ(0).normalize()
      const rise = (heel) => {
        const ankle = print.ankle.clone().addScaledVector(forward(print.toe), studShift(heel))
        ankle.z = soleHeight(heel)
        return cleatRise({ ankle, toe: print.toe, heel, bank: 0 }, bagOffset(ankle, base))
      }
      if (rise(0) <= 0)
        for (let i = 0; i < 6 && ROLLS_OFF.some((heel) => rise(heel) > 0); i++) print.ankle.addScaledVector(away, 0.006)
    }
    // The shoe fits in a 16 cm sphere centred 5 cm ahead of the ankle.
    // Reserve swing clearance on prints within reach of the bag wall.
    const center = print.ankle.clone().addScaledVector(forward(print.toe), 0.05)
    const delta = bagOffset(center, base)
    const extent = (Math.abs(delta.x) + Math.abs(delta.y)) / Math.SQRT2
    print.clearance = 1 - ease(bagDistance(print.ankle, base), 0.53, 0.72)
    print.wall = 1 - ease(extent, 0.39, 0.45)
    // Don't balance a heel on the vertical wall. The leg solver can
    // roll it off with the first millimetre of movement. If just the
    // bevel catches, place this print one shoulder radius farther in.
    if (extent < 0.39) {
      const toward = bagOffset(print.ankle, base)
      const rise = () => cleatRise({ ...print, heel: 0, bank: 0 }, bagOffset(print.ankle, base))
      const caught = rise()
      if (caught > 0 && caught < 0.072) {
        print.ankle.addScaledVector(toward.normalize(), -0.026)
        // Still not quite on the flat top, it would rock on and off the edge.
        if (rise() < 0.0885) print.ankle.addScaledVector(toward, -0.02)
      }
    }
    return print
  }

  // A shoe on its print, `at` seconds into the play. The heel comes up as the
  // hips pass ahead of the planted studs, so the leg is never asked to reach
  // farther than it is long.
  function onPrint(print, landed, at, stays = false, free = 0) {
    const support = (at - landed) / print.hold
    const past = (at === t ? root : center(at)).clone().sub(print.ankle).dot(forward(direction(at)))
    const timed =
      print.flat * (1 - ease(support, 0, 0.265 + 0.162 * print.fast)) +
      (stays ? 0 : print.push * ease(support, 0.68 - 0.238 * print.fast, 1))
    const reached = stays ? 0 : print.rise * ease(past, print.heelStart, print.off)
    let heel = Math.max(timed + Math.max(0, reached - Math.max(0, timed)), print.tilt ?? -Infinity)
    const shoe = () => {
      const ankle = print.ankle.clone().addScaledVector(forward(print.toe), studShift(heel))
      return ankle.setZ(soleHeight(heel))
    }
    let ankle = shoe()
    // Off the toe with a little bend left in the knee, as a real leg does. The
    // heel comes up farther when the hips are farther past it.
    const behind = stays ? 0 : free * ease(past, -0.05, 0.25) * ease(support, 0.1, 0.5)
    if (behind) {
      // Off a stand he is still low as this foot leaves the ground: the swing begins where it was.
      const low = at === t ? bob : bob * (1 - ease(print.speed, 0.5, 1.5))
      const hip = (at === t ? root : center(at)).clone().setZ(0.92 * stature + low)
      for (let i = 0; i < 3 && heel < TOE_OFF; i++) {
        const over = ankle.distanceTo(hip) / stature - TOE_OFF_REACH
        heel = Math.min(TOE_OFF, heel + behind * excess(over, 0.024) * stature / 0.11)
        ankle = shoe()
      }
      // Right up on the toe, the shoe goes with the hip for the last few
      // hundredths of a run. Held down, the leg would lock straight and then snap.
      const span = ankle.clone().sub(hip)
      const over = span.length() / stature - TOE_OFF_REACH - 0.004
      ankle.addScaledVector(span.normalize(), -behind * ease(velocity(at), 1.8, 2.6) * excess(over, 0.012) * stature)
    }
    return { ankle, heel }
  }

  // The hip joint of one leg, and the directions ahead, out and up along his body.
  // The leg swings in the plane of his lean, from a hip that has gone with it.
  function hipAt(at, side) {
    const way = direction(at)
    const place = center(at)
    const pace = velocity(at)
    const lean = turnLean({ bank: bankFor(pace, turningAt(at)), shuffle, speed: pace, drive, offBag: offBag(place) }, stature)
    const hip = tipHips(across(way).multiplyScalar(HIP_HALF * stature), lean.roll)
    const joint = place.setZ(0.92 * stature - lean.drop + bob)
      .addScaledVector(across(way), lean.inside).addScaledVector(hip, side)
    return {
      joint, ahead: forward(way), out: across(way).multiplyScalar(side),
      up: across(way).multiplyScalar(Math.sin(lean.legs)).setZ(Math.cos(lean.legs)),
    }
  }

  // The free swing of a leg between two prints of a man going forward. Side
  // steps, turns on the spot and steps beside a bag have their own paths.
  function freely(side, from, to, off, next, only = false) {
    const time = next - off
    const middle = (off + next) / 2
    const travel = center(off).sub(center(next)).setZ(0).negate()
    const distance = travel.length()
    const straight = distance > 0.01 ? travel.dot(forward(direction(middle))) / distance : 0
    const weight = (from.turns != null || time <= 0 ? 0 : 1) *
      ease(straight, 0.6, 0.9) * ease(distance, 0.16, 0.4) *
      (1 - ease(Math.abs(to.toe - from.toe), 0.7, 1.3)) *
      (1 - Math.max(from.lead, to.lead)) * (1 - shuffle) *
      (1 - Math.max(from.clearance ?? 0, to.clearance ?? 0)) * (1 - (cover ? cover.brace(middle) : 0))
    if (!weight || only) return { weight }
    const pace = distance / time
    const down = -0.8 * ease(pace, 1.7, 3) - 0.3
    const u = clamp((t - off) / time, 0, 1)
    const last = leaving(from, off, weight)
    const shoe = swingShoe(u, time, pace, stature, (s) => hipAt(lerp(off, next, s), side), last, { ...onPrint(to, next, next, to.stays), velocity: forward(to.toe).multiplyScalar(0.16 * pace).setZ(down) },
    // He keeps his feet low to stop, ready for the next heel.
    Math.max(
      box ? 0.55 * (1 - ease(middle, first + 0.5, first + 1.1)) : 0,
      STOP_LOW * ease(-driveAt(middle), 0.35, 0.9) * (1 - runOut)))
    return { ...shoe, weight, last }
  }
  function leaving(print, off, free) {
    const at = (s) => onPrint(print, off - print.hold, s, false, free)
    const last = at(off)
    return { ...last, velocity: last.ankle.clone().sub(at(off - 0.01).ankle).multiplyScalar(100) }
  }


  function foot(side) {
    const lead = rightFirst ? side < 0 : side > 0
    const i = index - (index % 2 === Number(lead) ? 0 : 1)
    const initial = t < steps[Number(lead)]
    const next = initial ? steps[Number(lead)] : steps.early?.[i + 2] ?? steps[i + 2]
    const planned = initial ? null : i === index && contact ? contact : spacedPrint(i, side)
    const from = planned?.turns == null ? planned : onStuds(planned, Math.min(t, steps[i] + planned.hold))
    const to = spacedPrint(initial ? Number(lead) : i + 2, side)
    // When dropping back, push off the other toe before the hips
    // turn too far over the supporting leg.
    const off = initial
      ? box && !lead
        ? Math.max(first - 0.21, next - 0.23) - 0.107 * ease(-side * opening, 0.88, 2.79)
        : next - (box && lead ? BOX_SWING : hit ? 0.21 : EASY_SWING) - 0.107 * ease(-side * opening, 0.88, 2.79)
      : steps[i] + from.hold
    const u = clamp(initial ? (t - off) / (next - off) : progress(off, next, true), 0, 1)
    const travel = ease(u, 0, 1)
    if (initial) return { ...to, initial, travel, heel: 0, off }

    // At rest both scheduled prints coincide. Hold the exact support
    // instead of evaluating another recovery arc through the stationary foot.
    if (!from.speed && !to.speed && from.toe === to.toe && from.ankle.equals(to.ankle))
      return { ...from, heel: 0 }
    if (u === 0 || to.stays)
      return { ...from, landed: steps[i], faces: steps[i] + from.hold / 2, ...onPrint(from, steps[i], t, to.stays, to.stays ? 0 : freely(side, from, to, off, next, true).weight) }

    // Fold the heel behind the hip, then sweep the cleat down and back
    // to strike under the body. During flight measure reach from the
    // moving hip, not the chord between prints.
    const lift = Math.sin(Math.PI * u)
    const recovery = Math.sin(Math.PI * (u + 0.112 * lift)) ** 2
    const unfold = u - 0.038 * lift
    const braking = (1 - ease(to.speed, 0.24, 2.43)) * ease(from.speed, 2.94, 5.61)
    const accelDrive = Math.max(sprint, 0.52 * ease(drive, 0.15, 0.65) * ease(speed, 1.0, 2.8))
    const frontDrive =
      Math.sin(Math.PI * clamp((u - 0.38) / 0.58, 0, 1)) ** 2 *
      accelDrive *
      (1 - braking) *
      (1 - ease(-drive, 0.35, 0.85)) *
      (1 - shuffle)
    // At speed the legs open like scissors. The foot that has pushed off
    // trails well behind the hips as its heel comes up, the thigh then
    // swings through, and the shin reaches out ahead of the knee before
    // the foot comes back to land. A knee pumped high over a foot that
    // stays under the body reads as running on the spot.
    const open = ease(speed, 3.6 - 1.0 * ease(drive, 0.15, 0.65), 7.2) * (1 - shuffle) * (1 - braking)
    const swingReach =
      0.136 + 0.219 * sprint + open * lerp(OPEN_BACK, OPEN_FRONT, ease(u, 0.12, 0.72))
    // At speed the thigh comes through at an even rate. A foot that
    // waits behind and then whips past asks more of a hip than it has.
    const sweep = lerp(
      -Math.cos(Math.PI * unfold),
      2 * unfold - 1,
      SWEEP * open,
    )
    // How fully this foot pushed off behind the runner, with its heel up.
    const trailing = from.rise / PUSH_HEEL
    // A hitter driving out of the box keeps his feet low and pushes them
    // back at the ground. The foot comes up toward the seat only as he
    // gathers speed. Lifting it that high on the first short steps reads
    // as knees chopping up and down on the spot. Only his start counts:
    // he may slow and go again later in the play.
    const starting = box
      ? clamp(2 * drive, 0, 1) *
        ease(speed, 2.2, 3.4) *
        (1 - ease(speed, 3.5, 7)) *
        (1 - ease(t, first + 0.8, first + 1.4))
      : 0
    // Keep the recovering foot behind the hip longer and bring it through
    // low. Fade out before landing so the planned studs still meet the ground.
    // A fixed print on a bag cannot move out with the curve. Give the
    // passing shoe its full clearance around that planted foot.
    const other = base ? spacedPrint(i + 1, -side) : null
    const support = other?.turns == null ? other : onStuds(other, t)
    const running = runningStride(speed, drive) * (1 - shuffle) * (1 - braking) * (1 - (support?.clearance ?? 0))
    const outside = RUNNER_BANK * bank * running
    // The higher the shoe, the nearer it is to the hips on his leaning line.
    const slant = running * Math.tan(LEG_LEAN * Math.asin(bank / 0.52))
    // Keep more knee lift at full speed than on a home run trot.
    const through = running * lift ** 2
    // Carry the footprint shift through the swing, letting the leading
    // knee come up and forward while the other foot pushes off.
    const back = lerp(from.driveThrough, to.driveThrough, travel)
    const up = 0.092 - (0.12 - 0.10 * open) * through +
      (0.131 + 0.264 * sprint) * recovery * (1 - 0.6 * starting) +
      0.116 * lift * (1 - 0.45 * starting) +
      (0.09 + 0.10 * back) * frontDrive * (1 - open) +
      open * trailing * KICK * (1 - ease(-drive, 0.35, 0.85)) * Math.sin(Math.PI * clamp(u / 0.62, 0, 1)) ** 2 -
      open * OPEN_KNEE * Math.sin(Math.PI * clamp((u - 0.44) / 0.38, 0, 1)) ** 2
    const flight = point(
      root,
      heading,
      side * lerp(HIP_HALF, 0.075, running) - outside + (up - 0.092) * slant,
      swingReach * sweep + (0.11 + 0.06 * back) * frontDrive -
        (0.15 - 0.10 * open) * through - TROT_SHIFT * stature * back,
      up,
    )
    // Push over the front studs before lifting the knee. Ease away from
    // the planted toe and sweep back toward the next strike.
    const heel = (0.54 + 0.67 * sprint) * recovery + 0.28 * Math.sin(Math.PI * Math.min(1, 2 * u))
    const tip = studShift(heel)
    // The foot is moving backwards relative to the runner at touchdown
    // and takeoff. Match that velocity without the overshoot caused by
    // dragging the planted foot along with the moving hip.
    // A leg that has pushed off straight behind the runner folds as the
    // thigh comes through. Snapping it under the hip in a frame or two
    // asks more of a knee than it can do.
    // On a sharp turn the hip is already moving away from the old
    // print. Give the extended leg longer to fold into that new path.
    const turning = base ? ease(Math.abs(to.toe - from.toe), 0.6, 1.1) : 0
    const fold = base ? 0.055 * turning * (1 - from.clearance) : 0
    const depart = clamp(u / (0.23 + fold + 0.2 * trailing), 0, 1)
    const arrive = clamp((1 - u) / 0.19, 0, 1)
    const away = 1 - (1 - depart) ** 2 * (1 + 2 * depart * (1 - 0.965 * from.fast))
    const into = (1 - arrive) ** 2 * (1 + 2 * arrive * (1 - 0.965 * to.fast))
    const ankle = from.ankle
      .clone()
      .addScaledVector(forward(from.toe), tip)
      .lerp(flight, away)
      .lerp(to.ankle, lerp(into, ease(u, 0.697, 0.955), to.edge))
    // Shorter runners and players sitting into a stop have less room
    // for the recovering heel under the seat of the trousers.
    // On a hard stop put the shoe down beside the other one. Letting it
    // pass the last print would require a second move back after the stop.
    if (braking) ankle.lerp(to.ankle, braking * ease(u, 0.49, 0.89))
    // A tall man takes his steps at the same beat here, so his foot has
    // no more time than another's to come up. Lift it no higher.
    const room = Math.min(stature, 1.05) * (1 - 0.102 * Math.abs(drive)) - 0.039 - 0.31 * braking
    const arc = lerp(1, room, ease(lift, 0.28, 0.85))
    ankle.z = 0.092 + (flight.z - 0.092) * ease(lift, 0, 0.165 + 0.1 * trailing * (u < 0.5 ? 1 : 0)) * arc
    // Once the out is clear, recover the heel lower on successive
    // steps. Fade before the next plant and keep the bag clearance.
    if (actor.runOut != null) {
      const easing = runOut * ease(-drive, 0.1, 0.7) * ease(speed, 1.8, 3.2)
      ankle.z -= 0.32 * easing * lift * (ankle.z - 0.092)
    }
    // When stepping just beyond a raised bag, clear the edge earlier.
    if (to.edge) ankle.z += 0.092 * to.edge * ease(u, 0.45, 0.833) * (1 - ease(u, 0.828, 1))
    let toe = stepTurn(from.toe, to.toe, u, travel)

    // Keep a bend in the leg through toe-off and the sweep into contact.
    // A high running hip can otherwise pull the shin beyond full length.
    const span = ankle.clone().sub(root).dot(forward(heading))
    // At a trot bring it in over the first part of the swing: faster, and
    // the shoe pops off the ground and then hangs. A sprinter needs it at
    // once, before his heel comes up at its fastest.
    const trot = actor.fielding ? 0 : ease(speed, 2.8, 4) * (1 - ease(speed, 5, 6.2))
    const early = actor.fielding ? 0.34 : lerp(0.162, 0.34, trot)
    ankle.z +=
      (actor.fielding ? 0.052 : 0.05 + 0.002 * ease(lift, 0.18, 0.3)) *
      ease(Math.abs(span), 0.26, 0.506) * ease(lift, 0, early)
    // At a walk the foot travels between fixed prints. Fade the arc
    // with the length of that step, even when the track ends abruptly.
    // Moving a planted foot toward the slowing hip makes it slide.
    const step = from.ankle.distanceTo(to.ankle)
    const fastStop = ease(from.speed, 2.2, 5.1) * ease(step, 0.265, 0.5)
    const accelOut =
      ease(drive, 0.15, 0.6) * ease(Math.max(from.speed, to.speed), 1.4, 3.0) * (1 - shuffle)
    const shortStep = Math.max(
      (1 - ease(step, 0.54, 1.17)) * (1 - fastStop) * (1 - 0.7 * accelOut),
      base ? (1 - ease(Math.max(from.speed, to.speed), 1.64, 4.06)) * (1 - 0.8 * accelOut) : 0,
      from.lead,
      to.lead,
    )
    let overEdge = 0
    let tilt = heel
    if (shortStep) {
      const turnAway = Math.abs(to.toe - from.toe)
      const liftStep = ease(step + turnAway * 0.12, 0, 0.28)
      const short = from.ankle.clone().lerp(to.ankle, travel)
      // Swing around the outside of the hip on a quick reversal.
      const around =
        Math.max(ease(turnAway, 0.55, 1.4), cover ? ease(step, 0.24, 0.75) : 0) * lift ** 2
      if (around) short.lerp(point(root, heading, side * 0.211, 0, 0.092), around)
      // A shuffling foot skims the ground.
      short.z += (0.087 - 0.032 * Math.max(from.lead, to.lead)) * lift ** 2 * liftStep
      if (shortStep === 1) {
        ankle.copy(short)
        tilt = 0.258 * recovery * liftStep
      } else {
        ankle.lerp(short, shortStep)
        tilt = lerp(heel, 0.258 * recovery * liftStep, shortStep)
      }
    }
    // In a sprint the heel folds early, then the shin opens while
    // the thigh is still rising. Pull the toes up for the downswing.
    // Use the same two prints throughout the step so the correction
    // vanishes, with zero velocity, before either contact.
    const sprintStep = ease(Math.min(from.speed, to.speed), 5.3, 7.55) *
      (1 - shortStep) * (1 - (from.clearance ?? 0)) * (1 - (to.clearance ?? 0)) * (1 - shuffle)
    if (sprintStep) {
      const fold = ease(u, 0.215, 0.345) * (1 - ease(u, 0.345, 0.535))
      const kneeDrive = ease(u, 0.38, 0.63) * (1 - ease(u, 0.63, 0.865))
      const openShin = ease(u, 0.55, 0.81) * (1 - ease(u, 0.81, 0.975))
      const reach = sprintStep * stature
      ankle.z += reach * (0.052 * fold + 0.058 * kneeDrive)
      ankle.addScaledVector(forward(heading), reach * (0.071 * openShin - 0.065 * kneeDrive))
      tilt -= sprintStep * (0.24 * kneeDrive + 0.215 * openShin)
    }
    // Keep the same angle on both sides of toe-off and heel strike.
    const rollOff = from.push * (1 - ease(u, 0.038, 0.45 - 0.125 * from.fast))
    const land = to.strike * ease(u, 0.45 + 0.196 * to.fast, 0.826)
    const shift = rollOff + land
    if (shift) {
      ankle.addScaledVector(forward(toe), studShift(shift))
      ankle.z += soleHeight(shift) - 0.092
      tilt += shift
    }
    const free = freely(side, from, to, off, next)
    if (free.weight) {
      ankle.lerp(free.ankle, free.weight)
      tilt = lerp(tilt, free.heel, free.weight)
      // A swing that is only partly free starts from where the shoe is as it leaves
      // the ground too, not from a point between that and the print.
      const early = (1 - free.weight) * (1 - ease(u, 0, 0.35))
      if (early) {
        const print = from.ankle.clone().addScaledVector(forward(from.toe), studShift(from.push))
        print.z += soleHeight(from.push) - 0.092
        ankle.addScaledVector(free.last.ankle.clone().sub(print), early)
        tilt += early * (free.last.heel - from.push)
      }
    }
    if (base) {
      // On a reversal the chord to the next print can cut straight
      // through the support leg. Swing outside the hip while passing,
      // and ease to zero correction at both ends of the step.
      // A man in his lead keeps his feet on the line while the recorded
      // heading swings round on a reversal.
      const wide = across(plan ? plan.along + (heading - plan.along) * (1 - shuffle) : heading)
      // Measure clearance from the banked stride line, or the inside
      // foot gets pushed back under the hip on every passing step.
      const lateral = side * (ankle.clone().sub(root).dot(wide) + outside - (ankle.z - 0.092) * slant)
      const toeIn = Math.max(0, -side * forward(toe).dot(wide))
      // Pass wider alongside a raised print, without diverting a toe
      // that's still reaching for the bag as the play ends.
      const near = Math.min(bagDistance(from.ankle, base), bagDistance(to.ankle, base))
      const bag = 1 - ease(near, 0.15, 0.38)
      // The other foot can be planted on the bag even when both ends
      // of this stride are clear of it. Swing wider around its raised heel.
      const turnRoom = 0.045 * support.wall * turning * (1 - bag)
      const room = Math.max(0, lerp(0.17, 0.07, free.weight) + 0.05 * bag + turnRoom + 0.13 * toeIn - lateral)
      // Settle early beside the bag on a through stride. On a reversal
      // finish swinging past the other shoe before lowering the foot.
      const edge = to.edge * (1 - ease(Math.abs(to.toe - from.toe), 1.25, Math.PI / 2))
      const passing = ease(lift, 0, 0.56) * ease(step, 0, 0.35) * (1 - edge * ease(u, 0.55, 0.86))
      ankle.addScaledVector(wide, side * room * passing)
      // A shoe carried high behind him passes over the planted one.
      const over = 1 - ease(ankle.z, 0.55, 0.68)
      ankle.addScaledVector(wide, side * besideShoe(ankle, toe, support, wide, side) * ease(lift, 0, 0.35) * over)
      // When the shuffle turns into a run the trailing heel can cross
      // the planted toe. Bow the swing away without moving either print.
      if (from.lead || to.lead) {
        const gap = ankle.clone().sub(support.ankle).setZ(0)
        const room = Math.max(0, 0.34 - gap.length())
        ankle.addScaledVector(gap.normalize(), room * ease(lift, 0, 0.45))
      }
      // On a hard reversal both shoes can be airborne at once. Leave
      // extra room on the outside while the player pivots.
      const pivot = ease(Math.abs(to.toe - from.toe), 1.8, 2.9)
      ankle.addScaledVector(wide, side * 0.075 * pivot * passing)
      // Where he turns round so quickly that it comes across the other shoe, it goes round that one.
      const about = ease(Math.abs(to.toe - from.toe), 1.25, 1.8) * ease(lift, 0, 0.12)
      if (about) {
        const [way, gap] = betweenShoes({ ankle, toe }, support)
        ankle.addScaledVector(way, about * Math.max(0, SHOE_WIDTH - gap))
      }
      // Carry the swinging toes over a planted cleat on the restart.
      if (support.restart) {
        const close = 1 - ease(ankle.distanceTo(support.ankle), 0.28, 0.43)
        ankle.z += 0.06 * support.restart * close * ease(lift, 0, 0.75)
      }
      // Step up before swinging across a bag edge, and finish the
      // horizontal swing before lowering the studs beside the bag.
      const print = u < 0.5 ? from : to
      // A stopped runner has no swing. A truncated track can end with
      // the toe reaching the bag before the next scheduled landing.
      // A step that lands where it left can still swing the shoe across the
      // bag as he turns on it, and lower than a stride would.
      const travels = ease(step, 0, 0.16)
      const spin = (1 - travels) * ease(Math.abs(to.toe - from.toe), 0.4, 0.9)
      const nearBag = print.clearance * (travels + spin)
      // A recovery step after the track ends still needs to clear
      // the wall before the foot settles on the dirt beside the bag.
      const settling = next <= duration && bagDistance(to.ankle, base) > 0.23 + 0.13
      if (nearBag && (u < 0.5 || next <= track.at(-1)[0] || settling || spin)) {
        // A quick short step has little time to clear the edge. Give the
        // shoe up to 0.04 s to come up, and hold it from the wall until it
        // has, but keep most of the step for the swing itself.
        // It needs about as long to come down again beside the bag.
        const part = Math.min(u, 1 - u)
        const slow = clamp(u < 0.5 ? 0.04 / (0.105 * (next - off)) : 0.03 / (0.095 * (next - off)), 1, 1.6)
        const end = part / lerp(slow, 1, ease(part, 0.2, 0.5))
        // A print outside the wall can swing back over it. Release
        // the horizontal hold there but keep the full vertical lift.
        const stay = nearBag * (u < 0.5 ? from.wall : 1) * (1 - ease(end, 0.045, 0.12))
        const target = print.ankle.clone().addScaledVector(forward(print.toe), studShift(shift))
        ankle.x = lerp(ankle.x, target.x, stay)
        ankle.y = lerp(ankle.y, target.y, stay)
        toe = lerp(toe, print.toe, stay)
        tilt = lerp(tilt, shift, stay)
        // Turning back onto the bag can swing the toe across the wall
        // before mid-step, even with the starting heel outside it.
        const returning = to.wall * ease(Math.abs(to.toe - from.toe), 1.25, Math.PI / 2)
        const rise = u < 0.5 ? lerp(nearBag, 1, 0.25 * nearBag * returning) : nearBag
        // At a trot he leaves the bag more gently than he comes down beside
        // it, or the shoe jumps as it catches up with its path off the top.
        // And he comes down late enough to be over the edge before the shoe is
        // lower than the bag.
        const clearance = rise * ease(end, 0, u < 0.5 ? lerp(0.115, 0.13, trot) : 0.095) * (1 - (1 - spin) * ease(end, 0.23, 0.5))
        // 10 cm, not 9.5: a shoe crossing the edge just before it is fully up
        // was a few millimetres under the shoulder, and was lifted in one step.
        overEdge = 0.1 * clearance
        ankle.z = Math.max(ankle.z, soleHeight(tilt) + overEdge)
      }
      // At mid-swing a folded ankle can be high while the toe still
      // points down into the shoulder. Clear it before crossing the rim.
      const folded = ease(tilt, 0.45, 0.85)
      if (folded) {
        const overBag = 1 - ease(bagDistance(ankle, base), 0.53, 0.78)
        ankle.z = Math.max(ankle.z, soleHeight(tilt) + 0.095 * folded * overBag)
      }
    }
    // Lift away from the last print and come down onto the next along a
    // slope, measured at the studs. A shoe that is still travelling is
    // then clear of the dirt and does not skid into or out of a step.
    const studs = ankle.clone().addScaledVector(forward(toe), -studShift(tilt))
    const gone = Math.hypot(studs.x - from.ankle.x, studs.y - from.ankle.y)
    const left = Math.hypot(studs.x - to.ankle.x, studs.y - to.ankle.y)
    // A leg at full stretch tips the toe down. The solver keeps `clear`
    // through that, so it has to hold the lift over a bag edge as well.
    const clear = Math.max(Math.min(0.3 * Math.min(gone, left), 0.05), overEdge)
    ankle.z = Math.max(ankle.z, soleHeight(tilt) + clear)
    // The moment whose heading this shoe has: the middle of its time on the ground.
    // It turns from one to the next in the air.
    const faces = lerp(steps[i] + from.hold / 2, next + to.hold / 2, travel)
    return { ankle, toe, heel: tilt, clear, faces }
  }
  // Give the arms room for a checking step even when speed is zero
  // at the instant a runner changes direction. Stay low during acceleration
  // instead of popping upright out of a lead or ready stance.
  const brake = Math.max(-drive, base ? turnRate(track, t - 0.17, null, base) : 0)
  // Where the chest points in the lead.
  const stance = plan ? plan.face + plan.style.open - 0.32 * rise : heading
  // He stands tall on his base until he goes, and sinks into the lead over his
  // first steps. The man who holds him has a foot at the same bag (#242).
  const leaves = plan && waitsOnBase(track, base) ? track[1][0] : -Infinity
  const waits = 1 - ease(t, leaves, leaves + 0.7)
  const tall = Math.max(rise, 0.8 * waits)
  // He sinks over his knees just before he steals.
  const coil = jumpAt == null ? 0 : ease(t, plan.goAt - COIL, plan.goAt - 0.1) * (1 - ease(t, plan.goAt + 0.2, plan.goAt + 1))
  // As the left shoe comes down for the first time, the left arm is thrown long
  // behind him and the right hand is up at his face.
  const fling = jumpAt == null ? 0 : ease(t, steps[jumpAt] - 0.2, steps[jumpAt]) * (1 - ease(t, steps[jumpAt] + 0.03, steps[jumpAt] + 0.24))
  // Soften the knees as each shoe takes the load. On the easiest
  // returns he straightens his back nearly all the way.
  // The man who walks off third keeps his knees bent all the way.
  const low = plan?.from === 3 && !stealing ? lands(plan, t) : 1
  const strolling = plan ? strolls(plan, t) / STROLL : 0
  const [squat, bow] = plan ? [lerp(TALL_LEAD.sink, plan.style.sink, low), lerp(TALL_LEAD.lean, plan.style.lean, low)] : []
  const lead = plan && {
    ...plan.style, from: plan.from, strolling, breakAt, until: leadUntil, goAt: plan.goAt, setAt: plan.setAt,
    back,
    // His eyes come back to the catcher before his shoulders square.
    glance: back ? back * (0.25 + 0.08 * Math.sin(seed)) * ease(track.at(-1)[0] - t, 0.24, 0.86) : 0,
    sink: lerp(lerp(squat, JUMP_SINK, coil), 0.035, tall) + 0.012 * back * supportWave,
    lean: lerp(lerp(bow, JUMP_LEAN, coil), 0.016, tall) + 0.009 * back * supportWave,
    coil,
  }
  const stand =
    (1 - ease(speed, 1.82, 4.62)) *
    (1 - shuffle) *
    (1 - 0.84 * brake) *
    (1 - 0.85 * Math.max(0, drive))
  const stride = hit ? runningStride(speed, drive) * (1 - shuffle) * (1 - ease(-drive, 0, 0.45)) : 0
  const drivePitch = hit ? ease(Math.max(0, drive), 0.1, 0.7) * ease(speed, 0.6, 2.2) * (1 - shuffle) : 0
  const hipPitch = 0.15 * stride + 0.23 * drivePitch * (1 - stride)
  return {
    box,
    freeSwing,
    beat,
    weights,
    shift,
    stand,
    phase,
    walk,
    balance,
    root,
    heading,
    // Where the body faces: to the infield in a lead, up the line once he runs.
    // Walking back after a pitch he keeps his chest a little open to the catcher at first.
    face: plan ? stance + (heading - stance) * (1 - shuffle) * lerp(1, STROLL_OPEN, strolling) * (1 - 0.3 * watchful(actor, t)) : heading,
    lead,
    // Low out of a steal, for as long as he drives hard.
    fling,
    // Nothing is going on: his arms hang.
    calm: plan?.turnsBack == null ? 0 : ease(t, plan.turnsBack - 0.1, plan.turnsBack + 0.4),
    // Until then the right arm hangs.
    hang: jumpAt == null ? 0 : 1 - ease(t, steps[jumpAt] - 0.18, steps[jumpAt] - 0.01),
    low: jumpAt == null ? strolling : lerp(0.95, 0.65, ease(t, breakAt, breakAt + 0.5)) * (1 - ease(t, breakAt + 0.25, breakAt + JUMP_LOW)),
    watch,
    speed,
    runOut,
    armSpeed: runOut && drive < 0 ? lerp(speed, velocity(t - 0.12), runOut) : speed,
    pace,
    sprint,
    // Leave a walk to first, the lead shuffle and a hard stop to
    // their own poses. A fielder blends out of this run to make a play.
    stride,
    hipPitch,
    drive,
    bank,
    offBag: offBag(root),
    bob,
    ...beats,
    armPace,
    body: strideBody(phase / 2, armPace),
    right: strideBody((phase - 1) / 2, armPace),
    nod: lerp(Math.cos(2 * Math.PI * (phase - 0.15)), 2 * loaded - 1, 0.5 * (1 - walkStep)),
    brake,
    braking,
    settle,
    sit,
    foot,
    shuffle,
    // The times of his steps, the shoe of each one and where it lands.
    steps, stepSide: (j) => ((j + Number(rightFirst)) % 2 ? 1 : -1), print: spacedPrint,
  }
}

// Pickup steps count from mid-stance instead of heel strike. Blend
// the poses, since the two phase angles may straddle a full turn.
export function matchFieldSteps(run, { phase, weight }) {
  const beats = stroke(phase + Math.PI * 0.5, ease(run.speed, 1.76, 4.2), run.beat)
  for (const key of ['hipBeat', 'chestBeat', 'shoulderBeat', 'swing', 'wristBeat'])
    run[key] = lerp(run[key], beats[key], weight)
  // Mid-stance comes 0.29 of a step after the landing.
  const at = phase / Math.PI + 0.29
  run.phase += (at - run.phase - 2 * Math.round((at - run.phase) / 2)) * weight
  run.body = strideBody(run.phase / 2, run.armPace)
  run.right = strideBody((run.phase - 1) / 2, run.armPace)
  const down = Math.cos(2 * phase)
  run.bob = lerp(run.bob, run.sprint * (0.003 - 0.022 * down), weight)
  run.nod = lerp(run.nod, down, weight)
  run.balance = lerp(run.balance, -0.645 * Math.cos(phase), weight)
}

// Swing the upper arm from the shoulder. Let the forearm change
// direction a little later, with a compact elbow through the middle.
// Lean also rotates the plane of the swing, so a hand falling past
// the inside hip stays outside the thigh on a tight corner.
// At a run the hand comes up beside the chin in front and drives back
// past the hip pocket behind, where the elbow opens and rides high.
// Hands that stay in front of the body read as carrying a tray.
// The bend added at the elbow of a runner standing in his lead, and the
// further bend when he shuffles at speed, in radians.
const LEAD_ELBOW = -0.04
const LEAD_ELBOW_MOVING = 0.42
// The arms of a man walking or running, from motion capture (stride.js). The
// elbow is bent about a right angle at a run. It closes as the hand comes up in
// front and opens a little as the hand passes the hip on the way back.
export function strideArm(shoulder, heading, side, run, style) {
  const { arm, out, elbow, fore } = side < 0 ? run.body : run.right
  // Standing, both arms hang.
  const going = ease(run.armSpeed, 0.15, 1.3) * (1 - 0.6 * (run.calm ?? 0))
  const braking = (run.braking ?? Math.max(0, -run.drive) * ease(run.speed, 1.5, 4)) * (1 - 0.7 * run.runOut)
  // As he slows down he swings them less, with the elbows still bent.
  const size = going * (1 - 0.5 * braking)
  // He pumps them harder while he gains speed.
  const pump = 1 + 0.3 * ease(run.drive, 0.15, 0.6) * (1 - run.shuffle)
  const fling = run.fling ?? 0
  const hang = side < 0 ? 0 : (run.hang ?? 0)
  // On the step he stops with, one arm goes out in front of him for balance.
  // It swings up from his side as he sinks, so it is never held still.
  const settled = 0.85 * (run.settle ?? 0)
  const swung = lerp(0.2, 1.08, (run.settle ?? 0) ** 3)
  const upper = lerp(lerp(lerp(lerp(0.02, arm * pump, size), side < 0 ? swung : -0.6, settled), 0.1, hang), side < 0 ? -1.6 : 0.62, fling)
  const bent = lerp(0.24, elbow, going) * (1 - 0.1 * braking)
  const bend = lerp(lerp(lerp(bent, side < 0 ? 0.48 : 1.1, settled), 0.4, hang), side < 0 ? 0.35 : 2.3, fling)
  const wide = lerp(0.13, out, going) + 0.25 * braking + 0.1 * Math.max(0, style.build - 1)
  const inward = lerp(0.06, fore, going) + 0.45 * braking
  // On a curve the arms hang along the leaning trunk, not straight down.
  const tilt = 1.9 * run.bank * (1 - run.shuffle)
  const length = 0.34 * style.stature
  const segment = (from, angle, aside) => {
    const lateral = clamp(side * Math.sin(aside) - tilt, -0.85, 0.85)
    const radius = Math.sqrt(1 - lateral * lateral)
    return from.clone()
      .addScaledVector(forward(heading), length * radius * Math.sin(angle))
      .addScaledVector(across(heading), length * lateral)
      .setZ(from.z - length * radius * Math.cos(angle))
  }
  const joint = segment(shoulder, upper, wide)
  const quick = run.weights.jog + run.weights.sprint
  const hand = segment(joint, upper + bend, inward)
  // The drawn arm starts lower than this shoulder (arms.js). Loose, it hangs
  // its whole length down from there. A bent arm of a run does not.
  // Even then the elbow keeps a little bend.
  const lower = 0.04 * (1 - ease(bend, 0.7, 1.25))
  hand.sub(shoulder).clampLength(0, 0.655 * style.stature).add(shoulder)
  hand.z -= lower
  return {
    shoulder, elbow: joint, hand,
    open: lerp(0.22, 0.12, quick), fist: 0.45 * quick * going, roll: 0.12 * quick * going, hinge: 0,
  }
}

export function runningArm(shoulder, heading, side, run, style) {
  // A runner in his lead, coming back to a base or set to tag up has his own
  // way to hold his arms.
  const own = Math.max(run.shuffle, run.lead?.back ?? 0, run.set ?? 0)
  if (own >= 1) return ownArm(shoulder, heading, side, run, style)
  const free = strideArm(shoulder, heading, side, run, style)
  if (!own) return free
  const held = ownArm(shoulder, heading, side, run, style)
  const elbow = free.elbow.clone().lerp(held.elbow, own).sub(shoulder)
    .setLength(0.34 * style.stature).add(shoulder)
  return {
    shoulder, elbow, hand: free.hand.lerp(held.hand, own),
    open: lerp(free.open, held.open, own), roll: lerp(free.roll, held.roll, own), hinge: held.hinge * own,
  }
}

// A hand that swings past the thigh goes round the outside of it. `share` is how
// much of the arm is this running arm.
const PAST_THIGH = 0.18
export function passThigh(arm, { hip, knee }, hips, side, style, share = 1) {
  if (!share) return arm
  const upper = knee.clone().sub(hip)
  const out = across(hips).multiplyScalar(side)
  const margin = (PAST_THIGH + 0.09 * (style.build - 1)) * style.stature
  const length = arm.shoulder.distanceTo(arm.elbow)
  const lower = arm.elbow.distanceTo(arm.hand)
  const most = Math.max(0.99 * (length + lower), arm.hand.distanceTo(arm.shoulder) * (1 - share))
  // Twice, because the end of his reach can bring the hand back toward the thigh.
  for (let i = 0; i < 2; i++) {
    const gap = arm.hand.clone().sub(hip)
    gap.addScaledVector(upper, -clamp(gap.dot(upper) / upper.lengthSq(), 0, 1))
    const beside = gap.dot(out)
    // A soft start, so that the hand does not turn a corner.
    const short = margin - gap.addScaledVector(out, -beside).lengthSq() / margin - beside
    arm.hand.addScaledVector(out, share * 0.5 * (short + Math.hypot(short, 0.06)))
    // At the end of his reach the hand comes up, not back in against the thigh.
    const span = arm.hand.clone().sub(arm.shoulder)
    const wide = span.dot(out)
    span.addScaledVector(out, -wide).clampLength(0, Math.sqrt(Math.max(0, most ** 2 - wide ** 2)))
    arm.hand.copy(arm.shoulder).add(span).addScaledVector(out, wide)
  }
  const axis = arm.hand.clone().sub(arm.shoulder)
  const reach = axis.length()
  const along = clamp((reach ** 2 + length ** 2 - lower ** 2) / (2 * reach), -length, length)
  axis.normalize()
  const bend = arm.elbow.clone().sub(arm.shoulder)
  bend.addScaledVector(axis, -bend.dot(axis)).setLength(Math.sqrt(length ** 2 - along ** 2))
  arm.elbow.lerp(arm.shoulder.clone().addScaledVector(axis, along).add(bend), Math.min(1, 3 * share))
  return arm
}

function ownArm(shoulder, heading, side, run, style) {
  const { speed, pace, drive, swing, wristBeat, shuffle, bank } = run
  const braking = Math.max(0, -drive) * ease(speed, 1.5, 4.0) * (1 - shuffle)
  const accelArm = Math.max(0, drive) * ease(speed, 0.6, 2.2) * (1 - shuffle)
  const effort =
    (1 - shuffle) *
    (1 - (0.32 - 0.21 * run.runOut) * braking) *
    Math.min(1, 0.24 * pace + 0.76 * ease(run.armSpeed, 1.15, 7.4) + 0.38 * accelArm)
  // Let the arms drop and swing loosely with the side steps back.
  // The wrist follows the elbow on the same clock as the feet.
  const back = run.lead?.back ?? 0
  // His hands come in between his knees as he sinks to go.
  const coil = run.lead?.coil ?? 0
  const reach = side * swing * (effort + 0.123 * run.walk + 0.19 * back)
  const front = Math.max(0, side * wristBeat) * effort
  // Set to tag up, the arm on the side of his back foot is in front (tag-up.js).
  const set = run.set ?? 0
  // Carry an easy jog with a folded elbow, a narrower backswing and
  // a loose wrist. Keep the arm drive on a hard break and let the
  // elbows come out again for balance on the way into a stop.
  const relaxed = (1 - shuffle) * (1 - ease(Math.abs(drive), 0.12, 0.65)) * (1 - run.brake)
  const jog = relaxed * run.weights.jog * (1 - run.walk) * (1 - 0.7 * run.stride)
  const tilt = bank * (1 - shuffle) + 0.044 * run.balance + (run.roll ?? 0)
  const check = run.brake * (1 - shuffle) * (1 - ease(speed, 3.5, 6))
  const flare =
    (style.number % 3) * 0.008 +
    0.042 * check +
    0.055 * braking +
    0.135 * Math.abs(tilt) +
    // Clear the thigh as the forearm unfolds beside the hip.
    0.006 * run.walk - 0.014 * jog + 0.039 * back +
    0.086 * Math.max(0, style.build - 1) +
    // A slim man's shoulders hang his arms closer to his thighs.
    0.1 * Math.max(0, 1 - style.build) +
    0.009 * pace * (1 - effort)
  const length = 0.34 * style.stature
  const sprintDrive = effort * (1 - run.walk) * (1 - shuffle)
  // As the shoulders come forward, let the rear elbow clear the hip
  // and lift the opposite hand. Engage during acceleration too so the
  // arms pump in opposition right out of the batter's box.
  const carry = Math.max(run.stride, 0.85 * accelArm) * (1 - ease(speed, 4.8, 7.4))
  // The elbow pulls behind the ribs, but the forearm still folds
  // toward the chest. Open it through the bottom of the swing.
  const pump = run.freeSwing * sprintDrive * ease(speed, 4.8, 7.6)
  const upper =
    pump * (0.075 * front - 0.105 * (1 - front)) +
    carry * (0.48 * side * swing - 0.11) -
    0.24 -
    0.075 * sprintDrive +
    0.24 * shuffle - 0.12 * back +
    0.155 * run.walk - 0.114 * jog - 0.12 * jog * reach +
    (0.79 + 0.025 * sprintDrive + flare) * reach +
    (side === run.setFoot ? 0.24 : -0.36) * set
  const fore =
    -0.14 * pump * (1 - wristBeat ** 2) +
    carry * (0.72 * side * swing - 0.14) +
    0.51 +
    0.695 * effort + jog * (0.323 - 0.13 * side * wristBeat) -
    0.38 * run.walk +
    (0.94 + 0.355 * sprintDrive) * side * wristBeat * (effort + 0.149 * run.walk) +
    // In a lead the arms hang loose in front of the thighs, a little
    // bent. They come up as he moves, ready to drive or to brake.
    (LEAD_ELBOW + LEAD_ELBOW_MOVING * ease(speed, 0.8, 2.8)) * shuffle +
    back * (0.19 * side * wristBeat - 0.39) +
    0.5 * coil * shuffle +
    0.432 * check +
    1.15 * set
  // Behind the hip the hand swings a little wide of the seat.
  const behind = Math.max(0, -side * wristBeat) * sprintDrive
  // At speed the upper arm drives back past the ribs. The hand
  // crosses in toward the sternum as it rises, then sweeps out again.
  const cross = (0.024 * run.weights.sprint + 0.06 * jog) * front * (1 - shuffle)
  const along = forward(heading)
  const wide = across(heading)
  const segment = (from, angle, out) => {
    const safeOut = clamp(out, -0.82 * length, 0.82 * length)
    const radius = Math.sqrt(length * length - safeOut * safeOut)
    return from
      .clone()
      .addScaledVector(along, radius * Math.sin(angle))
      .addScaledVector(wide, safeOut)
      .setZ(from.z - radius * Math.cos(angle))
  }
  const elbow = segment(shoulder, upper, side * (0.073 + flare + 0.018 * shuffle) - tilt * 0.61)
  const hand = segment(
    elbow,
    fore,
    side * (0.041 + flare - 0.163 * front + 0.04 * behind - cross - (0.057 + 0.09 * coil) * shuffle) -
      tilt * (0.42 - 0.77 * front),
  )
  // Relax the wrist behind the hip, then turn the thumb up on
  // the drive. The palm turns about the cuff before the arm solve.
  return {
    shoulder, elbow, hand,
    open: 0.57 - 0.18 * effort - 0.12 * shuffle - 0.19 * pump,
    roll: pump * (0.12 + 0.175 * side * wristBeat),
    hinge: 0.065 * behind * pump,
  }
}

// How far a swinging shoe must move out (m) to pass a planted one. Each shoe
// is a line from its heel to its toe. Where the two lines are side by side
// along the way he goes, the swinging one keeps SHOES_APART between them:
// the width of a shoe and a finger more.
const SHOES_APART = 0.135
const shoeEnds = (ankle, toe, wide) =>
  [-0.09, 0.2].map((ahead) => {
    const end = ankle.clone().addScaledVector(forward(toe), ahead)
    return [end.x * -wide.y + end.y * wide.x, end.x * wide.x + end.y * wide.y]
  })
export function besideShoe(ankle, toe, planted, wide, side) {
  const [swing, stand] = [shoeEnds(ankle, toe, wide), shoeEnds(planted.ankle, planted.toe, wide)]
  for (const ends of [swing, stand]) ends.sort((a, b) => a[0] - b[0])
  const from = Math.max(swing[0][0], stand[0][0])
  const to = Math.min(swing[1][0], stand[1][0])
  const middle = (from + to) / 2
  const at = ([a, b], along) => lerp(a[1], b[1], clamp((along - a[0]) / Math.max(0.05, b[0] - a[0]), 0, 1))
  const gap = (along) => side * (at(swing, along) - at(stand, along))
  const least = to > from ? Math.min(gap(from), gap(to)) : gap(middle)
  return Math.max(0, SHOES_APART - least) * ease(to - from, -0.35, 0.02)
}

// The shortest way from one planted shoe to the other, each a line from its
// heel to its toe: its direction, toward the first, and its length (m),
// less than nothing where they cross.
const SHOE_WIDTH = 0.11
export function betweenShoes(...prints) {
  const [one, two] = prints.map(({ ankle, toe }) =>
    [-0.09, 0.2].map((ahead) => ankle.clone().addScaledVector(forward(toe), ahead).setZ(0)))
  const nearest = (p, [a, b]) => {
    const along = b.clone().sub(a)
    return a.clone().addScaledVector(along, clamp(p.clone().sub(a).dot(along) / along.lengthSq(), 0, 1))
  }
  const ways = [
    ...one.map((p) => p.clone().sub(nearest(p, two))),
    ...two.map((p) => nearest(p, one).sub(p)),
  ].sort((a, b) => a.length() - b.length())
  const way = ways[0].clone().normalize()
  // Shoes that lie across each other come apart the way their middles are.
  const middles = one[0].clone().add(one[1]).sub(two[0]).sub(two[1])
  return middles.dot(way) < 0 ? [way.negate(), -ways[0].length()] : [way, ways[0].length()]
}

// A runner leans into a turn as one piece, from the shoe up. The prints lie to
// the outside of his path and his hips a little to the inside, the inside hip
// lower. Gives the way in and the drop of the hips, in metres, and the lean of
// the legs and of the belt, in radians, positive toward his right.
export function turnLean(run, stature) {
  const bank = run.bank * (1 - run.shuffle)
  // Over a base his foot cannot go out to the side, so his hips go in.
  const legs = LEG_LEAN * Math.asin(bank / 0.52) * lerp(1.25, 1, run.offBag ?? 1)
  const prints = RUNNER_BANK * bank * runningStride(run.speed, run.drive)
  return {
    legs,
    inside: 0.92 * stature * Math.sin(legs) - prints,
    // A print on a bag cannot move out, so that leg stands more upright.
    drop: 0.7 * stature * (1 - Math.cos(legs)) * run.offBag,
    roll: BELT_ROLL * legs,
  }
}

// The line of the shoulders tips nearly as far as his trunk leans into a turn.
export const shoulderTip = (run) => Math.sin(0.7 * Math.asin(run.bank / 0.52)) * (1 - run.shuffle)

// Tip the line of the hips, `apart` toward the right hip, by the roll of the belt.
export const tipHips = (apart, roll) => {
  const level = apart.length()
  return apart.multiplyScalar(Math.cos(roll)).setZ(-level * Math.sin(roll))
}

// Keep the head over the feet at a check. Lean forward hardest during
// acceleration, stay forward at top speed, lean back when braking, and bank into
// turns by rotating the torso around the pelvis without elongating the shirt.
export function runningTorso(heading, run, stature) {
  const { speed, sprint, drive, shuffle, bank } = run
  // One who only speeds up again from a run leans less than one who starts.
  const accel = Math.max(0, drive) * ease(speed, 0.25, 1.8) * (1 - (run.box ? 0 : 0.55) * ease(speed, 3.5, 6.5)) *
    // Out of the box he stays bent over for his first five or six steps.
    (1 + (run.box ? 0.25 : 0) * ease(speed, 4, 5.5))
  const decel = Math.max(0, -drive) * ease(speed, 0.5, 2.2) * (1 - 0.81 * run.runOut)
  // Keep the chest just ahead of the belt on a trot. The legs already
  // carry the hips forward. Add a little more lean at sprint speed.
  const cruise =
    0.032 + (0.064 + 0.091 * (1 - Math.min(1, 2 * decel))) * sprint - 0.028 * run.walk
  const forwardLean =
    lerp(cruise, lerp(0.13, 0.17, ease(speed, 4.8, 7.6)), run.stride) +
    accel * (0.205 + 0.07 * (1 - sprint)) - decel * (0.145 + 0.04 * sprint) +
    SETTLE_LEAN * (run.settle ?? 0)
  // The chest dips a little as each foot takes the weight and comes
  // up through the push. A trunk held at one angle reads as a plank.
  const nod = (0.014 * sprint + 0.009 * run.walk) * (1 - shuffle) * run.nod
  const lean = clamp(
    (lerp(forwardLean, run.lead ? run.lead.lean : 0.18, Math.max(shuffle, run.lead?.strolling ?? 0)) + WATCH_LEAN * (run.watch ?? 0) + TAG_UP.lean * (run.set ?? 0) + nod) * stature,
    -0.22 * stature,
    0.34 * stature,
  )
  const inside = clamp(
    // Over a base his leg stands more upright, and his trunk with it: the two
    // stay near one line.
    (bank * (1 - shuffle) * lerp(0.85, 1, run.offBag ?? 1) + 0.044 * run.balance) * stature,
    -0.27 * stature,
    0.27 * stature,
  )
  const span = 0.52 * stature
  const height = Math.sqrt(Math.max(0.12, span * span - lean * lean - inside * inside))
  return forward(heading).multiplyScalar(lean).addScaledVector(across(heading), inside).setZ(height)
}
