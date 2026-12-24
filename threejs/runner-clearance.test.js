import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { BufferGeometry, Matrix4, Vector3 as V } from 'three'
import { bagPenetration } from './cleat.js'
import { checkedSwings } from './replay-fixtures.js'
import { savedRunningPlays } from './running-fixtures.js'
import { checkClips, tolerance } from './runner-sweep.js'

test('rounded shoulders catch a crossing edge and a corner inside a sole face', () => {
  // Construct the triangles in bag coordinates. In both cases the
  // vertices are clear and the depth is known from the tangent plane.
  function depth(points) {
    const triangle = new BufferGeometry().setFromPoints(
      points.map(([x, y, z]) => new V((x + y) / Math.SQRT2, (x - y) / Math.SQRT2, z)),
    )
    triangle.setIndex([0, 1, 2])
    return bagPenetration(triangle, new Matrix4(), 0, 0)
  }
  // The inclined edge touches the cylindrical shoulder at a 3:4 slope.
  const edge = (x) => [x, 0, 0.064 + 0.026 * 0.8 - 0.75 * (x - 0.204 - 0.026 * 0.6) - 0.0039]
  assert.ok(Math.abs(depth([edge(0.19), edge(0.24), [0.21, 0.02, 0.12]]) - 0.0039) < tolerance)
  // A plane tangent to the corner sphere, lowered by 0.15 mm. Even
  // the edges miss the sphere. Only the face interior penetrates.
  const normal = new V(0.4, 0.3, Math.sqrt(0.75))
  const p = new V(0.204, 0.204, 0.064).addScaledVector(normal, 0.026)
  const face = (x, y) => [
    p.x + x, p.y + y, p.z - (normal.x * x + normal.y * y) / normal.z - 0.00015,
  ]
  const patch = [face(-0.009, -0.007), face(0.009, -0.007), face(0, 0.01)]
  assert.ok(Math.abs(depth(patch) - 0.00015) < tolerance)
})

test('saved running clips cover the bag turns, returns and scoring routes', (t) => {
  const { park } = JSON.parse(readFileSync('public/replay.json'))
  const checked = new Set()
  checkClips(t, 'saved', savedRunningPlays, park.base, checked)
  for (const action of [
    'return to first', 'tag up from third', 'first through second',
    'solo home run', 'wide double', 'overrun',
  ]) assert.ok(checked.has(action), 'no saved example of ' + action)
})

// A hitter who held up his swing on ball four once ran a first step on
// the spot and put a toe through his other heel.
test('a hitter given first base after holding up his swing keeps his shoes apart', (t) => {
  const { park } = JSON.parse(readFileSync('public/replay.json'))
  const given = checkedSwings.filter((p) => p.actors.find((a) => a.id === p.batter).track.length > 1)
  const boxes = new Set(given.map((p) => Math.sign(p.actors.find((a) => a.id === p.batter).track[0][1][0])))
  assert.deepEqual([...boxes].sort(), [-1, 1], 'no saved example from each box')
  checkClips(t, 'held-up swings', given, park.base)
})
