import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { handOver } from './defense.js'
import { HIP_HALF, legTarget } from './legs.js'
import { forward, point } from './motion.js'

// A man on his feet at (x, y), who faces `heading`.
function standing(x, y, heading) {
  const pelvis = new V(x, y, 0.95)
  const at = (side, wide, ahead, up) => point(pelvis, heading, side * wide, ahead, up)
  return {
    pelvis, neck: at(1, 0, 0, 0.55), hips: heading, chest: heading, head: heading, look: 0,
    glove: { weight: 0, angle: heading }, gloveArm: 1,
    legs: [-1, 1].map((side) =>
      legTarget(at(side, HIP_HALF, 0, 0), at(side, 0.15, 0.05 * side, 0).setZ(0.092), heading + side * 0.1, 0, heading, 0.443, 0)),
    arms: [-1, 1].map((side) => ({
      shoulder: at(side, 0.2, 0, 0.5), elbow: at(side, 0.25, -0.1, 0.25), hand: at(side, 0.25, 0.1, 0.05),
    })),
  }
}

// He goes from one play into the next while he moves on and turns. Each knee has
// to stay over its own shoe, wherever the two bodies are.
test('knees stay over the shoes as a man steps from one play into the next', () => {
  for (const x of [-0.8, 0.8])
    for (const way of [-2, -1, 0, 1, 2]) {
      const [from, to] = [standing(0, 0, 0), standing(x, 0.3, way)]
      for (let k = 0; k <= 1; k += 0.02)
        for (const { hip, knee, ankle, toe, length } of handOver(from, to, k, way).legs) {
          const label = `to ${x} m, turn ${way}, at ${k.toFixed(2)}`
          const out = knee.clone().sub(hip.clone().lerp(ankle, 0.5)).setZ(0)
          if (out.length() > 0.1)
            assert.ok(out.angleTo(forward(toe)) < 0.9, `${label}: knee ${out.angleTo(forward(toe)).toFixed(2)} rad off the shoe`)
          assert.ok(hip.distanceTo(ankle) < 2.05 * length, `${label}: leg ${hip.distanceTo(ankle).toFixed(3)} m`)
        }
    }
})
