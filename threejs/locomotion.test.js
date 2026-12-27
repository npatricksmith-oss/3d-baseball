import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Vector3 as V } from 'three'
import { locomotion } from './locomotion.js'
import { across, forward, point } from './motion.js'
import { soleHeight, studShift } from './legs.js'
import { playerPose } from './defense.js'
import { moverMotion, sideChangePlan, sideChangePose } from './side-change.js'
import { gateHalfWidth, STAIR_HEADROOM } from './dugouts.js'
import { tread, TURN_TIME } from './change-steps.js'

test('velocity weights blend continuously from idle through sprint', () => {
  let previous = locomotion(0)
  assert.equal(previous.idle, 1)
  for (let i = 1; i <= 1000; i++) {
    const blend = locomotion(i / 100)
    let total = 0
    for (const key of Object.keys(previous)) {
      assert.ok(blend[key] >= 0 && Math.abs(blend[key] - previous[key]) < 0.016)
      total += blend[key]
    }
    assert.ok(Math.abs(total - 1) < 1e-10)
    previous = blend
  }
  assert.equal(previous.sprint, 1)
})

function sampleRates(at, span) {
  const samples = new Map()
  for (const hz of [30, 60, 120]) {
    for (let i = 0; i <= span * hz; i++) {
      const pose = at(i / hz)
      const tick = i * (120 / hz)
      if (samples.has(tick)) assert.deepEqual(pose, samples.get(tick))
      else samples.set(tick, pose)
    }
  }
  for (let tick = span * 120; tick >= 0; tick -= 13)
    assert.deepEqual(at(tick / 120), samples.get(tick))
}

test('a break, cut, reversal, stop and pivot agree at 30, 60 and 120 Hz and on reverse seeks', () => {
  const actor = {
    id: 7, fielding: true,
    track: [[0, [0, 8, 0]], [1, [0, 8, 0]], [2, [-7, 8, 0]],
      [3, [-7, 15, 0]], [4, [-7, 8, 0]], [5, [-7, 8, 0]]],
  }
  const play = { actors: [actor], ball: [[0, [0, 0, 0], [0, 0, 0]]] }
  sampleRates(t => playerPose(play, actor, t, 0, [], 27.432), 5)
  for (const speed of [1.45, 3.5, 6.2]) {
    const mover = { actor, from: new V(), to: new V(-4 * speed, 0, 0),
      speed, depart: 0, arrive: 4, finalFacing: Math.PI }
    sampleRates(t => sideChangePose(mover, t), 5)
    const end = sideChangePose(mover, mover.arrive + TURN_TIME)
    assert.ok(Math.abs(end.head - Math.PI) < 1e-6)
    for (const leg of end.legs) assert.ok(Math.abs(leg.toe - Math.PI) < 1e-6)
  }
})

test('side changes match root velocity, lock studs and clear each dugout tread', ctx => {
  const { plays, park } = JSON.parse(readFileSync('public/replay.json'))
  let planted = 0, stairs = 0, frames = 0
  for (const [i, play] of plays.entries()) {
    const plan = sideChangePlan(play, plays[i + 1], park)
    if (!plan) continue
    for (const mover of plan.movers) {
      const prev = [null, null]
      const span = mover.arrive - mover.depart + (mover.stayAfterArrive ? TURN_TIME : 0)
      for (let j = 0; j < span * 120; j++) {
        const t = mover.depart + j / 120
        const h = 1e-5
        const delta = moverMotion(mover, t + h).distance - moverMotion(mover, t - h).distance
        assert.ok(Math.abs(moverMotion(mover, t).speed - delta / (2 * h)) < 1e-5)
        const pose = sideChangePose(mover, t, plan)
        if (mover.route) {
          const d = plan.specs[mover.team]
          const toDoor = pose.neck.clone().sub(d.mid)
          if (toDoor.dot(d.out) > -0.2 && toDoor.dot(d.out) < STAIR_HEADROOM) {
            assert.ok(Math.abs(toDoor.dot(d.awayAlong)) < gateHalfWidth(d.length) - 0.35,
              mover.kind + ' needs room for the head and shoulders at the doorway')
          }
        }
        frames++
        for (const [k, leg] of pose.legs.entries()) {
          const { ankle, toe, heel } = leg
          const floor = Math.max(...[-0.08, 0, 0.18].map(d =>
            tread(point(ankle, toe, 0, d, 0), plan.specs)))
          const gap = ankle.z - soleHeight(heel) - floor
          assert.ok(gap >= -1e-6, mover.kind + ' below tread by ' + -gap)
          if (floor < 0 && gap < 0.001) stairs++
          const down = floor === 0 && gap < 1e-6
          const stud = ankle.clone().addScaledVector(forward(toe), -studShift(heel)).setZ(0)
          // A swinging heel can brush the dirt for a frame or two where the dugout's edge begins.
          if (down && prev[k]?.frames > 1) {
            assert.ok(stud.distanceTo(prev[k].stud) < 0.0005, mover.kind + ' planted shoe drift')
            planted++
          }
          prev[k] = down ? { stud, frames: (prev[k]?.frames ?? 0) + 1 } : null
        }
      }
    }
  }
  assert.ok(planted && stairs)
  ctx.diagnostic(`${frames} frames, ${planted} planted pairs, ${stairs} stair contacts`)
})

test('the mitt takes a shorter arc and settles after the feet on either side', () => {
  for (const gloveArm of [0, 1]) for (const speed of [1.5, 4.5]) {
    for (let playerId = 1; playerId <= 8; playerId++) {
      const actor = { id: 5, playerId, fielding: true, throwingSide: gloveArm ? -1 : 1 }
      const mover = { actor, gloveArm, from: new V(), to: new V(-speed * 3.24, 0, 0),
        speed, depart: 0, arrive: 4, finalFacing: 1.7 }
      const direction = forward(moverMotion(mover, 0).course)
      const paths = [[], []]
      for (let frame = 60; frame < 180; frame++) {
        const pose = sideChangePose(mover, frame / 60)
        pose.arms.forEach(({ hand }, i) => paths[i].push(hand.clone().sub(pose.pelvis).dot(direction)))
      }
      const travel = paths.map(samples => Math.max(...samples) - Math.min(...samples))
      assert.ok(travel[gloveArm] > 0.15 && travel[gloveArm] < travel[1 - gloveArm])
      const width = dt => {
        const t = mover.arrive + dt
        assert.ok(moverMotion(mover, t).position.distanceTo(mover.to) < 1e-8)
        const pose = sideChangePose(mover, t)
        return Math.abs(pose.arms[gloveArm].hand.clone().sub(pose.pelvis).dot(across(pose.chest)))
      }
      const gathered = width(0.3)
      assert.ok(gathered < width(0) - 0.04 && gathered < width(0.9) - 0.08)
    }
  }
})
