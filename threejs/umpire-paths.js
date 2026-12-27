import { Vector3 as V } from 'three'
import { clamp } from './motion.js'
import { ballAt, poseAt } from './tracks.js'
import { coachBox, firstCoachBox } from './third-coach.js'

// How a base umpire gets to his spot without standing in the play (#662).
// He tries the places he would like best first, and takes the first one
// that keeps him clear of every player, coach and low ball from the hit to
// the end of the play. When none does, he steps aside on the way. The whole
// play is known, so the route is a pure function of the recording.
export const UMPIRE_ROOM_M = 1.5
export const BALL_ROOM_M = 1
// The plate umpire works close behind the catcher and the hitter.
export const PLATE_ROOM_M = 1
export const UMPIRE_TOP_MPS = 6
const BAG_ROOM = 0.6
// A ball above his cap is no trouble.
const BALL_Z = 2.2
const DT = 0.1
const BALL_DT = 0.02
const REACT_S = 0.25
const MAX_STEPS_ASIDE = 3
// Smoothstep's top speed is one and a half times its average.
const quickest = (metres) => Math.max(0.5, (1.5 * metres) / UMPIRE_TOP_MPS)

const trafficOf = new WeakMap()
// Everyone and everything he must keep clear of, sampled through the play.
// A man who scores plans his walk to the dugout round the umpires, so they
// go by the route the simulator recorded for him (scorer-finish.js).
function traffic(play, bags, base) {
  const cached = trafficOf.get(play)
  if (cached?.base === base) return cached.samples
  const still = [coachBox(base), firstCoachBox(base)].map((p) => [p.x, p.y, UMPIRE_ROOM_M])
  for (const bag of bags) still.push([bag.x, bag.y, BAG_ROOM])
  const samples = []
  for (let i = 0; i <= Math.ceil(play.duration / DT); i++) {
    const t = Math.min(i * DT, play.duration)
    const near = [...still]
    for (const actor of play.actors ?? []) {
      const track = actor.recorded ?? actor.track
      if (!track?.length) continue
      const { x, y } = poseAt(track, t).position
      near.push([x, y, UMPIRE_ROOM_M, actor])
    }
    samples.push({ t, near })
  }
  // A throw crosses four metres between two of those looks.
  const [first, last] = play.ball?.length ? [play.ball[0][0], Math.min(play.ball.at(-1)[0], play.duration)] : [0, -1]
  for (let t = first; t <= last; t += BALL_DT) {
    const p = ballAt(play.ball, t)
    if (p.z < BALL_Z) samples.push({ t, near: [[p.x, p.y, BALL_ROOM_M, play.ball]] })
  }
  samples.sort((p, q) => p.t - q.t)
  trafficOf.set(play, { base, samples })
  return samples
}

export function alongRoute(start, legs, t) {
  let position = start
  let distance = 0
  for (const leg of legs) {
    if (t <= leg.depart) break
    const span = leg.arrive - leg.depart
    const s = clamp((t - leg.depart) / span, 0, 1)
    const u = s * s * (3 - 2 * s)
    const delta = leg.to.clone().sub(position)
    const metres = delta.length()
    distance += metres * u
    if (s < 1) {
      return {
        position: position.clone().addScaledVector(delta, u),
        velocity: delta.multiplyScalar((6 * s * (1 - s)) / span),
        distance,
      }
    }
    position = leg.to
  }
  return { position: position.clone(), velocity: new V(), distance }
}

// The first moment someone is too close from `since` on, and how short of
// room he is at the worst moment (0 when he always has enough).
function trouble(samples, start, legs, since, needs) {
  let first = Infinity
  let short = 0
  for (const { t, near } of samples) {
    if (t < since) continue
    const { x, y } = alongRoute(start, legs, t).position
    for (const [nx, ny, room, who] of near) {
      const lack = (needs ? needs(who, t) : room) - Math.hypot(nx - x, ny - y)
      if (lack <= 0) continue
      if (first === Infinity) first = t
      short = Math.max(short, lack)
    }
  }
  return { first, short }
}

const ASIDE = [2, 3.2, 4.5].flatMap((r) =>
  Array.from({ length: 12 }, (_, k) => new V(r * Math.cos((k * Math.PI) / 6), r * Math.sin((k * Math.PI) / 6), 0)))

// `spots` in order of preference, `by` when he wants to be there, and
// `ready` the earliest moment he can react to the hit. `needs` may change
// how much room he gives somebody.
export function planUmpire(play, { start, spots, from, by, contact, needs }, bags, base) {
  const ready = Math.max(0, contact ?? 0) + (contact == null ? 0.1 : REACT_S)
  const samples = traffic(play, bags, base)
  const judge = (legs) => ({ legs, ...trouble(samples, start, legs, ready, needs) })
  const better = (a, b) => !b || a.short < b.short - 1e-9

  let best = null
  let late = null
  // Any place he can reach on time comes before a better one he reaches
  // after the call, or after the traffic has gone by.
  // The last try is to stay until he only just gets there on time: on a high
  // foul a fielder can cross the line where he wants to stand long before the call.
  for (const waits of [[0, null], [0.6, 1.2], [Infinity]]) {
    for (const to of spots) {
      const metres = to.distanceTo(start)
      const least = quickest(metres)
      const hurry = Math.max(ready, Math.min(from, by - least))
      for (const wait of waits) {
        const depart = Math.max(ready, wait == null ? ready
          : wait === Infinity ? by - Math.max(least, 1.15) : hurry + wait)
        const arrive = depart + Math.max(least, Math.min(1.15, by - depart))
        const plan = judge(metres < 0.05 ? [] : [{ to, depart, arrive }])
        if (!plan.short) {
          if (arrive <= by + 0.05 || metres < 0.05) return plan.legs
          late ??= plan
        }
        if (better(plan, best)) best = plan
      }
    }
  }
  if (late) return late.legs

  for (let n = 0; n < MAX_STEPS_ASIDE && best.short; n++) {
    let next = null
    // After his last walk, or before one that he has not begun when they meet.
    search: for (let done = best.legs.length; done >= 0; done--) {
      const last = best.legs[done - 1]
      const free = last?.arrive ?? ready
      if (done < best.legs.length && best.legs[done].depart < best.first) break
      for (const offset of ASIDE) {
        const to = (last?.to ?? start).clone().add(offset)
        const least = quickest(offset.length())
        for (const lead of [0.3, 0.8, 1.5]) {
          const depart = Math.max(free, best.first - least - lead)
          const legs = [...best.legs.slice(0, done), { to, depart, arrive: depart + least }]
          for (const leg of best.legs.slice(done)) {
            const off = Math.max(leg.depart, legs.at(-1).arrive)
            const span = Math.max(leg.arrive - leg.depart, quickest(leg.to.distanceTo(legs.at(-1).to)))
            legs.push({ to: leg.to, depart: off, arrive: off + span })
          }
          const aside = judge(legs)
          if (better(aside, next)) next = aside
          if (!aside.short) break search
        }
      }
    }
    if (!next || !better(next, best)) break
    best = next
  }
  return best.legs
}
