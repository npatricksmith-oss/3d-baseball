import { Vector3 as V } from 'three'
import { ballAt, poseAt } from './tracks.js'

// Which runner the moving cameras must keep in the picture, and when (#216).
// On a hit to the outfield it is the lead runner who is still on his way,
// from the moment the ball is down until he stops or has crossed the plate.
// After a caught fly it is a man who tags up. On any other batted ball it is
// only a man about to score (#718).

// Stay on a man for this long after he crosses the plate or reaches his base.
const HOLD_SCORE_S = 0.9
const HOLD_BASE_S = 0.3
// He can round the bag and come back to it. Wait this long for him to stop.
const HOLD_TURN_S = 2
// A man scoring on a ball in the infield: show him this long before the plate.
const SCORE_LEAD_S = 1.2
const CHASE_HOLD_S = 0.3
const REACH_M = 1.5
const OUTFIELD_M = 40

const isOutfielder = (id) => (id & 127) >= 7

// Leave out his walk to the dugout after he scores.
const route = (actor) => actor.recorded ?? actor.track

function bags(base) {
  const d = base / Math.SQRT2
  return [new V(), new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0), new V()]
}

function startBase(play, actor, spots) {
  const known = play.pitch?.before?.bases?.indexOf(actor.id) ?? -1
  if (known >= 0) return known + 1
  const { position } = poseAt(route(actor), 0)
  return [1, 2, 3].reduce((a, b) => (position.distanceTo(spots[b]) < position.distanceTo(spots[a]) ? b : a))
}

// Each base he comes to after contact, in order around the diamond. On a
// caught fly he must touch his own base first, so a run before the catch
// does not count.
function basesReached(play, actor, start, { contact, caughtAt }, spots) {
  const reached = []
  const track = route(actor)
  let next = caughtAt == null ? start + 1 : start
  for (let t = caughtAt ?? contact; next <= 4 && t <= play.duration; t += 0.05) {
    if (poseAt(track, t).position.setZ(0).distanceTo(spots[next]) >= REACH_M) continue
    if (next > start) reached.push({ base: next, at: t })
    next++
  }
  return reached
}

// When each man on base crosses the plate, from `from` on.
const crossings = new WeakMap()
export function plateTimes(play, from) {
  if (!crossings.has(play)) {
    crossings.set(play, play.actors.flatMap((a) => {
      if (a.fielding || a.id === play.batter) return []
      const at = route(a).find(([t, [x, y]]) => t > from && Math.hypot(x, y) < 1)?.[0]
      return at == null ? [] : [at]
    }))
  }
  return crossings.get(play)
}

// When he has stopped after he reached his last base.
function stoppedAt(actor, at) {
  const place = (t) => poseAt(route(actor), t).position
  for (let t = at; t < at + HOLD_TURN_S; t += 0.1) {
    if (place(t).distanceTo(place(t + 0.2)) < 0.2) return t
  }
  return at + HOLD_TURN_S
}

// The ball is a hit to the outfield once it is down and past the infield.
function downAt(play, first, contact) {
  let down = false
  for (const [t, p] of play.ball) {
    if (t <= contact + 0.25) continue
    if (t >= first.at) break
    if (p[2] < 0.18) down = true
    if (down && Math.hypot(p[0], p[1]) > OUTFIELD_M) return t
  }
  return first.at
}

// The outfielders who run to the ball with the man who picks it up.
function converging(play, first, contact) {
  if (first.caughtInAir) return []
  return play.actors.filter((a) => {
    if (!a.fielding || a === first.actor || !isOutfielder(a.id)) return false
    const gap = (t) => poseAt(a.track, t).position.distanceTo(first.point)
    return gap(first.at) < Math.min(27, gap(contact)) // within about one base path
  })
}

export function runnerWatch(play, events, { contact, isFoul, isHomeRun }, base) {
  const first = events[0]
  if (!first || contact == null || isFoul || isHomeRun) return null
  const spots = bags(base)
  const outfield = isOutfielder(first.actor.id)
  const open = first.caughtInAir ? first.at : outfield ? downAt(play, first, contact) : Infinity
  const caughtAt = first.caughtInAir ? first.at : null
  const after = play.pitch?.after?.bases
  const men = []
  for (const actor of play.actors) {
    if (actor.fielding || actor.id === play.batter) continue
    const start = startBase(play, actor, spots)
    const reached = basesReached(play, actor, start, { contact, caughtAt }, spots)
    const last = reached.at(-1)
    const scored = last?.base === 4
    let from = open
    let until = !last ? -Infinity : scored ? last.at + HOLD_SCORE_S : stoppedAt(actor, last.at) + HOLD_BASE_S
    // A man thrown out on his way keeps the picture until the play on him.
    const out = after && !scored && !after.includes(actor.id)
    if (out && !first.caughtInAir) until = Math.max(until, route(actor).at(-1)[0])
    if (scored) from = Math.min(from, last.at - SCORE_LEAD_S)
    if (!outfield && !scored) continue
    if (until <= from) continue
    // Do not leave him in the middle of a throw, or the camera swings back.
    let hold = until
    for (const [i, { throwAt }] of events.entries())
      if (throwAt >= from && throwAt <= hold && events[i + 1]) hold = Math.max(hold, events[i + 1].at)
    men.push({ actor, from, until, hold, start })
  }
  if (!men.length) return null
  const chase = outfield ? converging(play, first, contact) : []
  men.sort((a, b) => b.start - a.start)
  return {
    // The lead man at time t, and the points that belong in the picture.
    at(t) {
      const man = men.find(({ from, until }) => t >= from && t <= until) ??
        men.find(({ from, hold }) => t >= from && t <= hold)
      if (!man) return null
      const runner = poseAt(route(man.actor), t).position.setZ(0)
      const ball = ballAt(play.ball, t)
      const others = []
      if (t < (first.throwAt ?? first.at)) others.push(first.actor)
      if (t < first.at + CHASE_HOLD_S) others.push(...chase)
      const points = [ball]
      for (const p of [runner, ...others.map((a) => poseAt(a.track, t).position.setZ(0))])
        points.push(p, p.clone().setZ(2.1))
      return { runner, points }
    },
  }
}

// Rows without a value take the nearest one, so that a camera that turns to
// the runners (weight 0 to 1) never averages in an empty shot.
export function watchRows(watch, times, row) {
  const rows = times.map((t) => {
    const seen = watch.at(t)
    return seen && [1, ...row(seen, t)]
  })
  const known = rows.flatMap((r, i) => (r ? [i] : []))
  if (!known.length) return null
  let k = 0
  return rows.map((r, i) => {
    if (r) return r
    while (k + 1 < known.length && Math.abs(known[k + 1] - i) < Math.abs(known[k] - i)) k++
    return [0, ...rows[known[k]].slice(1)]
  })
}
