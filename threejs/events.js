import { MathUtils, Vector3 } from 'three'
import { across, angle, forward, turn } from './motion.js'
import { ballAt, poseAt } from './tracks.js'
import { setForm } from './catch-form.js'
import { chaseOf } from './chase.js'
import { profile } from './profiles.js'

// In older reels, infer possession from a ball following a player at
// constant height. Require consecutive samples so a close pass, ground roll
// or apex alone can't trigger a catch.
function carrier(defenders, ball, i) {
  const [, p] = ball[i]
  if (p[2] < 0.15 || ball[i + 1]?.[1][2] !== p[2] || ball[i + 2]?.[1][2] !== p[2]) return null
  return defenders.find((a) =>
    [i, i + 2].every((j) => {
      const [at, [x, y]] = ball[j]
      const root = poseAt(a.track, at).position
      return Math.hypot(x - root.x, y - root.y) < 0.15
    }),
  )
}

// bb_game::play::base_pos, in the simulator's coordinates.
const d = 27.432 / Math.SQRT2
export const bases = [null, new Vector3(d, d), new Vector3(0, 2 * d), new Vector3(-d, d), new Vector3()]
const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y)
const root = (actor, at) => poseAt(actor.track, at).position

// From a foot on the bag to the ball: his leg, his back and his arm in one line, by stature.
const FROM_THE_BAG = 2.1

export function reception(ball, actor, at, base) {
  const point = ballAt(ball, at)
  const incoming = ballAt(ball, at - 0.12).sub(point)
  const offset = point.clone().sub(root(actor, at)).setZ(0)
  const bag = bases[base]
  return {
    actor, at, height: point.z, point, incoming, base, bag,
    offset: offset.length(), touches: [], tags: [],
    stretchDistance: bag ? distance(point, bag) : 0,
    terminal: at === ball.at(-1)[0],
  }
}

function addThrow(event, ball, i) {
  if (i < 0 || !ball[i + 1]) return
  event.throwAt = ball[i][0]
  const release = ballAt(ball, event.throwAt)
  event.releasePoint = release
  event.releaseHeight = release.z
  event.releasePace = ballAt(ball, event.throwAt + 0.05).distanceTo(release) / 0.05
  event.target = ballAt(ball, ball[i + 1][0]).sub(release)
}

function recordedEvents(play, defenders) {
  const { ball } = play
  return play.catches.map((c) => {
    const actor = defenders.find((a) => a.id === c.id)
    const event = reception(ball, actor, c.at, c.base)
    event.diving = c.diving
    event.tags = c.tags ?? []
    // Where the runner is when he is tagged, seen from the man with the ball.
    const tag = event.tags[0]
    const tagged = tag && play.actors.find((a) => a.id === tag.runner)
    if (tagged) event.tagToward = root(tagged, tag.at).sub(root(actor, tag.at)).setZ(0)
    for (const touch of c.touches ?? [])
      event.touches.push({ ...touch, bag: bases[touch.base] })
    event.caughtInAir = c.caughtInAir
    // The remaining free-flight knots go past the glove on a taken pitch.
    if (c.receive) {
      event.receive = true
      event.terminal = true
      return event
    }
    // He leaves the bag for a high, wide throw that he cannot reach from it, if he throws it on.
    if (event.bag && c.throwAt != null && !event.tags.length && !event.touches.length &&
      Math.hypot(event.stretchDistance, event.height) > FROM_THE_BAG * profile(actor).stature &&
      event.offset <= 1.1) Object.assign(event, { base: null, bag: undefined, stretchDistance: 0 })
    // The timeline retains every catch knot, but can skip the release tick.
    const i = ball.findIndex(([t]) => t > c.at)
    if (i >= 0 && (c.throwAt == null || ball[i][0] < c.throwAt)) {
      event.heldAt = ball[i][0]
      const rise = ball.find(([t, p]) =>
        t > event.heldAt && t < (c.throwAt ?? Infinity) && p[2] !== ball[i][1][2],
      )
      if (rise) event.riseAt = rise[0]
    }
    if (c.throwAt != null) addThrow(event, ball, ball.findIndex(([t]) => t >= c.throwAt))
    // 0 when he is set as he lets it go, 1 when he throws as early as he can.
    event.hurry = c.hurry ?? null
    // He takes it with his bare hand (bare-hand.js).
    event.bare = c.bare ?? false
    // He throws it in the air (jump-throw.js).
    event.jump = c.jump ?? false
    // The throw he chose, and how much of his arm he puts into it (throw-kind in README.md).
    event.kind = c.throw ?? null
    event.share = c.effort ?? null
    // An outfielder's crow hop (crow-hop.js).
    event.hop = Boolean(c.hop)
    return event
  })
}

// A dive that did not get the ball. Only the body needs it: the ball, the
// camera and the crowd follow the catches, and nobody caught this one.
const missed = new WeakMap()
export function missedDives(play) {
  if (!play.missedDives) return []
  if (!missed.has(play))
    missed.set(play, play.missedDives.map(({ id, at, up, glove }) => {
      const actor = play.actors.find((a) => a.id === id)
      const event = reception(play.ball, actor, at)
      // With the ball within his arm's reach the recording gives his own spot: the glove is at the ball.
      const beside = Math.hypot(glove[0] - root(actor, at).x, glove[1] - root(actor, at).y) < 0.5
      const [x, y] = beside ? event.point.toArray() : glove
      event.point = new Vector3(x, y, Math.min(Math.max(event.height, 0.131), 1.2))
      event.facing = event.point.clone().sub(root(actor, at)).setZ(0)
      event.offset = event.facing.length()
      event.throwingSide = actor.throwingSide
      // He can run the moment he is up, so his feet are under him just before.
      return Object.assign(event, { terminal: false, diving: true, missed: true, riseAt: up - 0.07, up })
    }))
  return missed.get(play)
}

// A fly that pops off the edge of a glove and is caught again before it is
// down. The recording keeps one catch, the second. He met the ball the first
// time with his body to the flight too, so the body needs both moments.
const popped = new WeakMap()
export function poppedCatches(play) {
  if (!play.catches) return []
  if (!popped.has(play))
    popped.set(play, play.catches.flatMap((c) => {
      const actor = play.actors.find((a) => a.id === c.id)
      const off = c.caughtInAir && !c.receive && actor ? poppedAt(play.ball, actor, c.at) : null
      if (off == null) return []
      const event = reception(play.ball, actor, off)
      Object.assign(event, { caughtInAir: true, popped: true, terminal: false, throwingSide: actor.throwingSide })
      setForm(event)
      return [event]
    }))
  return popped.get(play)
}

// A throw that got by a man, or came off his glove (wide-throw.js). Like a dive
// that missed, only his body needs it. The glove is at `point`.
const LUNGE_TURN = 0.5
// He keeps his body to a ball he knocked down if he has it again this soon, in seconds.
const KNOCKED_S = 0.8
const reached = new WeakMap()
export function reachesFor(play) {
  if (!play.reaches) return []
  if (!reached.has(play))
    reached.set(play, play.reaches.map(({ id, at, point, knocked }) => {
      const actor = play.actors.find((a) => a.id === id)
      const event = reception(play.ball, actor, at)
      event.point = point.clone()
      event.height = point.z
      event.offset = distance(point, root(actor, at))
      Object.assign(event, { reached: true, knocked, terminal: false, throwingSide: actor.throwingSide })
      setForm(event)
      // At full reach he opens to the ball and lunges at it off his back foot.
      event.lunge = MathUtils.smoothstep(event.offset, 0.7, 1.05)
      const { form } = event
      form.kind = event.lunge ? 'one' : form.kind
      const open = turn(form.facing, angle(point.clone().sub(root(actor, at))), 1) - form.facing
      form.facing += event.lunge * MathUtils.clamp(open, -LUNGE_TURN, LUNGE_TURN)
      // He turns to the thrower first, and from there to the ball.
      event.beyond = turn(0, form.facing - form.from, 1)
      event.facing = forward(form.facing)
      return event
    }))
  return reached.get(play)
}

// A slow ball that an infielder went for with his bare hand and did not hold (#1027).
// The recording has only the man and the moment. Like a dive that missed, only his body needs it.
const fumbled = new WeakMap()
export function bareMisses(play) {
  if (!play.missedBareHands) return []
  if (!fumbled.has(play))
    fumbled.set(play, play.missedBareHands.map(({ id, at }) => {
      const actor = play.actors.find((a) => a.id === id)
      const event = reception(play.ball, actor, at)
      Object.assign(event, { bare: true, fumbled: true, terminal: false, throwingSide: actor.throwingSide })
      setForm(event)
      return event
    }))
  return fumbled.get(play)
}

// When the ball lost most of its speed beside him, shortly before the catch.
function poppedAt(ball, actor, caught) {
  const speed = (i) => Math.hypot(...ball[i][2])
  for (let i = 1; i < ball.length && ball[i][0] < caught - 0.05; i++) {
    const [t, [x, y]] = ball[i]
    if (t < caught - 2 || speed(i - 1) < 8 || speed(i) > 0.5 * speed(i - 1)) continue
    if (distance({ x, y }, root(actor, t)) < 2.5) return t
  }
  return null
}

// agent-models §5.8. Ordinary receiving reach is from the player. Only
// the extra reach of a set defender is measured from the bag.
function reachable(actor, at, point, release, base) {
  if (point.z < 0 || point.z > 2.4) return false
  const pos = root(actor, at)
  if (distance(pos, point) <= (release == null ? 1 : 1.5)) return true
  if (!base || release == null) return false
  const bag = bases[base]
  let since = at
  const start = Math.max(release, at - 0.25)
  while (since > start) {
    const prev = Math.max(start, since - 1 / 60)
    const here = root(actor, since)
    const before = root(actor, prev)
    if (distance(here, bag) >= 0.6 || distance(here, before) > since - prev + 1e-6) break
    since = prev
  }
  const extent = 2.1 * (at - since) / 0.25
  return distance(point, bag) <= extent * Math.min(1, (2.4 - point.z) / 0.8) + 1e-6
}

function inferredEvents(play, contact, defenders) {
  const { ball, summary } = play
  const fly = /\b(?:(?:fly|pop|line) out|sacrifice fly)\b/i.test(summary)
  const groundOut = /\bground out\b/i.test(summary)
  // A liner turned for two ends with a throw to a bag as well.
  const thrownFor = groundOut || /\bdouble play\b/i.test(summary)
  const events = []
  for (let i = 1; i < ball.length - 2; i++) {
    if (ball[i][0] < contact + 0.18) continue
    const actor = carrier(defenders, ball, i)
    if (!actor) continue
    const release = events.at(-1)?.throwAt
    const at = ball[i - 1][0]
    const base = thrownFor && release != null && distance(root(actor, at), bases[1]) < 0.6 ? 1 : null
    // The last incoming knot precedes the snap to the holder's centre.
    const take = reachable(actor, at, ballAt(ball, at), release, base)
    const event = reception(ball, actor, take ? at : ball[i][0], base)
    event.heldAt = ball[i][0]
    events.push(event)
    while (i + 1 < ball.length) {
      if (ball[i + 1][1][2] !== ball[i][1][2]) {
        if (carrier(defenders, ball, i + 1) !== actor) break
        event.riseAt = ball[i + 1][0]
      }
      i++
    }
    if (i + 2 >= ball.length) continue
    const start = ball[i + 1][0]
    const end = ball[i + 2][0]
    if (ballAt(ball, end).distanceTo(ballAt(ball, start)) > 12 * (end - start))
      addThrow(event, ball, i + 1)
  }

  const last = events.at(-1)
  if (!last && !fly) return events
  const at = ball.at(-1)[0]
  const point = ballAt(ball, at)
  const nearest = (target) =>
    defenders
      .filter((a) => a !== last?.actor)
      .sort((a, b) => distance(root(a, at), target) - distance(root(b, at), target))
  if (!last && fly && at > contact + 0.18) {
    const actor = nearest(point).find((a) => reachable(a, at, point))
    if (actor) events.push(reception(ball, actor, at))
  } else if (last?.throwAt != null) {
    const incoming = ballAt(ball, at - 0.1).sub(point)
    const candidates = nearest(groundOut ? bases[1] : point).filter((a) => {
      const delta = root(a, at).sub(point).setZ(0)
      return delta.length() < 4 && (groundOut || delta.dot(incoming) < 0)
    })
    const onFirst = (a) => distance(root(a, at), bases[1]) < 0.6
    const receiver = groundOut && candidates.find((a) =>
      reachable(a, at, point, last.throwAt, onFirst(a) ? 1 : null),
    )
    const actor = receiver || candidates[0]
    if (actor) {
      const event = reception(ball, actor, at, groundOut && onFirst(actor) ? 1 : null)
      event.reachOnly = !receiver
      events.push(event)
    }
  }
  if (events.length && fly) events[0].caughtInAir = true
  return events
}

// When the man under a long fly or pop-up calls for it, or null if nobody does
// (docs/sound.md §2). His voice and the moving cameras share this moment.
const FLY_CALL_MIN_HANG = 2.5
const FLY_CALL_AFTER_CONTACT = 1.2
const FLY_CALL_BEFORE_CATCH = 2.2
const FLY_CALL_MIN_BEFORE_CATCH = 0.8
export function flyCallAt(event, contact) {
  if (contact == null || !event?.caughtInAir) return null
  if (event.at - contact < FLY_CALL_MIN_HANG || (event.point?.z ?? 0) < 0.3) return null
  return Math.min(
    Math.max(contact + FLY_CALL_AFTER_CONTACT, event.at - FLY_CALL_BEFORE_CATCH),
    event.at - FLY_CALL_MIN_BEFORE_CATCH,
  )
}

export function fieldingEvents(play, contact) {
  // A caught foul stays live (InPlay). An uncaught foul can have a pickup
  // marker, and a strike off the batter can have a whole recorded steal.
  const pitch = play.pitch
  if (pitch?.hitBatter || pitch?.call === 'HitByPitch' || pitch?.call === 'Foul') return []
  const defenders = play.actors.filter((a) => a.fielding)
  const events = play.catches ? recordedEvents(play, defenders) : inferredEvents(play, contact, defenders)
  // A release in an old reel identifies the hand for the entire play.
  const sides = new Map()
  for (const { actor, throwAt, target } of events) {
    if (throwAt == null || actor.throwingSide || sides.has(actor)) continue
    const offset = ballAt(play.ball, throwAt).sub(root(actor, throwAt))
    sides.set(actor, Math.sign(offset.dot(across(angle(target)))) || 1)
  }
  for (const e of events) {
    e.throwingSide = e.actor.throwingSide ?? sides.get(e.actor)
    const first = poppedCatches(play).find((p) => p.actor === e.actor && p.at < e.at)
    if (first && e.caughtInAir) e.flight = first.form.from
    // A throw he has just knocked down, too: he takes it facing the way he stood.
    const down = reachesFor(play).find((r) => r.knocked && r.actor.id === e.actor.id && r.at < e.at && e.at - r.at < KNOCKED_S)
    if (down) e.flight = down.form.from
    setForm(e)
    e.chases = Boolean(chaseOf(play, e, d * Math.SQRT2))
  }
  return events
}
