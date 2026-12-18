import { Vector3 as V } from 'three'
import { angle, ease, forward, turn } from './motion.js'
import { ballAt, poseAt } from './tracks.js'

// Allow a little follow-through, but give the receiver at least half
// the flight on quick feeds. Use the same cut for the Receiver camera.
function cutAt(events, i) {
  const e = events[i]
  if (e.throwAt == null)
    return Math.max(e.riseAt ?? e.at, e.touches.at(-1)?.at ?? e.at, e.tags?.at(-1)?.at ?? e.at) + 0.82
  const arrival = events[i + 1]?.at ?? Infinity
  return Math.min(e.throwAt + 0.15, (e.throwAt + arrival) / 2)
}

// Choose a shot from the play clock, including on reverse seeks or cuts
// across multiple bases. Inspection cameras follow their selected roles.
export function shotAt(view, t, timing, events) {
  const runnerPlay = view === 'broadcast' && !timing &&
    (events[0]?.throwAt != null || events[0]?.tags?.length > 0)
  if (view === 'receiver' || (runnerPlay && t >= events[0].at)) {
    // On a steal show the catcher's exchange, then hold on the receiver
    // through the tag. The inspection camera skips the catcher.
    const next = events.findIndex((_, i) => t <= cutAt(events, i))
    const index = next < 0 ? events.length - 1 : next
    return { mode: 'fielder', index: runnerPlay ? index : Math.max(1, index) }
  }
  if (view !== 'broadcast') return { mode: view, index: 0 }
  if (!timing || t < timing.contact + 0.19) return { mode: 'duel' }
  if (t < Math.min(timing.finish + 0.63, (events[0]?.at ?? Infinity) - 0.37))
    return { mode: 'side' }
  for (const [i, event] of events.entries()) {
    // Avoid a one-frame wide cut between a throw and its receiver.
    const from = i ? events[i - 1].throwAt : timing.finish + 0.63
    if (event.at - from > 1.93 && t < event.at - 1.25) return { mode: 'follow' }
    if (t <= cutAt(events, i)) return { mode: 'fielder', index: i }
  }
  return { mode: events.length ? 'field' : 'follow' }
}

export function framing(play, t, shot, aspect, events, ball) {
  const { mode, index } = shot
  const hitter = play.actors.find((a) => a.id === play.batter)
  const root = (a) => poseAt((a ?? hitter).track, t).position
  const side = Math.sign(hitter.track[0][1][0]) || 1
  const position = new V()
  const target = new V()
  let fov = 39
  const fit = Math.max(1, 1.28 / aspect)
  const event = events[index]
  const finish = play.bat.at(-1)?.[0] ?? 0
  if (mode === 'duel') {
    // Long lens from centre field. Keep the mound and the plate on
    // opposite sides of the frame for both batter's boxes.
    position.set(4.3 * side, 42, 3.98)
    target.set(0.36 * side, 10.65, 0.77)
    fov = 8.75 * fit
  } else if (mode === 'side') {
    target.copy(root(hitter)).setZ(1.055 + 0.078 * (1 - ease(t, -0.16, 0.17)))
    target.y += 0.12
    const exit = ease(t, finish - 0.09, finish + 0.98)
    position.copy(target).add(new V(-side * 3.655, 0.13 + exit * 1.51, 0.32).multiplyScalar(fit))
  } else if (mode === 'portrait') {
    target.copy(root(hitter)).setZ(1.405)
    target.x -= 0.065 * side
    const exit = ease(t, finish - 0.03, finish + 0.8)
    position
      .copy(target)
      .add(new V(-side * 1.29 + exit * 1.43, 1.27 + exit * 1.35, 0.11).multiplyScalar(fit))
    fov = 32
  } else if (mode === 'pitcher') {
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    target.copy(root(pitcher)).setZ(1.07)
    target.y -= 0.78
    const arm = -pitcher.throwingSide || Math.sign(play.ball[0][1][0]) || -1
    position.copy(target).add(new V(3.72 * arm, -1.98, 0.36).multiplyScalar(fit))
  } else if (mode === 'fielder' && event) {
    const aim = angle(event.facing)
    const toward = event.target ? turn(aim, angle(event.target), 0.22) : aim
    const scoop =
      (event.height < 0.6 ? 1 : 0) *
      ease(t, event.at - 0.48, event.at) *
      (1 - ease(t, event.at, event.at + 0.41))
    // Tilt up and pull back for a leaping catch. A long dive also
    // brings the glove much closer to the lens than the player's root.
    const lift = Math.max(0, event.height - 2.08)
    const room = lift + Math.max(0, event.offset - 1.1)
    target
      .copy(root(event.actor))
      .setZ(1.01 - 0.25 * scoop + 0.095 * ease(event.height, 1.76, 2.08) + lift * 0.55)
    target.addScaledVector(forward(aim), 0.235)
    position
      .copy(target)
      .add(forward(toward - (event.riseAt ? 0.12 : 0.57)).multiplyScalar((4.02 + room) * fit))
    position.z = 1.52 + 0.25 * scoop
  } else if (mode === 'plate') {
    position.set(-0.74 * side, -4.37 * fit, 1.91)
    target.set(0.29 * side, 0.7, 1.04)
  } else if (mode === 'catcher') {
    target.copy(root(play.actors.find((a) => a.fielding && (a.id & 127) === 2))).setZ(0.972)
    target.y += 0.36
    position.copy(target).add(new V(-3.32 * side * fit, 1.16, 0.22))
  } else if (mode === 'follow') {
    target.copy(ball ?? ballAt(play.ball, t))
    position.set(target.x * 0.68, target.y * 0.65 - 19, 12 + target.z * 0.65)
  } else {
    // Include the catcher below home plate, with extra room behind the
    // corners on narrow screens.
    const wide = Math.max(1, 1.53 / aspect)
    position.set(0, 33 - 74 * wide, 60 * wide)
    target.set(0, 33, 0)
  }
  return { position, target, fov }
}
