import test from 'node:test'
import assert from 'node:assert/strict'
import { moundHeight, moundMesh } from './mound.js'
import { readFileSync } from 'node:fs'

const { park } = JSON.parse(readFileSync('public/replay.json'))
const foot = .3048
test('mound table, regulation slope and circular rim meet the dirt', () => {
  for (const x of [-2.5, 0, 2.5]) {
    for (const y of [60, 60.75, 60 + 34/12])
      assert.ok(Math.abs(moundHeight(x * foot, y * foot, park) - .254) < 1e-6)
    for (let i = 0; i <= 6; i++)
      assert.ok(Math.abs(moundHeight(x * foot, (60 - i) * foot, park) - (10 - i) * .0254) < 1e-6)
  }
  const g = moundMesh(park)
  const p = g.attributes.position
  let rim = 0
  for (let i = 0; i < p.count; i++) {
    assert.ok(g.attributes.normal.getZ(i) > .88)
    if (Math.hypot(p.getX(i), p.getY(i) - park.mound) >= park.moundRadius - .00001) {
      assert.ok(p.getZ(i) < .00001)
      rim++
    }
  }
  assert.equal(rim, 64)
})

import { fitMound } from './mound.js'
import { playerPose } from './defense.js'
import { review } from './review.js'
import { soleHeight } from './legs.js'

test('both feet clear the sloped dirt while the ball leaves at the recorded height', () => {
  const { plays } = JSON.parse(readFileSync('public/replay.json'))
  let checked = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors.filter(a => a.fielding && (a.id & 127) === 1)) {
      for (let i = -60; i <= 18; i++) {
        const t = i / 60
        const pose = playerPose(play, actor, t, timing?.contact ?? .4, events, park.base)
        const grip = pose.arms.find(a => a.ballGrip != null)
        const release = grip?.hand.z
        fitMound(pose, park, t)
        if (t === 0 && grip) {
          assert.ok(Math.abs(grip.hand.z + pose.moundLift - release) < 1e-6)
          checked++
        }
        for (const { ankle, heel } of pose.legs) {
          const ground = moundHeight(ankle.x, ankle.y, park)
          assert.ok(ankle.z + pose.moundLift >= ground + soleHeight(heel) - .006)
        }
      }
    }
  }
  assert.ok(checked > 0)
})
