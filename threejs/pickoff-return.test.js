import assert from 'node:assert/strict'
import test from 'node:test'
import { segmentDistance } from './arms.js'
import { differences } from './boundary-sweep.js'
import { momentAt, stagedPlay } from './moment.js'
import { fitToBase, forward } from './motion.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playStart } from './swing.js'

const defender = (play, role) => play.actors.find(a => a.fielding && (a.id & 127) === role)
const hitter = play => play.actors.find(a => a.id === play.batter)
const attempts = []
for (const seed of [3, 4]) {
  const { plays, park } = wholeGame(seed)
  for (const [i, raw] of plays.entries()) {
    const { before, after, call } = raw.pitch
    const next = plays[i + 1]
    if (call !== 'Pickoff' || before.bases[0] == null || after.bases[0] !== before.bases[0] ||
        !next || next.batter !== raw.batter) continue
    // Only plays already delivered by a live game. Never give the return
    // planner the pitch on the other side of the boundary.
    const live = stagedPlay(raw, park, null, plays.slice(0, i + 1))
    const goal = stagedPlay(next, park, null, plays.slice(0, i + 2))
    const opening = momentAt(goal, playStart(goal), review(goal), park)
    attempts.push({ raw, live, goal, opening, park, previous: plays[i - 1], label: `game ${seed}, ${i}` })
  }
}

test('each cleat clears the other throughout the step back after a safe throw to first', ctx => {
  assert.ok(attempts.length)
  let closest = Infinity, shoes = Infinity
  for (const { live, park, label } of attempts) {
    const info = review(live)
    const first = defender(live, 3)
    // Check the follow-through, both steps and the final plant as drawn.
    for (let frame = 0; ; frame++) {
      const t = Math.min(live.duration, live.toss.throwAt + frame / 60)
      const { legs } = momentAt(live, t, info, park).poseOf(first)
      for (const leg of legs) fitToBase(leg, park.base)
      const [a, b] = legs
      const gap = a.ankle.distanceTo(b.ankle)
      const sole = leg => [-0.05, 0.16].map(d => leg.ankle.clone().addScaledVector(forward(leg.toe), d))
      const shoe = segmentDistance(...sole(a), ...sole(b))
      closest = Math.min(closest, gap)
      shoes = Math.min(shoes, shoe)
      assert.ok(gap > 0.16 && shoe > 0.10, `${label} at ${t.toFixed(3)} s, ankles ${gap}, shoes ${shoe}`)
      if (t === live.duration) break
    }
  }
  ctx.diagnostic(`${attempts.length} returns, closest ankles ${closest.toFixed(3)} m, shoe axes ${shoes.toFixed(3)} m`)
})

test('a new hitter has his bat from the first live throw and in a standalone play', ctx => {
  let seen = 0, worst = 0
  for (const { raw, live, goal, opening, park, previous, label } of attempts) {
    if (previous?.batter === raw.batter || !goal.bat.length) continue
    for (const play of [live, stagedPlay(raw, park)]) {
      const info = review(play)
      const pose = t => momentAt(play, t, info, park).poseOf(hitter(play))
      for (const t of [playStart(play), 0, play.toss.throwAt, play.duration]) {
        const bat = pose(t).carriedBat
        assert.ok(bat && Number.isFinite(bat.position.length()), `${label} missing bat at ${t}`)
      }
      const delta = differences(pose(play.duration), opening.poseOf(hitter(goal)))
      assert.ok(delta[0] < 0.1 && delta[1] < 0.2 && delta[2] < 20, `${label} hitter ${delta}`)
      worst = Math.max(worst, delta[1])
      seen++
    }
  }
  assert.ok(seen)
  ctx.diagnostic(`${seen} live and standalone starts, largest joint change ${worst.toFixed(3)} m`)
})

test('fielders keep their setup across consecutive live throw-overs and the following pitch', ctx => {
  let seen = 0, worst = 0
  for (const { live, goal, opening, park, previous, label } of attempts) {
    if (previous?.pitch.call !== 'Pickoff' && goal.pitch.call !== 'Pickoff') continue
    const end = momentAt(live, live.duration - 1 / 30, review(live), park)
    for (const role of [5, 6, 4, 7, 8, 9]) {
      const delta = differences(end.poseOf(defender(live, role)), opening.poseOf(defender(goal, role)))
      assert.ok(delta[0] < 0.1 && delta[1] < 0.2 && delta[2] < 20, `${label} role ${role} jumps ${delta}`)
      worst = Math.max(worst, delta[0])
      seen++
    }
  }
  assert.ok(seen)
  ctx.diagnostic(`${seen} fielder transitions, largest change of position ${worst.toFixed(3)} m`)
})
