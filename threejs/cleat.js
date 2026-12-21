import { Color, Euler, Matrix4, Triangle, Vector3 } from 'three'
import { geometry } from './shapes.js'

const ivory = '#f8f7ed'

export function drawCleat({ loft, oval, bar }, kit) {
  const umpire = Boolean(kit?.umpire)
  const sole = umpire ? '#232830' : ivory
  const upper = kit?.dark ?? '#181c22'
  const accent = umpire ? '#1f242c' : kit.primary
  const stripe = umpire ? '#2b313a' : kit.trim
  const lace = umpire ? '#14171c' : ivory
  // The batter pivots 13 cm ahead of the ankle. Roll the sole up
  // beyond the studs so the toe box clears the dirt on a heel lift.
  // Dark rubber below the midsole and a scuffed toe. Keep all sole
  // and stud vertices identical to the footprint used by the IK.
  const midsole = new Color(sole)
  const leather = new Color(upper)
  loft(({ z }) => midsole.clone().multiplyScalar(z < -0.082 ? 0.34 : 0.86), [
    [-0.09, 0.106, 0.06, -0.024],
    [-0.083, 0.117, 0.066, -0.025],
    [-0.072, 0.129, 0.071, -0.029],
    [-0.055, 0.143, 0.067, -0.038],
    [-0.04, 0.144, 0.062, -0.053],
  ])
  loft(({ x, z }) => leather.clone().multiplyScalar(z > 0 ? 0.62 : x < -0.115 ? 1.52 : 1), [
    [-0.075, 0.126, 0.071, -0.026],
    [-0.062, 0.136, 0.074, -0.034],
    [-0.047, 0.145, 0.073, -0.045],
    [-0.035, 0.151, 0.071, -0.052],
    [-0.023, 0.132, 0.068, -0.041],
    [-0.011, 0.099, 0.064, -0.02],
    [0.033, 0.067, 0.061, 0.004],
  ])
  oval(accent, 0.051, 0, -0.026, 0.047, 0.066, 0.043)
  for (const sign of [-1, 1]) {
    bar(stripe, [-0.106, sign * 0.065, -0.055], [-0.02, sign * 0.064, -0.019], 0.005, 0.01)
    bar(accent, [-0.072, sign * 0.07, -0.06], [0.017, sign * 0.065, -0.024], 0.005, 0.009)
    for (const x of [-0.116, -0.062, 0.042])
      bar(upper, [x, sign * 0.029, -0.078], [x, sign * 0.029, -0.092], 0.014, 0.01)
  }
  for (let i = 0; i < 4; i++) {
    const x = -0.124 + 0.017 * i,
      z = -0.014 + 0.009 * i
    bar(lace, [x, -0.024, z], [x + 0.012, 0.024, z + 0.005], 0.0035)
    bar(lace, [x, 0.024, z], [x + 0.012, -0.024, z + 0.005], 0.0035)
  }
}

// Vertical separation from the rounded top of field.js's 46 x 46 x 9 cm
// bag. In bag coordinates the top is a square swept by a 26 mm sphere.
const half = 0.204
const radius = 0.026
const shoulder = 0.064
const top = shoulder + radius

// On a straight edge, the highest point of the bag relative to the
// edge is either an endpoint or a tangent on a shoulder or corner.
function edgeRise(a, b, best) {
  if (Math.min(a.z, b.z) + best >= top) return best
  const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z
  for (const side of [-half, half]) {
    // Each shoulder is a circular arc extruded along one side.
    if (dx && Math.max(a.x * side, b.x * side) > half * half) {
      const tilt = dz / dx
      const height = radius / Math.sqrt(1 + tilt * tilt)
      const t = (side - tilt * height - a.x) / dx
      if (t > 0 && t < 1 && Math.abs(a.y + t * dy) <= half)
        best = Math.max(best, shoulder + height - a.z - t * dz)
    }
    if (dy && Math.max(a.y * side, b.y * side) > half * half) {
      const tilt = dz / dy
      const height = radius / Math.sqrt(1 + tilt * tilt)
      const t = (side - tilt * height - a.y) / dy
      if (t > 0 && t < 1 && Math.abs(a.x + t * dx) <= half)
        best = Math.max(best, shoulder + height - a.z - t * dz)
    }
  }
  return best
}

// A face can have an isolated interior maximum only on a spherical
// corner. On a flat or cylindrical patch a maximum extends to an edge.
const ab = new Vector3(), ac = new Vector3(), normal = new Vector3()
const tangent = new Vector3()
function cornerRise(a, b, c, x, y, best) {
  for (const [p, q] of [[a, b], [b, c], [c, a]]) {
    // Slice the sphere vertically along the edge and find the tangent
    // on that smaller circle, measured from its closest point in XY.
    const dx = q.x - p.x, dy = q.y - p.y, dz = q.z - p.z
    const length2 = dx * dx + dy * dy
    if (!length2) continue
    const u = ((x - p.x) * dx + (y - p.y) * dy) / length2
    const r2 = radius ** 2 - (p.x + u * dx - x) ** 2 - (p.y + u * dy - y) ** 2
    if (r2 <= 0) continue
    const height = Math.sqrt(r2 * length2 / (length2 + dz * dz))
    const t = u - dz * height / length2
    if (t > 0 && t < 1) best = Math.max(best, shoulder + height - p.z - t * dz)
  }
  normal.crossVectors(ab.subVectors(b, a), ac.subVectors(c, a))
  if (!normal.z) return best
  normal.setLength(Math.sign(normal.z) * radius)
  tangent.set(x, y, shoulder).add(normal)
  // Only the XY projection has to lie in the face. Move the tangent
  // vertically onto the face plane before testing barycentric coordinates.
  const rise = ab.subVectors(tangent, a).dot(normal) / normal.z
  if (rise > best) {
    tangent.z -= rise
    if (Triangle.containsPoint(tangent, a, b, c)) best = rise
  }
  return best
}

const points = []
export function bagPenetration(mesh, matrix, x, y) {
  const vertices = mesh.attributes.position
  const indices = mesh.index.array
  let best = -Infinity
  let lowest = Infinity
  for (let j = 0; j < vertices.count; j++) {
    const p = points[j] ??= new Vector3()
    p.fromBufferAttribute(vertices, j).applyMatrix4(matrix)
    const dx = p.x - x, dy = p.y - y
    p.set((dx + dy) / Math.SQRT2, (dx - dy) / Math.SQRT2, p.z)
    lowest = Math.min(lowest, p.z)
    if (p.z + best >= top) continue
    const u = Math.max(0, Math.abs(p.x) - half)
    const v = Math.max(0, Math.abs(p.y) - half)
    const r2 = radius ** 2 - u * u - v * v
    if (r2 >= 0) best = Math.max(best, shoulder + Math.sqrt(r2) - p.z)
  }
  if (lowest + best >= top) return best
  for (let j = 0; j < indices.length; j += 3) {
    const a = points[indices[j]], b = points[indices[j + 1]], c = points[indices[j + 2]]
    if (Math.min(a.z, b.z, c.z) + best >= top) continue
    const left = Math.min(a.x, b.x, c.x), right = Math.max(a.x, b.x, c.x)
    const bottom = Math.min(a.y, b.y, c.y), upper = Math.max(a.y, b.y, c.y)
    const extent = half + radius
    if (left > extent || right < -extent || bottom > extent || upper < -extent) continue
    best = edgeRise(a, b, best)
    best = edgeRise(b, c, best)
    best = edgeRise(c, a, best)
    for (const x of [-half, half]) {
      if (x < 0 ? left >= x : right <= x) continue
      for (const y of [-half, half]) {
        if (y < 0 ? bottom >= y : upper <= y) continue
        best = cornerRise(a, b, c, x, y, best)
      }
    }
  }
  return best
}

let cleat
const rotation = new Euler()
const matrix = new Matrix4()

export function cleatRise({ ankle, toe, heel, bank }, offset) {
  cleat ??= geometry((draw) => drawCleat(draw, {}))
  matrix.makeRotationFromEuler(rotation.set(bank, -heel, -toe, 'ZYX')).setPosition(ankle)
  return Math.min(0.09, bagPenetration(cleat, matrix, ankle.x - offset.x, ankle.y - offset.y))
}
