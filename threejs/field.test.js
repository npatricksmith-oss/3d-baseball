import test from 'node:test'
import assert from 'node:assert/strict'
import { baseGeometry, fenceGeometry, markings } from './field.js'

test('each chalk strip ends at its own foul pole in an asymmetric park', () => {
  const poles = [
    [-67, 67],
    [78, 78],
  ]
  const vertices = markings(poles).getAttribute('position')
  for (const [x, y] of poles) {
    const side = Math.sign(x)
    const end = []
    for (let i = 0; i < vertices.count; i++) {
      const u = vertices.getX(i),
        v = vertices.getY(i)
      if (side * u < 2) continue
      assert.ok(side * u + v <= side * x + y + 1e-5)
      end.push([u, v])
    }
    assert.equal(end.length, 2)
    assert.ok(Math.abs((end[0][0] + end[1][0]) / 2 - x) < 1e-5)
    assert.ok(Math.abs((end[0][1] + end[1][1]) / 2 - y) < 1e-5)
  }
})

test('the rounded bags have a flat top at the height of a planted cleat', () => {
  const bag = baseGeometry()
  bag.computeBoundingBox()
  const { min, max } = bag.boundingBox
  assert.ok(Math.abs(max.x - min.x - 0.46) < 1e-6)
  assert.ok(Math.abs(max.y - min.y - 0.46) < 1e-6)
  assert.ok(Math.abs(max.z - min.z - 0.09) < 1e-6)
  const top = bag.getAttribute('position')
  const normal = bag.getAttribute('normal')
  const corners = new Set()
  for (let i = 0; i < top.count; i++) {
    if (normal.getZ(i) < 0.999 || top.getZ(i) !== max.z) continue
    const x = top.getX(i)
    const y = top.getY(i)
    if (Math.min(Math.abs(x), Math.abs(y)) > 0.2) corners.add([Math.sign(x), Math.sign(y)].join())
  }
  assert.equal(corners.size, 4)
})

test('the yellow rail follows each wall top and older parks keep a level fence', () => {
  const fence = [[-70, 70], [-40, 104], [0, 120], [40, 110], [76, 76]]
  const profile = [8.8, 4.3, 2.74, 2.6, 2.44]
  for (const heights of [profile, undefined]) {
    const height = 8.8
    const mesh = fenceGeometry({ fence, height, heights })
    const v = mesh.getAttribute('position')
    const n = mesh.getAttribute('normal')
    for (const [i, [x, y]] of fence.entries()) {
      const front = []
      for (let j = 0; j < v.count; j++) {
        if (v.getX(j) === x && v.getY(j) === y) front.push(v.getZ(j))
      }
      assert.equal(Math.min(...front), 0)
      assert.ok(Math.abs(Math.max(...front) - (heights?.[i] ?? height)) < 1e-5)
    }
    // Both turf-facing panels and the top must face the cameras.
    for (let i = 0; i < n.count; i += 16) {
      assert.ok(n.getY(i) < 0 && n.getY(i + 4) < 0)
      assert.ok(n.getZ(i + 8) > 0)
    }
  }
})

test('bad fence profiles cannot silently change the displayed park', () => {
  const fence = [[-70, 70], [0, 120], [76, 76]]
  for (const heights of [[3, 4], [3, -1, 3], [3, null, 3], [3, 1e99, 3]])
    assert.throws(() => fenceGeometry({ fence, height: 3, heights }), /fence profile/)
})
