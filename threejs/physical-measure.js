import { Line3, Matrix4, Vector3 } from 'three'
import { sides } from './physical-play.js'

// 2D counterclockwise convex hull (Andrew's monotone chain) in XY.
// Works for both 8-vertex Rust prisms and thousands of sculpted cleat vertices.
function convexHull2D(points) {
  if (points.length <= 3) return points
  const pts = points.slice().sort((a, b) => (a.x - b.x) || (a.y - b.y))
  const cross = (o, a, b) => (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
  const lower = []
  for (const p of pts) {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 1e-12) {
      lower.pop()
    }
    lower.push(p)
  }
  const upper = []
  for (let i = pts.length - 1; i >= 0; i--) {
    const p = pts[i]
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 1e-12) {
      upper.pop()
    }
    upper.push(p)
  }
  lower.pop()
  upper.pop()
  return lower.concat(upper)
}

// Recover each upright prism from the actual rendered vertices in the parent
// group's field axes. A vertex-only distance misses edge crossings and containment.
function prism(mesh, groupInv = null) {
  mesh.updateMatrix()
  const mat = groupInv ? new Matrix4().multiplyMatrices(groupInv, mesh.matrixWorld) : mesh.matrix
  const vertices = mesh.geometry.getAttribute('position')
  const points = new Map()
  let top = -Infinity, bottom = Infinity
  for (let i = 0; i < vertices.count; i++) {
    const p = new Vector3().fromBufferAttribute(vertices, i).applyMatrix4(mat)
    top = Math.max(top, p.z)
    bottom = Math.min(bottom, p.z)
    const key = Math.round(p.x * 1e7) + ',' + Math.round(p.y * 1e7)
    if (!points.has(key)) points.set(key, p.setZ(0))
  }
  return { top, bottom, outline: convexHull2D([...points.values()]) }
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

// Transform every rendered vertex (including morph targets and GPU skinning)
// of a Mesh or SkinnedMesh into the physical group's coordinate frame.
function renderedVertices(mesh, groupInv) {
  if (!mesh.visible) return []
  const pos = mesh.geometry?.getAttribute('position')
  if (!pos || !pos.count) return []
  if (mesh.geometry.index && mesh.geometry.index.count === 0) return []
  if (mesh.isSkinnedMesh && mesh.skeleton) mesh.skeleton.update()
  const toGroup = new Matrix4().multiplyMatrices(groupInv, mesh.matrixWorld)
  const out = new Array(pos.count)
  for (let i = 0; i < pos.count; i++) {
    const v = new Vector3()
    if (typeof mesh.getVertexPosition === 'function') {
      mesh.getVertexPosition(i, v)
    } else {
      v.fromBufferAttribute(pos, i)
    }
    v.applyMatrix4(toGroup)
    out[i] = v
  }
  return out
}

// Closest distance from a point to a visible player's rendered meshes (excluding mitt).
function visiblePlayerPointGap(player, groupInv, point, excludeMitt = true) {
  let minD2 = Infinity
  let closestMesh = null
  player.group.traverse((obj) => {
    if (!obj.isMesh || !obj.visible) return
    if (excludeMitt && obj.parent?.name === 'mitt') return
    const verts = renderedVertices(obj, groupInv)
    for (let i = 0; i < verts.length; i++) {
      const d2 = verts[i].distanceToSquared(point)
      if (d2 < minD2) {
        minD2 = d2
        closestMesh = obj.name || obj.parent?.name || 'mesh'
      }
    }
  })
  return { distance: Math.sqrt(minD2), closestMesh }
}

// Closest distance between two rendered meshes (e.g. morphed closed mitt vs runner meshes).
function visibleMittToPlayerGap(mittMesh, player, groupInv) {
  const mittVerts = renderedVertices(mittMesh, groupInv)
  if (!mittVerts.length) return Infinity
  // Compute tight bounding sphere of mitt to reject distant runner vertices cheaply.
  const mid = new Vector3()
  for (const v of mittVerts) mid.add(v)
  mid.divideScalar(mittVerts.length)
  let mittR = 0
  for (const v of mittVerts) mittR = Math.max(mittR, v.distanceTo(mid))
  let best = Infinity
  player.group.traverse((obj) => {
    if (!obj.isMesh || !obj.visible || obj.parent?.name === 'mitt') return
    const verts = renderedVertices(obj, groupInv)
    for (let i = 0; i < verts.length; i++) {
      const rv = verts[i]
      if (rv.distanceTo(mid) - mittR >= best) continue
      for (let j = 0; j < mittVerts.length; j++) {
        const d = rv.distanceTo(mittVerts[j])
        if (d < best) best = d
      }
    }
  })
  return best
}

// Measure full Model 2 visible meshes & equipment against Rust's recorded
// measurements. Reports exact rendered distances; never alters a pose.
export function measureModel2Surfaces(model, ball, { r, frame }) {
  model.group.updateMatrixWorld(true)
  const groupInv = new Matrix4().copy(model.group.matrixWorld).invert()
  const bag = prism(model.bag, groupInv)
  const center = ball.position.clone().sub(model.group.position)
  const ballR = r.geometry.ballRadius

  const rows = []
  function check(role, surfaces, rust, mesh, tol = 1e-3) {
    const player = r[role].playerId ?? r[role].id
    const mismatch = Math.abs(rust - mesh) > tol
    rows.push({ role, player, t: frame.t, surfaces, rust, mesh, mismatch })
  }

  const jointErrors = {}
  const rigidViolations = {}
  for (const role of ['receiver', 'runner']) {
    const body = model[role]
    rigidViolations[role] = body.rigidViolations()
    const actualJoints = body.jointPositions()
    const rustJoints = frame[role].joints
    let maxJointErr = 0
    let worstJointIdx = -1
    // Compare joints 0..12 directly (joints[13] is Rust's skull center while head bone is skull pivot).
    for (let i = 0; i < 13; i++) {
      const err = actualJoints[i].distanceTo(new Vector3(...rustJoints[i]))
      if (err > maxJointErr) {
        maxJointErr = err
        worstJointIdx = i
      }
    }
    jointErrors[role] = { maxM: maxJointErr, worstJointIdx }

    for (const side of sides) {
      const shoe = prism(body.feet[side], groupInv)
      check(role, side + ' shoe / first', frame[role][side].gap, gap(shoe, bag), 1e-6)
    }
    if (frame.measure) {
      const bodyDist = visiblePlayerPointGap(body, groupInv, center, true)
      check(role, 'ball / visible body', frame.measure[role], Math.max(0, bodyDist.distance - ballR), 0.05)
    }
  }

  let mittLeatherBallGap = null
  let mittTagGap = null
  if (model.receiver.mitt && frame.measure) {
    const { group: mittGroup, mesh: mittMesh } = model.receiver.mitt
    const mittToGroup = new Matrix4().multiplyMatrices(groupInv, mittGroup.matrixWorld)
    const pocketPos = new Vector3(0, 0, 0).applyMatrix4(mittToGroup)
    const normalWorld = new Vector3(-1, 0, 0).transformDirection(mittToGroup).normalize()
    const delta = center.clone().sub(pocketPos)
    check('receiver', 'ball center / mitt face plane', frame.measure.depth, delta.dot(normalWorld), 1e-6)
    check('receiver', 'ball center / mitt pocket', frame.measure.offset, delta.length(), 1e-6)

    const mittVerts = renderedVertices(mittMesh, groupInv)
    let minBallLeather = Infinity
    for (const v of mittVerts) minBallLeather = Math.min(minBallLeather, v.distanceTo(center))
    mittLeatherBallGap = Math.max(0, minBallLeather - ballR)

    mittTagGap = visibleMittToPlayerGap(mittMesh, model.runner, groupInv)
    check('runner', 'visible mitt / visible runner', frame.measure.tag, mittTagGap, 0.06)
  }

  return { rows, jointErrors, rigidViolations, mittLeatherBallGap, mittTagGap }
}

// Compare independent distances only where Rust supplied a measurement.
// Report mismatches; never adjust a pose to close a gap.
export function measure(model, ball, physical) {
  const { r, frame } = physical
  if (!frame.measure) return []
  if (model.mode === 'model2') {
    return measureModel2Surfaces(model, ball, physical).rows
  }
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
