import assert from 'node:assert/strict'
import test from 'node:test'
import { wholeGames } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { course, forward, watchBall } from './motion.js'
import { review } from './review.js'
import { angle } from './axes.js'
import { Vector3 as V } from 'three'
import { ballAt, poseAt } from './tracks.js'

const deg = 180 / Math.PI
const games = await wholeGames([1, 2, 71339])

// Every infielder and outfielder on every ball put in play, with his
// heading from the hit until he takes the ball or the play is over.
function* fielders() {
  for (const { park, plays, seed } of games)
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

test('fielders do not turn full circles on their way to the ball', (ctx) => {
  let checked = 0
  const circles = []
  for (const { pose, from, to, who } of fielders()) {
    let lo = Infinity, hi = -Infinity
    for (let t = from; t <= to; t += 0.06) {
      const { hips } = pose(t)
      lo = Math.min(lo, hips)
      hi = Math.max(hi, hips)
    }
    checked++
    if ((hi - lo) * deg >= 330) circles.push(`${who}: ${((hi - lo) * deg).toFixed(0)}`)
  }
  ctx.diagnostic(`${circles.length} full circles by ${checked} fielders: ${circles.join('; ')}`)
  assert.ok(checked > 500)
  // A man who really runs a loop still goes right round. It used to be one in fifty.
  assert.ok(circles.length <= 0.005 * checked, circles.join('\n'))
})

test('a fielder waiting under a high fly faces the ball and stays facing it', (ctx) => {
  let waits = 0
  for (const { play, actor, own, pose, who } of fielders()) {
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
