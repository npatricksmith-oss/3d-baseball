import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { approachTrack, ballAt, batAt, poseAt } from './tracks.js'

test('Hermite position uses velocity and holds both endpoints', () => {
  const track = [
    [0, [0, 0, 0], [1, 0, 4]],
    [2, [2, 0, 0], [1, 0, -4]],
  ]
  assert.deepEqual(ballAt(track, -1).toArray(), [0, 0, 0])
  assert.deepEqual(ballAt(track, 1).toArray(), [1, 0, 2])
  assert.deepEqual(ballAt(track, 3).toArray(), [2, 0, 0])
})

test('contact uses outgoing velocity and the bat disappears after follow-through', () => {
  const track = [
    [0, [0, 0, 0], [0, 0, 0]],
    [0, [0, 0, 0], [2, 0, 0]],
    [1, [1, 0, 0], [0, 0, 0]],
  ]
  assert.equal(ballAt(track, 0.5).x, 0.75)
  const bat = [
    [0, [0, 0, 0], [0, 0, 0, 1]],
    [1, [1, 0, 0], [0, 0, 1, 0]],
  ]
  assert.equal(batAt(bat, 0.5).position.x, 0.5)
  assert.equal(batAt(bat, 1.26), null)
})

test('Rust replay tracks are ordered and sample across every play', () => {
  const { plays } = JSON.parse(readFileSync('public/replay.json'))
  assert.ok(plays.length)
  for (const p of plays) {
    assert.ok(p.actors.some((a) => a.id === p.batter))
    for (const track of [p.ball, p.bat, ...p.actors.map((a) => a.track)]) {
      assert.ok(track.every(([t], i) => !i || t >= track[i - 1][0]))
    }
    for (let i = 0; i <= 100; i++) {
      const t = (p.duration * i) / 100
      assert.ok(Number.isFinite(ballAt(p.ball, t).length()))
      for (const actor of p.actors)
        assert.ok(Number.isFinite(poseAt(actor.track, t).position.length()))
    }
  }
})

test('a runner back on his base stands on it the first time, and leaves it as recorded', () => {
  const d = 27.432 / Math.SQRT2
  // Metres past the middle of second, along the way to third.
  const along = [0.5, 0.2, 0.066, -0.02, -0.06, -0.06, -0.02, 0.05, 0.07, 0.04, 0, 0, 0, 0.03, 0.12, 0.4]
  const track = along.map((s, i) => [i / 10, [-s * Math.SQRT1_2, 2 * d - s * Math.SQRT1_2, 0], 0])
  const pitch = { before: { bases: [null, 7, null] }, after: { bases: [null, 7, null] } }
  const drawn = approachTrack({ id: 7, track }, 27.432, pitch).map(([, [x, y]]) => Math.hypot(x, y - 2 * d))
  for (const [i, off] of drawn.entries()) {
    const still = i >= 3 && i < 13
    assert.ok(Math.abs(off - (still ? 0 : Math.abs(along[i]))) < 1e-9, `${i}: ${off}`)
  }
  // One who only slows down onto it is left alone.
  const plain = track.filter((_, i) => i < 4 || i > 9)
  assert.equal(approachTrack({ id: 7, track: plain }, 27.432, pitch), plain)
})
