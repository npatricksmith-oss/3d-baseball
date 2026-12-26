import { Vector3 as V } from 'three'
import { ease } from './axes.js'
import { nearest, walls } from './ease-down.js'
import { poseAt } from './tracks.js'

// Two fielders who go for the same ball, or for the same spot, run right through
// each other in the recording: the game has no bodies there (#255). In the viewer's
// copy one of them gives way. The man who has the ball, or is about to have it,
// keeps his line. The other one slows down and goes round him, best behind his
// back, where he backs him up. He is where the recording has him for each ball,
// throw, tag, dive and base of his own. Metres and seconds, estimated by eye.
const ROOM_M = 1.6 // from the middle of one man to the middle of the other
export const LEAST_M = 0.9 // two men who stand side by side
const AT_BAG_M = 0.7
const STANDING_MPS = 2
const AT_WALL_M = 0.7
const NOTICED_S = 0.3 // after the hit, before anybody goes round anybody
const READY_S = 0.6 // he is back on his line this long before his own ball
const DONE_S = 0.3
const DIVE_S = 1.8 // until he is up again
const FAR_M = [0.4, 0.7, 1, 1.3, 1.6, 2, 2.4]
const WAYS = 16
const TURN_S = [2, 1.5, 1.1, 0.8] // how long he takes to leave his line, and to come back to it
const EASY_MPS2 = 5 // for that
const MOST_MPS2 = 9
const MOST_MPS = 8.5 // unless the recording has him faster
const JOIN_S = 0.8 // two meetings this near each other are one
const ROUNDS = 12
const DT = 0.1

const between = (a, b) => Math.hypot(a.x - b.x, a.y - b.y)
const flat = (track, t) => poseAt(track, t).position.setZ(0)

export function passBehind(play, park) {
  if (play.pitch?.call !== 'InPlay' || play.pitch.contact == null || !play.actors || !play.catches || !park?.base) return play
  const start = play.pitch.contact + NOTICED_S
  const end = Math.max(play.duration, ...play.actors.map((a) => a.track.at(-1)[0]))
  const count = Math.max(0, Math.ceil((end - start) / DT)) + 1
  const time = (i) => start + i * DT
  const sampled = (track) => Array.from({ length: count }, (_, i) => flat(track, time(i)))
  const men = play.actors.map((actor) => ({ actor, path: sampled(actor.track), moves: [] }))
  const fielders = men.filter(({ actor }) => actor.fielding)
  const d = park.base / Math.SQRT2
  const bags = [new V(d, d), new V(0, 2 * d), new V(-d, d), new V()]
  const sides = walls(park)
  for (const man of fielders) man.busy = busyTimes(play, man, bags, time)

  // One of them goes round, and the other one helps if that is not enough.
  const settled = new Map()
  for (let round = 0; round < ROUNDS; round++) {
    const meeting = firstMeeting(fielders, settled, time)
    if (!meeting) break
    settled.set(meeting.key, (settled.get(meeting.key) ?? 0) + 1)
    const move = meeting.men.map((man, i) => goRound(man, meeting.men[1 - i], meeting, men, { start, sides }))
      .filter(Boolean).sort((a, b) => a.cost - b.cost)[0]
    if (!move) continue
    const { man, by, from, there, leave, home } = move
    man.moves.push({ by, from, there, leave, home })
    man.path = man.path.map((p, i) => p.clone().addScaledVector(by, share(move, time(i))))
    // He may be nearer to a third man now.
    for (const key of settled.keys()) if (key !== meeting.key && key.split(' ').includes(String(man.actor.id))) settled.delete(key)
  }
  if (!fielders.some((man) => man.moves.length)) return play
  const passing = new Map(fielders.filter((man) => man.moves.length).map((man) => [man.actor, man.moves]))
  return {
    ...play,
    actors: play.actors.map((a) => (passing.has(a) ? { ...a, track: shifted(a.track, passing.get(a), end), passes: passing.get(a) } : a)),
  }
}

// When he has to be where the recording has him.
function busyTimes(play, { actor, path }, bags, time) {
  const own = (list) => (list ?? []).filter((e) => e.id === actor.id)
  const busy = own(play.catches).map(({ at, throwAt, diving, tags = [], touches = [] }) => ({
    from: at - READY_S,
    to: Math.max(at + (diving ? DIVE_S : DONE_S), ...[throwAt ?? at, ...[...tags, ...touches].map((e) => e.at)].map((t) => t + DONE_S)),
    ball: true,
  }))
  for (const { at, up } of own(play.missedDives)) busy.push({ from: at - READY_S, to: up, ball: true })
  for (const { at } of own(play.reaches)) busy.push({ from: at - READY_S, to: at + DONE_S, ball: true })
  for (const { from, home } of actor.toThrow ?? []) busy.push({ from, to: home, ball: true })
  if (play.pivotSlide?.fielder === actor.id) busy.push({ from: play.pivotSlide.at - READY_S, to: Infinity })
  let since = null
  path.forEach((p, i) => {
    // Not as he runs past it: the pitcher crosses home on his way to back up a throw.
    const pace = between(path[Math.min(i + 1, path.length - 1)], path[Math.max(i - 1, 0)]) / (2 * DT)
    const on = pace < STANDING_MPS && bags.some((bag) => between(bag, p) < AT_BAG_M)
    if (on) since ??= time(i)
    if (since != null && (!on || i === path.length - 1)) {
      busy.push({ from: since - DT, to: time(i), bag: true })
      since = null
    }
  })
  return busy.sort((a, b) => a.from - b.from)
}

// The first time two men come too near each other.
function firstMeeting(fielders, settled, time) {
  let first = null
  for (let a = 0; a < fielders.length; a++) for (let b = a + 1; b < fielders.length; b++) {
    const men = [fielders[a], fielders[b]]
    const spans = []
    men[0].path.forEach((p, i) => {
      const gap = between(p, men[1].path[i])
      if (gap >= ROOM_M) return
      const last = spans.at(-1)
      if (last && time(i) - last.to < JOIN_S) Object.assign(last, { to: time(i) }, gap < last.gap && { gap, closest: time(i) })
      else spans.push({ from: time(i), to: time(i), gap, closest: time(i) })
    })
    for (const span of spans) {
      const key = `${men[0].actor.id} ${men[1].actor.id} ${Math.round(span.closest)}`
      if (span.gap < LEAST_M + 0.2 && !(settled.get(key) > 1) && (!first || span.from < first.from)) first = { ...span, key, men }
    }
  }
  return first
}

// The best way round `other` for this man, or null if he has no time for one.
function goRound(man, other, { from: a, to: b, closest }, all, { start, sides }) {
  const meets = (e) => e.from < b && e.to > a
  // One base is enough for one man: the other one makes room beside it.
  const shared = man.busy.some((e) => e.bag && meets(e)) && other.busy.some((e) => e.bag && meets(e))
  const busy = shared ? man.busy.filter((e) => !(e.bag && meets(e))) : man.busy
  if (busy.some(meets)) return null
  const before = Math.max(start, ...busy.filter((e) => e.to <= a).map((e) => e.to))
  const after = Math.min(Infinity, ...busy.filter((e) => e.from >= b).map((e) => e.from))
  // The one with a ball of his own soon keeps his line if he can.
  const soon = ({ busy }) => busy.some((e) => e.ball && e.from >= b - 0.01 && e.from < b + 2)
  const waits = soon(man) && !soon(other) ? 2 : 0
  const him = other.path[Math.min(other.path.length - 1, Math.round((closest - start) / DT))]
  // Seen from home, where the ball comes from.
  const behind = him.clone().normalize()
  const outs = TURN_S.map((s) => Math.max(before, a - s))
  const backs = after === Infinity ? [Infinity, ...TURN_S.map((s) => b + s)] : TURN_S.map((s) => Math.min(after, b + s))
  // Only what is near his line matters.
  const first = Math.max(0, Math.floor((Math.min(...outs) - start) / DT))
  const last = after === Infinity ? man.path.length : Math.ceil((b + TURN_S[0] - start) / DT) + 1
  const span = man.path.slice(first, last)
  const reach = FAR_M.at(-1) + ROOM_M
  const others = all.filter((m) => m !== man && span.some((p, i) => between(p, m.path[first + i]) < reach))
  const fences = sides.filter(({ from, to }) => span.some((p) => nearest(from, to, p.x, p.y) < reach))
  const topSpeed = Math.max(MOST_MPS, ...man.path.slice(1).map((p, i) => between(p, man.path[i]) / DT)) + 0.5
  let best = null
  for (const from of new Set(outs)) for (const home of new Set(backs)) {
    // All the way over before they come near each other, or only as he goes by him.
    for (const [there, leave] of [[a, b], [Math.max(a, closest - DT), Math.min(b, closest + DT)]]) {
      const time = Math.min(there - from, home - leave)
      if (!(time > 0.3)) continue
      const shares = span.map((_, i) => share({ from, there, leave, home }, start + (first + i) * DT))
      for (const far of FAR_M) {
        const pull = (6 * far) / time ** 2
        if (pull > MOST_MPS2) break
        for (let k = 0; k < WAYS; k++) {
          const way = (2 * Math.PI * k) / WAYS
          const by = new V(Math.cos(way) * far, Math.sin(way) * far, 0)
          const price = waits + 0.5 * far + 0.3 * (2 - Math.min(time, 2)) + 0.5 * Math.max(0, pull - EASY_MPS2) - 0.15 * by.dot(behind)
          const cost = price + tooNear(by, shares, best ? best.cost - price : Infinity)
          if (cost < (best?.cost ?? Infinity)) best = { by, from, there, leave, home, cost, man }
        }
      }
    }
  }
  return best

  // What it costs him to come too near anybody on this way round, or Infinity if he cannot take it.
  function tooNear(by, shares, limit) {
    let short = 0
    let px = null
    let py = null
    for (let i = 0; i < span.length; i++) {
      const old = span[i]
      const x = old.x + by.x * shares[i]
      const y = old.y + by.y * shares[i]
      if (px != null && Math.hypot(x - px, y - py) > topSpeed * DT) return Infinity
      px = x
      py = y
      for (const { path, actor } of others) {
        const { x: hx, y: hy } = path[first + i]
        const gap = Math.hypot(x - hx, y - hy)
        const room = actor.fielding ? ROOM_M : LEAST_M
        // Not nearer to a third man than he was, and round this one with room to spare.
        if (gap < room - short && (path === other.path || gap < Math.hypot(old.x - hx, old.y - hy) - 0.02)) {
          short = room - gap
          if (4 * short > limit) return Infinity
        }
      }
      if (shares[i]) for (const { from, to } of fences) {
        const room = nearest(from, to, x, y)
        if (room < AT_WALL_M && room < nearest(from, to, old.x, old.y) - 0.02) return Infinity
      }
    }
    return 4 * short + (short > ROOM_M - LEAST_M ? 6 : 0)
  }
}

const share = ({ from, there, leave, home }, t) =>
  ease(t, from, there) * (home === Infinity ? 1 : 1 - ease(t, leave, home))

function shifted(track, moves, end) {
  const times = new Set(track.map(([t]) => t))
  for (const { from, there, leave, home } of moves)
    for (const [a, b] of [[from, there], [leave, home]])
      if (b < Infinity) for (let i = 0; i <= 14; i++) times.add(Math.min(end, a + ((b - a) * i) / 14))
  return [...times].sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4).map((t) => {
    const { position, yaw } = poseAt(track, t)
    for (const move of moves) position.addScaledVector(move.by, share(move, t))
    return [t, position.toArray(), yaw]
  })
}
