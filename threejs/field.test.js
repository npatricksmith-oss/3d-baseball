import test from 'node:test'
import assert from 'node:assert/strict'
import { markings } from './field.js'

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
