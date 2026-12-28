import * as T from 'three'
import { frontage } from './frontage.js'
import { safetyScreen } from './safety-screen.js'
import { useSectionBounds } from './seating-bounds.js'
import { geometry } from './shapes.js'

const V = T.Vector3
const ROWS = 4
const normal = (a, b) => new V(a.y - b.y, b.x - a.x, 0).normalize()

// Keep the public standOutline (also used by replay cameras) fixed. Fit
// four rows between the field apron and the old upper tier. At the ends
// of the dugouts the new front line turns out to leave a triangular well.
export function boxLayout(park, outline) {
  const front = outline.slice(),
    upper = outline.slice()
  const sections = new Map()
  const { tread } = frontage(park)
  const walls = park.foulWalls ?? []
  const first = park.fence.length - 1
  for (const [i, w] of walls.entries()) {
    if (w.height > 3.2) continue
    const j = first + i
    if (w.height && walls[i + 1]?.height <= 3.2 && !walls[i + 1].roof) {
      const b = new V(...w.to)
      const n = normal(new V(...w.from), b).add(normal(b, new V(...walls[i + 1].to)))
      front[j + 1] = b.addScaledVector(n.normalize(), 0.36).toArray().slice(0, 2)
    }
    const a = new V(...front[j]),
      b = new V(...front[j + 1])
    sections.set(j, { a, b, n: normal(a, b), z: w.roof || w.height, w })
  }
  // Intersect neighbouring offsets. A radial offset from the rubber
  // would squeeze the row pitch almost to zero near the foul poles.
  for (const [i, { a, b, n }] of sections) {
    const offset = (p, other = n) =>
      p.clone().addScaledVector(n.clone().add(other), (ROWS * tread) / (1 + n.dot(other)))
    upper[i] = offset(a, sections.get(i - 1)?.n)
      .toArray()
      .slice(0, 2)
    upper[i + 1] = offset(b, sections.get(i + 1)?.n)
      .toArray()
      .slice(0, 2)
    if (i + 1 === upper.length - 1) upper[0] = upper[i + 1]
  }
  return { apron: outline, upper, sections }
}

// Folded chair shell. The bevel across the shoulder catches the sun.
// Local +Y points up the rake. Split long lines into short runs for frustum culling.
function chairs(parent, sections, color) {
  const points = []
  const profile = [
    [-0.23, 0.39, 0.23],
    [-0.2, 0.45, 0.23],
    [0.16, 0.43, 0.22],
    [0.21, 0.85, 0.24],
    [0.24, 0.9, 0.2],
    [0.29, 0.89, 0.2],
    [0.24, 0.38, 0.22],
  ]
  for (let i = 1; i < profile.length; i++) {
    const [y, z, w] = profile[i - 1],
      [v, h, b] = profile[i]
    points.push(-w, y, z, w, y, z, b, v, h, -w, y, z, b, v, h, -b, v, h)
  }
  for (const x of [-0.245, 0.245]) {
    points.push(
      x - 0.023,
      -0.19,
      0.61,
      x + 0.023,
      -0.19,
      0.61,
      x + 0.023,
      0.18,
      0.61,
      x - 0.023,
      -0.19,
      0.61,
      x + 0.023,
      0.18,
      0.61,
      x - 0.023,
      0.18,
      0.61,
    )
    points.push(x, -0.14, 0.4, x, -0.1, 0.4, x, -0.1, 0.61, x, -0.14, 0.4, x, -0.1, 0.61, x, -0.14, 0.61)
    points.push(x, -0.14, 0, x, 0.13, 0, x, 0.19, 0.41, x, -0.14, 0, x, 0.19, 0.41, x, -0.16, 0.41)
  }
  const shape = new T.BufferGeometry()
  shape.setAttribute('position', new T.Float32BufferAttribute(points, 3))
  shape.computeVertexNormals()
  const colors = []
  const vertex = new V()
  for (let i = 0; i < shape.attributes.position.count; i++) {
    vertex.fromBufferAttribute(shape.attributes.position, i)
    const shade = vertex.z > 0.87 ? 1.6 : vertex.z < 0.42 ? 0.36 : 1
    colors.push(shade, shade, shade)
  }
  shape.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
  const material = new T.MeshStandardMaterial({ color, vertexColors: true, roughness: 0.57, side: T.DoubleSide })
  const matrix = new T.Matrix4()
  for (const slots of sections.values()) {
    const mesh = new T.InstancedMesh(shape, material, slots.length)
    mesh.name = 'field-box-seats'
    for (const [i, { position, yaw }] of slots.entries())
      mesh.setMatrixAt(i, matrix.makeRotationZ(yaw).setPosition(position))
    mesh.computeBoundingBox()
    useSectionBounds(mesh, [mesh.boundingBox])
    mesh.receiveShadow = true
    parent.add(mesh)
  }
}

// End bay for a camera operator. The low wall remains continuous in
// front of the lens. The lower working deck is the existing foul deck.
function photoWell(parent, w, style) {
  const a = new V(...w.from),
    b = new V(...w.to)
  const near = a.lengthSq() < b.lengthSq() ? a : b
  const n = normal(a, b)
  const sign = near === a ? 1 : -1
  const span = style.well === 'slot' ? 2.05 : 2.7
  const shape = geometry(({ add, bar }) => {
    const box = (color, x, y, z, width, depth, height) =>
      add(new T.BoxGeometry(width, depth, height).translate(x, y, z), color)
    const { pad, trim } = style
    const steel = '#273136'
    const h = style.well === 'slot' ? 0.28 : 0.42
    box(steel, span / 2, 0.19, 0.06, span, 0.18, 0.11)
    box('#4a4b47', span / 2, 0.91, 0.008, span, 1.22, 0.016)
    box(steel, span / 2, 1.54, h / 2, span, 0.1, h)
    box(pad, span / 2, 1.54, h, span, 0.15, 0.07)
    box(pad, span / 2, 0.19, h, span, 0.33, 0.1)
    for (const x of [0.07, span - 0.07]) {
      box(pad, x, 0.19, h / 2, 0.14, 0.21, h)
      box(pad, x, 0.91, h, 0.14, 1.42, 0.1)
      box(steel, x, 1.55, h / 2, 0.11, 0.11, h)
    }
    if (style.well === 'brick') {
      box('#ad9280', span, 0.94, 0.22, 0.15, 1.46, 0.44)
      for (let i = 0; i < 5; i++) {
        for (let k = 0; k < 5; k++)
          box(
            i % 2 ? '#8c5040' : '#965949',
            span,
            0.32 + 0.28 * k + 0.09 * (i % 2),
            0.045 + 0.086 * i,
            0.16,
            0.27,
            0.077,
          )
      }
      box('#d6bd97', span, 0.94, 0.46, 0.21, 1.5, 0.05)
    }
    // Fixed remote head, lens hood, tilt yoke and pedestal.
    const x = span * 0.41
    box(steel, x, 0.83, 0.035, 0.46, 0.42, 0.07)
    bar(steel, [x, 0.83, 0], [x, 0.83, h + 0.21], 0.08)
    box(trim, x, 0.84, h + 0.15, 0.28, 0.28, 0.1)
    box('#30383b', x, 0.83, h + 0.33, 0.36, 0.52, 0.29)
    bar('#111d25', [x, 0.6, h + 0.33], [x, 0.28, h + 0.33], 0.105, 0.16)
    box(steel, x, 0.78, h + 0.52, 0.17, 0.24, 0.055)
    box('#171f2a', x, 1.115, h + 0.37, 0.32, 0.07, 0.18)
    bar('#476379', [x, 0.28, h + 0.33], [x, 0.265, h + 0.33], 0.111)
    box('#1b2229', x, 0.41, h + 0.49, 0.36, 0.34, 0.04)
  })
  const mesh = new T.Mesh(shape, new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.78 }))
  mesh.name = 'photo-well'
  mesh.rotation.z = Math.atan2(-n.x, n.y)
  mesh.scale.x = sign
  mesh.position.copy(near).setZ(w.height)
  mesh.receiveShadow = true
  parent.add(mesh)
}

export function fieldBoxes(parent, park, layout, deckZ, beam) {
  const { sections, upper } = layout
  const style = frontage(park)
  const seats = [],
    runs = new Map(),
    bounds = [],
    panels = [],
    screens = []
  for (const [i, { a, b, n, z, w }] of sections) {
    const rearA = new V(...upper[i]),
      rearB = new V(...upper[i + 1])
    const yaw = Math.atan2(-n.x, n.y)
    const foot = z + 0.012
    const rise = (deckZ - foot) / ROWS
    const point = (row, u, level = row) =>
      a
        .clone()
        .lerp(b, u)
        .lerp(rearA.clone().lerp(rearB, u), row / ROWS)
        .setZ(foot + rise * level)
    const width = a.distanceTo(b)
    const blocks = Math.max(1, Math.round(width / 10))
    const top = 3.1
    // Every tread, riser and net panel lies inside these four corners.
    // Leave a millimetre for conversion to the float vertex buffers.
    const box = new T.Box3().setFromPoints([a, b, rearA, rearB])
    box.min.z = Math.min(z, deckZ)
    box.max.z = Math.max(z + top, deckZ)
    bounds.push(box.expandByScalar(0.001))
    const line = (u) => a.clone().lerp(b, u).setZ(z)
    screens.push([line(0), line(1), top])
    beam(line(0).setZ(z + top), line(1).setZ(z + top), 0.012, 0.012, '#394449')
    beam(line(0).setZ(z + 0.08), line(1).setZ(z + 0.08), 0.14, 0.15, style.pad)
    for (let k = 0; k <= blocks; k++) {
      const u = k / blocks
      if (k === 0 && sections.has(i - 1)) continue
      const post = line(u)
      beam(post, post.clone().setZ(z + top), 0.041, 0.041, '#465154')
      const start = point(0.3, u, 0),
        end = point(ROWS, u)
      beam(start.clone().setZ(start.z + 0.74), end.clone().setZ(end.z + 0.74), 0.045, 0.045, '#9daaaa')
      for (const p of [start, end]) beam(p, p.clone().setZ(p.z + 0.74), 0.039, 0.039, '#879397')
    }
    for (let r = 0; r < ROWS; r++) {
      const depth = r + 0.5
      const length = point(depth, 0).distanceTo(point(depth, 1))
      const half = 0.58 / length
      panels.push(
        [point(r, 0), point(r, 1), point(r + 1, 1, r), point(r + 1, 0, r)],
        [point(r + 1, 0, r), point(r + 1, 1, r), point(r + 1, 1), point(r + 1, 0)],
      )
      for (let k = 0; k <= blocks; k++) {
        const l = Math.max(0, k / blocks - half),
          h = Math.min(1, k / blocks + half)
        panels.push(
          [point(depth, l, r), point(depth, h, r), point(depth, h), point(depth, l)],
          [point(depth, l), point(depth, h), point(r + 1, h, depth), point(r + 1, l, depth)],
        )
        if (k === blocks) break
        const count = Math.floor((length / blocks - 1.16) / 0.58)
        for (let j = 0; j < count; j++) {
          const u = h + ((j + 0.5) / count) * (1 / blocks - 2 * half)
          const section = i + ':' + Math.floor(u * Math.ceil(width / 26))
          const seat = { position: point(depth, u, r), yaw, section }
          if (!runs.has(section)) runs.set(section, [])
          runs.get(section).push(seat)
          seats.push(seat)
        }
      }
    }
    // Close the ends at the pole and backstop, where the upper
    // parapet returns. The stair run meets the adjoining level here.
    for (const u of [0, 1]) {
      if (sections.has(i + (u ? 1 : -1))) continue
      for (let r = 0; r < ROWS; r++)
        panels.push([point(r, u, r), point(r + 1, u, r), point(r + 1, u, ROWS), point(r, u, ROWS)])
    }
    // The short panel on the outfield end runs away from home on
    // third base, toward home on first. Leave the plate end for access.
    const away = Math.hypot(...w.to) > Math.hypot(...w.from)
    if (!w.roof && sections.get(away ? i - 1 : i + 1)?.w.roof) photoWell(parent, w, style)
  }
  if (panels.length) {
    const shape = new T.BufferGeometry()
    const coords = []
    for (const [a, b, c, d] of panels) coords.push(...a, ...b, ...c, ...a, ...c, ...d)
    shape.setAttribute('position', new T.Float32BufferAttribute(coords, 3))
    shape.computeVertexNormals()
    const deck = new T.Mesh(
      shape,
      new T.MeshStandardMaterial({ color: '#8b8b81', roughness: 0.91, side: T.DoubleSide }),
    )
    deck.name = 'box-treads'
    deck.receiveShadow = true
    useSectionBounds(deck, bounds)
    parent.add(deck)
    const screen = safetyScreen(parent, 'side-screen', screens)
    useSectionBounds(screen, bounds)
    chairs(parent, runs, style.seat)
  }
  return seats
}
