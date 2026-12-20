import assert from 'node:assert/strict'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import test from 'node:test'
import { Group, Matrix4 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { dressAthlete } from './athlete.js'
import { profile } from './profiles.js'
import { kits } from './uniform.js'

const dir = 'public/models/'
const bytes = readFileSync(dir + 'athlete.glb')
const { scene } = await new GLTFLoader().parseAsync(Uint8Array.from(bytes).buffer, '')
const source = { scene, maps: {} }

test('the shared athlete has a valid neutral bind and four normalized weights per vertex', () => {
  scene.updateMatrixWorld()
  const { skeleton } = scene.getObjectByName('Face')
  assert.equal(skeleton.bones.length, 53)
  for (const [i, bone] of skeleton.bones.entries()) {
    const transform = new Matrix4().multiplyMatrices(bone.matrixWorld, skeleton.boneInverses[i])
    const identity = new Matrix4().elements
    assert.ok(transform.elements.every((x, j) => Math.abs(x - identity[j]) < 0.000001))
  }
  scene.traverse((part) => {
    if (!part.isSkinnedMesh) return
    const { skinIndex, skinWeight, position } = part.geometry.attributes
    for (let i = 0; i < position.count; i++) {
      let sum = 0
      for (let j = 0; j < 4; j++) {
        assert.ok(skinIndex.getComponent(i, j) < skeleton.bones.length)
        sum += skinWeight.getComponent(i, j)
      }
      assert.ok(Math.abs(sum - 1) < 0.000001)
    }
  })
  const total = readdirSync(dir).reduce((n, name) => n + statSync(dir + name).size, 0)
  assert.ok(total < 2 * 1024 * 1024, total + ' bytes in the player download')
})

test('teammates share geometry and have independent bones, facial blends and glove hands', () => {
  const group = new Group()
  const make = (id, glove) =>
    dressAthlete(group, source, profile({ id, fielding: true }), kits[0], false, glove)
  const a = make(1, 1)
  const b = make(2, 0)
  a.detail(0, 500)
  b.detail(0, 500)
  const [first, second] = group.children
  const face = first.getObjectByName('Face')
  const other = second.getObjectByName('Face')
  assert.equal(face.geometry, other.geometry)
  assert.notDeepEqual(face.morphTargetInfluences, other.morphTargetInfluences)
  assert.notEqual(a.skeleton.bones[0], b.skeleton.bones[0])
  assert.equal(first.getObjectByName('Hand_l').visible, true)
  assert.equal(second.getObjectByName('Hand_l').visible, false)
  a.detail(1, 90)
  assert.equal(first.getObjectByName('FaceLow').visible, true)
  assert.equal(other.visible, true)
})

test('all eight roster faces use their own atlas and keep their shape across a blink', () => {
  const shapes = new Set()
  for (let id = 0; id < 8; id++) {
    const style = profile({ id, fielding: false })
    const group = new Group()
    const key = 'skin' + style.face
    assert.equal(readFileSync(dir + key + '.webp').toString('ascii', 8, 12), 'WEBP')
    const atlas = { name: key }
    const { detail } = dressAthlete(group, { scene, maps: { [key]: atlas } }, style, kits[0], true)
    const face = group.getObjectByName('Face')
    assert.equal(face.material.map, atlas)
    const { morphTargetDictionary: names, morphTargetInfluences: pose } = face
    assert.ok(pose.every(Number.isFinite))
    assert.equal(pose[names.Trim] === 1, style.beard === 'beard')
    const initial = [...pose]
    shapes.add(JSON.stringify(initial))
    detail(-1.45 - (style.number % 9) / 18, 500)
    assert.ok(pose[names.Blink] > 0.99)
    detail(0, 500)
    assert.deepEqual(pose, initial)
  }
  assert.equal(shapes.size, 8)
})

test('hair stays visible when the face switches detail in either direction', () => {
  const group = new Group()
  const { detail } = dressAthlete(group, source, profile({ id: 1, fielding: true }), kits[0], false, 0)
  for (const density of [190, 189, 90, 190]) {
    detail(0, density)
    assert.equal(group.getObjectByName('FaceLow').visible, density < 190)
    assert.equal(group.getObjectByName('Hair').visible, true)
  }
})
