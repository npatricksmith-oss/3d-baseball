import {
  BufferGeometry,
  Color,
  Euler,
  Float32BufferAttribute,
  Matrix4,
  Triangle,
  Vector3,
} from 'three'
import { geometry } from './shapes.js'

// Cross sections in mm from the tip to the heel. Half-width, underside,
// top of the midsole, crown and half-opening. The ball of the foot spreads
// past the arch. The low collar dips below the ankle and rises at the heel.
// Keep the underside within the roll envelope in legs.js.
const sections = [
  [-203, 0, -35, -31, -24, 0],
  [-201.5, 13, -36, -31, -19, 0],
  [-198, 23, -39, -31, -16, 0],
  [-190, 36, -47, -33, -13, 0],
  [-181, 44, -55, -36, -12, 0],
  [-158, 54, -72, -48, -15, 0],
  [-142, 57, -80, -54, -14, 0],
  [-130, 58, -81, -61, -14, 0],
  [-114, 58, -81, -62, -10, 0],
  [-98, 56, -80, -62, -4, 0],
  [-82, 53, -79, -61, 5, 0],
  [-66, 50, -78, -58, 17, 0],
  [-50, 48, -73, -55, 29, 0],
  [-42, 47, -70, -53, 31, 21],
  [-29, 46, -68, -52, 16, 33],
  [-10, 47, -74, -53, 5, 39],
  [10, 48, -80, -54, 4, 39],
  [32, 48, -81, -53, 11, 32],
  [48, 45, -82, -52, 22, 17],
  [56, 43, -82, -51, 27, 0],
  [67, 36, -82, -48, 30, 0],
  [76, 25, -88, -48, 16, 0],
  [80, 16, -89, -46, 4, 0],
  [82, 0, -90, -45, -3, 0],
]

// Sweep one strip on each side. Separate strips give piping and rubber
// hard edges but keep the shoe in the same draw as its studs and laces.
function panel(add, color, section) {
  const points = [],
    indices = []
  for (const side of [-1, 1]) {
    for (const row of sections) {
      const strip = section(...row)
      const n = strip.length
      for (const [j, [y, z]] of strip.entries()) {
        const i = points.length / 3
        // Round the heel counter above a narrower outsole. A vertical
        // sidewall would snap the ankle up as it grazed a rounded bag.
        const x = row[0]
        const flare = Math.max(0, 1 - Math.abs(z + 22) / 50)
        const heel = Math.max(0, x / 82) ** 2
        const width = 0.88 + 0.19 * flare
        points.push((x + 15 * heel * flare) / 1000, (side * y * width) / 1000, z / 1000)
        if (row === sections[0] || !j) continue
        const a = i - n - 1,
          b = i - n,
          c = i - 1
        if (side === 1) indices.push(a, b, i, a, i, c)
        else indices.push(a, i, b, a, c, i)
      }
    }
  }
  const mesh = new BufferGeometry()
  mesh.setAttribute('position', new Float32BufferAttribute(points, 3))
  mesh.setIndex(indices)
  mesh.computeVertexNormals()
  add(mesh, color)
}

export const cleatWhite = '#ecebe4'

export function drawCleat({ add, loft, seam }, kit) {
  const black = kit.umpire
  const leather = new Color(black ? '#23252a' : cleatWhite)
  const dye = new Color(black ? '#15171b' : kit.primary)
  const trim = new Color(black ? '#313339' : kit.trim)
  const rubber = black ? '#15161a' : '#bbbcb9'
  const lace = black ? '#101115' : '#fffdf5'
  const toe = new Color('#a89077')
  const plate = new Color('#353337')
  panel(
    add,
    ({ x }) => (x < -0.18 && !black ? toe : plate),
    (x, w, z, rim) => [
      [0, z],
      [(x > 56 ? 0.54 : 0.78) * w, z],
      [0.94 * w, z + 0.22 * (rim - z)],
    ],
  )
  panel(add, rubber, (x, w, z, rim) => [
    [0.94 * w, z + 0.22 * (rim - z)],
    [w, z + 0.46 * (rim - z)],
    [0.985 * w, rim],
  ])
  // Inset the side panel between the sole and the laces. The colours
  // meet on common edges, even where the heel wraps around the back.
  const dark = new Color(kit.dark)
  function edge(x, rim, crown) {
    const u = Math.max(0, (x + 126) / 208)
    const rise = Math.max(0, (x + 60) / 142)
    const top = rim + (crown - rim) * (0.22 + 0.51 * rise)
    return [top - 18 * u, top, top + 3 * u]
  }
  const band = (index) => (x, w, z, rim, crown) => {
    const heights = edge(x, rim, crown)
    return [
      [w, heights[index]],
      [w, heights[index + 1]],
    ]
  }
  const welt = leather.clone().multiplyScalar(0.87)
  const heel = leather.clone().lerp(dye, 0.36)
  const quarter = leather.clone().multiplyScalar(0.67)
  panel(
    add,
    ({ x }) => (x > 0.032 ? leather : welt),
    (x, w, z, rim, crown) => [
      [0.985 * w, rim],
      [w, edge(x, rim, crown)[0]],
    ],
  )
  panel(add, dye, band(0))
  panel(add, trim, band(1))
  panel(
    add,
    ({ x }) => {
      if (x < -0.142) return leather
      return x > 0.032 ? heel : quarter
    },
    (x, w, z, rim, crown, opening) => {
      const bottom = edge(x, rim, crown)[2]
      const lip = opening || 0.4 * w
      return [
        [w, bottom],
        [w * 0.955, bottom + 0.48 * (crown - bottom)],
        [Math.max(0.77 * w, lip), bottom + 0.83 * (crown - bottom)],
        [lip, crown],
      ]
    },
  )
  panel(
    add,
    ({ x }) => (x < -0.132 || x > 0.051 ? leather : dark),
    (x, w, z, rim, crown, opening) => [
      [opening || 0.4 * w, crown],
      [0, crown - (opening ? 20 : 0)],
    ],
  )

  const collar = sections.filter(([x]) => x >= -50 && x <= 56)
  for (const side of [-1, 1]) {
    seam(
      kit.dark,
      0.0034,
      collar.map(([x, , , , h, gap]) => [x / 1000, (side * gap) / 1000, h / 1000]),
    )
  }
  // Lace crossings follow the changing instep slope and tuck into the
  // leather on each side of the tongue.
  const throat = sections.filter(([x]) => x >= -130 && x <= -50)
  for (const side of [-1, 1]) {
    for (let i = 1; i < throat.length; i++) {
      const [x, w, , , h] = throat[i - 1]
      const [end, width, , , top] = throat[i]
      seam(lace, 0.002, [
        [x / 1000, side * w * 0.00051, (h - 5) / 1000],
        [(x + end) / 2000, 0, (h + top + 5 + side * 3) / 2000],
        [end / 1000, -side * width * 0.00051, (top - 5) / 1000],
      ])
    }
    // Loop back into the knot above the last pair of eyelets.
    seam(lace, 0.002, [
      [-0.063, 0, 0.021],
      [-0.054, side * 0.019, 0.037],
      [-0.056, side * 0.03, 0.031],
      [-0.063, side * 0.019, 0.024],
      [-0.063, 0, 0.023],
      [-0.078, side * 0.022, 0.016],
      [-0.086, side * 0.039, -0.005],
    ])
    for (const [x, y] of [
      [-0.12, 0.027],
      [-0.074, 0.032],
      [0.006, 0.026],
      [0.046, 0.026],
    ]) {
      loft(
        '#444347',
        [
          [-0.092, 0.01, 0.005, x, side * y],
          [-0.081, 0.012, 0.009, x, side * y],
          [-0.075, 0.014, 0.011, x, side * y],
        ],
        8,
      )
    }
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
