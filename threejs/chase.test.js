import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGames } from './replay-fixtures.js'
import { RAISE_S, chaseOf } from './chase.js'
import { takesItHimself } from './exchange.js'
import { momentAt, stagedPlay } from './moment.js'
import { bagDistance } from './motion.js'
import { moundHeight } from './mound.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// Every fielder in these games who goes after a runner between two bases with
// the ball, and then throws it (#244).
const chases = []
const games = await wholeGames(Array.from({ length: 24 }, (_, i) => i + 1))
for (const { plays, park } of games)
  for (const [i, recorded] of plays.entries()) {
    if (!recorded.catches?.some((c) => c.throwAt - c.at > 1)) continue
    const play = stagedPlay(recorded, park, plays[i + 1])
    const info = review(play)
    for (const event of info.events) {
      const chase = chaseOf(play, event, park.base)
      // One who takes it to a base himself keeps it in both hands (exchange.js).
      if (chase && !takesItHimself(event)) chases.push({ play, event, chase, park, moment: (t) => momentAt(play, t, info, park) })
    }
  }

test('a man who chases a runner holds the ball up in his bare hand', () => {
  assert.ok(chases.length, 'nobody chased a runner')
  for (const { event, chase, park, moment } of chases) {
    const t = (chase.from + RAISE_S + chase.to) / 2
    const { ball, poseOf } = moment(t)
    const pose = poseOf(event.actor)
    const arm = pose.arms[1 - pose.gloveArm]
    // A pitcher can still be on the mound. He is drawn as high as it holds him (mound.js).
    ball.z -= moundHeight(pose.pelvis.x, pose.pelvis.y, park)
    assert.ok(ball.distanceTo(arm.hand) < 0.01, 'the ball is in his hand')
    assert.ok(arm.hand.z > arm.shoulder.z + 0.1, 'above his shoulder')
    assert.ok(arm.hand.distanceTo(pose.arms[pose.gloveArm].hand) > 0.25, 'away from his glove')
  }
})

test('there is a runner off the bases in front of him', () => {
  for (const { play, event, chase, park } of chases) {
    const spot = poseAt(event.actor.track, chase.from).position
    const run = poseAt(event.actor.track, chase.from + 0.1).position.sub(poseAt(event.actor.track, chase.from - 0.1).position)
    assert.ok(play.actors.some((a) => {
      if (a.fielding) return false
      const him = poseAt(a.track, chase.from).position
      return bagDistance(him, park.base) > 2 && him.sub(spot).dot(run) > 0
    }))
  }
})

test('the ball goes from the raised hand into the throw without a jump', () => {
  const hz = 120
  for (const { play, event, chase, moment } of chases) {
    let before
    for (let t = chase.from - 0.1; t < event.throwAt; t += 1 / hz) {
      const { ball } = moment(t)
      if (before) assert.ok(ball.distanceTo(before) < 45 / hz, `${ball.distanceTo(before) * hz} m/s`)
      before = ball.clone()
    }
    assert.ok(moment(event.throwAt - 0.001).ball.distanceTo(ballAt(play.ball, event.throwAt)) < 0.1)
  }
})
