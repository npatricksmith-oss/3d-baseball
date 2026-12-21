import { Quaternion, Vector3 as V } from 'three'
import { angle, clamp, ease, forward, joint, lerp, point, turn } from './motion.js'
import { legTarget } from './legs.js'
import { profile } from './profiles.js'
import { poseAt } from './tracks.js'
import { coachBox, firstCoach, firstCoachBox, thirdCoach } from './third-coach.js'
import { dugoutFloorZ, dugoutSpecs, onDeckCircle } from './dugouts.js'

// Deterministic half-inning side-change walk planner and poses (player-visuals.md §§10, 12, #263).
// Walks outgoing fielders, runners, and base coaches into their dugouts while bringing
// incoming fielders, coaches, and the leadoff hitter onto the field without ever duplicating
// the leadoff hitter or catcher (or any other player switching between field and bat).
export const SIDE_CHANGE_JOG_MPS = 4.8
export const OUTFIELD_JOG_MPS = 6.2
export const COACH_WALK_MPS = 2.6
export const BATTER_WALK_MPS = 1.7
export const TURN_PAUSE_S = 0.25
export const SETTLE_LEAD_S = 0.4

const HOME = new V(0, 0, 0)
const MOUND = new V(0, 18.44, 0)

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

function doorwayPoint(dugout, offsetAlong = 0) {
  const half = Math.max(0.5, dugout.length * 0.35)
  const clamped = clamp(offsetAlong, -half, half)
  return dugout.door.clone().addScaledVector(dugout.awayAlong, clamped)
}

function travelTime(dist, speed) {
  if (dist < 0.05) return 0
  return dist / Math.max(0.5, speed)
}

// Match an outgoing actor to an incoming actor on the same club.
// Uses playerId when present (league replays); falls back to slot matching in exhibitions.
function matchesIncoming(outgoing, incoming) {
  if (((outgoing.id >> 8) & 1) !== ((incoming.id >> 8) & 1)) return false
  if (outgoing.playerId != null && incoming.playerId != null) {
    return outgoing.playerId === incoming.playerId
  }
  return (outgoing.id & 127) === (incoming.id & 127)
}

// Compute the complete deterministic changeover schedule between two half-innings.
export function sideChangePlan(prevPlay, nextPlay, park) {
  if (!isSideChange(prevPlay, nextPlay)) return null
  const specs = dugoutSpecs(park)
  const base = park?.base ?? 27.432
  const prevBatting = battingTeamOf(prevPlay)
  const prevFielding = 1 - prevBatting
  const nextBatting = battingTeamOf(nextPlay)
  const nextFielding = 1 - nextBatting
  const prevDur = prevPlay.duration ?? 0

  const movers = []
  const exitsByTeam = [[], []]

  // 1. Outgoing fielders (prevFielding = nextBatting) jog off to their dugout.
  for (const actor of prevPlay.actors ?? []) {
    if (!actor.fielding) continue
    const team = (actor.id >> 8) & 1
    const dugout = specs[team]
    if (!dugout) continue
    const pos = actor.id & 127
    const from = poseAt(actor.track, prevDur).position.clone().setZ(0)
    // Catcher heads toward the plate-near entrance; outfielders toward the far side of the door.
    const spread = pos === 2 ? -2.2 : ((pos - 5) * 0.45)
    const to = doorwayPoint(dugout, spread)
    const dist = Math.hypot(to.x - from.x, to.y - from.y)
    const speed = dist > 45 ? OUTFIELD_JOG_MPS : SIDE_CHANGE_JOG_MPS
    const depart = 0.05 + (pos % 3) * 0.06
    const arrive = depart + travelTime(dist, speed)
    const entry = {
      key: `exit-f-${actor.id}-${actor.playerId ?? 'x'}`,
      kind: 'exit-fielder',
      actor,
      team,
      from,
      to,
      depart,
      arrive,
      speed,
      hideBeforeDepart: false,
      stayAfterArrive: false,
      finalFacing: dugout.faceHeading,
      gloveArm: actor.throwingSide < 0 ? 1 : 0,
    }
    movers.push(entry)
    exitsByTeam[team].push(entry)
  }

  // 2. Outgoing batter and stranded runners (prevBatting = nextFielding) head to their dugout.
  for (const actor of prevPlay.actors ?? []) {
    if (actor.fielding) continue
    const team = (actor.id >> 8) & 1
    const dugout = specs[team]
    if (!dugout) continue
    const from = poseAt(actor.track, prevDur).position.clone().setZ(0)
    const isBatter = actor.id === prevPlay.batter
    const to = doorwayPoint(dugout, isBatter ? -1.8 : 0.6)
    const dist = Math.hypot(to.x - from.x, to.y - from.y)
    const speed = isBatter ? Math.max(2.6, Math.min(SIDE_CHANGE_JOG_MPS, dist / 4.2)) : Math.max(3.2, SIDE_CHANGE_JOG_MPS)
    const depart = isBatter ? 0.08 : 0.14
    const arrive = depart + travelTime(dist, speed)
    const entry = {
      key: `exit-r-${actor.id}-${actor.playerId ?? 'x'}`,
      kind: 'exit-runner',
      actor,
      team,
      from,
      to,
      depart,
      arrive,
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
      const to = doorwayPoint(prevDugout, coachActor.coachBase === 3 ? -1.2 : 1.2)
      const dist = Math.hypot(to.x - from.x, to.y - from.y)
      const speed = Math.max(COACH_WALK_MPS, dist / 8.0)
      const depart = 0.05
      const arrive = depart + travelTime(dist, speed)
      movers.push({
        key: `exit-c-${coachActor.id}`,
        kind: 'exit-coach',
        actor: coachActor,
        team: prevBatting,
        from,
        to,
        depart,
        arrive,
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

  for (const actor of nextPlay.actors ?? []) {
    if (!actor.fielding || !nextFieldDugout) continue
    const pos = actor.id & 127
    const isCatcher = pos === 2
    const spread = isCatcher ? -2.0 : ((pos - 5) * 0.45)
    const from = doorwayPoint(nextFieldDugout, spread)
    const to = new V(...actor.track[0][1]).setZ(0)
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
    const depart = waitUntil
    const arrive = depart + travelTime(dist, speed)
    const finalFacing = angle(HOME.clone().sub(to))
    movers.push({
      key: `enter-f-${actor.id}-${actor.playerId ?? 'x'}`,
      kind: 'enter-fielder',
      actor,
      team: nextFielding,
      from,
      to,
      depart,
      arrive,
      speed,
      hideBeforeDepart: true,
      stayAfterArrive: true,
      finalFacing,
      gloveArm: actor.throwingSide < 0 ? 1 : 0,
    })
  }

  // 5. Incoming base coaches (nextBatting) walk from their dugout out to the 1B and 3B boxes.
  const nextBatDugout = specs[nextBatting]
  if (nextBatDugout) {
    for (const [coachActor, box] of [
      [thirdCoach(nextPlay), coachBox(base)],
      [firstCoach(nextPlay), firstCoachBox(base)],
    ]) {
      const from = doorwayPoint(nextBatDugout, coachActor.coachBase === 3 ? -0.8 : 1.0)
      const to = box.clone().setZ(0)
      const dist = Math.hypot(to.x - from.x, to.y - from.y)
      const speed = Math.max(COACH_WALK_MPS, dist / 8.0)
      const depart = 0.65
      const arrive = depart + travelTime(dist, speed)
      const finalFacing = coachActor.coachBase === 3 ? 2.24 : angle(HOME.clone().sub(to))
      movers.push({
        key: `enter-c-${coachActor.id}`,
        kind: 'enter-coach',
        actor: coachActor,
        team: nextBatting,
        from,
        to,
        depart,
        arrive,
        speed,
        hideBeforeDepart: true,
        stayAfterArrive: true,
        finalFacing,
        gloveArm: null,
      })
    }
  }

  // 6. Incoming leadoff hitter (nextPlay.batter): appears at the on-deck circle and walks
  // to the plate 0.25 s AFTER both he (if he was fielding) AND the outgoing catcher enter
  // the dugout (player-visuals.md §10, BbDirector.cpp:3080-3094).
  const nextBatter = nextPlay.actors?.find((a) => !a.fielding && a.id === nextPlay.batter)
  let walkUpAt = TURN_PAUSE_S
  if (nextBatter) {
    const prevFieldExits = exitsByTeam[nextBatting]
    const outgoingCatcher = prevFieldExits.find((e) => (e.actor.id & 127) === 2)
    const matchingFielder = prevFieldExits.find((e) => matchesIncoming(e.actor, nextBatter))
    if (outgoingCatcher) walkUpAt = Math.max(walkUpAt, outgoingCatcher.arrive + TURN_PAUSE_S)
    if (matchingFielder) walkUpAt = Math.max(walkUpAt, matchingFielder.arrive + TURN_PAUSE_S)

    const from = onDeckCircle(nextBatting, park)
    const to = new V(...nextBatter.track[0][1]).setZ(0)
    const dist = Math.hypot(to.x - from.x, to.y - from.y)
    const depart = walkUpAt
    const arrive = depart + travelTime(dist, BATTER_WALK_MPS)
    const finalFacing = angle(MOUND.clone().sub(to))
    movers.push({
      key: `enter-b-${nextBatter.id}-${nextBatter.playerId ?? 'x'}`,
      kind: 'enter-batter',
      actor: nextBatter,
      team: nextBatting,
      from,
      to,
      depart,
      arrive,
      speed: BATTER_WALK_MPS,
      hideBeforeDepart: true,
      stayAfterArrive: true,
      finalFacing,
      gloveArm: null,
      carryBat: true,
    })
  }

  const duration = Math.max(
    6.0,
    ...movers.map((m) => m.arrive + (m.kind === 'enter-batter' ? SETTLE_LEAD_S : 0.15)),
  )

  return {
    duration,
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
    if (m.kind !== 'exit-coach' && m.kind !== 'enter-coach') {
      onFieldIds.add(m.actor.id)
      if (m.actor.playerId != null) onFieldPlayerIds.add(m.actor.playerId)
      if (m.kind === 'exit-fielder' || m.kind === 'enter-fielder') {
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

// Compute position, speed, distance traveled, and heading along a mover's walk/jog path.
export function moverMotion(mover, changeT) {
  const { from, to, depart, arrive, speed, finalFacing } = mover
  const delta = to.clone().sub(from).setZ(0)
  const totalDist = delta.length()
  const travelHeading = totalDist > 0.05 ? angle(delta) : finalFacing

  if (totalDist < 0.05 || changeT <= depart) {
    return {
      position: from.clone().setZ(0),
      distance: 0,
      speed: 0,
      heading: changeT < depart ? travelHeading : finalFacing,
      moving: false,
      arrived: totalDist < 0.05,
    }
  }
  if (changeT >= arrive) {
    const settle = ease(changeT - arrive, 0, 0.32)
    return {
      position: to.clone().setZ(0),
      distance: totalDist,
      speed: 0,
      heading: turn(travelHeading, finalFacing, settle),
      moving: false,
      arrived: true,
    }
  }

  const span = Math.max(0.1, arrive - depart)
  const elapsed = changeT - depart
  const ramp = Math.min(0.32, span * 0.25)
  // Smooth ease-in/out trapezoid integral so starts and stops never snap.
  const s = clamp(elapsed / span, 0, 1)
  const accel = ease(elapsed, 0, ramp)
  const decel = 1 - ease(elapsed, span - ramp, span)
  const curSpeed = speed * Math.min(accel, decel)
  const u = lerp(s, s * s * (3 - 2 * s), 0.18)
  const position = from.clone().lerp(to, u).setZ(0)
  return {
    position,
    distance: totalDist * u,
    speed: curSpeed,
    heading: travelHeading,
    moving: curSpeed > 0.12,
    arrived: false,
  }
}

function shiftPoseZ(pose, dz) {
  if (!dz) return pose
  pose.pelvis.z += dz
  pose.neck.z += dz
  for (const leg of pose.legs) {
    leg.hip.z += dz
    leg.knee.z += dz
    leg.ankle.z += dz
    if (leg.print) leg.print.z += dz
  }
  for (const arm of pose.arms) {
    arm.shoulder.z += dz
    arm.elbow.z += dz
    arm.hand.z += dz
  }
  return pose
}

// Compute a seek-safe anatomical walking/jogging/settled pose for a side-change mover.
export function sideChangePose(mover, changeT, plan) {
  const { actor, gloveArm, carryBat } = mover
  const { stature, build } = profile(actor)
  const motion = moverMotion(mover, changeT)
  const spot = motion.position
  const floorZ = dugoutFloorZ(spot, plan?.specs ?? [])
  const spd = motion.speed
  const moveW = ease(spd, 0.1, 1.4)
  const jogW = ease(spd, 2.4, 4.8)

  const hips = motion.heading
  const chest = hips
  const head = hips

  const strideStep = lerp(0.68, 1.15, jogW)
  const strideCycle = (motion.distance / strideStep) * Math.PI
  const strideLen = lerp(0.28, 0.44, jogW) * moveW
  const strideLift = lerp(0.055, 0.14, jogW) * moveW
  const bounce = Math.abs(Math.sin(strideCycle)) * lerp(0.015, 0.04, jogW) * moveW

  const hipPitch = lerp(0.04, 0.16, jogW) * moveW
  const pelvisZ = (0.908 - 0.025 * jogW * moveW) * stature + bounce
  const localOrigin = new V(spot.x, spot.y, 0)
  const pelvis = point(localOrigin, hips, 0, 0, pelvisZ)
  const neck = point(pelvis, chest, 0, 0.055 + 0.09 * jogW * moveW, (0.496 - 0.015 * jogW * moveW) * stature)

  const legs = [-1, 1].map((side) => {
    const hip = point(pelvis, hips, side * 0.104 * build, 0, 0)
    const phase = strideCycle + (side > 0 ? Math.PI : 0)
    const stepFwd = Math.sin(phase) * strideLen
    const stepUp = Math.max(0, Math.cos(phase)) * strideLift
    const footSide = side * lerp(0.18, 0.125, moveW)
    const toe = hips + side * 0.14 * (1 - moveW)
    const heel = stepUp > 0.005 ? -0.15 * (stepUp / Math.max(strideLift, 0.01)) : 0
    return legTarget(
      hip,
      point(localOrigin, hips, footSide, stepFwd, 0.092 + stepUp),
      toe,
      heel,
      hips,
      0.443 * stature,
      side * 0.12,
    )
  })

  const arms = [-1, 1].map((side) => {
    const shoulder = point(neck, chest, side * 0.214 * build, 0, -0.047)
    const aim = (x, y, z) => point(shoulder, chest, side * x, y, z)
    const swing = Math.sin(strideCycle + (side > 0 ? 0 : Math.PI))
    const swingFwd = swing * lerp(0.18, 0.34, jogW) * moveW
    const swingUp = lerp(-0.52, -0.34, jogW * moveW) * stature + Math.max(0, swing) * 0.08 * jogW * moveW

    let hand = aim(lerp(0.08, 0.05, moveW), 0.06 + swingFwd, swingUp)
    let open = 0.35
    if (carryBat && side > 0) {
      // Leadoff hitter carries the bat in his right hand, swinging gently with his stride.
      hand = aim(0.1, 0.16 + 0.12 * swing * moveW, -0.36 * stature)
      open = 0.06
    }
    const pole = point(new V(), chest, side * 0.72, -0.45 - 0.2 * jogW * moveW, -0.7)
    const elbow = joint(shoulder, hand, pole.normalize(), 0.33 * stature)
    return { shoulder, hand, elbow, open, roll: 0 }
  })

  const pose = shiftPoseZ(
    {
      mirror: 1,
      gloveArm,
      glove: gloveArm != null ? { close: 0.25 } : null,
      hips,
      hipPitch,
      chest,
      head,
      look: 0,
      pelvis,
      neck,
      arms,
      legs,
    },
    floorZ,
  )

  if (carryBat) {
    const hand = pose.arms[1].hand
    const swing = Math.sin(strideCycle - 0.35) * 0.14 * moveW
    const dir = forward(hips)
      .clone()
      .multiplyScalar(Math.cos(0.45 + swing))
      .add(new V(0, 0, -Math.sin(0.45 + swing)))
      .normalize()
    const knob = hand.clone().addScaledVector(dir, -0.16)
    const rotation = new Quaternion().setFromUnitVectors(new V(1, 0, 0), dir)
    pose.carriedBat = { position: knob, rotation }
  }

  return pose
}
