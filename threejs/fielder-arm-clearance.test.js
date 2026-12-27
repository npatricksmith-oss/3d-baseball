import assert from 'node:assert/strict'
import test from 'node:test'
import { exportReplay } from './replay-fixtures.js'
import { segmentDistance, shoulderCap, solveArm } from './arms.js'
import { playerPose } from './defense.js'
import { fitToBase, forward } from './motion.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Pool of sample innings; every low fielding pickup found is checked.
const sampleInnings = [
  [1, 1],
  [1, 2],
  [7, 1],
  [23, 1],
  [42, 1],
  [13, 1],
  [3, 4],
]

test('fielders keep both arms in front of and clear of their legs on low ground-ball pickups', () => {
  let pickups = 0
  let frames = 0
  let closeFrames = 0
  let touching = 0
  let worstDist = Infinity
  let worstDetail = ''
  let crouchChecks = 0
  let worstElbowBack = Infinity
  let worstElbowDetail = ''

  for (const [seed, inning] of sampleInnings) {
    const { park, plays } = exportReplay(seed, inning)
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      for (const e of events) {
        if (e.diving || e.riseAt || e.receive || e.bag || e.tags?.length || e.height >= 0.35) continue
        pickups++
        const style = profile(e.actor)
        const start = Math.max(0, e.at - 0.25)
        const end = Math.min(play.duration, Math.min(e.at + 0.14, (e.throwAt ?? Infinity) - 0.2))
        for (let t = start; t <= end; t += 1 / 120) {
          const p = playerPose(play, e.actor, t, timing.contact, events, park.base)
          for (const leg of p.legs) fitToBase(leg, park.base)
          const caps = p.arms.map((arm) => shoulderCap(p, arm))
          p.arms.forEach((arm, i) =>
            solveArm(arm, caps[i], i ? 1 : -1, style.stature, p.gloveArm === i ? p.glove : null),
          )
          const fwd = forward(p.hips)
          const dt = t - e.at
          frames++
          let frameMin = Infinity
          for (let ai = 0; ai < 2; ai++) {
            const arm = p.arms[ai]
            const label = ai === p.gloveArm ? 'glove' : 'throw'
            for (const [seg, a, b] of [
              ['upper', caps[ai], arm.elbow],
              ['fore', arm.elbow, arm.wrist],
            ]) {
              for (const [li, leg] of p.legs.entries()) {
                for (const [part, la, lb] of [
                  ['thigh', leg.hip, leg.knee],
                  ['shin', leg.knee, leg.ankle],
                ]) {
                  const d = segmentDistance(a, b, la, lb)
                  frameMin = Math.min(frameMin, d)
                  if (d < worstDist) {
                    worstDist = d
                    worstDetail = `seed ${seed} play ${play.index} dt=${dt.toFixed(3)} ${label}_${seg}/leg${li}_${part} d=${d.toFixed(3)}`
                  }
                }
              }
            }
            // An arm held out for balance on the run trails behind him.
            // One who backs up on the ball takes it under himself, with his arm back.
            const under = e.point.clone().sub(poseAt(e.actor.track, e.at).position).dot(fwd) < -0.3
            const works = !under && (ai === p.gloveArm || e.form?.kind === 'two')
            if (works && dt >= -0.15 && dt <= 0.05 && arm.hand.z < p.legs[ai].knee.z + 0.15) {
              const forwardOfShoulder = arm.elbow.clone().sub(caps[ai]).dot(fwd)
              crouchChecks++
              if (forwardOfShoulder < worstElbowBack) {
                worstElbowBack = forwardOfShoulder
                worstElbowDetail = `seed ${seed} play ${play.index} dt=${dt.toFixed(3)} ${label} elFwd=${forwardOfShoulder.toFixed(3)}`
              }
            }
          }
          if (frameMin < 0.08) closeFrames++
          if (frameMin < 0.04) touching++
        }
      }
    }
  }

  assert.ok(pickups > 0, 'no low ground-ball pickups found in sample innings')
  assert.ok(crouchChecks > 0, 'no low crouch elbow frames found in sample innings')
  // As he runs through a ball, his knee can brush an arm that hangs in front of
  // it, for a few hundredths of a second.
  assert.ok(
    touching / frames < 0.02,
    `arm in the leg in ${touching} of ${frames} frames, worst: ${worstDetail}`,
  )
  assert.ok(
    closeFrames / frames < 0.05,
    `too many close arm-leg frames: ${closeFrames}/${frames} (${((100 * closeFrames) / frames).toFixed(1)}%)`,
  )
  assert.ok(
    worstElbowBack > -0.02,
    `elbow dropped behind shoulder during low crouch (${worstElbowDetail})`,
  )
})
