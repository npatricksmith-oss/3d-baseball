import test from 'node:test'
import assert from 'node:assert/strict'
import { playerPose } from './defense.js'
import { forward } from './motion.js'
import { profile } from './profiles.js'
import { relayHands, relayPlan, toThrower } from './relay-ready.js'
import { wholeGames } from './replay-fixtures.js'
import { stagedPlay } from './moment.js'
import { review } from './review.js'

// Every infielder who takes an outfielder's throw away from a force (#192).
const games = await wholeGames([1, 2, 4, 6, 8, 9])
const men = games.flatMap(({ park, plays, seed }) => plays.flatMap((recorded) => {
  const play = stagedPlay(recorded, park)
  const { events, timing } = review(play)
  if (!timing) return []
  return play.actors.filter((a) => a.fielding).flatMap((actor) => {
    const plan = relayPlan(actor, events)
    return plan ? [{
      ...plan, plan, actor, tall: profile(actor).stature,
      pose: (t) => playerPose(play, actor, t, timing.contact, events, park.base),
      where: `seed ${seed}, play ${play.index}, fielder ${actor.id & 127}`,
    }] : []
  })
}))
const signs = men.filter((m) => m.sign)

test('a relay man in his place holds both hands over his head for the outfielder', (ctx) => {
  ctx.diagnostic(`${signs.length} signs by ${men.length} men`)
  assert.ok(signs.length > 30, `only ${signs.length}`)
  let shown = 0
  for (const { plan, pose, throwAt, tall, where } of signs) {
    const p = pose(throwAt)
    assert.ok(relayHands(plan, throwAt).weight > 0.99, where)
    if (p.arms.every(({ hand }) => hand.z > p.neck.z + 0.3 * tall)) shown++
  }
  // A few still take a quick step to the line of the throw.
  assert.ok(shown >= 0.9 * signs.length, `${shown} of ${signs.length}`)
})

test('a relay man in his place faces the outfielder as he throws', () => {
  for (const { plan, pose, throwAt, where } of signs) {
    const off = forward(pose(throwAt).chest).angleTo(forward(toThrower(plan, throwAt))) * 180 / Math.PI
    assert.ok(off < 60, `${where}: ${off.toFixed(0)} degrees`)
  }
})

test('his hands come down in front of his chest and are free for the catch', () => {
  let waits = 0
  for (const { plan, pose, event, throwAt, tall, where } of men) {
    assert.equal(relayHands(plan, event.at - 0.39).weight, 0, where)
    const t = throwAt + 0.6
    if (relayHands(plan, t).weight < 0.99) continue
    waits++
    const p = pose(t)
    for (const { hand } of p.arms) assert.ok(hand.z < p.neck.z + 0.1 * tall, `${where}: a hand is still up`)
  }
  assert.ok(waits > 10, `only ${waits}`)
})

test('his hands move smoothly and stay clear of his face', () => {
  let fastest = 0, nearest = Infinity
  for (const { plan, pose, start, throwAt, event, tall, where } of signs) {
    let last
    for (let t = start - 0.05; t < event.at - 0.4; t += 1 / 60) {
      // Once he runs or bends for the ball, his arms belong to that move.
      if (t > throwAt && relayHands(plan, t).weight < 0.2) break
      const p = pose(t)
      const face = p.neck.clone().setZ(p.neck.z + 0.2 * tall)
      const now = p.arms.map(({ hand }) => hand.clone().sub(p.neck))
      for (const [i, hand] of now.entries()) {
        nearest = Math.min(nearest, hand.clone().add(p.neck).distanceTo(face))
        if (last) fastest = Math.max(fastest, hand.distanceTo(last[i]) * 60)
        // One who has only just stopped still brings his arms down out of his run.
        assert.ok(fastest < 13, `${where} at ${t.toFixed(2)}: a hand moves at ${fastest.toFixed(1)} m/s`)
      }
      last = now
    }
  }
  assert.ok(nearest > 0.2, `a hand is ${nearest.toFixed(2)} m from the middle of his head`)
})
