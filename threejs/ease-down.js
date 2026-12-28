import { Vector3 as V } from 'three'
import { HEAD_FIRST_UP_S, divesBack, stealSlide } from './field-slide.js'
import { angle, clamp, ease, forward, turn } from './motion.js'
import { BALL_RADIUS } from './ball-trail.js'
import { breakLength, FOUL_BREAK_S } from './inning.js'
import { isFoul } from './foul-read.js'
import { CANOPY_START } from './dugout-layout.js'
import { isSideChange } from './side-change.js'
import { scorers } from './scorer-finish.js'
import { ballAt, poseAt } from './tracks.js'

// The simulator stops recording when the play is over, with men still on the
// run. Let them slow down over a few steps, and let a foul ball travel on,
// instead of freezing (Nathan, 7855/198 and 7855/3, #121). Only the viewer's
// copy changes. `recordedEnd` keeps the moment the recording stopped.
export const EASE_LIMIT_S = 2
export const EASE_WALK_MPS = 1.5
export const EASE_ROOM_M = 0.9
// How hard a man brakes (m/s2): gently if nobody is in his way, then harder, then with a bend.
const BRAKE = [4.5, 6, 8, 11]
const BEND = [0, 0.35, -0.35, 0.7, -0.7, 1.2, -1.2]
// Ways round a man standing on his way back, in metres to the side of his base.
const AROUND = [0, 1.2, -1.2, 2.4, -2.4, 4, -4]
// He turns out of the way before he stops harder than legs like to (#255).
const stops = (brakes) => [brakes.slice(0, 2), brakes.slice(2)].flatMap((some) =>
  BEND.flatMap((bend) => some.map((brake) => ({ brake, bend }))))
const BRAKE_RAMP_S = 0.2
// A fielder who takes the ball to a base himself steps on it and runs on for some
// steps, out of the runner's way (Alonso, 2024-06-05, and Santana, 2024-06-13).
const OVER_BAG = [1.2, 2]
// This near behind a base he is still on his way over it.
const PAST_M = 2.5
// And how far he comes round to the infield as he slows down, rad [E].
const ROUND = 1.5
// He slows down for it without a hard stop, so he is upright this long before he is there (s) [E].
const UPRIGHT_S = 0.7
const WALL_ROOM_M = 0.6
const UPRIGHT_M = 0.9 // he takes a ball higher than this without bending down
const MOVING_MPS = 0.5
const RUNNING_MPS = 2
// How fast a man goes back after a foul when he is far from his base, and how fast
// a runner does while the ball can still be caught (m/s). Both are estimates.
export const TROT_BACK_MPS = 2.8
export const HURRY_BACK_MPS = 4.5
const FAR_M = 4
const DT = 0.05
const G = 9.81

// How far a spot is from a wall.
export function nearest([ax, ay], [bx, by], x, y) {
  const dx = bx - ax
  const dy = by - ay
  const u = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1), 0, 1)
  return Math.hypot(x - ax - u * dx, y - ay - u * dy)
}

export function walls(park) {
  const { fence = [], foulWalls = [] } = park ?? {}
  return [
    ...fence.slice(1).map((to, i) => ({ from: fence[i], to, height: park.heights?.[i] ?? park.height ?? 2.4 })),
    ...foulWalls.map((w) => ({ from: w.from, to: w.to, height: w.height || w.roof || 0 })),
  ]
}

const wallRoom = (sides, x, y) =>
  Math.min(Infinity, ...sides.map((w) => nearest(w.from, w.to, x, y)))

// The velocity of his last recorded steps.
function lastVelocity(track) {
  // A play that ends on a catch can repeat his place in one last short sample.
  const [[t0, a], [t1, b]] = track.length > 2 ? track.slice(-2) : [[-Infinity, []], [0, []]]
  if (t1 - t0 < 0.05 && a[0] === b[0] && a[1] === b[1]) return lastVelocity(track.slice(0, -1))
  const [end, xyz] = track.at(-1)
  const at = Math.max(track[0][0], end - 0.1)
  if (end - at < 0.02) return new V()
  return new V(...xyz).sub(poseAt(track, at).position).setZ(0).divideScalar(end - at)
}

// The padding stops a man who has no room left. He goes on along it, not through it.
const PADDING_M = 0.25
function keepInFront([x0, y0], p, sides) {
  for (const { from: [ax, ay], to: [bx, by] } of sides) {
    const long = Math.hypot(bx - ax, by - ay)
    if (!long) continue
    const [ux, uy] = [(bx - ax) / long, (by - ay) / long]
    const off = (x, y) => (x - ax) * uy - (y - ay) * ux
    const along = (p.x - ax) * ux + (p.y - ay) * uy
    const start = off(x0, y0)
    if (along < 0 || along > long || Math.abs(start) > 20) continue
    const side = Math.sign(start) || 1
    const short = Math.min(PADDING_M, Math.abs(start)) - side * off(p.x, p.y)
    if (short <= 0) continue
    p.x += side * short * uy
    p.y -= side * short * ux
  }
}

function coast(track, velocity, brake, bend, until, sides = []) {
  const [start, xyz, yaw] = track.at(-1)
  const p = new V(...xyz)
  const knots = []
  let speed = velocity.length()
  let way = angle(velocity)
  const total = speed / brake
  for (let t = start + DT; speed > 0 && t <= until + 1e-6; t += DT) {
    const next = Math.max(0, speed - brake * Math.min(1, (t - start) / BRAKE_RAMP_S) * DT)
    way += (bend * DT) / Math.max(DT, total)
    p.addScaledVector(forward(way), ((speed + next) / 2) * DT)
    keepInFront(xyz, p, sides)
    speed = next
    knots.push([t, p.toArray(), yaw])
  }
  return knots
}

// After a foul he slows to a walk, comes round and goes back to his place. Until
// `hurry` he runs, so that he is on the base for a catch. Far off he trots.
function walkBack(track, velocity, to, until, { brake, bend, hurry = 0 }) {
  const [start, xyz, yaw] = track.at(-1)
  const p = new V(...xyz)
  const knots = []
  let speed = velocity.length()
  const running = speed / brake
  let way = speed > MOVING_MPS ? angle(velocity) : angle(to.clone().sub(p))
  for (let t = start + DT; t <= until + 1e-6; t += DT) {
    const left = Math.hypot(to.x - p.x, to.y - p.y)
    if (left < 0.05) break
    const aim = turn(way, angle(to.clone().sub(p)), 1) - way
    const back = Math.cos(aim) < 0.5
    const fast = Math.abs(aim) > 0.6 ? EASE_WALK_MPS : t < hurry ? HURRY_BACK_MPS
      : EASE_WALK_MPS + (TROT_BACK_MPS - EASE_WALK_MPS) * ease(left, 1, FAR_M)
    const most = Math.min(fast, Math.sqrt((t < hurry ? 5 : 3) * left))
    speed = speed > most
      ? Math.max(most, speed - brake * Math.min(1, (t - start) / BRAKE_RAMP_S) * DT)
      : Math.min(most, speed + (t < hurry ? 4 : 2) * DT)
    // Hold the line until he is nearly down to a walk, then make the turn.
    const rate = speed > 3 && back ? 0 : 2.4
    way += rate ? clamp(aim, -rate * DT, rate * DT) : (bend * DT) / running
    p.addScaledVector(forward(way), Math.min(left, speed * DT))
    knots.push([t, p.toArray(), yaw])
  }
  return knots
}

// Nothing in the recording says where a dead ball goes. Let it fall, hop,
// roll and die, with a wall in the way if it is lower than the wall.
export function deadBallTrack(play, park, until) {
  const [start, xyz, velocity] = play.ball.at(-1)
  const p = new V(...xyz)
  const v = new V(...velocity)
  const sides = walls(park)
  // One that has cleared the low wall comes down in the seats.
  const seats = p.z > 0.6 && wallRoom(sides, p.x, p.y) < 0.6
  const floor = seats ? Math.max(BALL_RADIUS, p.z - 0.4) : BALL_RADIUS
  const track = [[start, p.toArray(), v.toArray()]]
  const dt = 1 / 60
  for (let t = start + dt; t <= until + 1e-6; t += dt) {
    const from = p.clone()
    if (p.z > floor + 0.005 || v.z > 0) v.z -= G * dt
    p.addScaledVector(v, dt)
    if (p.z <= floor) {
      p.z = floor
      const grip = seats ? 0.35 : 0.72
      if (v.z < -1) {
        v.x *= grip
        v.y *= grip
        v.z *= -(seats ? 0.3 : 0.42)
      } else {
        v.z = 0
        const speed = Math.hypot(v.x, v.y)
        const slower = Math.max(0, speed - (seats ? 8 : 1 + 0.012 * speed * speed) * dt)
        const keep = speed > 0 ? slower / speed : 0
        v.x *= keep
        v.y *= keep
      }
    }
    if (!seats) {
      const wall = sides.find((w) => p.z < w.height && nearest(w.from, w.to, p.x, p.y) < 0.12 &&
        nearest(w.from, w.to, p.x, p.y) < nearest(w.from, w.to, from.x, from.y))
      if (wall) {
        const along = new V(wall.to[0] - wall.from[0], wall.to[1] - wall.from[1], 0).normalize()
        const slide = 0.6 * (v.x * along.x + v.y * along.y)
        const out = new V(-along.y, along.x, 0)
        const push = -0.35 * (v.x * out.x + v.y * out.y)
        v.set(slide * along.x + push * out.x, slide * along.y + push * out.y, v.z)
        p.set(from.x, from.y, p.z)
      }
    }
    track.push([t, p.toArray(), v.toArray()])
  }
  return track
}

// The last out can cut a slide short of the bag. Let the dirt stop him there.
function slideIn(track, velocity, bag) {
  const [start, xyz, yaw] = track.at(-1)
  const from = new V(...xyz)
  const left = Math.hypot(bag.x - from.x, bag.y - from.y)
  const speed = velocity.length()
  const line = bag.clone().sub(from).setZ(0).normalize()
  if (speed < 2.5 || left < 0.2 || left > 4 || line.dot(velocity) < 0.9 * speed) return []
  const brake = clamp(speed ** 2 / (2 * left), 5, 14)
  const time = speed / brake
  const far = Math.min(left, (speed * time) / 2)
  const knots = []
  for (let i = 1; i <= 10; i++) {
    const u = i / 10
    knots.push([start + u * time, from.clone().addScaledVector(line, far * u * (2 - u)).toArray(), yaw])
  }
  return knots
}

// Has the recording more for this man to do after his last step?
const busyAfter = (play, id, at) => play.catches?.some((c) => c.id === id &&
  [c.at, c.throwAt, ...(c.touches ?? []).map((e) => e.at), ...(c.tags ?? []).map((e) => e.at)]
    .some((t) => t > at + 0.02))

// The last sample of a recording that ends between two others has everyone where
// he was a moment before. Men on the run then stand still, or slow to half their
// speed, for up to a tenth of a second and speed up again as they ease down.
// Leave out a last sample that asks for a harder stop than legs make (#247).
const SAMPLE_S = 0.1
const HARD = 14 // m/s2
const lagsAtEnd = (track) => {
  if (track.length < 4) return false
  const [[t0, a], [t1, b], [t2, c]] = track.slice(-3)
  if (t1 <= t0 || t2 <= t1 || t2 - t1 > SAMPLE_S + 0.002) return false
  const speed = Math.hypot(b[0] - a[0], b[1] - a[1]) / (t1 - t0)
  const last = Math.hypot(c[0] - b[0], c[1] - b[1]) / (t2 - t1)
  return speed > RUNNING_MPS && (speed - last) / ((t2 - t0) / 2) > HARD
}

export function keepRunning(play, base) {
  if (!play.pitch || !play.actors) return play
  const d = base / Math.SQRT2
  const plates = [[0, 0], [d, d], [0, 2 * d], [-d, d]]
  // A man who slid or dived, or who has got to a base, may be at rest.
  const down = new Set([...divesBack(play), ...(play.slides ?? [])].map((e) => e.runner))
  down.add(play.pivotSlide?.runner)
  let changed = false
  const actors = play.actors.map((actor) => {
    const { id, track } = actor
    if (down.has(id) || !lagsAtEnd(track) || stealSlide(play, actor)) return actor
    const [at] = track.at(-2)
    const [x, y] = track.at(-1)[1]
    if (plates.some(([bx, by]) => Math.hypot(x - bx, y - by) < 0.05) || busyAfter(play, id, at - 0.03)) return actor
    changed = true
    return { ...actor, track: track.slice(0, -1) }
  })
  return changed ? { ...play, actors } : play
}

// Is he on his way off a base?
const past = (track, velocity, bags) => {
  const [x, y] = track.at(-1)[1]
  return bags.some((b) => Math.hypot(b.x - x, b.y - y) < PAST_M && (b.x - x) * velocity.x + (b.y - y) * velocity.y <= 0)
}

// He has the ball, and gets to a base with it as the recording ends, or has just stepped
// on one: a pitcher who covers first walks on past it with the ball at his chest.
const stepsOn = (play, { id, track, fielding }, velocity, bags) => {
  const [last, [x, y]] = track.at(-1)
  return fielding && play.catches?.filter((c) => c.at < last).at(-1)?.id === id &&
    (past(track, velocity, bags) || bags.some((b) => Math.hypot(b.x - x, b.y - y) < 0.9))
}

export function easeDown(play, park, nextPlay) {
  const { pitch, duration } = play
  if (!play.actors) return play
  const foul = isFoul(play)
  // In a live game the next pitch is not there yet. A foul still has its three seconds.
  const wait = foul ? FOUL_BREAK_S
    : nextPlay && !isSideChange(play, nextPlay) ? breakLength([play, nextPlay], 0) : EASE_LIMIT_S
  const until = duration + (foul ? wait : Math.min(wait, EASE_LIMIT_S))
  const sides = walls(park)
  const d = (park?.base ?? 27.432) / Math.SQRT2
  const bags = [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0)]
  const scored = new Set(scorers(play).map((a) => a.id))
  const held = new Set([play.pivotSlide?.runner])
  // One who is still down from a dive back stays on the bag.
  for (const { runner, up } of divesBack(play))
    if (up > play.actors.find((a) => a.id === runner)?.track.at(-1)[0] - 0.02) held.add(runner)
  let slides = play.slides
  const tracks = new Map(play.actors.map((a) => [a.id, a.track]))
  const runsOver = new Map()
  let end = foul ? until : duration
  // Somebody could still catch it.
  const foulFly = foul && play.ball.some(([t, [, , z]]) => t > pitch.contact && z > 3)

  // Everyone's place at each moment, looked up once for each route.
  const from = Math.min(...play.actors.map((a) => a.track.at(-1)[0]))
  const count = Math.ceil((until - from) / DT) + 2
  const spots = new Map()
  const place = (id) => {
    const track = tracks.get(id)
    if (spots.get(id)?.track !== track) spots.set(id, {
      track, at: Array.from({ length: count }, (_, i) => poseAt(track, from + i * DT).position),
    })
    return spots.get(id).at
  }
  const gapAt = (id, [t, [x, y]]) => {
    const i = clamp(Math.round((t - from) / DT), 0, count - 1)
    let gap = Infinity
    for (const other of tracks.keys()) {
      if (other === id) continue
      const q = place(other)[i]
      gap = Math.min(gap, (q.x - x) ** 2 + (q.y - y) ** 2)
    }
    return Math.sqrt(gap)
  }
  // How near a route comes to anyone else, or to a wall. Where he ends up, he
  // stands until the next pitch. Nobody eases down for more than 20 metres.
  const roomOn = (id, route) => {
    if (!route.length) return gapAt(id, tracks.get(id).at(-1))
    const [, [x0, y0]] = tracks.get(id).at(-1)
    const near = sides.filter((w) => nearest(w.from, w.to, x0, y0) < 20)
    let room = Infinity
    for (const knot of route)
      room = Math.min(room, gapAt(id, knot), wallRoom(near, knot[1][0], knot[1][1]) + EASE_ROOM_M - WALL_ROOM_M)
    const [last, spot] = route.at(-1)
    for (let t = last + 2 * DT; t < until; t += 2 * DT) room = Math.min(room, gapAt(id, [t, spot]))
    return room
  }
  // The first of these routes that keeps clear of everyone, or the clearest.
  const clearest = (id, routes) => {
    let best = null
    for (const make of routes) {
      const route = make()
      const room = roomOn(id, route)
      if (!best || room > best.room + 0.01) best = { route, room }
      if (room >= EASE_ROOM_M) break
    }
    return best.route
  }

  // Somebody can still stand where he is walking to. He waits a step short of him.
  const waitShort = (id, route) => {
    const room = roomOn(id, route)
    if (room >= EASE_ROOM_M) return route
    for (let i = 1; i < route.length; i++) {
      const [t, [x, y]] = route[i]
      const [t0, [x0, y0]] = route[i - 1]
      const walking = Math.hypot(x - x0, y - y0) / (t - t0) <= EASE_WALK_MPS + 0.1
      if (walking && roomOn(id, route.slice(0, i)) > room + 0.1 && gapAt(id, route[i]) < EASE_ROOM_M)
        return route.slice(0, i)
    }
    return route
  }

  // A hitter who sees on his way that the ball is foul slows down, waits there
  // until the ball is dead and walks back to the plate.
  const stopAndBack = (id, track, velocity, to, side) => {
    const stop = clearest(id, stops(BRAKE).map(({ brake, bend }) => () =>
      coast(track, velocity, brake, bend, until, sides)))
    const [t, xyz, yaw] = stop.at(-1) ?? track.at(-1)
    const stood = [...stop, ...(t < duration ? [[duration, xyz, yaw]] : [])]
    const from = [...track, ...stood]
    tracks.set(id, from)
    const back = waitShort(id, clearest(id, AROUND.map((off) => () =>
      walkBack(from, new V(), to.clone().addScaledVector(side, off), until, { brake: BRAKE[0], bend: 0 }))))
    return [...stood, ...back]
  }

  // Fielders keep out of the way of men walking back, so the runners go first.
  const order = [...play.actors].sort((a, b) => Number(a.fielding) - Number(b.fielding))
  for (const actor of order) {
    const { id, track, fielding } = actor
    const last = track.at(-1)[0]
    if (scored.has(id) || held.has(id)) continue
    // An earlier step has already carried him past the recording.
    if (last > duration + 0.02) {
      end = Math.max(end, Math.min(last, until))
      continue
    }
    if (track.length < 2 || busyAfter(play, id, last)) continue
    // The man who held the runner is on his fielding spot when the pitch is let
    // go, and stands there for the rest of the recording (#242).
    if (fielding && last <= 0.01 && duration > 0.3) continue
    const velocity = lastVelocity(track)
    const speed = velocity.length()
    let knots
    // One he has got up from again no longer counts.
    const slide = slides?.find((s) => s.runner === id && !(s.up < last))
    if (slide) {
      // The recording can end between two of its samples.
      if (Math.abs(slide.end - last) > SAMPLE_S + 0.02) continue
      knots = slideIn(track, velocity, slide.base > 3 ? new V() : bags[slide.base - 1])
      if (!knots.length) continue
      const later = knots.at(-1)[0] - slide.end
      slides = slides.map((s) => (s === slide ? { ...s, end: s.end + later, up: s.up + later } : s))
    } else if (foul && !fielding) {
      const start = pitch.before.bases.indexOf(id)
      const to = start < 0 ? new V(...track[0][1]).setZ(0) : bags[start]
      const here = new V(...track.at(-1)[1])
      if (speed < MOVING_MPS && here.distanceTo(to) < 1) continue
      const side = new V(here.y - to.y, to.x - here.x, 0).normalize()
      if (start < 0 && last < duration - 0.1) {
        knots = stopAndBack(id, track, velocity, to, side)
        if (!knots.length) continue
        tracks.set(id, [...track, ...knots])
        continue
      }
      const hurry = foulFly && pitch.before.outs < 2 ? duration : 0
      knots = waitShort(id, clearest(id, BRAKE.flatMap((brake) => BEND.flatMap((bend) => AROUND.map((off) => () =>
        walkBack(track, velocity, to.clone().addScaledVector(side, off), until, { brake, bend, hurry }))))))
      // With men in every way back he slows down where he is and lets them pass.
      const room = roomOn(id, knots)
      if (room < EASE_ROOM_M) {
        const stop = clearest(id, stops(BRAKE).map(({ brake, bend }) => () =>
          coast(track, velocity, brake, bend, until, sides)))
        if (roomOn(id, stop) > room + 0.1) knots = stop
      }
    } else {
      if (speed < MOVING_MPS) continue
      // A man bent over the ball he has just taken plants and stops sooner. One who
      // ran under a fly takes the steps he needs (#255).
      const taking = play.catches?.some((c) => c.id === id && c.at > last - 0.25 &&
        !(c.caughtInAir && !c.diving && ballAt(play.ball, c.at).z > UPRIGHT_M))
      const over = !taking && stepsOn(play, actor, velocity, bags)
      if (over) runsOver.set(id, last - UPRIGHT_S)
      const brakes = taking ? BRAKE.slice(3) : over ? [...OVER_BAG, ...BRAKE] : BRAKE
      const ways = stops(brakes)
      // With the out made he comes round to the infield, to see the other runners.
      if (over && past(track, velocity, bags)) {
        const round = clamp(turn(0, angle(bags[1].clone().multiplyScalar(0.5).sub(new V(...track.at(-1)[1]))) - angle(velocity), 1), -ROUND, ROUND)
        ways.unshift(...[1, 0.6].flatMap((share) => OVER_BAG.map((brake) => ({ brake, bend: share * round }))))
      }
      knots = clearest(id, ways.map(({ brake, bend }) => () =>
        coast(track, velocity, brake, bend, until, sides)))
    }
    if (!knots.length) continue
    tracks.set(id, [...track, ...knots])
    end = Math.max(end, knots.at(-1)[0])
  }

  // The picture stays with a man who slid in head first until he is up again.
  const divers = play.actors.filter((a) => !a.fielding && play.headFirst?.includes(a.id))
  const risen = [
    ...(slides ?? []).filter((s) => s.headFirst).map((s) => s.up),
    ...divers.map((a) => (stealSlide(play, a)?.end ?? -Infinity) + HEAD_FIRST_UP_S),
  ]
  for (const up of risen) end = Math.max(end, up + 0.2)

  if (end <= duration && play.actors.every((a) => tracks.get(a.id) === a.track)) return play
  const deadBall = foul && !play.catches?.length && play.ball.length > 1
    ? deadBallTrack(play, park, end) : undefined
  const next = {
    ...play,
    recordedEnd: duration,
    duration: end,
    deadBall,
    dropIntoPit: deadBall && dugoutDrop(deadBall, park),
    slides,
    actors: play.actors.map((a) => {
      if (tracks.get(a.id) === a.track) return a
      const eased = { ...a, track: tracks.get(a.id) }
      if (runsOver.has(a.id)) eased.runOut = runsOver.get(a.id)
      return eased
    }),
  }
  // The cameras stay with the ball after the umpires have ruled on it.
  if (deadBall) next.followed = { ...next, ball: [...play.ball, ...deadBall.slice(1)] }
  return next
}

// A foul has already been called. A recording can end in the open
// strip at field level, or at roof height in front of the actual roof.
// Only the *unrecorded* tail may drop out of sight. Leave both the
// recorded samples and the original followed track for the camera alone.
export function dugoutDrop(track, park) {
  for (const { from, to, roof } of park?.foulWalls ?? []) {
    if (!roof) continue
    const dx = to[0] - from[0], dy = to[1] - from[1]
    const length = Math.hypot(dx, dy)
    for (const [at, [x, y, z], velocity] of track) {
      const u = x - from[0], v = y - from[1]
      const depth = (v * dx - u * dy) / length
      const along = (u * dx + v * dy) / length
      if (depth <= 1e-6 || depth >= CANOPY_START - 1e-6 || along < 0 || along > length) continue
      if (z > roof + BALL_RADIUS || velocity[2] > 0) continue
      return { at, z, vz: velocity[2] }
    }
  }
}

// The lip hides the ball once it drops below the field. Never let the
// renderer clamp this part of the animation back onto an invisible plane.
export function belowDugoutLip(drop, ball, t) {
  if (!drop || t <= drop.at) return false
  const dt = t - drop.at
  const falling = drop.z + dt * drop.vz - .5 * G * dt * dt
  ball.z = Math.min(ball.z, Math.max(BALL_RADIUS, falling))
  return falling < BALL_RADIUS
}

// Where the ball is once the recording has let go of it.
export function deadBallAt(play, t) {
  if (!play.deadBall || t <= play.deadBall[0][0]) return null
  const p = ballAt(play.deadBall, Math.min(t, play.deadBall.at(-1)[0]))
  // The curve between two samples dips into the ground where a fast ball bounces.
  p.z = Math.max(p.z, BALL_RADIUS)
  return p
}
