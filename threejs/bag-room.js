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
const PULL_M = AT_BAG_M + 1.4 // from anywhere on the bag to the farthest spot
const STEP_MPS = 1.35 // slower than this he keeps his face to the ball (motion.js)
const HASTE_MPS = 2.4 // with a runner on his way in there is less time
const BODY_M = { dive: 1.9, slide: 1.5 } // how far his body lies behind the base
const OVER_M = 0.8 // a ball this near a runner on his stomach is taken over him
const SOON_S = 0.5 // and he waits for one that comes this soon after he would be up
const STRAIGHT_S = 0.45 // after the ball is in his glove
const RISING_M = 0.2 // his knees and feet swing out that much as he gets up
const BEFORE_S = 0.6 // he is back on his spot this long before he takes a ball
const CHOICES = 14 // spots he tries
const APART_M = 0.12 // from one to the next
const LATER_S = [0.4, 0.8, 1.2, 1.6] // the runner can stay down this much longer
const TRIES = 5 // so many of them are drawn
const MOST_TRIES = 24 // or so many, when none of these is good enough
const ENOUGH_M = -0.065
const RISKY_M = 0.2 // nearer than this by that guess, look at them as they are drawn
const SAFE_M = 0.04 // a guess is only good to about this
const NEARLY_M = -0.04 // this will do
const TOUCHING_M = 2.6 // nobody touches from here
const GIVE_M = 0.06 // he gives way in steps of this
const GIVE_S = 0.35 // and takes this long for it
const PASSES = 3
const FINE_S = 0.02 // between two looks at the bodies
const CLOSE_M = 0.12 // look that often only when they are this near
const CLEAR_M = -0.02 // between two drawn bodies. The capsules are a little wider
const RELEASED_S = 0.2
const HELD_S = 0.1 // a ball he keeps: no arm to follow through
const TAGGED_S = 0.06
const LONG_S = 1.2 // time for a way back to the bag
const SHORTEST_S = 0.3 // not worth a step for less
const REACH_M = 1 // to a ball he takes or lets go of
const DT = 0.05

// Where he is on the ground. The search asks for the same moments again and again.
const places = new WeakMap()
function flat(track, t) {
  let known = places.get(track)
  if (!known) places.set(track, known = new Map())
  let place = known.get(t)
  if (!place) known.set(t, place = poseAt(track, t).position.setZ(0))
  return place.clone()
}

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
const duties = (play, id, there = () => false) => (play.catches ?? []).filter((c) => id == null || c.id === id).flatMap((c) => {
  const { at, throwAt, tags = [], touches = [] } = c
  // He steps off by himself after a tag on a man who dives back (defense.js).
  const stands = throwAt == null && divesBack(play).some((e) => e.runner === tags.at(-1)?.runner)
  const to = throwAt != null ? throwAt + RELEASED_S
    : stands ? Infinity : Math.max(at + HELD_S, ...[...tags, ...touches].map((e) => e.at + TAGGED_S))
  const free = !tags.length && !touches.length && !c.diving && !c.caughtInAir && !c.receive && (c.base == null || there(at))
  // With the base to touch only later, he can take the ball beside it first.
  const first = Math.min(...touches.map((e) => e.at))
  if (touches.length && first > at + LONG_S && !tags.length && !c.diving && !c.caughtInAir && !c.receive && (c.base == null || there(at)))
    return [{ from: at - BEFORE_S, to: at + HELD_S, catching: c, ball: [at] }, { from: first - BEFORE_S, to, catching: c, ball: null }]
  return [{ from: at - BEFORE_S, to, catching: c, ball: free ? [at, ...(throwAt == null ? [] : [throwAt])] : null }]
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
function stayDown(play, more = 0) {
  if (!play.divesBack?.length) return play
  const later = (e) => {
    const runner = play.actors.find((a) => a.id === e.runner)
    const [body] = lying(play, runner).filter(({ dive, from }) => dive && from === e.leave)
    const over = duties(play, null, () => true).filter(({ ball, catching: { at } }) => ball && at > e.leave && at < e.up + SOON_S &&
      alongside(body, new V(...e.to).setZ(0), ballAt(play.ball, at).setZ(0)) < OVER_M)
    const wait = Math.max(0, ...over.map(({ catching: { at } }) => at + STRAIGHT_S - riseAt(e))) + more
    // Unless he is off again by then, or the play is over.
    const gone = (t) => flat(runner.track, t).distanceTo(new V(...e.to).setZ(0)) > ON_BAG_M
    for (let t = e.up; t <= e.up + wait + 0.1; t += DT) if (gone(t)) return 0
    return e.up + wait > play.duration - 0.2 ? 0 : wait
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
// is up, and the men beside his bag, as they are drawn. With `only`, just at
// those moments. The moments when they come near go into `risky`.
function roomDrawn(play, bodies, only, risky) {
  let least = Infinity
  for (const { runner, men, from, to } of besideRunners(play)) {
    const close = []
    // Too far from each other to touch is as good as any room.
    const look = (t) => {
      const here = Math.min(TOUCHING_M, ...men.map((man) =>
        flat(man.track, t).distanceTo(flat(runner.track, t)) < TOUCHING_M ? apart(bodies(man, t), bodies(runner, t)) : TOUCHING_M))
      if (here < CLOSE_M) close.push(t)
      if (here < RISKY_M) risky?.push(t)
      least = Math.min(least, here)
    }
    for (let t = from; t <= to; t += 3 * FINE_S) if (!only || only.some((at) => Math.abs(at - t) < 2 * FINE_S)) look(t)
    // Look finer only where they are near each other.
    for (const t of [...close]) for (const by of [-FINE_S, FINE_S]) if (t + by >= from && t + by <= to) look(t + by)
  }
  return least
}

// The runners who dived back, and the men beside their bags from then on.
const besideRunners = (play) => divesBack(play).map((e) => {
  const tag = (play.catches ?? []).flatMap((c) => c.tags ?? []).find((g) => g.runner === e.runner)
  const bag = new V(...e.to).setZ(0)
  return {
    dive: e, runner: play.actors.find((a) => a.id === e.runner),
    men: play.actors.filter((a) => a.fielding && flat(a.track, e.end).distanceTo(bag) < NEAR_M),
    // His glove is on the runner at a tag. From then on he goes.
    from: tag ? tag.at + 0.6 : e.end, to: Math.min(e.up + 1, play.duration),
  }
}).filter(({ men }) => men.length)

const NOWHERE = new V()
// Room above `least` is not measured.
function apart(me, him, off = NOWHERE, least = Infinity) {
  for (const [a, b, c, mid, half] of me) {
    let p, q
    const x = mid.x + off.x, y = mid.y + off.y
    for (const [u, v, d, other, reach] of him) {
      // The two ends can be no nearer than this.
      const far = least + half + reach + c + d
      if (far <= 0 || (x - other.x) ** 2 + (y - other.y) ** 2 + (mid.z - other.z) ** 2 >= far * far) continue
      p ??= off === NOWHERE ? a : a.clone().add(off)
      q ??= off === NOWHERE ? b : b.clone().add(off)
      least = Math.min(least, segmentDistance(p, q, u, v) - c - d)
    }
  }
  return least
}

// When two bodies still touch, the fielder gives way by a little, just then. He
// is where the recording has him for a tag, a force and a catch on the bag.
function giveWay(play, shown, bodies, recorded) {
  const pushes = new Map()
  for (const { runner, men, from, to } of besideRunners(shown)) for (const man of men) {
    const moments = []
    for (const t of bodies.times()) {
      if (t < from || t > to) continue
      if (flat(man.track, t).distanceTo(flat(runner.track, t)) > TOUCHING_M) continue
      const [me, him] = [bodies(man, t), bodies(runner, t)]
      const room = apart(me, him)
      // Farther off he can't come to touch by giving way.
      if (room < 7 * GIVE_M) moments.push({ t, me, him, room })
    }
    const pins = (play.catches ?? []).filter((c) => c.id === man.id && (c.base != null || c.tags?.length || c.caughtInAir || c.touches?.length))
      .flatMap((c) => [c.at, c.throwAt, ...(c.tags ?? []).map((e) => e.at), ...(c.touches ?? []).map((e) => e.at)]).filter((t) => t != null)
    // The tightest first, so that a poor way is given up soon. Where he has to be
    // on his recorded spot nothing can be done.
    moments.sort((a, b) => a.room - b.room)
    const free = moments.filter(({ t }) => !pins.some((at) => Math.abs(at - t) < 0.04))
    const [worst] = free
    if (!worst || worst.room >= CLEAR_M) continue
    // How much they touch in all, or `most` when it is more than that.
    const touching = (by, most = Infinity) => {
      let sum = 0
      for (const { t, me, him, room } of free) {
        const off = by?.(t)
        sum += Math.max(0, CLEAR_M + 0.01 - (off?.lengthSq() ? apart(me, him, off, CLEAR_M + 0.01) : room))
        if (sum >= most) return most
      }
      return sum
    }
    const own = recorded.actors.find((a) => a.id === man.id)?.track ?? man.track
    let best = { sum: touching() }
    for (const hold of [0.06, 0.3, 0.7, Infinity]) {
      const out = Math.max(worst.t - Math.min(hold, 0.3) - GIVE_S, ...pins.filter((t) => t <= worst.t))
      const home = Math.min(worst.t + hold + GIVE_S, ...pins.filter((t) => t > worst.t))
      const plan = { out, full: Math.max(out + Math.min(GIVE_S, worst.t - out), worst.t - Math.min(hold, 0.3)), leave: Math.min(home - Math.min(GIVE_S, home - worst.t), worst.t + hold), home }
      for (let far = GIVE_M; far <= 6 * GIVE_M + 1e-6 && best.sum > 0; far += GIVE_M) for (let k = 0; k < 12; k++) {
        const way = new V(Math.cos((Math.PI * k) / 6), Math.sin((Math.PI * k) / 6), 0).multiplyScalar(far)
        const by = (t) => way.clone().multiplyScalar(given(plan, t))
        // Farther has to be worth it.
        const most = 0.9 * best.sum - 0.001
        const sum = touching(by, most)
        if (sum >= most) continue
        if (!tooFar(own, plan, (t) => flat(man.track, t).add(by(t)))) best = { sum, plan: { ...plan, way } }
      }
    }
    // Not worth it when they would still touch about as much.
    if (best.plan && best.sum < 0.5 * touching()) pushes.set(man.id, best.plan)
  }
  if (!pushes.size) return null
  return { ...play, actors: play.actors.map((a) => {
    const plan = pushes.get(a.id)
    if (!plan) return a
    const times = new Set(a.track.map(([t]) => t))
    for (const [from, to] of [[plan.out, plan.full], ...(plan.home < Infinity ? [[plan.leave, plan.home]] : [])])
      for (let i = 0; i <= 8; i++) times.add(from + ((to - from) * i) / 8)
    const track = [...times].sort((c, d) => c - d).filter((t, i, all) => !i || t - all[i - 1] > 1e-4).map((t) => {
      const { position, yaw } = poseAt(a.track, t)
      return [t, position.addScaledVector(plan.way, given(plan, t)).toArray(), yaw]
    })
    return { ...a, track, beside: true, own: a.own ?? a.track }
  }) }
}

const given = ({ out, full, leave, home }, t) => ease(t, out, full) * (home === Infinity ? 1 : 1 - ease(t, leave, home))

// The body of a man at a time, as capsules with their middles and half lengths.
// A hitter who bats left is drawn turned over from side to side.
const solid = (pose) => bodyCapsules(pose).map(([a, b, radius]) => {
  const [p, q] = [a, b].map((point) => (pose.mirror < 0 ? point.clone().setX(-point.x) : point))
  return [p, q, radius, p.clone().add(q).multiplyScalar(0.5), p.distanceTo(q) / 2]
})
function bodiesOf(poses) {
  const known = new Map()
  const bodies = (actor, t) => {
    if (!known.has(t)) known.set(t, { pose: poses(t), solids: new Map() })
    const { pose, solids } = known.get(t)
    if (!solids.has(actor)) solids.set(actor, solid(pose(actor)))
    return solids.get(actor)
  }
  bodies.times = () => [...known.keys()]
  return bodies
}

// `recorded` is the play before the viewer changed any track. `show(play)`
// gives the play as it goes on from here and, for a time, the body of each man as
// he is drawn in it. The spots are chosen
// by where the men stand. When two bodies are drawn too near each other all the
// same, the fielder tries his next best spots, and the runner gets up later or
// at once.
export function leaveRoom(staged, park, recorded = staged, show = undefined) {
  if (!staged.pitch || !staged.actors || !staged.catches || !park?.base) return staged
  const first = stepOff(stayDown(staged), park, recorded)(0)
  if (!divesBack(first).length) return first
  const draw = (play) => {
    const [shown, poses] = show(play)
    return [shown, bodiesOf(poses)]
  }
  let best = { room: -Infinity }
  // Is this one better? The fielder gives way where they still touch. Look at
  // the `risky` moments first, and at all of them only for the best of these.
  const look = (play, risky, [shown, bodies] = draw(play)) => {
    let top = { room: -Infinity }
    const settle = () => {
      if (top.room <= best.room) return
      const near = []
      const room = Math.min(top.room, roomDrawn(top.shown, top.bodies, null, near))
      if (room > best.room) best = { room, play: top.play }
      risky = near
      top = { room }
    }
    for (let pass = 0; ; pass++) {
      const room = risky ? roomDrawn(shown, bodies, risky) : Infinity
      if (room < top.room - 0.02) break
      if (room > top.room) top = { room, play, shown, bodies }
      if (room >= CLEAR_M) settle()
      if (best.room >= CLEAR_M || pass === PASSES) break
      play = giveWay(play, shown, bodies, recorded)
      if (!play) break
      ;[shown, bodies] = draw(play)
    }
    if (top.play) settle()
  }
  const drawn = draw(first)
  look(first, null, drawn)
  if (best.room >= CLEAR_M) return best.play
  const rises = [stayDown(staged), staged, ...LATER_S.map((more) => stayDown(staged, more))]
    .filter((play, i, all) => all.findIndex((other) => sameRise(play, other)) === i)
    .map((play) => stepOff(play, park, recorded))
  // Drawing takes long. Guess from the first drawing how much they would touch,
  // and draw only the best ones.
  const options = rises.flatMap((spots, rise) => Array.from({ length: CHOICES }, (_, choice) => {
    const play = rise || choice ? spots(choice) : null
    if (!play) return null
    const { sum, risky } = guess(play, first, ...drawn)
    return { play, risky, sum: sum + 0.01 * (choice + rise) }
  })).filter(Boolean).sort((a, b) => a.sum - b.sum)
  for (const [i, { play, risky }] of options.slice(0, MOST_TRIES).entries()) {
    look(play, risky)
    if (best.room >= (i < TRIES ? NEARLY_M : ENOUGH_M)) break
  }
  return best.play
}

// What `leaveRoom` changed, as plain data, and the same change made again.
export const roomFound = (before, after) => ({
  divesBack: after.divesBack === before.divesBack ? null : after.divesBack,
  tracks: after.actors.filter((a, i) => a !== before.actors[i]).map(({ id, track }) => ({ id, track })),
  offBag: (after.catches ?? []).flatMap((c, i) => (c === before.catches[i] ? [] : [i])),
})
export function useRoom(play, { divesBack, tracks, offBag }) {
  if (!divesBack && !tracks.length && !offBag.length) return play
  const found = new Map(tracks.map(({ id, track }) => [id, track]))
  return {
    ...play, ...(divesBack && { divesBack }),
    actors: play.actors.map((a) => found.has(a.id) ? { ...a, track: found.get(a.id), beside: true, own: a.track } : a),
    catches: offBag.length ? play.catches.map((c, i) => (offBag.includes(i) ? { ...c, base: null } : c)) : play.catches,
  }
}

// How much they would touch in `play`, with the bodies as they are drawn in
// `first`: the fielder's moved to where he is now, the runner's as he gets up later.
// Also the moments when they come near each other.
function guess(play, first, shown, bodies) {
  let sum = 0
  const risky = []
  for (const { runner, men, from, to, dive } of besideRunners(shown)) {
    const now = divesBack(play).find((e) => e.runner === runner.id && e.leave === dive.leave)
    const step = 3 * FINE_S
    const nearest = (t) => from + step * Math.round((Math.min(Math.max(t, from), to - step) - from) / step)
    const as = (t) => t < riseAt(now) ? Math.min(t, riseAt(dive)) : dive.up + t - now.up
    for (const man of men) {
      const [here, there] = [first, play].map((p) => centres.get(p)?.get(man.id) ?? ((t) => flat(man.track, t)))
      for (let t = from; t <= Math.min(now.up + 1, play.duration); t += step) {
        const off = there(t).sub(here(nearest(t)))
        const room = apart(bodies(man, nearest(t)), bodies(runner, nearest(as(t))), off, RISKY_M)
        if (room < RISKY_M) risky.push(t)
        sum += Math.max(0, SAFE_M - room)
      }
    }
  }
  return { sum, risky }
}

const sameRise = (a, b) => divesBack(a).every((e, i) => e.up === divesBack(b)[i].up)

// Each man on the best spot for him, or on his next best ones for a `choice`
// above 0. Null if nobody has that many.
function stepOff(play, park, recorded) {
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
        const own = play.catches.findLast((c) => c.id === fielder.id)
        const loose = own && own.throwAt == null && own.base == null && !own.tags?.length && !own.touches?.length ? own.at + HELD_S : Infinity
        for (let t = 0, from = null; t <= end + DT; t += DT) {
          const at = flat(fielder.track, t)
          // Off the bag, he can still be in the way of a man who lies there after a dive: as he
          // walks across, as he waits there, or when he has just run in after a loose ball.
          const stays = from != null || t > loose || flat(fielder.track, t + 0.1).distanceTo(flat(fielder.track, t - 0.1)) / 0.2 < STANDING_MPS
          const across = stays && downAt(mine, t)?.dive && at.distanceTo(bag) < NEAR_M && toBody(mine, at, t) < ACROSS_M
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
  if (!moves.size) return (choice) => (choice ? null : play)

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

  const ranked = new Map()
  return (choice) => {
    let changed = false
    let more = !choice
    const offBag = new Set()
    const middles = new Map()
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
        const before = Math.max(thrownBy(play, bag), ...held.filter((e) => e.to <= a + 1e-6).map((e) => e.to), steps.at(-1)?.home ?? 0)
        const after = Math.min(Infinity, ...held.filter((e) => e.from >= b - 1e-6).map((e) => e.from))
        // The same question comes again for the next choice.
        const key = [actor.id, a, b, before, after, taken.length].join()
        const spots = ranked.get(key) ?? rank()
        ranked.set(key, spots)
        if (choice && spots.length > choice) more = true
        return spots[Math.min(choice, spots.length - 1)]

        function rank() {
          const found = []
          for (const far of STEPS_M) for (let k = 0; k < WAYS; k++) {
            const angle = (2 * Math.PI * k) / WAYS
            const off = new V(Math.cos(angle), Math.sin(angle), 0).multiplyScalar(far)
            const spot = bag.clone().add(off)
            // A man who only runs past the bag has farther to go than one who stands on it.
            const way = (t) => Math.max(far, flat(track, t).distanceTo(spot) - AT_BAG_M)
            const quickest = (t) => (1.5 * way(t)) / HASTE_MPS
            const least = quickest(b)
            const time = Math.max(quickest(a), Math.min((1.5 * way(a)) / STEP_MPS, a - before))
            const out = Math.max(before, a - time)
            const back = after === Infinity ? b : Math.max(out + time, Math.min(b, after - least))
            const straight = { spot, out, there: out + time, back, home: Math.min(after, back + Math.max(time, (1.5 * way(b)) / STEP_MPS)) }
            if (straight.home - straight.back < least - 1e-6) continue
            // One he cannot get to in time would pull him there in a jump.
            if (flat(track, straight.there).distanceTo(spot) > PULL_M) continue
            // Only the best way to each spot counts.
            let top = null
            for (const wait of WAIT_S) for (const around of AROUND_M) {
              if (straight.home + wait > after || straight.back + wait < straight.there) continue
              const step = {
                ...straight, back: straight.back + wait, home: straight.home + wait,
                around: new V(-off.y, off.x, 0).setLength(1).multiplyScalar(around),
              }
              // Past the bag from a man who dives, or on the infield side, and no
              // farther than he needs to go.
              const aim = lies ? lies.clone().negate() : new V(0, d, 0).sub(bag).normalize()
              const extra = (0.35 * off.dot(aim)) / far - 0.5 * (far + Math.abs(around)) - 0.2 * Math.abs(wait)
              let room = BAG_ROOM_M
              let passing = BAG_ROOM_M
              const score = () => (room + passing) * 4 + extra
              if (score() <= top?.score) continue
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
              for (let t = step.out; t <= Math.min(step.home, end) && !(score() <= top?.score); t += 2 * DT) {
                // On his way there and back the recording itself has him near the runner.
                const near = roomAt(actor, body(t), t)
                room = Math.min(room, near + (t >= step.there - 0.2 && t <= step.back ? 0 : 0.45))
                if (t > step.back) passing = Math.min(passing, near)
              }
              if (!(score() <= top?.score)) top = { score: score(), step: { ...step, body } }
            }
            if (top) found.push(top)
          }
          // The next choice is on a spot of its own.
          found.sort((a, b) => b.score - a.score)
          const spots = []
          for (const { step } of found)
            if (spots.length < CHOICES && spots.every(({ spot }) => spot.distanceTo(step.spot) > APART_M)) spots.push(step)
          return spots
        }
      }
      const beside = new Set()
      for (const stay of stays) {
        const busy = duties(play, actor.id, (at) => at > stay.from && at < stay.to)
        // Nobody took the ball: a wild throw to him. He is on the bag for it before he makes room.
        const on = play.catches.length ? null : track.find(([, [x, y]]) => Math.hypot(x - stay.bag.x, y - stay.bag.y) < 0.05)
        if (on) busy.push({ from: -Infinity, to: Math.min(on[0], stay.from), ball: null })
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
      middles.set(actor.id, (t) => (steps.find((step) => t >= step.out && t <= step.home)?.body ?? ((at) => flat(track, at)))(t))
      return { ...actor, track: shifted(track, steps), beside: true, own: track }
    })
    if (!more) return null
    if (!changed) return play
    // Beside the bag he takes the ball like anywhere else on the field.
    const catches = offBag.size ? play.catches.map((c) => (offBag.has(c) ? { ...c, base: null } : c)) : play.catches
    const next = { ...play, actors, catches }
    centres.set(next, middles)
    return next
  }
}
// About where the body of each man who steps off is.
const centres = new WeakMap()

const roundFrom = ({ there, back }) => Math.max(there, back - ROUND_S)

// `position` moved to his spot beside the bag, where he stands. On his way
// back he can go round a runner who is in his way.
function moved(position, step, t) {
  const { spot, out, there, back, home, around } = step
  const pull = spot.clone().sub(position)
  // Still on his way to the bag, he runs as the recording has him, not faster.
  if (t < there) pull.clampLength(0, PULL_M)
  position.addScaledVector(pull, ease(t, out, there) * (1 - ease(t, back, home)))
  return position.addScaledVector(around, Math.sin(Math.PI * ease(t, roundFrom(step), home)))
}

// On a pickoff nobody leaves the bag before the ball has come there, or gone by.
function thrownBy(play, bag) {
  if (play.pitch.call !== 'Pickoff') return 0
  const far = (t) => ballAt(play.ball, t).setZ(0).distanceTo(bag)
  let t = play.ball[0][0]
  while (t < play.ball.at(-1)[0] && far(t + DT) < far(t) + 0.01) t += DT
  return t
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

// The recording may walk him off the bag while he still waits beside it. Is he
// ever too far from there, up to its last moment?
const strays = (track, own, step) => tooFar(own, step, (t) => moved(flat(track, t), step, t))
function tooFar(own, { out, home }, place) {
  const last = own.at(-1)[0]
  const far = (t) => place(t).distanceTo(flat(own, t)) > FARTHEST_M
  for (let t = out; t <= Math.min(home, last); t += DT) if (far(t)) return true
  return last > out && last < home && far(last)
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
