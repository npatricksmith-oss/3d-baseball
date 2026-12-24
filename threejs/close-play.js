// Close plays at a base, and the angles that show each of them best (#221).
import { Vector3 as V } from 'three'
import { bodyCapsules } from './body-tag.js'
import { glide, planPath } from './camera-path.js'
import { nearest, walls } from './ease-down.js'
import { clamp, ease } from './motion.js'
import { momentAt } from './moment.js'
import { coachPose, firstCoach, thirdCoach } from './third-coach.js'
import { poseAt } from './tracks.js'
import { umpirePose, umpires } from './umpires.js'

// 'close-1' is the best angle, 'close-2' the best one from another side.
export const CLOSE_VIEW = /^close-([12])$/

// The ball and the runner come to the base within this much time of each other.
const CLOSE_S = 0.5
const ON_BAG_M = 1.2
const NAMES = [null, 'first', 'second', 'third', 'home']

// What the replay shows, on both sides of the moment that decides the play.
export const BEFORE_S = 1
export const AFTER_S = 0.55
export const REPLAY_RATE = 0.25

// The base he is tagged at, if he is near one. The recording names none on a steal.
const TAG_NEAR_M = 2.5
function baseNear(point, base) {
  const d = base / Math.SQRT2
  const bags = [null, [d, d], [0, 2 * d], [-d, d], [0, 0]].map((p) => p && new V(...p, 0))
  const number = [1, 2, 3, 4].find((i) => bags[i].distanceTo(point) < TAG_NEAR_M)
  return number ? { base: number, bag: bags[number] } : { base: null, bag: null }
}

const flat = (actor, t) => poseAt(actor.recorded ?? actor.track, t).position.setZ(0)

// How far apart in time the ball and this runner get to the bag, or null if he is not going there.
// The recording of a man who is out can stop just before the bag, so use his speed.
function gap(runner, bag, at) {
  const away = flat(runner, at).distanceTo(bag)
  if (away <= ON_BAG_M) {
    for (let since = 0; since <= CLOSE_S; since += 0.02)
      if (flat(runner, at - since).distanceTo(bag) > ON_BAG_M) return since
    return null
  }
  const speed = (flat(runner, at - 0.3).distanceTo(bag) - away) / 0.3
  return speed > 2 ? (away - 0.4) / speed : null
}

// The closest play at a base in this recording, or null. `at` is the moment that decides it.
const found = new WeakMap()
export function closePlay(play, events, base = 27.432) {
  const known = found.get(play)
  if (known?.events === events) return known.close
  const runners = play.actors.filter((a) => !a.fielding)
  const all = []
  for (const event of events) {
    for (const tag of event.tags) {
      const runner = runners.find((a) => a.id === tag.runner)
      if (runner) all.push({ kind: 'tag', at: tag.at, event, runner, margin: 0, ...baseNear(flat(runner, tag.at), base) })
    }
    const arrivals = [
      ...(event.bag && !event.caughtInAir ? [{ at: event.at, bag: event.bag, base: event.base }] : []),
      ...event.touches,
    ]
    for (const { at, bag, base } of arrivals) for (const runner of runners) {
      const margin = gap(runner, bag, at)
      if (margin != null && margin <= CLOSE_S) all.push({ kind: 'race', at, event, runner, bag, base, margin })
    }
  }
  const close = all.sort((a, b) => a.margin - b.margin || b.at - a.at)[0] ?? null
  if (close) close.title = close.kind === 'tag'
    ? 'Tag' + (close.base ? ` at ${NAMES[close.base]}` : ' on the runner')
    : close.base === 4 ? 'Play at the plate' : `Close play at ${NAMES[close.base]}`
  found.set(play, { events, close })
  return close
}

// ---------------------------------------------------------------- who hides what

// From the last stride to just after the ball is there.
const LOOKS = [-0.3, -0.15, 0, 0.12]
const NEAR_M = 14 // men farther away cannot get between the lens and the play
const OWN_M = 0.2 // the glove round the ball, or the shoe round the foot, does not hide it
const CLOTH_M = 0.03

// A pose with `mirror` -1 is drawn as its mirror image across x = 0 (scene.js). Here he is as drawn.
function asDrawn({ mirror = 1, gloveArm, pelvis, neck, arms, legs }) {
  const at = (p) => new V(p.x * mirror, p.y, p.z)
  const joints = (limb, names) => Object.fromEntries(names.map((name) => [name, at(limb[name])]))
  return {
    gloveArm, pelvis: at(pelvis), neck: at(neck),
    arms: arms.map((arm) => joints(arm, ['shoulder', 'elbow', 'hand'])),
    legs: legs.map((leg) => joints(leg, ['hip', 'knee', 'ankle'])),
  }
}

// All the men near the play as capsules, and the points that decide it, at one moment.
function lookAt(play, info, park, { event, runner, bag, kind }, t) {
  const now = momentAt(play, t, info, park)
  const { base } = park
  const middle = flat(event.actor, t)
  const pose = new Map(play.actors.filter((a) => flat(a, t).distanceTo(middle) < NEAR_M).map((a) => [a, asDrawn(now.poseOf(a))]))
  const others = [
    ...[thirdCoach(play), firstCoach(play)].map((a) => coachPose(play, a, t, base, info.events)),
    ...umpires().map((a) => umpirePose(play, a, t, info.events, base, info.timing)),
  ].map(asDrawn).filter((p) => p.pelvis.distanceTo(middle) < NEAR_M)
  const bodies = [...pose.values(), ...others].flatMap(bodyCapsules)
  const fielder = pose.get(event.actor)
  const his = pose.get(runner)
  const spot = bag ?? his.pelvis.clone().setZ(0)
  const foot = (p) => p.legs.map((leg) => leg.ankle).sort((a, b) => a.distanceTo(spot) - b.distanceTo(spot))[0]
  const glove = fielder.arms[fielder.gloveArm].hand
  const points = [{ at: now.ball.distanceTo(glove) < 3 ? now.ball : glove, weight: 1.5 }]
  if (kind === 'tag') points.push({ at: glove, weight: 1.5 }, { at: his.pelvis, weight: 0.7 })
  else points.push({ at: foot(fielder), weight: 0.7 })
  points.push({ at: foot(his), weight: 1.2 })
  if (bag) points.push({ at: bag.clone().setZ(0.1), weight: 1.2 })
  const bystanders = [...pose].filter(([a]) => a !== event.actor && a !== runner).map(([, p]) => p)
    .concat(others).map((p) => p.pelvis.clone())
  return { bodies, bystanders, points: points.map((p) => ({ ...p, at: p.at.clone() })), fielder, his, spot, glove }
}

// How far a line of sight stays from the middle of a limb or a trunk.
const d1 = new V(), d2 = new V(), r = new V()
function apart(p, q, a, b) {
  d1.subVectors(q, p); d2.subVectors(b, a); r.subVectors(p, a)
  const A = d1.dot(d1), E = d2.dot(d2), F = d2.dot(r), C = d1.dot(r), B = d1.dot(d2)
  const den = A * E - B * B
  let s = den > 1e-9 ? clamp((B * F - C * E) / den, 0, 1) : 0
  let u = E > 1e-9 ? (B * s + F) / E : 0
  if (u < 0 || u > 1) {
    u = clamp(u, 0, 1)
    s = clamp((B * u - C) / A, 0, 1)
  }
  return r.addScaledVector(d1, s).addScaledVector(d2, -u).length()
}

// The part of what matters that the lens sees, from 0 to 1.
const short = new V()
function seen(eye, looks) {
  let sum = 0, total = 0
  for (const { bodies, points } of looks) for (const { at, weight } of points) {
    const way = at.distanceTo(eye)
    short.copy(at).lerp(eye, Math.min(1, OWN_M / way))
    let clear = 1
    for (const [a, b, radius] of bodies) {
      const room = apart(eye, short, a, b) - radius - CLOTH_M
      // Half hidden behind an edge is half seen.
      if (room < 0.04) clear = Math.min(clear, Math.max(0, (room + 0.04) / 0.08))
      if (!clear) break
    }
    sum += weight * clear
    total += weight
  }
  return sum / total
}

// How much another man fills the front of the picture (0 to 1): an umpire who hides nothing still
// draws the eye when he stands large between the lens and the play.
function inFront(eye, middle, looks) {
  const look = middle.clone().sub(eye)
  const far = look.length()
  let most = 0
  for (const { bystanders } of looks) for (const man of bystanders) {
    const to = man.clone().sub(eye)
    most = Math.max(most, (1 - ease(to.length() / far, 0.5, 0.95)) * (1 - ease(look.angleTo(to), 0.25, 0.6)))
  }
  return most
}

// ---------------------------------------------------------------- the angles

const DISTANCE_M = 9
const TILTS = [6, 14, 24, 36, 50].map((deg) => (deg * Math.PI) / 180)
const TURNS = 36
const WALL_ROOM_M = 0.6
const MAN_ROOM_M = 2.2 // no one runs into the lens
const APART = Math.PI / 3 // the second angle is at least this far round
const GOOD = 0.75 // and shows at least this much of what the first one shows

const side = (a, b, p) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
const crosses = (a, b, { from, to }) =>
  side(a, b, from) * side(a, b, to) < 0 && side(from, to, a) * side(from, to, b) < 0

// Side on to a direction is 1, along it is 0.
const sideOn = (heading, way) =>
  way.lengthSq() < 1e-6 ? 1 : Math.abs(Math.sin(heading - Math.atan2(way.y, way.x)))

// How much of a close play a camera at `eye` shows, to compare one place with another.
export function seenFrom(eye, play, info, park) {
  const close = closePlay(play, info.events, park.base)
  return seen(eye, LOOKS.map((dt) => lookAt(play, info, park, close, close.at + dt)))
}

const plans = new WeakMap()
// Try the places on a dome round the play and keep the one or two that show it best: the ball and
// the glove, the runner's foot, the fielder's foot and the bag, with nobody in the way, and with
// the runner and the throw going across the picture.
export function closeAngles(play, info, park) {
  const known = plans.get(play)
  if (known?.info === info) return known.angles
  const close = closePlay(play, info.events, park.base)
  const angles = close ? choose(play, info, park, close) : []
  plans.set(play, { info, angles })
  return angles
}

function choose(play, info, park, close) {
  const { at, runner, event } = close
  const looks = LOOKS.map((dt) => lookAt(play, info, park, close, at + dt))
  const key = looks[LOOKS.indexOf(0)]
  const middle = key.spot.clone().lerp(key.fielder.pelvis, 0.5).setZ(0.7)
  const run = flat(runner, at - 0.5).sub(key.spot)
  const reach = key.glove.clone().sub(key.spot).setZ(0)
  if (reach.length() < 0.4) reach.set(0, 0, 0)
  // The places where men stand or run while the replay shows them.
  const men = []
  for (let t = at - BEFORE_S; t <= at + AFTER_S; t += 0.15)
    for (const actor of play.actors) men.push(flat(actor, t))
  const others = key.bodies.map(([a]) => a.clone().setZ(0))
  const fences = walls(park)
  const places = []
  for (let i = 0; i < TURNS; i++) for (const tilt of TILTS) {
    const heading = (2 * Math.PI * i) / TURNS
    const eye = new V(Math.cos(heading) * Math.cos(tilt), Math.sin(heading) * Math.cos(tilt), Math.sin(tilt))
      .multiplyScalar(DISTANCE_M).add(middle)
    const from = [middle.x, middle.y], to = [eye.x, eye.y]
    if (fences.some((w) => crosses(from, to, w) || nearest(w.from, w.to, eye.x, eye.y) < WALL_ROOM_M)) continue
    const ground = eye.clone().setZ(0)
    if (eye.z < 3 && [...men, ...others].some((p) => p.distanceTo(ground) < MAN_ROOM_M)) continue
    const clear = seen(eye, looks)
    const across = 0.6 * sideOn(heading, run) + 0.4 * sideOn(heading, reach)
    // From high up the men are hard to read. Take it only if it shows clearly more.
    const score = 1.5 * clear + 0.22 * across - 0.18 * ease(tilt, 0.3, 0.9) - 0.3 * inFront(eye, middle, looks)
    places.push({ eye, heading, clear, score })
  }
  places.sort((a, b) => b.score - a.score)
  const [best] = places
  if (!best) return []
  const turned = (p) => Math.abs(Math.atan2(Math.sin(p.heading - best.heading), Math.cos(p.heading - best.heading)))
  const second = places.find((p) => turned(p) >= APART && p.clear >= GOOD * best.clear)
  return [best, second].filter(Boolean).map(({ eye, heading, clear }) => ({
    eye, heading, clear, close, path: follow(eye, play, close, key),
  }))
}

const RUN_IN_M = 6 // how far out the runner is picked up
const REACH_S = 0.35

// The lens stays where it is. It turns from the runner on his way in to the base, and closes in.
function follow(eye, play, { at, runner, event }, { spot, points, fielder, his }) {
  // Arms and legs stretch far from the middle of a man, so hold them as they are at the moment itself.
  const stretched = [...points.map((p) => p.at), ...[fielder, his].flatMap((p) => p.legs.map((leg) => leg.ankle))]
  const path = planPath(at - BEFORE_S - REACH_S, at + AFTER_S + REACH_S, (t) => {
    const near = (actor) => flat(actor, t).sub(spot).clampLength(0, RUN_IN_M).add(spot)
    const men = [spot.clone(), near(runner), near(event.actor)]
    const aim = men[1].clone().add(men[2]).add(men[0]).divideScalar(3).setZ(0.85)
    const look = aim.clone().sub(eye).normalize()
    // Head to toe with some room, for the man farthest from the middle.
    const all = [...men.flatMap((p) => [0, 2].map((z) => p.clone().setZ(z))), ...stretched]
    const wide = Math.max(...all.map((p) => look.angleTo(p.clone().sub(eye))))
    return [aim.x, aim.y, aim.z, wide]
  })
  return (t) => glide(path, t, REACH_S)
}

// What the camera menu's rules (`shotAt`) are to the other views. Null without a close play.
export function closeShot(view, play, info, park) {
  const number = Number(CLOSE_VIEW.exec(view)?.[1])
  if (!number) return null
  const angles = closeAngles(play, info, park)
  const angle = angles[number - 1] ?? angles[0]
  return angle ? { mode: 'close', index: number - 1, angle } : null
}

// An upright phone is narrow: there the runner's trailing shoe needs the widest lens.
const FOV = { min: 20, max: 90 }
export function closeFrame({ eye, path }, t, aspect) {
  const [x, y, z, wide] = path(t)
  const half = Math.tan(wide + 0.05) / Math.min(1, aspect)
  return {
    position: eye.clone(), target: new V(x, y, z),
    fov: clamp((2 * Math.atan(half) * 180) / Math.PI, FOV.min, FOV.max),
  }
}
