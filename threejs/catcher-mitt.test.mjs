// Receiving target before release, as in seed 24770, pitch 26 (#505).
import assert from 'node:assert/strict'
import { Vector3 } from 'three'
import { solveArm } from './arms.js'
import { gloveRoll } from './defense.js'

for (const side of [-1, 1]) {
  for (const height of [-0.12, 0.04, 0.14]) {
    const shoulder = new Vector3(side * 0.17, 0, 1)
    const hand = new Vector3(0, 0.405, 1 + height)
    const elbow = shoulder.clone().lerp(hand, 0.5).add(new Vector3(side * 0.08, -0.09, -0.22))
    const glove = { roll: gloveRoll(1, 0), hinge: 0.92 }
    solveArm({ shoulder, hand, elbow }, shoulder.clone(), side, 1, glove)
    const fingers = new Vector3(0, 0, 1).applyMatrix4(glove.frame)
    const pocket = new Vector3(-1, 0, 0).applyMatrix4(glove.frame)
    assert.ok(fingers.z > 0.7, 'fingers point up')
    assert.ok(pocket.y > 0.5, 'pocket faces pitcher')
  }
}
assert.equal(gloveRoll(0, 0), -0.47)
