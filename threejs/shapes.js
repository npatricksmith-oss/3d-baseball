// Batch the trim, seams and other rigid details on a bone into one mesh.
// The equipment and team uniforms are authored in metres, with Z up.
import * as T from 'three'
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js'
import { equipment, shell, textile } from './surfaces.js'

const yAxis = new T.Vector3(0, 1, 0)

function rings(rows, sides, sculpt, woven) {
  const stride = sides + Number(woven)
  const tiles = Math.max(1, Math.round(Math.PI * Math.max(...rows.map(r => r[1] + r[2])) / 0.24))
  const points = []
  const index = []
  for (const row of rows) {
    const [z, depth, width, x = 0, y = 0] = row
    const start = points.length / 3
    for (let i = 0; i < stride; i++) {
      const theta = (2 * Math.PI * i) / sides
      const vertex = new T.Vector3(x + depth * Math.cos(theta), y + width * Math.sin(theta), z)
      sculpt?.(vertex, theta, row)
      points.push(vertex.x, vertex.y, vertex.z)
      if (!start || i === sides) continue
      const j = start + i,
        k = start + ((i + 1) % stride)
      index.push(j - stride, k - stride, j, j, k - stride, k)
    }
  }
  // The end discs have flat normals. Sharing their vertices with the
  // curved surface makes the rim look dented, especially on a sleeve.
  const bottom = points.length / 3
  const end = bottom + sides
  points.push(...points.slice(0, sides * 3), ...points.slice(-stride * 3).slice(0, sides * 3))
  for (let i = 1; i < sides - 1; i++)
    index.push(bottom, bottom + i + 1, bottom + i, end, end + i, end + i + 1)
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(points, 3))
  g.setIndex(index)
  g.computeVertexNormals()
  if (woven) {
    // Unwrap the tube with a duplicate column on the seam. Rejoin
    // its normals to keep the lighting continuous across the UV cut.
    const { position, normal } = g.attributes
    const uv = new Float32Array(position.count * 2)
    for (let i = 0; i < position.count; i++) {
      if (i < bottom) {
        uv[2 * i] = tiles * (i % stride) / sides
        uv[2 * i + 1] = position.getZ(i) / 0.24
        if (!(i % stride)) {
          const n = new T.Vector3().fromBufferAttribute(normal, i)
          n.add(new T.Vector3().fromBufferAttribute(normal, i + sides)).normalize()
          normal.setXYZ(i, n.x, n.y, n.z)
          normal.setXYZ(i + sides, n.x, n.y, n.z)
        }
      } else {
        uv[2 * i] = position.getX(i) / 0.24
        uv[2 * i + 1] = position.getY(i) / 0.24
      }
    }
    g.setAttribute('uv', new T.BufferAttribute(uv, 2))
  }
  return g
}

export function geometry(draw, woven = false) {
  const pieces = []
  function add(g, color) {
    if (!woven) g.deleteAttribute('uv')
    else if (!g.attributes.uv) {
      // Project in the undeformed pattern. Trim and cloth then move
      // together, and the weave cannot swim as the skeleton moves.
      const pos = g.attributes.position
      const uv = new Float32Array(pos.count * 2)
      for (let i = 0; i < pos.count; i++) {
        uv[2 * i] = (pos.getY(i) + 0.55 * pos.getX(i)) / 0.24
        uv[2 * i + 1] = pos.getZ(i) / 0.24
      }
      g.setAttribute('uv', new T.BufferAttribute(uv, 2))
    }
    const c = typeof color === 'function' ? null : new T.Color(color)
    const data = new Float32Array(g.attributes.position.count * 3)
    for (let i = 0; i < data.length; i += 3) {
      const tint = c ?? color(new T.Vector3().fromBufferAttribute(g.attributes.position, i / 3))
      tint.toArray(data, i)
    }
    g.setAttribute('color', new T.BufferAttribute(data, 3))
    pieces.push(g)
  }
  function loft(color, rows, sides = 20, sculpt) {
    add(rings(rows, sides, sculpt, woven), color)
  }
  function oval(color, x, y, z, a, b, c, tilt = 0, roll = 0, yaw = 0) {
    // A pupil, fastener or fingertip needs fewer faces than the crown
    // of a helmet. Base resolution on the mean radius of the detail.
    const size = Math.cbrt(a * b * c)
    const sides = size < 0.014 ? 8 : size < 0.035 ? 10 : size < 0.052 ? 12 : 16
    add(
      new T.SphereGeometry(1, sides, Math.round(sides * 0.625))
        .scale(a, b, c)
        .rotateY(tilt)
        .rotateX(roll)
        .rotateZ(yaw)
        .translate(x, y, z),
      color,
    )
  }
  function bar(color, from, to, radius, top = radius) {
    const a = new T.Vector3(...from),
      b = new T.Vector3(...to)
    const q = new T.Quaternion().setFromUnitVectors(yAxis, b.clone().sub(a).normalize())
    const mid = a.clone().lerp(b, 0.5)
    add(
      new T.CylinderGeometry(top, radius, a.distanceTo(b), 6)
        .applyQuaternion(q)
        .translate(mid.x, mid.y, mid.z),
      color,
    )
  }
  function seam(color, radius, points, closed = false, sides = 4) {
    const curve = new T.CatmullRomCurve3(
      points.map((v) => new T.Vector3(...v)),
      closed,
    )
    add(new T.TubeGeometry(curve, points.length * 2, radius, sides, closed), color)
  }
  // A stuffed leather pad across the YZ plane, `thick` metres to each side.
  // `cup` gives how far each point of it curves toward -X.
  function pad(color, [y, z], [thick, across, up], cup, tilt = 0) {
    const g = new T.SphereGeometry(1, 24, 14).rotateY(Math.PI / 2).scale(thick, across, up).rotateX(tilt).translate(0, y, z)
    const p = g.attributes.position
    for (let i = 0; i < p.count; i++) p.setX(i, p.getX(i) - cup(p.getY(i), p.getZ(i)))
    g.computeVertexNormals()
    add(g, color)
  }
  draw({ add, loft, oval, bar, seam, pad })
  return mergeGeometries(pieces)
}

export function part(parent, draw, shiny = false, woven = false) {
  const mesh = new T.Mesh(geometry(draw, woven), woven ? textile : shiny ? shell : equipment)
  mesh.castShadow = mesh.receiveShadow = true
  parent.add(mesh)
  return mesh
}

// Fit one continuous piece of cloth to up to four independent frames.
// The frames start at identity and are set directly from each solved pose.
// All trim gets the same weights as the underlying fabric.
// Skin a piece of clothing to `count` bones. At most four of them move a point.
export function garment(parent, draw, count, weights) {
  const cloth = geometry(draw, true)
  const { position } = cloth.attributes
  const indices = new Uint16Array(position.count * 4)
  const influence = new Float32Array(position.count * 4)
  const v = new T.Vector3()
  for (let i = 0; i < position.count; i++) {
    const all = weights(v.fromBufferAttribute(position, i)).map((w, j) => [w, j])
    if (count > 4) all.sort((a, b) => b[0] - a[0] || a[1] - b[1])
    // They add up to one. A player stands many metres from the middle of the field, so a
    // point with a thousandth too much would come off his body by centimetres.
    const four = all.slice(0, 4)
    const sum = four.reduce((total, [w]) => total + w, 0)
    for (const [k, [w, j]] of four.entries()) {
      indices[4 * i + k] = j
      influence[4 * i + k] = w / sum
    }
  }
  cloth.setAttribute('skinIndex', new T.BufferAttribute(indices, 4))
  cloth.setAttribute('skinWeight', new T.BufferAttribute(influence, 4))
  const mesh = new T.SkinnedMesh(cloth, textile)
  const bones = Array.from({ length: count }, () => new T.Bone())
  mesh.add(...bones)
  mesh.bind(new T.Skeleton(bones), new T.Matrix4())
  mesh.castShadow = mesh.receiveShadow = true
  // The full rig is culled by its current pelvis in scene.js. A fixed
  // bounding sphere here could hide the cloth after a run or reverse seek.
  mesh.frustumCulled = false
  parent.add(mesh)
  return bones
}
