// The cloth between the two legs of the trousers. Each leg is its own skinned garment
// (uniform.js), and above where the legs part the two lie on one another, so a man who stands
// has one seat. When the thighs go apart or one goes forward, as in a crouch or a stride, each
// leg takes its half of the seat with it: from behind the seat was two lobes with a split
// between them, as tights. Real trousers are one piece of cloth there. This piece goes from
// the left leg to the right leg, down the back of the seat to the crotch, and moves with both
// (MOTION-REFERENCES.md, "One cloth between the legs").
import { BufferGeometry, Float32BufferAttribute, Matrix4, Vector3 as V } from 'three'
import { garment } from './shapes.js'

// Heights up the leg from the knee: where the piece starts, at the top of the seat, and where
// it ends, at the crotch. At both the two legs touch, so the piece has no width there.
const TOP = 0.42, CROTCH = 0.335
// Its edge on each leg starts on the inner side, goes out toward the rearmost line, so that the
// piece lies across the valley between the two legs, and comes back to the inner side at the
// crotch. So below the crotch there is nothing between the thighs, as on real trousers, and a
// man who stands shows no piece at all. Its light at each edge is that of the leg.
const INNER = Math.PI / 2, OUT = Math.PI / 6
const DOWN = 16, ACROSS = 6
// The right leg is the left leg seen in a mirror.
const MIRROR = new Matrix4().makeScale(1, -1, 1)

// `left` and `right`: { thigh, belt, surface, weights } of each leg (rig.js `legModel`).
export function seatWeb(parent, left, right, tint) {
  const points = [], normals = [], weave = [], skins = [], index = []
  const row = ACROSS + 1
  // The middle of the body in the left leg's pattern: the piece is this wide on a man who stands.
  const middle = left.surface(INNER, TOP).y
  const add = (p, out, [thigh, belt]) => {
    for (let k = 0; k <= ACROSS; k++) {
      const s = k / ACROSS
      points.push(p.x, p.y, p.z)
      normals.push(out.x, out.y, out.z)
      // The weave goes across the piece, as it goes round a leg.
      weave.push((p.y + 2 * s * (middle - p.y) + 0.55 * p.x) / 0.24, p.z / 0.24)
      skins.push([(1 - s) * thigh, (1 - s) * belt, s * thigh, s * belt])
    }
  }
  const hold = (p) => {
    const [, , thigh, belt] = left.weights(p)
    const total = thigh + belt || 1
    return [thigh / total, belt / total]
  }
  // Out of the leg's cloth at a point of it.
  const outOf = (theta, z) => {
    const e = 0.01
    const round = left.surface(theta + e, z).sub(left.surface(theta - e, z))
    const up = left.surface(theta, z + e).sub(left.surface(theta, z - e))
    const out = round.cross(up).normalize()
    const core = left.surface(theta, z).add(left.surface(theta + Math.PI, z)).multiplyScalar(0.5)
    return out.dot(left.surface(theta, z).sub(core)) < 0 ? out.negate() : out
  }
  // Down the back from the top of the seat to the crotch: out over the first part, in again
  // over the last part.
  const smooth = (t) => { const u = Math.max(0, Math.min(1, t)); return u * u * (3 - 2 * u) }
  for (let i = 0; i <= DOWN; i++) {
    const u = i / DOWN
    const theta = INNER + (OUT - INNER) * smooth(u / 0.45) * smooth((1 - u) / 0.35)
    const z = TOP + (CROTCH - TOP) * u
    const point = left.surface(theta, z)
    add(point, outOf(theta, z), hold(point))
  }
  const rows = DOWN + 1
  for (let j = 0; j < rows - 1; j++) {
    for (let k = 0; k < ACROSS; k++) {
      const a = j * row + k, b = a + row
      // Both faces: the piece is seen from behind and from below.
      index.push(a, b, a + 1, b, b + 1, a + 1, a, a + 1, b, b, a + 1, b + 1)
    }
  }
  const g = new BufferGeometry()
  g.setAttribute('position', new Float32BufferAttribute(points, 3))
  g.setAttribute('normal', new Float32BufferAttribute(normals, 3))
  g.setAttribute('uv', new Float32BufferAttribute(weave, 2))
  g.setIndex(index)
  let skinned = 0
  const bones = garment(parent, ({ add: piece }) => piece(g, tint), 4, () => skins[skinned++])
  bones[0].parent.name = 'seat'
  for (const bone of bones) bone.matrixAutoUpdate = false
  return () => {
    left.thigh.updateMatrix()
    left.belt.updateMatrix()
    right.thigh.updateMatrix()
    right.belt.updateMatrix()
    bones[0].matrix.copy(left.thigh.matrix)
    bones[1].matrix.copy(left.belt.matrix)
    bones[2].matrix.multiplyMatrices(right.thigh.matrix, MIRROR)
    bones[3].matrix.multiplyMatrices(right.belt.matrix, MIRROR)
    for (const bone of bones) bone.matrixWorldNeedsUpdate = true
  }
}
