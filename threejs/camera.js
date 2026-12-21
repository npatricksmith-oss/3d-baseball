import { PerspectiveCamera, Vector3 as V } from 'three'
import { angle, ease, forward, turn } from './motion.js'
import { coachBox } from './third-coach.js'
import { approachTrack, ballAt, poseAt } from './tracks.js'

// At the start of a play first, second and third run from positive
// to negative X. Pick once from the initial positions so a turn or
// a reverse seek can't switch the camera to another runner.
function leadRunner(play) {
  return play.actors
    .filter((a) => !a.fielding && a.id !== play.batter)
    .sort((a, b) => a.track[0][1][0] - b.track[0][1][0])[0]
}

// Allow a little follow-through, but give the receiver at least half
// the flight on quick feeds. Use the same cut for the Receiver camera.
function cutAt(events, i) {
  const e = events[i]
  if (e.throwAt == null)
    return Math.max(e.riseAt ?? e.at, e.touches.at(-1)?.at ?? e.at, e.tags?.at(-1)?.at ?? e.at) + 0.82
  const arrival = events[i + 1]?.at ?? Infinity
  return Math.min(e.throwAt + 0.15, (e.throwAt + arrival) / 2)
}

// Plan the cut once so a seek or a descending ball can't bring back the
// plate shot. At the fit breakpoint the box lens is closest and narrowest.
const boxAspect = 1.28
export function chaseAt(play, { contact, finish }) {
  const { position, target, fov } = framing(play, contact, { mode: 'box' }, boxAspect, [])
  const camera = new PerspectiveCamera(fov, boxAspect)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()

  // Show the first few metres of flight unless the ball approaches an
  // edge sooner. Cut on the last safe sample, keeping contact in view.
  const start = ballAt(play.ball, contact)
  const step = 1 / 120
  for (let t = contact; t < finish; t += step) {
    const ball = ballAt(play.ball, t + step)
    if (ball.distanceTo(start) >= 2.4) return t
    const { x, y } = ball.project(camera)
    if (Math.max(Math.abs(x), Math.abs(y)) >= 0.8) return t
  }
  return finish
}

// Choose a shot from the play clock, including on reverse seeks or cuts
// across multiple bases. Inspection cameras follow their selected roles.
export function shotAt(view, t, timing, events) {
  const runnerPlay = (view === 'broadcast' || view === 'game') && !timing &&
    (events[0]?.throwAt != null || events[0]?.tags?.length > 0)
  if (view === 'receiver' || (runnerPlay && t >= events[0].at)) {
    // On a steal show the catcher's exchange, then hold on the receiver
    // through the tag. The inspection camera skips the catcher.
    const next = events.findIndex((_, i) => t <= cutAt(events, i))
    const index = next < 0 ? events.length - 1 : next
    return { mode: 'fielder', index: runnerPlay ? index : Math.max(1, index) }
  }
  if (view === 'game') {
    if (!timing || t <= timing.chaseAt) return { mode: 'box' }
    const last = events.at(-1)
    if (last?.bag && events.length > 1) {
      const from = events.at(-2).throwAt
      if (from != null && t >= Math.max(from + 0.14, last.at - 0.46)) {
        // Hold for the play at the bag, then follow a departing carrier.
        // Use his feet so reaching for a wide throw cannot trigger a cut.
        if (t <= last.at || poseAt(last.actor.track, t).position.distanceTo(last.bag) <= 2)
          return { mode: 'base', index: events.length - 1 }
      }
    }
    return { mode: 'chase' }
  }
  if (view !== 'broadcast') return { mode: view, index: 0 }
  if (!timing || t < timing.contact + 0.19) return { mode: 'duel' }
  // Stay overhead on the field after contact instead of cutting to the
  // batter's side view (#404) or tilting up to chase the ball (#403).
  if (t < Math.min(timing.finish + 0.63, (events[0]?.at ?? Infinity) - 0.37))
    return { mode: 'field' }
  for (const [i, event] of events.entries()) {
    // Avoid a one-frame wide cut between a throw and its receiver.
    const from = i ? events[i - 1].throwAt : timing.finish + 0.63
    if (event.at - from > 1.93 && t < event.at - 1.25) return { mode: 'field' }
    if (t <= cutAt(events, i)) return { mode: 'fielder', index: i }
  }
  return { mode: 'field' }
}

export function framing(play, t, shot, aspect, events, { base = 27.432, ball } = {}) {
  const { mode, index } = shot
  const hitter = play.actors.find((a) => a.id === play.batter)
  const root = (a = hitter) =>
    poseAt(a.fielding ? a.track : approachTrack(a, base, play.pitch), t).position
  const side = Math.sign(hitter.track[0][1][0]) || 1
  const position = new V()
  const target = new V()
  let fov = 39
  const fit = Math.max(1, boxAspect / aspect)
  const event = events[index]
  const finish = play.bat.at(-1)?.[0] ?? 0
  if (mode === 'box') {
    // Low behind home, with the mound visible past the hitter's hands.
    position.set(-0.12 * side, -3.02 * fit, 1.15)
    target.set(0.17 * side, 0.8, 1.18)
    fov = 49
  } else if (mode === 'chase') {
    // Rise behind the play, retaining the runner and the field around
    // the landing spot. Smooth only the lens, never the actual ball.
    const focus = (ball ?? ballAt(play.ball, t)).clone().multiplyScalar(2)
    for (const offset of [-0.16, 0.16]) focus.add(ballAt(play.ball, t + offset))
    focus.multiplyScalar(0.25)
    const height = Math.max(0, focus.z)
    const distance = Math.hypot(focus.x, focus.y)
    const zoom = ease(distance, 7, 47)
    // Aim below ordinary flies to show the field, but ease that gap
    // toward a 10 m limit so a high pop-up stays below the top edge.
    const drop = 10 * Math.tanh((0.34 * height) / 10)
    target.copy(focus).setZ(0.78 + height - drop)
    const offset = new V(-focus.x * 0.27, -24 + 8 * zoom, 15 - 6 * zoom + height * 0.32)
    // Narrow the view as the defender settles under the ball. Ease
    // back out as he releases so a quick relay remains readable.
    let gather = 0
    for (const e of events) {
      const arrive = ease(t, e.at - 1.05, e.at + 0.045)
      const leave = e.throwAt == null ? 0 : ease(t, e.throwAt - 0.34, e.throwAt + 0.26)
      gather = Math.max(gather, arrive * (1 - leave))
    }
    position.copy(target).addScaledVector(offset, fit * (1 - 0.42 * gather))
    fov = 44 + 6 * ease(height, 4, 19)
  } else if (mode === 'base') {
    const side = Math.sign(event.bag.x) || 1
    // Start wide enough to see the feed and the bag. Settle on the
    // first baseman before the catch and hold for the runner.
    const early = 1 - ease(t, event.at - 0.61, event.at + 0.16)
    const feed = ballAt(play.ball, Math.min(t, event.at)).sub(event.point)
    target.copy(event.bag).lerp(event.point, 0.43).setZ(1.04)
    target.addScaledVector(feed, 0.49 * early)
    const room = 1 + 2.36 * early
    position
      .copy(target)
      .addScaledVector(
        new V(side * 5.84, 4.08, 1.62 + early * 1.33),
        Math.max(1, 1.4 / aspect) * room,
      )
    fov = 36
  } else if (mode === 'duel') {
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
  } else if (mode === 'coach') {
    const coach = coachBox(base)
    const runner = root(play.actors.find((a) => a.id === shot.runner))
    target.copy(coach).lerp(runner, 0.5).setZ(1.06)
    // From the infield, keep the sign and the runner in the same shot.
    const distance = Math.max(8, (coach.distanceTo(runner) + 3) / (0.61 * aspect))
    position.copy(target).addScaledVector(new V(0.96, -0.19, 0.28), distance)
  } else if (mode === 'runner') {
    const runner = leadRunner(play) ?? hitter
    const track = approachTrack(runner, base, play.pitch)
    const here = poseAt(track, t).position
    // Track from inside the diamond, looking slightly ahead along the
    // line. Orbit with the bag rather than whipping round on a reversal.
    target.copy(here).lerp(poseAt(track, t + 0.15).position, 0.28)
    target.z = 1.01
    const inside = new V(-here.x, base / Math.SQRT2 - here.y, 0).normalize()
    const offset = new V(0.65 * inside.x + inside.y, 0.65 * inside.y - inside.x, 0.365)
    position.copy(target).addScaledVector(offset, 4.26 * fit)
    fov = 34
  } else if (mode === 'pitcher') {
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    target.copy(root(pitcher)).setZ(1.07)
    target.y -= 0.78
    const arm = -pitcher.throwingSide || Math.sign(play.ball[0][1][0]) || -1
    position.copy(target).add(new V(4.12 * arm, -0.52, 0.28).multiplyScalar(fit))
  } else if (mode === 'fielder' && event && event.actor.id === play.pivotSlide?.fielder &&
      event.at <= play.pivotSlide.at && (event.throwAt ?? Infinity) >= play.pivotSlide.at) {
    // Across the baseline, so the pivot man cannot hide the approaching feet.
    const bag = new V(0, base * Math.SQRT2, 0)
    target.copy(root(event.actor)).lerp(bag, 0.5).setZ(0.95)
    target.addScaledVector(new V(1, -1, 0), 0.59)
    // Look from the side he steps to. On a short flip the other
    // infielder can still be crossing the bag on the far side.
    const exit = poseAt(event.actor.track, play.pivotSlide.end).position.sub(bag)
    const lane = exit.x + exit.y > 0 ? 1 : -1
    const crowded = play.actors.some((a) => a.fielding && a.id !== event.actor.id &&
      poseAt(a.track, play.pivotSlide.at).position.distanceTo(bag) < 3)
    const offset = crowded ? new V(lane * 1.24, lane * 5.25, 1.86) : new V(4.3, 3.25, 1.45)
    position.copy(target).addScaledVector(offset, fit)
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
