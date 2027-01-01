import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Vector3 } from 'three'
import { raceGaps } from './first-base-gaps.js'

// Synthetic vertical segments. Only the first baseman's glove forearm
// and the runner's torso move. The two legs can overlap the same arm.
function measure(frames, events) {
  const runner = { throws: 'Left', capsules: [['Torso', 0.18]] }
  const receiver = { throws: 'Right', capsules: [['Torso', 0.13], ['Thigh', 0.07], ['Thigh', 0.08],
    ['Forearm', 0.1], ['Forearm', 0.04]] }
  function body(player) {
    const limbs = player.capsules.map(() => ({ a: { position: new Vector3() }, b: { position: new Vector3() } }))
    return { limbs, move(xs) {
      limbs.forEach(({ a, b }, i) => {
        a.position.set(xs[i], 0, 0)
        b.position.set(xs[i], 0, 1)
      })
    } }
  }
  return raceGaps({
    runner, receiver, release: 0, ...events,
    frames: frames.map(([t, x, arm, tick = true]) =>
      ({ t, tick, runner: [x], receiver: [0, 4, 4, 4, arm] })),
  }, { runner: body(runner), receiver: body(receiver) })
}

test('an overlap between clear ticks is counted before a tag, then the next approach starts after it', () => {
  const rows = measure([[0, -1, 3], [0.01, 1, 3, false], [0.02, 0, 3]], {
    call: 'Out at first', tag: 0.01, control: 0,
  })
  assert.equal(rows.playersThroughCall.overlapTicks, 0)
  assert.equal(rows.torsosThroughCall.worst.t, 0.005)
  assert.equal(rows.torsosThroughCall.worst.depth, 0.31)
  assert.equal(rows.playersAfterOut.overlapTicks, 1)
  assert.equal(rows.torsosAfterOut.worst.t, 0.02)
})

test('only the glove forearm counts, once per tick, through control or the end of the attempt', () => {
  const frames = [[0, 1, 3], [0.01, 1, 4], [0.02, 0, 4]]
  for (const stop of [{ hit: { t: 0.01 } }, { missed: 0.01 }, { control: 0.01, hit: { t: 0 } }]) {
    const rows = measure(frames, { call: 'Safe at first', runnerTouch: 0.01, ...stop })
    assert.equal(rows.forearm.ticks, 2)
    assert.equal(rows.forearm.overlapTicks, 1)
    assert.deepEqual(rows.forearm.worst.parts, ['receiver left forearm', 'receiver left thigh'])
    assert.equal(rows.forearm.worst.depth, 0.12)
    assert.equal(rows.playersThroughCall.worst, undefined)
    assert.equal(rows.playersAfterOut, undefined)
  }
})

test('the deciding tick belongs to the race and a later throw ends the check', () => {
  const frames = [[0, 1, 3], [0.01, 0, 3], [0.02, 1, 3], [0.03, -1, 3], [0.04, 0, 3]]
  const rows = measure(frames, { call: 'Out at first', receiverTouch: 0.01, nextRelease: 0.03 })
  assert.equal(rows.playersThroughCall.overlapTicks, 1)
  assert.equal(rows.playersAfterOut.ticks, 1)
  assert.equal(rows.playersAfterOut.overlapTicks, 0)
  assert.equal(rows.playersAfterOut.worst.t, 0.025)
})
