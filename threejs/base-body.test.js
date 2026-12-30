import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Box3, Group, Quaternion, Skeleton, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { baseBody } from './athlete.js'
import { momentAt, stagedPlay } from './moment.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { batReleaseTime } from './bat-drop.js'
import { bareBatting, releaseFromGrip } from './rigid-bat.js'
import { BOTTOM_GRIP, HANDLE } from './grips.js'
import { bodyProportions, buildIndividualBody } from './rigid-body.js'
import { umpires } from './umpires.js'

const bytes = Uint8Array.from(readFileSync('public/models/athlete.glb'))
const { scene } = await new GLTFLoader().parseAsync(bytes.buffer, '')
const asset = { scene, maps: {}, baseBody: baseBody(scene) }
const { plays, park } = JSON.parse(readFileSync('public/replay.json'))

test('model 2 keeps its torso and legs when the umpire uniform is fitted', () => {
  const parts = ['Face', 'Eyes', 'Shirt', 'Leggings', 'Arm_l', 'Arm_r', 'Hand_l', 'Hand_r']
  const source = name => scene.getObjectByName(name).geometry
  const count = parts.reduce((n, name) => n + source(name).index.count, 0)
  const neutral = asset.baseBody()
  const positions = neutral.attributes.position.array.slice()
  const crew = umpires()
  assert.ok(crew.length)
  for (const umpire of crew) {
    const world = new Group()
    const move = playerRig(world, asset, umpire, 1)
    assert.ok(world.getObjectByName('jersey'))
    assert.equal(world.getObjectByName('base-body'), undefined)
    move.dispose()
  }
  assert.equal(neutral.index.count, count)
  assert.deepEqual(neutral.attributes.position.array, positions)
  for (const [i, side] of ['l', 'r'].entries())
    assert.equal(asset.baseBody(i).index.count, count - source('Hand_' + side).index.count)
})

test('only cleats and a fielding mitt follow the review body in both camera ranges', () => {
  const roles = new Set()
  assert.ok(plays.length)
  for (const recorded of plays) {
    const play = stagedPlay(recorded, park)
    const info = review(play)
    const poseAt = t => momentAt(play, t, info, park, false, false, false).poseOf
    const atRelease = poseAt(0)
    for (const actor of play.actors) {
      const role = actor.fielding ? actor.id & 127 : actor.id === play.batter ? 'batter' : 'runner'
      if (roles.has(role)) continue
      roles.add(role)
      const { mirror, gloveArm } = atRelease(actor)
      const frames = []
      for (const far of [false, true]) {
        const world = new Group()
        const move = playerRig(world, asset, actor, mirror, gloveArm, far)
        const body = world.getObjectByName('base-body')
        const shoes = world.getObjectsByProperty('name', 'cleat')
        const glove = world.getObjectByName('mitt')
        assert.equal(shoes.length, 2)
        assert.equal(!!glove, actor.fielding)
        assert.equal(world.getObjectsByProperty('isMesh', true).length, glove ? 4 : 3)
        assert.equal(body.skeleton.bones.length, 53)
        assert.equal(body.geometry.index.count, asset.baseBody(gloveArm).index.count)
        function sample(t) {
          const pose = poseAt(t)(actor)
          const fk = move(pose, t)
          world.updateMatrixWorld()
          const rig = world.children[0]
          const fkAnkles = ['foot_l', 'foot_r'].map((name) =>
            rig.worldToLocal(new Vector3().setFromMatrixPosition(world.getObjectByName(name).matrixWorld)),
          )
          shoes.forEach((shoe, i) => assert.ok(shoe.position.distanceTo(fkAnkles[i]) < 1e-6))
          if (glove) assert.ok(glove.position.distanceTo(fk.hands[gloveArm]) < 1e-6)
          const head = world.getObjectByName('head').matrixWorld
          const expectedScale = actor.physique?.stature ?? 1
          for (let c = 0; c < 3; c++)
            assert.ok(Math.abs(new Vector3().setFromMatrixColumn(head, c).length() - expectedScale) < 1e-6)
          return body.skeleton.bones.flatMap(b => b.matrixWorld.toArray())
        }
        const release = sample(0)
        assert.ok(release.every(Number.isFinite))
        sample(info.timing?.contact ?? play.duration)
        assert.deepEqual(sample(0), release)
        frames.push(release)
        move.dispose()
        assert.equal(world.children.length, 0)
      }
      assert.deepEqual(...frames)
    }
  }
  for (const role of ['batter', 1, 2, 3]) assert.ok(roles.has(role), 'missing role ' + role)
})

test('neutral bare build has a shallow lower chest, distinct neck and tapered legs', () => {
  const source = asset.baseBody()
  const original = source.attributes.position.array.slice()
  const bind = scene.getObjectByName('Field').skeleton
  const props = Object.fromEntries(Object.keys(bodyProportions({}, {})).map(key => [key, 1]))
  const copy = new Skeleton(bind.bones.map(bone => bone.clone(false)))
  const { geometry } = buildIndividualBody(source, bind, copy, props)
  assert.deepEqual(source.attributes.position.array, original)
  const pos = geometry.attributes.position
  // Sample horizontal bands of the neutral bind mesh in metres, independent
  // of vertex order, player selection and the recorded pose.
  function band(y, left, right) {
    const points = []
    for (let i = 0; i < pos.count; i++) {
      const x = pos.getX(i)
      if (x >= left && x <= right && Math.abs(pos.getY(i) - y) < 0.015)
        points.push(new Vector3().fromBufferAttribute(pos, i))
    }
    assert.ok(points.length, `empty section at ${y} m`)
    return new Box3().setFromPoints(points)
  }
  for (const side of [-1, 1]) {
    const chest = y => band(y, side < 0 ? -0.12 : 0.04, side < 0 ? -0.04 : 0.12).max.z
    assert.ok(chest(1.27) <= chest(1.34) + 0.005, 'lower pec projects beyond upper chest')
  }
  assert.ok(band(1.51, 0, 0.13).max.x < band(1.46, 0, 0.18).max.x)
  const width = y => band(y, 0, 0.29).getSize(new Vector3()).x
  assert.ok(width(0.72) > width(0.51), 'thigh tapers toward knee')
  assert.ok(width(0.36) > width(0.15), 'calf tapers toward ankle')
  geometry.dispose()
})

test('pitch delivery keeps the neck between chest and head and avoids shoulder windup', () => {
  let raised = 0
  for (const recorded of plays) {
    const play = stagedPlay(recorded, park)
    const info = review(play)
    for (const pitcher of play.actors.filter(a => a.fielding && (a.id & 127) === 1)) {
      const poseAt = t => momentAt(play, t, info, park, false, false, false).poseOf(pitcher)
      const { mirror, gloveArm } = poseAt(0)
      const world = new Group()
      const move = playerRig(world, asset, pitcher, mirror, gloveArm)
      const side = gloveArm === 0 ? '_r' : '_l'
      const shoulder = world.getObjectByName('upperarm' + side)
      const elbow = world.getObjectByName('lowerarm' + side)
      const wrist = world.getObjectByName('hand' + side)
      const neck = world.getObjectByName('neck_01')
      const head = world.getObjectByName('head')
      const axis = elbow.position.clone().normalize()
      for (let frame = -12; frame <= 14; frame++) {
        const t = frame / 96
        const fk = move(poseAt(t), t)
        world.updateMatrixWorld(true)
        const point = bone => new Vector3().setFromMatrixPosition(bone.matrixWorld)
        const hand = point(wrist)
        assert.ok(world.children[0].worldToLocal(hand).distanceTo(fk.wrists[1 - gloveArm]) < 1e-6)
        // A kink turns the neck away from the head and then back again.
        const chestQ = neck.parent.getWorldQuaternion(new Quaternion())
        const neckQ = neck.getWorldQuaternion(new Quaternion())
        const headQ = head.getWorldQuaternion(new Quaternion())
        const travel = chestQ.angleTo(neckQ) + neckQ.angleTo(headQ)
        assert.ok(travel <= chestQ.angleTo(headQ) + 1e-5, `neck reverses during delivery at ${t}`)
        if (point(wrist).z <= point(shoulder).z) continue
        raised++
        // Isolate axial roll from the swing that lifts the arm.
        const q = shoulder.quaternion
        const along = q.x * axis.x + q.y * axis.y + q.z * axis.z
        const twist = 2 * Math.atan2(Math.abs(along), Math.abs(q.w))
        assert.ok(twist < Math.PI / 2, `upper arm twists ${twist * 180 / Math.PI} degrees at ${t}`)
      }
      move.dispose()
    }
  }
  assert.ok(raised > 0, 'no deliveries with the throwing hand above the shoulder')
})

test('the bare batter keeps every active hand on the same handle through swing, carry and release', () => {
  let shared = 0, single = 0, dropped = 0
  const v = new Vector3()
  for (const recorded of plays) {
    const play = stagedPlay(recorded, park)
    const info = bareBatting(play, review(play))
    if (!info.batting) continue
    const actor = play.actors.find(a => a.id === play.batter)
    const poseAt = t => momentAt(play, t, info, park, false, false, false).poseOf(actor)
    const { mirror, gloveArm } = poseAt(0)
    const world = new Group()
    const move = playerRig(world, asset, actor, mirror, gloveArm)
    const body = world.getObjectByName('base-body')
    const skin = body.geometry.attributes.skinIndex
    const vertices = [[], []]
    for (let i = 0; i < skin.count; i++) {
      const name = body.skeleton.bones[skin.getX(i)].name
      if (/^(hand|thumb|index|middle|ring|pinky)_/.test(name)) vertices[name.endsWith('_r') ? 1 : 0].push(i)
    }
    const at = batReleaseTime(play, actor, info.batting)
    const end = at ?? info.batting.finish
    for (let frame = -10; frame / 60 <= end; frame++) {
      const t = frame / 60
      const pose = poseAt(t)
      const fk = move(pose, t)
      const active = pose.arms.map(a => !!a.grip && !a.release && !a.empty)
      assert.equal(!!fk.heldBat, active[1])
      if (!active[1]) continue
      if (active[0]) shared++
      else single++
      const { position, rotation } = fk.heldBat
      const axis = new Vector3(1, 0, 0).applyQuaternion(rotation)
      world.updateMatrixWorld(true)
      for (const i of [0, 1]) {
        if (!active[i]) continue
        const hand = fk.hands[i].clone()
        hand.x *= mirror
        hand.sub(position)
        if (i) assert.ok(Math.abs(hand.dot(axis) - BOTTOM_GRIP) < 1e-6)
        assert.ok(hand.clone().projectOnPlane(axis).length() < 0.001, `grip off handle at ${t}`)
        // Check the skin too. An anchor alone could be correct with floating fingers.
        let nearest = Infinity
        for (const k of vertices[i]) {
          body.getVertexPosition(k, v).applyMatrix4(body.matrixWorld).sub(position)
          if (Math.abs(v.dot(axis) - hand.dot(axis)) > 0.08) continue
          nearest = Math.min(nearest, v.projectOnPlane(axis).length())
          if (nearest <= HANDLE) break
        }
        assert.ok(nearest <= HANDLE + 0.002, `hand ${i} is clear of the wood at ${t}`)
      }
    }
    if (at != null) {
      const loose = releaseFromGrip(asset, actor, poseAt, at)
      const held = move(poseAt(at), at).heldBat
      assert.ok(held && loose)
      assert.ok(loose(0).position.distanceTo(held.position) < 1e-6)
      assert.ok(loose(0).rotation.angleTo(held.rotation) < 1e-6)
      assert.equal(move(poseAt(at + 0.01), at + 0.01).heldBat, null)
      dropped++
    }
    move.dispose()
  }
  assert.ok(shared && single && dropped, 'missing two hands, one hand or release')
})
