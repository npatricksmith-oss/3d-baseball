import { firstWith, staysDown } from './movement-fixtures.js'
import { exportReplay, reel } from './pool-games.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { ballAt } from './tracks.js'
import { fieldingEvents } from './events.js'
import { playerPose } from './defense.js'
import { fieldingAt } from './tags.js'
import { STATURE, profile } from './profiles.js'
import { review } from './review.js'

const { plays } = reel()
const role = (e) => e.actor.id & 127
const sample = [...plays, ...[11, 97, 108].flatMap((seed) => exportReplay(seed).plays)]
const actorFor = (p, c) => p.actors.find((a) => a.id === c.id)

function matching(label, predicate) {
  const matches = sample.filter((p) => predicate(p.catches, p))
  assert.ok(matches.length, 'the sample must contain ' + label)
  return matches
}

// Pick cases from the recorded possessions, independently of the viewer.
const relays = firstWith('a 5-4-3 relay', ({ catches: c }) =>
  c?.length === 3 && c.map((e) => e.id & 127).join() === '5,4,3' &&
  c[0].throwAt != null && c[1].throwAt != null && c[1].base === 2 && c[2].base === 1)
const caughtAndReturned = (c) => c?.length === 2 && c[0].caughtInAir && c[0].throwAt != null
const flies = matching('a caught fly and return', caughtAndReturned)
// Not a ball that he knocked down with his dive and then picks up as he gets up:
// that one he holds for a moment only (fielder-dive.test.js).
const stops = firstWith('a sliding pickup', (p) =>
  p.catches[0]?.diving && !p.catches[0].caughtInAir && !p.missedDives?.length && staysDown(review(p).events[0]))
const d = 27.432 / Math.SQRT2
const heldAtFirst = (c, p) => c?.length === 2 && c[1].base === 1 && c[1].at < p.ball.at(-1)[0]
const stretches = [
  ...matching('a catch at first followed by a hold', heldAtFirst),
  ...firstWith('a long stretch at first followed by a hold', (p) => {
    if (!heldAtFirst(p.catches, p)) return false
    const { x, y } = ballAt(p.ball, p.catches[1].at)
    return Math.hypot(x - d, y - d) > 1.8
  }),
]

test('the reel and relays follow the recorded fielders, releases and receptions', () => {
  assert.ok(plays.length)
  for (const p of sample) {
    const { events } = review(p)
    assert.deepEqual(events.map((e) => e.actor.id), p.catches.map((c) => c.id))
    for (const [i, e] of events.entries()) {
      const c = p.catches[i]
      assert.equal(e.at, c.at)
      assert.equal(e.base, c.base)
      assert.equal(e.throwAt != null, c.throwAt != null)
      assert.equal(e.terminal, c.at === p.ball.at(-1)[0])
      assert.equal(e.throwingSide, actorFor(p, c).throwingSide)
    }
  }
  for (const p of relays) {
    const { events, cues } = review(p)
    assert.deepEqual(events.map(role), [5, 4, 3])
    assert.deepEqual(
      cues.filter((c) => ['Pickup', 'Throw', 'Receive', 'Relay'].includes(c.name)).map((c) => c.name),
      ['Pickup', 'Throw', 'Receive', 'Relay', 'Receive'],
    )
  }
})

test('the final stretch requires both a recorded out and a reachable throw', () => {
  const terminal = firstWith('a long final throw to first', (p) => {
    const last = p.catches?.at(-1)
    if (last?.base !== 1 || last.at !== p.ball.at(-1)[0] || !/ground out/i.test(p.summary)) return false
    const { x, y } = ballAt(p.ball, last.at)
    return Math.hypot(x - d, y - d) > 1.8
  })
  for (const p of terminal) {
    const { timing, events } = review(p)
    const { actor, at } = events.at(-1)
    const caught = playerPose(p, actor, at, timing.contact, events)
    assert.ok(caught.arms[caught.gloveArm].hand.distanceTo(ballAt(p.ball, at)) < 1e-6)
    // The recording ends at the catch. During the step off first the
    // ball follows the glove, which can leave that last world position.
    const { pose, ball } = fieldingAt(p, events, p.duration, timing.contact)
    assert.ok(pose.glove.close > 0.8)
    assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ball) < 1e-6)

    const single = { ...p, catches: undefined, summary: 'Single to short' }
    const safe = review(single)
    // The coach at third can have a sign of his own to give after it.
    const lastPlay = ({ cues }) => cues.filter((c) => !c.name.startsWith('Coach')).at(-1).name
    assert.equal(lastPlay(safe), 'Reach')
    assert.equal(playerPose(single, actor, at, timing.contact, safe.events).glove.close, 0)
    const wide = structuredClone(p)
    delete wide.catches
    // Move the throw beyond the set receiver's 2.1 m reach, in its original direction.
    const point = wide.ball.at(-1)[1]
    const scale = 2.25 / Math.hypot(point[0] - d, point[1] - d)
    for (const axis of [0, 1]) point[axis] = d + (point[axis] - d) * scale
    assert.equal(lastPlay(review(wide)), 'Reach')
  }
})

test('a left-handed fielder catches with his right glove and releases left-handed', () => {
  const left = firstWith('a fly to a left-handed fielder who throws it back', (p) =>
    caughtAndReturned(p.catches) && actorFor(p, p.catches[0]).throwingSide === -1)
  for (const p of left) {
    const { timing, events } = review(p)
    const { actor, at, throwAt } = events[0]
    const pose = (t) => playerPose(p, actor, t, timing.contact, events)
    for (const t of [0, at, throwAt]) assert.equal(pose(t).gloveArm, 1)
    assert.ok(pose(at).arms[1].hand.distanceTo(ballAt(p.ball, at)) < 1e-6)
    assert.ok(pose(throwAt).arms[0].hand.distanceTo(ballAt(p.ball, throwAt)) < 1e-6)
  }
})

test('a scoring sacrifice fly is a catch before the return throw', () => {
  for (const source of flies) {
    const p = { ...source, catches: undefined, summary: 'Sacrifice fly to right, 1 run scores' }
    assert.deepEqual(review(p).cues.slice(-3).map((c) => c.name), ['Catch', 'Throw', 'Receive'])
  }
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

for (const p of [...plays, ...relays]) {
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

test('a man who dives for a pickup lies on the ball in a closed glove, then gets up once', () => {
  for (const p of stops) {
    const { timing, events } = review(p)
    const [{ actor, heldAt, riseAt, throwAt }] = events
    const at = (t) => playerPose(p, actor, t, timing.contact, events)
    for (const t of [heldAt + 0.1, heldAt + 0.3, riseAt - 0.31, riseAt + 0.05]) {
      if (t >= throwAt - 0.5) continue
      const { pose, ball } = fieldingAt(p, events, t, timing.contact)
      assert.ok(pose.glove.close > 0.6)
      assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ball) < 0.035)
    }
    const low = at(heldAt + 0.2)
    assert.ok(low.pelvis.z < 0.34)
    assert.ok(low.neck.z < 0.55)
    assert.ok(low.arms[1 - low.gloveArm].hand.z < 0.15)
    // Once he starts to rise he does not go down again.
    let belt = 0
    for (let t = heldAt + 0.45; t < riseAt; t += 1 / 30) {
      const { z } = at(t).pelvis
      assert.ok(z > belt - 0.03, `down again at ${t.toFixed(2)} s`)
      belt = Math.max(belt, z)
    }
    assert.ok(at(riseAt + 0.24).pelvis.z > 0.7)
    assert.deepEqual(at(heldAt + 0.2), low)
  }
})

test('a low line out and a sliding pickup have different review cues', () => {
  for (const p of stops) {
    const liner = review({ ...p, catches: undefined, summary: 'Line out to second' })
    assert.equal(liner.cues.find((c) => c.t === liner.events[0].at).name, 'Catch')
    assert.equal(review(p).cues.find((c) => c.t === p.catches[0].at).name, 'Pickup')
  }
})

test('a left-handed first baseman keeps his right glove throughout a 3-6-3', () => {
  for (const relay of relays) {
    const p = structuredClone(relay)
    const [pickup, pivot, receive] = p.catches
    const first = p.actors.find((a) => a.id === receive.id)
    first.throwingSide = -1
    const third = p.actors.find((a) => a.id === pickup.id)
    // Mirror the 5-4-3 pickup and feed across the diamond, keeping the
    // original return throw. Give the receiver a left-handed roster entry.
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
  }
})

test('a 3-1 groundout goes to the recorded pitcher even with another defender nearer', () => {
  // Not where the pitcher took it at the bag himself: that is such a play already.
  for (const stretch of stretches.filter((p) => (p.catches[1].id & 127) !== 1)) {
    const p = structuredClone(stretch)
    const first = p.actors.find((a) => a.id === p.catches[1].id)
    const pitcher = p.actors.find((a) => a.fielding && (a.id & 127) === 1)
    // The man who picks it up can be the pitcher himself.
    const pickup = p.actors.find((a) => a.id === p.catches[0].id).track
    pitcher.track = first.track
    // Leave a closer decoy on the bag and put the first baseman on the pickup.
    const decoy = p.actors.find((a) => a.fielding && (a.id & 127) === 6)
    decoy.track = [[0, [d, d, 0]], [5, [d, d, 0]]]
    first.track = pickup
    p.catches[0].id = first.id
    p.catches[1].id = pitcher.id
    const at = p.catches[1].at
    p.ball = p.ball.filter(([t]) => t <= at)
    p.summary = ''
    const { events, cues, timing } = review(p)
    assert.deepEqual(events.map(role), [3, 1])
    // A coach can still give a runner a sign after the catch.
    assert.equal(cues.filter((cue) => cue.name !== 'Coach').at(-1).name, 'Receive')
    assert.equal(events[1].base, 1)
    assert.ok(playerPose(p, pitcher, at + 0.09, timing.contact, events).glove.close > 0.8)
  }
})

test('recorded stretches at first meet the ball before the first held sample', () => {
  let longest = 0
  for (const p of stretches) {
    const catchAtFirst = p.catches[1]
    const { events, timing } = review(p)
    const e = events[1]
    assert.equal(e.at, catchAtFirst.at)
    assert.ok(e.heldAt > e.at)
    longest = Math.max(longest, e.stretchDistance)
    const legacy = review({ ...p, catches: undefined })
    assert.equal(legacy.events[1].at, e.at)
    const pose = playerPose(p, e.actor, e.at, timing.contact, events)
    assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ballAt(p.ball, e.at)) < 1e-6)
  }
  assert.ok(longest > 1.8, 'the reel must include a long stretch followed by a hold')
})

test('the shortest and the tallest men get the glove to every throw at first', () => {
  for (const stature of STATURE) for (const p of stretches) {
    const actors = p.actors.map((a) => a.fielding ? { ...a, physique: { stature } } : a)
    const { events, timing } = review({ ...p, actors })
    const e = events[1]
    assert.equal(profile(e.actor).stature, stature)
    const pose = playerPose({ ...p, actors }, e.actor, e.at, timing.contact, events)
    const gap = pose.arms[pose.gloveArm].hand.distanceTo(ballAt(p.ball, e.at))
    // The game gives everyone the same reach: the shortest man lacks a little of the longest
    // stretch (4.5 cm at 2.05 m), and the ball is still inside the open glove.
    assert.ok(gap < 0.05, `play ${p.index}, stature ${stature}: glove ${gap.toFixed(3)} m from the ball`)
  }
})

test('old reels measure the stretch from first with the receiver behind the bag', () => {
  for (const relay of relays) {
    const p = structuredClone(relay)
    const first = p.actors.find((a) => a.id === p.catches.at(-1).id)
    delete p.catches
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
  }
})

test('an inning-ending fly uses the full ordinary catch radius and height', () => {
  for (const source of flies) {
    const p = structuredClone(source)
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
  }
})

test('an empty possession record overrides an apparent hold or out in the tracks', () => {
  for (const p of flies) assert.deepEqual(review({ ...p, catches: [] }).events, [])
})

test('a release identifies the glove for later catches without roster data', () => {
  for (const source of flies) {
    const p = structuredClone(source)
    const [catcher, receiver] = p.catches
    const actor = p.actors.find((a) => a.id === catcher.id)
    const side = actor.throwingSide
    delete actor.throwingSide
    receiver.id = actor.id
    const { events } = review(p)
    assert.deepEqual(events.map((e) => e.throwingSide), [side, side])
  }
})
