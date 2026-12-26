import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { gait, matchFieldSteps } from './gait.js'
import { delivery } from './delivery.js'
import { pickupSteps } from './field-steps.js'
import { soleHeight, studShift } from './legs.js'
import { forward } from './motion.js'
import { playerPose } from './defense.js'
import { pitchingForm } from './profiles.js'
import { followThrough, motionConfig, spring, weightShift } from './kinetics.js'
import { groundDistance } from './tracks.js'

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
      const order = ['hipBeat', 'chestBeat', 'shoulderBeat', 'swing', 'wristBeat'].map(peak)
      assert.ok(order[0] > 0 && order.every((p, i) => !i || p > order[i - 1]), String(order))
    }
  }
})

test('a runner carries the hand past the elbow reversal without delaying the pickup glove', () => {
  const track = [[0, [0, 0, 0], 0], [4, [-32, 0, 0], 0]]
  function lag(fielding) {
    const actor = { fielding, track }
    const frames = Array.from({ length: 500 }, (_, i) => gait(actor, 1 + i / 1000, 0))
    const peak = key => frames.findIndex((p, i) =>
      i && p[key] > frames[i - 1][key] && p[key] > frames[i + 1]?.[key])
    const elbow = peak('swing')
    const wrist = peak('wristBeat')
    assert.ok(elbow > 0 && wrist > elbow)
    return wrist - elbow
  }
  assert.ok(lag(false) > lag(true))
})

test('at speed the heel recovers behind the hip before the toes pull up for landing', () => {
  for (const speed of [7.8, 8.3, 9]) {
    const actor = { track: [[0, [0, 0, 0]], [4, [-4 * speed, 0, 0]]] }
    for (const side of [-1, 1]) {
      const stride = Array.from({ length: 240 }, (_, i) => {
        const run = gait(actor, 1 + i / 240, 0)
        const { ankle, heel } = run.foot(side)
        return { reach: run.root.x - ankle.x, height: ankle.z, heel }
      })
      const peak = stride.findIndex((p, i) => i && p.height > 0.6 &&
        p.height > stride[i - 1].height && p.height > stride[i + 1]?.height)
      assert.ok(peak > 0 && stride[peak].reach < -0.2)
      const sweep = stride.slice(peak).find(p => p.reach > 0.38)
      assert.ok(sweep && sweep.height > 0.22 && sweep.heel < 0.36)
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
    assert.ok(fraction > 0.28 && fraction < 0.56)
    assert.ok(heights.at(-1) > low + 0.01)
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

// Pitchers of both kinds of windup, each with a motion of his own.
const forms = Array.from({ length: 40 }, (_, id) => pitchingForm(id))
const kinds = ['rocker', 'side'].map((kind) => forms.filter((form) => form.windup === kind))
const everyone = [
  ...forms.map((form) => ['windup', form]),
  ...forms.slice(0, 10).map((form) => ['stretch', form]),
]

function pitch(side, mode, form) {
  const actor = { throwingSide: side, track: [[0, [0, 0, 0], 0]], fielding: true }
  const style = { stature: 1, build: 1, delivery: form }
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

test('with empty bases some step back first and most start side-on, as with runners on', () => {
  const [rockers, others] = kinds
  assert.ok(rockers.length && others.length > rockers.length)
  for (const side of [-1, 1]) {
    const lead = side > 0 ? 0 : 1
    const front = (mode, form, t) => pitch(side, mode, form).at(t).legs[lead].ankle.y
    for (const form of rockers) {
      assert.ok(Math.max(...[-1.9, -1.8, -1.7, -1.6].map((t) => front('windup', form, t))) > 0.2)
      assert.ok(front('stretch', form, -1.4) < -0.25)
    }
    for (const form of others) {
      // He does not move before he lifts that foot.
      for (const t of [-2.3, -1.8, form.lift - 0.02])
        assert.ok(Math.abs(front('windup', form, t) + form.width) < 1e-6)
    }
  }
})

test('the hands rise with the knee and the rear leg counterbalances the finish', () => {
  for (const side of [-1, 1]) {
    const lead = side > 0 ? 0 : 1
    for (const [mode, form] of everyone) {
      const { at } = pitch(side, mode, form)
      const lift = at(mode === 'stretch' ? -0.66 : form.top)
      const start = at(-2.4)
      // Some men lift them to the face and some hardly at all.
      const own = (form.raise - form.setHands) * (mode === 'stretch' ? 0.5 : 1)
      assert.ok(own > 0.03 && lift.arms[lead].hand.z > start.arms[lead].hand.z + 0.4 * own)
      assert.ok(lift.arms[lead].hand.distanceTo(lift.arms[1 - lead].hand) < 0.12)
      const finish = at(0.26)
      const rear = finish.legs[1 - lead]
      assert.ok(finish.neck.y < finish.legs[lead].ankle.y)
      assert.ok(rear.ankle.z > rear.knee.z && rear.ankle.y > rear.hip.y)
      assert.ok(at(0.18).neck.z < finish.neck.z)
      assert.ok(at(0.45).neck.z > finish.neck.z)
      assert.deepEqual(at(0.26), finish)
    }
  }
})

test('the pitcher brakes over the plant, turns hips before chest and hits the release', () => {
  for (const side of [-1, 1]) {
    for (const [mode, form] of everyone) {
      const { at, release } = pitch(side, mode, form)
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

test('a spring reaches both keys at rest and settles after follow-through', () => {
  const { damping } = motionConfig
  try {
    for (const ratio of [0.7, 1, 1.4]) {
      motionConfig.damping = 2 * Math.sqrt(motionConfig.stiffness) * ratio
      const frames = Array.from({ length: 301 }, (_, i) => spring(i / 1000, 0, 0.3))
      assert.equal(frames[0], 0)
      assert.equal(frames.at(-1), 1)
      assert.ok(frames.every((x, i) => !i || x >= frames[i - 1]))
      const middle = frames[130] - frames[129]
      assert.ok(frames[1] < middle / 20 && 1 - frames.at(-2) < middle / 20)
    }
  } finally {
    motionConfig.damping = damping
  }
  assert.equal(followThrough(0), 0)
  assert.ok(followThrough(0.25) > 0.8)
  assert.equal(followThrough(0.6), 0)
})

test('stride phase tracks metres through a speed change and ignores vertical travel', () => {
  const actor = { track: [[0, [0, 0, 0]], [1.1, [-3.3, 0, 8]], [3, [-16.6, 0, 0]]] }
  const at = t => gait(actor, t, 0)
  const before = at(1.09)
  const knot = at(1.1)
  const after = at(1.11)
  assert.equal(before.beat, after.beat)
  assert.ok(Math.abs((after.phase - knot.phase) / (knot.phase - before.phase) - 7 / 3) < 1e-6)
  assert.equal(groundDistance(actor.track, 1.1), 3.3)
  assert.deepEqual(at(1.09).foot(1), before.foot(1))
})

test('a break and a cut load the legs early, then the stopped shoes hold their prints', () => {
  const actor = {
    id: 6, fielding: true,
    track: [[0, [9, 0, 0]], [1, [9, 0, 0]], [2, [3, 0, 0]], [3, [3, 6, 0]], [4, [3, 6, 0]]],
  }
  const play = { actors: [actor], ball: [[0, [0, 0, 0], [0, 0, 0]]] }
  const pose = t => playerPose(play, actor, t, 0, [], 27.432)
  const ready = pose(0.5)
  const load = pose(0.85)
  assert.ok(ready.pelvis.z - load.pelvis.z > 0.02)
  assert.ok(load.neck.x < ready.neck.x && load.hipPitch > ready.hipPitch)
  const cut = weightShift(t => new V(Math.max(0, 2 - t), Math.max(0, t - 2), 0).multiplyScalar(6), 1.85)
  assert.ok(cut.dip > 0.02 && cut.tilt.y > 0 && cut.tilt.x > 0)
  const stopped = pose(3.6)
  for (const t of [4, 3.8, 3.7])
    pose(t).legs.forEach((leg, i) => {
      assert.ok(leg.ankle.distanceTo(stopped.legs[i].ankle) < 1e-8)
      assert.equal(leg.heel, 0)
    })
  assert.deepEqual(pose(0.85), load)
})

test('sampling a run without the plant foot cannot change the crossover landing', () => {
  const actor = { track: [[0, [1, 0, 0]], [0.5, [1, 0, 0]], [1.5, [4, 3, 0]]] }
  const plant = new V(1.035, 0.47, 0.092)
  const landing = (runner, anchor) =>
    gait(runner, 0.7, 0.7, { base: 27.432, plant: anchor }).foot(-1).ankle
  const expected = landing(structuredClone(actor), plant)
  const preview = landing(actor)
  assert.ok(preview.distanceTo(expected) > 0.1)
  assert.deepEqual(landing(actor, plant), expected)
  assert.deepEqual(landing(actor), preview)
})

test('the rear heel rises over fixed front studs before either throwing hand releases', () => {
  for (const side of [-1, 1]) {
    const actor = { track: [[0, [0, 0, 0]], [3, [0, 0, 0]]] }
    const event = { actor, at: 1, throwAt: 1.75, target: forward(0), height: 1 }
    const sample = () => ({
      throwingSide: side, speed: 0, low: 0, heading: 0, hips: 0, pelvis: new V(0, 0, 0.9),
    })
    const shoe = dt => pickupSteps(event, event.throwAt + dt, sample).foot(side, sample().pelvis, 0)
    const stud = foot => foot.ankle.clone().addScaledVector(forward(foot.toe), -studShift(foot.heel)).setZ(0)
    const flat = shoe(-0.17)
    assert.equal(flat.heel, 0)
    for (let ms = -160; ms <= -30; ms += 5) {
      const rear = shoe(ms / 1000)
      assert.ok(stud(flat).distanceTo(stud(rear)) < 1e-7)
      assert.ok(Math.abs(rear.ankle.z - soleHeight(rear.heel)) < 1e-7)
    }
    assert.ok(shoe(-0.03).heel > 0.25)
    assert.ok(shoe(0).ankle.z > shoe(-0.03).ankle.z)
  }
})

test('a set outfield throw trails the cleat behind the hip and lands on the planned print', () => {
  for (const side of [-1, 1]) {
    const actor = { track: [[0, [0, 0, 0]], [3, [0, 0, 0]]] }
    function step(outfield, speed) {
      const event = { actor, at: 1, throwAt: 1.9, target: forward(0), height: 1 }
      const sample = () => ({
        outfield, throwingSide: side, speed, low: 0, heading: 0, hips: 0, pelvis: new V(0, 0, 0.9),
      })
      return dt => pickupSteps(event, event.throwAt + dt, sample).foot(side, sample().pelvis, 0).ankle
    }
    const set = step(true, 0)
    const running = step(true, 5)
    const peak = set(0.15)
    assert.ok(peak.x > 0.34 && peak.z > 0.55)
    assert.ok(peak.z > running(0.15).z + 0.12)
    // On film that foot is up behind him for half a second.
    assert.ok(set(0.51).distanceTo(set(0.56)) < 1e-8)
    assert.ok(set(0.51).z < 0.1)
    assert.deepEqual(set(0.15), peak)
  }
})
