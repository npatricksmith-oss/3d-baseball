import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { baseBody } from './athlete.js'
import { momentAt, stagedPlay } from './moment.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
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
