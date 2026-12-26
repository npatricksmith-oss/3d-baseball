// Between innings the viewer owns the path. Integrate the speed ramps
// analytically so the body, step clock and animation all cover the same
// distance, including a short trip that never reaches a cruise.
import { CatmullRomCurve3 } from 'three'
import { across, angle, clamp, ease, forward, lerp, point, turn } from './motion.js'
import { HIP_HALF, legTarget, soleHeight, studShift, withinReach } from './legs.js'
import { PIT_STEPS, STEP_RISE, STEP_RUN, PIT_DEEP } from './dugouts.js'
import { locomotion } from './locomotion.js'

export const TURN_TIME = 0.58

// The door sits inside the pit. Allow time for each tread, even
// for an outfielder who will cover the grass at a run.
// `path` is his way there if it is not a straight line. Its end at the door is straight.
export function stairRoute(from, to, d, speed, entering, path) {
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
  return { segments, entering, duration: segments.reduce((sum, [dt]) => sum + dt, 0) }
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
function placeAt({ from, path }, course, distance) {
  return path ? path.at(distance) : { position: point(from, course, 0, distance, 0), course }
}

export function moverMotion({ from, to, depart, arrive, finalFacing, route, path }, t) {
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
    const step = Math.min(PIT_STEPS, 1 + Math.floor(out / STEP_RUN))
    const above = step === 1 ? 0.015 : -STEP_RISE * (step - 1)
    const lip = (step - 1) * STEP_RUN
    return lerp(above, -STEP_RISE * step, soften ? ease(out, lip, lip + 0.085) : 1)
  }
  return 0
}

const plans = new WeakMap()

// A station marks mid-support, in metres along the route. Insert extra
// stations at tread centres so a jogging stride never skips the stairs.
function footfalls(mover, specs, stature, course) {
  const cached = plans.get(mover)
  if (cached?.specs === specs) return cached.stations
  const { from, to, speed, path } = mover
  const length = path?.length ?? from.distanceTo(to)
  const step = stature * lerp(0.66, 1.54, ease(speed, 1.55, 6.4))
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
      for (let at = 0.2; at < length - 0.18; at += 0.02) {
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
    const n = Math.max(1, Math.round(span / (stair ? 0.45 : step)))
    for (let j = 1; j <= n; j++) stations.push(a + span * j / n)
  }
  plans.set(mover, { specs, stations })
  return stations
}

const flat = []
export function changeSteps(mover, t, motion, style, specs = flat) {
  const { distance, course, speed, yaw } = motion
  const { stature, build } = style
  const stations = footfalls(mover, specs, stature, course)
  const last = stations.length - 1
  const i = Math.min(last - 1, stations.findLastIndex(d => d <= distance))
  const step = Math.max(0.001, stations[i + 1] - stations[i])
  const phase = i + clamp((distance - stations[i]) / step, 0, 1)
  const weights = locomotion(speed)
  const run = weights.jog + weights.sprint
  const travel = 1 - weights.idle
  const cycle = Math.PI * phase
  const support = -Math.cos(cycle) * travel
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
    const width = j <= 0 || j >= last ? 0.155 : 0.055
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

  function target(side) {
    const j = (i % 2 ? 1 : -1) === side ? i : i - 1
    const a = mark(j, side), b = mark(j + 2, side)
    // Keep the same support edges for the entire swing. At a walk the
    // intervals overlap. At a run the gap between them is the flight.
    const half = k => Math.min(Math.abs(b.z - a.z) > 0.1 ? 0.39 : 0.55, 0.32 * stature / Math.max(0.001,
      stations[clamp(k + 1, 0, last)] - stations[clamp(k, 0, last)]))
    const start = j < 0 ? 0 : j + half(j)
    const end = j + 2 > last ? last : j + 2 - half(j + 1)
    const u = clamp((phase - start) / (end - start), 0, 1)
    const arc = Math.sin(Math.PI * u)
    // The trailing shin folds while the thigh comes forward. Recover
    // the heel behind the hip before reaching ahead for the next plant.
    const swing = ease(u, 0, 1) - 0.063 * run * arc * arc
    const ankle = a.clone().lerp(b, swing)
    // The shoe goes round the planted one, which stands near the same line.
    ankle.addScaledVector(across(course), side * 0.02 * arc)
    const rise = b.z - a.z
    // Lift early on ascent and clear the lip before descending.
    ankle.z = lerp(a.z, b.z, rise > 0 ? ease(u, 0, 0.54) : ease(u, 0.46, 1))
    const heel = arc * ((0.37 + 0.67 * run) * Math.cos(Math.PI * u) + 0.34 * run)
    let toe = lerp(place(j).course, place(j + 2).course, swing)
    ankle.addScaledVector(forward(toe), studShift(heel))
    const clearance = 0.082 + (0.133 * run + 0.095 * weights.sprint) * (1.84 - 1.74 * u)
    ankle.z += soleHeight(heel) - 0.092 + arc * arc * clearance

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
  return { solve, cycle, phase, run, travel, balance, pivot, weights }
}
