import { Vector3 } from 'three'
import { ease } from './axes.js'
import { poseAt } from './tracks.js'

const CROSSED_S = 0.5
const BEAR_M = 0.45 // how far a man who is out bears off the line to pass the man on the base

// A retired runner's last sample can precede the out by one recording
// interval. Match the actual play on him, never the later umpire signal.
function retirement(play, id, last) {
  const batter = id === play.batter
  const target = batter ? 1 : play.pitch.before.bases.indexOf(id) + 2
  const near = (t) => t >= last - 0.001 && t <= last + 0.11
  for (const c of play.catches) {
    const tag = c.tags?.find(e => e.runner === id && near(e.at))
    // The man who tagged him can step on a base in the same stride, and cannot make way then.
    if (tag) return { crossed: (c.touches ?? []).some((e) => e.at > tag.at && e.at < tag.at + CROSSED_S) ? c.id : null }
    if (batter && c.caughtInAir && near(c.at)) return {}
    if (!batter && target === 1) continue
    const touch = [c, ...(c.touches ?? [])].find(e => e.base === target && near(e.at))
    if (touch) return { base: target, at: touch.at, fielder: c.id, throwAt: c.throwAt }
  }
}

// A force ends the recorded route, sometimes one sample before the catch.
// He still runs through first, as he does when he is safe: nobody stops from
// a run in the last few metres, and he hopes for a bad throw (Nathan, 3647/156,
// #246). In 22 MLB clips of routine ground outs every hitter did, up to about
// 1.5 s after the catch (MOTION-REFERENCES.md). When the ball beats him by more
// than a step he eases off on the way and loses up to EASED of his speed.
// One who is farther away than THROUGH_S shortens his steps before the base and
// turns away from the lane while he comes down to a walk.
const THROUGH_S = 1.6
const EASED = 0.4
const PAST_BRAKE = 4 // m/s2, as the simulation slows a safe man past first (OVERRUN_DECEL)
// The man who took the ball can still stand on the base, and steps off to the
// inside. The runner then goes by in foul ground, on the first of these lines
// that leaves him room (metres from the base line).
const PAST = [0, 0.2, 0.55, 0.9]
const PAST_ROOM_M = 0.75
const PAST_SLOPE = 0.24 // he bears off the line no more sharply than this
function finishFirst(route, origin, velocity, at, base, yaw, fielders) {
  const speed = velocity.length()
  const direction = velocity.clone().normalize()
  const foul = new Vector3(direction.y, -direction.x, 0)
  const left = base - (origin.x + origin.y) / Math.SQRT2
  const last = route.at(-1)[0]
  const beaten = left / speed - (at - last)
  const through = beaten < THROUGH_S
  const dt = 0.04
  const p = origin.clone()
  let t = last
  let pace = speed
  if (through && left > 0) {
    // At his speed until the catch, then evenly down to his pace at the base.
    const steady = Math.min(left, speed * Math.max(0, at - last))
    const crossing = speed * (1 - EASED * ease(beaten, 0.45, 1.5))
    if (steady > 0) {
      t += steady / speed
      route.push([t, p.addScaledVector(velocity, steady / speed).toArray(), yaw])
    }
    const time = (2 * (left - steady)) / (speed + crossing)
    const start = p.clone()
    const steps = Math.ceil(time / dt)
    for (let i = 1; i <= steps; i++) {
      const u = (i / steps) * time
      route.push([t + u, p.copy(start).addScaledVector(direction, speed * u + ((crossing - speed) * u * u) / (2 * time)).toArray(), yaw])
    }
    t += time
    pace = crossing
  } else if (!through) {
    const coast = Math.max(0, at - last)
    if (coast > 0) route.push([t += coast, p.addScaledVector(velocity, coast).toArray(), yaw])
  }
  const walk = Math.min(1.65, pace)
  const brake = Math.max(0.4, (pace - walk) / (through ? PAST_BRAKE : 7.4))
  // Integrate the speed along the turn so the sideways step never
  // adds a burst of speed. Carry a full walking stride past the cut.
  for (let i = 1; i * dt < brake + 1.55; i++) {
    const s = (i - 0.5) * dt
    const now = pace + (walk - pace) * ease(s, 0, brake)
    const turn = (through ? 0.47 : 0.85) * ease(s, 0.29, brake + 0.58)
    p.addScaledVector(direction, dt * now * Math.cos(turn))
    p.addScaledVector(foul, dt * now * Math.sin(turn))
    route.push([t + i * dt, p.toArray(), yaw])
  }
  // If his recording already carries him over first, keep the run-out
  // above. There is no approach left on which to move him sideways.
  if (!through || left <= 0) return
  const from = route.findLastIndex(([when]) => when <= last) + 1
  const beside = (side) => route.slice(from).map(([when, xyz, turned]) => {
    const spot = new Vector3(...xyz)
    const off = side * ease(spot.clone().sub(origin).dot(direction), 0, Math.max(0.01, left - 0.4))
    return [when, spot.addScaledVector(foul, off).toArray(), turned]
  })
  let best
  for (const side of PAST) {
    if (side > PAST_SLOPE * left) continue
    const way = beside(side)
    // How much nearer than that he comes to each man, all added up.
    let close = 0
    for (const { track } of fielders) {
      let room = PAST_ROOM_M
      for (const [when, [x, y]] of way) {
        const man = poseAt(track, when).position
        room = Math.min(room, Math.hypot(man.x - x, man.y - y))
      }
      close += PAST_ROOM_M - room
    }
    if (!best || close < best.close - 0.01) best = { way, close }
    if (close === 0) break
  }
  route.splice(from, Infinity, ...best.way)
}

// Extend only the viewer's copy. Keep simulated close slides (including
// their effect on the pivot man's throw) exactly as recorded.
export function finishRunners(play, base) {
  const { pitch } = play
  if (!pitch?.after || pitch.after.outs <= pitch.before.outs || !play.catches?.length) return play
  let pivotSlide = play.pivotSlide
  let clearAfter
  const actors = play.actors.map(actor => {
    const { id, track } = actor
    if (actor.fielding || track.length < 2 || pitch.after.bases.includes(id) ||
        play.dive?.runner === id || pivotSlide?.runner === id) return actor
    const [last, xyz, yaw] = track.at(-1)
    const [prev, before] = track.at(-2)
    const out = retirement(play, id, last)
    if (!out || last <= prev) return actor
    const origin = new Vector3(...xyz)
    const velocity = origin.clone().sub(new Vector3(...before)).divideScalar(last - prev)
    const speed = velocity.length()
    if (speed < 1) return actor

    const route = track.slice()
    const bag = new Vector3(0, base * Math.SQRT2, 0)
    const delta = bag.clone().sub(origin)
    const travel = delta.length() / speed
    const relay = out.base === 2 && out.throwAt > out.at &&
      play.catches.some(c => c.at > out.throwAt && c.base === 1)
    if (!pivotSlide && relay && travel <= 1.6 && delta.normalize().dot(velocity) > 0.98 * speed) {
      // Run until the final few metres, then lose speed to friction.
      // The last part averages half the incoming speed and ends at rest.
      const braking = Math.min(0.72, 2 * travel)
      const start = last + travel - braking / 2
      const end = start + braking
      clearAfter = out.throwAt
      pivotSlide = { runner: id, fielder: out.fielder, at: out.at, start, end }
      for (let i = 0; i <= 12; i++) {
        if (!i && start <= last) continue
        const u = i / 12
        const p = bag.clone().addScaledVector(delta, -speed * braking / 2 * (1 - u) ** 2)
        route.push([start + u * braking, p.toArray(), yaw])
      }
    } else if (out.base === 1) {
      finishFirst(route, origin, velocity, out.at, base, yaw, play.actors.filter((a) => a.fielding))
      return { ...actor, track: route, runOut: out.at }
    } else if (play.slides?.some((s) => s.runner === id && s.base < 4 && !(s.up < last))) {
      // Out as he slides into second or third: he stops at the base (ease-down.js, `slideIn`).
      return actor
    } else {
      // Coast through the call and brake over several steps.
      const duration = Math.max(0.45, speed / 7)
      const way = velocity.clone().normalize()
      const aside = new Vector3(way.y, -way.x, 0)
      const man = out.crossed != null && play.actors.find((a) => a.id === out.crossed)
      const side = man ? -Math.sign(poseAt(man.track, last).position.sub(origin).dot(aside)) || 1 : 0
      for (let i = 1; i <= 16; i++) {
        const u = i / 16
        const gone = duration * u * (1 - u / 2)
        const p = origin.clone().addScaledVector(velocity, gone)
        p.addScaledVector(aside, side * BEAR_M * ease(gone * speed, 0, BEAR_M / PAST_SLOPE))
        route.push([last + duration * u, p.toArray(), yaw])
      }
    }
    return { ...actor, track: route }
  })
  // Some exports leave the pivot man standing on second after release.
  // Give him a step off the lane once the ball is gone.
  if (clearAfter != null) {
    const index = actors.findIndex(a => a.id === pivotSlide.fielder)
    const f = actors[index]
    const yBag = base * Math.SQRT2
    if (f && !play.catches.some(c => c.id === f.id && c.at > clearAfter) &&
        Math.hypot(f.track.at(-1)[1][0], f.track.at(-1)[1][1] - yBag) < 0.1) {
      const track = f.track.map(([t, [x, y, z], yaw]) => {
        const step = 0.65 * ease(t, clearAfter + 0.1, clearAfter + 0.5)
        return [t, [x + step, y + step, z], yaw]
      })
      actors[index] = { ...f, track }
    }
  }
  return { ...play, actors, pivotSlide }
}
