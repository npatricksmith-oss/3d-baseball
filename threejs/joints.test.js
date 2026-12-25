import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Group, Matrix3, Matrix4, Quaternion, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { inning, rareFielding, reel } from './pool-games.js'
import { fieldingAt } from './tags.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'
import { profile } from './profiles.js'
import { playerPose } from './defense.js'
import { easeDown } from './ease-down.js'
import { setupStart, swingPose } from './swing.js'
import { fitToBase } from './motion.js'
import { playerRig } from './rig.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)
// As the scene draws them: a man still on the run when the recording stops
// slows down over a few steps.
const { park, plays: recorded } = reel()
const plays = recorded.map((play, i) => easeDown(play, park, recorded[i + 1]))
const degrees = 180 / Math.PI
const hz = 60
const axis = (q, x, y, z) => new V(x, y, z).applyQuaternion(q)
const angle = (u, v) => u.angleTo(v) * degrees
const lateral = (v, side) => Math.abs(angle(v, side) - 90)

// The world matrices contain nonuniform scaling along each limb.
// Polar decomposition removes that stretch before comparing rotations.
// Comparing the raw local matrices would include the parent's inverse scale.
function rotation(m) {
  const a = new Matrix3().setFromMatrix4(m)
  const inverse = new Matrix3()
  for (let i = 0; i < 4; i++) {
    inverse.copy(a).invert().transpose()
    for (let j = 0; j < 9; j++) a.elements[j] = (a.elements[j] + inverse.elements[j]) / 2
  }
  return new Quaternion().setFromRotationMatrix(new Matrix4().setFromMatrix3(a)).normalize()
}

// Limits are for the animation, in degrees and metres. Test the skeleton
// itself, including the trailing leg above the belt and both batting boxes.
const limits = {
  thigh: [130, 30],
  calf: [151, 39],
  foot: [60, 32],
  ball: [1, 32],
}

// feetFirst extends the right leg and folds the left under the runner.
// The seat stays low and the left knee is above the hip while tucked.
// A missing touch time says nothing about whether he is still down.
function thighLimit(name, slide, t, pose) {
  if (name !== 'thigh_l' || !slide || t <= slide.start || t >= slide.up) return limits.thigh[0]
  const { hip, knee, ankle } = pose.legs[0]
  return pose.pelvis.z < 0.35 && knee.z > hip.z && ankle.z < hip.z ? 140 : limits.thigh[0]
}

test('only a tucked trailing thigh gets extra bend, with or without a touch', () => {
  const d = park.base / Math.SQRT2
  const start = 3
  const end = 3.5
  const runner = { id: 3, fielding: false, track: [
    [0, [d, d, 0], 0], [start, [2.4, 2 * d - 2.4, 0], 0],
    [end, [0, 2 * d, 0], 0], [end + 2, [0, 2 * d, 0], 0],
  ] }
  for (const at of [end - 0.07, null]) {
    const slide = { runner: runner.id, base: 2, start, at, end, up: end + 0.6 }
    const play = { actors: [runner], slides: [slide], duration: end + 2, ball: [[0, [0, 0, 0], [0, 0, 0]]] }
    const check = (t, expected) => {
      const pose = playerPose(play, runner, t, 0.3, [], park.base)
      const when = `touch ${at}, time ${t}`
      assert.equal(thighLimit('thigh_l', slide, t, pose), expected, 'trailing leg at ' + when)
      assert.equal(thighLimit('thigh_r', slide, t, pose), 130, 'leading leg at ' + when)
    }
    check(start, 130)
    check(end, 140)
    check(end + 0.1, 140)
    // Halfway through each recovery, still inside the old allowance.
    check(end + (at == null ? 0.59 : 0.3), 130)
    check(end + 1.1, 130) // Already upright, even before the old 1.18 s cutoff.
  }
})

function checkLeg(frame, s, stature, check) {
  const thigh = frame['thigh' + s].at
  const knee = frame['calf' + s].at
  const ankle = frame['foot' + s].at
  const upper = knee.clone().sub(thigh)
  const shin = ankle.clone().sub(knee)
  const foot = frame['foot' + s].world
  const hinge = axis(foot, 1, 0, 0)
  const toe = axis(foot, 0, 0, 1)
  const up = axis(foot, 0, 1, 0)
  const belt = axis(frame.pelvis.world, 1, 0, 0)
  const plane = upper.clone().cross(shin)
  check('knee bend' + s, angle(upper, shin), 3, 146)
  check('knee direction' + s, angle(plane, hinge), 0, 50)
  check('hip spread' + s, lateral(upper, belt), 0, 60)
  check('ankle tilt' + s, lateral(shin, hinge), 0, 34)
  check('ankle flex' + s, Math.atan2(-shin.dot(toe), -shin.dot(up)) * degrees, -60, 43)
  check('knee height' + s, knee.z, 0.075, 1.65)
  check('thigh length' + s, upper.length() / stature, 0.4, 0.516)
  check('shin length' + s, shin.length() / stature, 0.4, 0.516)
}

// Use the final possession pose, including the glove correction applied
// after playerPose, and measure the same bone origins the viewer draws.
function defenderAt(play, { events, timing }, event) {
  const contact = timing?.contact ?? events[0].at
  const { actor } = event
  const world = new Group()
  const { mirror, gloveArm } = playerPose(play, actor, event.at, contact, events, park.base)
  const move = playerRig(world, { scene, maps: {} }, actor, mirror, gloveArm)
  const { bones } = world.getObjectByName('Face').skeleton
  return (t) => {
    const held = fieldingAt(play, events, t, contact, park.base)
    const pose = held?.pose ?? playerPose(play, actor, t, contact, events, park.base)
    for (const leg of pose.legs) fitToBase(leg, park.base)
    move(pose, t)
    world.updateMatrixWorld()
    const bone = (name) => new V().setFromMatrixPosition(bones.find((b) => b.name === name).matrixWorld)
    return { bone, ball: held?.ball, pose }
  }
}

// Share the same set of recordings. Either team can supply either action.
function* pitches() {
  for (const [seed, number] of [[23, 1], [3, 4], [7, 1]]) yield* inning(seed, number)
}

test('the catcher stays in his crouch receiving a low strike', () => {
  let checked = 0
  for (const play of pitches()) {
    if (!['SwingingStrike', 'CalledStrike'].includes(play.pitch.call)) continue
    if (!play.catches[0]?.receive) continue
    const info = review(play)
    const [event] = info.events
    if (event.height >= 0.25) continue
    const frame = defenderAt(play, info, event)
    const { stature } = profile(event.actor)
    for (let i = -24; i <= Math.ceil((play.duration - event.at) * hz); i++) {
      const t = Math.min(event.at + i / hz, play.duration)
      const { bone, ball } = frame(t)
      if (i === 0) assert.ok(ball.distanceTo(event.point) < 0.001)
      assert.ok(bone('pelvis').z > 0.3 * stature, 'hips at ' + t)
      for (const side of ['_l', '_r']) {
        const knee = bone('calf' + side)
        assert.ok(knee.z < bone('neck_01').z)
        assert.ok(knee.distanceTo(bone('thigh' + side)) >= 0.4 * stature)
      }
    }
    checked++
  }
  assert.ok(checked, 'no low strikes received')
})

test('a long tag reaches the runner without stretching the torso', () => {
  let checked = 0
  for (const play of [...pitches(), ...rareFielding.longTags]) {
    const info = review(play)
    const event = info.events.at(-1)
    if (!event || event.throwAt != null) continue
    for (const tag of event.tags) {
      const runner = play.actors.find((a) => a.id === tag.runner)
      const { stature } = profile(event.actor)
      const target = poseAt(runner.track, tag.at).position
      const holder = poseAt(event.actor.track, tag.at).position
      // The glove stops 17 cm short of the runner's centre. A full stride
      // begins when the remaining reach is 1.45 m for an average build.
      if (holder.distanceTo(target) - 0.17 < 1.45 * stature) continue
      const frame = defenderAt(play, info, event)
      for (let i = -16; i <= Math.ceil((play.duration - tag.at) * hz); i++) {
        const t = Math.min(tag.at + i / hz, play.duration)
        if (t < event.at) continue
        const { bone, ball, pose } = frame(t)
        const spine = bone('pelvis').distanceTo(bone('neck_01')) / stature
        assert.ok(spine >= 0.463 && spine <= 0.59, 'torso at ' + t + ' measured ' + spine)
        for (const side of ['_l', '_r']) {
          const knee = bone('calf' + side)
          for (const end of ['thigh', 'foot']) {
            const length = knee.distanceTo(bone(end + side)) / stature
            assert.ok(length >= 0.4 && length <= 0.516, end + ' at ' + t)
          }
        }
        assert.ok(ball.distanceTo(pose.arms[pose.gloveArm].hand) < 0.001)
        if (i === 0) {
          // A long lean needs a planted foot on the runner's side of the belt.
          const lead = bone(pose.gloveArm ? 'foot_r' : 'foot_l')
          assert.ok(lead.z < 0.15)
          assert.ok(lead.sub(bone('pelvis')).setZ(0).dot(ball.clone().sub(pose.pelvis)) > 0)
          // The pocket is a mitt and half a body from his centre (body-tag.js).
          assert.ok(ball.clone().setZ(0).distanceTo(target) < 0.45)
        }
      }
      checked++
    }
  }
  assert.ok(checked, 'no long tags')
})

for (const play of plays) {
  test('joint ranges and continuity at 60 Hz for every player on play ' + play.index, () => {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      const pose = (t) =>
        timing && actor.id === play.batter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing?.contact ?? 0, events, park.base)
      const { mirror, gloveArm } = pose(0)
      const world = new Group()
      const move = playerRig(world, { scene, maps: {} }, actor, mirror, gloveArm)
      const { bones } = world.getObjectByName('Face').skeleton
      const flip = new Matrix4().makeScale(mirror, 1, 1)
      const { stature } = profile(actor)
      let previous
      const slide = play.slides?.find((s) => s.runner === actor.id)
      for (let j = Math.round(setupStart * hz); j <= Math.ceil(play.duration * hz); j++) {
        const t = Math.min(j / hz, play.duration)
        const p = pose(t)
        for (const leg of p.legs) fitToBase(leg, park.base)
        move(p, t)
        world.updateMatrixWorld()
        const check = (name, value, min, max) => {
          if (!(value >= min && value <= max))
            assert.fail(
              'player ' +
                actor.id +
                ' at ' +
                t.toFixed(4) +
                ' s, ' +
                name +
                ' measured ' +
                value.toFixed(3) +
                ' outside [' +
                min +
                ', ' +
                max +
                ']',
            )
        }
        const frame = {}
        for (const b of bones) {
          const key = b.name.replace(/_[lr]$/, '')
          if (!limits[key] && b.name !== 'pelvis') continue
          const m = new Matrix4().multiplyMatrices(flip, b.matrixWorld)
          check(b.name + ' determinant', m.determinant(), 0.001, 5)
          frame[b.name] = { at: new V().setFromMatrixPosition(m), world: rotation(m) }
        }
        for (const b of bones) {
          const limit = limits[b.name.replace(/_[lr]$/, '')]
          if (!limit) continue
          const joint = frame[b.name]
          joint.local = frame[b.parent.name].world.clone().invert().multiply(joint.world)
          const most = b.name.startsWith('thigh') ? thighLimit(b.name, slide, t, p) : limit[0]
          check(b.name + ' range', joint.local.angleTo(new Quaternion()) * degrees, 0, most)
          if (!previous) continue
          for (const space of ['local', 'world']) {
            const delta = previous[b.name][space].angleTo(joint[space]) * degrees
            check(b.name + ' ' + space + ' change', delta, 0, limit[1])
          }
        }
        for (const s of ['_l', '_r']) checkLeg(frame, s, stature, check)
        previous = frame
      }
    }
  })
}
