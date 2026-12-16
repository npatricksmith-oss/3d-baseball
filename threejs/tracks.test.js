import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { ballAt, batAt, poseAt } from './tracks.js'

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
