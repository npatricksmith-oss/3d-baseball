import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { ballAt } from './tracks.js'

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
