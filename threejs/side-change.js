import { Quaternion, Vector3 as V } from 'three'
import { angle, clamp, ease, forward, joint, lerp, point } from './motion.js'
import { changeSteps, moverMotion, stairRoute, TURN_TIME } from './change-steps.js'
import { passThigh, strideArm } from './gait.js'
import { restMotion } from './locomotion.js'
import { profile } from './profiles.js'
import { poseAt } from './tracks.js'
import { coachBox, coachFacing, firstCoach, firstCoachBox, thirdCoach } from './third-coach.js'
import { umpireBreakPlan } from './umpire-break.js'
import { review } from './review.js'
import { strideBody } from './stride.js'
import { LOOSE_SHOULDER, playerPose } from './defense.js'
import { HOME_S, pitchesFrom } from './delivery.js'
import { dugoutFloorZ, dugoutSpecs } from './dugouts.js'
import { gateOffset, LANDING } from './dugout-layout.js'
import { SETTLE_S, clearWay, sendBack, sendToCircle, sendToPlate, strikeoutMover, walkersOf } from './hitter-walk.js'

export { moverMotion }

// Deterministic half-inning side-change walk planner and poses (player-visuals.md §§10, 12, #263).
// Walks outgoing fielders, runners, and base coaches into their dugouts while bringing
// incoming fielders, coaches, and the leadoff hitter onto the field without ever duplicating
// the leadoff hitter or catcher (or any other player switching between field and bat).
export const SIDE_CHANGE_JOG_MPS = 4.8
export const OUTFIELD_JOG_MPS = 6.2
export const COACH_WALK_MPS = 2.6
export const BATTER_WALK_MPS = 1.7
// Out of the dugout, a little faster than from the circle.
const COME_OUT_MPS = 2.1
export const TURN_PAUSE_S = 0.25
const STAIR_GAP_S = 1.1 // At 0.92 m/s this leaves about a metre between fielders.
export const SETTLE_LEAD_S = 0.4

const HOME = new V(0, 0, 0)

function fieldingTeamOf(play) {
  const f = play?.actors?.find((a) => a.fielding)
  return f ? (f.id >> 8) & 1 : null
}

function battingTeamOf(play) {
  if (play?.batter != null) return (play.batter >> 8) & 1
  if (play?.pitch?.before?.top != null) return play.pitch.before.top ? 0 : 1
  const ft = fieldingTeamOf(play)
  return ft == null ? 0 : 1 - ft
}

export function isSideChange(prevPlay, nextPlay) {
  if (!prevPlay || !nextPlay) return false
  if (prevPlay.pitch?.lineScore?.final) return false
  if (prevPlay.pitch?.before?.top != null && nextPlay.pitch?.before?.top != null) {
    return prevPlay.pitch.before.top !== nextPlay.pitch.before.top
  }
  const prevF = fieldingTeamOf(prevPlay)
  const nextF = fieldingTeamOf(nextPlay)
  return prevF != null && nextF != null && prevF !== nextF
}

export function doorwayPoint(dugout, field, offsetAlong) {
  // Head for the nearer flight. Around the middle the assigned lane
  // splits teammates between the two gates instead of piling up at one.
  const { mid, out, awayAlong, length } = dugout
  const lateral = field.clone().sub(mid).dot(awayAlong)
  const side = Math.sign(Math.abs(lateral) > 8 ? lateral : offsetAlong) || -1
  return mid.clone().addScaledVector(out, LANDING)
    .addScaledVector(awayAlong, side * gateOffset(length) + clamp(offsetAlong * .22, -.45, .45))
}

export function travelTime(dist, speed) {
  if (dist < 0.05) return 0
  return dist / Math.max(0.5, speed)
}

// Match an outgoing actor to an incoming actor on the same club.
// Uses playerId when present (league replays); falls back to slot matching only in exhibitions.
function matchesIncoming(outgoing, incoming) {
  if (((outgoing.id >> 8) & 1) !== ((incoming.id >> 8) & 1)) return false
  if (outgoing.playerId != null || incoming.playerId != null) {
    return outgoing.playerId != null && outgoing.playerId === incoming.playerId
  }
  return (outgoing.id & 127) === (incoming.id & 127)
}

export function throwingSideOf(actor, events, counterpart) {
  if (actor.throwingSide != null) return actor.throwingSide
  if (counterpart?.throwingSide != null) return counterpart.throwingSide
  return events?.find((e) => e.actor?.id === actor.id && e.throwingSide != null)?.throwingSide ?? 1
}

// Compute the complete deterministic changeover schedule between two half-innings.
// `deck` is the man on deck when the half ends, `following` the one on deck in the next (hitter-walk.js).
export function sideChangePlan(prevPlay, nextPlay, park, { deck = null, following = null } = {}) {
  if (!isSideChange(prevPlay, nextPlay)) return null
  const specs = dugoutSpecs(park)
  const base = park?.base ?? 27.432
  const prevBatting = battingTeamOf(prevPlay)
  const prevFielding = 1 - prevBatting
  const nextBatting = battingTeamOf(nextPlay)
  const nextFielding = 1 - nextBatting
  const prevDur = prevPlay.duration ?? 0
  const prevEvents = prevPlay.ball?.length && prevPlay.bat?.length ? review(prevPlay).events : []
  const nextEvents = nextPlay.ball?.length && nextPlay.bat?.length ? review(nextPlay).events : []

  const movers = []
  const exitsByTeam = [[], []]

  // 1. Outgoing fielders (prevFielding = nextBatting) jog off to their dugout.
  for (const actor of prevPlay.actors ?? []) {
    if (!actor.fielding) continue
    const team = (actor.id >> 8) & 1
    const dugout = specs[team]
    if (!dugout) continue
    const pos = actor.id & 127
    // A strikeout can end the half before the pitcher is back on the rubber.
    const from = (pos === 1 && prevEvents.length && prevDur < HOME_S
      ? playerPose(prevPlay, actor, prevDur, prevEvents[0].at, prevEvents, base).pelvis
      : poseAt(actor.track, prevDur).position).clone().setZ(0)
    // Catcher heads toward the plate-near entrance; outfielders toward the far side of the door.
    const spread = pos === 2 ? -2.2 : ((pos - 5) * 0.45)
    const to = doorwayPoint(dugout, from, spread)
    const dist = Math.hypot(to.x - from.x, to.y - from.y)
    const speed = dist > 45 ? OUTFIELD_JOG_MPS : SIDE_CHANGE_JOG_MPS
    const depart = 0.05 + (pos % 3) * 0.06
    const route = stairRoute(from, to, dugout, speed, false)
    const arrive = depart + (route?.duration ?? travelTime(dist, speed))
    const counterpart = (nextPlay.actors ?? []).find((a) => matchesIncoming(actor, a))
    const side = throwingSideOf(actor, prevEvents, counterpart)
    const entry = {
      key: `exit-f-${actor.id}-${actor.playerId ?? 'x'}`,
      kind: 'exit-fielder',
      actor: actor.throwingSide != null ? actor : { ...actor, throwingSide: side },
      team,
      from,
      to,
      depart,
      arrive,
      route,
      speed,
      hideBeforeDepart: false,
      stayAfterArrive: false,
      finalFacing: dugout.faceHeading,
      gloveArm: side < 0 ? 1 : 0,
    }
    movers.push(entry)
    exitsByTeam[team].push(entry)
  }

  // 2. Outgoing batter and stranded runners (prevBatting = nextFielding) head to their dugout.
  // One who struck out is on his way with his bat already.
  const struck = strikeoutMover(prevPlay, park)
  for (const actor of prevPlay.actors ?? []) {
    if (actor.fielding) continue
    const team = (actor.id >> 8) & 1
    const dugout = specs[team]
    if (!dugout) continue
    if (actor === struck?.actor) {
      movers.push(struck)
      exitsByTeam[team].push(struck)
      continue
    }
    const from = poseAt(actor.track, prevDur).position.clone().setZ(0)
    const isBatter = actor.id === prevPlay.batter
    const to = doorwayPoint(dugout, from, isBatter ? -1.8 : 0.6)
    const dist = Math.hypot(to.x - from.x, to.y - from.y)
    const speed = isBatter ? Math.max(2.6, Math.min(SIDE_CHANGE_JOG_MPS, dist / 4.2)) : Math.max(3.2, SIDE_CHANGE_JOG_MPS)
    const depart = isBatter ? 0.08 : 0.14
    const route = stairRoute(from, to, dugout, speed, false)
    const arrive = depart + (route?.duration ?? travelTime(dist, speed))
    const entry = {
      key: `exit-r-${actor.id}-${actor.playerId ?? 'x'}`,
      kind: 'exit-runner',
      actor,
      team,
      from,
      to,
      depart,
      arrive,
      route,
      speed,
      hideBeforeDepart: false,
      stayAfterArrive: false,
      finalFacing: dugout.faceHeading,
      gloveArm: null,
    }
    movers.push(entry)
    exitsByTeam[team].push(entry)
  }

  // 3. Outgoing base coaches (prevBatting) walk from their coach boxes back to their dugout.
  const prevDugout = specs[prevBatting]
  if (prevDugout) {
    for (const [coachActor, box] of [
      [thirdCoach(prevPlay), coachBox(base)],
      [firstCoach(prevPlay), firstCoachBox(base)],
    ]) {
      const from = box.clone().setZ(0)
      const to = doorwayPoint(prevDugout, from, coachActor.coachBase === 3 ? -1.2 : 1.2)
      const dist = Math.hypot(to.x - from.x, to.y - from.y)
      const speed = Math.max(COACH_WALK_MPS, dist / 8.0)
      const depart = 0.05
      const route = stairRoute(from, to, prevDugout, speed, false)
      const arrive = depart + (route?.duration ?? travelTime(dist, speed))
      movers.push({
        key: `exit-c-${coachActor.id}`,
        kind: 'exit-coach',
        actor: coachActor,
        team: prevBatting,
        from,
        to,
        depart,
        arrive,
        route,
        speed,
        hideBeforeDepart: false,
        stayAfterArrive: false,
        finalFacing: prevDugout.faceHeading,
        gloveArm: null,
      })
    }
  }

  // 4. Incoming fielders (nextFielding = prevBatting) jog from their dugout to nextPlay spots.
  // Never duplicate the incoming catcher (or any other fielder) who was just batting or on base.
  const nextFieldDugout = specs[nextFielding]
  const prevBatExits = exitsByTeam[nextFielding]
  const latestPrevBatExit = prevBatExits.reduce((max, e) => Math.max(max, e.arrive), 0)

  // The man on deck takes his bat back past the men who come out. If he fields, he is the last of them.
  const incoming = (nextPlay.actors ?? []).filter((a) => a.fielding && nextFieldDugout)
  // Let players with the longest run leave first so traffic on the
  // steps need not hold up the next half inning.
  const distance = actor => nextFieldDugout.mid.distanceToSquared(new V(...actor.track[0][1]))
  incoming.sort((a, b) => distance(b) - distance(a))
  const flights = [[], []]
  const waited = deck && incoming.find((a) => matchesIncoming(deck.actor, a))
  for (const actor of [...incoming.filter((a) => a !== waited), ...(deck ? [waited] : [])]) {
    if (actor === waited) {
      const back = sendBack({ deck, movers, depart: 0.5, ahead: prevDur, park })
      movers.push(back)
      prevBatExits.push(back)
      if (!actor) continue
    }
    const pos = actor.id & 127
    const isCatcher = pos === 2
    const spread = isCatcher ? -2.0 : ((pos - 5) * 0.45)
    const to = (pos === 1 ? pitchesFrom(actor) : new V(...actor.track[0][1])).setZ(0)
    // Reserve the plate-side stairs for the returning bats. A catcher
    // leaving there walks straight against them even with staggered starts.
    const from = isCatcher && (struck || deck)
      ? doorwayPoint(nextFieldDugout, nextFieldDugout.mid, 2)
      : doorwayPoint(nextFieldDugout, to, spread)
    const dist = Math.hypot(to.x - from.x, to.y - from.y)
    const speed = dist > 45 ? OUTFIELD_JOG_MPS : SIDE_CHANGE_JOG_MPS

    // Wait until any matching outgoing batter/runner reaches the dugout first.
    const matched = prevBatExits.find((e) => matchesIncoming(e.actor, actor))
    let waitUntil = 0.35 + (pos % 4) * 0.1
    if (matched) {
      waitUntil = Math.max(waitUntil, matched.arrive + TURN_PAUSE_S)
    } else if (isCatcher && actor.playerId == null && latestPrevBatExit > 0) {
      // Without playerId (exhibitions), wait for the outgoing batter/runners to clear
      // the home-plate path and dugout so the catcher can never overlap or duplicate.
      waitUntil = Math.max(waitUntil, latestPrevBatExit + TURN_PAUSE_S)
    }
    const route = stairRoute(from, to, nextFieldDugout, speed, true)
    const length = route?.duration ?? travelTime(dist, speed)
    // Keep earlier slots free when a runner must change gear.
    const flight = flights[from.clone().sub(nextFieldDugout.mid).dot(nextFieldDugout.awayAlong) > 0 ? 1 : 0]
    function departure(wait) {
      let depart = waitUntil + wait
      for (const start of flight) {
        if (Math.abs(depart - start) < STAIR_GAP_S) depart = start + STAIR_GAP_S
      }
      return { from, to, route, depart, arrive: depart + length }
    }
    // Check the bat carrier against the actual slot, including any delay.
    const { depart, arrive } = struck
      ? clearWay([0, 1, 2, 3, 4, 5].map(wait => () => departure(wait)), walkersOf([struck])).mover
      : departure(0)
    flight.push(depart)
    flight.sort((a, b) => a - b)
    const finalFacing = angle(HOME.clone().sub(to))
    const side = throwingSideOf(actor, nextEvents, matched?.actor)
    movers.push({
      key: `enter-f-${actor.id}-${actor.playerId ?? 'x'}`,
      kind: 'enter-fielder',
      actor: actor.throwingSide != null ? actor : { ...actor, throwingSide: side },
      team: nextFielding,
      from,
      to,
      depart,
      arrive,
      route,
      speed,
      hideBeforeDepart: true,
      stayAfterArrive: true,
      finalFacing,
      gloveArm: side < 0 ? 1 : 0,
    })
  }

  // 5. Incoming base coaches (nextBatting) walk from their dugout out to the 1B and 3B boxes.
  const nextBatDugout = specs[nextBatting]
  if (nextBatDugout) {
    for (const [coachActor, box] of [
      [thirdCoach(nextPlay), coachBox(base)],
      [firstCoach(nextPlay), firstCoachBox(base)],
    ]) {
      const to = box.clone().setZ(0)
      const from = doorwayPoint(nextBatDugout, to, coachActor.coachBase === 3 ? -0.8 : 1.0)
      const dist = Math.hypot(to.x - from.x, to.y - from.y)
      const speed = Math.max(COACH_WALK_MPS, dist / 8.0)
      const depart = 0.65
      const route = stairRoute(from, to, nextBatDugout, speed, true)
      const arrive = depart + (route?.duration ?? travelTime(dist, speed))
      const finalFacing = coachFacing(to)
      movers.push({
        key: `enter-c-${coachActor.id}`,
        kind: 'enter-coach',
        actor: coachActor,
        team: nextBatting,
        from,
        to,
        depart,
        arrive,
        route,
        speed,
        hideBeforeDepart: true,
        stayAfterArrive: true,
        finalFacing,
        gloveArm: null,
      })
    }
  }

  // 6. Incoming leadoff hitter (nextPlay.batter): comes out of the dugout with his bat (#692) and
  // walks by the on-deck circle to the plate, 0.25 s AFTER both he (if he was fielding) AND the
  // outgoing catcher enter the dugout (player-visuals.md §10, BbDirector.cpp:3080-3094).
  const nextBatter = nextPlay.actors?.find((a) => !a.fielding && a.id === nextPlay.batter)
  // Give the seventh-inning singalong its own break. At 1× allow 2.5 s
  // for the crowd, 31.97 s for the organ, a .45 s gap and up to 8.05 s
  // for the home entrance. Keep the hitter in the dugout until his walk
  // can fill the last part of the break, even with the sound muted.
  const before = prevPlay.pitch?.before
  const stretch = before?.top && before.inning === 7
  let walkUpAt = stretch ? 26 : TURN_PAUSE_S
  if (nextBatter) {
    const prevFieldExits = exitsByTeam[nextBatting]
    const outgoingCatcher = prevFieldExits.find((e) => (e.actor.id & 127) === 2)
    const matchingFielder = prevFieldExits.find((e) => matchesIncoming(e.actor, nextBatter))
    if (outgoingCatcher) walkUpAt = Math.max(walkUpAt, outgoingCatcher.arrive + TURN_PAUSE_S)
    if (matchingFielder) walkUpAt = Math.max(walkUpAt, matchingFielder.arrive + TURN_PAUSE_S)

    const leadoff = sendToPlate({ actor: nextBatter, next: nextPlay, movers, depart: walkUpAt, ahead: prevDur, park, fromDugout: true, speed: COME_OUT_MPS })
    leadoff.settle = SETTLE_S
    movers.push(leadoff)
    // The man after him goes to the circle.
    if (following) {
      const fielded = prevFieldExits.find((e) => matchesIncoming(e.actor, following.actor))
      movers.push(sendToCircle({ deck: following, movers, park,
        depart: Math.max(leadoff.depart + 1.5, (fielded?.arrive ?? 0) + TURN_PAUSE_S) }))
    }
  }

  const duration = Math.max(
    stretch ? 43 : 6.0,
    ...movers.map((m) => m.arrive + (m.settle ?? (m.stayAfterArrive ? TURN_TIME + SETTLE_LEAD_S : 0.15))),
  )

  return {
    duration,
    // A pickoff has no bat, but its throw moves the umpires all the same.
    umpires: umpireBreakPlan(prevPlay, nextPlay,
      prevPlay.pitch?.call === 'Pickoff' && prevPlay.ball?.length ? review(prevPlay).events : prevEvents,
      movers, duration, base),
    walkUpAt,
    prevBatting,
    prevFielding,
    nextBatting,
    nextFielding,
    specs,
    base,
    movers,
  }
}

// Compute the active field movers and bench-exclusion sets at side-change time `changeT`.
export function sideChangeState(plan, changeT) {
  if (!plan) return null
  const t = clamp(changeT, 0, plan.duration)
  const active = []
  const onFieldIds = new Set()
  const onFieldPlayerIds = new Set()
  const fieldingTeams = new Set()

  for (const m of plan.movers) {
    if (m.hideBeforeDepart && t < m.depart) continue
    if (!m.stayAfterArrive && t >= m.arrive) continue
    active.push(m)
    if (!m.kind.endsWith('-coach')) {
      onFieldIds.add(m.actor.id)
      if (m.actor.playerId != null) onFieldPlayerIds.add(m.actor.playerId)
      if (m.kind.endsWith('-fielder')) {
        fieldingTeams.add(m.team)
      }
    }
  }

  return {
    t,
    active,
    benchOptions: {
      onFieldIds,
      onFieldPlayerIds,
      fieldingTeams,
    },
  }
}

// A hitter with his bat has his own way to move (hitter-walk.js).
export const breakPose = (mover, changeT, plan) => mover.pose?.(changeT) ?? sideChangePose(mover, changeT, plan)

// A step is shared by feet, belt, rib cage and hands. Keep the bat
// attached to the actual hand even when the player stops and pivots.
export function sideChangePose(mover, changeT, plan) {
  const { actor, gloveArm, carryBat } = mover
  const style = profile(actor)
  const { stature, build } = style
  const motion = moverMotion(mover, changeT)
  const { position, heading, drive, course, yaw } = motion
  const { solve, cycle, phase, run, travel, balance, pivot, weights, height: ride } =
    changeSteps(mover, changeT, motion, style, plan?.specs)
  const rest = restMotion(actor.playerId ?? actor.id, changeT)
  const sway = weights.idle * (1 - pivot) * rest.shift
  const floorZ = dugoutFloorZ(position, plan?.specs ?? [])
  // Teammates share the route clock but carry the glove differently.
  // The legs finish the stop first. A short, damped swing brings the
  // hands inside the elbows before they fall back beside the thighs.
  const signature = Math.sin(2.4 * (actor.playerId ?? actor.id))
  const elapsed = changeT - mover.arrive
  const gather = ease(elapsed, -0.19, 0.26) * (1 - ease(elapsed, 0.26, 0.83))
  const settle = ease(elapsed, -0.2, 0.09) * (1 - ease(elapsed, 0.09, 0.53))
  const scan = ease(changeT - mover.depart, 0.16, 1.3) * (1 - ease(elapsed, -0.67, -0.19))
  // The turn of his hips and chest and the swing of his arms are those of a man
  // who walks or jogs (stride.js). A station is the middle of a support, 0.29 of
  // a step after the landing.
  const stroke = (side, lag = 0) => strideBody((phase + 0.29 - lag - (side > 0 ? 1 : 0)) / 2, motion.speed)
  const body = stroke(-1)
  const hipPitch = (0.035 + 0.079 * run) * travel + 0.071 * drive
  const hips = heading + body.hips * travel + 0.045 * sway
  const wind = yaw * (ease(changeT - mover.arrive, -0.13, TURN_TIME - 0.08) -
    ease(changeT - mover.arrive, 0, TURN_TIME))
  const chest = heading + 0.59 * wind + (1 + 0.2 * signature) * body.chest * travel - 0.06 * sway
  const head = course + yaw * ease(elapsed, -0.24, TURN_TIME - 0.14) +
    0.12 * signature * scan + 0.034 * Math.sin(cycle - 0.18) * travel
  const height = ride - stature * (0.022 * Math.abs(drive) + 0.034 * pivot + 0.024 * settle)
  const pelvis = point(position, heading, 0.032 * balance + 0.037 * sway, 0, floorZ + height)
  const lean = 0.031 + 0.03 * (travel - run) + 0.066 * run + 0.054 * weights.sprint + 0.141 * drive + 0.016 * settle
  const neck = point(pelvis, heading, 0.025 * balance - 0.016 * sway, lean,
    Math.sqrt((0.52 * stature) ** 2 - lean ** 2) + 0.007 * rest.breath * weights.idle)
  const legs = solve(pelvis, hips)
  const arms = [-1, 1].map((side) => {
    const mitt = gloveArm === (side > 0 ? 1 : 0)
    // A loose shoulder drops, and the one over the lifted foot dips a little more.
    const hang = LOOSE_SHOULDER * (1 - run)
    const shoulder = point(neck, chest, side * (0.197 - 0.1 * hang) * build, 0,
      -0.019 - hang - side * 0.197 * Math.sin(body.droop) * travel + 0.014 * gather)
    const aim = (x, y, z) => point(shoulder, heading, side * x, y, z)
    // The glove is heavier than a bare hand: it goes less far, and a little later.
    const swung = stroke(side, mitt ? 0.1 : 0)
    if (mitt) swung.arm *= 0.76 + 0.08 * signature
    const arm = strideArm(shoulder, heading, side,
      { body: swung, right: swung, armSpeed: motion.speed, speed: motion.speed, drive, weights, bank: 0, shuffle: 0, runOut: 1 }, style)
    if (gather && !carryBat && gloveArm != null) {
      arm.hand.lerp(aim(mitt ? -0.093 : -0.102, 0.248, mitt ? -0.36 : -0.38), gather)
      const pole = point(new V(), heading, side * 0.51, -0.81, -0.38).normalize()
      arm.elbow.lerp(joint(shoulder, arm.hand, pole, 0.34 * stature), gather)
    }
    // A glove is wider than a hand, so it hangs farther from the thigh.
    return passThigh({ ...arm, roll: arm.roll - 0.12 * gather, loose: arm.loose * (mitt ? 0.5 : 1) }, legs[side > 0 ? 1 : 0], hips, side, style, 1 - gather)
  })
  const pose = {
    mirror: 1, gloveArm, glove: gloveArm != null ? {
      close: 0.28 + 0.21 * gather,
      roll: 0.31 + 0.12 * Math.sin(cycle - 0.61) * travel + 0.26 * gather,
      hinge: 0.14 + 0.18 * gather,
    } : null,
    hips, hipPitch, chest, head, look: -0.034 - (0.083 * (1 - scan) + 0.07 * (1 - run)) * travel + 0.014 * balance + 0.045 * gather, pelvis, neck, arms, legs,
  }

  if (carryBat) {
    const hand = pose.arms[1].hand
    const swing = Math.sin(cycle - 0.35) * 0.14 * travel
    const dir = forward(hips)
      .clone()
      .multiplyScalar(Math.cos(0.7 + swing))
      .add(new V(0, 0, -Math.sin(0.7 + swing)))
      .normalize()
    const knob = hand.clone().addScaledVector(dir, -0.16)
    const rotation = new Quaternion().setFromUnitVectors(new V(1, 0, 0), dir)
    pose.carriedBat = { position: knob, rotation }
  }

  return pose
}
