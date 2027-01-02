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
  return { actors: [{ id: ID }], physicalOutfield: { version: 1, geometry, tick: 0.05, origin: ORIGIN, pitch: 0, men: [man] } }
}
const ORIGIN = [19.4, 19.4, 0]
const near = (a, b, eps = 1e-12) => a.every((x, i) => Math.abs(x - b[i]) < eps)
// A live tick for which Rust solved no pose.
const gap = (t, x) => ({ t, missing: true, ball: [x, -3, 5], inPocket: false, engaged: true })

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
  // Without the live tick the viewer cannot tell neighbours from a gap.
  const untimed = play(ticks())
  delete untimed.physicalOutfield.tick
  assert.equal(outfieldEvidence(untimed), null)
  // A tick marked as missing carries no pose of its own.
  const posedGap = ticks()
  posedGap[1].missing = true
  assert.equal(outfieldEvidence(play(posedGap)), null)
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

test('nothing measured is drawn across a tick without a pose', () => {
  // Rust solved no pose at 1.10: the tick is in the file as a gap.
  const marked = play([frame(1, 0, true), frame(1.05, 1, true), gap(1.1, 2), frame(1.15, 3, true), frame(1.2, 4, true)])
  assert.ok(outfieldEvidence(marked))
  assert.deepEqual([...outfieldIds(outfieldAt(marked, 1.03))], [ID])
  // The last measured tick before the gap is shown exactly as measured.
  assert.ok(near(outfieldAt(marked, 1.05).men[0].frame.glove.pocket, [1.3, -0.4, 1.8]))
  assert.ok(near(outfieldAt(marked, 1.15).men[0].frame.glove.pocket, [3.3, -0.4, 1.8]))
  for (const t of [1.06, 1.1, 1.14]) {
    const at = outfieldAt(marked, t)
    assert.deepEqual(at.men, [], `a figure at ${t}`)
    assert.deepEqual(at.gaps, [ID])
    assert.equal(at.ball, null)
    assert.equal(outfieldIds(at).size, 0)
  }
  assert.deepEqual([...outfieldIds(outfieldAt(marked, 1.17))], [ID])
  // The same tick left out of the file: its neighbours are not joined.
  const dropped = play([frame(1, 0, true), frame(1.05, 1, true), frame(1.15, 3, true), frame(1.2, 4, true)])
  const at = outfieldAt(dropped, 1.1)
  assert.deepEqual(at.men, [])
  assert.deepEqual(at.gaps, [ID])
  // At a measured tick he is shown as measured.
  assert.ok(near(outfieldAt(dropped, 1.05).men[0].frame.glove.pocket, [1.3, -0.4, 1.8]))
  // The layer draws no figure for a gap and says so once.
  const world = new Group()
  const draw = outfieldLayer(world)
  const warn = console.warn
  const said = []
  console.warn = text => said.push(text)
  try {
    draw(outfieldAt(marked, 1.03))
    assert.equal(world.children.length, 1)
    draw(outfieldAt(marked, 1.1))
    draw(outfieldAt(marked, 1.12))
    assert.equal(world.children.length, 0)
  } finally {
    console.warn = warn
  }
  assert.equal(said.length, 1)
})

test('the ball is where Rust had it: the exact contact, the closing glove, control', () => {
  // The ball comes in, meets the pocket at 1.07 between two ticks, and he
  // has control at 1.12. Rust's ticks after 1.07 have it in the glove.
  const frames = [frame(1, 0, true), frame(1.05, 1, true), frame(1.1, 2, true), frame(1.15, 3, true)]
  frames[0].ball = [0, -3, 5]
  frames[1].ball = [1, -1.5, 3]
  frames[2].ball = [2.31, -0.41, 1.81]
  frames[2].inPocket = true
  frames[3].ball = [3.3, -0.4, 1.8]
  frames[3].inPocket = true
  const p = play(frames)
  const man = p.physicalOutfield.men[0]
  man.hit = { t: 1.07, kind: 'Pocket', point: [1.72, -0.43, 1.83] }
  man.control = 1.12
  man.until = 1.12
  const ball = t => outfieldAt(p, t).ball.toArray().map((x, i) => x - ORIGIN[i])
  // At a tick and at the contact itself, exactly what Rust recorded.
  assert.ok(near(ball(1.05), [1, -1.5, 3]))
  assert.ok(near(ball(1.07), man.hit.point))
  // Before the contact it flies to the contact point, not to the next tick.
  assert.ok(near(ball(1.06), [1.36, -0.965, 2.415]))
  // From the contact it goes with the glove.
  assert.ok(near(ball(1.1), [2.31, -0.41, 1.81]))
  // At control it is at the pocket, and the measured figure ends there.
  assert.ok(near(ball(1.12), [2.7, -0.4, 1.8]))
  assert.ok(near(outfieldAt(p, 1.12).men[0].frame.glove.pocket, [2.7, -0.4, 1.8]))
  assert.equal(outfieldAt(p, 1.1201), null)
})

test('a figure ends where Rust says its measurement ends', () => {
  // The ordinary model took this chase back at 1.05: the later ticks in
  // the file are not a reason to keep the figure.
  const p = play(ticks())
  p.physicalOutfield.men[0].until = 1.05
  assert.deepEqual([...outfieldIds(outfieldAt(p, 1.05))], [ID])
  assert.equal(outfieldAt(p, 1.06), null)
})
