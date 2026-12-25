import { Vector3 as V } from 'three'
import { angle, clamp, ease, turn } from './motion.js'
import { moverMotion } from './change-steps.js'
import { umpireSignals, umpireSpot } from './umpires.js'

// What the four umpires do while the teams change sides (#541): finish the
// call, walk to a spot out of the players' way, wait there, and walk back to
// their places for the next half. Pure functions of the two plays and the
// clock, like the players' own walks.
export const UMPIRE_WALK_MPS = 1.5
export const PASS_ROOM_M = 1
const TURN_S = 0.7
const READY_S = 0.7
const STEP_S = 0.2

const HOME = new V(0, 0, 0)
const MOUND = new V(0, 18.44, 0)

// Where each would like to wait. Baseball Ontario's two-umpire manual,
// "Positioning between innings": the plate umpire along a foul line, about a
// third of the way to first or third; the base umpire a couple of feet onto
// the outfield grass. It has no men at first and third: here they stroll
// toward the grass near their own line [E].
const WAITS = [
  [new V(7.2, 5.7, 0), new V(-7.2, 5.7, 0)],
  [new V(24, 28, 0)],
  [new V(-1.5, 48.2, 0)],
  [new V(-24, 28, 0)],
]

// The wanted spot first, then places around it, nearest first.
const OFFSETS = [[0, 0]]
for (const r of [1.5, 3, 4.5])
  for (let k = 0; k < 8; k++) OFFSETS.push([r * Math.cos((k * Math.PI) / 4), r * Math.sin((k * Math.PI) / 4)])

const HOLDS = [0, 2, 4, 6, 8].flatMap((hold) => [0, 1.5, 3].map((early) => [hold, early]))

function walkAt(plan, t) {
  const back = t >= plan.back.depart - TURN_S
  return { leg: back ? plan.back : plan.out, back }
}

export function umpireBreakPlan(play, nextPlay, events, movers, duration, base = 27.432) {
  const signals = umpireSignals(play, events, base)
  const times = Array.from({ length: Math.ceil(duration / STEP_S) }, (_, i) => i * STEP_S)
  const traffic = times.map((t) =>
    movers
      .filter((m) => !(m.hideBeforeDepart && t < m.depart) && !(!m.stayAfterArrive && t >= m.arrive))
      .map((m) => moverMotion(m, t).position),
  )
  return [0, 1, 2, 3].map((role) => {
    // Let the arm come down, and any last steps finish, before he leaves.
    let depart = 0.45 + 0.23 * role
    for (const s of signals) {
      if (s.umpire === role && s.at <= play.duration) depart = Math.max(depart, s.at + s.duration - play.duration)
    }
    while (depart < 2.5 && umpireSpot(role, play, play.duration + depart, events, signals, base).moving) depart += 0.1
    // From here on he stands where he is until he leaves. A step that the play
    // still had planned for him no longer counts, or he would jump to its end.
    const done = depart
    const from = umpireSpot(role, play, play.duration + done, events, signals, base).position
    depart += TURN_S
    const home = umpireSpot(role, nextPlay, -Infinity, [], [], base).position
    const returned = duration - READY_S - TURN_S

    let best = null
    let stay = null
    // Wait for traffic to pass before leaving, or start back sooner, rather than cut through it.
    search: for (const [x, y] of OFFSETS) for (const spot of WAITS[role]) for (const [hold, early] of HOLDS) {
      const wait = spot.clone().add(new V(x, y, 0))
      const leave = depart + hold
      const arrived = returned - early
      // Half the time he has, less a moment to stand and turn at the far end.
      const reach = Math.max(0, ((arrived - leave - 2 * TURN_S - 1) / 2) * UMPIRE_WALK_MPS)
      const far = Math.max(from.distanceTo(wait), home.distanceTo(wait))
      if (far > reach) wait.lerpVectors(home, wait, reach / far)
      // No time to stop on the way, or every spot in traffic: go straight to his next place.
      const direct = from.distanceTo(wait) > reach + 1e-6
      if (direct) wait.copy(home)
      const facing = angle((role ? HOME : MOUND).clone().sub(wait))
      const time = (a) => Math.max(0.6, a.distanceTo(wait) / UMPIRE_WALK_MPS + 0.5)
      const plan = {
        role,
        duration,
        done,
        out: { from, to: wait, depart: leave, arrive: Math.min(leave + time(from), arrived - time(home) - 2 * TURN_S), finalFacing: facing },
        back: {
          from: wait,
          to: home,
          depart: arrived - time(home),
          arrive: arrived,
          finalFacing: angle((role ? HOME : MOUND).clone().sub(home)),
        },
      }
      let room = Infinity
      times.forEach((t, i) => {
        // The look just before he sets off counts too: a man jogging past
        // covers a metre between two looks.
        if (t <= plan.out.depart - STEP_S || t > plan.back.arrive) return
        const p = moverMotion(walkAt(plan, t).leg, t).position
        for (const q of traffic[i]) room = Math.min(room, Math.hypot(p.x - q.x, p.y - q.y))
      })
      if (direct) {
        if (!stay || (stay.room < PASS_ROOM_M && room > stay.room)) stay = { ...plan, room }
        continue
      }
      if (!best || room > best.room) best = { ...plan, room }
      if (room >= PASS_ROOM_M) break search
    }
    return !best || (best.room < PASS_ROOM_M && stay?.room > best.room) ? stay : best
  })
}

// Position, facing and gait for one umpire, `t` seconds into the break.
// `heading` turns him to the walk before he sets off and back at each end;
// `turning` is 0..1 while he steps around, `turned` counts those turns.
export function umpireBreakAt(plan, t, startHeading) {
  const { leg, back } = walkAt(plan, t)
  const m = moverMotion(leg, t)
  const speed = m.speed
  const course = (l) => (l.from.distanceTo(l.to) > 0.05 ? angle(l.to.clone().sub(l.from)) : l.finalFacing)
  const before = back ? plan.out.finalFacing : startHeading
  const a = clamp((t - leg.depart + TURN_S) / TURN_S, 0, 1)
  const b = clamp((t - leg.arrive) / TURN_S, 0, 1)
  const first = turn(before, course(leg), ease(a, 0, 1))
  const heading = turn(first, leg.finalFacing, ease(b, 0, 1))
  // A small correction needs no step.
  const size = (p, q) => ease(Math.abs(turn(p, q, 1) - p), 0.1, 0.8)
  const turning = Math.max(
    Math.sin(Math.PI * a) * size(before, course(leg)),
    Math.sin(Math.PI * b) * size(course(leg), leg.finalFacing),
  )
  return {
    position: m.position,
    velocity: leg.to.clone().sub(leg.from).setZ(0).normalize().multiplyScalar(speed),
    distance: m.distance,
    moving: m.moving,
    heading,
    turning,
    turned: a + b,
    // Hand over from the last play's look, and to the next play's.
    settled: ease(t, plan.out.depart - TURN_S, plan.out.depart),
    ease: ease(t, 0, 0.8) * (1 - ease(t, plan.duration - 0.6, plan.duration)),
  }
}
