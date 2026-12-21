import test from 'node:test'
import assert from 'node:assert/strict'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { across, forward } from './motion.js'

// Steady strides, clear of any bag. Sample both legs over several steps so
// a single high knee or a lucky choice of support foot cannot decide the test.
function strides(speed, turn = 0) {
  const track = []
  for (let i = 0; i <= 400; i++) {
    const t = i / 100
    const heading = turn * (t - 2)
    const x = turn ? -speed * Math.sin(heading) / turn : -speed * (t - 2)
    const y = turn ? speed * (1 - Math.cos(heading)) / turn : 0
    track.push([t, [x, 25 + y, 0], heading])
  }
  const actor = { id: 2, fielding: false, track }
  const play = { actors: [actor], duration: 4, ball: [0, 4].map(t => [t, [0, 0, 0], [0, 0, 0]]) }
  const samples = []
  for (const [t, , heading] of track) {
    if (t < 1 || t > 3) continue
    const pose = playerPose(play, actor, t, 0, [], 27.432)
    const spine = pose.neck.clone().sub(pose.pelvis)
    const lean = Math.atan2(spine.dot(forward(heading)), spine.z) * 180 / Math.PI
    // The midpoint includes both the push and the recovering foot, even
    // when neither is down. A deeper bend at the waist cannot change it.
    const feet = pose.legs[0].ankle.clone().lerp(pose.legs[1].ankle, 0.5)
    const lower = pose.pelvis.clone().sub(feet)
    const lowerLean = Math.atan2(lower.dot(forward(heading)), lower.z) * 180 / Math.PI
    for (const { ankle, hip, knee, heel } of pose.legs) {
      const foot = ankle.clone().sub(pose.pelvis)
      samples.push({
        lean,
        lowerLean,
        planted: ankle.z <= soleHeight(heel) + 0.001,
        ahead: foot.dot(forward(heading)),
        inside: foot.dot(across(heading)) * Math.sign(turn),
        drop: hip.z - knee.z,
      })
    }
  }
  return samples
}

const mean = values => values.reduce((sum, value) => sum + value, 0) / values.length

test('a runner carries his hips forward over his feet and keeps the trot lower than a sprint', () => {
  for (const speed of [4.8, 8]) {
    const steps = strides(speed)
    const ahead = mean(steps.map(s => s.ahead))
    const drop = Math.min(...steps.map(s => s.drop))
    assert.ok(ahead < -0.055, `feet only ${-ahead} m behind hips at ${speed} m/s`)
    // A trot should leave more vertical room between the thigh and belt.
    assert.ok(drop > (speed < 6 ? 0.24 : 0.16), `knee only ${drop} m below hip at ${speed} m/s`)
  }
})

test('the lower body leans forward through ground contact and flight on a steady trot', () => {
  for (const speed of [4.5, 4.8, 5]) {
    const steps = strides(speed)
    const planted = steps.filter(s => s.planted)
    assert.ok(planted.length > 0, `no contact at ${speed} m/s`)
    const lead = -mean(planted.map(s => s.ahead))
    assert.ok(lead > 0.18, `hips only ${lead} m ahead of the planted ankle at ${speed} m/s`)
    for (const { lowerLean } of steps) {
      assert.ok(lowerLean > 15 && lowerLean < 30, `lower body lean of ${lowerLean}° at ${speed} m/s`)
    }
  }
})

test('the chest stays ahead of the belt through a trot and eases up at sprint speed', () => {
  const trot = strides(4.8).map(s => s.lean)
  const sprint = strides(8).map(s => s.lean)
  assert.ok(trot.every(angle => angle > 25 && angle < 31), 'keep the forward lean through both steps')
  assert.ok(mean(sprint) > 21 && mean(sprint) < 26, 'keep the sprint distinct from a hard start')
})

test('both legs bank with the runner on a bend in either direction', () => {
  for (const turn of [-0.65, 0.65]) {
    const steps = strides(8, turn)
    const inside = mean(steps.map(s => s.inside))
    assert.ok(inside < -0.10, `feet only ${-inside} m outside hips on turn ${turn}`)
  }
})
