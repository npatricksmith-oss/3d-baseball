// The cloth between the two legs of the trousers. Each leg is its own skinned garment
// (uniform.js), and above where the legs part the two lie on one another, so a man who stands
// has one seat. When the thighs go apart or one goes forward, as in a crouch or a stride, each
// leg takes its half of the seat with it: from behind the seat was two lobes with a split
// between them, as tights. Real trousers are one piece of cloth there. This piece goes from
// the left leg to the right leg, down the back of the seat to the crotch, and moves with both
// (MOTION-REFERENCES.md, "One cloth between the legs"). In a crouch it also goes some
// centimetres below the crotch ("The seat of a man in a crouch").
import { BufferGeometry, Float32BufferAttribute, Matrix4, Quaternion, Vector3 as V } from 'three'
import { garment } from './shapes.js'

// Heights up the leg from the knee: where the piece starts, at the top of the seat, and where
// it ends, at the crotch. At both the two legs touch, so the piece has no width there.
const TOP = 0.42, CROTCH = 0.335
// Its edge on each leg starts on the inner side, goes out toward the rearmost line, so that the
// piece lies across the valley between the two legs, and comes back to the inner side at the
// crotch. So below the crotch there is nothing between the thighs of a man who stands, as on
// real trousers, and he shows no piece at all. Its light at each edge is that of the leg.
const INNER = Math.PI / 2, OUT = Math.PI / 6
const DOWN = 16, ACROSS = 10
// Below the crotch the thighs of a man who stands are side by side, and there is nothing between
// them. When they go apart in a deep crouch, the cloth of real trousers is pulled tight between
// them for some centimetres below the crotch. Without it, the seat of a man in a crouch had a
// notch at the bottom between two lobes, seen from behind (MOTION-REFERENCES.md, "The seat of
// a man in a crouch"). This second part starts `LAP` above the crotch and goes `DROP` down the
// thighs below it, on their rear inner side (`UNDER`). It has its full size only in a crouch:
// the thighs `WIDE` apart to the sides (no size at `NEAR`; the difference of their sideways
// parts) and both bent forward (`BENT`: the forward part of the less bent one, from no size to
// full size).
const DROP = 0.055, UNDER = Math.PI / 6, LOWER = 8, ARCH = 0.6, LAP = 0.03
const NEAR = 0.45, WIDE = 0.9, BENT = [0.68, 0.8]
// The right leg is the left leg seen in a mirror.
const MIRROR = new Matrix4().makeScale(1, -1, 1)

const smooth = (t) => { const u = Math.max(0, Math.min(1, t)); return u * u * (3 - 2 * u) }

// How far the lower part is open, 0 to 1, from the directions of the two thighs as the pelvis
// sees them, from the knee to the hip: `y` is to the side, and `x` is positive when the knee is
// in front of the hip. It opens when the thighs are apart to the sides and both are bent
// forward, as in a crouch. In a stride one leg is straight or behind the hip: there the cloth
// would be a sheet between the legs, so it stays shut.
export function crouch(left, right) {
  const apart = Math.abs(left.y - right.y), bent = Math.min(left.x, right.x)
  return smooth((apart - NEAR) / (WIDE - NEAR)) * smooth((bent - BENT[0]) / (BENT[1] - BENT[0]))
}

// `left` and `right`: { thigh, belt, surface, weights } of each leg (rig.js `legModel`).
export function seatWeb(parent, left, right, tint) {
  const points = [], normals = [], weave = [], skins = [], index = []
  const row = ACROSS + 1
  // The middle of the body in the left leg's pattern: the piece is this wide on a man who stands.
  const middle = left.surface(INNER, TOP).y
  const add = (at, out, [thigh, belt], lower = false) => {
    for (let k = 0; k <= ACROSS; k++) {
      const s = k / ACROSS
      const p = typeof at === 'function' ? at(s) : at
      points.push(p.x, p.y, p.z)
      normals.push(out.x, out.y, out.z)
      // The weave goes across the piece, as it goes round a leg.
      weave.push((p.y + 2 * s * (middle - p.y) + 0.55 * p.x) / 0.24, p.z / 0.24)
      const four = [(1 - s) * thigh, (1 - s) * belt, s * thigh, s * belt]
      skins.push(lower ? [0, 0, 0, 0, ...four] : [...four, 0, 0, 0, 0])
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
  for (let i = 0; i <= DOWN; i++) {
    const u = i / DOWN
    const theta = INNER + (OUT - INNER) * smooth(u / 0.45) * smooth((1 - u) / 0.35)
    const z = TOP + (CROTCH - TOP) * u
    const point = left.surface(theta, z)
    add(point, outOf(theta, z), hold(point))
  }
  // The part below the crotch. It starts `LAP` above the crotch on the rear inner side of the
  // thighs, where the first part still lies across the valley, and goes down the thighs. It
  // is not joined to the end of the first part: a piece from the crotch to its first row was
  // a flat tab under the crotch, seen from the front.
  const top = left.surface(UNDER, CROTCH + LAP)
  for (let i = 0; i <= LOWER; i++) {
    const below = ((DROP + LAP) * i) / LOWER
    const point = left.surface(UNDER, CROTCH + LAP - below)
    // The cloth is pulled tight from thigh to thigh, so its lower edge is an arch: in the
    // middle it is nearer the crotch than at the thighs, and it comes down steeply to each
    // thigh, as the web between two fingers. A lower edge that hung between the thighs was a
    // flat sheet below the seat.
    const arch = (s) => left.surface(UNDER, CROTCH + LAP - below * (1 - ARCH * Math.sin(Math.PI * s) ** 0.6))
    add(arch, outOf(UNDER, CROTCH + LAP - below), hold(point), true)
  }
  const rows = DOWN + LOWER + 2
  for (let j = 0; j < rows - 1; j++) {
    for (let k = 0; k < ACROSS; k++) {
      const a = j * row + k, b = a + row
      // Both faces: the piece is seen from behind and from below. The part below the crotch
      // has only its outer face: a man in a crouch seen from the front shows the ground
      // between his thighs, not the back of this cloth.
      if (j > DOWN) index.push(a, b, a + 1, b, b + 1, a + 1)
      else if (j < DOWN) index.push(a, b, a + 1, b, b + 1, a + 1, a, a + 1, b, b, a + 1, b + 1)
    }
  }
  const g = new BufferGeometry()
  g.setAttribute('position', new Float32BufferAttribute(points, 3))
  g.setAttribute('normal', new Float32BufferAttribute(normals, 3))
  g.setAttribute('uv', new Float32BufferAttribute(weave, 2))
  g.setIndex(index)
  let skinned = 0
  const bones = garment(parent, ({ add: piece }) => piece(g, tint), 8, () => skins[skinned++])
  bones[0].parent.name = 'seat'
  for (const bone of bones) bone.matrixAutoUpdate = false
  // The lower part is drawn up to its own first row by `1 - open`, where it is a line across
  // the first part, 3 cm above the crotch. Each side is made small about the place where its
  // bones put that row's end (`place`), after the bones have moved it: the points of the part
  // are held by the thigh and the belt in different shares, so a scale before the bones left
  // a sheet between the two bones' places of the row. Its edges stay near the thighs. When
  // it was drawn to the crotch point, the ground showed between it and the thighs while a man
  // came up out of a crouch; when only its depth was made small, it hung between the legs in
  // the pitcher's stride.
  const [topThigh, topBelt] = hold(top)
  const place = new V(), other = new V(), shrink = new Matrix4(), size = new Matrix4(), back = new Matrix4()
  const small = (thigh, belt, open) => {
    place.copy(top).applyMatrix4(thigh.matrix).multiplyScalar(topThigh)
    place.add(other.copy(top).applyMatrix4(belt.matrix).multiplyScalar(topBelt))
    shrink.makeTranslation(place.x, place.y, place.z)
    shrink.multiply(size.makeScale(open, open, open)).multiply(back.makeTranslation(-place.x, -place.y, -place.z))
  }
  const along = [new V(), new V()], pelvis = new Quaternion()
  return () => {
    left.thigh.updateMatrix()
    left.belt.updateMatrix()
    right.thigh.updateMatrix()
    right.belt.updateMatrix()
    bones[0].matrix.copy(left.thigh.matrix)
    bones[1].matrix.copy(left.belt.matrix)
    bones[2].matrix.multiplyMatrices(right.thigh.matrix, MIRROR)
    bones[3].matrix.multiplyMatrices(right.belt.matrix, MIRROR)
    // The thighs' directions as the pelvis sees them, from the knee to the hip.
    pelvis.copy(left.belt.quaternion).invert()
    along[0].set(0, 0, 1).transformDirection(left.thigh.matrix).applyQuaternion(pelvis)
    along[1].set(0, 0, 1).transformDirection(right.thigh.matrix).applyQuaternion(pelvis)
    const open = Math.max(0.001, crouch(along[0], along[1]))
    for (const k of [0, 2]) {
      small(bones[k], bones[k + 1], open)
      bones[4 + k].matrix.multiplyMatrices(shrink, bones[k].matrix)
      bones[5 + k].matrix.multiplyMatrices(shrink, bones[k + 1].matrix)
    }
    for (const bone of bones) bone.matrixWorldNeedsUpdate = true
  }
}
