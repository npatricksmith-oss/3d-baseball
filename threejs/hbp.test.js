import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { batDrop, batPose } from './bat-drop.js'
import { applyHbpBat, hbpInfo, hbpMotion } from './hbp.js'
import { soleHeight } from './legs.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { swingBat, swingPose } from './swing.js'

const flat = soleHeight(0)
const zonesSeen = new Set()
const boxesSeen = new Set()
let checked = 0

function checkHbpPlay(play, base, label) {
  const { batting } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const info = hbpInfo(play, hitter, batting)
  assert.ok(info, label + ' recognized as HBP')
  zonesSeen.add(info.zone)
  boxesSeen.add(hitter.track[0][1][0] < 0 ? 'R' : 'L')
  checked++

  const pose = (t) => swingPose(play, hitter, t, batting, base)
  const stance = pose(0)
  const mirror = Math.sign(hitter.track[0][1][0]) || 1
  const { stature } = profile(hitter)
  const drop = batDrop(play, hitter, batting)
  assert.ok(drop, label + ' still produces a bat drop')

  let maxChestTurn = 0
  let maxAwayShift = 0
  let minLook = 0
  let minPelvisZ = Infinity
  let prev = stance
  for (let t = 0; t <= Math.min(play.duration, info.went + 0.35); t += 0.01) {
    const now = pose(t)
    const motion = hbpMotion(info, t)
    if (t < info.went) {
      // Both cleats stay planted during the flinch and hip turn stays bounded.
      for (const leg of now.legs) {
        assert.ok(leg.ankle.z < flat + 0.005, label + ' foot lifted at ' + t.toFixed(2))
      }
      assert.ok(Math.abs(now.hips - stance.hips) < 0.6, label + ' hips over-turned at ' + t.toFixed(2))
      maxChestTurn = Math.max(maxChestTurn, stance.chest - now.chest)
      maxAwayShift = Math.max(maxAwayShift, now.pelvis.x - stance.pelvis.x)
      minLook = Math.min(minLook, now.look - stance.look)
      minPelvisZ = Math.min(minPelvisZ, now.pelvis.z)
    } else {
      assert.ok(now.pelvis.z > 0.88 * stature, label + ' still crouched leaving box at ' + t.toFixed(2))
    }
    // Check held bat stays locked to both hands during the recoil.
    if (t <= drop.at) {
      const held = applyHbpBat(swingBat(play, hitter, Math.min(t, batting.finish)), motion, hitter, mirror)
      now.arms.forEach(({ hand }, i) => {
        const grip = new V(i ? 0.077 : 0.177, 0, 0).applyQuaternion(held.rotation).add(held.position)
        grip.x *= now.mirror
        assert.ok(hand.distanceTo(grip) < 1e-5, label + ' hand separated from bat at ' + t.toFixed(2))
      })
    }
    if (t > 0) {
      assert.ok(now.pelvis.distanceTo(prev.pelvis) < 0.08, label + ' pelvis jumped at ' + t.toFixed(2))
      const limit = t <= info.went ? 0.05 : 0.09
      now.arms.forEach((arm, i) => {
        assert.ok(arm.elbow.distanceTo(prev.arms[i].elbow) < limit, label + ' elbow jumped at ' + t.toFixed(2))
      })
    }
    prev = now
  }

  // Must visibly turn away from the pitcher and shift off the plate.
  assert.ok(maxChestTurn > 0.55, label + ' chest did not turn away: ' + maxChestTurn.toFixed(2))
  assert.ok(maxAwayShift > 0.06, label + ' pelvis did not pull away: ' + maxAwayShift.toFixed(3))
  assert.ok(minPelvisZ < stance.pelvis.z - 0.02, label + ' batter did not dip/recoil')
  if (info.zone === 'low') assert.ok(minLook < -0.45, label + ' low hit should glance down sharply')
  if (info.zone === 'mid') assert.ok(minLook < -0.18, label + ' mid hit should glance down')

  // Bat drop starts cleanly from the exact end-of-flinch pose.
  const atDrop = applyHbpBat(
    swingBat(play, hitter, Math.min(drop.at, batting.finish)),
    hbpMotion(info, drop.at),
    hitter,
    mirror,
  )
  const released = batPose(drop, drop.at)
  assert.ok(released.position.distanceTo(atDrop.position) < 1e-6, label + ' bat jumped on release')
  assert.ok(released.rotation.angleTo(atDrop.rotation) < 1e-5, label + ' bat rotated on release')

  // Seeking backwards yields the exact same pose.
  const peak = pose(info.at + 0.08)
  pose(info.went + 0.2)
  assert.deepEqual(pose(info.at + 0.08), peak)
}

test('hit-by-pitch batters flinch, turn away, keep hands on the bat, and recover across games', () => {
  for (let seed = 1; seed <= 15; seed++) {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      if (!play.pitch?.hitBatter && play.pitch?.call !== 'HitByPitch') continue
      if (play.pitch.swing) continue
      checkHbpPlay(play, park.base, `seed ${seed} play ${play.index}`)
    }
  }
  assert.ok(checked >= 4, 'expected at least 4 HBPs across seeds 1-15, found ' + checked)
  assert.ok(zonesSeen.has('low') && zonesSeen.has('mid'), 'expected both low and mid HBP zones')
  assert.ok(boxesSeen.has('R') && boxesSeen.has('L'), 'expected both batter boxes')
})

test('high hit-by-pitch ducks away and keeps ordinary pitches unchanged', () => {
  const { park, plays } = wholeGame(3)
  const base = plays.find((p) => p.pitch?.call === 'HitByPitch')
  const ordinary = plays.find((p) => p.pitch?.call === 'Ball' && !p.pitch.swing)
  assert.ok(base && ordinary)
  const high = {
    ...base,
    ball: base.ball.map(([t, p]) => [t, [p[0], p[1], Math.max(p[2], 1.58)]]),
  }
  checkHbpPlay(high, park.base, 'synthetic high HBP')
  const { batting } = review(ordinary)
  const hitter = ordinary.actors.find((a) => a.id === ordinary.batter)
  assert.equal(hbpInfo(ordinary, hitter, batting), null)
})
