import { Vector3 as V } from 'three'
import { getsSet, goesAt, setsOff } from './at-ease.js'
import { bentPath, moverMotion, stairRoute, TURN_TIME } from './change-steps.js'
import { dugoutSpecs, onDeckCircle } from './dugouts.js'
import { SETTLE_S, WALK_UP_MPS, boxClear, deckPlace, deckPose, onDeck, sendBack, sendToCircle, sendToPlate, strikeoutMover } from './hitter-walk.js'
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
import { playStart } from './swing.js'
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
const HURRIES_MPS = 7
const GATE_S = 0.8
// The new pitcher comes through the gate this long after the old one has turned to go.
const CALL_S = 6.2
// The next hitter leaves the circle this long after the play.
const NEXT_HITTER_S = 0.4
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

const hitterOf = (play) => play?.actors?.find((a) => !a.fielding && a.id === play.batter)

// Another man of the same club hits next, and he was not on the field (#235).
export function isNextHitter(prev, next) {
  if (!prev || !next || prev.pitch?.lineScore || isSideChange(prev, next) || isPitchingChange(prev, next)) return false
  const [before, after] = [hitterOf(prev), hitterOf(next)]
  return before?.playerId != null && after?.playerId != null && team(before) === team(after) &&
    prev.actors.every((a) => a.playerId !== after.playerId)
}

// What the players do between these two plays, if there is more to show than the usual pause.
// `deck` and `following` are the men on deck in the first and the second (hitter-walk.js).
// With `hitters` a new hitter walks to the plate too, not before `since`.
export const breakPlan = (prev, next, park, { hitters = false, ...men } = {}) =>
  intoTheNext(fromThePlay(sideChangePlan(prev, next, park, men), prev, park, men.now), next, park) ??
  (isPitchingChange(prev, next) || hitters && isNextHitter(prev, next) ? intoTheNext(changePlan(prev, next, park, men), next, park) : null)

// The break after play `index` as the viewer shows it: `play` is its staged copy.
export const breakAfter = (plays, index, play, park, options) => breakPlan(play, plays[index + 1], park, {
  deck: onDeck(plays, index, play, park),
  following: onDeck(plays, index + 1, plays[index + 1], park),
  ...options,
})

const onField = (m, t) => !(m.hideBeforeDepart && t < m.depart) && !(!m.stayAfterArrive && t >= m.arrive)

// How much too near he comes to any of the others, in metres, from the start until all have
// arrived. Two who stand close before or after, as at a base, may be that close on the way too.
// Men who walk off keep their distance down to the dugout.
function crowding(mover, others) {
  let worst = 0
  const until = Math.max(mover.arrive, ...others.map((o) => o.arrive)) + DT
  const way = []
  const start = Math.min(0, mover.depart, ...others.map((o) => o.depart))
  for (let t = start; t < until; t += DT) way.push(onField(mover, t) ? moverMotion(mover, t).position : null)
  for (const other of others) {
    const gaps = way.flatMap((p, i) => p && onField(other, start + i * DT) ? [p.distanceTo(moverMotion(other, start + i * DT).position)] : [])
    if (gaps.length) worst = Math.max(worst, Math.min(PASS_M, gaps[0],
      mover.stayAfterArrive && other.stayAfterArrive ? gaps.at(-1) : PASS_M) - Math.min(...gaps))
  }
  return worst
}

// The bodies of the men in this play, on the clock of the break after it.
function bodiesAfter(play, park, info = review(play)) {
  let last
  return (actor) => (t) => {
    if (last?.t !== t) last = { t, poseOf: momentAt(play, play.duration + t, info, park).poseOf }
    return last.poseOf(actor)
  }
}
const placeOf = ({ pelvis, mirror }) => new V(pelvis.x * mirror, pelvis.y, 0)
const hipsOf = ({ hips, mirror }) => (mirror === 1 ? hips : Math.PI - hips)

// With the side out the fielders turn from where the play left them and jog off.
function fromThePlay(plan, prev, park, now = -Infinity) {
  if (!plan) return plan
  const info = review(prev)
  const bodyOf = bodiesAfter(prev, park, info)
  return { ...plan, movers: plan.movers.map((m) => {
    const was = m.kind === 'exit-fielder' && prev.actors.find((a) => a.id === m.actor.id)
    if (!was) return m
    const { course } = moverMotion(m, m.depart)
    const depart = goesAt(prev, was, info.events, course, hipsOf(bodyOf(was)(0)), now)
    // The recording has him on the base when he reaches from it.
    const from = placeOf(bodyOf(was)(depart - 0.4))
    const at = (speed) => {
      const route = stairRoute(from, m.to, plan.specs[m.team], speed, false)
      return { from, route, speed, depart, arrive: depart + (route?.duration ?? travelTime(from.distanceTo(m.to), speed)) }
    }
    let way = at(m.speed)
    // One who hits soon goes in faster, to fetch his bat.
    const again = plan.movers.some((o) => o !== m && o.actor.playerId != null && same(o.actor, m.actor))
    while (again && way.arrive > m.arrive && way.speed < HURRIES_MPS) way = at(way.speed + 0.3)
    return setsOff({ ...m, ...way }, bodyOf(was), plan.specs)
  }) }
}

// The fielders are in their places, and ready, as the next play begins.
function intoTheNext(plan, next, park) {
  if (!plan) return plan
  const { poseOf } = momentAt(next, playStart(next), review(next), park)
  for (const m of plan.movers) {
    const actor = m.actor.fielding && m.stayAfterArrive && next.actors.find((a) => a.id === m.actor.id)
    if (actor) m.pose = getsSet(m, poseOf(actor), plan.duration, plan.specs)
  }
  return plan
}

// `prev` is the play as the viewer shows it (stagedPlay).
export const pitchingChangePlan = (prev, next, park, men) =>
  isPitchingChange(prev, next) ? intoTheNext(changePlan(prev, next, park, men), next, park) : null

function changePlan(prev, next, park, { deck = null, following = null, since: waited = 0, now = -Infinity } = {}) {
  const relieved = isPitchingChange(prev, next)
  const since = relieved ? 0 : waited
  const base = park?.base ?? 27.432
  const specs = dugoutSpecs(park)
  const [before, after] = [review(prev), review(next)]
  const places = (play, t, info) => {
    const { poseOf } = momentAt(play, t, info, park)
    return (actor) => placeOf(poseOf(actor))
  }
  const endOf = places(prev, prev.duration, before)
  const startOf = places(next, playStart(next), after)
  const bodyOf = bodiesAfter(prev, park, before)
  const movers = []

  // Take the first of these ways that keeps clear of the others, or the clearest.
  // `from` is his body in the play, if he goes on from there.
  function send(ways, from) {
    let best = null
    for (const make of ways) {
      const mover = make()
      const near = crowding(mover, movers)
      if (!best || near < best.near - 0.01) best = { mover, near }
      if (near < 0.02) break
    }
    if (from) best.mover = setsOff(best.mover, from, specs)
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
    return [{ actor, was, from, to, distance: from.distanceTo(to) }]
  }).sort((a, b) => a.distance - b.distance)
  for (const { actor, was, from, to, distance } of stays) {
    const hitter = actor.id === next.batter
    const kind = actor.fielding ? 'shift-fielder' : hitter ? 'shift-batter' : 'shift-runner'
    const speed = clamp(distance / (relieved ? 9 : 6), WALK_MPS, 6)
    const start = since + 0.3 + (position(actor) % 4) * 0.12
    // A fielder goes on from his body in the play, and does not wait for the runners to stop.
    const depart = actor.fielding
      ? Math.max(waited ? start : -Infinity, goesAt(prev, was, before.events, angle(to.clone().sub(from)), hipsOf(bodyOf(was)(0)), Math.max(now, waited || -Infinity)))
      : start
    send(WAITS.flatMap((wait) => (distance < 1 ? [0] : distance < 6 ? SHORT_BENDS : BENDS).map((bend) => () =>
      man(kind, actor, from, to, speed, depart + wait, {
        bend, finalFacing: facingFor(actor, to), carryBat: hitter,
      }))), actor.fielding ? bodyOf(was) : null)
  }

  // A new hitter waits on deck. When he goes to the plate is known only at the end.
  const hitter = next.actors.find((a) => !a.fielding && a.id === next.batter)
  const fresh = hitter && !prev.actors.some((a) => same(a, hitter))
  const ready = deck && same(deck.actor, hitter) ? deck : null
  const circle = fresh && (ready ? deckPlace(ready) : onDeckCircle(team(hitter), park))
  if (fresh) movers.push(man('stay-batter', hitter, circle, circle, BATTER_WALK_MPS, 0))
  // The man on deck waits on while the same hitter is up. If another man hits for him, he goes back.
  const waits = deck && !ready && (following ? same(following.actor, deck.actor) : !fresh)
  if (waits) {
    const at = deckPlace(deck)
    movers.push({ ...man('stay-deck', deck.actor, at, at, WALK_UP_MPS, 0), pose: (t) => deckPose(deck, t + prev.duration) })
  } else if (deck && !ready && !next.actors.some((a) => same(a, deck.actor)))
    movers.push(sendBack({ deck, movers, depart: since + 0.4, ahead: prev.duration, park }))

  // The men who leave the field. The old pitcher does not hurry.
  const old = relieved ? pitcherOf(prev) : null
  // A man who struck out is on his way with his bat already.
  const out = strikeoutMover(prev, park)
  if (out) movers.push(out)
  for (const actor of prev.actors) {
    if (actor === out?.actor || next.actors.some((a) => same(a, actor))) continue
    const dugout = specs[team(actor)]
    const from = endOf(actor)
    const away = from.distanceTo(dugout.door)
    const speed = actor === old ? clamp(away / 17, PITCHER_WALK_MPS, 3)
      : clamp(away / 8, 2.6, SIDE_CHANGE_JOG_MPS)
    send(WAITS.flatMap((wait) => DOORS.map((spread) => () =>
      man(actor.fielding ? 'exit-fielder' : 'exit-runner', actor, from, doorwayPoint(dugout, from, spread), speed,
        since + (actor === old ? 0.8 : actor.fielding ? 1 : 0.1) + wait, { dugout, finalFacing: dugout.faceHeading }))),
    actor.fielding ? bodyOf(actor) : null)
  }

  // The men who come in: the new pitcher through the bullpen gate if the park
  // has one, and a pinch runner or a new fielder from the dugout.
  const relief = relieved ? pitcherOf(next) : null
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
        man(kind, actor, door.inside, to, RELIEVER_JOG_MPS, since + CALL_S + wait, { bend, finalFacing }))))
      : send(WAITS.flatMap((wait) => DOORS.map((spread) => () =>
        man(kind, actor, doorwayPoint(dugout, to, spread), to, SIDE_CHANGE_JOG_MPS, since + 1 + wait, { dugout, finalFacing }))))
    if (door) gate = { side: door.side, at: mover.depart }
  }

  // The new hitter is at the plate when the new pitcher is ready. With the same
  // pitcher he goes as soon as the last hitter is out of his way.
  let walkUp = null
  if (fresh) {
    movers.splice(movers.findIndex((m) => m.kind === 'stay-batter'), 1)
    const walk = travelTime(circle.distanceTo(startOf(hitter)), WALK_UP_MPS)
    const latest = Math.max(...movers.filter((m) => m !== out).map((m) => m.arrive))
    const depart = relieved ? Math.max(since + 1, latest - walk - 1) : since || Math.min(NEXT_HITTER_S, Math.max(boxClear(prev, park), playStart(prev)))
    walkUp = sendToPlate({ actor: hitter, next, deck: ready, movers, depart, ahead: prev.duration, park })
    walkUp.settle = SETTLE_S
    movers.push(walkUp)
    if (following && !waits && !prev.actors.some((a) => same(a, following.actor)))
      movers.push(sendToCircle({ deck: following, movers, depart: Math.max(0, depart + 1.2), park }))
  }

  // The next pitch does not wait for the man on deck, or for one who is almost in his dugout.
  const wanted = movers.filter((m) => m !== out && m.kind !== 'enter-deck' && (relieved || m.kind !== 'exit-runner'))
  const duration = Math.max(...wanted.map((m) => m.arrive + (m.settle ?? (m.stayAfterArrive ? TURN_TIME + SETTLE_LEAD_S : 0.15))))
  return {
    duration,
    umpires: umpireBreakPlan(prev, next, before.events, movers, duration, base),
    specs,
    base,
    movers,
    gate,
    pitchers: relieved && { old: movers.find((m) => same(m.actor, old)), relief: movers.find((m) => same(m.actor, relief)) },
    walkUp,
    struck: out,
  }
}

// How far the bullpen gate is open, 0 to 1. It is open before he comes through.
export function gateOpen({ gate }, t) {
  return gate ? ease(t, gate.at - GATE_S, gate.at) * (1 - ease(t, gate.at + 2, gate.at + 2 + GATE_S)) : 0
}
