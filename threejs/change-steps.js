// Between innings the viewer owns the path. Integrate the speed ramps
// analytically so the body, step clock and animation all cover the same
// distance, including a short trip that never reaches a cruise.
import { CatmullRomCurve3 } from 'three'
import { across, angle, clamp, ease, forward, lerp, point, turn } from './motion.js'
import { HIP_HALF, legTarget, soleHeight, studShift, TOE_TURN, withinReach } from './legs.js'
import { PIT_STEPS, STEP_RISE, STEP_RUN, PIT_DEEP, pitLevel, stairClearance } from './dugout-layout.js'
import { locomotion } from './locomotion.js'
import { bounce, swingShoe } from './stride.js'

export const TURN_TIME = 0.58

// The door sits inside the pit. Allow time for each tread, even
// for an outfielder who will cover the grass at a run.
// `path` is his way there if it is not a straight line. Its end at the door is straight.
export function stairRoute(from, to, d, speed, entering, path) {
  // Approach a narrow flight squarely, then bend toward the destination
  // on the dirt. A hitter already has his own path via the on-deck circle.
  let approach
  if (!path) {
    const door = entering ? from : to
    const field = entering ? to : from
    const depth = door.clone().sub(d.mid).dot(d.out)
    const clear = door.clone().addScaledVector(d.face, depth + 1.25)
    const delta = field.clone().sub(door)
    if (Math.abs(delta.dot(d.along)) * (depth + .25) > Math.abs(delta.dot(d.out)) * .32) {
      const way = [door, clear, field]
      approach = path = pathThrough(entering ? way : way.reverse())
    }
  }
  const length = path?.length ?? from.distanceTo(to)
  const slope = Math.abs(path ? forward(path.at(entering ? 0.5 : length - 0.5).course).dot(d.out)
    : to.clone().sub(from).normalize().dot(d.out))
  if (length < 5 || slope < 0.08) return null
  const stairs = Math.min(length * 0.45, 1.86 / slope)
  const walk = Math.min(1.45, 0.92 / slope)
  const transition = Math.min(0.77, (length - stairs) / (speed + walk))
  const stop = Math.min(0.72, (length - stairs) / speed)
  const cruise = (length - stairs - (walk + speed) * transition / 2 - speed * stop / 2) / speed
  const segments = [[0.4, 0, walk], [stairs / walk - 0.2, walk, walk],
    [transition, walk, speed], [cruise, speed, speed], [stop, speed, 0]]
  return { segments, entering, approach, duration: segments.reduce((sum, [dt]) => sum + dt, 0) }
}

// Integrate each smoothstep exactly. The exit is the time reverse of
// the entrance, so both cross the threshold at walking speed.
function sample(segments, t) {
  let distance = 0
  for (const [dt, start, end] of segments) {
    if (t < dt) {
      const u = t / dt
      distance += start * t + (end - start) * dt * u ** 3 * (1 - 0.5 * u)
      return { distance, speed: lerp(start, end, ease(u, 0, 1)),
        drive: clamp((end - start) * 6 * u * (1 - u) / (9 * dt), -1, 1) }
    }
    distance += (start + end) * dt / 2
    t -= dt
  }
  return { distance, speed: 0, drive: 0 }
}

// Walk along a curve at an even pace. `at` gives the place and `way` the direction, both for 0 to 1.
function paced(at, way, steps, straight) {
  const marks = [{ distance: 0, position: at(0) }]
  for (let i = 1; i <= steps; i++) {
    const position = at(i / steps)
    const last = marks[i - 1]
    marks.push({ position, distance: last.distance + position.distanceTo(last.position) })
  }
  const length = marks[steps].distance
  return {
    length,
    at(distance) {
      const d = clamp(distance, 0, length)
      const i = Math.max(1, marks.findIndex((m) => m.distance >= d))
      const [a, b] = [marks[i - 1], marks[i]]
      const u = (d - a.distance) / (b.distance - a.distance)
      return { position: a.position.clone().lerp(b.position, u), course: turn(straight, angle(way((i - 1 + u) / steps)), 1) }
    },
  }
}

// A way with one bend, for a man who has to go around somebody. `bend` is how
// far, in metres, the bend pulls him to the right of the straight line.
export function bentPath(from, to, bend) {
  const straight = angle(to.clone().sub(from))
  const corner = point(from.clone().lerp(to, 0.5).setZ(0), straight, bend, 0, 0)
  const at = (u) => from.clone().multiplyScalar((1 - u) ** 2)
    .addScaledVector(corner, 2 * u * (1 - u)).addScaledVector(to, u ** 2).setZ(0)
  const way = (u) => corner.clone().sub(from).multiplyScalar(1 - u).add(to.clone().sub(corner).multiplyScalar(u))
  return paced(at, way, 80, straight)
}

// A smooth way through these places, one after the other.
export function pathThrough(places) {
  const curve = new CatmullRomCurve3(places.map((p) => p.clone().setZ(0)), false, 'centripetal')
  return paced((u) => curve.getPoint(u), (u) => curve.getTangent(u), 40 * (places.length - 1),
    angle(places.at(-1).clone().sub(places[0])))
}

// Where a man is, and which way he goes, this far along his way.
function placeAt({ from, route, path = route?.approach }, course, distance) {
  return path ? path.at(distance) : { position: point(from, course, 0, distance, 0), course }
}

export function moverMotion({ from, to, depart, arrive, finalFacing, route, path = route?.approach }, t) {
  const delta = to.clone().sub(from).setZ(0)
  const length = path?.length ?? delta.length()
  const straight = length > 0.001 ? angle(delta) : finalFacing
  const span = Math.max(0.001, arrive - depart)
  const ramp = Math.min(0.76, span * 0.34)
  const peak = length / (span - ramp)
  const segments = route?.segments ?? [[ramp, 0, peak], [span - 2 * ramp, peak, peak], [ramp, peak, 0]]
  const reverse = route && !route.entering
  const elapsed = clamp(t - depart, 0, span)
  const state = sample(segments, reverse ? span - elapsed : elapsed)
  const distance = t <= depart ? 0 : t >= arrive ? length : reverse ? length - state.distance : state.distance
  const bent = path?.at(distance)
  const course = bent?.course ?? straight
  const position = bent?.position ?? from.clone().lerp(to, length ? distance / length : 0).setZ(0)
  const yaw = turn(course, finalFacing, 1) - course
  const heading = course + yaw * ease(t - arrive, 0, TURN_TIME)
  const drive = reverse ? -state.drive : state.drive
  return { position, speed: state.speed, distance, heading, course, yaw, drive,
    moving: state.speed > 0.12, arrived: t >= arrive }
}

// Test the heel and toe against the stair treads, including the 15 mm
// concrete curb. A planted shoe takes the higher of the two surfaces.
export function tread(foot, specs, soften = false) {
  for (const d of specs) {
    if (!d) continue
    const v = foot.clone().sub(d.plateOrigin)
    const along = v.dot(d.awayAlong)
    const out = v.dot(d.out)
    if (along < 0 || along > d.length || out > PIT_DEEP) continue
    if (out < -0.29) continue
    if (out < -0.22) return soften ? 0.015 * ease(out, -0.29, -0.22) : 0
    if (out <= 0) return 0.015
    const offset = along - d.length / 2
    if (out >= (PIT_STEPS - 1) * STEP_RUN + .085 || stairClearance(d.length, offset) < 0)
      return pitLevel(d.length, offset, out)
    const step = Math.min(PIT_STEPS, 1 + Math.floor(out / STEP_RUN))
    const above = step === 1 ? 0.015 : -STEP_RISE * (step - 1)
    const lip = (step - 1) * STEP_RUN
    return lerp(above, -STEP_RISE * step, soften ? ease(out, lip, lip + 0.085) : 1)
  }
  return 0
}

// The length of a step in metres at a speed in m/s, for a man of standard
// stature. Players on film walk with a stride of 1.05 to 1.15 s and jog with one
// of 0.62 to 0.77 s (MOTION-REFERENCES.md, "Walk and jog beside real players").
const STEP = [[1, 0.62], [1.45, 0.8], [1.9, 0.89], [2.6, 0.97], [3.4, 1.16], [4.8, 1.52], [6.2, 1.8]]
function stepLength(speed) {
  const i = clamp(STEP.findIndex(([at]) => speed < at), 1, STEP.length - 1)
  const [a, b] = speed >= STEP.at(-1)[0] ? [STEP.at(-1), STEP.at(-1)] : [STEP[i - 1], STEP[i]]
  return lerp(a[1], b[1], clamp((speed - a[0]) / (b[0] - a[0] || 1), 0, 1))
}
// The first and the last steps of a way are shorter.
const SHORT_ENDS = [0.62, 0.86]

// Where the hips are over a print: this far behind it as the foot lands, and this
// far past it as the toe leaves, at a walk and at a jog. Shares of stature.
const LANDS = [0.39, 0.3]
const LEAVES = [0.53, 0.57]
// The pitch of the shoe at both ends of a support, in radians, toes down. He
// lands on his heel with the toes up and leaves off the toe.
const STRIKE = [-0.4, -0.14]
const TOE_OFF = [0.95, 0.95]
// How far into the support the sole comes flat, and the heel comes up again.
const FLAT = 0.13
const HEEL_UP = [0.6, 0.34]
// Hips over a straight support leg, and how much lower with the feet apart: a
// walk goes over each leg like a pole. Shares of stature, over a flat shoe.
const ANKLE = 0.092
const WALK_HIGH = 0.881
const WALK_DROP = 0.072
// Hips as a running foot lands or leaves.
const JOG_HIPS = 0.846
const STAND_HIPS = 0.857
// How much less than in the recordings the foot of a walker comes up. Players
// skim the ground with it.
const SKIM = 0.55

const plans = new WeakMap()

// A station marks mid-support, in metres along the route. Insert extra
// stations at tread centres so a jogging stride never skips the stairs.
function footfalls(mover, specs, stature, course) {
  const cached = plans.get(mover)
  if (cached?.specs === specs) return cached
  const { from, to, speed, route, path = route?.approach } = mover
  const length = path?.length ?? from.distanceTo(to)
  const step = stature * stepLength(speed)
  const anchors = [0, length]
  for (const d of specs) {
    if (!d) continue
    if (path) {
      // Where he comes to the middle of each tread.
      const outAt = (distance) => {
        const from = path.at(distance).position.sub(d.plateOrigin)
        const along = from.dot(d.awayAlong)
        return along > 0 && along < d.length ? from.dot(d.out) : NaN
      }
      // The generated approach crosses one flight between its landing
      // and the first bend. Long trips across the outfield need no scan
      // beyond this short section. Bespoke hitter paths still get checked
      // from end to end.
      const first = route?.approach && !route.entering ? Math.max(.2, length - 3) : .2
      const last = route?.approach && route.entering ? Math.min(length - .18, 3) : length - .18
      for (let at = first; at < last; at += .02) {
        const [a, b] = [outAt(at - 0.02), outAt(at)].map((out) => out / STEP_RUN - 0.5)
        if (Math.floor(a) !== Math.floor(b) && Math.min(a, b) > -1.5 && Math.max(a, b) < PIT_STEPS) anchors.push(at)
      }
      continue
    }
    const start = from.clone().sub(d.plateOrigin).dot(d.out)
    const slope = forward(course).dot(d.out)
    if (Math.abs(slope) < 0.001) continue
    for (let i = -1; i < PIT_STEPS; i++) {
      const at = ((i + 0.5) * STEP_RUN - start) / slope
      if (at < 0.18 || at > length - 0.18) continue
      const along = point(from, course, 0, at, 0).sub(d.plateOrigin).dot(d.awayAlong)
      if (along > 0 && along < d.length) anchors.push(at)
    }
  }
  anchors.sort((a, b) => a - b)
  const stations = [0]
  for (let i = 1; i < anchors.length; i++) {
    const a = anchors[i - 1], span = anchors[i] - a
    const stair = tread(placeAt(mover, course, (a + anchors[i]) / 2).position, specs)
    const size = stair ? 0.45 : step
    // Shares of a full step.
    const shares = [i === 1 ? SHORT_ENDS : [], i === anchors.length - 1 ? SHORT_ENDS : []]
    const saved = shares.flat().reduce((sum, share) => sum + 1 - share, 0)
    const n = Math.max(1, Math.round(span / size + (stair || span < 4 * size ? 0 : saved)))
    const parts = Array(n).fill(1)
    if (!stair && n > 4) shares.forEach((list, end) => list.forEach((share, k) => { parts[end ? n - 1 - k : k] = share }))
    const whole = parts.reduce((sum, share) => sum + share, 0)
    let at = 0
    for (const share of parts) stations.push(a + span * (at += share) / whole)
  }
  const plan = { specs, stations, slopes: slopesOf(stations), supports: new Map() }
  plans.set(mover, plan)
  return plan
}

// His way as a smooth curve of the steps: metres per step at each station, so
// that a longer step does not begin with a jerk of the whole body.
const slopesOf = (stations) => stations.map((d, j) => {
  const before = d - (stations[j - 1] ?? NaN)
  const after = (stations[j + 1] ?? NaN) - d
  return 2 / (1 / (before || after) + 1 / (after || before))
})
function distanceAt({ stations, slopes }, phase) {
  const last = stations.length - 1
  const j = clamp(Math.floor(phase), 0, last - 1)
  const u = clamp(phase - j, 0, 1)
  const [a, b] = [stations[j], stations[j + 1]]
  return a + (b - a) * u * u * (3 - 2 * u) + slopes[j] * u * (1 - u) ** 2 - slopes[j + 1] * u * u * (1 - u)
}
function phaseAt(plan, distance) {
  const last = plan.stations.length - 1
  if (distance <= 0) return 0
  if (distance >= plan.stations[last]) return last
  let [low, high] = [plan.stations.findLastIndex((d) => d <= distance), 0]
  high = low + 1
  for (let i = 0; i < 40; i++) {
    const mid = (low + high) / 2
    if (distanceAt(plan, mid) < distance) low = mid
    else high = mid
  }
  return (low + high) / 2
}

// He brings the other foot up beside the last print, flat.
const beside = (last) => ({ lands: last - 0.05, leaves: Infinity, strike: 0, off: 0, heelUp: 0 })

const flat = []
export function changeSteps(mover, t, motion, style, specs = flat) {
  const { distance, course, speed, yaw } = motion
  const { stature, build } = style
  const plan = footfalls(mover, specs, stature, course)
  const { stations } = plan
  const last = stations.length - 1
  const phase = phaseAt(plan, distance)
  const i = Math.min(last - 1, Math.floor(phase))
  const weights = locomotion(speed)
  const run = weights.jog + weights.sprint
  const travel = 1 - weights.idle
  const cycle = Math.PI * phase
  // At a walk the foot already lands close to the centre line. A smaller
  // shift carries the belt, its tilt and the shoulders together over it.
  const walking = 1 - ease(mover.speed, 1.8, 2.6)
  const support = -Math.cos(cycle) * travel * (1 - 0.4 * walking)
  const elapsed = t - mover.arrive
  const turning = ease(Math.abs(yaw), 0, 0.35)
  const lead = Math.sign(yaw)
  const pivot = Math.sin(Math.PI * clamp(elapsed / TURN_TIME, 0, 1)) * turning
  const balance = support - lead * pivot * Math.cos(Math.PI * clamp(elapsed / TURN_TIME, 0, 1))
  const surface = (foot, toe) => Math.max(
    tread(foot, specs, true),
    tread(point(foot, toe, 0, -0.09, 0), specs, true),
    tread(point(foot, toe, 0, 0.2, 0), specs, true),
  )
  const place = (j) => placeAt(mover, course, stations[clamp(j, 0, last)])
  const mark = (j, side, toe = place(j).course) => {
    // Give a walker a little more space between his cleats. Use the
    // route's pace so a slowing body cannot move a foot already down.
    const width = j <= 0 || j >= last ? 0.155 : 0.055 + 0.018 * walking
    const { position: mid } = place(j)
    const foot = point(mid, toe, side * width, 0, 0)
    // Centre the whole sole, including the longer toe box, on the
    // tread. Correct for a diagonal approach before locking the mark.
    for (const d of specs) {
      if (!d) continue
      const offset = mid.clone().sub(d.plateOrigin)
      if (offset.dot(d.awayAlong) < 0 || offset.dot(d.awayAlong) > d.length) continue
      const out = offset.dot(d.out)
      if (out <= 0 || out >= STEP_RUN * (PIT_STEPS - 1)) continue
      const center = (Math.floor(out / STEP_RUN) + 0.5) * STEP_RUN
      const actual = point(foot, toe, 0, 0.058, 0).sub(d.plateOrigin).dot(d.out)
      foot.addScaledVector(d.out, center - actual)
    }
    const floor = surface(foot, toe)
    return foot.setZ(floor + 0.092)
  }

  // How much of a run the steps on either side of a print are, from their length.
  const span = (k) => stations[clamp(k + 1, 1, last)] - stations[clamp(k, 0, last - 1)]
  const running = (k) => ease(span(k) / stature, 0.88, 1.12)
  const of = ([walk, jog], share) => lerp(walk, jog, share)
  // A step from one tread to another, or a short one to a stop, keeps the shoe flat.
  const level = (j) => Math.abs(mark(j, 1).z - mark(j + 2, 1).z) < 0.02 ? 1 : 0
  const rolls = (k) => ease(span(k) / stature, 0.3, 0.6)
  // The support on print j in steps: when he lands on it and when he leaves it,
  // and the pitch of the shoe at both. At a walk two supports overlap. At a run
  // the gap between them is the flight.
  const supportOf = (j) => plan.supports.get(j) ?? plan.supports.set(j, supportAt(j)).get(j)
  function supportAt(j) {
    const [before, after] = [running(j - 1), running(j)]
    const into = level(j - 2)
    const away = level(j)
    const lands = j <= 0 ? -Infinity : into
      ? Math.max(phaseAt(plan, stations[j] - of(LANDS, before) * stature), j - 0.5)
      : j - Math.min(0.39, 0.32 * stature / span(j - 1))
    const leaves = j < 0 ? 0 : j >= last ? Infinity : away
      ? Math.min(phaseAt(plan, stations[j] + of(LEAVES, after) * stature), j + 0.66, last - 0.12)
      : j + Math.min(0.39, 0.32 * stature / span(j))
    return {
      lands, leaves,
      strike: j <= 0 ? 0 : of(STRIKE, before) * into * rolls(j - 1),
      off: j >= last ? 0 : of(TOE_OFF, after) * away * rolls(j),
      heelUp: of(HEEL_UP, after),
    }
  }
  const pitchOn = ({ lands, leaves, strike, off, heelUp }, at) => {
    const from = Math.max(lands, 0)
    const u = clamp((at - from) / Math.max(1e-6, Math.min(leaves, last) - from), 0, 1)
    return strike * (1 - ease(u, 0, 2 * FLAT)) + off * Math.max(0, (u - heelUp) / (1 - heelUp)) ** 2.2
  }
  // The shoe rolls on its studs.
  const onPrint = (print, toe, heel) => print.clone()
    .addScaledVector(forward(toe), studShift(heel)).setZ(print.z - 0.092 + soleHeight(heel))
  const rate = Math.max(0.6, speed / span(i))

  // The height of the hips over the ground along the way. Steps per second are
  // those of his full speed: they do not fall slower as he stops.
  const beat = mover.speed / (stature * stepLength(mover.speed))
  function ride(at) {
    const k = clamp(Math.floor(at), 0, last - 1)
    const share = lerp(running(Math.round(at) - 1), running(Math.round(at)), clamp(at - Math.round(at) + 0.5, 0, 1))
    const apart = span(k) / stature
    const walk = WALK_HIGH - WALK_DROP * apart * apart * Math.abs(Math.sin(Math.PI * at)) ** 2.8
    let height = walk
    if (share) {
      const j = clamp(Math.round(at), 0, last)
      const on = [j - 1, j, j + 1].map((n) => clamp(n, 0, last)).map(supportOf)
      const now = at < on[1].lands ? 0 : 1
      const { lands, leaves } = on[now]
      const [from, to] = [Math.max(0, lands), Math.min(last, leaves)]
      const before = Math.max(0, from - Math.max(0, Math.min(last, on[now - 1]?.leaves ?? from - (on[1].lands - on[0].leaves))))
      const after = Math.max(0, Math.min(last, on[now + 1].lands) - to)
      height = lerp(walk, JOG_HIPS + bounce((at - from) / beat, (to - from) / beat, before / beat, after / beat) / stature, share)
    }
    return ANKLE + stature * lerp(STAND_HIPS, height, travel)
  }

  function target(side) {
    let j = (i % 2 ? 1 : -1) === side ? i : i - 1
    if (j >= 0 && phase < supportOf(j).lands) j -= 2
    else if (j + 2 <= last && phase >= supportOf(j + 2).lands) j += 2
    const from = supportOf(j), to = j + 2 > last ? beside(last) : supportOf(j + 2)
    const a = mark(j, side), b = mark(j + 2, side)
    const start = Math.max(0, from.leaves), end = Math.max(start + 0.05, to.lands)
    const u = start < last ? clamp((phase - start) / (end - start), 0, 1) : 0
    const [toeOff, toeOn] = [place(j).course, place(j + 2).course]
    let toe = lerp(toeOff, toeOn, ease(u, 0, 1))
    const rise = b.z - a.z
    let ankle, heel
    if (Math.abs(rise) < 0.02) {
      const ground = (at) => lerp(a.z, b.z, at) - 0.092
      if (!u) heel = pitchOn(from, phase)
      if (!u) ankle = onPrint(a, toe, heel)
      else if (u === 1) {
        heel = pitchOn(to, phase)
        ankle = onPrint(b, toe, heel)
      } else {
        const seconds = (end - start) / rate
        const h = 0.01
        const roll = (print, way, support, at, back) => {
          const [p, q] = [at - (back ? h : 0), at + (back ? 0 : h)]
            .map((x) => onPrint(print, way, pitchOn(support, x)))
          return q.sub(p).multiplyScalar(rate / h)
        }
        const shoe = swingShoe(u, seconds, Math.max(0.9, speed), stature, (s) => {
          const at = lerp(start, end, s)
          const { position, course: way } = placeAt(mover, course, distanceAt(plan, at))
          return {
            joint: point(position, way, side * HIP_HALF * build, 0, ground(s) + ride(at)),
            ahead: forward(way), out: across(way).multiplyScalar(side),
          }
        }, {
          ankle: onPrint(a, toeOff, pitchOn(from, start)), heel: pitchOn(from, start),
          velocity: roll(a, toeOff, from, start, true),
        }, {
          ankle: onPrint(b, toeOn, to.strike), heel: to.strike,
          velocity: j + 2 >= last ? b.clone().setScalar(0) : roll(b, toeOn, to, end, false),
        }, SKIM * (1 - running(j + 1)))
        ankle = shoe.ankle
        // The shoe goes round the planted one, which stands near the same line.
        ankle.addScaledVector(across(course), side * 0.02 * Math.sin(Math.PI * u) ** 2)
        // From a stand, or to one, the foot only steps.
        const step = rolls(clamp(j + 1, 0, last - 1)) * travel
        heel = shoe.heel * step
        ankle.lerp(a.clone().lerp(b, ease(u, 0, 1)).setZ(ground(u) + 0.092 + 0.06 * Math.sin(Math.PI * u) ** 2), 1 - step)
        ankle.z = Math.max(ankle.z, ground(u) + soleHeight(heel) +
          0.0004 * ease(Math.min(u, 1 - u), 0, 0.01) + 0.012 * Math.sin(Math.PI * u) ** 2)
      }
    } else {
      const arc = Math.sin(Math.PI * u)
      // The trailing shin folds while the thigh comes forward. Recover
      // the heel behind the hip before reaching ahead for the next plant.
      const swing = ease(u, 0, 1) - 0.063 * run * arc * arc
      ankle = a.clone().lerp(b, swing)
      ankle.addScaledVector(across(course), side * 0.02 * arc)
      // Lift early on ascent and clear the lip before descending.
      ankle.z = lerp(a.z, b.z, rise > 0 ? ease(u, 0, 0.42) : ease(u, 0.46, 1))
      heel = arc * ((0.37 + 0.67 * run) * Math.cos(Math.PI * u) + 0.34 * run)
      toe = lerp(toeOff, toeOn, swing)
      ankle.addScaledVector(forward(toe), studShift(heel))
      const clearance = 0.082 + (0.133 * run + 0.095 * weights.sprint) * (1.84 - 1.74 * u)
      ankle.z += soleHeight(heel) - 0.092 + arc * arc * clearance
      // On the way down the stairs the shoe goes over the curb, it does not scrape along it.
      ankle.z = Math.max(ankle.z, surface(ankle, toe) + soleHeight(heel) + 0.03 * arc)
    }

    // Replant the inside shoe first. Split a large reversal into two
    // steps per foot so neither knee has to swivel through half a turn.
    if (elapsed > 0 && yaw) {
      const turns = Math.abs(yaw) > 1.75 ? 2 : 1
      const beat = clamp(elapsed / TURN_TIME, 0, 1) * 2 * turns
      const offset = side === lead ? 0 : 1
      const k = Math.min(turns - 1, Math.floor(beat / 2))
      const v = clamp(beat - 2 * k - offset, 0, 1)
      toe = course + yaw * (k + ease(v, 0, 1)) / turns
      ankle.copy(mark(last, side, toe))
      ankle.z += 0.065 * turning * Math.sin(Math.PI * v) ** 2
    }
    return { ankle, heel, toe }
  }
  const targets = [-1, 1].map(target)
  function solve(pelvis, hips) {
    return targets.map(({ ankle, heel, toe }, index) => {
      const side = index ? 1 : -1
      const hip = point(pelvis, hips, side * HIP_HALF * build, 0, side * 0.014 * balance)
      // On a tight bend the hips take the back shoe round with them. It turns on its studs.
      const far = turn(hips, toe, 1) - hips
      const held = hips + clamp(far, -TOE_TURN, TOE_TURN)
      if (Math.abs(far) > TOE_TURN) ankle.addScaledVector(forward(held).sub(forward(toe)), studShift(heel))
      withinReach(hip, ankle, 0.443 * stature, 1, 1)
      const floor = surface(ankle, toe)
      ankle.z = Math.max(ankle.z, floor + soleHeight(heel))
      ankle.z -= floor
      const leg = legTarget(hip.clone().setZ(hip.z - floor), ankle, toe, heel, hips, 0.443 * stature, side * 0.03)
      for (const v of [leg.hip, leg.ankle, leg.knee, leg.print]) v.z += floor
      leg.floor = floor
      return leg
    })
  }
  return { solve, cycle, phase, run, travel, balance, pivot, weights, height: ride(phase) }
}
