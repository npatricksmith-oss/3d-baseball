import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Matrix4, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { playerRig } from './rig.js'
import { crouch } from './seat.js'
import { sideChangePose } from './side-change.js'
import { kits } from './uniform.js'

const bytes = readFileSync('public/models/athlete.glb')
const { scene } = await new GLTFLoader().parseAsync(Uint8Array.from(bytes).buffer, '')
const source = { scene, maps: {} }

// A man who jogs across the field, so that his legs go apart and together.
function jogger(far = false) {
  const world = new Group()
  const actor = { id: 256 + 5, fielding: true, number: 42 }
  const move = playerRig(world, source, actor, 1, 0, far, kits)
  const mover = { actor, gloveArm: 0, from: new Vector3(), to: new Vector3(-14, 0, 0),
    speed: 4.5, depart: 0, arrive: 4, finalFacing: 0 }
  const at = (t) => {
    move(sideChangePose(mover, t), t)
    world.updateMatrixWorld(true)
    const named = (name) => {
      const found = []
      world.traverse((part) => part.name === name && found.push(part))
      return found
    }
    return { seat: named('seat'), legs: named('trousers') }
  }
  return at
}

const apart = (a, b) => Math.max(...a.elements.map((value, i) => Math.abs(value - b.elements[i])))

test('the near body has one piece of cloth between the legs, the far body has none', () => {
  assert.equal(jogger()(1).seat.length, 1)
  assert.equal(jogger(true)(1).seat.length, 0)
})

test('the cloth between the legs moves with the thigh and the belt of each leg', () => {
  const at = jogger()
  const mirror = new Matrix4().makeScale(1, -1, 1)
  let strides = 0
  for (let t = 0.4; t < 3.6; t += 0.2) {
    const { seat, legs } = at(t)
    const [thigh, belt, otherThigh, otherBelt] = seat[0].skeleton.bones
    const [, , leftThigh, leftBelt] = legs[0].skeleton.bones
    const [, , rightThigh, rightBelt] = legs[1].skeleton.bones
    assert.ok(apart(thigh.matrixWorld, leftThigh.matrixWorld) < 1e-9, `left thigh at ${t}`)
    assert.ok(apart(belt.matrixWorld, leftBelt.matrixWorld) < 1e-9, `left belt at ${t}`)
    assert.ok(apart(otherThigh.matrixWorld, rightThigh.matrixWorld.clone().multiply(mirror)) < 1e-9, `right thigh at ${t}`)
    assert.ok(apart(otherBelt.matrixWorld, rightBelt.matrixWorld.clone().multiply(mirror)) < 1e-9, `right belt at ${t}`)
    // A stride: the two thighs are not turned alike.
    if (apart(leftThigh.matrixWorld, rightThigh.matrixWorld.clone().multiply(mirror)) > 0.05) strides++
  }
  assert.ok(strides > 0, 'the man made no stride')
})

// The size of a bone's own scale along the leg and across it: the lower part's bones are the
// first four, made short and narrow.
const size = (bone) => new Vector3().setFromMatrixScale(bone.matrix).z
const width = (bone) => new Vector3().setFromMatrixScale(bone.matrix).x

test('the cloth below the crotch has no size on a man who jogs', () => {
  const at = jogger()
  for (let t = 0.4; t < 3.6; t += 0.2) {
    const { seat } = at(t)
    const bones = seat[0].skeleton.bones
    assert.equal(bones.length, 8)
    for (let k = 0; k < 4; k++) {
      assert.ok(size(bones[4 + k]) < 0.01 * size(bones[k]), `bone ${k} at ${t}`)
      assert.ok(width(bones[4 + k]) < 0.01 * width(bones[k]), `width of bone ${k} at ${t}`)
    }
  }
})

test('the cloth below the crotch opens in a crouch and stays shut in a stride', () => {
  const thigh = (side, forward) => new Vector3(forward, side, Math.sqrt(Math.max(0, 1 - forward ** 2 - side ** 2)))
  // A man who stands: thighs almost straight down.
  assert.equal(crouch(thigh(0.07, 0.1), thigh(-0.07, 0.1)), 0)
  // A deep crouch: both knees far forward and apart.
  assert.equal(crouch(thigh(0.55, 0.82), thigh(-0.55, 0.82)), 1)
  // More bend opens it more.
  assert.ok(crouch(thigh(0.5, 0.72), thigh(-0.5, 0.72)) < crouch(thigh(0.5, 0.78), thigh(-0.5, 0.78)))
  // A stride to the side with the rear leg straight, and a stride forward.
  assert.equal(crouch(thigh(0.6, 0.8), thigh(-0.6, 0.1)), 0)
  assert.equal(crouch(thigh(0.05, 0.8), thigh(-0.05, -0.5)), 0)
})
