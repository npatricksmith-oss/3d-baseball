import test from 'node:test'
import assert from 'node:assert/strict'
import { playerPose } from './defense.js'
import { missedDives } from './events.js'
import { soleHeight } from './legs.js'
import { gamesUntil } from './movement-fixtures.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { turn } from './motion.js'
import { ballAt, poseAt } from './tracks.js'

function longestLowSweep(play, event, base) {
  const { timing, events } = review(play)
  const dt = 1 / 60
  const t0 = Math.max(play.deliveryStart ?? -0.6, event.riseAt - 0.35)
  const t1 = Math.min(play.duration, event.riseAt + 0.55)
  const legLen = 0.886 * profile(event.actor).stature
  const previous = [null, null]
  const streak = [0, 0]
  const worst = [0, 0]
  let maxLegRatio = 0
  let belt = null
  for (let t = t0; t <= t1; t += dt) {
    const pose = playerPose(play, event.actor, t, timing.contact, events, base)
    for (let i = 0; i < 2; i++) {
      const leg = pose.legs[i]
      const ankle = leg.ankle
      maxLegRatio = Math.max(maxLegRatio, leg.hip.distanceTo(ankle) / legLen)
      const above = ankle.z - soleHeight(leg.heel)
      if (previous[i] && above < 0.04 && previous[i].above < 0.04) {
        // Still low on the dirt, his feet may slide along with his body:
        // the same way, and no farther. Sideways or back still counts.
        let dx = ankle.x - previous[i].x
        let dy = ankle.y - previous[i].y
        if (pose.pelvis.z < 0.4) {
          const bx = pose.pelvis.x - belt.x
          const by = pose.pelvis.y - belt.y
          const length = Math.hypot(bx, by)
          if (length > 0) {
            const along = Math.min(length, Math.max(0, (dx * bx + dy * by) / length))
            dx -= (along * bx) / length
            dy -= (along * by) / length
          }
        }
        const step = Math.hypot(dx, dy)
        if (step / dt > 0.3) {
          streak[i] += step
          worst[i] = Math.max(worst[i], streak[i])
        } else {
          streak[i] = 0
        }
      } else {
        streak[i] = 0
      }
      previous[i] = { x: ankle.x, y: ankle.y, above }
    }
    belt = pose.pelvis
  }
  return { worst: Math.max(...worst), maxLegRatio }
}

test('fielders rising from a dive do not sweep either foot far along the ground', async (t) => {
  let count = 0
  let missed = 0
  let longest = 0
  // One dive or so a game, and few of them miss.
  const caughtOne = ({ plays }) => plays.some((p) => review(p).events.some((e) => e.diving && e.riseAt != null))
  const missedOne = ({ plays }) => plays.some((p) => missedDives(p).length)
  for (const { seed, ...game } of await gamesUntil([1, 2, 3, 4], [caughtOne, missedOne])) {
    for (const play of game.plays) {
      const info = review(play)
      for (const event of [...info.events, ...missedDives(play)]) {
        if (!event.diving || event.riseAt == null) continue
        count++
        if (event.missed) {
          missed++
          // Down on the dirt behind an outstretched glove until he starts to rise.
          const poseOf = (at) => playerPose(play, event.actor, at, info.timing.contact, info.events, game.park.base)
          // One who knocked the ball down draws his hands in and goes after it.
          const chases = info.events.some((e) => e.actor === event.actor && e.at > event.at)
          for (const at of [event.at + 0.25, event.at + 0.55]) {
            const pose = poseOf(at)
            // After a leap for a ball at his chest he cannot be down sooner than he falls.
            const fallen = poseOf(event.at).pelvis.z - 4.9 * (at - event.at) ** 2
            const where = `seed ${seed} play #${play.index} ${at.toFixed(2)} s`
            assert.ok(pose.pelvis.z < Math.max(0.55, fallen + 0.02), `${where}: belt ${pose.pelvis.z.toFixed(2)} m up in a dive`)
            const glove = pose.arms[pose.gloveArm].hand
            const reach = glove.clone().sub(poseAt(event.actor.track, event.at).position).setZ(0).length()
            if (!chases || at < event.at + 0.3) assert.ok(reach > event.offset - 0.35, `${where}: glove ${reach.toFixed(2)} m out, not ${event.offset.toFixed(2)}`)
          }
        }
        const { worst, maxLegRatio } = longestLowSweep(play, event, game.park.base)
        longest = Math.max(longest, worst)
        // He is already on his way to the loose ball as he gets up, and takes the foot along.
        assert.ok(
          worst < 0.42,
          `seed ${seed} play #${play.index} swept a low foot ${worst.toFixed(2)} m while rising`,
        )
        assert.ok(
          maxLegRatio <= 1.06,
          `seed ${seed} play #${play.index} stretched a leg to ${maxLegRatio.toFixed(3)}x its length`,
        )
        // He has a foot under him as he comes up, whichever one he steps off with.
        // One who gets the ball first is up later: that is the pickup's own rise.
        if (event.missed && info.events.some((e) => e.actor === event.actor && e.at > event.at && e.at < event.up)) continue
        for (const after of [0.095, 0.115]) {
          const { legs } = playerPose(play, event.actor, event.riseAt + after, info.timing.contact, info.events, game.park.base)
          const plant = Math.min(...legs.map((leg) => leg.ankle.z - soleHeight(leg.heel)))
          assert.ok(plant < 0.03, `seed ${seed} play #${play.index} has no foot on the ground (${plant.toFixed(3)} m)`)
        }
      }
    }
  }
  assert.ok(missed > 0, 'no missed dives found in the sampled games')
  assert.ok(count > 0, 'no diving recoveries found in the sampled games')
  t.diagnostic(`${count} diving recoveries checked, ${missed} of them missed dives; longest low sweep ${longest.toFixed(2)} m`)
})

test('up from a missed dive he turns into his next play, and the glove meets the ball', async (t) => {
  let count = 0
  // Few dives miss, and fewer of those men get the ball afterwards.
  const again = ({ plays }) => plays.some((p) => missedDives(p).some((d) =>
    review(p).events.some((e) => e.actor === d.actor && e.at > d.at)))
  for (const { seed, park, plays } of await gamesUntil([4, 9, 14], [again])) {
    for (const play of plays) {
      if (!missedDives(play).length) continue
      const { timing, events } = review(play)
      for (const event of missedDives(play)) {
        const next = events.find((e) => e.actor === event.actor && e.at > event.at)
        if (!next) continue
        count++
        const where = `seed ${seed} play #${play.index}`
        const at = (time) => playerPose(play, event.actor, time, timing.contact, events, park.base)
        let before
        for (let time = event.riseAt - 0.3; time < Math.min(play.duration, event.riseAt + 1.2); time += 1 / 60) {
          const pose = at(time)
          if (before) {
            const spin = Math.abs(turn(0, pose.chest - before.chest, 1)) * 60
            assert.ok(spin < 20, `${where} ${time.toFixed(2)} s: chest turning ${spin.toFixed(0)} rad/s`)
            pose.arms.forEach((arm, i) => {
              const speed = arm.hand.distanceTo(before.arms[i].hand) * 60
              // The hand of a man who throws goes nearly as fast as the ball.
              const throwing = i === 1 - pose.gloveArm && Math.abs(time - next.throwAt) < 0.1
              assert.ok(speed < (throwing ? 40 : 25), `${where} ${time.toFixed(2)} s: hand moving ${speed.toFixed(0)} m/s`)
              const full = arm.shoulder.distanceTo(arm.elbow) / before.arms[i].shoulder.distanceTo(before.arms[i].elbow)
              assert.ok(Math.abs(full - 1) < 0.1, `${where} ${time.toFixed(2)} s: upper arm changed length by ${full.toFixed(2)}x`)
            })
          }
          before = pose
        }
        const pose = at(next.at)
        const miss = pose.arms[pose.gloveArm].hand.distanceTo(ballAt(play.ball, next.at))
        assert.ok(miss < 0.2, `${where}: glove ${miss.toFixed(2)} m from the ball he picks up`)
      }
    }
  }
  assert.ok(count > 0, 'nobody got up from a missed dive to field the ball')
  t.diagnostic(`${count} missed dives followed by a pickup`)
})
