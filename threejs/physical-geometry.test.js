import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { BoxGeometry, Mesh, Triangle, Vector3 } from 'three'
import { physicalGeometry, placeCleat } from './physical-geometry.js'
import { prismGap } from './physical-measure.js'

const fixture = new URL('../sim/crates/bb_game/tests/fixtures/physical-geometry.json', import.meta.url)
const { geometry: spec, probes } = JSON.parse(readFileSync(fixture, 'utf8'))
const shapes = physicalGeometry(spec)
const epsilon = 1e-7 // metres. Local Three.js vertices are float32.

test('only explicitly versioned surfaces select the new geometry', () => {
  for (const other of [undefined, {}, { ...spec, version: spec.version + 1 }]) {
    assert.throws(() => physicalGeometry(other), /unsupported/)
  }
  assert.throws(() => physicalGeometry({ ...spec, ballRadius: undefined }), /Incomplete/)
  assert.throws(() => physicalGeometry({ ...spec, cleat: undefined }), /Incomplete/)
  assert.throws(() => shapes.body(1.8, undefined), /measurements/)
  assert.throws(() => placeCleat(new Mesh(), [0, 0, 0], [0, 0, 0]), /pose/)
})

test('scale the reference skeleton and offsets for each player, keeping the equipment fixed', () => {
  const { referenceMm, heightFractions, glove } = spec
  for (const armScale of [0.9, 1.1]) {
    const height = referenceMm.height / 1000
    const body = shapes.body(height, armScale)
    for (const key of ['upperArm', 'forearm', 'thigh', 'shin', 'spine']) {
      const scale = key === 'upperArm' || key === 'forearm' ? armScale : 1
      assert.ok(Math.abs(body[key] - referenceMm[key] * scale / 1000) < epsilon)
    }
    for (const [key, fraction] of Object.entries(heightFractions)) assert.equal(body[key], height * fraction)
    assert.equal(body.wristToPocket, glove.wristToPocket)
    assert.deepEqual(body.limitsDeg, spec.limitsDeg)
  }
})

function vertices(mesh) {
  mesh.updateMatrixWorld()
  const p = mesh.geometry.getAttribute('position')
  return Array.from({ length: p.count }, (_, i) => new Vector3().fromBufferAttribute(p, i).applyMatrix4(mesh.matrixWorld))
}

test('the glove opening, rim and baseball vertices use the recorded radii', () => {
  const { pocketRadius, rimRadius } = spec.glove
  for (const [geometry, inner, outer] of [
    [shapes.pocket(), 0, pocketRadius],
    [shapes.rim(), pocketRadius, rimRadius],
    [shapes.ball(), spec.ballRadius, spec.ballRadius],
  ]) {
    const distances = vertices(new Mesh(geometry)).map(p => p.length())
    assert.ok(Math.abs(Math.min(...distances) - inner) < epsilon)
    assert.ok(Math.abs(Math.max(...distances) - outer) < epsilon)
  }
})

// These upright prism probes have a nearest point at a vertex of one
// mesh. Test both directions against the other mesh's actual triangles
// so a corner beside a clipped heel cannot be hidden by a bounding box.
function vertexGap(from, to) {
  const points = vertices(from)
  const surface = vertices(to)
  const at = i => surface[to.geometry.index?.getX(i) ?? i]
  const nearest = new Vector3()
  let gap = Infinity
  const count = to.geometry.index?.count ?? surface.length
  for (let i = 0; i < count; i += 3) {
    const triangle = new Triangle(at(i), at(i + 1), at(i + 2))
    for (const point of points) {
      triangle.closestPointToPoint(point, nearest)
      gap = Math.min(gap, nearest.distanceTo(point))
    }
  }
  return gap
}

test('visible toe, heel and side agree with Rust for touches and near misses at first', () => {
  const bag = new Mesh(shapes.bag())
  let touches = 0
  let misses = 0
  for (const { height, length, sole, forward, gap, support } of probes) {
    const body = shapes.body(height, 1)
    assert.equal(body.soleLength, length)
    const shoe = new Mesh(body.cleat())
    placeCleat(shoe, sole, forward)
    const distance = () => Math.min(vertexGap(shoe, bag), vertexGap(bag, shoe))
    const measured = distance()
    const context = `player ${height} m, t=0, cleat ${sole} facing ${forward} vs first`
    assert.ok(Math.abs(measured - gap) < epsilon, `${context}, Rust ${gap} m, Three.js ${measured} m`)
    if (gap === 0) touches++
    else misses++
    shoe.position.z = spec.bag.height
    const atTop = distance()
    assert.equal(atTop < epsilon, support > 0, `${context}, Rust support ${support} m, Three.js top gap ${atTop} m`)
  }
  assert.ok(touches > 0 && misses > 0)
})

test('a shoe crossing an edge in midair can be closest between vertices', () => {
  // Two thin, perpendicular footprints. No corner projects inside
  // the other solid, but the crossing edges are only 10 mm apart.
  const a = new Mesh(new BoxGeometry(0.3, 0.1, 0.08))
  const b = new Mesh(new BoxGeometry(0.1, 0.3, 0.08))
  a.position.z = 0.09
  assert.ok(Math.min(vertexGap(a, b), vertexGap(b, a)) > 0.09)
  assert.ok(Math.abs(prismGap(a, b) - 0.01) < epsilon)
  a.position.z = 0.08
  assert.ok(prismGap(a, b) < epsilon)
})

// Supply the first_base_live --recording file to check actual game ticks.
// No game, fixed play number or ruling is required for the fixture tests.
const recording = process.env.BB_FIRST_BASE_LIVE
if (recording) {
  test('recorded game cleats agree with the Rust bag gaps at every tick', t => {
    let touches = 0
    let gaps = 0
    for (const line of readFileSync(recording, 'utf8').trim().split('\n')) {
      const clip = JSON.parse(line)
      const geometry = physicalGeometry(clip.geometry)
      const bag = new Mesh(geometry.bag())
      for (const role of ['receiver', 'runner']) {
        const { playerId, height, armScale } = clip[role]
        const shoe = new Mesh(geometry.body(height, armScale).cleat())
        for (const frame of clip.frames) {
          for (const side of ['left', 'right']) {
            const { sole, forward, gap } = frame[role][side]
            placeCleat(shoe, sole, forward)
            const measured = prismGap(shoe, bag)
            const context = `seed ${clip.seed}, play ${clip.play}, ${role} ${playerId}, t=${frame.t}, ${side} cleat vs first`
            assert.ok(Math.abs(measured - gap) < epsilon, `${context}, Rust ${gap} m, Three.js ${measured} m`)
            if (gap === 0) touches++
            else gaps++
          }
        }
      }
    }
    assert.ok(touches + gaps > 0, 'the recording contained no shoe samples')
    t.diagnostic(`${touches} touching and ${gaps} clear`)
  })
}
