import { across, angle } from './motion.js'
import { ballAt, poseAt } from './tracks.js'

// Possession isn't an exported event. A held ball travels with an actor at
// constant height. Require consecutive samples so a close pass, ground roll
// or apex alone can't trigger a catch.
function carrier(defenders, ball, i) {
  const [, p] = ball[i]
  if (p[2] < 0.15 || ball[i + 1]?.[1][2] !== p[2] || ball[i + 2]?.[1][2] !== p[2]) return null
  return defenders.find((a) =>
    [i, i + 2].every((j) => {
      const [at, [x, y]] = ball[j]
      const root = poseAt(a.track, at).position
      return Math.hypot(x - root.x, y - root.y) < 0.15
    }),
  )
}

function meet(play, actor, heldAt) {
  // The simulation snaps held positions to the player's centre. Meet the
  // incoming ball a forearm's length earlier, before that last short snap.
  const approach = ballAt(play.ball, heldAt - 0.09)
  const relay = approach.z > 0.65 && approach.z < 2.25
  // Start a waist-height relay sooner. A wide throw can skim the far
  // side of the bag, then reverse on the transition into held samples.
  const radius = (actor.id & 127) === 3 ? 0.81 : relay ? 0.76 : 0.55
  let lo = heldAt - 0.16
  let hi = heldAt
  for (let i = 0; i < 15; i++) {
    const t = (lo + hi) / 2
    const p = ballAt(play.ball, t)
    const root = poseAt(actor.track, t).position
    if (Math.hypot(p.x - root.x, p.y - root.y) > radius || p.z > 2.1) lo = t
    else hi = t
  }
  const point = ballAt(play.ball, hi)
  const incoming = ballAt(play.ball, hi - 0.12).sub(point)
  return { actor, at: hi, height: point.z, point, incoming, heldAt }
}

export function fieldingEvents(play, contact) {
  const defenders = play.actors.filter((a) => a.fielding)
  const caughtInAir = /\b(?:(?:fly|pop|line) out|sacrifice fly)\b/i.test(play.summary)
  const events = []
  const { ball } = play
  for (let i = 0; i < ball.length - 2; i++) {
    if (ball[i][0] < contact + 0.18) continue
    const actor = carrier(defenders, ball, i)
    if (!actor) continue
    const event = meet(play, actor, ball[i][0])
    events.push(event)
    // The low hold on a sliding stop can become a chest hold without
    // leaving the same fielder. Don't announce another catch or a throw.
    while (i + 1 < ball.length) {
      if (ball[i + 1][1][2] !== ball[i][1][2]) {
        if (carrier(defenders, ball, i + 1) !== actor) break
        event.riseAt = ball[i + 1][0]
      }
      i++
    }
    if (i + 2 >= ball.length) continue
    const release = ball[i + 1][0]
    const target = ballAt(ball, ball[i + 2][0]).sub(ballAt(ball, release))
    if (target.length() > 12 * (ball[i + 2][0] - release)) {
      event.throwAt = release
      event.target = target
      // The reel omits handedness. Measure the release to the right or
      // left of the fielder as he faces the direction of the throw.
      const offset = ballAt(ball, release).sub(poseAt(actor.track, release).position)
      event.throwingSide = Math.sign(offset.dot(across(angle(target)))) || 1
    }
  }

  // On the last out of an inning the track can stop at the catch, with
  // no held samples. Require an out and a reachable final point in the air.
  if (!events.length && caughtInAir) {
    const at = ball.at(-1)[0]
    const point = ballAt(ball, at)
    const actor = defenders.find((a) => {
      const root = poseAt(a.track, at).position
      return Math.hypot(point.x - root.x, point.y - root.y) < 0.8
    })
    if (actor && at > contact + 0.18 && point.z > 0.25 && point.z < 2.23) {
      const incoming = ballAt(ball, at - 0.12).sub(point)
      events.push({ actor, at, height: point.z, point, incoming, terminal: true })
    }
  }

  // A ground out can end at the stretch at first, before any held samples.
  // Without a recorded out and a reachable throw, leave the glove open.
  const last = events.at(-1)
  if (last?.throwAt != null) {
    const at = ball.at(-1)[0]
    const point = ballAt(ball, at)
    const incoming = ballAt(ball, at - 0.1).sub(point)
    const actor = defenders.find((a) => {
      const delta = poseAt(a.track, at).position.sub(point).setZ(0)
      return a !== last.actor && delta.length() < 4 && delta.dot(incoming) < 0
    })
    if (actor) {
      const root = poseAt(actor.track, at).position
      const distance = Math.hypot(point.x - root.x, point.y - root.y)
      // live.rs stretch_at_height: full stretch through 1.6 m, tapering
      // to ordinary receiving reach as the ball approaches the ceiling.
      const reach = Math.max(1.5, 2.1 * Math.min(1, (2.4 - point.z) / 0.8))
      const caught =
        (actor.id & 127) === 3 &&
        /\bground out\b/i.test(play.summary) &&
        point.z > 0 &&
        point.z <= 2.4 &&
        distance <= reach
      events.push({
        actor, at, height: point.z, point, incoming,
        ...(caught ? { terminal: true, stretchDistance: distance } : { reachOnly: true }),
      })
    }
  }
  // A diving line catch can be lower than a bouncing grounder.
  if (events.length && caughtInAir) events[0].caughtInAir = true
  for (const e of events) {
    const offset = e.point.clone().sub(poseAt(e.actor.track, e.at).position).setZ(0)
    // Turn into a backhand, independently of the flight direction.
    e.facing = offset.length() > 0.17 ? offset : e.incoming
  }
  return events
}
