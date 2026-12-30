import assert from 'node:assert/strict'
import test from 'node:test'
import { Euler, Matrix4, Vector3 } from 'three'
import { bagPenetration, drawCleat } from './cleat.js'
import { geometry } from './shapes.js'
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
for (const seed of [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]) {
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

// The viewer fits each leg to the base before drawing the shoe. Check the
// same mesh against both the dirt and the rounded top and sides of first.
const cleat = geometry(draw => drawCleat(draw, {}))
function clearance({ ankle, toe, heel, bank }, base) {
  const matrix = new Matrix4().makeRotationFromEuler(new Euler(bank, -heel, -toe, 'ZYX')).setPosition(ankle)
  const vertices = cleat.attributes.position
  const point = new Vector3()
  let dirt = Infinity
  for (let i = 0; i < vertices.count; i++) {
    dirt = Math.min(dirt, point.fromBufferAttribute(vertices, i).applyMatrix4(matrix).z)
  }
  const d = base / Math.SQRT2
  return Math.min(dirt, -bagPenetration(cleat, matrix, d, d))
}

test('one cleat supports him and both stay apart throughout the step back after a safe throw to first', ctx => {
  assert.ok(attempts.length)
  let closest = Infinity, shoes = Infinity, highest = 0, frames = 0
  let slips = 0, longest = 0
  const hands = new Set()
  const unsupported = []
  for (const { live, park, label } of attempts) {
    const info = review(live)
    const first = defender(live, 3)
    hands.add(first.throwingSide)
    let previous
    // Check the follow-through, weight transfers and final plant as drawn.
    for (let frame = 0; ; frame++) {
      const t = Math.min(live.duration, live.toss.throwAt + frame / 60)
      const { legs } = momentAt(live, t, info, park).poseOf(first)
      for (const leg of legs) fitToBase(leg, park.base)
      const gaps = legs.map(leg => clearance(leg, park.base))
      const support = Math.min(...gaps)
      // At least one shoe must stay down in the same place across each
      // pair of frames. A sliding foot could pass the height check alone.
      if (previous && !legs.some(({ ankle }, i) => Math.abs(gaps[i]) < 0.003 &&
          Math.abs(previous.gaps[i]) < 0.003 && ankle.distanceTo(previous.legs[i].ankle) < 0.003)) slips++
      previous = { legs, gaps }
      for (const { hip, ankle, length } of legs) longest = Math.max(longest, hip.distanceTo(ankle) / length)
      highest = Math.max(highest, support)
      frames++
      if (support > 0.003) unsupported.push(`${label} at ${t.toFixed(3)} s: ${support.toFixed(3)} m`)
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
  assert.ok(hands.has(-1) && hands.has(1), 'need a safe return by each throwing hand')
  ctx.diagnostic(`${frames} frames, highest support gap ${highest.toFixed(3)} m`)
  assert.equal(unsupported.length, 0, `both cleats off the ground in ${unsupported.length} frames, first at ${unsupported[0]}`)
  assert.equal(slips, 0, 'no stationary supporting cleat between frames')
  assert.ok(longest < 2.04, 'overstretched leg') // Same two-link limit as hold-runner.test.js.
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
