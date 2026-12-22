import { Vector3 } from 'three'
import { ease } from './axes.js'

// A retired runner's last sample can precede the out by one recording
// interval. Match the actual play on him, never the later umpire signal.
function retirement(play, id, last) {
  const batter = id === play.batter
  const target = batter ? 1 : play.pitch.before.bases.indexOf(id) + 2
  const near = (t) => t >= last - 0.001 && t <= last + 0.11
  for (const c of play.catches) {
    if (c.tags?.some(tag => tag.runner === id && near(tag.at)) ||
        (batter && c.caughtInAir && near(c.at))) return {}
    if (!batter && target === 1) continue
    const touch = [c, ...(c.touches ?? [])].find(e => e.base === target && near(e.at))
    if (touch) return { base: target, at: touch.at, fielder: c.id, throwAt: c.throwAt }
  }
}

// A force ends the recorded route, sometimes one sample before the catch.
// Carry that last velocity through the decision. With two strides or less
// left, run the line through first. On an obvious out start shortening
// steps sooner and turn away from the lane while coming down to a walk.
function finishFirst(route, origin, velocity, at, base, yaw) {
  const speed = velocity.length()
  const direction = velocity.clone().normalize()
  const foul = new Vector3(direction.y, -direction.x, 0)
  const remaining = (base - (origin.x + origin.y) / Math.SQRT2) / speed
  const last = route.at(-1)[0]
  const race = 1 - ease(remaining - (at - last), 0.48, 0.67)
  const coast = Math.max(at - last, race * remaining)
  const walk = Math.min(1.65, speed)
  const brake = Math.max(0.4, (speed - walk) / (7.4 - 2 * race))
  const p = origin.clone().addScaledVector(velocity, coast)
  if (coast > 0) route.push([last + coast, p.toArray(), yaw])
  // Integrate the speed along the turn so the sideways step never
  // adds a burst of speed. Carry a full walking stride past the cut.
  const dt = 0.04
  for (let i = 1; i * dt < brake + 1.55; i++) {
    const t = (i - 0.5) * dt
    const pace = speed + (walk - speed) * ease(t, 0, brake)
    const turn = (0.85 - 0.38 * race) * ease(t, 0.29, brake + 0.58)
    p.addScaledVector(direction, dt * pace * Math.cos(turn))
    p.addScaledVector(foul, dt * pace * Math.sin(turn))
    route.push([last + coast + i * dt, p.toArray(), yaw])
  }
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
      finishFirst(route, origin, velocity, out.at, base, yaw)
      return { ...actor, track: route, runOut: out.at }
    } else {
      // Coast through the call and brake over several steps.
      const duration = Math.max(0.45, speed / 7)
      for (let i = 1; i <= 16; i++) {
        const u = i / 16
        const p = origin.clone().addScaledVector(velocity, duration * u * (1 - u / 2))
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
