import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Group, Vector3 } from 'three'
import { outfieldAt, outfieldEvidence, outfieldIds, outfieldLayer } from './outfield-play.js'

const geometry = {
  version: 1,
  referenceMm: { height: 1800, upperArm: 300, forearm: 260, thigh: 440, shin: 430, spine: 500, sole: 270 },
  heightFractions: { ankleHeight: 0.04, hipHalf: 0.05, shoulderHalf: 0.105, shoulderDrop: 0.02, headOffset: 0.07 },
  limitsDeg: { elbow: 150, knee: 150, wrist: 60, lean: 30, pitch: 60 },
  glove: { wristToPocket: 0.12, pocketRadius: 0.06, rimRadius: 0.12 },
  cleat: { width: 0.1, height: 0.03, outline: [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] },
  bag: { axis: [1, 1, 0], side: 0.38, height: 0.08 },
  ballRadius: 0.0366,
}
const ID = 0x188

// A standing figure moved `x` m along the field's X axis.
function frame(t, x, glove) {
  const joints = Array.from({ length: 14 }, (_, i) => [x + 0.01 * i, 0.02 * i, 0.1 + 0.12 * i])
  const foot = y => ({ sole: [x, y, 0], forward: [0, -1, 0], gap: 50, load: 0.5, planted: true })
  return {
    t, joints, left: foot(-0.1), right: foot(0.1), root: [x, 0, 0], velocity: [1, 0, 0],
    ball: [x, -3, 5], inPocket: false, engaged: true,
    glove: glove ? { pocket: [x + 0.3, -0.4, 1.8], normal: [0, -0.6, 0.8], offset: 1, depth: 1 } : null,
  }
}

function play(frames, id = ID) {
  const man = {
    id, height: 1.85, armScale: 1, throws: 'Right', engaged: [1, 1.05],
    capsules: Array.from({ length: 13 }, (_, i) => ['Part' + i, 0.04 + 0.002 * i]), events: [], frames,
  }
  return { actors: [{ id: ID }], physicalOutfield: { version: 1, geometry, origin: [19.4, 19.4, 0], pitch: 0, men: [man] } }
}

const ticks = () => [frame(1, 0, false), frame(1.05, 1, true), frame(1.1, 2, true)]

test('a man is shown only while his measured frames cover the moment', () => {
  const p = play(ticks())
  assert.ok(outfieldEvidence(p))
  assert.equal(outfieldAt(p, 0.99), null)
  assert.equal(outfieldAt(p, 1.11), null)
  assert.deepEqual([...outfieldIds(outfieldAt(p, 1.02))], [ID])
  assert.equal(outfieldIds(null).size, 0)
})

test('his joints move between two live ticks and a glove is never invented', () => {
  const p = play(ticks())
  const { frame: before } = outfieldAt(p, 1.025).men[0]
  assert.ok(Math.abs(before.joints[3][0] - 0.53) < 1e-12)
  assert.ok(Math.abs(before.left.sole[0] - 0.5) < 1e-12)
  // Only the later tick measured a glove: nothing is drawn for the gap.
  assert.equal(before.glove, null)
  assert.equal(outfieldAt(p, 1).men[0].frame.glove, null)
  const { frame: up } = outfieldAt(p, 1.075).men[0]
  assert.ok(Math.abs(up.glove.pocket[0] - 1.8) < 1e-12)
  assert.deepEqual(outfieldAt(p, 1.05).men[0].frame.glove.pocket, [1.3, -0.4, 1.8])
})

test('a recording that is not whole is not used', () => {
  const short = ticks()
  short[1].joints.pop()
  assert.equal(outfieldEvidence(play(short)), null)
  const unordered = ticks()
  unordered[2].t = 1.05
  assert.equal(outfieldAt(play(unordered), 1.02), null)
  const faceless = ticks()
  faceless[1].glove.normal = [0, 0, 0]
  assert.equal(outfieldEvidence(play(faceless)), null)
  // A man who is not in the play's cast has no figure to replace.
  assert.equal(outfieldEvidence(play(ticks(), 0x199)), null)
  const old = play(ticks())
  old.physicalOutfield.version = 2
  assert.equal(outfieldEvidence(old), null)
  assert.equal(outfieldEvidence({ actors: [{ id: ID }] }), null)
})

test('the figure stands at the recorded joints and leaves with its frames', () => {
  const world = new Group()
  const draw = outfieldLayer(world)
  const p = play(ticks())
  const at = outfieldAt(p, 1.05)
  const models = draw(at)
  assert.equal(world.children.length, 1)
  const m = models.get(ID)
  world.updateMatrixWorld(true)
  // The head cap is the first link's first end: joint 13, in field axes.
  const head = m.figure.limbs[0].a.getWorldPosition(new Vector3())
  const want = new Vector3(...at.men[0].frame.joints[13]).add(new Vector3(19.4, 19.4, 0))
  assert.ok(head.distanceTo(want) < 1e-9)
  assert.ok(m.rim.visible && m.pocket.visible)
  const centre = m.pocket.getWorldPosition(new Vector3())
  assert.ok(centre.distanceTo(new Vector3(1.3 + 19.4, -0.4 + 19.4, 1.8)) < 1e-9)
  // The face of the pocket looks along the recorded normal.
  const face = new Vector3(0, 0, 1).applyQuaternion(m.pocket.quaternion)
  assert.ok(face.distanceTo(new Vector3(0, -0.6, 0.8)) < 1e-9)
  draw(outfieldAt(p, 1))
  assert.ok(!m.rim.visible && !m.pocket.visible)
  draw(null)
  assert.equal(world.children.length, 0)
})
