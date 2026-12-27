import assert from 'node:assert/strict'
import test from 'node:test'
import { wholeGames } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { course, forward, watchBall } from './motion.js'
import { review } from './review.js'
import { angle, turn } from './axes.js'
import { poppedCatches } from './events.js'
import { Vector3 as V } from 'three'
import { ballAt, poseAt } from './tracks.js'

const deg = 180 / Math.PI
const games = await wholeGames([1, 2, 71339])

// Every infielder and outfielder on every ball put in play, with his
// heading from the hit until he takes the ball or the play is over.
function* fielders(from = games) {
  for (const { park, plays, seed } of from)
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      for (const actor of play.actors) {
        if (!actor.fielding || (actor.id & 127) <= 2 || actor.track.length < 6) continue
        const own = events.find((e) => e.actor === actor)
        const pose = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
        yield { play, actor, own, pose, from: timing.contact, to: own?.at ?? play.duration,
          who: `seed ${seed}, play ${play.index}, fielder ${actor.id & 127}` }
      }
    }
}

// The fielders in those games, then in the ones after them until `enough()`. An
// outfielder seldom waits long under a fly: he goes no faster than he has to.
async function* moreFielders(enough) {
  yield* fielders()
  for (let seed = 3; !enough() && seed < 100; seed += 4)
    for (const game of await wholeGames([seed, seed + 1, seed + 2, seed + 3]))
      yield* fielders([game])
}

test('fielders do not turn full circles on their way to the ball', (ctx) => {
  let checked = 0
  const circles = []
  for (const { pose, from, to, who } of fielders()) {
    let lo = Infinity, hi = -Infinity, way = 0
    for (let t = from; t <= to; t += 0.06) {
      // The turn from one picture to the next: 200° one way is also 160° the other way.
      const { hips } = pose(t)
      way = t === from ? hips : turn(way, hips, 1)
      lo = Math.min(lo, way)
      hi = Math.max(hi, way)
    }
    checked++
    if ((hi - lo) * deg >= 330) circles.push(`${who}: ${((hi - lo) * deg).toFixed(0)}`)
  }
  ctx.diagnostic(`${circles.length} full circles by ${checked} fielders: ${circles.join('; ')}`)
  assert.ok(checked > 500)
  // A man who really runs a loop still goes right round, and so may one at a bag who follows
  // the ball and the runners round him: 14 of 1771 in these games. It used to be one in fifty.
  assert.ok(circles.length <= 0.01 * checked, circles.join('\n'))
})

test('a fielder waiting under a high fly faces the ball and stays facing it', async (ctx) => {
  let waits = 0
  for await (const { play, actor, own, pose, who } of moreFielders(() => waits > 5)) {
    if (!own?.caughtInAir || own.bag || own.diving || own.at < 3 || own.at - own.form.arrive < 1.2) continue
    waits++
    for (let t = own.form.arrive + 0.5; t <= own.at - 0.3; t += 0.06) {
      const ball = ballAt(play.ball, t).sub(poseAt(actor.track, t).position).setZ(0)
      if (ball.length() < 2) continue
      const off = forward(pose(t).hips).angleTo(forward(angle(ball))) * deg
      assert.ok(off < 75, `${who} at ${t.toFixed(2)}: ${off.toFixed(0)} degrees from the ball`)
    }
  }
  ctx.diagnostic(`${waits} waits`)
  assert.ok(waits > 5)
})

// Once in several games a fly pops off the edge of the glove and is caught again.
// Do that to every other fly a man waits under: up off his glove, then down into it.
test('a fly that pops off the glove meets it twice, with his body to the flight', async (ctx) => {
  let pops = 0
  for await (const { play, actor, own } of moreFielders(() => pops > 5)) {
    if (!own?.caughtInAir || own.bag || own.diving || own.throwAt != null || own.at < 3 || own.at - own.form.arrive < 0.8 ||
      poppedCatches(play).length) continue
    const off = own.at
    const again = off + 0.6
    const { x, y, z } = own.point
    const up = Array.from({ length: 19 }, (_, i) => {
      const t = i / 30
      return [off + t, [x + 0.3 * t, y - 0.5 * t, z + 3 * t - 4.9 * t * t], [0.3, -0.5, 3 - 9.8 * t]]
    })
    const popped = structuredClone(play)
    popped.ball = [...play.ball.filter(([t]) => t < off - 1e-6), ...up]
    popped.duration = popped.ball.at(-1)[0]
    popped.catches = popped.catches.filter((c) => c.at <= own.at).map((c) => (c.at === own.at ? { ...c, at: again } : c))
    const man = popped.actors.find((a) => a.id === actor.id)
    man.track = man.track.filter(([t]) => t < off)
    man.track.push([off, poseAt(actor.track, off).position.toArray(), 0], [again, poseAt(actor.track, off).position.toArray(), 0])
    assert.deepEqual(poppedCatches(popped).map((e) => e.at), [off])
    const { timing, events } = review(popped)
    const pose = (t) => playerPose(popped, man, t, timing.contact, events, 27.432)
    const flight = forward(own.form.from)
    for (const t of [off, again]) {
      const { arms, gloveArm, hips } = pose(t)
      assert.ok(arms[gloveArm].hand.distanceTo(ballAt(popped.ball, t)) < 0.05, `play ${play.index}, glove at ${t}`)
      assert.ok(forward(hips).angleTo(flight) * deg < 60, `play ${play.index}, body at ${t}`)
    }
    let last = pose(off - 0.3)
    for (let t = off - 0.3; t <= again; t += 1 / 120) {
      const now = pose(t)
      assert.ok(now.arms[now.gloveArm].hand.distanceTo(last.arms[last.gloveArm].hand) < 0.12, `play ${play.index}, glove jumps at ${t}`)
      last = now
    }
    pops++
  }
  ctx.diagnostic(`${pops} flies popped up`)
  assert.ok(pops > 5)
})

test('a run out, a step back and a step in add up to no spin', () => {
  // Out to one side, then slow steps in, across and back under the ball.
  const track = [[0, [0, 40, 0]]]
  const step = (time, x, y) => {
    const [t, [a, b]] = track.at(-1)
    track.push([t + time, [a + x, b + y, 0]])
  }
  for (let i = 0; i < 12; i++) step(0.1, 0.5, 0.1)
  for (let i = 0; i < 8; i++) step(0.1, 0.05, -0.05)
  for (let i = 0; i < 8; i++) step(0.1, -0.05, -0.05)
  for (let i = 0; i < 8; i++) step(0.1, -0.05, 0.05)
  const home = angle(new V(0, -40, 0))
  const spread = (route) => {
    const all = Array.from({ length: 80 }, (_, i) => course(route, i * 0.05).heading)
    return Math.max(...all) - Math.min(...all)
  }
  const plain = track.map((key) => [...key])
  assert.ok(spread(plain) > 1.2 * Math.PI)
  watchBall(track, home, () => home, 4, null)
  assert.ok(spread(track) < Math.PI)
})

test('a run in after his own throw turns him from the way he threw', () => {
  // Round behind the ball, a stop to take it and throw, then in after the throw.
  const track = [[0, [0, 40, 0]]]
  const run = (seconds, x, y) => {
    for (let i = 0; i < seconds * 10; i++) {
      const [t, [a, b]] = track.at(-1)
      track.push([t + 0.1, [a + x / 10, b + y / 10, 0]])
    }
  }
  run(2, -4, 1)
  run(1, 1, 5)
  run(2, 0, 0)
  run(2, 0.5, -5)
  const home = angle(new V(0, -40, 0))
  const taking = { heading: angle(new V(1, 1, 0)), from: 2.6 }
  const thrown = { heading: home, start: 4, thrown: true }
  watchBall(track, home, () => home, 3, taking, 0, null, { until: 3 }, [thrown])
  const after = Array.from({ length: 28 }, (_, i) => course(track, 4.5 + i * 0.1, 0.45).heading)
  assert.ok(Math.max(...after) - Math.min(...after) < 0.4, 'he turns again after the throw')
})

test('a man who waited for a throw goes off without a spin', () => {
  // Out to a base, slow steps round to the throw, a stop to take it, and off again.
  const track = [[0, [0, 40, 0]]]
  const run = (seconds, x, y) => {
    for (let i = 0; i < seconds * 10; i++) {
      const [t, [a, b]] = track.at(-1)
      track.push([t + 0.1, [a + x / 10, b + y / 10, 0]])
    }
  }
  run(1, 4, 0)
  run(1, 3, 3)
  run(1, 1.3, 0)
  run(1, 0, 0)
  run(2, -3, -3)
  const home = angle(new V(0, -40, 0))
  watchBall(track, home, () => home, 3, { heading: 0.93, from: 2 }, 0, null, { until: 3 })
  const after = Array.from({ length: 30 }, (_, i) => course(track, 2.9 + i * 0.1, 0.45).heading)
  assert.ok(Math.max(...after) - Math.min(...after) < 1.1 * Math.PI, 'he spins round as he sets off')
})
