import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { review } from './review.js'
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
  const cwd = mkdtempSync(join(tmpdir(), 'three-inning-'))
  try {
    execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', resolve('../sim/Cargo.toml'),
      '-p', 'bb_game', '--example', 'three_replay', '--', '23', '--inning', '1',
    ], { cwd })
    const { plays } = JSON.parse(readFileSync(join(cwd, 'public/replay.json')))
    for (const call of ['SwingingStrike', 'CalledStrike', 'Ball', 'HitByPitch']) {
      const play = plays.find((p) => p.pitch.call === call)
      const { timing, batting, events, cues, ballEnd } = review(play)
      assert.equal(timing, null)
      assert.ok(batting.finish <= play.duration)
      assert.ok(cues.some((c) => c.name === (call === 'SwingingStrike' ? 'Swing' : 'Take')))
      assert.ok(ballEnd > 0 && ballEnd <= play.ball.at(-1)[0])
      if (call === 'HitByPitch') {
        assert.equal(events.length, 0)
        assert.equal(play.pitch.after.bases[0], play.batter)
      } else {
        assert.equal(events[0].actor.id & 127, 2)
        assert.equal(events[0].at, ballEnd)
        assert.ok(events[0].terminal)
      }
    }
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
})
