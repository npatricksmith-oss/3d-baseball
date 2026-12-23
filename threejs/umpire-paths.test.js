import assert from 'node:assert/strict'
import test from 'node:test'
import { reels } from './movement-fixtures.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { coachBox, firstCoachBox } from './third-coach.js'
import { ballAt, poseAt } from './tracks.js'
import { UMPIRE_TOP_MPS } from './umpire-paths.js'
import { umpireSignals, umpireSpot } from './umpires.js'

// Umpires must stay out of the way of the play (Nathan, #662).
const games = [71339, 24].map(wholeGame)
const { base } = games[0].park
const plays = [...games.flatMap((g) => g.plays), ...reels(1, 2, 3, 4, 5)].map((play) => {
  const { events } = review(play)
  return { play, events, signals: umpireSignals(play, events, base) }
})
const flat = (p, q) => Math.hypot(p.x - q.x, p.y - q.y)

test('base umpires leave room for every player and coach', () => {
  let nearBase = 0
  for (const { play, events, signals } of plays) {
    const coaches = [coachBox(base), firstCoachBox(base)]
    for (const role of [1, 2, 3]) {
      for (let t = 0; t <= play.duration; t += 0.1) {
        const { position } = umpireSpot(role, play, t, events, signals, base)
        for (const { id, track } of play.actors) {
          const room = flat(position, poseAt(track, t).position)
          assert.ok(room > 1, `umpire ${role} ${room.toFixed(2)} m from ${id} at ${t.toFixed(1)}: ${play.summary}`)
        }
        for (const spot of coaches) assert.ok(flat(position, spot) > 1)
      }
      if (signals.some((s) => s.umpire === role && s.base === role)) nearBase++
    }
  }
  assert.ok(nearBase > 30, `${nearBase} calls at the bases`)
})

test('an umpire making a call at his base is close enough to see it and is standing still', () => {
  let calls = 0
  let ready = 0
  for (const { play, events, signals } of plays) {
    if (play.pitch?.call !== 'InPlay') continue
    for (const role of [1, 2, 3]) {
      const call = signals.find((s) => s.umpire === role)
      if (call?.base !== role) continue
      const spot = umpireSpot(role, play, call.at, events, signals, base)
      calls++
      if (flat(spot.position, call.point) < 7.5 && !spot.moving) ready++
    }
  }
  assert.ok(calls > 20, `${calls} calls`)
  assert.ok(ready / calls > 0.85, `ready for ${ready} of ${calls}`)
})

test('thrown balls pass clear of the base umpires', () => {
  let throws = 0
  for (const { play, events, signals } of plays) {
    for (const [i, e] of events.entries()) {
      const next = events[i + 1]
      if (e.throwAt == null || !next) continue
      throws++
      for (let t = e.throwAt; t < next.at; t += 0.01) {
        const ball = ballAt(play.ball, t)
        if (ball.z > 2) continue
        for (const role of [1, 2, 3]) {
          const { position } = umpireSpot(role, play, t, events, signals, base)
          assert.ok(flat(position, ball) > 0.6, `umpire ${role} hit by a throw: ${play.summary}`)
        }
      }
    }
  }
  assert.ok(throws > 50, `${throws} throws`)
})

test('umpires move at a run they could make, without a jump', () => {
  for (const { play, events, signals } of plays) {
    for (const role of [0, 1, 2, 3]) {
      let last = null
      for (let t = 0; t <= play.duration; t += 0.05) {
        const { position, velocity } = umpireSpot(role, play, t, events, signals, base)
        assert.ok(velocity.length() <= UMPIRE_TOP_MPS + 0.01)
        if (last) assert.ok(flat(position, last) <= UMPIRE_TOP_MPS * 0.05 + 0.01)
        last = position
      }
    }
  }
})
