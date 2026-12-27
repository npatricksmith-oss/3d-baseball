import test from 'node:test'
import assert from 'node:assert/strict'
import { Quaternion, Vector3 as V } from 'three'
import { drawnArms } from './body-angles.js'
import { BALL_RADIUS } from './ball-trail.js'
import { batDrop, batPose } from './bat-drop.js'
import { batToss } from './bat-toss.js'
import { applyHbpBat, hbpBallAt, hbpBallPlan, hbpInfo, hbpMotion } from './hbp.js'
import { soleHeight } from './legs.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { carriedBat, swingBat, swingPose } from './swing.js'
import { ballAt } from './tracks.js'
import { BOTTOM_GRIP, TOP_GRIP } from './grips.js'

const flat = soleHeight(0)
// Fifteen games, and on from there until one of them has a hit batter: he is
// rarer than one in six games.
const sampleGames = 15
const mostGames = 60
const flipY = new Quaternion(0, 1, 0, 0)
let sample

function loadSample() {
  if (sample) return sample
  const hbps = []
  const ordinary = []
  for (let seed = 1; seed <= sampleGames || (!hbps.length && seed <= mostGames); seed++) {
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
  // He has made his stride by the time the ball gets to him.
  let landed = 0
  for (let t = 0; t < info.went; t += 0.01) if (pose(t).legs[1].ankle.z > flat + 0.005) landed = t + 0.01
  assert.ok(landed < info.at, label + ' is hit with a foot in the air')
  const stance = pose(landed)
  const setup = pose(-0.6)
  const mirror = Math.sign(hitter.track[0][1][0]) || 1
  const { stature } = profile(hitter)
  const drop = batDrop(play, hitter, batting)
  assert.ok(drop, label + ' still produces a bat drop')
  const lowers = batToss(play, hitter, batting).from
  assert.ok(lowers > info.at + 0.1, label + ' puts the bat down before the ball has hit him')

  const drawnElbows = (t) => {
    const p = pose(t)
    drawnArms(p, stature)
    return p.arms.map((arm) => arm.elbow)
  }

  let maxChestTurn = 0
  let maxAwayShift = 0
  let minLook = 0
  let minPelvisZ = Infinity
  let prev = pose(0)
  for (let t = 0; t <= Math.min(play.duration, info.went + 0.35); t += 0.01) {
    const now = pose(t)
    const motion = hbpMotion(info, t)
    if (t < info.went) {
      // Both cleats stay planted during the flinch and hip turn stays bounded.
      for (const leg of now.legs.slice(0, t < landed ? 1 : 2)) {
        assert.ok(leg.ankle.z < flat + 0.005, label + ' foot lifted at ' + t.toFixed(2))
      }
      assert.ok(Math.abs(now.hips - stance.hips) < 0.6, label + ' hips over-turned at ' + t.toFixed(2))
      maxChestTurn = Math.max(maxChestTurn, setup.chest - now.chest)
      maxAwayShift = Math.max(maxAwayShift, now.pelvis.x - stance.pelvis.x)
      minLook = Math.min(minLook, now.look - stance.look)
      minPelvisZ = Math.min(minPelvisZ, now.pelvis.z)
    } else {
      assert.ok(now.pelvis.z > 0.88 * stature, label + ' still crouched leaving box at ' + t.toFixed(2))
    }
    // Check held bat stays locked to both hands during the recoil, and then to the
    // bottom hand until he tosses it away.
    if (t > lowers && t <= drop.at) {
      const held = carriedBat(play, hitter, t, batting, base)
      const grip = new V(BOTTOM_GRIP, 0, 0).applyQuaternion(held.rotation).add(held.position)
      grip.x *= now.mirror
      assert.ok(now.arms[1].hand.distanceTo(grip) < 1e-5, label + ' bottom hand separated from bat at ' + t.toFixed(2))
    } else if (t <= lowers) {
      const held = applyHbpBat(swingBat(play, hitter, Math.min(t, batting.finish)), motion, hitter, mirror)
      now.arms.forEach(({ hand }, i) => {
        const grip = new V(i ? BOTTOM_GRIP : TOP_GRIP, 0, 0).applyQuaternion(held.rotation).add(held.position)
        grip.x *= now.mirror
        assert.ok(hand.distanceTo(grip) < 1e-5, label + ' hand separated from bat at ' + t.toFixed(2))
      })
    }
    if (t > 0) {
      assert.ok(now.pelvis.distanceTo(prev.pelvis) < 0.08, label + ' pelvis jumped at ' + t.toFixed(2))
      // His hands come from behind the back shoulder.
      const limit = t <= lowers ? 0.05 : 0.095
      // Once the bat comes down, his arms are measured as they are drawn (rig.js).
      const elbows = t <= lowers ? [prev, now].map((p) => p.arms.map((arm) => arm.elbow)) : [t - 0.01, t].map(drawnElbows)
      now.arms.forEach((_, i) => {
        assert.ok(elbows[1][i].distanceTo(elbows[0][i]) < limit, label + ' elbow jumped at ' + t.toFixed(2))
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

  // The bat leaves his hand from where he has it, without a jump.
  const atDrop = carriedBat(play, hitter, drop.at, batting, base)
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
    assert.equal(hbpBallPlan(play, hitter, Infinity), null, label + ' should not trigger HBP ball plan')
  }
})

function checkHbpBall(play, label) {
  const { ballEnd } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const plan = hbpBallPlan(play, hitter, ballEnd)
  assert.ok(plan && !plan.recorded, label + ' should build a deflection plan')
  const impact = ballAt(play.ball, plan.at)
  impact.z = Math.max(impact.z, BALL_RADIUS)
  assert.ok(hbpBallAt(plan, plan.at).distanceTo(impact) < 1e-6, label + ' ball jumped at impact')

  const boxSide = Math.sign(hitter.track[0][1][0]) || 1
  let prev = impact
  let hitGround = false
  for (let t = plan.at; t <= play.duration; t += 0.02) {
    const pos = hbpBallAt(plan, t)
    assert.ok(Number.isFinite(pos.x) && Number.isFinite(pos.y) && Number.isFinite(pos.z), label + ' non-finite ball at ' + t.toFixed(2))
    assert.ok(pos.z >= BALL_RADIUS - 1e-6, label + ' ball dipped below ground at ' + t.toFixed(2))
    assert.ok(pos.distanceTo(prev) < 0.25, label + ' ball jumped between frames at ' + t.toFixed(2))
    if (t > plan.at + 0.05) {
      // Glances off toward the plate side so it clears the batter immediately.
      assert.ok((pos.x - impact.x) * -boxSide > 0, label + ' ball moved into batter instead of glancing away')
    }
    if (pos.z <= BALL_RADIUS + 1e-4) hitGround = true
    prev = pos
  }
  assert.ok(hitGround, label + ' ball never reached the dirt')
  assert.ok(hbpBallAt(plan, play.duration).z <= BALL_RADIUS + 1e-5, label + ' ball never settled on the dirt')
  assert.ok(hbpBallAt(plan, play.duration).distanceTo(plan.rest) < 1e-6, label + ' ball did not stay at rest')

  // Seeking backward reproduces the exact same coordinates.
  const mid = hbpBallAt(plan, plan.at + 0.35)
  hbpBallAt(plan, play.duration)
  assert.deepEqual(hbpBallAt(plan, plan.at + 0.35), mid)
  return plan
}

test('hit-by-pitch ball glances off or drops cleanly to rest across real HBPs, both boxes, and all zones', () => {
  const { hbps } = loadSample()
  assert.ok(hbps.length > 0, 'no non-swing HBPs found across sampled games')
  for (const { play, label } of hbps) {
    checkHbpBall(play, label)
  }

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
      const plan = checkHbpBall(withZone(variantPlay, zone), `synthetic ${boxLabel} ${zone} HBP ball`)
      assert.equal(plan.zone, zone)
      zonesSeen.add(plan.zone)
    }
  }
  assert.deepEqual([...zonesSeen].sort(), ['high', 'low', 'mid'])
  assert.deepEqual([...boxesSeen].sort(), ['L', 'R'])

  // A recording that already supplies a post-impact deflection/roll is followed verbatim.
  const hitter = template.play.actors.find((a) => a.id === template.play.batter)
  const depth = hitter.track[0][1][1]
  const hitIdx = template.play.ball.findIndex(([, p]) => p[1] <= depth)
  const hit = template.play.ball[hitIdx]
  const recordedPlay = {
    ...template.play,
    ball: [
      ...template.play.ball.slice(0, hitIdx + 1),
      [hit[0] + 0.15, [hit[1][0] + 0.4, hit[1][1] - 0.5, 0.04], [2.5, -3.0, -4.0]],
      [hit[0] + 0.4, [hit[1][0] + 0.9, hit[1][1] - 1.0, 0.04], [1.5, -1.5, 0.0]],
    ],
  }
  const recordedPlan = hbpBallPlan(recordedPlay, hitter, hit[0])
  assert.equal(recordedPlan.recorded, true)
  assert.equal(recordedPlan.end, hit[0] + 0.4)

  // Contradictory HBP-steal exports stay excluded from synthesized deflection.
  const conflictPlay = { ...template.play, catches: [{ at: 0.45, throwAt: 0.8 }] }
  assert.equal(hbpBallPlan(conflictPlay, hitter, 0.4), null)
})
