import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { ballAt } from './tracks.js'
import { fieldingEvents } from './events.js'
import { playerPose } from './defense.js'
import { review } from './review.js'

const { plays } = JSON.parse(readFileSync('public/replay.json'))
const play = (index) => plays.find((p) => p.index === index)
const role = (e) => e.actor.id & 127

test('seed 1 follows the play through the return, relay and the bag', () => {
  assert.deepEqual(
    plays.map((p) => review(p).events.map(role)),
    [[9, 4], [5, 4, 3], [4, 3], [6, 3], [4], [8, 4]],
  )
  const { events, cues } = review(play(9))
  assert.equal(events[1].throwingSide, 1)
  assert.equal(events[2].terminal, true)
  assert.deepEqual(
    cues.slice(-5).map((c) => c.name),
    ['Pickup', 'Throw', 'Receive', 'Relay', 'Receive'],
  )
  const [stop] = review(play(33)).events
  assert.ok(stop.riseAt > stop.at + 1)
  assert.equal(stop.throwAt, undefined)
})

test('the final stretch requires both a recorded out and a reachable throw', () => {
  const p = play(9)
  const { timing, events } = review(p)
  const { actor, at } = events.at(-1)
  const pose = playerPose(p, actor, p.duration, timing.contact, events)
  assert.ok(pose.glove.close > 0.8)
  assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ballAt(p.ball, at)) < 1e-6)

  const single = { ...p, summary: 'Single to third' }
  const safe = review(single)
  assert.equal(safe.cues.at(-1).name, 'Reach')
  assert.equal(playerPose(single, actor, at, timing.contact, safe.events).glove.close, 0)
  const wide = structuredClone(p)
  wide.ball.at(-1)[1][1] += 0.2
  assert.equal(review(wide).cues.at(-1).name, 'Reach')
})

test('the right fielder catches with his right glove and releases left-handed', () => {
  const p = play(7)
  const { timing, events } = review(p)
  const { actor, at, throwAt } = events[0]
  const pose = (t) => playerPose(p, actor, t, timing.contact, events)
  for (const t of [0, at, throwAt]) assert.equal(pose(t).gloveArm, 1)
  assert.ok(pose(at).arms[1].hand.distanceTo(ballAt(p.ball, at)) < 1e-6)
  assert.ok(pose(throwAt).arms[0].hand.distanceTo(ballAt(p.ball, throwAt)) < 1e-6)
})

test('a scoring sacrifice fly is a catch before the return throw', () => {
  const p = { ...play(7), summary: 'Sacrifice fly to right, 1 run scores' }
  assert.deepEqual(review(p).cues.slice(-3).map((c) => c.name), ['Catch', 'Throw', 'Receive'])
})

test('a held ball requires consecutive samples over the same player', () => {
  const actor = {
    fielding: true,
    track: [
      [0, [0, 0, 0]],
      [2, [0, 0, 0]],
    ],
  }
  const ball = [
    [1, [0.02, 0, 1.2]],
    [1.03, [0, 0, 1.2]],
    [1.06, [0.6, 0, 1.2]],
  ]
  assert.deepEqual(fieldingEvents({ actors: [actor], ball }, 0.4), [])
})

test('last-out fly can end at the glove with no held segment', () => {
  const actor = {
    fielding: true,
    track: [
      [0, [0, 0, 0]],
      [2, [0, 0, 0]],
    ],
  }
  const ball = [
    [1, [1, 0, 1.9], [-5, 0, -2]],
    [1.12, [0.4, 0, 1.66], [-5, 0, -2]],
  ]
  const rally = { actors: [actor], ball }
  const [caught] = fieldingEvents({ ...rally, summary: 'Fly out to right' }, 0.4)
  assert.equal(caught.terminal, true)
  assert.equal(caught.at, 1.12)
  assert.deepEqual(fieldingEvents({ ...rally, summary: 'Foul' }, 0.4), [])
  assert.deepEqual(fieldingEvents({ ...rally, summary: 'Home run' }, 0.4), [])
})

for (const p of plays) {
  test('glove, release hand and repeatable relay on play ' + p.index, () => {
    const { timing, events } = review(p)
    for (const event of events) {
      const { actor, at, throwAt } = event
      const pose = (t) => playerPose(p, actor, t, timing.contact, events)
      const field = pose(at)
      const glove = field.arms[field.gloveArm].hand
      const ball = ballAt(p.ball, at)
      if (event.reachOnly) {
        assert.ok(glove.distanceTo(ball) > 0.8)
        assert.equal(field.glove.close, 0)
        continue
      }
      // A ground ball sits in the lower web, just above the turf.
      assert.ok(Math.hypot(ball.x - glove.x, ball.y - glove.y) < 1e-6)
      assert.ok(Math.abs(ball.z - glove.z) < 0.1)
      assert.ok(pose(at + 0.085).glove.close > 0.8)
      if (throwAt != null) {
        const thrower = pose(throwAt)
        const arm = thrower.arms[1 - field.gloveArm]
        assert.ok(arm.hand.distanceTo(ballAt(p.ball, throwAt)) < 1e-6)
        assert.ok(p.ball.some(([t]) => t === throwAt))
        assert.ok(pose(throwAt + 0.205).arms[1 - field.gloveArm].hand.z < thrower.neck.z)
      }
      assert.deepEqual(pose(at), field)
    }
  })
}

test('the sliding stop keeps a closed pocket on the low hold and rises once', () => {
  const p = play(33)
  const { timing, events } = review(p)
  const [{ actor, heldAt, riseAt }] = events
  const poseAt = (t) => playerPose(p, actor, t, timing.contact, events)
  const pocket = (pose) => pose.arms[pose.gloveArm].hand
  for (const t of [heldAt + 0.29, riseAt - 0.31, riseAt + 0.24]) {
    const pose = poseAt(t)
    assert.ok(pose.glove.close > 0.6)
    assert.ok(pocket(pose).distanceTo(ballAt(p.ball, t)) < 0.035)
  }
  const low = poseAt(heldAt + 0.4)
  assert.ok(low.pelvis.z < 0.34)
  assert.ok(low.arms[1 - low.gloveArm].hand.z < 0.15)
  assert.ok(poseAt(riseAt + 0.24).pelvis.z > 0.8)
  assert.deepEqual(poseAt(heldAt + 0.4), low)
})

test('a low line out and a sliding pickup have different review cues', () => {
  const p = play(33)
  const liner = review({ ...p, summary: 'Line out to second' })
  assert.equal(liner.cues.at(-1).name, 'Catch')
  assert.equal(review(p).cues.at(-1).name, 'Pickup')
})
