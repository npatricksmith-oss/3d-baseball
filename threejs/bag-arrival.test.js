import assert from 'node:assert/strict'
import test from 'node:test'
import { leaveRoom } from './bag-room.js'
import { poseAt } from './tracks.js'

// A shortstop has thrown, and runs in from the outfield to second, where a runner stands. The
// viewer puts him beside the bag, and he must not sprint there (#153).
test('a man who runs to a bag with a runner on it does not run faster than recorded', () => {
  const base = 27.432
  const second = [0, base * Math.SQRT2, 0]
  const track = []
  // He slows down over the last six metres.
  for (let t = 0, left = 25; t <= 8; t += 0.05) {
    track.push([t, [0, second[1] + left, 0], 0])
    left = Math.max(0, left - 0.05 * Math.min(7, Math.sqrt(8 * left)))
  }
  const shortstop = { id: 134, fielding: true, track }
  const runner = { id: 9, track: [[0, second, 0], [8, second, 0]] }
  const play = {
    pitch: { contact: 0.4 }, duration: 8, actors: [shortstop, runner],
    ball: [[0, [0, 0, 1]], [8, [0, 0, 1]]], catches: [{ id: 134, at: 0.5, throwAt: 0.8 }],
  }
  const man = leaveRoom(play, { base }).actors[0]
  assert.ok(man.beside, 'he makes room')
  const at = (track, t) => poseAt(track, t).position.setZ(0)
  const fastest = (track) => Math.max(...Array.from({ length: 158 }, (_, i) => at(track, 0.1 + i * 0.05).distanceTo(at(track, i * 0.05)) / 0.1))
  assert.ok(fastest(man.track) < fastest(track) + 1, `${fastest(man.track).toFixed(1)} and ${fastest(track).toFixed(1)} m/s`)
})
