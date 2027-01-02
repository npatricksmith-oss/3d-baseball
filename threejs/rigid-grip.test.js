import assert from 'node:assert/strict'
import test from 'node:test'
import { Matrix4, Quaternion, Vector3 as V } from 'three'
import { BOTTOM_GRIP, batSlant } from './grips.js'
import { batFromHands, sharedReach } from './rigid-grip.js'
import { bareBatting, freeBat } from './rigid-bat.js'
import { BAT_COM, lowestBatPoint } from './bat-drop.js'

const x = new V(1, 0, 0)

test('two wrists move together by the nearest mutually reachable shift', () => {
  const one = sharedReach([new V(), new V(1.2, 0, 0)], [1, 1])
  assert.ok(one.distanceTo(new V(0.2, 0, 0)) < 1e-9)
  const both = sharedReach([new V(1, 0.6, 0), new V(1, -0.6, 0)], [1, 1])
  assert.ok(both.distanceTo(new V(0.2, 0, 0)) < 1e-9)
  const impossible = sharedReach([new V(-2, 0, 0), new V(2, 0, 0)], [1, 1])
  assert.ok(impossible.distanceTo(x) < 1e-9, 'bottom hand retains the bat when the other cannot reach')
})

test('the holding palm carries the knob through movement and mirroring until release', () => {
  for (const mirror of [-1, 1]) {
    const arm = { grip: x, slide: 1, palm: new Matrix4().makeRotationZ(batSlant[1] - Math.PI / 2) }
    const hands = [new V(1, 2, 3), new V(0, 1, 2)]
    const arms = [{ finishGrip: {} }, arm]
    for (const turn of [0, 0.7, 1.3]) {
      hands[1].add(new V(0.08, 0.03, -0.15))
      arm.palm.makeRotationZ(batSlant[1] - Math.PI / 2 + turn)
      const { position, rotation } = batFromHands(arms, hands, mirror)
      const axis = x.clone().applyQuaternion(rotation)
      assert.ok(axis.distanceTo(new V(mirror * Math.cos(turn), Math.sin(turn), 0)) < 1e-9)
      const handle = position.addScaledVector(axis, BOTTOM_GRIP)
      handle.x *= mirror
      assert.ok(handle.distanceTo(hands[1]) < 1e-9)
    }
    arm.release = 0.1
    assert.equal(batFromHands(arms, hands, mirror), null)
  }
})

test('a free bat inherits the grip motion, falls under gravity and rests on the dirt', () => {
  const last = { position: new V(0, 0, 1), rotation: new Quaternion() }
  const before = { position: new V(-0.02, 0, 0.99), rotation: new Quaternion() }
  const fly = freeBat(before, last, 0.01)
  assert.ok(fly(0).position.distanceTo(last.position) < 1e-9)
  const at = fly(0.1)
  assert.ok(at.position.distanceTo(new V(0.2, 0, 1.1 - 9.81 * 0.005)) < 1e-9)
  const rest = fly(5)
  const centre = rest.position.clone().addScaledVector(x.clone().applyQuaternion(rest.rotation), BAT_COM)
  assert.ok(Math.abs(lowestBatPoint(centre, rest.rotation)) < 1e-8)
  assert.deepEqual(fly(0.1), at)
})

test('a squared bunt keeps the split grip when a highlight omits the pitch details', () => {
  const info = { batting: { contact: 0.42, finish: 0.78, checked: true } }
  const bat = [-0.45, 0.36, 0.42, 0.48].map(t => [t, [0.3, 0.5, 1], [0, 0, 0, 1]])
  const { batting } = bareBatting({ bat }, info)
  assert.equal(batting.bunt.turns, bat[0][0])
  assert.equal(batting.checked, false)
  assert.equal(bareBatting({ bat, pitch: {} }, info), info)
  assert.equal(bareBatting({ bat: bat.slice(0, 2) }, { batting: { contact: 1, finish: 2 } }).batting.bunt, undefined)
  bat.at(-1)[2] = new Quaternion().setFromAxisAngle(new V(0, 0, 1), 1).toArray()
  assert.equal(bareBatting({ bat }, info), info)
})
