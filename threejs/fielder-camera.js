// Fielder close-up: a camera that stays with one fielder, to check how he moves.
import { Vector3 as V } from 'three'
import { moverMotion } from './change-steps.js'
import { nearest, walls } from './ease-down.js'
import { missedDives } from './events.js'
import { divesFor } from './fielder-dive.js'
import { clamp, ease } from './motion.js'
import { moundHeight } from './mound.js'
import { ballAt, poseAt } from './tracks.js'

// 'fielder' follows the play. 'fielder-6' stays with the shortstop.
export const FIELDER_VIEW = /^fielder(?:-([1-9]))?$/

const HOME = new V()
const FOV = 34
const DISTANCE = 5.6 // m: room for a full dive, a jump or a pitcher striding toward the lens
const AIM_HEIGHT = 1
const MIN_WIDTH = 1.25 // narrowest picture shape before the lens opens
const SIDE_ON = 0.5 // rad off a dead front view, so arms and legs separate
const TILT = 0.17

export const START_ORBIT = Object.freeze({ turn: 0, tilt: TILT, zoom: 1 })
export function orbitBy({ turn, tilt, zoom }, { across = 0, up = 0, closer = 1 }) {
  return {
    turn: (turn + across) % (2 * Math.PI),
    tilt: clamp(tilt + up, -0.1, 1.35),
    zoom: clamp(zoom * closer, 0.45, 3),
  }
}

const position = (actor) => actor.id & 127
const near = (actor, t, point) => {
  const at = poseAt(actor.track, t).position
  return Math.hypot(at.x - point.x, at.y - point.y)
}

// The men with the play, in order, each with the moment the camera leaves him.
const turns = new WeakMap()
function fieldersInPlay(play, events, leaveAt) {
  const cached = turns.get(play)
  if (cached?.events === events) return cached.list
  const list = events.map((e, i) => ({ actor: e.actor, at: e.at, until: leaveAt(events, i) }))
  // Show a dive that missed until he is up, or until the next man needs the camera.
  for (const dive of missedDives(play)) {
    const next = events.find((e) => e.at > dive.at)
    const until = Math.max(dive.at + 0.3, Math.min(dive.riseAt, (next?.at ?? Infinity) - 0.5))
    list.push({ actor: dive.actor, at: dive.at, until })
  }
  list.sort((a, b) => a.at - b.at)
  if (!list.length) {
    // Nobody fields it (a home run or a foul): the man who ends up nearest to the ball.
    const t = play.ball.at(-1)[0]
    const point = ballAt(play.ball, t)
    const [actor] = play.actors.filter((a) => a.fielding)
      .sort((a, b) => near(a, t, point) - near(b, t, point))
    if (actor) list.push({ actor, at: t, until: Infinity })
  }
  turns.set(play, { events, list })
  return list
}

function chooseFielder(view, play, t, events, leaveAt) {
  const wanted = Number(view.match(FIELDER_VIEW)?.[1])
  if (wanted) return play.actors.find((a) => a.fielding && position(a) === wanted)
  const list = fieldersInPlay(play, events, leaveAt)
  return (list.find(({ until }) => t <= until) ?? list.at(-1))?.actor
}

// Laid out in a dive, his body is well ahead of the spot the recording gives him.
const DIVE_LEAD = 0.8 // m, half a laid-out body and arm
function diveLead(play, actor, events, t) {
  const lead = new V()
  for (const dive of divesFor(play, actor, events)) {
    // He lies there until he gathers his legs under him.
    const [from, until] = dive.knees
    const out = ease(t, dive.at - 0.45, dive.at - 0.1) * (1 - ease(t, from, until))
    const toBall = dive.event.point.clone().sub(poseAt(actor.track, dive.at).position).setZ(0)
    lead.addScaledVector(toBall.clampLength(0, DIVE_LEAD), out)
  }
  return lead
}

// Stretched out for a throw he is well off his base too.
const STRETCH_M = 1.2
const STRETCH_SHARE = 0.4
function stretchLead(actor, events, t) {
  const lead = new V()
  for (const e of events) {
    if (e.actor.id !== actor.id || !e.bag || !(e.stretchDistance > STRETCH_M)) continue
    const out = ease(t, e.at - 0.6, e.at - 0.1) * (1 - ease(t, e.at + 0.2, e.at + 0.8))
    lead.addScaledVector(e.point.clone().sub(poseAt(actor.track, e.at).position).setZ(0), STRETCH_SHARE * out)
  }
  return lead
}

// Who to show and where he stands. Null when the recording does not have that fielder.
export function fielderShot(view, play, t, events, sideChange, leaveAt) {
  const actor = chooseFielder(view, play, Math.min(t, play.duration), events, leaveAt)
  if (!actor) return null
  const start = new V(...actor.track[0][1]).setZ(0)
  let at = poseAt(actor.track, Math.min(t, play.duration)).position
  if (sideChange && t > play.duration) {
    // Follow him to his dugout, then the man who takes his place.
    const since = t - play.duration
    const movers = sideChange.movers.filter((m) =>
      /^(exit|enter|shift)-fielder$/.test(m.kind) && position(m.actor) === position(actor))
    const leaving = movers.find((m) => m.kind !== 'enter-fielder')
    const coming = movers.find((m) => m.kind === 'enter-fielder')
    const mover = coming && (!leaving || since >= Math.max(leaving.arrive, coming.depart)) ? coming : leaving
    if (mover) at = moverMotion(mover, since).position
  }
  if (t <= play.duration) at = at.clone().add(diveLead(play, actor, events, t)).add(stretchLead(actor, events, t))
  return { mode: 'fielder', index: 0, actor, start, at: at.setZ(0) }
}

const side = ([ax, ay], [bx, by], [x, y]) => (bx - ax) * (y - ay) - (by - ay) * (x - ax)
const crosses = (a, b, { from, to }) =>
  side(a, b, from) * side(a, b, to) < 0 && side(from, to, a) * side(from, to, b) < 0

// Near a wall the lens would be behind the wall, which then hides him (#214). Find the smallest turn
// that keeps the lens on the field for the whole play, or else for most of it.
const LENS_ROOM = 0.5 // m between the lens and the wall
const TURN_STEP = Math.PI / 36
const clearTurns = new WeakMap()
function clearTurn(actor, heading, park) {
  const cached = clearTurns.get(actor)
  if (cached?.park === park) return cached.turn
  const reach = DISTANCE * Math.cos(TILT) + LENS_ROOM
  const [first] = actor.track[0], [last] = actor.track.at(-1)
  const sides = walls(park).filter((w) => w.height > 0)
  const spots = []
  for (let t = first; t < last + 0.1; t += 0.1) {
    const { x, y } = poseAt(actor.track, Math.min(t, last)).position
    const close = sides.filter(({ from, to }) => nearest(from, to, x, y) < reach)
    if (close.length) spots.push({ at: [x, y], close })
  }
  const hidden = (turn) => {
    const [dx, dy] = [Math.cos(heading + turn) * reach, Math.sin(heading + turn) * reach]
    return spots.filter(({ at, close }) => close.some((w) => crosses(at, [at[0] + dx, at[1] + dy], w))).length
  }
  let turn = 0
  let fewest = hidden(0)
  for (let step = 1; fewest && step <= 36; step++)
    for (const way of [step * TURN_STEP, -step * TURN_STEP]) {
      const count = hidden(way)
      if (count < fewest) [turn, fewest] = [way, count]
    }
  clearTurns.set(actor, { park, turn })
  return turn
}

// The camera keeps one compass direction while he moves and turns, so any turn
// seen on screen is his own. It starts in front of him, on the home-plate side.
export function fielderFrame({ actor, start, at }, aspect, park, orbit = START_ORBIT) {
  const front = position(actor) === 2 ? new V(0, 1, 0) : HOME.clone().sub(start).normalize()
  const usual = Math.atan2(front.y, front.x) + SIDE_ON
  const heading = usual + clearTurn(actor, usual, park) + orbit.turn
  const ground = (p) => (park?.moundRadius ? moundHeight(p.x, p.y, park) : 0)
  const target = at.clone().setZ(AIM_HEIGHT + ground(at))
  const distance = DISTANCE / orbit.zoom
  const camera = new V(
    Math.cos(heading) * Math.cos(orbit.tilt),
    Math.sin(heading) * Math.cos(orbit.tilt),
    Math.sin(orbit.tilt),
  ).multiplyScalar(distance).add(target)
  camera.z = Math.max(camera.z, ground(camera) + 0.25)
  const half = Math.tan((FOV * Math.PI) / 360) * Math.max(1, MIN_WIDTH / aspect)
  return { position: camera, target, fov: (2 * Math.atan(half) * 180) / Math.PI }
}
