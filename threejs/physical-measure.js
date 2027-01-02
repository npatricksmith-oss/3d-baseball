import { Line3, Matrix4, Triangle, Vector3 } from 'three'
import { sides } from './physical-play.js'

// 2D counterclockwise convex hull (Andrew's monotone chain) in XY.
// Kept for the legacy measured-shape prism comparison (physical-geometry.test.js / physical-play.test.js).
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

// Recover each upright prism from the measured-shape vertices in the parent frame.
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

// ---------------------------------------------------------------------------
// Exact 3D rendered-triangle geometry checks for Model 2 surfaces & equipment
// ---------------------------------------------------------------------------

const _vTmp = new Vector3()
const _matTmp = new Matrix4()
const _a0 = new Vector3(), _a1 = new Vector3(), _a2 = new Vector3()
const _b0 = new Vector3(), _b1 = new Vector3(), _b2 = new Vector3()
const _triTmp = new Triangle()
const _closestTmp = new Vector3()
const _boxCorners = Array.from({ length: 8 }, () => new Vector3())
const _boxEdgeIdx = [
  [0, 1], [2, 3], [4, 5], [6, 7],
  [0, 2], [1, 3], [4, 6], [5, 7],
  [0, 4], [1, 5], [2, 6], [3, 7],
]

// Extract ONLY actually drawn indexed triangles evaluated after GPU skinning &
// morph targets into flat typed arrays (zero per-vertex heap allocations).
function extractMeshData(mesh, toTarget, cache = null) {
  if (cache && cache.has(mesh)) return cache.get(mesh)
  if (!mesh?.visible) return null
  const geo = mesh.geometry
  const pos = geo?.getAttribute('position')
  if (!pos || !pos.count) return null
  const idxAttr = geo.index
  const triCount = idxAttr ? Math.floor(idxAttr.count / 3) : Math.floor(pos.count / 3)
  if (triCount <= 0) return null
  if (mesh.isSkinnedMesh && mesh.skeleton) mesh.skeleton.update()
  _matTmp.multiplyMatrices(toTarget, mesh.matrixWorld)

  const vCount = pos.count
  const verts = new Float32Array(vCount * 3)
  const seen = new Uint8Array(vCount)
  const indices = idxAttr ? idxAttr.array : null
  const useGet = typeof mesh.getVertexPosition === 'function'
  let minX = Infinity, minY = Infinity, minZ = Infinity
  let maxX = -Infinity, maxY = -Infinity, maxZ = -Infinity

  const evalVert = (vi) => {
    if (seen[vi]) return
    seen[vi] = 1
    if (useGet) mesh.getVertexPosition(vi, _vTmp)
    else _vTmp.fromBufferAttribute(pos, vi)
    _vTmp.applyMatrix4(_matTmp)
    const o = vi * 3
    verts[o] = _vTmp.x
    verts[o + 1] = _vTmp.y
    verts[o + 2] = _vTmp.z
    if (_vTmp.x < minX) minX = _vTmp.x
    if (_vTmp.y < minY) minY = _vTmp.y
    if (_vTmp.z < minZ) minZ = _vTmp.z
    if (_vTmp.x > maxX) maxX = _vTmp.x
    if (_vTmp.y > maxY) maxY = _vTmp.y
    if (_vTmp.z > maxZ) maxZ = _vTmp.z
  }

  const totalIdx = triCount * 3
  if (indices) {
    for (let k = 0; k < totalIdx; k++) evalVert(indices[k])
  } else {
    for (let k = 0; k < totalIdx; k++) evalVert(k)
  }

  const data = {
    verts,
    indices,
    triCount,
    aabb: [minX, minY, minZ, maxX, maxY, maxZ],
  }
  if (cache) cache.set(mesh, data)
  return data
}

// Exact 3D segment-to-segment squared distance.
function segSegDistSq(p1, q1, p2, q2) {
  const d1x = q1.x - p1.x, d1y = q1.y - p1.y, d1z = q1.z - p1.z
  const d2x = q2.x - p2.x, d2y = q2.y - p2.y, d2z = q2.z - p2.z
  const rx = p1.x - p2.x, ry = p1.y - p2.y, rz = p1.z - p2.z
  const a = d1x * d1x + d1y * d1y + d1z * d1z
  const e = d2x * d2x + d2y * d2y + d2z * d2z
  const f = d2x * rx + d2y * ry + d2z * rz
  let s, t
  if (a <= 1e-18 && e <= 1e-18) return rx * rx + ry * ry + rz * rz
  if (a <= 1e-18) {
    s = 0
    t = Math.max(0, Math.min(1, f / e))
  } else {
    const c = d1x * rx + d1y * ry + d1z * rz
    if (e <= 1e-18) {
      t = 0
      s = Math.max(0, Math.min(1, -c / a))
    } else {
      const b = d1x * d2x + d1y * d2y + d1z * d2z
      const denom = a * e - b * b
      s = denom !== 0 ? Math.max(0, Math.min(1, (b * f - c * e) / denom)) : 0
      t = (b * s + f) / e
      if (t < 0) {
        t = 0
        s = Math.max(0, Math.min(1, -c / a))
      } else if (t > 1) {
        t = 1
        s = Math.max(0, Math.min(1, (b - c) / a))
      }
    }
  }
  const dx = rx + d1x * s - d2x * t
  const dy = ry + d1y * s - d2y * t
  const dz = rz + d1z * s - d2z * t
  return dx * dx + dy * dy + dz * dz
}

// Exact 3D Triangle-vs-AABB Separating Axis Theorem (centered box [-hx..hx, -hy..hy, -hz..hz]).
function triangleIntersectsBox(a, b, c, hx, hy, hz) {
  if (Math.max(a.x, b.x, c.x) < -hx || Math.min(a.x, b.x, c.x) > hx) return false
  if (Math.max(a.y, b.y, c.y) < -hy || Math.min(a.y, b.y, c.y) > hy) return false
  if (Math.max(a.z, b.z, c.z) < -hz || Math.min(a.z, b.z, c.z) > hz) return false

  const e0x = b.x - a.x, e0y = b.y - a.y, e0z = b.z - a.z
  const e1x = c.x - b.x, e1y = c.y - b.y, e1z = c.z - b.z
  const e2x = a.x - c.x, e2y = a.y - c.y, e2z = a.z - c.z

  const edges = [[e0x, e0y, e0z], [e1x, e1y, e1z], [e2x, e2y, e2z]]
  for (const [ex, ey, ez] of edges) {
    {
      const p0 = -ez * a.y + ey * a.z
      const p1 = -ez * b.y + ey * b.z
      const p2 = -ez * c.y + ey * c.z
      const r = hy * Math.abs(ez) + hz * Math.abs(ey)
      if (Math.min(p0, p1, p2) > r || Math.max(p0, p1, p2) < -r) return false
    }
    {
      const p0 = ez * a.x - ex * a.z
      const p1 = ez * b.x - ex * b.z
      const p2 = ez * c.x - ex * c.z
      const r = hx * Math.abs(ez) + hz * Math.abs(ex)
      if (Math.min(p0, p1, p2) > r || Math.max(p0, p1, p2) < -r) return false
    }
    {
      const p0 = -ey * a.x + ex * a.y
      const p1 = -ey * b.x + ex * b.y
      const p2 = -ey * c.x + ex * c.y
      const r = hx * Math.abs(ey) + hy * Math.abs(ex)
      if (Math.min(p0, p1, p2) > r || Math.max(p0, p1, p2) < -r) return false
    }
  }

  const nx = e0y * (c.z - a.z) - e0z * (c.y - a.y)
  const ny = e0z * (c.x - a.x) - e0x * (c.z - a.z)
  const nz = e0x * (c.y - a.y) - e0y * (c.x - a.x)
  const d = nx * a.x + ny * a.y + nz * a.z
  const r = hx * Math.abs(nx) + hy * Math.abs(ny) + hz * Math.abs(nz)
  return Math.abs(d) <= r
}

function pointToBoxDistSq(p, hx, hy, hz) {
  const dx = p.x < -hx ? -hx - p.x : p.x > hx ? p.x - hx : 0
  const dy = p.y < -hy ? -hy - p.y : p.y > hy ? p.y - hy : 0
  const dz = p.z < -hz ? -hz - p.z : p.z > hz ? p.z - hz : 0
  return dx * dx + dy * dy + dz * dz
}

function triangleBoxDistSq(a, b, c, hx, hy, hz, corners) {
  if (triangleIntersectsBox(a, b, c, hx, hy, hz)) return 0
  let best = Math.min(
    pointToBoxDistSq(a, hx, hy, hz),
    pointToBoxDistSq(b, hx, hy, hz),
    pointToBoxDistSq(c, hx, hy, hz),
  )
  _triTmp.set(a, b, c)
  for (let i = 0; i < 8; i++) {
    const d2 = _triTmp.closestPointToPoint(corners[i], _closestTmp).distanceToSquared(corners[i])
    if (d2 < best) best = d2
  }
  const triEdges = [[a, b], [b, c], [c, a]]
  for (const [p, q] of triEdges) {
    for (const [i0, i1] of _boxEdgeIdx) {
      const d2 = segSegDistSq(p, q, corners[i0], corners[i1])
      if (d2 < best) best = d2
    }
  }
  return best
}

// Exact 3D rendered-triangle distance from a shoe mesh to the solid bag box.
export function meshBagBoxDistance(shoeMesh, bagSpec, groupInv) {
  const hx = bagSpec.side * 0.5
  const hy = bagSpec.side * 0.5
  const hz = bagSpec.height * 0.5
  const yaw = Math.atan2(bagSpec.axis[1], bagSpec.axis[0])
  const toBag = new Matrix4()
    .makeRotationZ(-yaw)
    .multiply(new Matrix4().makeTranslation(0, 0, -hz))
    .multiply(groupInv)

  const data = extractMeshData(shoeMesh, toBag)
  if (!data) return Infinity

  let ci = 0
  for (const sx of [-hx, hx]) {
    for (const sy of [-hy, hy]) {
      for (const sz of [-hz, hz]) _boxCorners[ci++].set(sx, sy, sz)
    }
  }

  const { verts, indices, triCount } = data
  let bestSq = Infinity
  for (let t = 0; t < triCount; t++) {
    const o0 = (indices ? indices[3 * t] : 3 * t) * 3
    const o1 = (indices ? indices[3 * t + 1] : 3 * t + 1) * 3
    const o2 = (indices ? indices[3 * t + 2] : 3 * t + 2) * 3
    const x0 = verts[o0], y0 = verts[o0 + 1], z0 = verts[o0 + 2]
    const x1 = verts[o1], y1 = verts[o1 + 1], z1 = verts[o1 + 2]
    const x2 = verts[o2], y2 = verts[o2 + 1], z2 = verts[o2 + 2]
    const tMinX = x0 < x1 ? (x0 < x2 ? x0 : x2) : (x1 < x2 ? x1 : x2)
    const tMaxX = x0 > x1 ? (x0 > x2 ? x0 : x2) : (x1 > x2 ? x1 : x2)
    const tMinY = y0 < y1 ? (y0 < y2 ? y0 : y2) : (y1 < y2 ? y1 : y2)
    const tMaxY = y0 > y1 ? (y0 > y2 ? y0 : y2) : (y1 > y2 ? y1 : y2)
    const tMinZ = z0 < z1 ? (z0 < z2 ? z0 : z2) : (z1 < z2 ? z1 : z2)
    const tMaxZ = z0 > z1 ? (z0 > z2 ? z0 : z2) : (z1 > z2 ? z1 : z2)
    const lbX = tMaxX < -hx ? -hx - tMaxX : tMinX > hx ? tMinX - hx : 0
    const lbY = tMaxY < -hy ? -hy - tMaxY : tMinY > hy ? tMinY - hy : 0
    const lbZ = tMaxZ < -hz ? -hz - tMaxZ : tMinZ > hz ? tMinZ - hz : 0
    if (lbX * lbX + lbY * lbY + lbZ * lbZ >= bestSq) continue
    _a0.set(x0, y0, z0); _a1.set(x1, y1, z1); _a2.set(x2, y2, z2)
    const d2 = triangleBoxDistSq(_a0, _a1, _a2, hx, hy, hz, _boxCorners)
    if (d2 < bestSq) {
      bestSq = d2
      if (bestSq === 0) return 0
    }
  }
  return Math.sqrt(bestSq)
}

function segmentIntersectsTriangle(p, q, a, b, c) {
  const dx = q.x - p.x, dy = q.y - p.y, dz = q.z - p.z
  const e1x = b.x - a.x, e1y = b.y - a.y, e1z = b.z - a.z
  const e2x = c.x - a.x, e2y = c.y - a.y, e2z = c.z - a.z
  const hx = dy * e2z - dz * e2y
  const hy = dz * e2x - dx * e2z
  const hz = dx * e2y - dy * e2x
  const det = e1x * hx + e1y * hy + e1z * hz
  if (Math.abs(det) < 1e-12) return false
  const inv = 1 / det
  const sx = p.x - a.x, sy = p.y - a.y, sz = p.z - a.z
  const u = (sx * hx + sy * hy + sz * hz) * inv
  if (u < -1e-9 || u > 1 + 1e-9) return false
  const qx = sy * e1z - sz * e1y
  const qy = sz * e1x - sx * e1z
  const qz = sx * e1y - sy * e1x
  const v = (dx * qx + dy * qy + dz * qz) * inv
  if (v < -1e-9 || u + v > 1 + 1e-9) return false
  const t = (e2x * qx + e2y * qy + e2z * qz) * inv
  return t >= -1e-9 && t <= 1 + 1e-9
}

function triangleTriangleDistSq(a0, a1, a2, b0, b1, b2) {
  if (
    segmentIntersectsTriangle(a0, a1, b0, b1, b2) ||
    segmentIntersectsTriangle(a1, a2, b0, b1, b2) ||
    segmentIntersectsTriangle(a2, a0, b0, b1, b2) ||
    segmentIntersectsTriangle(b0, b1, a0, a1, a2) ||
    segmentIntersectsTriangle(b1, b2, a0, a1, a2) ||
    segmentIntersectsTriangle(b2, b0, a0, a1, a2)
  ) {
    return 0
  }
  let best = Infinity
  _triTmp.set(b0, b1, b2)
  best = Math.min(best, _triTmp.closestPointToPoint(a0, _closestTmp).distanceToSquared(a0))
  best = Math.min(best, _triTmp.closestPointToPoint(a1, _closestTmp).distanceToSquared(a1))
  best = Math.min(best, _triTmp.closestPointToPoint(a2, _closestTmp).distanceToSquared(a2))
  _triTmp.set(a0, a1, a2)
  best = Math.min(best, _triTmp.closestPointToPoint(b0, _closestTmp).distanceToSquared(b0))
  best = Math.min(best, _triTmp.closestPointToPoint(b1, _closestTmp).distanceToSquared(b1))
  best = Math.min(best, _triTmp.closestPointToPoint(b2, _closestTmp).distanceToSquared(b2))
  best = Math.min(best, segSegDistSq(a0, a1, b0, b1), segSegDistSq(a0, a1, b1, b2), segSegDistSq(a0, a1, b2, b0))
  best = Math.min(best, segSegDistSq(a1, a2, b0, b1), segSegDistSq(a1, a2, b1, b2), segSegDistSq(a1, a2, b2, b0))
  best = Math.min(best, segSegDistSq(a2, a0, b0, b1), segSegDistSq(a2, a0, b1, b2), segSegDistSq(a2, a0, b2, b0))
  return best
}

function aabbPointDistSq(b, px, py, pz) {
  const dx = px < b[0] ? b[0] - px : px > b[3] ? px - b[3] : 0
  const dy = py < b[1] ? b[1] - py : py > b[4] ? py - b[4] : 0
  const dz = pz < b[2] ? b[2] - pz : pz > b[5] ? pz - b[5] : 0
  return dx * dx + dy * dy + dz * dz
}

function aabbDistSq(b1, b2) {
  const dx = b1[3] < b2[0] ? b2[0] - b1[3] : b2[3] < b1[0] ? b1[0] - b2[3] : 0
  const dy = b1[4] < b2[1] ? b2[1] - b1[4] : b2[4] < b1[1] ? b1[1] - b2[4] : 0
  const dz = b1[5] < b2[2] ? b2[2] - b1[5] : b2[5] < b1[2] ? b1[2] - b2[5] : 0
  return dx * dx + dy * dy + dz * dz
}

function buildTriBoundsFlat(data) {
  if (data.triBounds) return data.triBounds
  const { verts, indices, triCount } = data
  const out = new Float32Array(triCount * 6)
  for (let t = 0; t < triCount; t++) {
    const o0 = (indices ? indices[3 * t] : 3 * t) * 3
    const o1 = (indices ? indices[3 * t + 1] : 3 * t + 1) * 3
    const o2 = (indices ? indices[3 * t + 2] : 3 * t + 2) * 3
    const x0 = verts[o0], y0 = verts[o0 + 1], z0 = verts[o0 + 2]
    const x1 = verts[o1], y1 = verts[o1 + 1], z1 = verts[o1 + 2]
    const x2 = verts[o2], y2 = verts[o2 + 1], z2 = verts[o2 + 2]
    const b = t * 6
    out[b] = x0 < x1 ? (x0 < x2 ? x0 : x2) : (x1 < x2 ? x1 : x2)
    out[b + 1] = y0 < y1 ? (y0 < y2 ? y0 : y2) : (y1 < y2 ? y1 : y2)
    out[b + 2] = z0 < z1 ? (z0 < z2 ? z0 : z2) : (z1 < z2 ? z1 : z2)
    out[b + 3] = x0 > x1 ? (x0 > x2 ? x0 : x2) : (x1 > x2 ? x1 : x2)
    out[b + 4] = y0 > y1 ? (y0 > y2 ? y0 : y2) : (y1 > y2 ? y1 : y2)
    out[b + 5] = z0 > z1 ? (z0 > z2 ? z0 : z2) : (z1 > z2 ? z1 : z2)
  }
  data.triBounds = out
  return out
}

function meshPointTriangleDistSq(data, point, bestSq) {
  if (!data) return bestSq
  const px = point.x, py = point.y, pz = point.z
  if (aabbPointDistSq(data.aabb, px, py, pz) >= bestSq) return bestSq
  const { verts, indices, triCount } = data
  for (let t = 0; t < triCount; t++) {
    const o0 = (indices ? indices[3 * t] : 3 * t) * 3
    const o1 = (indices ? indices[3 * t + 1] : 3 * t + 1) * 3
    const o2 = (indices ? indices[3 * t + 2] : 3 * t + 2) * 3
    const x0 = verts[o0], y0 = verts[o0 + 1], z0 = verts[o0 + 2]
    const x1 = verts[o1], y1 = verts[o1 + 1], z1 = verts[o1 + 2]
    const x2 = verts[o2], y2 = verts[o2 + 1], z2 = verts[o2 + 2]
    const minX = x0 < x1 ? (x0 < x2 ? x0 : x2) : (x1 < x2 ? x1 : x2)
    const maxX = x0 > x1 ? (x0 > x2 ? x0 : x2) : (x1 > x2 ? x1 : x2)
    const dx = px < minX ? minX - px : px > maxX ? px - maxX : 0
    if (dx * dx >= bestSq) continue
    const minY = y0 < y1 ? (y0 < y2 ? y0 : y2) : (y1 < y2 ? y1 : y2)
    const maxY = y0 > y1 ? (y0 > y2 ? y0 : y2) : (y1 > y2 ? y1 : y2)
    const dy = py < minY ? minY - py : py > maxY ? py - maxY : 0
    if (dx * dx + dy * dy >= bestSq) continue
    const minZ = z0 < z1 ? (z0 < z2 ? z0 : z2) : (z1 < z2 ? z1 : z2)
    const maxZ = z0 > z1 ? (z0 > z2 ? z0 : z2) : (z1 > z2 ? z1 : z2)
    const dz = pz < minZ ? minZ - pz : pz > maxZ ? pz - maxZ : 0
    if (dx * dx + dy * dy + dz * dz >= bestSq) continue
    _a0.set(x0, y0, z0); _a1.set(x1, y1, z1); _a2.set(x2, y2, z2)
    _triTmp.set(_a0, _a1, _a2)
    const d2 = _triTmp.closestPointToPoint(point, _closestTmp).distanceToSquared(point)
    if (d2 < bestSq) bestSq = d2
  }
  return bestSq
}

// Exact 3D closest triangle distance from a point to all visible meshes of a player.
function visiblePlayerTrianglePointGap(player, groupInv, point, excludeMitt, cache) {
  let bestSq = Infinity
  let closestMesh = null
  const meshes = []
  player.group.traverse((obj) => {
    if (!obj.isMesh || !obj.visible) return
    if (excludeMitt && obj.parent?.name === 'mitt') return
    const data = extractMeshData(obj, groupInv, cache)
    if (data) meshes.push([obj, data, aabbPointDistSq(data.aabb, point.x, point.y, point.z)])
  })
  // Test nearest bounding boxes first to tighten bestSq immediately.
  meshes.sort((a, b) => a[2] - b[2])
  for (const [obj, data, lb] of meshes) {
    if (lb >= bestSq) break
    const nextSq = meshPointTriangleDistSq(data, point, bestSq)
    if (nextSq < bestSq) {
      bestSq = nextSq
      closestMesh = obj.name || obj.parent?.name || 'mesh'
    }
  }
  return { distance: Math.sqrt(bestSq), closestMesh }
}

// Exact 3D triangle-vs-triangle distance between the rendered mitt and all visible
// meshes of another player (catches leather-into-trousers intersections cleanly).
function visibleMittToPlayerTriangleGap(mittMesh, player, groupInv, cache) {
  if (!mittMesh?.visible || !mittMesh.parent?.visible) return { distance: Infinity, intersecting: false }
  const mittData = extractMeshData(mittMesh, groupInv, cache)
  if (!mittData) return { distance: Infinity, intersecting: false }
  const mittBox = mittData.aabb
  const mittBounds = buildTriBoundsFlat(mittData)
  const mVerts = mittData.verts
  const mIdx = mittData.indices
  const mCount = mittData.triCount

  const runnerMeshes = []
  player.group.traverse((obj) => {
    if (!obj.isMesh || !obj.visible || obj.parent?.name === 'mitt') return
    const data = extractMeshData(obj, groupInv, cache)
    if (data) runnerMeshes.push([obj, data, aabbDistSq(mittBox, data.aabb)])
  })
  runnerMeshes.sort((a, b) => a[2] - b[2])

  // Seed bestSq with one fast vertex-pair sample from the closest mesh so distant
  // meshes & triangle pairs are pruned immediately on their AABB lower bound.
  let bestSq = Infinity
  let closestMesh = null
  if (runnerMeshes.length) {
    const [, firstData] = runnerMeshes[0]
    const mx = 0.5 * (mittBox[0] + mittBox[3])
    const my = 0.5 * (mittBox[1] + mittBox[4])
    const mz = 0.5 * (mittBox[2] + mittBox[5])
    // Find runner vertex closest to mitt center, then mitt vertex closest to that runner vertex.
    const rv = firstData.verts
    const rIdx = firstData.indices
    let nearR = 0, nearRd2 = Infinity
    const rLen = firstData.triCount * 3
    for (let k = 0; k < rLen; k += 3) {
      const o = (rIdx ? rIdx[k] : k) * 3
      const dx = rv[o] - mx, dy = rv[o + 1] - my, dz = rv[o + 2] - mz
      const d2 = dx * dx + dy * dy + dz * dz
      if (d2 < nearRd2) { nearRd2 = d2; nearR = o }
    }
    const rx = rv[nearR], ry = rv[nearR + 1], rz = rv[nearR + 2]
    for (let k = 0; k < mCount * 3; k += 3) {
      const o = (mIdx ? mIdx[k] : k) * 3
      const dx = mVerts[o] - rx, dy = mVerts[o + 1] - ry, dz = mVerts[o + 2] - rz
      const d2 = dx * dx + dy * dy + dz * dz
      if (d2 < bestSq) bestSq = d2
    }
    closestMesh = runnerMeshes[0][0].name || runnerMeshes[0][0].parent?.name || 'mesh'
  }

  for (const [obj, pData, lb] of runnerMeshes) {
    if (lb >= bestSq || bestSq === 0) break
    const pBounds = buildTriBoundsFlat(pData)
    const pVerts = pData.verts
    const pIdx = pData.indices
    const pCount = pData.triCount
    for (let i = 0; i < pCount && bestSq > 0; i++) {
      const pb = i * 6
      const px0 = pBounds[pb], py0 = pBounds[pb + 1], pz0 = pBounds[pb + 2]
      const px1 = pBounds[pb + 3], py1 = pBounds[pb + 4], pz1 = pBounds[pb + 5]
      const mdx = px1 < mittBox[0] ? mittBox[0] - px1 : mittBox[3] < px0 ? px0 - mittBox[3] : 0
      const mdy = py1 < mittBox[1] ? mittBox[1] - py1 : mittBox[4] < py0 ? py0 - mittBox[4] : 0
      const mdz = pz1 < mittBox[2] ? mittBox[2] - pz1 : mittBox[5] < pz0 ? pz0 - mittBox[5] : 0
      if (mdx * mdx + mdy * mdy + mdz * mdz >= bestSq) continue

      const po0 = (pIdx ? pIdx[3 * i] : 3 * i) * 3
      const po1 = (pIdx ? pIdx[3 * i + 1] : 3 * i + 1) * 3
      const po2 = (pIdx ? pIdx[3 * i + 2] : 3 * i + 2) * 3
      _a0.set(pVerts[po0], pVerts[po0 + 1], pVerts[po0 + 2])
      _a1.set(pVerts[po1], pVerts[po1 + 1], pVerts[po1 + 2])
      _a2.set(pVerts[po2], pVerts[po2 + 1], pVerts[po2 + 2])

      for (let j = 0; j < mCount && bestSq > 0; j++) {
        const mb = j * 6
        const dx = px1 < mittBounds[mb] ? mittBounds[mb] - px1 : mittBounds[mb + 3] < px0 ? px0 - mittBounds[mb + 3] : 0
        if (dx * dx >= bestSq) continue
        const dy = py1 < mittBounds[mb + 1] ? mittBounds[mb + 1] - py1 : mittBounds[mb + 4] < py0 ? py0 - mittBounds[mb + 4] : 0
        if (dx * dx + dy * dy >= bestSq) continue
        const dz = pz1 < mittBounds[mb + 2] ? mittBounds[mb + 2] - pz1 : mittBounds[mb + 5] < pz0 ? pz0 - mittBounds[mb + 5] : 0
        if (dx * dx + dy * dy + dz * dz >= bestSq) continue

        const mo0 = (mIdx ? mIdx[3 * j] : 3 * j) * 3
        const mo1 = (mIdx ? mIdx[3 * j + 1] : 3 * j + 1) * 3
        const mo2 = (mIdx ? mIdx[3 * j + 2] : 3 * j + 2) * 3
        _b0.set(mVerts[mo0], mVerts[mo0 + 1], mVerts[mo0 + 2])
        _b1.set(mVerts[mo1], mVerts[mo1 + 1], mVerts[mo1 + 2])
        _b2.set(mVerts[mo2], mVerts[mo2 + 1], mVerts[mo2 + 2])
        const d2 = triangleTriangleDistSq(_a0, _a1, _a2, _b0, _b1, _b2)
        if (d2 < bestSq) {
          bestSq = d2
          closestMesh = obj.name || obj.parent?.name || 'mesh'
        }
      }
    }
  }
  return { distance: Math.sqrt(bestSq), intersecting: bestSq === 0, closestMesh }
}

function isContactStateMismatch(rust, mesh) {
  if (rust == null || !Number.isFinite(rust)) return false
  const rustTouches = rust <= 1e-6
  const meshTouches = mesh <= 1e-5
  return rustTouches !== meshTouches
}

// Reusable per-player joint, body, and glove triangle audit for both first base (#1125)
// and single-outfielder fly chases (#1136). All reference measurements are optional;
// unavailable references are reported explicitly with rust: null, unavailable: true.
export function measurePhysicalPlayer(player, sample, gloveState, ballCenter, ballRadius, groupInv, options = {}) {
  const { role = 'player', t = 0, refs = null, cache = null } = options
  const playerId = player.profile?.playerId ?? player.profile?.id ?? 0
  const rigidViolations = player.rigidViolations()
  const actualJoints = player.jointPositions()
  const rustJoints = sample.joints
  let maxJointErr = 0
  let worstJointIdx = -1
  for (let i = 0; i < 13; i++) {
    const err = actualJoints[i].distanceTo(new Vector3(...rustJoints[i]))
    if (err > maxJointErr) {
      maxJointErr = err
      worstJointIdx = i
    }
  }
  const headPivotErr = actualJoints[13].distanceTo(new Vector3(...rustJoints[13]))
  const skullPos = typeof player.skullCenter === 'function' ? player.skullCenter() : actualJoints[13]
  const skullCenterErr = skullPos ? skullPos.distanceTo(new Vector3(...rustJoints[13])) : headPivotErr

  const rows = []
  function record(surfaces, rust, mesh, tol, checkContact = false) {
    const unavailable = rust == null || !Number.isFinite(rust)
    const contactMismatch = !unavailable && checkContact && isContactStateMismatch(rust, mesh)
    const distanceMismatch = !unavailable && Math.abs(rust - mesh) > tol
    rows.push({
      role,
      player: playerId,
      t,
      surfaces,
      rust: unavailable ? null : rust,
      mesh,
      unavailable,
      contactMismatch,
      mismatch: contactMismatch || distanceMismatch,
    })
  }

  let bodyBall = null
  if (ballCenter && Number.isFinite(ballRadius)) {
    const raw = visiblePlayerTrianglePointGap(player, groupInv, ballCenter, true, cache)
    const signedGap = raw.distance - ballRadius
    bodyBall = {
      gap: Math.max(0, signedGap),
      signedGap,
      penetrating: signedGap < -1e-6,
      closestMesh: raw.closestMesh,
    }
    record('ball / visible body', refs?.body ?? null, bodyBall.gap, 0.05, true)
  }

  let mittFaceDepth = null
  let mittPocketOffset = null
  let mittLeatherBall = null
  let mittMinZ = null
  const mittMeasured = Boolean(player.mitt?.group?.visible && gloveState && player.mitt.measured !== false)
  if (mittMeasured) {
    const { group: mittGroup, mesh: mittMesh } = player.mitt
    const mittData = extractMeshData(mittMesh, groupInv, cache)
    mittMinZ = mittData ? mittData.aabb[2] : null
    if (ballCenter) {
      const mittToGroup = new Matrix4().multiplyMatrices(groupInv, mittGroup.matrixWorld)
      const pocketPos = new Vector3(0, 0, 0).applyMatrix4(mittToGroup)
      const normalWorld = new Vector3(-1, 0, 0).transformDirection(mittToGroup).normalize()
      const delta = ballCenter.clone().sub(pocketPos)
      mittFaceDepth = delta.dot(normalWorld)
      mittPocketOffset = delta.length()
      record('ball center / mitt face plane', refs?.depth ?? null, mittFaceDepth, 1e-6, false)
      record('ball center / mitt pocket', refs?.offset ?? null, mittPocketOffset, 1e-6, false)

      const leatherDist = Math.sqrt(meshPointTriangleDistSq(mittData, ballCenter, Infinity))
      const signedGap = leatherDist - ballRadius
      mittLeatherBall = {
        gap: Math.max(0, signedGap),
        signedGap,
        penetrating: signedGap < -1e-6,
      }
      // Expose actual drawn mitt-leather gap in the panel (no separate Rust leather reference in v1).
      record('ball / mitt leather', null, mittLeatherBall.signedGap, Infinity, false)
    }
  }

  return {
    rigidViolations,
    jointError: { maxM: maxJointErr, worstJointIdx, headPivotErr, skullCenterErr },
    bodyBall,
    mittFaceDepth,
    mittPocketOffset,
    mittLeatherBall,
    mittMinZ,
    rows,
  }
}

// Measure full Model 2 visible meshes & equipment against Rust's recorded
// first-base measurements using exact 3D triangles. Never alters a pose.
export function measureModel2Surfaces(model, ball, { r, frame }) {
  model.group.updateMatrixWorld(true)
  const groupInv = new Matrix4().copy(model.group.matrixWorld).invert()
  const center = ball.position.clone().sub(model.group.position)
  const ballR = r.geometry.ballRadius
  const bagSpec = r.geometry.bag
  const cache = new Map()

  const rows = []
  const jointErrors = {}
  const rigidViolations = {}
  const players = {}

  function checkRow(role, surfaces, rust, mesh, tol, checkContact = false) {
    const player = r[role].playerId ?? r[role].id
    const unavailable = rust == null || !Number.isFinite(rust)
    const contactMismatch = !unavailable && checkContact && isContactStateMismatch(rust, mesh)
    const distanceMismatch = !unavailable && Math.abs(rust - mesh) > tol
    rows.push({
      role,
      player,
      t: frame.t,
      surfaces,
      rust: unavailable ? null : rust,
      mesh,
      unavailable,
      contactMismatch,
      mismatch: contactMismatch || distanceMismatch,
    })
  }

  for (const role of ['receiver', 'runner']) {
    const body = model[role]
    const gloveState = role === 'receiver'
      ? { pocket: frame.pocket, normal: frame.normal, inPocket: frame.inPocket, held: frame.held }
      : null
    const refs = frame.measure
      ? (role === 'receiver'
        ? { body: frame.measure.receiver, depth: frame.measure.depth, offset: frame.measure.offset }
        : { body: frame.measure.runner })
      : null
    const audit = measurePhysicalPlayer(body, frame[role], gloveState, center, ballR, groupInv, {
      role,
      t: frame.t,
      refs,
      cache,
    })
    players[role] = audit
    jointErrors[role] = audit.jointError
    rigidViolations[role] = audit.rigidViolations

    for (const side of sides) {
      const rustGap = frame[role][side]?.gap
      const meshGap = meshBagBoxDistance(body.feet[side], bagSpec, groupInv)
      checkRow(role, side + ' shoe / first', rustGap, meshGap, 1e-4, true)
    }
    rows.push(...audit.rows)
  }

  let mittTag = null
  if (model.receiver.mitt?.group?.visible && model.receiver.mitt.measured !== false) {
    mittTag = visibleMittToPlayerTriangleGap(model.receiver.mitt.mesh, model.runner, groupInv, cache)
    checkRow('runner', 'visible mitt / visible runner', frame.measure?.tag ?? null, mittTag.distance, 0.06, true)
  }

  return {
    rows,
    jointErrors,
    rigidViolations,
    players,
    mittLeatherBallGap: players.receiver?.mittLeatherBall?.gap ?? null,
    mittLeatherSignedGap: players.receiver?.mittLeatherBall?.signedGap ?? null,
    mittMinZ: players.receiver?.mittMinZ ?? null,
    mittTagGap: mittTag?.distance ?? null,
    mittTagIntersecting: mittTag?.intersecting ?? false,
  }
}

// Compare independent distances only where Rust supplied a measurement.
// Report mismatches; never adjust a pose to close a gap.
export function measure(model, ball, physical) {
  const { r, frame } = physical
  if (model.mode === 'model2') {
    return measureModel2Surfaces(model, ball, physical).rows
  }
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
