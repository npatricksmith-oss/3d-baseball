import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Vector3 } from 'three'
import { raceGaps } from './first-base-gaps.js'

// Synthetic vertical segments. The runner's torso and forearm can move
// independently. The first baseman's two legs can overlap the same arm.
function measure(frames, events) {
  const runner = { throws: 'Left', capsules: [['Torso', 0.18], ['Thigh', 0.08], ['Forearm', 0.04],
    ['Lower leg', 0.06], ['Lower leg', 0.06]] }
  const receiver = { throws: 'Right', capsules: [['Torso', 0.13], ['Thigh', 0.07], ['Thigh', 0.08],
    ['Forearm', 0.1], ['Forearm', 0.04],
    ['Lower leg', 0.06], ['Lower leg', 0.06]] }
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
    frames: frames.map(([t, x, arm, tick = true, swing = 8, shin = 11]) =>
      ({ t, tick, runner: [x, 7, swing, 10, shin], receiver: [0, 4, 4, 4, arm, 13, 12] })),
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

test('a hop can end in a catch even when the arm crossed a leg before the bounce', () => {
  const frames = [[0, 1, 3], [0.01, 1, 5], [0.02, 1, 5]]
  const caught = measure(frames, { hop: 0.01, control: 0.02 }).forearmOnHop
  assert.equal(caught.overlapTicks, 0)
  assert.equal(caught.peakBeforeHop, true)
  assert.equal(caught.caughtWithOverlap, true)
  const lost = measure(frames, { hop: 0, missed: 0.02 }).forearmOnHop
  assert.equal(lost.peakBeforeHop, false)
  assert.equal(lost.caughtWithOverlap, false)
  assert.equal(measure(frames, { control: 0.02 }).forearmOnHop, undefined)
})

test('after a safe touch, keep a close pass and a brushing arm separate from the race', () => {
  const rows = measure([[0, 1, 3], [0.01, 1, 3], [0.02, -1, 3, true, 7]], {
    call: 'Safe at first', runnerTouch: 0.01, missed: 0.01,
  })
  assert.equal(rows.playersAfterOut, undefined)
  assert.equal(rows.playersThroughCall.worst, undefined)
  assert.equal(rows.torsosAfterSafe.worst.t, 0.015)
  assert.equal(rows.playersAfterSafe.overlapTicks, 0)
  assert.equal(rows.runnerArms.overlapTicks, 1)
  assert.equal(rows.runnerArms.worst.depth, 0.12)
})

test('a returning shin crosses the covering leg between ticks after a safe touch', () => {
  const rows = measure([
    [0, 1, 3], [0.01, 1, 3], [0.02, 1, 3, true, 8, 11.8], [0.03, 1, 3, true, 8, 12.2],
  ], { call: 'Safe at first', runnerTouch: 0.01, missed: 0.01 })
  assert.equal(rows.playersThroughCall.worst, undefined)
  assert.equal(rows.playersAfterSafe.overlapTicks, 0)
  const hit = rows.playersAfterSafe.worst
  assert.deepEqual(hit.parts, ['runner right lower leg', 'receiver left lower leg'])
  assert.equal(hit.t, 0.025)
  assert.equal(hit.depth, 0.12)
})
