import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { gait, matchFieldSteps } from './gait.js'
import { delivery } from './delivery.js'
import { pickupSteps } from './field-steps.js'
import { soleHeight, studShift } from './legs.js'
import { forward } from './motion.js'

test('each stroke reverses from the belt out to the wrist, including the approach to a catch', () => {
  for (const speed of [1.45, 4.8, 8]) {
    const actor = { track: [[0, [0, 0, 0], 0], [4, [-4 * speed, 0, 0], 0]] }
    for (const field of [false, true]) {
      if (field && speed < 2) continue
      const frames = Array.from({ length: 600 }, (_, i) => {
        const run = gait(actor, 1 + i / 500, 0)
        if (field) matchFieldSteps(run, { phase: Math.PI * (run.phase - 0.29), weight: 1 })
        return run
      })
      const peak = key => frames.findIndex((f, i) =>
        i && f[key] > frames[i - 1][key] && f[key] > frames[i + 1]?.[key])
      const order = ['hipBeat', 'chestBeat', 'swing', 'wristBeat'].map(peak)
      assert.ok(order[0] > 0 && order.every((p, i) => !i || p > order[i - 1]), String(order))
    }
  }
})

test('the hips sink and rise over stationary studs at a jog and a sprint', () => {
  for (const speed of [3, 4.8, 8]) {
    const actor = { track: [[0, [0, 0, 0], 0], [4, [-4 * speed, 0, 0], 0]] }
    const frames = Array.from({ length: 650 }, (_, i) => {
      const run = gait(actor, 1 + i / 500, 0)
      const { ankle, toe, heel } = run.foot(-1)
      const down = ankle.z - soleHeight(heel) < 1e-6
      const stud = ankle.clone().addScaledVector(forward(toe), -studShift(heel)).setZ(0)
      assert.ok(ankle.distanceTo(run.foot(-1).ankle) < 1e-8)
      return { down, stud, height: run.bob }
    })
    const land = frames.findIndex((f, i) => i && f.down && !frames[i - 1].down)
    const leave = frames.findIndex((f, i) => i > land && !f.down)
    assert.ok(land > 0 && leave > land)
    const stance = frames.slice(land, leave)
    for (const frame of stance) assert.ok(frame.stud.distanceTo(stance[0].stud) < 1e-6)
    const heights = stance.map(f => f.height)
    const low = Math.min(...heights)
    const fraction = heights.indexOf(low) / heights.length
    assert.ok(fraction > 0.28 && fraction < 0.46)
    assert.ok(heights.at(-1) > low + 0.02)
  }
})

test('a set throw braces on the glove foot before the chest opens', () => {
  for (const side of [-1, 1]) {
    const actor = { track: [[0, [0, 0, 0]], [3, [0, 0, 0]]] }
    const event = { actor, at: 1, throwAt: 1.75, target: forward(0), height: 1 }
    const sample = () => ({
      throwingSide: side, speed: 0, low: 0, heading: 0, hips: 0, pelvis: new V(0, 0, 0.9),
    })
    const shoe = dt => pickupSteps(event, event.throwAt + dt, sample).foot(-side, sample().pelvis, 0)
    const plant = shoe(0).ankle
    assert.ok(plant.x < -0.25)
    for (let ms = -125; ms <= 150; ms += 5)
      assert.ok(shoe(ms / 1000).ankle.distanceTo(plant) < 1e-8)
  }
})

function pitch(side, mode) {
  const actor = { throwingSide: side, track: [[0, [0, 0, 0], 0]], fielding: true }
  const style = { stature: 1, build: 1, delivery: mode }
  const release = [-0.6 * side, -1.8, 1.8]
  const actors = mode === 'stretch' ? [actor, { id: 2 }] : [actor]
  const play = { actors, ball: [[0, release, [0, -40, 0]]] }
  function at(t) {
    const pose = {
      pelvis: new V(), neck: new V(), hips: 0, chest: 0, head: 0, look: 0,
      glove: { angle: 0, roll: 0, hinge: 0, deviation: 0, close: 0 },
      legs: [-1, 1].map(() => ({ hip: new V(), ankle: new V(), toe: 0, heel: 0 })),
      arms: [-1, 1].map(() => ({ shoulder: new V(), elbow: new V(), hand: new V(), open: 0 })),
    }
    return delivery(play, actor, t, style, pose, 1, { resetAt: 0.846, hurry: 0, fieldTurn: 0 })
  }
  return { at, release: new V(...release) }
}

test('both windups rock back with empty bases and shorten to the stretch with runners', () => {
  for (const side of [-1, 1]) {
    const lead = side > 0 ? 0 : 1
    const step = mode => pitch(side, mode).at(-1.67).legs[lead].ankle.y
    assert.ok(step('rocker') > 0.2 && step('high-set') > 0.2)
    assert.ok(step('stretch') < -0.3)
  }
})

test('the pitcher brakes over the plant, turns hips before chest and hits the release', () => {
  for (const side of [-1, 1]) {
    for (const mode of ['rocker', 'high-set', 'stretch']) {
      const { at, release } = pitch(side, mode)
      const lead = side > 0 ? 0 : 1
      const plant = at(-0.14).legs[lead].ankle
      const times = Array.from({ length: 13 }, (_, i) => -0.24 + i * 0.02)
      const frames = times.map(at)
      const speeds = read => frames.slice(1).map((p, i) => Math.abs(read(p) - read(frames[i])))
      const peak = values => values.indexOf(Math.max(...values))
      const hips = speeds(p => p.hips)
      const chest = speeds(p => p.chest)
      assert.ok(peak(hips) < peak(chest))
      const drive = speeds(p => p.pelvis.y).slice(5)
      assert.ok(drive.every((d, i) => !i || d < drive[i - 1]), 'second surge after landing')
      for (const p of frames.slice(5)) assert.ok(p.legs[lead].ankle.distanceTo(plant) < 1e-6)
      assert.ok(at(0).arms[1 - lead].hand.distanceTo(release) < 1e-6)
    }
  }
})
