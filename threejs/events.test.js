import { exportReplay, relayPlay } from './replay-fixtures.js'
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

const relay = relayPlay()
const stretch = exportReplay(108).plays.find((p) => p.index === 3)

test('the default reel and a 5-4-3 follow the ball through the return, relay and the bag', () => {
  assert.deepEqual(
    plays.map((p) => review(p).events.map(role)),
    [[9, 4], [5, 3], [9], [7, 6], [3], [4]],
  )
  const { events, cues } = review(relay)
  assert.deepEqual(events.map(role), [5, 4, 3])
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
  const p = exportReplay(11).plays.find((p) => p.index === 38)
  const { timing, events } = review(p)
  const { actor, at } = events.at(-1)
  const pose = playerPose(p, actor, p.duration, timing.contact, events)
  assert.ok(pose.glove.close > 0.8)
  assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ballAt(p.ball, at)) < 1e-6)

  const single = { ...p, catches: undefined, summary: 'Single to short' }
  const safe = review(single)
  assert.equal(safe.cues.at(-1).name, 'Reach')
  assert.equal(playerPose(single, actor, at, timing.contact, safe.events).glove.close, 0)
  const wide = structuredClone(p)
  delete wide.catches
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
  const p = { ...play(7), catches: undefined, summary: 'Sacrifice fly to right, 1 run scores' }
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

for (const p of [...plays, relay]) {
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
  const liner = review({ ...p, catches: undefined, summary: 'Line out to second' })
  assert.equal(liner.cues.at(-1).name, 'Catch')
  assert.equal(review(p).cues.at(-1).name, 'Pickup')
})

test('a left-handed first baseman keeps his right glove throughout a 3-6-3', () => {
  const p = structuredClone(relay)
  const [pickup, pivot, receive] = p.catches
  const first = p.actors.find((a) => a.id === receive.id)
  assert.equal(first.throwingSide, -1) // A non-throwing receiver in the original reel.
  const third = p.actors.find((a) => a.id === pickup.id)
  // Mirror the 5-4-3 pickup and feed across the diamond, keeping the
  // original return throw and the left-handed receiver's roster entry.
  const short = p.actors.find((a) => a.fielding && (a.id & 127) === 6)
  short.track = p.actors.find((a) => a.id === pivot.id).track
  const approach = third.track.filter(([t]) => t <= pickup.throwAt)
  for (const [, pos] of approach) pos[0] *= -1
  for (const [t, pos, velocity] of p.ball) {
    if (t > pivot.at) break
    pos[0] *= -1
    velocity[0] *= -1
  }
  first.track = approach.concat(first.track.filter(([t]) => t > pivot.at))
  pickup.id = first.id
  pivot.id = short.id
  const { timing, events } = review(p)
  assert.deepEqual(events.map(role), [3, 6, 3])
  for (const t of [0, pickup.at, events[0].throwAt, pivot.at, receive.at]) {
    const pose = playerPose(p, first, t, timing.contact, events)
    assert.equal(pose.gloveArm, 1)
    if (t === receive.at || t === events[0].throwAt) {
      const arm = t === receive.at ? 1 : 0
      assert.ok(pose.arms[arm].hand.distanceTo(ballAt(p.ball, t)) < 1e-6)
    }
  }
})

test('a 3-1 groundout goes to the recorded pitcher even with another defender nearer', () => {
  const p = structuredClone(stretch)
  const first = p.actors.find((a) => a.id === p.catches[1].id)
  const pitcher = p.actors.find((a) => a.fielding && (a.id & 127) === 1)
  pitcher.track = first.track
  // Leave a closer decoy on the bag and put the first baseman on the pickup.
  const decoy = p.actors.find((a) => a.fielding && (a.id & 127) === 6)
  const d = 27.432 / Math.SQRT2
  decoy.track = [[0, [d, d, 0]], [5, [d, d, 0]]]
  first.track = p.actors.find((a) => a.id === p.catches[0].id).track
  p.catches[0].id = first.id
  p.catches[1].id = pitcher.id
  const at = p.catches[1].at
  p.ball = p.ball.filter(([t]) => t <= at)
  p.summary = ''
  const { events, cues, timing } = review(p)
  assert.deepEqual(events.map(role), [3, 1])
  assert.equal(cues.at(-1).name, 'Receive')
  assert.equal(events[1].base, 1)
  assert.ok(playerPose(p, pitcher, at + 0.09, timing.contact, events).glove.close > 0.8)
})

test('recorded stretches at first meet the ball before the first held sample', () => {
  assert.equal(stretch.catches[1].base, 1)
  assert.notEqual(stretch.catches[1].at, stretch.ball.at(-1)[0])
  let longest = 0
  for (const p of [...plays, stretch]) {
    const catchAtFirst = p.catches[1]
    if (catchAtFirst?.base !== 1 || catchAtFirst.at === p.ball.at(-1)[0]) continue
    const { events, timing } = review(p)
    const e = events[1]
    assert.equal(e.at, catchAtFirst.at)
    if (p === stretch) assert.ok(e.stretchDistance > 1.8)
    assert.ok(e.heldAt > e.at)
    longest = Math.max(longest, e.stretchDistance)
    const legacy = review({ ...p, catches: undefined })
    assert.equal(legacy.events[1].at, e.at)
    const pose = playerPose(p, e.actor, e.at, timing.contact, events)
    assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ballAt(p.ball, e.at)) < 1e-6)
  }
  assert.ok(longest > 1.8, 'the reel must include a long stretch followed by a hold')
})

test('old reels measure the stretch from first with the receiver behind the bag', () => {
  const p = structuredClone(relay)
  const first = p.actors.find((a) => a.id === p.catches.at(-1).id)
  delete p.catches
  const d = 27.432 / Math.SQRT2
  first.track = [[0, [d, d - 0.25, 0]], [5, [d, d - 0.25, 0]]]
  const end = p.ball.at(-1)
  end[1] = [d, d + 2, 1.2]
  const { events, cues } = review(p)
  assert.equal(cues.at(-1).name, 'Receive')
  assert.equal(events.at(-1).stretchDistance, 2)
  const late = structuredClone(p)
  late.actors.find((a) => a.id === first.id).track = [
    [end[0] - 0.25, [d, d - 1, 0]], [end[0] - 0.1, [d, d - 0.25, 0]],
  ]
  assert.equal(review(late).cues.at(-1).name, 'Reach')
  end[1][2] = 2
  assert.equal(review(p).cues.at(-1).name, 'Reach')
  end[1] = [d, d + 2.11, 1.2]
  assert.equal(review(p).cues.at(-1).name, 'Reach')
})

test('an inning-ending fly uses the full ordinary catch radius and height', () => {
  const p = structuredClone(play(7))
  const { id, at } = p.catches[0]
  delete p.catches
  p.ball = p.ball.filter(([t]) => t <= at)
  const actor = p.actors.find((a) => a.id === id)
  actor.track = [[0, [44, 94, 0]], [at, [44, 94, 0]]]
  for (const [dx, z, caught] of [[0.9, 1.2, true], [1, 2.4, true], [1.01, 1.2, false], [0.9, 2.41, false]]) {
    p.ball.at(-1)[1] = [44 + dx, 94, z]
    const { cues } = review(p)
    assert.equal(cues.at(-1).name === 'Catch', caught)
  }
})

test('an empty possession record overrides an apparent hold or out in the tracks', () => {
  assert.deepEqual(review({ ...play(7), catches: [] }).events, [])
})

test('a release identifies the glove for later catches without roster data', () => {
  const p = structuredClone(play(7))
  const [catcher, receiver] = p.catches
  const actor = p.actors.find((a) => a.id === catcher.id)
  delete actor.throwingSide
  receiver.id = actor.id
  const { events } = review(p)
  assert.deepEqual(events.map((e) => e.throwingSide), [-1, -1])
})
