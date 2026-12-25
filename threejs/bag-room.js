import { Vector3 as V } from 'three'
import { ease } from './axes.js'
import { divesBack, stealSlide } from './field-slide.js'
import { coveringStance } from './footwork.js'
import { ballAt, poseAt } from './tracks.js'

// The recording puts the man who covers a base and a runner who stops on it
// on the very same spot, so one was drawn inside the other. In the viewer's
// copy the fielder steps off to an open side of the base, facing the ball, and
// leaves the bag to the runner (#240): while a runner dives back and gets up
// again, slides in, or just stands there. He is where the recording has him
// whenever he catches, throws or tags. Distances are metres, times seconds.
const AT_BAG_M = 0.45 // the fielder stands on it, or as good as
const ON_BAG_M = 0.4 // so does the runner
const STANDING_MPS = 1.5
export const BAG_ROOM_M = 0.85 // from the middle of a man who stands to the middle of another
const STEPS_M = [0.95, 1.15, 1.4] // how far off the middle of the bag he goes
const WAYS = 24
const STEP_MPS = 1.35 // slower than this he keeps his face to the ball (motion.js)
const HASTE_MPS = 2.4 // with a runner on his way in there is less time
const BODY_M = { dive: 1.9, slide: 1.5 } // how far his body lies behind the base
const BEFORE_S = 0.6 // he is back on his spot this long before he takes a ball
const RELEASED_S = 0.2
const TAGGED_S = 0.06
const SHORTEST_S = 0.3 // not worth a step for less
const REACH_M = 0.72 // to a ball he takes or lets go of
const DT = 0.05
// A runner on the ground stays there until a man who takes a throw over him has the ball.
const STAYS_DOWN_S = 0.6
const RISES_S = 0.75
const NEAR_EDGE_M = 0.17
const ASIDE_M = 0.1
const OVER_HIM_M = 0.6

const flat = (track, t) => poseAt(track, t).position.setZ(0)

// Where a runner lies on his way into a base: his feet are behind him.
function lying(play, runner) {
  const list = []
  for (const e of divesBack(play)) if (e.runner === runner.id)
    list.push({ dive: true, from: e.leave, to: e.up, length: BODY_M.dive, way: new V(...e.from).sub(new V(...e.to)).setZ(0).normalize() })
  for (const e of play.slides ?? []) if (e.runner === runner.id && e.base < 4) {
    const way = flat(runner.track, e.start).sub(flat(runner.track, e.end))
    if (way.length() > 0.1) list.push({ from: e.start, to: e.up ?? e.end + 1.2, length: BODY_M.slide, way: way.normalize() })
  }
  return list
}

// When he has to be where the recording has him. `ball` is where he takes the
// ball and lets it go again: he can do that beside the bag as well, if he is
// near enough. He cannot if he has a runner to tag or a foot to keep on the
// bag. With the runner already on it (`there`) a foot on the bag is no use.
const duties = (play, id, there = () => false) => (play.catches ?? []).filter((c) => c.id === id).map((c) => {
  const { at, throwAt, tags = [], touches = [] } = c
  // He steps off by himself after a tag on a man who dives back (defense.js).
  const stands = throwAt == null && divesBack(play).some((e) => e.runner === tags.at(-1)?.runner)
  const to = throwAt != null ? throwAt + RELEASED_S
    : stands ? Infinity : Math.max(at + RELEASED_S, ...[...tags, ...touches].map((e) => e.at + TAGGED_S))
  const free = !tags.length && !touches.length && !c.diving && !c.caughtInAir && !c.receive && (c.base == null || there(at))
  return { from: at - BEFORE_S, to, catching: c, ball: free ? [at, ...(throwAt == null ? [] : [throwAt])] : null }
})

// Leave out the duties, then the stretches that are too short.
function free([from, to], busy) {
  let left = [[from, to]]
  for (const { from: a, to: b } of busy)
    left = left.flatMap(([c, d]) => (b <= c || a >= d ? [[c, d]] : [[c, a], [b, d]].filter(([x, y]) => y > x)))
  return left
}

// The recording has him up a second after he gets to the bag, also under a fielder who is
// reaching for a throw there.
function staysDown(play) {
  const later = (dive) => {
    if (!dive) return dive
    const to = new V(...dive.to).setZ(0)
    let up = dive.up
    for (const c of play.catches) {
      const man = play.actors.find((a) => a.id === c.id)
      if (c.at > dive.end && c.at < dive.up + 0.2 && !c.tags?.length && man && flat(man.track, c.at).distanceTo(to) < OVER_HIM_M)
        up = Math.max(up, c.at + STAYS_DOWN_S + RISES_S)
    }
    if (up === dive.up) return dive
    // His hand is on the near edge of the bag, which leaves the middle to the fielder.
    const back = new V(...dive.from).sub(to).setZ(0).normalize()
    const edge = to.addScaledVector(back, NEAR_EDGE_M).addScaledVector(new V(-back.y, back.x), ASIDE_M)
    return { ...dive, up, rest: up - RISES_S, to: [edge.x, edge.y, dive.to[2]] }
  }
  const list = play.divesBack?.map(later)
  return list?.some((e, i) => e !== play.divesBack[i]) ? { ...play, divesBack: list } : play
}

export function leaveRoom(play, park) {
  if (play.catches?.length && play.actors) play = staysDown(play)
  if (!play.pitch || !play.actors || !play.catches?.length || !park?.base) return play
  const d = park.base / Math.SQRT2
  const bags = [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0)]
  const end = Math.max(play.duration, ...play.actors.map((a) => a.track.at(-1)[0])) + 0.5
  const runners = play.actors.filter((a) => !a.fielding).map((actor) => ({
    actor, down: lying(play, actor), steals: stealSlide(play, actor),
  }))
  const downAt = ({ down }, t) => down.find((e) => t >= e.from && t <= e.to)
  const dives = new Set(divesBack(play).map((e) => e.runner))
  const moves = new Map()
  for (const { actor: runner, ...rest } of runners) {
    const mine = { actor: runner, ...rest }
    // The man who covers on a steal straddles the bag (steal-cover.js), and
    // the pivot man has his own step off the lane (runner-finish.js).
    if (mine.steals || play.pivotSlide?.runner === runner.id) continue
    const speed = (t) => flat(runner.track, t + 0.1).distanceTo(flat(runner.track, t - 0.1)) / 0.2
    for (const bag of bags) {
      const here = (t) => {
        const off = flat(runner.track, t).distanceTo(bag)
        return downAt(mine, t) ? off < 2.5 : off < ON_BAG_M && speed(t) < STANDING_MPS
      }
      for (const fielder of play.actors) {
        const role = fielder.id & 127
        if (!fielder.fielding || role === 2) continue
        // Without the ball he already stands beside the bag for a runner who
        // is up or slides in (footwork.js). For a dive he picks his own side.
        const beside = role <= 6 && role > 1 && !duties(play, fielder.id).length &&
          coveringStance(play, fielder.track, park.base)
        if (beside && !dives.has(runner.id)) continue
        for (let t = 0, from = null; t <= end + DT; t += DT) {
          const both = t <= end && flat(fielder.track, t).distanceTo(bag) < AT_BAG_M && here(t)
          if (both) from ??= t
          else if (from != null) {
            if (!moves.has(fielder)) moves.set(fielder, [])
            moves.get(fielder).push({ bag, from, to: t - DT, body: mine.down.find((e) => e.dive)?.way })
            from = null
          }
        }
      }
    }
  }
  if (!moves.size) return play

  // How near he comes to anybody on a route of his own.
  const roomAt = (fielder, spot, t) => {
    let room = Infinity
    for (const runner of runners) {
      const root = flat(runner.actor.track, t)
      const body = downAt(runner, t)
      if (body) {
        const along = Math.min(body.length, Math.max(0, spot.clone().sub(root).dot(body.way)))
        root.addScaledVector(body.way, along)
      }
      room = Math.min(room, root.distanceTo(spot))
    }
    for (const other of play.actors)
      if (other.fielding && other !== fielder) room = Math.min(room, flat(other.track, t).distanceTo(spot))
    return room
  }

  let changed = false
  const offBag = new Set()
  const actors = play.actors.map((actor) => {
    const wanted = moves.get(actor)
    if (!wanted) return actor
    const { track } = actor
    // One runner after another on the same bag is one stay beside it.
    const stays = []
    for (const next of wanted.sort((a, b) => a.from - b.from)) {
      const last = stays.at(-1)
      if (last?.bag === next.bag && next.from < last.to + 1) Object.assign(last, { to: Math.max(last.to, next.to), body: last.body ?? next.body })
      else stays.push({ ...next })
    }
    const steps = []
    // The best spot beside the bag from `a` to `b`, or null.
    const spotFor = ({ bag, body }, [a, b], busy) => {
      const taken = busy.filter(({ from, to, ball }) => ball && from < b && to > a).flatMap(({ ball }) => ball)
      const held = busy.filter(({ ball }) => !ball)
      const before = Math.max(0, ...held.filter((e) => e.to <= a + 1e-6).map((e) => e.to), steps.at(-1)?.home ?? 0)
      const after = Math.min(Infinity, ...held.filter((e) => e.from >= b - 1e-6).map((e) => e.from))
      let best = null
      for (const far of STEPS_M) for (let k = 0; k < WAYS; k++) {
        const angle = (2 * Math.PI * k) / WAYS
        const off = new V(Math.cos(angle), Math.sin(angle), 0).multiplyScalar(far)
        const least = (1.5 * far) / HASTE_MPS
        const time = Math.max(least, Math.min((1.5 * far) / STEP_MPS, a - before))
        const out = Math.max(before, a - time)
        const back = after === Infinity ? b : Math.max(out + time, Math.min(b, after - least))
        const step = { off, out, there: out + time, back, home: after === Infinity ? back + time : after }
        if (step.home - step.back < least - 1e-6) continue
        const place = (t) => flat(track, t).addScaledVector(off, share(step, t))
        if (taken.some((t) => place(t).distanceTo(ballAt(play.ball, t).setZ(0)) > REACH_M)) continue
        let room = Infinity
        for (let t = step.out; t <= Math.min(step.home, end); t += 2 * DT)
          // On his way there and back the recording itself has him near the runner.
          room = Math.min(room, roomAt(actor, place(t), t) + (t >= step.there - 0.2 && t <= step.back ? 0 : 0.45))
        // Past the bag from a man who dives, or on the infield side, and no
        // farther than he needs to go.
        const aim = body ? body.clone().negate() : new V(0, d, 0).sub(bag).normalize()
        const score = Math.min(room, BAG_ROOM_M) * 4 + (0.35 * off.dot(aim)) / far - 0.5 * far
        if (!best || score > best.score) best = { score, step }
      }
      return best?.step
    }
    const beside = new Set()
    for (const stay of stays) {
      const busy = duties(play, actor.id, (at) => at > stay.from && at < stay.to)
      const whole = busy.some(({ ball, from, to }) => ball && from < stay.to && to > stay.from) &&
        !busy.some(({ ball, from, to }) => !ball && from < stay.to && to > stay.from) && spotFor(stay, [stay.from, stay.to], busy)
      if (whole) {
        steps.push(whole)
        for (const { ball, catching } of busy) if (ball && catching.at > whole.out && catching.at < whole.home) beside.add(catching)
        continue
      }
      const all = busy.map((e) => ({ ...e, ball: null }))
      for (const span of free([stay.from, stay.to], all)) {
        const step = span[1] - span[0] >= SHORTEST_S && spotFor(stay, span, all)
        if (step) steps.push(step)
      }
    }
    if (!steps.length) return actor
    changed = true
    for (const c of beside) if (c.base != null) offBag.add(c)
    return { ...actor, track: shifted(track, steps), beside: true }
  })
  if (!changed) return play
  // Beside the bag he takes the ball like anywhere else on the field.
  const catches = offBag.size ? play.catches.map((c) => (offBag.has(c) ? { ...c, base: null } : c)) : play.catches
  return { ...play, actors, catches }
}

const share = ({ out, there, back, home }, t) => ease(t, out, there) * (1 - ease(t, back, home))

function shifted(track, steps) {
  const times = new Set(track.map(([t]) => t))
  for (const { out, there, back, home } of steps)
    for (const [a, b] of [[out, there], [back, home]])
      for (let i = 0; i <= 12; i++) times.add(a + ((b - a) * i) / 12)
  const sorted = [...times].sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4)
  return sorted.map((t) => {
    const { position, yaw } = poseAt(track, t)
    for (const step of steps) position.addScaledVector(step.off, share(step, t))
    return [t, position.toArray(), yaw]
  })
}
