import { Vector3 as V } from 'three'
import { across, angle, clamp, ease } from './axes.js'
import { BAG_ROOM_M } from './bag-room.js'
import { ballAt, poseAt } from './tracks.js'

// A throw that is off line pulls the man who waits for it off his spot (#252).
// The recording has him within reach of the ball, but often keeps him standing
// where he was: up to 1.5 m from a ball he catches, and up to 2.6 m from one that
// gets by him. In the viewer's copy he goes to the ball:
// - A ball he catches wide of his body: he moves over until it is in front of
//   his glove shoulder, and goes back afterwards.
// - A ball that gets by him: he goes after it with his glove out, too late.
// - A ball that comes off his glove: the glove is where the ball changed its way.
// The flight of the ball and all the times are the recorded ones. Metres and
// seconds, estimated by eye.
const FURTHEST_M = 1
const LEAST_M = 0.12 // not worth a step for less
const WIDE_M = 0.3 // nor is a ball he catches with an ordinary reach
const FRONT_M = [0.15, 0.5] // where he likes the ball: this far in front of him
const ASIDE_M = 0.3 // and at most this far to a side
const FROM_OWN_M = 1.4 // never farther from where the recording has him
const SEES_S = 0.25 // after the release he knows that it is off line
const GOES_S = 0.62 // his steps take this long
const STAYS_S = 0.3 // he is still there this long after the ball
const BACK_S = 1
const SOON_S = 0.5 // or this long after the ball with a runner on his way
const BUSY_S = [0.45, 0.95] // with less time than this to his own throw or tag he stays
const ROOM_M = 0.75 // to any other man, or as much as bag-room.js gave him beside a runner
const PAST_M = 2.6 // a throw that goes by nearer than this was meant for him
const PAST_HEIGHT_M = 2.9
const PAST_MPS = 8
const AT_BAG_M = 3
const OTHERS_S = 1.2 // taken by another man this soon, it was meant for him
const ARM_M = 1.05 // from the middle of his path to the glove at full reach
const SHORT_M = 0.3 // his glove is short of the ball by this much
const IN_FLIGHT_S = 5 // the longest throws are in the air or on the hop for about this long
const TOUCH_M = 1.7 // a ball that turns this near to him came off his glove
const GLOVE_M = 0.65

const flat = (track, t) => poseAt(track, t).position.setZ(0)
const level = (v) => v.clone().setZ(0)

export function goToThrows(play, park) {
  if (!play.catches || !play.actors || !park?.base || play.pitch?.call !== 'InPlay') return play
  const moves = new Map()
  const reaches = []
  const add = (actor, move) => {
    if (move) moves.set(actor.id, [...(moves.get(actor.id) ?? []), move])
  }
  const { catches } = play
  const man = (id) => play.actors.find((a) => a.id === id)
  for (const thrown of catches) {
    if (thrown.throwAt == null) continue
    const taken = catches.find((c) => c.at > thrown.throwAt)
    const missed = getsBy(play, thrown, taken, park)
    if (missed) {
      const { actor, by, ...reach } = missed
      const move = stepTo(play, actor, by, thrown.throwAt, reach.at, reach.at + STAYS_S + BACK_S)
      const spot = flat(actor.track, reach.at)
      if (move) spot.add(move.by)
      if (!reach.knocked) reach.point = shortOf(spot, reach.point)
      reaches.push({ ...reach, id: actor.id })
      add(actor, move)
    }
    if (!taken || taken.id === thrown.id || taken.diving || taken.base != null || taken.receive) continue
    // Not when he had to get up or run it down first.
    if (missed && taken.id === missed.actor.id) continue
    // Nor when the throw got away and he ran it down seconds later.
    if (taken.at - thrown.throwAt > IN_FLIGHT_S) continue
    const actor = man(taken.id)
    // Beside a base with a runner on it he already stands where he can take it (bag-room.js).
    if (actor.beside) continue
    const next = Math.min(taken.throwAt ?? Infinity, ...[...taken.tags ?? [], ...taken.touches ?? []].map((e) => e.at))
    const by = wide(play, actor, taken.at)?.multiplyScalar(ease(next - taken.at, ...BUSY_S))
    if (by) add(actor, stepTo(play, actor, by, thrown.throwAt, taken.at, Math.min(taken.at + STAYS_S + BACK_S, next - 0.05)))
  }
  if (!moves.size && !reaches.length) return play
  const actors = play.actors.map((a) => {
    const toThrow = moves.get(a.id)
    if (!toThrow) return a
    const track = shifted(a.track, toThrow)
    return { ...a, track, own: a.own ?? a.track, toThrow, stepsFrom: { track: a.track, to: track } }
  })
  return { ...play, actors, reaches }
}

// How far he has to go to have a ball he catches in front of him.
function wide(play, actor, at) {
  const point = ballAt(play.ball, at)
  const from = level(ballAt(play.ball, at - 0.12).sub(point))
  if (from.length() < 0.3) return null
  const ahead = from.normalize()
  const aside = across(angle(ahead))
  const off = level(point).sub(flat(actor.track, at))
  const [front, side] = [off.dot(ahead), off.dot(aside)]
  const by = ahead.multiplyScalar(front - clamp(front, ...FRONT_M))
    .addScaledVector(aside, side - clamp(side, -ASIDE_M, ASIDE_M)).clampLength(0, FURTHEST_M)
  return by.length() < WIDE_M ? null : by
}

// The man a throw was meant for when he did not get it, and where the ball was
// as it came to him.
function getsBy(play, thrown, taken, park) {
  const d = park.base / Math.SQRT2
  const bags = [[d, d], [0, 2 * d], [-d, d], [0, 0]]
  const end = taken?.at ?? play.ball.at(-1)[0]
  const men = play.actors.filter((a) => a.fielding && a.id !== thrown.id)
  const near = (a, t) => flat(a.track, t).distanceTo(level(ballAt(play.ball, t)))
  const knocked = knockedAt(play, thrown.throwAt + 0.1, end - 0.08)
  if (knocked != null) {
    const [actor] = men.filter((a) => near(a, knocked) < TOUCH_M).sort((a, b) => near(a, knocked) - near(b, knocked))
    if (actor && !down(play, actor, knocked)) {
      const point = ballAt(play.ball, knocked)
      const off = level(point).sub(flat(actor.track, knocked))
      return { actor, at: knocked, point, knocked: true, by: off.setLength(clamp(off.length() - GLOVE_M, 0, FURTHEST_M)) }
    }
  }
  let last = null
  for (const actor of men) {
    for (let t = thrown.throwAt + SEES_S; t < end - 0.4; t += 1 / 60) {
      const gap = near(actor, t)
      if (gap > PAST_M || gap > near(actor, t - 1 / 60) || gap > near(actor, t + 1 / 60)) continue
      const point = ballAt(play.ball, t)
      const pace = ballAt(play.ball, t + 0.02).distanceTo(point) / 0.02
      const { x, y } = flat(actor.track, t)
      if (point.z > PAST_HEIGHT_M || pace < PAST_MPS || !bags.some(([a, b]) => Math.hypot(a - x, b - y) < AT_BAG_M)) continue
      if (taken && taken.id !== actor.id && taken.at - t < OTHERS_S || down(play, actor, t)) continue
      const off = level(point).sub(flat(actor.track, t))
      // It can go by another man on its way to him.
      if (!last || t > last.at)
        last = { actor, at: t, point, by: off.setLength(clamp(gap - ARM_M - SHORT_M, 0, FURTHEST_M)) }
      break
    }
  }
  return last
}

const down = (play, actor, at) => (play.missedDives ?? []).some((e) => e.id === actor.id && at > e.at - 0.6 && at < e.up)

// When the ball turns or loses its speed in the air, well above the ground.
function knockedAt({ ball }, from, to) {
  for (let i = 1; i < ball.length; i++) {
    const [t, p] = ball[i]
    if (t < from || t > to || p[2] < 0.25) continue
    const pace = (at) => level(ballAt(ball, at + 0.01).sub(ballAt(ball, at))).multiplyScalar(100)
    const [before, after] = [pace(t - 0.03), pace(t + 0.02)]
    if (before.length() > PAST_MPS && (after.length() < 0.6 * before.length() || before.angleTo(after) > 0.3)) return t
  }
  return null
}

// The glove at full reach toward the ball, but short of it.
function shortOf(spot, point) {
  const off = level(point).sub(spot)
  const reach = Math.max(0.35, Math.min(ARM_M, off.length() - SHORT_M))
  // A ball that goes by close to his body goes under his glove, or over it if it is high.
  const near = Math.sqrt(Math.max(0, SHORT_M ** 2 - (off.length() - reach) ** 2))
  const z = point.z + (point.z < 1.5 ? near : -near)
  return spot.add(off.setLength(reach)).setZ(clamp(z, 0.2, 2.3))
}

function stepTo(play, actor, by, throwAt, at, home) {
  if (by.length() < LEAST_M) return null
  const from = Math.max(throwAt + SEES_S, at - GOES_S)
  if (at - from < 0.25 || home - at < 0.3) return null
  // Not into another man: he goes only as far as there is room.
  const others = play.actors.filter((a) => a !== actor)
  const free = ([part, move]) => {
    for (let t = from; t <= move.home; t += 0.05) {
      const here = flat(actor.track, t)
      const there = here.clone().addScaledVector(by, part * share(move, t))
      // One who has stepped off a bag for a runner (bag-room.js) is some way off already.
      if (actor.own && there.distanceTo(flat(actor.own, t)) > FROM_OWN_M && there.distanceTo(flat(actor.own, t)) > here.distanceTo(flat(actor.own, t)) + 0.01) return false
      if (others.some((o) => {
        const him = flat(o.track, t)
        const room = him.distanceTo(there)
        return room < (actor.beside ? BAG_ROOM_M : ROOM_M) && room < him.distanceTo(here) - 0.01
      })) return false
    }
    return true
  }
  // With a runner on his way he goes back at once.
  const moves = [home, at + SOON_S].filter((end) => end <= home)
    .map((end) => ({ from, at, leave: Math.min(at + STAYS_S, end - 0.4), home: end, by }))
  const best = [1, 0.8, 0.6, 0.4].flatMap((part) => moves.map((move) => [part, move])).find(free)
  if (!best || best[0] * by.length() < LEAST_M) return null
  return { ...best[1], by: by.multiplyScalar(best[0]) }
}

const share = ({ from, at, leave, home }, t) => ease(t, from, at) * (1 - ease(t, leave, home))

function shifted(track, moves) {
  const times = new Set(track.map(([t]) => t))
  for (const { from, at, leave, home } of moves)
    for (const [a, b] of [[from, at], [leave, home]])
      for (let i = 0; i <= 12; i++) times.add(a + ((b - a) * i) / 12)
  return [...times].sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4).map((t) => {
    const { position, yaw } = poseAt(track, t)
    for (const move of moves) position.addScaledVector(move.by, share(move, t))
    return [t, position.toArray(), yaw]
  })
}
