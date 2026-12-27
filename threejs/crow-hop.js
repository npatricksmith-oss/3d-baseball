import { Vector3 as V } from 'three'
import { clamp, ease, lerp } from './axes.js'
import { ballAt, poseAt } from './tracks.js'

// An outfielder with time to throw takes a crow hop: he pushes off his front
// foot, the back foot goes up and over it and lands side-on in front of it, and
// he strides from there (#251, sources in MOTION-REFERENCES.md). The recording
// has most of these men stand still from the catch to the release, so there was
// no room for it. In the viewer's copy he goes at his target through the hop
// and lets the ball go up to TRAVEL_M farther on, at the moment it passes there
// on its recorded flight. That is about 0.03 s later. Nothing changes for the
// ball after that. Metres and seconds, estimated by eye.
export const HOP = {
  push: -0.53, // the front foot leaves the ground, counted from the release
  land: -0.38, // the back foot comes down
}
const TIME_S = 0.75 // from the catch to the throw, at the least: before that he is still coming up from the ball
const TRAVEL_M = [0.75, 1.15] // forward in the last 0.7 s, for a soft and for a hard throw
const HIGHEST_M = 2.25 // the ball leaves his hand no higher than this: a steep throw soon rises out of his reach
const REACH_M = 0.25 // the ball leaves his hand about this far in front of the middle of his path
const GOES_S = 0.72
const STOPS_S = 0.36 // after the release
const NEAREST_M = 60 // from home: no hop near the infield
const ACROSS_MPS = 2.6
const AWAY_MPS = 0.6
const TURNS_MPS = 1.5
const RAN_AWAY_M = 2.5
const FASTEST_MPS = 5
const SOFT = 0.75 // with less than this share of his arm he walks into the throw (by eye)

// How far his hips go up and down: he bends to push off, floats, gives with the
// landing and is up again before the front foot comes down.
export const HOP_RISE = [[-0.8, 0], [-0.62, -0.06], [-0.53, 0], [-0.455, 0.03], [-0.38, 0], [-0.3, -0.03], [-0.17, 0]]

const flat = (track, t) => poseAt(track, t).position.setZ(0)

export function hopThrows(play) {
  if (!play.catches || !play.actors) return play
  const moves = new Map()
  let { ball } = play
  const catches = play.catches.map((c) => {
    const actor = play.actors.find((a) => a.id === c.id)
    const move = actor && plan(play, actor, c)
    if (!move) return c
    if (!move.on) return { ...c, hop: true }
    moves.set(c.id, move)
    ball = heldUntil(ball, move)
    return { ...c, hop: true, throwAt: move.throwAt }
  })
  if (catches.every((c, i) => c === play.catches[i])) return play
  const actors = play.actors.map((a) => (moves.has(a.id) ? { ...a, track: onward(a.track, moves.get(a.id)), own: a.track } : a))
  return { ...play, ball, catches, actors }
}

function plan(play, actor, c) {
  const { at, hurry } = c
  // The recording can leave out the very moment of the release.
  const throwAt = play.ball.find(([t]) => t >= (c.throwAt ?? Infinity))?.[0]
  if (!actor.fielding || (actor.id & 127) < 7 || throwAt == null || throwAt - at < TIME_S || c.diving || c.base ||
      c.tags?.length || c.touches?.length || (hurry ?? 0) > 0.3 || (c.effort ?? 1) < SOFT) return null
  const release = ballAt(play.ball, throwAt)
  const flight = ballAt(play.ball, throwAt + 0.05).sub(release).setZ(0)
  const speed = flight.length() / 0.05
  if (release.z < 1.25 || speed < 15 || Math.hypot(release.x, release.y) < NEAREST_M) return null
  const toward = flight.normalize()
  // He is on his way there, or as good as standing.
  const before = throwAt + HOP.push
  const move = flat(actor.track, before + 0.05).sub(flat(actor.track, before - 0.05)).multiplyScalar(10)
  const along = move.dot(toward)
  // One who was going the other way as he took the ball has to stop, turn and plant.
  const away = flat(actor.track, at).sub(flat(actor.track, at - 0.1)).dot(toward) * 10
  if (away < -TURNS_MPS) return null
  // So has one who ran away from his target for it, even if he has slowed down by then. He
  // still has his back to it when he would push off.
  if (flat(actor.track, at).sub(flat(actor.track, at - 1)).dot(toward) < -RAN_AWAY_M) return null
  if (along < -AWAY_MPS || along > FASTEST_MPS || move.addScaledVector(toward, -along).length() > ACROSS_MPS) return null
  const done = release.clone().setZ(0).sub(flat(actor.track, throwAt - 0.7)).dot(toward) - REACH_M
  const wanted = lerp(...TRAVEL_M, ease(speed, 22, 33)) - done
  // Not for a man who has something else to do afterwards.
  if (wanted < 0.1 || play.catches.some((o) => o.id === c.id && o.at > at)) return {}
  const from = Math.max(at + 0.1, throwAt - GOES_S)
  const to = throwAt + STOPS_S
  // Let it go where the flight has it once he has gone that far.
  let later = 0
  for (let i = 0; i < 4; i++) later = clamp((wanted * ease(throwAt + later, from, to)) / ease(throwAt, from, to) / speed, 0, 0.06)
  const freely = later
  while (later > 0 && ballAt(play.ball, throwAt + later).z > Math.max(HIGHEST_M, release.z)) later -= 0.001
  const next = play.ball.find(([t, p]) => Math.abs(t - throwAt - later) < 0.012 && p[2] <= HIGHEST_M)
  const leaves = next?.[0] ?? throwAt + later
  // Too steep to go on with the ball: he throws as recorded.
  if (leaves - throwAt < 0.7 * freely) return null
  if (leaves <= throwAt) return {}
  const gone = ballAt(play.ball, leaves).sub(release).setZ(0).length()
  return { released: throwAt, throwAt: leaves, from, to, on: toward.multiplyScalar(gone / ease(leaves, from, to)) }
}

// The ball stays in his hand until `throwAt` and is on its recorded flight from there.
function heldUntil(ball, { released, throwAt }) {
  const last = ball.findLast(([t]) => t < released)
  const place = (t) => ballAt(ball, t)
  const pace = place(throwAt + 0.001).sub(place(throwAt - 0.001)).multiplyScalar(500)
  return [
    ...ball.filter(([t]) => t < released),
    [throwAt - 0.002, last[1], [0, 0, 0]],
    ball.find(([t]) => t === throwAt) ?? [throwAt, place(throwAt).toArray(), pace.toArray()],
    ...ball.filter(([t]) => t > throwAt),
  ]
}

// His own path, that much farther on. He stays there.
function onward(track, { from, to, on }) {
  const times = new Set(track.map(([t]) => t))
  for (let i = 0; i <= 24; i++) times.add(from + ((to - from) * i) / 24)
  return [...times].sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4).map((t) => {
    const { position, yaw } = poseAt(track, t)
    return [t, position.add(new V().copy(on).multiplyScalar(ease(t, from, to))).toArray(), yaw]
  })
}
