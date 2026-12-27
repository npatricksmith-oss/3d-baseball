import { cleatRise } from './cleat.js'
import { liftLeg, soleHeight, solveLeg } from './legs.js'
import { across, ease, forward, lerp, turn } from './axes.js'
export { across, angle, clamp, ease, forward, lerp, turn } from './axes.js'

export const point = (base, heading, side, distance, height) =>
  base
    .clone()
    .addScaledVector(across(heading), side)
    .addScaledVector(forward(heading), distance)
    .setZ(base.z + height)

// Cubic keys for a wrist passing through a fixed release point. Using the
// neighbouring key times keeps velocity continuous across uneven spacing.
export function path(t, keys) {
  const i = keys.findIndex(([at]) => t < at)
  if (i < 0) return keys.at(-1)[1].clone()
  if (i === 0) return keys[0][1].clone()
  const [t0, p0] = keys[Math.max(0, i - 2)]
  const [t1, p1, velocity1] = keys[i - 1]
  const [t2, p2, velocity2] = keys[i]
  const [t3, p3] = keys[Math.min(i + 1, keys.length - 1)]
  const dt = t2 - t1
  const u = (t - t1) / dt
  const slope1 =
    velocity1 ??
    p2
      .clone()
      .sub(p0)
      .divideScalar(t2 - t0)
  const slope2 =
    velocity2 ??
    p3
      .clone()
      .sub(p1)
      .divideScalar(t3 - t1)
  return p1
    .clone()
    .lerp(p2, u * u * (3 - 2 * u))
    .addScaledVector(slope1, dt * u * (1 - u) ** 2)
    .addScaledVector(slope2, dt * u * u * (u - 1))
}

// Project a bend direction onto the plane normal to the limb. Soften the
// last few cm of extension to avoid locking the elbow at maximum reach.
export function joint(a, b, pole, length) {
  const axis = b.clone().sub(a)
  const half = axis.length() / 2
  axis.normalize()
  // When the hand folds back to the shoulder the axis is ill-defined.
  // Fade out the projection there to keep the elbow on the outside.
  pole.addScaledVector(axis, -pole.dot(axis) * ease(half, 0.07, 0.223)).normalize()
  // Smooth the transition to the minimum bend, particularly as a
  // sprinting leg straightens twice per step. A hard max pops the knee.
  const flex = length ** 2 - half ** 2 - 0.0016
  const bend = Math.sqrt(0.0016 + 0.5 * (flex + Math.hypot(flex, 0.009)))
  return a.clone().lerp(b, 0.5).addScaledVector(pole, bend)
}

// Unwrap each change of direction once, then spread it over the steps
// around that knot. At a stop the last heading survives even when two
// adjacent positions coincide. The immutable track is the only cache key.
const courses = new WeakMap()
// Fielders who turn with an eye on the ball, by track (watchBall).
const watched = new WeakMap()

export function course(track, t, turnWindow = 0.2) {
  if (!courses.has(track)) {
    const keys = []
    for (const { start, heading: way } of travel(track)) {
      const prev = keys.at(-1)?.heading ?? way
      const heading = turn(prev, way, 1)
      if (!keys.length || Math.abs(heading - prev) > 0.0001)
        keys.push({ start, heading, change: heading - prev })
    }
    courses.set(track, withFirst(keys))
  }
  const { keys, first } = watched.get(track) ?? courses.get(track)
  if (!keys.length) return null
  return {
    heading: courseAngle(keys, t, turnWindow), start: keys[0].start, first, watched: watched.has(track),
  }
}

// The way a fielder faces to take the ball at `at`. Without a plan, or for
// a second play, he turns the nearest way from his heading a little before.
export function receiving(track, at, incoming, heading) {
  return watched.get(track)?.receive(at, incoming) ?? turn(heading, incoming, 1)
}

// A runner who stops on a base to tag up turns to the next one as he gets there,
// at `at`, and not only when he sets off at `leave`. `line` is the way he will
// run. From straight behind him he turns through `side` (1 is his right), where
// the ball is.
export function faceOnward(track, at, leave, line, side) {
  if (watched.has(track)) return
  course(track, at)
  const { keys } = courses.get(track)
  const before = keys.filter(({ start }) => start < at - 0.05)
  const from = before.at(-1)?.heading ?? line
  let heading = turn(from, line, 1)
  if (Math.abs(heading - from) > 2.4 && Math.sign(from - heading) !== side) heading += 2 * Math.PI * Math.sign(from - heading)
  const turned = [...before, { start: at, heading, change: heading - from }]
  for (const { start, heading: way } of keys)
    if (start > leave + 0.05) {
      const last = turned.at(-1).heading
      const next = turn(last, way, 1)
      turned.push({ start, heading: next, change: next - last })
    }
  watched.set(track, withFirst(turned))
}

const withFirst = (keys) =>
  ({ keys, first: keys.length ? courseAngle(keys, keys[0].start + 0.179, 0.2) : 0 })

// The direction and speed of each recorded step that covers ground.
function travel(track) {
  const steps = []
  for (let i = 1; i < track.length; i++) {
    const [start, a] = track[i - 1]
    const [end, b] = track[i]
    const dx = b[0] - a[0],
      dy = b[1] - a[1]
    const speed = Math.hypot(dx, dy) / (end - start)
    if (end <= start || speed < 0.12) continue
    // An initial read step can be a centimetre out and back.
    // Follow the recorded positions, but choose the running direction
    // from the first stride. The tiny reversal can add an entire spin.
    if (!steps.length && Math.hypot(b[0] - track[0][1][0], b[1] - track[0][1][1]) < 0.043) continue
    steps.push({ start, end, from: a, to: b, speed, heading: Math.atan2(dy, -dx), off: Math.hypot(b[0] - track[0][1][0], b[1] - track[0][1][1]) })
  }
  return withoutRocking(steps.slice(creeps(steps)))
}

// A man who stands and only shifts his weight a few centimetres out and back does not
// turn round for it. So a move that ends within this many metres of where he stood, and
// never goes farther, gives no new direction.
const ROCKS_M = 0.25
function withoutRocking(steps) {
  const kept = []
  for (let i = 0; i < steps.length;) {
    let j = i + 1
    while (j < steps.length && steps[j].start - steps[j - 1].end < 0.01) j++
    const move = steps.slice(i, j)
    const [x, y] = move[0].from
    if (!i || move.some(({ to }) => Math.hypot(to[0] - x, to[1] - y) > ROCKS_M)) kept.push(...move)
    i = j
  }
  return kept
}

// How many of his first steps are a creep of a few centimetres another way before he
// runs. He does not turn with them: he would go round the long way to the run.
const CREEP = { speed: 0.7, ground: 0.2, turned: 1 }
function creeps(steps) {
  const run = steps.findIndex(({ off }) => off > CREEP.ground)
  const other = steps.findLastIndex(({ heading }, i) => i < run && Math.abs(turn(0, heading - steps[run].heading, 1)) > CREEP.turned)
  return steps.slice(0, other + 1).some(({ speed }) => speed > CREEP.speed) ? 0 : other + 1
}

// Slower than this (m/s) for at least this long (s), a fielder is
// shuffling or stepping back under the ball, not running somewhere.
const DRIFT = { speed: 1.5, time: 0.6 }

// What it costs him to break the long way round from his ready stance, as a square of radians.
const LONG_WAY = 25

// Turn a fielder no farther round than the play needs. Taking the nearest
// way at every bend adds up: out for a pop fly, a step back and a step in
// took him right round with his back to the ball. `facing` is his ready
// stance, `sight(t)` the direction to the ball, `until` when the ball is
// taken and `taking` the way he faces if he is the one who takes it, and
// when he starts to turn there. Steps after that do not count: his chest
// no longer follows them. Nobody turns for a step he takes after `contact`
// until the ball has been hit: that would give the play away (#164).
// `relay` is for a man who goes out for an outfielder's throw: from `relay.from`
// to `relay.stop`, over his last steps, he turns to the thrower. After that he
// keeps facing the ball through small steps, until he has to run for it. A man who
// lets the throw go by (`relay.lets`) turns after it from where he stands.
// `idle.until` is how long a man standing still has something to watch.
// `throws` are his own throws: the way each one leaves him facing, and when.
export function watchBall(track, facing, sight, until, taking, contact = -Infinity, relay = null, idle = { until }, throws = []) {
  if (watched.has(track)) return
  const steps = travel(track)
  // Keep the break from the ready stance. After it, a man who only
  // drifts faces the ball and moves his feet under himself.
  for (let i = 1; i < steps.length; i++) {
    if (steps[i].speed >= DRIFT.speed) continue
    let j = i
    while (steps[j + 1]?.speed < DRIFT.speed && steps[j + 1].start - steps[j].end < 0.5) j++
    if (steps[j].end - steps[i].start >= DRIFT.time)
      for (let k = i; k <= j; k++) if (steps[k].start < until) steps[k].heading = sight(steps[k].start)
    i = j
  }
  if (relay)
    for (let i = 0, j; i < steps.length; i = j) {
      const after = steps[i].start > relay.stop
      for (j = i + 1; j < steps.length && steps[j].start > relay.stop === after && steps[j].start - steps[j - 1].end < 0.15;) j++
      const move = steps.slice(i, j)
      if (after && move.some(({ speed }) => speed > 4)) continue
      for (const step of move) if (step.start >= relay.from && step.start < until) step.heading = relay.sight(step.start)
    }
  standing(steps, facing, sight, contact, taking, relay, idle)
  const settling = (step) => taking && step.start >= taking.from && step.start < until
  const choices = steps.filter((step) => !settling(step))
  if (taking) {
    const i = choices.findIndex((step) => step.start >= until)
    choices.splice(i < 0 ? choices.length : i, 0, taking)
  }
  // His next run turns him from the way he threw, not from the way he had come
  // to the ball. Without it he went right round as he ran in after his throw.
  for (const thrown of throws)
    for (const list of [choices, steps]) {
      const i = list.findIndex((step) => step !== taking && step.start >= thrown.start)
      list.splice(i < 0 ? list.length : i, 0, thrown)
    }
  // Choose all the turns together, weighing how far round he goes in the
  // whole play against how long each turn is. A few of the best sets of
  // turns so far are enough to carry from one step to the next.
  const ready = { heading: facing, turned: 0, lo: facing, hi: facing, long: 0, cost: 0 }
  let plans = [ready]
  for (const { heading, start, thrown } of choices) {
    const next = []
    for (const from of plans) {
      const near = turn(from.heading, heading, 1)
      const change = near - from.heading
      // The other way round, unless that is all but a full circle. Before
      // the ball is hit he cannot know which way the play will take him.
      // He throws the nearest way round from the catch.
      const ways = Math.abs(change) > 0.8 && !(start < contact) && !thrown ? [near, near - Math.sign(change) * 2 * Math.PI] : [near]
      for (const way of ways) {
        const turned = from.turned + (way - from.heading) ** 2
        const lo = Math.min(from.lo, way)
        const hi = Math.max(from.hi, way)
        // Out of his ready stance he breaks the short way, even when his route comes round later.
        const long = from.long + (from === ready && Math.abs(way - facing) > Math.PI ? LONG_WAY : 0)
        next.push({ heading: way, turned, lo, hi, long, cost: turned + (hi - lo) ** 2 + long, from })
      }
    }
    plans = next.sort((a, b) => a.cost - b.cost).slice(0, 16)
  }
  const chosen = new Map()
  for (let i = choices.length - 1, plan = plans[0]; i >= 0; i--, plan = plan.from)
    chosen.set(choices[i], plan.heading)
  const keys = []
  // He does not turn for a run before he can know of it: from the hit, and
  // out for an outfielder's throw, from the moment the ball leaves the hand.
  const known = (start) => start < contact ? -Infinity : relay && start >= relay.throwAt ? relay.throwAt : contact
  // His last steps to the ball can end a whole turn from the way he is to take it.
  // From them he turns the short way, so that he does not spin round as he sets off.
  let whole = 0
  for (const step of steps) {
    const prev = keys.at(-1)?.heading ?? facing
    if (keys.length && step.start >= until && settling(keys.at(-1).step))
      whole = turn(prev, chosen.get(step), 1) - chosen.get(step)
    const heading = chosen.has(step) ? chosen.get(step) + whole : turn(prev, step.heading, 1)
    keys.push({ step, start: step.start, heading, change: heading - prev, from: known(step.start) })
  }
  watched.set(track, {
    ...withFirst(keys.filter((key, i) => !i || Math.abs(key.change) > 0.0001)),
    // The way he faces to take the ball, on the same turn as the route.
    receive: (at, incoming) => (taking && at === until ? turn(chosen.get(taking), incoming, 1) : null),
  })
}

// A few steps to the side for a throw (wide-throw.js) do not turn him: he faces
// the way he does on the path without them.
export function faceAsOn(path, track) {
  watched.set(track, watched.get(path))
}

// A man who stops while the play goes on turns to face it, and turns again
// when the ball has gone well round him: his neck alone reaches 77 degrees.
// He needs time for it before he runs again or takes the ball. OFF is how far
// round the ball has to be before he moves his feet, in radians, LATE how long
// he takes to see it, and STAND the shortest stop worth turning for, in s.
const OFF = 0.7
const LATE = 0.2
const STAND = 1
function standing(steps, facing, sight, contact, taking, relay, { pitcher, until }) {
  // A pitcher who has not moved off yet is still finishing his delivery.
  if (!Number.isFinite(contact) || (pitcher && !steps.length)) return
  const last = taking ? taking.from : until
  if (!Number.isFinite(last)) return
  const stops = [...steps.keys(), steps.length].map((i) => ({
    from: Math.max(contact + LATE, i ? steps[i - 1].end - 0.1 : -Infinity),
    to: Math.min(last, steps[i]?.start ?? Infinity),
    heading: i ? steps[i - 1].heading : facing,
  }))
  for (const { from, to, heading } of stops) {
    if (!(to - from >= STAND) || (pitcher && from < contact + 1) || (relay && !relay.lets && to > relay.from)) continue
    let at = heading
    for (let t = from; t < to - 0.8; t += 0.1) {
      const toward = sight(t)
      if (Math.abs(turn(at, toward, 1) - at) < OFF) continue
      steps.push({ start: t + 0.2, end: t + 0.6, speed: 0, heading: at = toward })
      t += 0.5
    }
  }
  steps.sort((a, b) => a.start - b.start)
}

function courseAngle(keys, t, turnWindow) {
  let heading = keys[0].heading
  for (let i = 1; i < keys.length && keys[i].start < t + turnWindow; i++) {
    const { start, change, from = -Infinity } = keys[i]
    // Give a runner several steps to reverse after running through
    // the bag. Ordinary corners and defensive reactions stay quick.
    const span = lerp(0.2, turnWindow, ease(Math.abs(change), 0.95, 2.75))
    heading += change * ease(t, Math.max(from, start - span), start + span)
  }
  return heading
}

// The route has already chosen which way to turn, sometimes through
// more than 180°. Taking a shorter arc sends the knee the opposite way.
// Start rotating the shoe at heel lift on a long pivot.
export function stepTurn(from, to, u, travel) {
  const turning = lerp(travel, u, 0.74 * ease(Math.abs(to - from), 1.6, Math.PI))
  return from + (to - from) * turning
}

// Distance from a planned landing to the nearest raised bag.
export function bagDistance({ x, y }, base) {
  if (!base) return Infinity
  const d = base / Math.SQRT2
  return Math.min(Math.hypot(Math.abs(x) - d, y - d), Math.hypot(x, y - 2 * d))
}

// Offset from the nearest raised bag in either batter's local space.
export function bagOffset(position, base) {
  const d = base / Math.SQRT2
  const { x, y } = position
  return y > 1.5 * d
    ? position.clone().set(x, y - 2 * d, 0)
    : position.clone().set(x - Math.sign(x) * d, y - d, 0)
}

// The recorded roots are on the playing plane. A cleat landing on one
// of the three raised, 45-degree bags needs another 9 cm of clearance.
// The two corner bases are symmetric, including in reflected batter space.
export function fitToBase(leg, base) {
  const { hip, ankle, knee, toe } = leg
  if (leg.runner || leg.fitStuds) {
    if (ankle.z > 0.34 || bagDistance(ankle, base) > 0.58) return
    const rise = cleatRise(leg, bagOffset(ankle, base))
    // A replay can stop just short of landing. Settle the last millimetre
    // onto the bag only if the studs will still clear the dirt. A shoe this
    // low is beside the bag, and one still swinging past the edge is not
    // landing. Neither is pulled down.
    if (rise < 0 && rise >= -0.001 && ankle.z > 0.15) {
      const ground = soleHeight(leg.heel) + 0.056 * Math.abs(Math.sin(leg.bank))
      if (ankle.z + rise >= ground) liftLeg(leg, rise * (1 - ease(leg.clear ?? 0, 0.03, 0.07)))
    }
    if (rise > 1e-7) {
      // Bending the knee can roll the shoe. Correct the remaining gap
      // at that angle, or keep the original pitch if it rolled off.
      const { bank } = leg
      solveLeg(leg, rise)
      // The first millimetres off the edge do not tip the shoe at once.
      leg.bank = lerp(bank, leg.bank, ease(rise, 0, 0.02))
      const residual = cleatRise(leg, bagOffset(ankle, base))
      if (Math.abs(residual) > 1e-7) {
        if (rise + residual > 0) liftLeg(leg, residual)
        else {
          solveLeg(leg)
          liftLeg(leg, rise)
        }
        // A shoe on its toes can roll again as the leg folds to that height.
        for (let i = 0; i < 4; i++) {
          const more = cleatRise(leg, bagOffset(ankle, base))
          if (Math.abs(more) <= 1e-7 || Math.abs(more) > 0.01) break
          liftLeg(leg, more)
        }
      }
    }
    return
  }
  const print = leg.print ?? ankle
  if (print.z >= 0.23) return
  const { x, y } = print.clone().addScaledVector(forward(toe), 0.048)
  const d = base / Math.SQRT2
  const distance =
    Math.min(Math.abs(Math.abs(x) - d) + Math.abs(y - d), Math.abs(x) + Math.abs(y - 2 * d)) /
    Math.SQRT2
  if (distance >= 0.33) return
  const rise = 0.09 * (1 - ease(distance, 0.229, 0.33)) * (1 - ease(print.z, 0.092, 0.23))
  if (!leg.print) {
    // A caller can also supply a measured, unrolled stance.
    leg.print = ankle.clone()
    leg.pitch = leg.heel ?? 0
    leg.opening = 0
    leg.length = (knee.distanceTo(hip) + knee.distanceTo(ankle)) / 2
  }
  solveLeg(leg, rise)
}
