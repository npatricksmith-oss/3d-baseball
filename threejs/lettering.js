import { BufferGeometry, Float32BufferAttribute, Vector2, Vector3 } from 'three'

// Club names in block capitals. Each letter is a set of strokes, in the units
// of the back numbers: x runs from -1 to 1 and y from 0 at the top to 4.
// prettier-ignore
const letters = {
  A: [[[-1, 4], [-1, 1], [-0.5, 0], [0.5, 0], [1, 1], [1, 4]], [[-1, 2.5], [1, 2.5]]],
  B: [[[-1, 0], [0.6, 0], [1, 0.4], [1, 1.6], [0.6, 2], [1, 2.4], [1, 3.6], [0.6, 4], [-1, 4], [-1, 0]], [[-1, 2], [0.6, 2]]],
  C: [[[1, 1], [1, 0.4], [0.6, 0], [-0.6, 0], [-1, 0.4], [-1, 3.6], [-0.6, 4], [0.6, 4], [1, 3.6], [1, 3]]],
  D: [[[-1, 0], [0.4, 0], [1, 0.6], [1, 3.4], [0.4, 4], [-1, 4], [-1, 0]]],
  E: [[[1, 0], [-1, 0], [-1, 4], [1, 4]], [[-1, 2], [0.6, 2]]],
  F: [[[1, 0], [-1, 0], [-1, 4]], [[-1, 2], [0.6, 2]]],
  G: [[[1, 1], [1, 0.4], [0.6, 0], [-0.6, 0], [-1, 0.4], [-1, 3.6], [-0.6, 4], [0.6, 4], [1, 3.6], [1, 2.2], [0.1, 2.2]]],
  H: [[[-1, 0], [-1, 4]], [[1, 0], [1, 4]], [[-1, 2], [1, 2]]],
  I: [[[0, 0], [0, 4]]],
  J: [[[1, 0], [1, 3.6], [0.6, 4], [-0.6, 4], [-1, 3.6], [-1, 2.9]]],
  K: [[[-1, 0], [-1, 4]], [[1, 0], [-1, 2.4]], [[-0.3, 1.6], [1, 4]]],
  L: [[[-1, 0], [-1, 4], [1, 4]]],
  M: [[[-1.2, 0], [-1.2, 4]], [[-1.1, 0], [0, 2.4], [1.1, 0]], [[1.2, 0], [1.2, 4]]],
  N: [[[-1, 0], [-1, 4]], [[-0.9, 0.1], [0.9, 3.9]], [[1, 0], [1, 4]]],
  O: [[[-1, 0.4], [-0.6, 0], [0.6, 0], [1, 0.4], [1, 3.6], [0.6, 4], [-0.6, 4], [-1, 3.6], [-1, 0.4]]],
  P: [[[-1, 4], [-1, 0], [0.6, 0], [1, 0.4], [1, 1.9], [0.6, 2.3], [-1, 2.3]]],
  Q: [[[-1, 0.4], [-0.6, 0], [0.6, 0], [1, 0.4], [1, 3.6], [0.6, 4], [-0.6, 4], [-1, 3.6], [-1, 0.4]], [[0.2, 2.9], [1.1, 4.2]]],
  R: [[[-1, 4], [-1, 0], [0.6, 0], [1, 0.4], [1, 1.7], [0.6, 2.1], [-1, 2.1]], [[0.1, 2.1], [1, 4]]],
  S: [[[1, 0.9], [1, 0.4], [0.6, 0], [-0.6, 0], [-1, 0.4], [-1, 1.6], [-0.6, 2], [0.6, 2], [1, 2.4], [1, 3.6], [0.6, 4], [-0.6, 4], [-1, 3.6], [-1, 3.1]]],
  T: [[[-1, 0], [1, 0]], [[0, 0], [0, 4]]],
  U: [[[-1, 0], [-1, 3.6], [-0.6, 4], [0.6, 4], [1, 3.6], [1, 0]]],
  V: [[[-1, 0], [0, 4], [1, 0]]],
  W: [[[-1.3, 0], [-0.7, 4], [0, 1.4], [0.7, 4], [1.3, 0]]],
  X: [[[-1, 0], [1, 4]], [[1, 0], [-1, 4]]],
  Y: [[[-1, 0], [0, 2], [1, 0]], [[0, 2], [0, 4]]],
  Z: [[[-1, 0], [1, 0], [-1, 4], [1, 4]]],
  '.': [[[0, 3.4], [0, 4]]],
}
const halfWidths = { I: 0.05, '.': 0.05, M: 1.2, W: 1.3 }
const gap = 1.05

// Lay a word out around x = 0. The result is in letter units.
export function layout(word) {
  const paths = []
  let x = 0
  // Accents have no strokes of their own. An unknown sign takes no room.
  for (const sign of word.normalize('NFD').toUpperCase()) {
    if (sign === ' ') x += 1.2
    const strokes = letters[sign]
    if (!strokes) continue
    const half = halfWidths[sign] ?? 1
    for (const path of strokes) paths.push(path.map(([a, b]) => [x + half + a, b]))
    x += 2 * half + gap
  }
  const width = Math.max(0, x - gap)
  return { width, paths: paths.map((path) => path.map(([a, b]) => [a - width / 2, b])) }
}

// Sew strokes on the cloth. `paths` holds lines of [across, height] in metres,
// `layers` gives each layer's half width, height above the cloth and color, and
// `place` finds the point on the garment. A mirrored player gets mirrored
// strokes, so that they read correctly.
export function sew(add, paths, layers, place, mirror, step = 0.034) {
  for (const path of paths) {
    const line = []
    for (const [x, z] of path) {
      const p = new Vector2(x, z)
      // Subdivide long strokes before projecting onto the cloth so
      // straight edges cannot cut through a curved back.
      const prev = line.at(-1)
      if (prev) {
        const n = Math.ceil(p.distanceTo(prev) / step)
        for (let k = 1; k < n; k++) line.push(prev.clone().lerp(p, k / n))
      }
      line.push(p)
    }
    const closed = line[0].equals(line.at(-1))
    const normals = line.slice(1).map((b, j) => {
      const a = line[j]
      return new Vector2(b.y - a.y, a.x - b.x).normalize()
    })
    for (const [width, offset, color] of layers) {
      const vertices = []
      const indices = []
      for (const [j, p] of line.entries()) {
        const before = normals[j - 1] ?? (closed ? normals.at(-1) : normals[0])
        const after = normals[j] ?? (closed ? normals[0] : before)
        const join = before.clone().add(after).normalize()
        for (const side of [-1, 1]) {
          const edge = p
            .clone()
            .addScaledVector(join, (side * width) / Math.max(0.55, join.dot(after)))
          vertices.push(...place(edge.x * mirror, edge.y, offset).toArray())
        }
        const k = 2 * j
        if (j) indices.push(k - 2, k - 1, k, k, k - 1, k + 1)
      }
      const patch = new BufferGeometry()
      patch.setAttribute('position', new Float32BufferAttribute(vertices, 3))
      patch.setIndex(mirror < 0 ? indices.reverse() : indices)
      patch.computeVertexNormals()
      add(patch, color)
    }
  }
}

// The point at an angle and height on a lofted garment, raised off the cloth.
export function onCloth(rows, sculpt, theta, z, offset) {
  const hi = Math.max(1, rows.findIndex(([h]) => h >= z))
  const a = rows[hi - 1], b = rows[hi]
  const u = (z - a[0]) / (b[0] - a[0])
  const [depth, width, x] = [1, 2, 3].map((k) => (1 - u) * (a[k] ?? 0) + u * (b[k] ?? 0))
  const at = (angle) => {
    const v = new Vector3(x + depth * Math.cos(angle), width * Math.sin(angle), z)
    sculpt?.(v, angle)
    return v
  }
  const along = at(theta + 0.01).sub(at(theta - 0.01))
  const out = Math.hypot(along.x, along.y) || 1
  const v = at(theta)
  v.x += (offset * along.y) / out
  v.y -= (offset * along.x) / out
  return v
}

// A flat ribbon through [angle, height] points. `across` is its half width,
// as an angle for a stripe up the cloth and as a height for a band round it.
export function ribbon(add, rows, sculpt, color, points, [dTheta, dz], offset = 0.0022) {
  const vertices = []
  const indices = []
  for (const [j, [theta, z]] of points.entries()) {
    for (const side of [-1, 1])
      vertices.push(...onCloth(rows, sculpt, theta + side * dTheta, z + side * dz, offset).toArray())
    const k = 2 * j
    // A stripe climbs and a band goes round, so their edges run opposite ways.
    if (j && dz) indices.push(k - 2, k, k - 1, k, k + 1, k - 1)
    else if (j) indices.push(k - 2, k - 1, k, k, k - 1, k + 1)
  }
  const strip = new BufferGeometry()
  strip.setAttribute('position', new Float32BufferAttribute(vertices, 3))
  strip.setIndex(indices)
  strip.computeVertexNormals()
  add(strip, color)
}

// Pinstripes run up a garment from one height to another.
export function pinstripes(add, rows, sculpt, color, count, from, to, keep = () => true) {
  const heights = rows.map(([z]) => z).filter((z) => z >= from && z <= to)
  for (let i = 0; i < count; i++) {
    const theta = (2 * Math.PI * (i + 0.5)) / count
    const points = heights.filter((z) => keep(theta, z)).map((z) => [theta, z])
    if (points.length < 2) continue
    const middle = rows[Math.floor(rows.length / 2)]
    ribbon(add, rows, sculpt, color, points, [0.0032 / (middle[1] + middle[2]), 0])
  }
}
