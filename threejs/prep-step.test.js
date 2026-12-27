import test from 'node:test'
import assert from 'node:assert/strict'
import { playerPose } from './defense.js'
import { prepStep, staysTall, stepBack, waitsLike } from './prep-step.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Before a pitch the fielders wait, each in his own way, bend as the pitcher
// starts home, and hop into a wide stance as the ball gets to the plate.
const ids = Array.from({ length: 300 }, (_, i) => i + 1)

test('fielders do not all wait for the pitch in the same way', () => {
  for (const role of [3, 4, 5, 6, 7, 8, 9]) {
    const ways = ids.map((id) => waitsLike(id, role))
    for (const way of ['knees', 'loose', 'together'])
      assert.ok(ways.filter((w) => w === way).length > 0.1 * ids.length, `position ${role}: hardly anyone waits "${way}"`)
  }
  assert.ok(ids.some((id) => staysTall(id, 6)) && !ids.every((id) => staysTall(id, 6)))
  assert.ok(!ids.some((id) => staysTall(id, 8)), 'outfielders bend over')
})

test('the hop ends in the stance as the ball gets to the plate', () => {
  for (const id of ids) for (const role of [4, 8]) for (const side of [-1, 1]) for (const contact of [0.36, 0.41, 0.55]) {
    const at = (t) => prepStep(id, role, side, t, contact)
    const end = at(contact - 1e-6)
    for (const which of [-1, 1]) {
      const foot = end.feet[which]
      assert.ok(foot.lift < 1e-3 && foot.heel < 1e-3 && Math.abs(foot.back) < 1e-3, `man ${id} is not set at contact`)
      assert.ok(foot.half > at(-2).feet[which].half, 'he ends with his feet wider apart')
      assert.ok(at(-2).feet[which].back > 0.1, 'he comes in toward the plate')
    }
    assert.ok(Math.abs(end.back) < 1e-3 && Math.abs(end.rise) < 1e-3 && Math.abs(end.bow) < 1e-3 && Math.abs(end.sit) < 1e-3)
    assert.ok(end.ready > 0.999)
    // One foot steps while the other holds him up. In the hop both are off.
    const air = []
    for (let t = -2; t < contact; t += 1 / 120) air.push([-1, 1].filter((s) => at(t).feet[s].lift > 0.004).length)
    assert.ok(air.includes(1) && air.includes(2))
    assert.ok(air.filter((n) => n === 2).length / 120 < 0.2, 'he hops low')
  }
})

test('after a pitch that nobody hits he is back where the next one finds him', () => {
  for (const id of ids) for (const role of [3, 6, 9]) for (const side of [-1, 1]) {
    const [set, first] = [prepStep(id, role, side, 0.41 - 1e-6, 0.41), stepBack(id, role, side, 0.41, 0.41)]
    const [last, next] = [stepBack(id, role, side, 4, 0.41), prepStep(id, role, side, -3, 0.41)]
    for (const [a, b] of [[set, first], [last, next]]) {
      for (const k of ['back', 'sit', 'rise', 'bow', 'knees', 'together', 'over'])
        assert.ok(Math.abs(a[k] - b[k]) < 1e-3, `man ${id}: ${k} jumps from ${a[k]} to ${b[k]}`)
      for (const which of [-1, 1]) for (const k of ['back', 'half', 'lift', 'heel'])
        assert.ok(Math.abs(a.feet[which][k] - b.feet[which][k]) < 1e-3, `man ${id}: foot ${k} jumps`)
    }
  }
})

test('nobody jerks on the way into his stance', async () => {
  let men = 0
  const most = { hips: 0, neck: 0, hands: 0, feet: 0 }
  for (const { park, plays } of await wholeGames([1])) for (const play of plays.filter((p) => p.pitch?.contact != null).slice(0, 25)) {
    const { events } = review(play)
    const { contact } = play.pitch
    for (const actor of play.actors) {
      if (!actor.fielding || (actor.id & 127) < 3) continue
      if (poseAt(actor.track, contact).position.distanceTo(poseAt(actor.track, -2).position) > 0.05) continue
      men++
      let last
      for (let t = -2; t <= contact + 0.05; t += 1 / 60) {
        const pose = playerPose(play, actor, t, contact, events, park.base)
        const now = { hips: [pose.pelvis], neck: [pose.neck], hands: pose.arms.map((a) => a.hand), feet: pose.legs.map((l) => l.ankle) }
        if (last) for (const k in now) now[k].forEach((p, i) => { most[k] = Math.max(most[k], p.distanceTo(last[k][i]) * 60) })
        last = Object.fromEntries(Object.entries(now).map(([k, v]) => [k, v.map((p) => p.clone())]))
      }
    }
  }
  assert.ok(men > 100)
  assert.ok(most.hips < 1.6 && most.neck < 2.3 && most.hands < 3 && most.feet < 3.5, JSON.stringify(most))
})
