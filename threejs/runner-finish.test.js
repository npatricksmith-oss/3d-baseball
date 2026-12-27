import test from 'node:test'
import assert from 'node:assert/strict'
import { finishRunners } from './runner-finish.js'
import { poseAt } from './tracks.js'
import { playerPose } from './defense.js'

const base = 27.432
const d = base / Math.SQRT2
function relay() {
  return {
    batter: 2,
    pitch: { before: { bases: [1, null, null], outs: 0 }, after: { bases: [null, null, null], outs: 2 } },
    actors: [
      { id: 1, track: [[1.9, [6.5, 2*d-6.5, 0], 0], [2, [6, 2*d-6, 0], 0]] },
      { id: 2, track: [[3.4, [17, 17, 0], 0], [3.5, [17.5, 17.5, 0], 0]] },
      { id: 134, fielding: true, track: Array.from({ length: 31 }, (_, i) => [2+i/10, [0, 2*d, 0], 0]) },
    ],
    ball: [[0, [0, 0, 0], [0, 0, 0]]],
    catches: [{ id: 134, at: 2.1, base: 2, throwAt: 2.9 }, { at: 3.55, base: 1 }],
  }
}

test('force and relay keep the runner moving into a feet-first slide and the batter braking', () => {
  for (const delayed of [false, true]) {
    const play = relay()
    if (delayed) Object.assign(play.catches[0], { at: 1.9, base: null, touches: [{ at: 2.1, base: 2 }] })
    const original = structuredClone(play)
    const q = finishRunners(play, base)
    const [runner, batter, pivot] = q.actors
    const { end, start } = q.pivotSlide
    assert.ok(start > 2.1)
    assert.ok(poseAt(runner.track, 2.1).position.x < 5.6)
    const bag = poseAt(runner.track, end).position
    assert.ok(bag.distanceTo(poseAt(pivot.track, 2.9).position) < 1e-6)
    assert.ok(bag.distanceTo(poseAt(pivot.track, end).position) > 0.7)
    assert.ok(playerPose(q, runner, end, 0.4, [], base).pelvis.z < 0.25)
    const at = t => poseAt(batter.track, t).position
    const early = at(3.5).distanceTo(at(3.7))
    // A close race carries through first before the steps shorten.
    const crossing = 3.5 + (d - 17.5) / 5
    assert.ok(at(crossing).distanceTo({ x: d, y: d, z: 0 }) < 1e-6)
    const late = at(crossing + 0.8).distanceTo(at(crossing + 1))
    assert.ok(early > 1 && late > 0 && late < early / 2)
    assert.deepEqual(play, original)
  }
})

test('safe advances and recorded slides retain their tracks', () => {
  const p = relay()
  p.pitch.after.bases[0] = 2
  p.pitch.after.outs = 1
  p.pivotSlide = { runner: 1, at: 2.1, end: 2.4 }
  assert.deepEqual(finishRunners(p, base), p)
})

test('a runner already across first keeps going past the bag', () => {
  const play = relay()
  const hitter = play.actors[1]
  hitter.track = [[3.4, [d - 0.4, d - 0.4, 0], 0], [3.5, [d + 0.1, d + 0.1, 0], 0]]
  const { track } = finishRunners(play, base).actors[1]
  assert.deepEqual(track.slice(0, 2), hitter.track)
  assert.ok(poseAt(track, 3.7).position.x > d + 0.5)
})
