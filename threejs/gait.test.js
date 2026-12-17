import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Vector3 } from 'three'
import { gait } from './gait.js'
import { fitToBase, forward, across } from './motion.js'
import { profile } from './profiles.js'
import { swingPose, swingTiming } from './swing.js'

const { park, plays } = JSON.parse(readFileSync('public/replay.json'))
function runner(play) {
  const actor = play.actors.find((a) => a.id === play.batter)
  const timing = swingTiming(play)
  const first = timing.finish + 0.13
  const mirror = Math.sign(actor.track[0][1][0])
  return {
    actor,
    first,
    pose: (t) => swingPose(play, actor, t, timing, park.base),
    run: (t) => gait(actor, t, first, mirror, park.base),
  }
}

test('both boxes cross first on a held cleat without redirecting the replay', () => {
  for (const [index, at] of [
    [33, 4.6],
    [38, 5.1],
  ]) {
    const { pose, run } = runner(plays.find((p) => p.index === index))
    const p = pose(at)
    const d = park.base / Math.SQRT2
    const bag = new Vector3(p.mirror * d, d, 0)
    const support = p.legs.findIndex((l) => l.ankle.distanceTo(bag) < 0.2)
    assert.notEqual(support, -1)
    const leg = p.legs[support]
    assert.equal(leg.ankle.z, 0.092)
    assert.deepEqual(leg.ankle, pose(at + 0.023).legs[support].ankle)
    fitToBase(leg, park.base)
    assert.equal(leg.ankle.z, 0.182)
    assert.ok(p.pelvis.clone().setZ(0).distanceTo(run(at).root) < 1e-6)
    if (index === 38) {
      const lean = p.neck
        .clone()
        .sub(p.pelvis)
        .dot(across(run(at).heading))
      assert.ok(lean > 0.07)
    }
  }
})

test('sprint recovery clears the dirt and support does not overstretch either leg', () => {
  for (const play of plays) {
    const { first, actor, pose } = runner(play)
    let maxLift = 0
    let prior
    for (let t = first + 0.18; t < play.duration; t += 1 / 240) {
      const p = pose(t)
      for (const [i, leg] of p.legs.entries()) {
        const { hip, ankle, heel } = leg
        assert.ok(ankle.distanceTo(hip) < 0.98 * profile(actor).stature)
        assert.ok(ankle.z >= 0.092 * Math.cos(heel) + 0.174 * Math.sin(heel) - 1e-6)
        if (prior) {
          const last = prior.legs[i]
          assert.ok(ankle.distanceTo(last.ankle) < 0.08)
          if (ankle.z === 0.092 && last.ankle.z === 0.092) {
            assert.ok(ankle.distanceTo(last.ankle) < 1e-8)
            assert.equal(leg.toe, last.toe)
          }
        }
        maxLift = Math.max(maxLift, ankle.z)
      }
      prior = p
    }
    assert.ok(maxLift > 0.46)
  }
})

test('turning back to first takes several steps with room between the shoes', () => {
  const { pose } = runner(plays.find((p) => p.index === 33))
  const start = pose(6.2)
  let prev = start
  const lifted = new Set()
  for (let t = 6.2; t < 7.25; t += 1 / 240) {
    const p = pose(t)
    assert.ok(forward(p.chest).angleTo(forward(prev.chest)) < 6 / 240)
    assert.ok(p.legs[0].ankle.distanceTo(p.legs[1].ankle) > 0.2)
    for (const [i, leg] of p.legs.entries()) {
      if (leg.ankle.z > 0.152) lifted.add(i)
    }
    prev = p
  }
  assert.ok(forward(start.chest).angleTo(forward(prev.chest)) > 2.55)
  assert.equal(lifted.size, 2)
})

test('acceleration, braking and settling remain repeatable after a backward seek', () => {
  const { pose, run } = runner(plays.find((p) => p.index === 38))
  const lean = (t) => {
    const p = pose(t)
    return p.neck
      .clone()
      .sub(p.pelvis)
      .dot(forward(run(t).heading))
  }
  assert.ok(lean(1.15) > lean(3) + 0.09)
  assert.ok(lean(9) < lean(3) - 0.06)
  const stopped = pose(9.6)
  for (const leg of stopped.legs) assert.equal(leg.ankle.z, 0.092)
  assert.deepEqual(pose(11).legs, stopped.legs)
  pose(1.15)
  assert.deepEqual(pose(9.6), stopped)
})
