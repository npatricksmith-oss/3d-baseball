import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { shotAt } from './camera.js'
import { review } from './review.js'
import { ballAt } from './tracks.js'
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

function inning(seed, number = 1) {
  const cwd = mkdtempSync(join(tmpdir(), 'three-inning-'))
  try {
    execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', resolve('../sim/Cargo.toml'),
      '-p', 'bb_game', '--example', 'three_replay', '--', String(seed), '--inning', String(number),
    ], { cwd })
    return JSON.parse(readFileSync(join(cwd, 'public/replay.json'))).plays
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
}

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
  const play = inning(206)[10]
  const { events, cues, ballEnd } = review(play)
  const [catcher, receiver] = events
  assert.equal(play.pitch.after.bases[1], play.pitch.before.bases[0])
  assert.match(play.summary, /Stolen base/)
  assert.equal(ballEnd, Infinity)
  assert.deepEqual(cues.slice(-3).map((c) => c.name), ['Catch', 'Throw', 'Receive'])
  assert.ok(play.ball.every(([t], i) => !i || t > play.ball[i - 1][0]))
  const exchange = play.ball.filter(([t]) => t >= catcher.at && t <= catcher.throwAt)
  assert.deepEqual(exchange.map(([t]) => t), [catcher.at, catcher.throwAt])
  // The steal begins at plate crossing (bb_physics::zone::Y_JUDGE).
  assert.ok(Math.abs(ballAt(play.ball, catcher.at).y - 0.2159) < 1e-5)
  assert.ok(receiver.point.y > 38)
})

test('Broadcast follows a strikeout and caught stealing through the tag and on reverse seeks', () => {
  const play = inning(219)[16]
  const { events, timing } = review(play)
  const [catcher, receiver] = events
  const shot = (t) => shotAt('broadcast', t, timing, events)
  assert.equal(timing, null)
  assert.equal(play.pitch.after.outs - play.pitch.before.outs, 2)
  assert.match(play.summary, /Strikeout swinging.*Caught stealing/)
  assert.deepEqual(shot(catcher.throwAt), { mode: 'fielder', index: 0 })
  assert.deepEqual(shot(receiver.at), { mode: 'fielder', index: 1 })
  const runner = play.actors.find((a) => a.id === play.pitch.before.bases[0])
  const tag = runner.track.at(-2)[0] // Last movement before the runner stops.
  assert.ok(tag > receiver.at)
  assert.deepEqual(shot(tag), shot(receiver.at))
  assert.deepEqual(shot(play.duration), shot(receiver.at))
  assert.equal(shot(catcher.at - 0.01).mode, 'duel')
  assert.equal(shotAt('duel', tag, timing, events).mode, 'duel')
})

test('First step follows both reversals of the projected landing call and skips caught fouls', () => {
  const plays = inning(42)
  const firstStep = (p) => review(p).cues.some((c) => c.name === 'First step')
  assert.equal(plays[35].pitch.call, 'Foul')
  assert.equal(firstStep(plays[35]), false)
  assert.equal(plays[36].pitch.call, 'InPlay')
  assert.equal(firstStep(plays[36]), true)
  const caught = inning(1)[18]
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

test('a body hit on a swing stops at the batter without showing an award', () => {
  // Mirror the swinging-strike fixture in the Rust exporter test.
  const play = inning(23)[0]
  assert.equal(play.pitch.call, 'SwingingStrike')
  play.pitch.hitBatter = true
  play.catches = []
  const { ballEnd, events, cues } = review(play)
  const depth = play.actors.find((a) => a.id === play.batter).track[0][1][1]
  assert.equal(ballEnd, play.ball.find(([, p]) => p[1] <= depth)[0])
  assert.deepEqual(events, [])
  assert.deepEqual(cues.slice(-2).map((c) => c.name), ['Swing', 'Hit batter'])
})
