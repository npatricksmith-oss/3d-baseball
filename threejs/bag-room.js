import { Vector3 as V } from 'three'
import { segmentDistance } from './arms.js'
import { ease, forward } from './axes.js'
import { bodyCapsules } from './body-tag.js'
import { catchForm, lineUp, stepToBall } from './catch-form.js'
import { reception } from './events.js'
import { divesBack, riseAt, stealSlide } from './field-slide.js'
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
const ACROSS_M = 0.7 // from the middle of a man who lies on it
const NEAR_M = 1.6 // from the bag, for a man who waits beside it
const STANDING_MPS = 1.5
export const BAG_ROOM_M = 0.85 // from the middle of a man who stands to the middle of another
const STEPS_M = [0.8, 0.95, 1.15, 1.4] // how far off the middle of the bag he goes
const FARTHEST_M = 1.45 // and how far he may be from where the recording has him
const AROUND_M = [0, 0.4, -0.4, 0.8, -0.8] // how far to a side he goes round a runner on his way back
const ROUND_S = 0.8 // he starts round him this long before he goes back
const WAIT_S = [0, 0.4, 0.8, -0.4] // and how long he can wait for him to get up, or be off sooner
const WAYS = 24
const STEP_MPS = 1.35 // slower than this he keeps his face to the ball (motion.js)
const HASTE_MPS = 2.4 // with a runner on his way in there is less time
const BODY_M = { dive: 1.9, slide: 1.5 } // how far his body lies behind the base
const OVER_M = 0.8 // a ball this near a runner on his stomach is taken over him
const SOON_S = 0.5 // and he waits for one that comes this soon after he would be up
const STRAIGHT_S = 0.45 // after the ball is in his glove
const RISING_M = 0.2 // his knees and feet swing out that much as he gets up
const BEFORE_S = 0.6 // he is back on his spot this long before he takes a ball
const CHOICES = 8 // spots he tries
const APART_M = 0.2 // from one to the next
const CLEAR_M = 0 // between two drawn bodies. The capsules are a little wider
const RELEASED_S = 0.2
const TAGGED_S = 0.06
const SHORTEST_S = 0.3 // not worth a step for less
const REACH_M = 0.9 // to a ball he takes or lets go of
const DT = 0.05

const flat = (track, t) => poseAt(track, t).position.setZ(0)

// Where a runner lies on his way into a base: his feet are behind him.
function lying(play, runner) {
  const list = []
  for (const e of divesBack(play)) if (e.runner === runner.id)
    list.push({ dive: true, from: e.leave, rise: riseAt(e), to: e.up, length: BODY_M.dive, way: new V(...e.from).sub(new V(...e.to)).setZ(0).normalize() })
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
const duties = (play, id, there = () => false) => (play.catches ?? []).filter((c) => id == null || c.id === id).map((c) => {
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

// Someone who takes a ball right over a runner on his stomach bends down to
// him. The runner keeps his hand on the bag until that man is upright again.
function stayDown(play) {
  if (!play.divesBack?.length) return play
  const later = (e) => {
    const runner = play.actors.find((a) => a.id === e.runner)
    const [body] = lying(play, runner).filter(({ dive, from }) => dive && from === e.leave)
    const over = duties(play, null, () => true).filter(({ ball, catching: { at } }) => ball && at > e.leave && at < e.up + SOON_S &&
      alongside(body, new V(...e.to).setZ(0), ballAt(play.ball, at).setZ(0)) < OVER_M)
    const wait = Math.max(0, ...over.map(({ catching: { at } }) => at + STRAIGHT_S - riseAt(e)))
    // Unless he is off again by then, or the play is over.
    const off = flat(runner.track, e.up + wait + 0.1).distanceTo(new V(...e.to).setZ(0))
    return e.up + wait > play.duration - 0.2 || off > ON_BAG_M ? 0 : wait
  }
  const list = play.divesBack.map((dive) => {
    const e = divesBack(play).find(({ runner, leave }) => runner === dive.runner && leave === dive.leave)
    const wait = e ? later(e) : 0
    return wait ? { ...dive, rise: riseAt(e) + wait, up: e.up + wait } : dive
  })
  return list.some((dive, i) => dive !== play.divesBack[i]) ? { ...play, divesBack: list } : play
}

// How far a spot is from a man who lies behind `root`.
const alongside = ({ way, length }, root, spot) =>
  root.clone().addScaledVector(way, Math.min(length, Math.max(0, spot.clone().sub(root).dot(way)))).distanceTo(spot)

// The least room between a runner who dived back, from when he is down until he
// is up, and the men beside his bag, as they are drawn.
function roomDrawn(play, poses) {
  let least = Infinity
  for (const e of divesBack(play)) {
    const tag = (play.catches ?? []).flatMap((c) => c.tags ?? []).find((g) => g.runner === e.runner)
    const bag = new V(...e.to).setZ(0)
    const runner = play.actors.find((a) => a.id === e.runner)
    const men = play.actors.filter((a) => a.beside && flat(a.track, e.end).distanceTo(bag) < NEAR_M)
    if (!men.length) continue
    // His glove is on the runner at a tag. From then on he goes.
    for (let t = tag ? tag.at + 0.6 : e.end; t <= Math.min(e.up + 1, play.duration); t += DT) {
      const pose = poses(t)
      const him = solid(pose(runner))
      for (const man of men) for (const [a, b, c] of solid(pose(man))) for (const [p, q, d] of him)
        least = Math.min(least, segmentDistance(a, b, p, q) - c - d)
    }
  }
  return least
}
// A hitter who bats left is drawn turned over from side to side.
const solid = (pose) => bodyCapsules(pose).map(([a, b, radius]) =>
  [...[a, b].map((point) => (pose.mirror < 0 ? point.clone().setX(-point.x) : point)), radius])

// `recorded` is the play before the viewer changed any track. `posesOf(play)`
// gives, for a time, the body of each man as he is drawn. The spots are chosen
// by where the men stand. When two bodies are drawn too near each other all the
// same, he tries the next best spots, and the runner gets up at once.
export function leaveRoom(staged, park, recorded, posesOf) {
  if (!staged.pitch || !staged.actors || !staged.catches?.length || !park?.base) return staged
  const waits = stayDown(staged)
  const first = stepOff(waits, park, recorded, 0)
  if (!divesBack(first).length) return first
  let best = { room: roomDrawn(first, posesOf(first)), play: first }
  for (let choice = 0; choice < CHOICES && best.room < CLEAR_M; choice++)
    for (const from of waits === staged ? [staged] : [waits, staged]) {
      if (from === waits && !choice) continue
      const play = stepOff(from, park, recorded, choice)
      const room = roomDrawn(play, posesOf(play))
      if (room > best.room) best = { room, play }
    }
  return best.play
}

// Each man on the best spot for him, or on his next best ones for a `choice` above 0.
function stepOff(play, park, recorded, choice) {
  const d = park.base / Math.SQRT2
  const bags = [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0)]
  const end = Math.max(play.duration, ...play.actors.map((a) => a.track.at(-1)[0])) + 0.5
  const runners = play.actors.filter((a) => !a.fielding).map((actor) => ({
    actor, down: lying(play, actor), steals: stealSlide(play, actor),
  }))
  const downAt = ({ down }, t) => down.find((e) => t >= e.from && t <= e.to)
  // How far a spot is from him, along his whole body if he is down.
  const toBody = (runner, spot, t) => {
    const root = flat(runner.actor.track, t)
    const body = downAt(runner, t)
    if (!body) return root.distanceTo(spot)
    return alongside(body, root, spot) - (t > body.rise ? RISING_M : 0)
  }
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
          const at = flat(fielder.track, t)
          // Off the bag, he can still be in the way of a man who lies there after a dive.
          const across = downAt(mine, t)?.dive && at.distanceTo(bag) < NEAR_M && toBody(mine, at, t) < ACROSS_M
          const both = t <= end && (at.distanceTo(bag) < AT_BAG_M || across) && here(t)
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
      room = Math.min(room, toBody(runner, spot, t))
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
    const own = recorded.actors.find((a) => a.id === actor.id)?.track ?? track
    // One runner after another on the same bag is one stay beside it.
    const stays = []
    for (const next of wanted.sort((a, b) => a.from - b.from)) {
      const last = stays.at(-1)
      if (last?.bag === next.bag && next.from < last.to + 1) Object.assign(last, { to: Math.max(last.to, next.to), body: last.body ?? next.body })
      else stays.push({ ...next })
    }
    const steps = []
    // The best spot beside the bag from `a` to `b`, or null.
    const spotFor = ({ bag, body: lies }, [a, b], busy) => {
      const beside = busy.filter(({ from, to, ball }) => ball && from < b && to > a)
      const taken = beside.flatMap(({ ball }) => ball)
      const held = busy.filter(({ ball }) => !ball)
      const before = Math.max(0, ...held.filter((e) => e.to <= a + 1e-6).map((e) => e.to), steps.at(-1)?.home ?? 0)
      const after = Math.min(Infinity, ...held.filter((e) => e.from >= b - 1e-6).map((e) => e.from))
      const found = []
      for (const far of STEPS_M) for (let k = 0; k < WAYS; k++) {
        const angle = (2 * Math.PI * k) / WAYS
        const off = new V(Math.cos(angle), Math.sin(angle), 0).multiplyScalar(far)
        const least = (1.5 * far) / HASTE_MPS
        const time = Math.max(least, Math.min((1.5 * far) / STEP_MPS, a - before))
        const out = Math.max(before, a - time)
        const back = after === Infinity ? b : Math.max(out + time, Math.min(b, after - least))
        const straight = { spot: bag.clone().add(off), out, there: out + time, back, home: Math.min(after, back + time) }
        if (straight.home - straight.back < least - 1e-6) continue
        for (const wait of WAIT_S) for (const around of AROUND_M) {
          if (straight.home + wait > after || straight.back + wait < straight.there) continue
          const step = {
            ...straight, back: straight.back + wait, home: straight.home + wait,
            around: new V(-off.y, off.x, 0).setLength(1).multiplyScalar(around),
          }
          const place = (t) => moved(flat(track, t), step, t)
          if (taken.some((t) => place(t).distanceTo(ballAt(play.ball, t).setZ(0)) > REACH_M)) continue
          if (strays(track, own, step)) continue
          const takes = beside.map(({ catching: { at, throwAt } }) => ({
            at, by: goToBall(play, actor, place(at), at),
            throwAt, back: throwAt != null && loadUp(play, place(throwAt), throwAt),
          }))
          const body = (t) => takes.reduce((p, { at, by, throwAt, back }) => {
            p.addScaledVector(by, stepToBall(t - at))
            return back ? p.addScaledVector(back, ease(t - throwAt, -0.45, -0.25) * (1 - ease(t - throwAt, -0.05, 0.25))) : p
          }, place(t))
          let room = Infinity
          let passing = BAG_ROOM_M
          for (let t = step.out; t <= Math.min(step.home, end); t += 2 * DT) {
            // On his way there and back the recording itself has him near the runner.
            const near = roomAt(actor, body(t), t)
            room = Math.min(room, near + (t >= step.there - 0.2 && t <= step.back ? 0 : 0.45))
            if (t > step.back) passing = Math.min(passing, near)
          }
          // Past the bag from a man who dives, or on the infield side, and no
          // farther than he needs to go.
          const aim = lies ? lies.clone().negate() : new V(0, d, 0).sub(bag).normalize()
          const score = (Math.min(room, BAG_ROOM_M) + passing) * 4 + (0.35 * off.dot(aim)) / far -
            0.5 * (far + Math.abs(around)) - 0.2 * Math.abs(wait)
          found.push({ score, step })
        }
      }
      // The next choice is on a spot of its own.
      found.sort((a, b) => b.score - a.score)
      const spots = []
      for (const { step } of found)
        if (spots.length <= choice && spots.every(({ spot }) => spot.distanceTo(step.spot) > APART_M)) spots.push(step)
      return spots[Math.min(choice, spots.length - 1)]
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
    return { ...actor, track: shifted(track, steps), beside: true, own: track }
  })
  if (!changed) return play
  // Beside the bag he takes the ball like anywhere else on the field.
  const catches = offBag.size ? play.catches.map((c) => (offBag.has(c) ? { ...c, base: null } : c)) : play.catches
  return { ...play, actors, catches }
}

const roundFrom = ({ there, back }) => Math.max(there, back - ROUND_S)

// `position` moved to his spot beside the bag, where he stands. On his way
// back he can go round a runner who is in his way.
function moved(position, step, t) {
  const { spot, out, there, back, home, around } = step
  position.lerp(spot, ease(t, out, there) * (1 - ease(t, back, home)))
  return position.addScaledVector(around, Math.sin(Math.PI * ease(t, roundFrom(step), home)))
}

// Where his body goes for a ball he takes from `spot`: across to get behind it,
// and back until it is in front of him (defense.js).
function goToBall(play, actor, spot, at) {
  const event = reception(play.ball, { ...actor, track: [[0, spot.toArray(), 0]] }, at)
  event.throwingSide = actor.throwingSide
  const form = catchForm(event)
  const across = lineUp({ ...event, form }) ?? new V()
  const front = forward(form.facing)
  return across.addScaledVector(front, -0.88 * Math.min(0.8, Math.max(0, 0.365 - form.offset.dot(front))))
}

// For a throw he first gathers over his back leg, away from where he throws (defense.js).
function loadUp(play, spot, at) {
  const hand = ballAt(play.ball, at)
  const way = ballAt(play.ball, at + 0.1).sub(hand).setZ(0).normalize()
  return way.multiplyScalar(-0.81 * Math.min(0.88, Math.max(0, 0.8 - hand.sub(spot).dot(way))))
}

// The recording may walk him off the bag while he still waits beside it.
function strays(track, own, step) {
  for (let t = step.out; t <= Math.min(step.home, own.at(-1)[0]); t += DT)
    if (moved(flat(track, t), step, t).distanceTo(flat(own, t)) > FARTHEST_M) return true
  return false
}

function shifted(track, steps) {
  const times = new Set(track.map(([t]) => t))
  for (const { out, there, back, home } of steps)
    for (const [a, b] of [[out, there], [roundFrom({ there, back }), back], [back, home]])
      for (let i = 0; i <= 12; i++) times.add(a + ((b - a) * i) / 12)
  const sorted = [...times].sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4)
  return sorted.map((t) => {
    const { position, yaw } = poseAt(track, t)
    for (const step of steps) moved(position, step, t)
    return [t, position.toArray(), yaw]
  })
}
