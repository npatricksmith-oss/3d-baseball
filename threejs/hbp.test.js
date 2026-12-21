import test from 'node:test'
import assert from 'node:assert/strict'
import { Quaternion, Vector3 as V } from 'three'
import { batDrop, batPose } from './bat-drop.js'
import { applyHbpBat, hbpInfo, hbpMotion } from './hbp.js'
import { soleHeight } from './legs.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { swingBat, swingPose } from './swing.js'

const flat = soleHeight(0)
const sampleSeeds = Array.from({ length: 15 }, (_, i) => i + 1)
const flipY = new Quaternion(0, 1, 0, 0)
let sample

function loadSample() {
  if (sample) return sample
  const hbps = []
  const ordinary = []
  for (const seed of sampleSeeds) {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      const pitch = play.pitch
      if (!pitch || pitch.swing) continue
      const label = `seed ${seed} play ${play.index}`
      if (pitch.hitBatter || pitch.call === 'HitByPitch') {
        hbps.push({ play, base: park.base, label })
      } else if (pitch.call === 'Ball') {
        ordinary.push({ play, label })
      }
    }
  }
  sample = { hbps, ordinary }
  return sample
}

function mirrorAcrossX(play) {
  const flipVec = ([x, y, z]) => [-x, y, z]
  const flipQuat = ([qx, qy, qz, qw]) => {
    const q = new Quaternion(qx, -qy, -qz, qw).multiply(flipY)
    return [q.x, q.y, q.z, q.w]
  }
  return {
    ...play,
    ball: play.ball.map(([t, p, v]) => [t, flipVec(p), v ? flipVec(v) : v]),
    bat: play.bat.map(([t, p, q]) => [t, flipVec(p), flipQuat(q)]),
    actors: play.actors.map((a) => ({
      ...a,
      track: a.track.map(([t, p, yaw]) => [t, flipVec(p), -yaw]),
    })),
  }
}

function withZone(play, zone) {
  const hitter = play.actors.find((a) => a.id === play.batter)
  const { stature } = profile(hitter)
  const frac = zone === 'low' ? 0.3 : zone === 'mid' ? 0.58 : 0.86
  const z = frac * stature
  return {
    ...play,
    ball: play.ball.map(([t, [x, y], v]) => [t, [x, y, z], v ? [v[0], v[1], 0] : v]),
  }
}

function checkHbpPlay(play, base, label) {
  const { batting } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const info = hbpInfo(play, hitter, batting)
  assert.ok(info, label + ' recognized as HBP')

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
  return info
}

test('hit-by-pitch batters flinch, turn away, keep hands on the bat, and recover across games', () => {
  const { hbps } = loadSample()
  assert.ok(hbps.length > 0, 'no non-swing HBPs found across sampled games')
  for (const { play, base, label } of hbps) {
    checkHbpPlay(play, base, label)
  }
})

test('synthetic hit-by-pitch variants cover all zones and both batter boxes, and ordinary balls stay unchanged', () => {
  const { hbps, ordinary } = loadSample()
  assert.ok(hbps.length > 0, 'no non-swing HBP found to build synthetic variants')
  assert.ok(ordinary.length > 0, 'no ordinary non-swing balls found across sampled games')

  const template = hbps[0]
  const zonesSeen = new Set()
  const boxesSeen = new Set()
  for (const [boxLabel, variantPlay] of [
    ['original', template.play],
    ['mirrored', mirrorAcrossX(template.play)],
  ]) {
    const hitter = variantPlay.actors.find((a) => a.id === variantPlay.batter)
    boxesSeen.add(hitter.track[0][1][0] < 0 ? 'R' : 'L')
    for (const zone of ['low', 'mid', 'high']) {
      const info = checkHbpPlay(withZone(variantPlay, zone), template.base, `synthetic ${boxLabel} ${zone} HBP`)
      assert.equal(info.zone, zone, `synthetic ${boxLabel} ${zone} classified as ${info.zone}`)
      zonesSeen.add(info.zone)
    }
  }
  assert.deepEqual([...zonesSeen].sort(), ['high', 'low', 'mid'])
  assert.deepEqual([...boxesSeen].sort(), ['L', 'R'])

  for (const { play, label } of ordinary) {
    const { batting } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    assert.equal(hbpInfo(play, hitter, batting), null, label + ' should not trigger HBP reaction')
  }
})
