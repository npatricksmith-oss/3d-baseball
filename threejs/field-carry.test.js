import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { ballAt, poseAt } from './tracks.js'

test('fielders present the web, give with the catch and recover the glove after throwing', ctx => {
  const { park, plays } = wholeGame(3)
  let high = 0, throws = 0
  for (const play of plays) {
    const { events, timing } = review(play)
    if (!timing) continue
    for (const e of events) {
      const { actor, at, throwAt } = e
      if ((actor.id & 127) <= 2 || e.receive || e.diving || e.tags?.length || e.reachOnly) continue
      const sample = t => playerPose(play, actor, t, timing.contact, events, park.base)
      const relative = pose => pose.arms[pose.gloveArm].hand.clone().sub(pose.neck)
      if (!e.bag && !e.riseAt && e.height > 1.5 && (throwAt == null || throwAt - at > 0.4)) {
        const start = relative(sample(at - 0.4))
        assert.ok(start.z > -0.24, 'present the glove above the waist before reaching')
        const contact = fieldingAt(play, events, at, timing.contact, park.base)
        assert.equal(contact.actor, actor)
        assert.ok(contact.ball.distanceTo(e.point) < 1e-6)
        const taken = fieldingAt(play, events, at + 0.1, timing.contact, park.base)
        assert.ok(taken.pose.glove.close > 0.8)
        assert.ok(relative(taken.pose).distanceTo(relative(contact.pose)) > 0.025)
        assert.ok(taken.ball.distanceTo(taken.pose.arms[taken.pose.gloveArm].hand) < 1e-6)
        assert.deepEqual(relative(sample(at - 0.4)), start)
        high++
      }
      if (throwAt == null || throwAt - at < 0.55 || e.bag) continue
      const target = ballAt(play.ball, throwAt)
      if (target.z < 1.25) continue
      const release = sample(throwAt)
      assert.ok(release.arms[1 - release.gloveArm].hand.distanceTo(target) < 1e-6)
      assert.ok(relative(release).z - relative(sample(throwAt + 0.24)).z > 0.12,
        'the tucked glove falls as the throwing arm follows through')
      throws++
    }
  }
  assert.ok(high && throws, 'need both high catches and overhand returns')
  ctx.diagnostic(`${high} high catches and ${throws} overhand returns`)
})

test('on set throws the belt leads the chest and the hand accelerates through release', ctx => {
  const { park, plays } = wholeGame(3)
  let throws = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    for (const e of events) {
      const { actor, throwAt } = e
      if (throwAt == null || throwAt - e.at < 0.62 || (actor.id & 127) <= 2 ||
          e.bag || e.touches?.length || e.tags?.length || e.diving || e.riseAt || e.receive) continue
      const release = ballAt(play.ball, throwAt)
      if (release.z < 1.25) continue
      const root = dt => poseAt(actor.track, throwAt + dt).position
      if (root(-0.1).distanceTo(root(0.1)) > 0.15) continue
      const poses = Array.from({ length: 29 }, (_, i) =>
        playerPose(play, actor, throwAt + (i - 28) * 0.005, timing.contact, events, park.base))
      const hand = pose => pose.arms[1 - pose.gloveArm].hand
      const peak = delta => {
        const velocities = poses.slice(1).map((p, i) => delta(p, poses[i]))
        return velocities.indexOf(Math.max(...velocities))
      }
      const hips = peak((a, b) => Math.abs(a.hips - b.hips))
      const chest = peak((a, b) => Math.abs(a.chest - b.chest))
      const whip = peak((a, b) => hand(a).distanceTo(hand(b)))
      assert.ok(hips < chest && chest < whip, 'peak rotation must precede the final arm drive')
      assert.ok(hand(poses.at(-1)).distanceTo(release) < 1e-6)
      throws++
    }
  }
  assert.ok(throws, 'no planted overhand throws')
  ctx.diagnostic(`${throws} planted overhand throws`)
})
