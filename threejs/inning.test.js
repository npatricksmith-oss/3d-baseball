import { playerPose } from './defense.js'
import { inning } from './inning-fixture.js'
import { framing, shotAt } from './camera.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'
import { scoreboard } from './scoreboard.js'
import { fieldingAt } from './tags.js'
import assert from 'node:assert/strict'
import test from 'node:test'
import { advancePitch, breakLength, destination } from './inning.js'

const plays = [1, 1, 2, 257, 257].map((batter) => ({ batter, duration: 1 }))

test('pitch clock holds the result longer between hitters and stops after the last pitch', () => {
  assert.equal(advancePitch(plays, 0, 0.9), 'play')
  assert.equal(advancePitch(plays, 0, 1), 'hold')
  assert.equal(advancePitch(plays, 0, 2), 'next')
  assert.equal(advancePitch(plays, 1, 2), 'hold')
  assert.equal(advancePitch(plays, 1, 3.5), 'next')
  assert.equal(breakLength(plays, 2), breakLength(plays, 1))
  assert.equal(advancePitch(plays, 4, 1), 'stop')
  assert.equal(advancePitch(plays, 4, 100), 'stop')
})

test('at every speed a long frame advances only one pitch and never skips a batter', () => {
  for (const rate of [0.25, 0.5, 1, 2]) {
    const seen = [0]
    let elapsed = -2.4
    for (let frame = 0; frame < 1000; frame++) {
      elapsed += rate * (frame === 10 ? 30 : 0.25)
      const action = advancePitch(plays, seen.at(-1), elapsed)
      if (action === 'stop') break
      if (action === 'next') {
        seen.push(destination(plays, seen.at(-1), 'next'))
        elapsed = -2.4
      }
    }
    assert.deepEqual(seen, [0, 1, 2, 3, 4])
  }
})

test('batter jumps land on first pitches in either direction, including across halves', () => {
  assert.deepEqual(plays.map((_, i) => destination(plays, i, 'nextBatter')), [2, 2, 3, -1, -1])
  assert.deepEqual(plays.map((_, i) => destination(plays, i, 'previousBatter')), [-1, -1, 0, 2, 2])
  assert.equal(destination(plays, 2, 'previous'), 1)
  assert.equal(destination(plays, 2, 'next'), 3)
})

test('seed 23 shows misses, takes and a hit batter without a false contact or catch', () => {
  const plays = inning(23)
  for (const call of ['SwingingStrike', 'CalledStrike', 'Ball', 'HitByPitch']) {
    const play = plays.find((p) => p.pitch.call === call)
    const { timing, batting, events, cues, ballEnd } = review(play)
    assert.equal(timing, null)
    assert.ok(batting.finish <= play.duration)
    assert.ok(cues.some((c) => c.name === (call === 'SwingingStrike' ? 'Swing' : 'Take')))
    assert.ok(ballEnd > 0 && ballEnd <= play.ball.at(-1)[0])
    assert.equal(shotAt('broadcast', play.duration, timing, events).mode, 'duel')
    if (call === 'HitByPitch') {
      assert.equal(play.pitch.hitBatter, true)
      assert.equal(events.length, 0)
      assert.equal(play.pitch.after.bases[0], play.batter)
    } else {
      assert.equal(events[0].actor.id & 127, 2)
      assert.equal(events[0].at, ballEnd)
      assert.ok(events[0].terminal)
    }
  }
})

test('a steal replaces free flight at the catch and preserves the throw to second', () => {
  const play = inning(150)[21]
  const { events, cues, ballEnd } = review(play)
  const [catcher, receiver] = events
  assert.equal(play.pitch.after.bases[1], play.pitch.before.bases[0])
  assert.match(play.summary, /stole second/)
  assert.equal(ballEnd, Infinity)
  assert.deepEqual(cues.slice(-4).map((c) => c.name), ['Catch', 'Throw', 'Receive', 'Tag'])
  const tag = checkTag(play, receiver, play.pitch.before.bases[0])
  assert.ok(Math.abs(tag - 2.9574) < 0.0001)
  assert.ok(play.ball.every(([t], i) => !i || t > play.ball[i - 1][0]))
  const exchange = play.ball.filter(([t]) => t >= catcher.at && t <= catcher.throwAt)
  assert.deepEqual(exchange.map(([t]) => t), [catcher.at, catcher.throwAt])
  // The steal begins at plate crossing (bb_physics::zone::Y_JUDGE).
  assert.ok(Math.abs(ballAt(play.ball, catcher.at).y - 0.2159) < 1e-5)
  assert.ok(receiver.point.y > 38)
})

function checkTag(play, event, runnerId) {
  const { events, cues, timing } = review(play)
  const [tag] = event.tags
  assert.equal(tag.runner, runnerId)
  assert.ok(cues.some((c) => c.name === 'Tag' && c.t === tag.at))
  const at = (t) => {
    const move = fieldingAt(play, events, t, timing?.contact ?? events[0].at)
    const { pose } = move
    assert.equal(move.actor, event.actor)
    assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(move.ball) < 0.001)
    if (t === tag.at) assert.ok(pose.glove.close > 0.8)
    return move.ball
  }
  const runner = play.actors.find((a) => a.id === runnerId)
  const point = at(tag.at)
  assert.ok(point.clone().setZ(0).distanceTo(poseAt(runner.track, tag.at).position) < 0.24)
  assert.ok(point.distanceTo(event.point) > 0.25)
  for (let t = Math.max(event.at, tag.at - 0.28) + 1 / 60; t < tag.at; t += 1 / 60)
    at(t)
  assert.ok(at(event.at).distanceTo(event.point) < 0.001)
  assert.deepEqual(at(tag.at), point)
  return tag.at
}

// Sample the same ball the scene draws, including both sides of each tag
// and the return to recorded flight. At 5 ms, 10 cm allows a 20 m/s arm.
function checkPossession(play, events, contact, event) {
  const at = (t) => fieldingAt(play, events, t, contact)
  const end = event.throwAt ?? play.duration
  assert.equal(at(event.at - 0.0001)?.ball, undefined)
  let previous = event.point
  for (let t = event.at; t < end; t += 0.005) {
    const move = at(t)
    const ball = move?.ball ?? ballAt(play.ball, t)
    const step = ball.distanceTo(previous)
    assert.ok(step < 0.1, `play ${play.index} at ${t}s moved ${step} m`)
    assert.equal(move?.actor.id, event.actor.id)
    if (t === event.at) assert.ok(step < 0.001)
    assert.ok(move.pose.arms.some((arm) => arm.hand.distanceTo(ball) < 0.001))
    previous = ball
  }
  if (event.throwAt == null) {
    assert.ok(previous.distanceTo(at(end).ball) < 0.1)
    return
  }
  const release = ballAt(play.ball, end)
  assert.ok(previous.distanceTo(release) < 0.1)
  const { pose, ball } = at(end - 0.0001)
  assert.ok(ball.distanceTo(pose.arms[1 - pose.gloveArm].hand) < 0.001)
  assert.ok(ball.distanceTo(release) < 0.01)
  assert.equal(at(end)?.ball, undefined)
}

for (const [seed, number] of [[1, 2], [9, 2], [7, 1], [103, 1], [201, 3], [201, 4], [219, 1]]) {
  test(`smooth pickups, tags and throws in seed ${seed}, inning ${number}`, () => {
    let tags = 0
    for (const play of inning(seed, number)) {
      const { events, timing, ballEnd } = review(play)
      for (const event of events) {
        if (event.reachOnly || event.at >= ballEnd) continue
        tags += event.tags.length
        checkPossession(play, events, timing?.contact ?? events[0].at, event)
      }
    }
    assert.ok(tags > 0)
  })
}

test('the catcher carries the ball from glove to throwing hand until release', () => {
  const play = inning(219)[16]
  const { events } = review(play)
  const { at, throwAt } = events[0]
  const exchange = (t) => fieldingAt(play, events, t, at)
  assert.equal(exchange(at - 0.001)?.ball, undefined)
  const { pose, ball } = exchange(0.618)
  assert.ok(ball.distanceTo(pose.arms[pose.gloveArm].hand) < 0.001)
  let previous = exchange(at).ball
  for (let t = at; t < throwAt; t += 0.005) {
    const { pose, ball } = exchange(t)
    assert.ok(pose.arms.some((arm) => ball.distanceTo(arm.hand) < 0.001))
    assert.ok(ball.distanceTo(previous) < 0.1)
    previous = ball
  }
  const last = exchange(throwAt - 0.0001)
  assert.ok(last.ball.distanceTo(last.pose.arms[1 - last.pose.gloveArm].hand) < 0.001)
  assert.ok(last.ball.distanceTo(ballAt(play.ball, throwAt)) < 0.01)
  assert.equal(exchange(throwAt), null)
})

test('Broadcast follows a strikeout and caught stealing through the tag and on reverse seeks', () => {
  const play = inning(219)[16]
  const { events, timing } = review(play)
  const [catcher, receiver] = events
  const shot = (t) => shotAt('broadcast', t, timing, events)
  assert.equal(timing, null)
  assert.equal(play.pitch.after.outs - play.pitch.before.outs, 2)
  assert.match(play.summary, /Strikeout swinging.*caught stealing/)
  assert.deepEqual(shot(catcher.throwAt), { mode: 'fielder', index: 0 })
  assert.deepEqual(shot(receiver.at), { mode: 'fielder', index: 1 })
  const runner = play.actors.find((a) => a.id === play.pitch.before.bases[0])
  const tag = checkTag(play, receiver, runner.id)
  assert.equal(tag, runner.track.at(-2)[0])
  const ball = (t) => fieldingAt(play, events, t, catcher.at).ball
  assert.ok(ball((tag + receiver.at) / 2).distanceTo(receiver.point) > 0.1)
  assert.deepEqual(ball(play.duration), ball(tag))
  assert.ok(tag > receiver.at)
  assert.deepEqual(shot(tag), shot(receiver.at))
  assert.deepEqual(shot(play.duration), shot(receiver.at))
  assert.equal(shot(catcher.at - 0.01).mode, 'duel')
  assert.equal(shotAt('duel', tag, timing, events).mode, 'duel')
})

test('Game view leaves the box for a steal and Follow ball tracks the tagging glove', () => {
  const play = inning(219)[16]
  const { events, timing } = review(play)
  const [catcher, receiver] = events
  const tag = receiver.tags[0].at
  const game = (t) => shotAt('game', t, timing, events)
  assert.deepEqual(game(catcher.throwAt), { mode: 'fielder', index: 0 })
  assert.deepEqual(game(tag), { mode: 'fielder', index: 1 })
  assert.equal(game(catcher.at - 0.01).mode, 'box')
  const { ball } = fieldingAt(play, events, tag, catcher.at)
  const { target } = framing(play, tag, { mode: 'follow' }, 16 / 9, events, { ball })
  assert.deepEqual(target, ball)
  assert.ok(target.distanceTo(ballAt(play.ball, tag)) > 0.1)
})

test('a tag between bases leaves the following throw to first intact', () => {
  const play = inning(1, 2).find((p) => p.index === 55)
  const { events, timing } = review(play)
  const tag = checkTag(play, events[0], play.pitch.before.bases[1])
  assert.deepEqual(shotAt('broadcast', tag, timing, events), { mode: 'fielder', index: 0 })
  assert.ok(tag < events[0].throwAt)
  assert.equal(fieldingAt(play, events, events[0].throwAt, timing.contact), null)
  assert.equal(events[1].base, 1)
})

test('the catcher tags a runner between third and home after a relay', () => {
  const play = inning(103)[13]
  const { events, timing } = review(play)
  assert.equal(events[2].actor.id & 127, 2)
  const tag = checkTag(play, events[2], play.pitch.before.bases[0])
  assert.deepEqual(shotAt('broadcast', tag, timing, events), { mode: 'fielder', index: 2 })
})

test('a rundown tags the runner on the first baseman’s second catch only', () => {
  const play = inning(201, 3).find((p) => p.index === 85)
  const { events, timing } = review(play)
  assert.equal(events[1].actor, events[3].actor)
  assert.equal(events[1].base, 1)
  assert.deepEqual(events.map((e) => e.tags.length), [0, 0, 0, 1])
  const tag = checkTag(play, events[3], play.pitch.before.bases[0])
  for (const view of ['broadcast', 'receiver']) {
    assert.equal(shotAt(view, tag, timing, events).index, 3)
    assert.equal(shotAt(view, events[1].at, timing, events).index, 1)
  }
})

test('a safe pickoff has its own clock and leaves the next pitch intact', () => {
  const plays = inning(75)
  const i = plays.findIndex((p) => p.pitch.call === 'Pickoff')
  const play = plays[i]
  assert.deepEqual(play.pitch.before, plays[i - 1].pitch.after)
  assert.deepEqual(play.pitch.after, play.pitch.before)
  assert.deepEqual(plays[i + 1].pitch.before, play.pitch.after)
  assert.equal(plays[i + 1].index, plays[i - 1].index + 1)
  assert.equal(play.pitch.beforePitch, plays[i + 1].index)
  assert.equal(play.index, null)
  assert.equal(play.speed, null)
  const { events, cues, batting } = review(play)
  assert.ok(!batting)
  assert.ok(play.deliveryStart < -2.4)
  assert.equal(cues[0].t, play.deliveryStart)
  assert.deepEqual(cues.map((c) => c.name), ['Setup', 'Step', 'Throw', 'Catch', 'Tag'])
  const release = play.ball[0][0]
  assert.equal(cues[2].t, release)
  const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  const pose = playerPose(play, pitcher, release, events[0].at, events)
  assert.ok(pose.arms[1 - pose.gloveArm].hand.distanceTo(ballAt(play.ball, release)) < 0.001)
  checkTag(play, events[0], play.pitch.before.bases[0])
})

test('a pickoff receiver can tag a returning runner without a catcher exchange', () => {
  // Older reels can have a tag with no pitch metadata.
  const play = {
    duration: 1.5, bat: [], batter: 1,
    actors: [
      { id: 1, track: [[0, [1, 0, 0]]] },
      { id: 2, track: [[0, [17, 22, 0]], [1.2, [19, 19.8, 0]]] },
      { id: 131, fielding: true, track: [[0, [19.4, 19.4, 0]]] },
    ],
    ball: [[0, [0, 18, 1.8], [30, 2, 0]], [0.6, [19.1, 19.4, 1.2], [30, 2, -3]]],
    catches: [{ id: 131, at: 0.6, caughtInAir: true, tags: [{ at: 1.2, runner: 2 }] }],
  }
  const { events, timing } = review(play)
  const tag = checkTag(play, events[0], 2)
  assert.deepEqual(shotAt('broadcast', tag, timing, events), { mode: 'fielder', index: 0 })
})

test('First step follows both reversals of the projected landing call and skips caught fouls', () => {
  const plays = inning(42)
  const firstStep = (p) => review(p).cues.some((c) => c.name === 'First step')
  assert.equal(plays[35].pitch.call, 'Foul')
  assert.equal(firstStep(plays[35]), false)
  assert.equal(plays[36].pitch.call, 'InPlay')
  assert.equal(firstStep(plays[36]), true)
  const caught = inning(0)[14]
  assert.equal(caught.pitch.call, 'InPlay')
  assert.equal(caught.pitch.fair, false)
  assert.equal(firstStep(caught), false)
})

test('a pitch ending in the dirt has no invented catch, even on strike three', () => {
  const ball = inning(6)[16]
  const thirdStrike = inning(36, 5).find((p) => p.index === 159)
  assert.equal(ball.pitch.call, 'Ball')
  assert.equal(thirdStrike.pitch.call, 'SwingingStrike')
  assert.equal(thirdStrike.pitch.before.strikes, 2)
  assert.equal(thirdStrike.pitch.after.outs, thirdStrike.pitch.before.outs + 1)
  for (const play of [ball, thirdStrike]) {
    assert.ok(play.ball.at(-1)[1][1] > 0)
    assert.deepEqual(review(play).events, [])
  }
})

test('a body hit on a swing ends at the batter even with a receive marker', () => {
  const play = inning(23)[0]
  assert.equal(play.pitch.call, 'SwingingStrike')
  assert.ok(play.catches[0].receive)
  play.pitch.hitBatter = true
  const { ballEnd, events, cues } = review(play)
  const depth = play.actors.find((a) => a.id === play.batter).track[0][1][1]
  assert.equal(ballEnd, play.ball.find(([, p]) => p[1] <= depth)[0])
  assert.deepEqual(events, [])
  assert.deepEqual(cues.slice(-2).map((c) => c.name), ['Swing', 'Hit batter'])
})

test('body contact ends the visible play even with recorded catches, a throw and a tag', () => {
  const play = inning(219)[16]
  assert.equal(play.pitch.call, 'SwingingStrike')
  play.pitch.hitBatter = true
  const { ballEnd, fieldEnd, events, cues, timing } = review(play)
  assert.equal(play.catches.length, 2)
  assert.ok(play.catches[0].throwAt < play.catches[1].at)
  assert.equal(play.catches[1].tags[0].runner, play.pitch.before.bases[0])
  assert.ok(ballEnd > 0 && ballEnd <= play.catches[0].at)
  assert.equal(fieldEnd, ballEnd)
  assert.deepEqual(events, [])
  assert.equal(fieldingAt(play, events, 0.618, ballEnd), null)
  assert.deepEqual(cues.slice(-2).map((c) => c.name), ['Swing', 'Hit batter'])
  assert.equal(shotAt('broadcast', play.duration, timing, events).mode, 'duel')
})

test('scoreboard keeps recorded snapshots but flags a dead-ball conflict instead of crediting a steal', () => {
  for (const [seed, index, result] of [[219, 16, 'caught stealing second'], [150, 21, 'stole second']]) {
    const plays = inning(seed)
    const play = plays[index]
    assert.ok(play.summary.endsWith(result))
    play.pitch.hitBatter = true
    assert.ok(play.catches[0].throwAt)
    assert.deepEqual(review(play).events, [])

    const children = [{}, {}, {}, {}]
    const show = scoreboard(plays, { children })
    for (const [i, current] of plays.entries()) {
      for (const done of [false, true]) {
        const state = done ? current.pitch.after : current.pitch.before
        const { top, inning, score, balls, strikes, outs, bases } = state
        const occupied = ['1st', '2nd', '3rd'].filter((_, j) => bases[j] != null)
        show(i, done)
        assert.equal(children[0].textContent, `${top ? '▲' : '▼'} ${inning}    Away ${score[0]}    Home ${score[1]}`)
        assert.equal(children[1].textContent, `${balls}–${strikes}   ·   ${outs} out   ·   ${occupied.join(', ') || 'Bases empty'}`)
        const last = done ? current : plays[i - 1]
        if (last === play) {
          assert.match(children[3].textContent, /Strikeout .*Dead ball.*conflicts/)
          assert.doesNotMatch(children[3].textContent, /stolen base|stole second|caught stealing/i)
        } else assert.equal(children[3].textContent, 'Last  ·  ' + (last?.summary ?? '—'))
      }
    }
  }
})

test('uncaught fouls stop the play even with a runner going or a recorded pickup', () => {
  const going = inning(13)[42]
  const runner = going.actors.find((a) => a.id === going.pitch.before.bases[0])
  assert.ok(poseAt(runner.track, 0).position.distanceTo(poseAt(runner.track, 2).position) > 10)
  const pickup = inning(23)[16]
  assert.equal(pickup.catches.length, 1)
  for (const play of [going, pickup]) {
    assert.equal(play.pitch.call, 'Foul')
    assert.deepEqual(play.pitch.before.bases, play.pitch.after.bases)
    assert.deepEqual(review(play).events, [])
    assert.ok(review(play).timing)
  }
  assert.ok(review(inning(0)[14]).events[0].caughtInAir)
})
