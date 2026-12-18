import test from 'node:test'
import assert from 'node:assert/strict'
import { baseGeometry, markings } from './field.js'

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
