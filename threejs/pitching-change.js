import { Vector3 as V } from 'three'
import { bentPath, moverMotion, stairRoute, TURN_TIME } from './change-steps.js'
import { dugoutSpecs, onDeckCircle } from './dugouts.js'
import { momentAt } from './moment.js'
import { angle, clamp, ease } from './motion.js'
import { gateOf } from './pen-gate.js'
import { review } from './review.js'
import {
  BATTER_WALK_MPS,
  SETTLE_LEAD_S,
  SIDE_CHANGE_JOG_MPS,
  doorwayPoint,
  isSideChange,
  sideChangePlan,
  throwingSideOf,
  travelTime,
} from './side-change.js'
import { setupStart } from './swing.js'
import { coachBox, coachFacing, firstCoach, firstCoachBox, thirdCoach } from './third-coach.js'
import { umpireBreakPlan } from './umpire-break.js'

// A new pitcher in the middle of an inning (#224). The recording has the old one
// in one pitch and the new one in the next. In between the old pitcher walks to
// his dugout and the new one runs in from the bullpen, and everyone else goes to
// his place for the next pitch. It is the viewer's own, like the change of sides,
// and gives the same kind of plan. No source gave these speeds: they are estimates.
export const PITCHER_WALK_MPS = 1.9
export const RELIEVER_JOG_MPS = 5.4
const WALK_MPS = 1.6
// Two men who pass keep this far apart, in metres.
export const PASS_M = 1.1
const GATE_S = 0.8
// The new pitcher comes through the gate this long after the old one has turned to go.
const CALL_S = 6.2
const DT = 0.2

const HOME = new V()
const MOUND = new V(0, 18.44, 0)
const BENDS = [0, 3, -3, 6, -6, 10, -10, 15, -15]
const SHORT_BENDS = [0, 1.5, -1.5, 2.5, -2.5]
const WAITS = [0, 1, 2, 3.5, 5, 7]
// Sideways in the dugout door.
const DOORS = [0, 1.6, -1.6, 3, -3]

const team = (actor) => (actor.id >> 8) & 1
const position = (actor) => actor.id & 127
const pitcherOf = (play) => play?.actors?.find((a) => a.fielding && position(a) === 1)
const same = (a, b) => team(a) === team(b) && a.playerId === b.playerId

export function isPitchingChange(prev, next) {
  if (!prev || !next || prev.pitch?.lineScore || isSideChange(prev, next)) return false
  const [before, after] = [pitcherOf(prev), pitcherOf(next)]
  return before?.playerId != null && after?.playerId != null &&
    team(before) === team(after) && before.playerId !== after.playerId
}

// What the players do between these two plays, if there is more to show than the usual pause.
export const breakPlan = (prev, next, park) =>
  sideChangePlan(prev, next, park) ?? pitchingChangePlan(prev, next, park)

const onField = (m, t) => !(m.hideBeforeDepart && t < m.depart) && !(!m.stayAfterArrive && t >= m.arrive)

// How much too near he comes to any of the others, in metres, from the start until all have
// arrived. Two who stand close before or after, as at a base, may be that close on the way too.
// Men who walk off keep their distance down to the dugout.
function crowding(mover, others) {
  let worst = 0
  const until = Math.max(mover.arrive, ...others.map((o) => o.arrive)) + DT
  const way = []
  for (let t = 0; t < until; t += DT) way.push(onField(mover, t) ? moverMotion(mover, t).position : null)
  for (const other of others) {
    const gaps = way.flatMap((p, i) => p && onField(other, i * DT) ? [p.distanceTo(moverMotion(other, i * DT).position)] : [])
    if (gaps.length) worst = Math.max(worst, Math.min(PASS_M, gaps[0],
      mover.stayAfterArrive && other.stayAfterArrive ? gaps.at(-1) : PASS_M) - Math.min(...gaps))
  }
  return worst
}

// `prev` is the play as the viewer shows it (stagedPlay).
export function pitchingChangePlan(prev, next, park) {
  if (!isPitchingChange(prev, next)) return null
  const base = park?.base ?? 27.432
  const specs = dugoutSpecs(park)
  const [before, after] = [review(prev), review(next)]
  const places = (play, t, info) => {
    const { poseOf } = momentAt(play, t, info, park)
    return (actor) => {
      const { pelvis, mirror } = poseOf(actor)
      return new V(pelvis.x * mirror, pelvis.y, 0)
    }
  }
  const endOf = places(prev, prev.duration, before)
  const startOf = places(next, next.deliveryStart ?? setupStart, after)
  const movers = []

  // Take the first of these ways that keeps clear of the others, or the clearest.
  function send(ways) {
    let best = null
    for (const make of ways) {
      const mover = make()
      const near = crowding(mover, movers)
      if (!best || near < best.near - 0.01) best = { mover, near }
      if (near < 0.02) break
    }
    movers.push(best.mover)
    return best.mover
  }
  function man(kind, actor, from, to, speed, depart, { bend = 0, dugout, ...rest } = {}) {
    const path = bend ? bentPath(from, to, bend) : undefined
    const entering = kind.startsWith('enter')
    const route = dugout ? stairRoute(from, to, dugout, speed, entering) : undefined
    const side = actor.fielding
      ? throwingSideOf(actor, before.events, next.actors.find((a) => same(a, actor))) : null
    return {
      key: `${kind}-${actor.id}-${actor.playerId ?? 'x'}`,
      kind,
      actor: side == null || actor.throwingSide != null ? actor : { ...actor, throwingSide: side },
      team: team(actor),
      from, to, depart, speed, route, path,
      arrive: depart + (route?.duration ?? travelTime(path?.length ?? from.distanceTo(to), speed)),
      hideBeforeDepart: entering,
      stayAfterArrive: !kind.startsWith('exit'),
      gloveArm: side == null ? null : side < 0 ? 1 : 0,
      ...rest,
    }
  }
  const facingFor = (actor, to) => angle((actor.fielding ? HOME : MOUND).clone().sub(to))

  // The base coaches wait in their boxes.
  for (const [actor, box] of [[thirdCoach(prev), coachBox(base)], [firstCoach(prev), firstCoachBox(base)]]) {
    const at = box.clone().setZ(0)
    movers.push({ ...man('stay-coach', actor, at, at, WALK_MPS, 0, { finalFacing: coachFacing(at) }), gloveArm: null })
  }

  // Everyone who stays in the game goes to his place for the next pitch: those with the shortest way first.
  const stays = next.actors.flatMap((actor) => {
    const was = prev.actors.find((a) => same(a, actor))
    if (!was) return []
    const [from, to] = [endOf(was), startOf(actor)]
    return [{ actor, from, to, distance: from.distanceTo(to) }]
  }).sort((a, b) => a.distance - b.distance)
  for (const { actor, from, to, distance } of stays) {
    const hitter = actor.id === next.batter
    const kind = actor.fielding ? 'shift-fielder' : hitter ? 'shift-batter' : 'shift-runner'
    const speed = clamp(distance / 9, WALK_MPS, 6)
    send(WAITS.flatMap((wait) => (distance < 1 ? [0] : distance < 6 ? SHORT_BENDS : BENDS).map((bend) => () =>
      man(kind, actor, from, to, speed, 0.3 + (position(actor) % 4) * 0.12 + wait, {
        bend, finalFacing: facingFor(actor, to), carryBat: hitter,
      }))))
  }

  // A new hitter waits on deck. When he goes to the plate is known only at the end.
  const hitter = next.actors.find((a) => !a.fielding && a.id === next.batter)
  const onDeck = hitter && !prev.actors.some((a) => same(a, hitter))
  const circle = onDeck && onDeckCircle(team(hitter), park)
  if (onDeck) movers.push(man('stay-batter', hitter, circle, circle, BATTER_WALK_MPS, 0))

  // The men who leave the field. The old pitcher does not hurry.
  const old = pitcherOf(prev)
  for (const actor of prev.actors) {
    if (next.actors.some((a) => same(a, actor))) continue
    const dugout = specs[team(actor)]
    const from = endOf(actor)
    const away = from.distanceTo(dugout.door)
    const speed = actor === old ? clamp(away / 17, PITCHER_WALK_MPS, 3)
      : clamp(away / 8, 2.6, SIDE_CHANGE_JOG_MPS)
    send(WAITS.flatMap((wait) => DOORS.map((spread) => () =>
      man(actor.fielding ? 'exit-fielder' : 'exit-runner', actor, from, doorwayPoint(dugout, from, spread), speed,
        (actor === old ? 0.8 : 0.1) + wait, { dugout, finalFacing: dugout.faceHeading }))))
  }

  // The men who come in: the new pitcher through the bullpen gate if the park
  // has one, and a pinch runner or a new fielder from the dugout.
  const relief = pitcherOf(next)
  let gate = null
  for (const actor of next.actors) {
    if (actor.id === next.batter || prev.actors.some((a) => same(a, actor))) continue
    const to = startOf(actor)
    const dugout = specs[team(actor)]
    const kind = actor.fielding ? 'enter-fielder' : 'enter-runner'
    const finalFacing = facingFor(actor, to)
    const door = actor === relief ? gateOf(park, team(actor)) : null
    const mover = door
      ? send(WAITS.flatMap((wait) => BENDS.map((bend) => () =>
        man(kind, actor, door.inside, to, RELIEVER_JOG_MPS, CALL_S + wait, { bend, finalFacing }))))
      : send(WAITS.flatMap((wait) => DOORS.map((spread) => () =>
        man(kind, actor, doorwayPoint(dugout, to, spread), to, SIDE_CHANGE_JOG_MPS, 1 + wait, { dugout, finalFacing }))))
    if (door) gate = { side: door.side, at: mover.depart }
  }

  // The new hitter is at the plate when the new pitcher is ready.
  if (onDeck) {
    movers.splice(movers.findIndex((m) => m.kind === 'stay-batter'), 1)
    const to = startOf(hitter)
    const walk = travelTime(circle.distanceTo(to), BATTER_WALK_MPS)
    const latest = Math.max(...movers.map((m) => m.arrive))
    send(WAITS.map((wait) => () =>
      man('enter-batter', hitter, circle, to, BATTER_WALK_MPS, Math.max(1, latest - walk - 1) + wait, {
        finalFacing: facingFor(hitter, to), carryBat: true, hideBeforeDepart: false,
      })))
  }

  const duration = Math.max(...movers.map((m) => m.arrive + (m.stayAfterArrive ? TURN_TIME + SETTLE_LEAD_S : 0.15)))
  return {
    duration,
    umpires: umpireBreakPlan(prev, next, before.events, movers, duration, base),
    specs,
    base,
    movers,
    gate,
    pitchers: { old: movers.find((m) => same(m.actor, old)), relief: movers.find((m) => same(m.actor, relief)) },
  }
}

// How far the bullpen gate is open, 0 to 1. It is open before he comes through.
export function gateOpen({ gate }, t) {
  return gate ? ease(t, gate.at - GATE_S, gate.at) * (1 - ease(t, gate.at + 2, gate.at + 2 + GATE_S)) : 0
}
