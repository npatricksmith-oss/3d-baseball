import { Line3, Vector3 } from 'three'
import { sides } from './physical-play.js'

// Recover each upright prism from the actual rendered vertices in field
// axes. A vertex-only distance misses edge crossings and containment.
function prism(mesh) {
  mesh.updateMatrix()
  const vertices = mesh.geometry.getAttribute('position')
  const points = new Map()
  let top = -Infinity, bottom = Infinity
  for (let i = 0; i < vertices.count; i++) {
    const p = new Vector3().fromBufferAttribute(vertices, i).applyMatrix4(mesh.matrix)
    top = Math.max(top, p.z)
    bottom = Math.min(bottom, p.z)
    points.set([p.x, p.y].join(), p.setZ(0))
  }
  const outline = [...points.values()]
  outline.sort((a, b) => Math.atan2(a.y - mesh.position.y, a.x - mesh.position.x) -
    Math.atan2(b.y - mesh.position.y, b.x - mesh.position.x))
  return { top, bottom, outline }
}

function horizontal(a, b) {
  let separate = false, gap = Infinity
  const nearest = new Vector3()
  function edges(poly, other) {
    for (let i = 0; i < poly.length; i++) {
      const p = poly[i], q = poly[(i + 1) % poly.length]
      const edge = new Line3(p, q)
      if (other.every(v => (q.x - p.x) * (v.y - p.y) < (q.y - p.y) * (v.x - p.x))) separate = true
      for (const v of other) gap = Math.min(gap, edge.closestPointToPoint(v, true, nearest).distanceTo(v))
    }
  }
  edges(a, b)
  if (b.length > 1) edges(b, a)
  return separate ? gap : 0
}

function gap(a, b) {
  return Math.hypot(horizontal(a.outline, b.outline), Math.max(0, a.bottom - b.top, b.bottom - a.top))
}

// Both meshes are upright and expressed in the same parent frame.
export function prismGap(a, b) {
  return gap(prism(a), prism(b))
}

// Fit the analytic round surfaces to their meshes. Each pole and ring
// vertex lies on the surface; do not count triangle sag as a clearance.
function radius(mesh) {
  const p = mesh.geometry.getAttribute('position')
  return new Vector3().fromBufferAttribute(p, 0).multiply(mesh.scale).length()
}

function bodyGap(body, shoes, center, size) {
  const nearest = new Vector3()
  const point = { top: center.z, bottom: center.z, outline: [center.clone().setZ(0)] }
  let d = Math.min(...shoes.map(shoe => gap(shoe, point)))
  for (const { a, b } of body.limbs) {
    const line = new Line3(a.position, b.position)
    d = Math.min(d, line.closestPointToPoint(center, true, nearest).distanceTo(center) - radius(a))
  }
  return Math.max(0, d - size)
}

// Compare independent distances only where Rust supplied a measurement.
// Report mismatches; never adjust a pose to close a gap.
export function measure(model, ball, { r, frame }) {
  if (!frame.measure) return []
  const rows = []
  function check(role, surfaces, rust, mesh) {
    const player = r[role].playerId ?? r[role].id
    const mismatch = Math.abs(rust - mesh) > 1e-7
    rows.push({ role, player, t: frame.t, surfaces, rust, mesh, mismatch })
  }
  const bag = prism(model.bag)
  const center = ball.position.clone().sub(model.group.position)
  for (const role of ['receiver', 'runner']) {
    const shoes = sides.map(side => {
      const shoe = prism(model[role].feet[side])
      check(role, side + ' shoe / first', frame[role][side].gap, gap(shoe, bag))
      return shoe
    })
    check(role, 'ball / body', frame.measure[role], bodyGap(model[role], shoes, center, radius(ball)))
    if (role === 'runner') check(role, 'closed mitt / runner', frame.measure.tag,
      bodyGap(model.runner, shoes, model.closed.position, radius(model.closed)))
  }
  const delta = center.sub(model.pocket.position)
  const normal = new Vector3(0, 0, 1).applyQuaternion(model.pocket.quaternion)
  check('receiver', 'ball center / face plane', frame.measure.depth, delta.dot(normal))
  check('receiver', 'ball center / pocket center', frame.measure.offset, delta.length())
  return rows
}
