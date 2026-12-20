import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { profile } from './profiles.js'
import { review } from './review.js'

function exportGame(seed) {
  const bytes = execFileSync(
    'cargo',
    [
      'run', '--quiet', '--locked', '--release', '--manifest-path', '../sim/Cargo.toml',
      '-p', 'bb_game', '--example', 'three_replay', '--', '--stdout', String(seed), '--whole-game',
    ],
    { maxBuffer: 128 * 1024 * 1024 },
  )
  return JSON.parse(bytes)
}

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
  for (let t = t0; t <= t1; t += dt) {
    const pose = playerPose(play, event.actor, t, timing.contact, events, base)
    for (let i = 0; i < 2; i++) {
      const leg = pose.legs[i]
      const ankle = leg.ankle
      maxLegRatio = Math.max(maxLegRatio, leg.hip.distanceTo(ankle) / legLen)
      const above = ankle.z - soleHeight(leg.heel)
      if (previous[i] && above < 0.04 && previous[i].above < 0.04) {
        const step = Math.hypot(ankle.x - previous[i].x, ankle.y - previous[i].y)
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
  }
  return { worst: Math.max(...worst), maxLegRatio }
}

test('fielders rising from a dive do not sweep either foot far along the ground', (t) => {
  let count = 0
  let longest = 0
  for (const seed of [1, 2, 3, 4]) {
    const game = exportGame(seed)
    for (const play of game.plays) {
      const info = review(play)
      for (const event of info.events) {
        if (!event.diving || event.riseAt == null) continue
        count++
        const { worst, maxLegRatio } = longestLowSweep(play, event, game.park.base)
        longest = Math.max(longest, worst)
        assert.ok(
          worst < 0.3,
          `seed ${seed} play #${play.index} swept a low foot ${worst.toFixed(2)} m while rising`,
        )
        assert.ok(
          maxLegRatio <= 1.06,
          `seed ${seed} play #${play.index} stretched a leg to ${maxLegRatio.toFixed(3)}x its length`,
        )
        const plantPose = playerPose(play, event.actor, event.riseAt + 0.115, info.timing.contact, info.events, game.park.base)
        const plant = plantPose.legs[plantPose.gloveArm].ankle
        assert.ok(plant.z < 0.095, `seed ${seed} play #${play.index} glove foot was not planted (${plant.z.toFixed(3)} m)`)
      }
    }
  }
  assert.ok(count > 0, 'no diving recoveries found in the sampled games')
  t.diagnostic(`${count} diving recoveries checked; longest low sweep ${longest.toFixed(2)} m`)
})
