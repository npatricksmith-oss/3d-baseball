// Batch the trim, seams and other rigid details on a bone into one mesh.
// The equipment and team uniforms are authored in metres, with Z up.
import * as T from 'three'
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js'

const fabric = new T.MeshPhongMaterial({ vertexColors: true, specular: 0x17171a, shininess: 12 })
const gloss = new T.MeshPhongMaterial({ vertexColors: true, shininess: 49, specular: 0x555563 })
const yAxis = new T.Vector3(0, 1, 0)

function rings(rows, sides, sculpt) {
  const points = []
  const index = []
  for (const row of rows) {
    const [z, depth, width, x = 0, y = 0] = row
    const start = points.length / 3
    for (let i = 0; i < sides; i++) {
      const theta = (2 * Math.PI * i) / sides
      const vertex = new T.Vector3(x + depth * Math.cos(theta), y + width * Math.sin(theta), z)
      sculpt?.(vertex, theta, row)
      points.push(vertex.x, vertex.y, vertex.z)
      if (!start) continue
      const j = start + i,
        k = start + ((i + 1) % sides)
      index.push(j - sides, k - sides, j, j, k - sides, k)
    }
  }
  // The end discs have flat normals. Sharing their vertices with the
  // curved surface makes the rim look dented, especially on a sleeve.
  const bottom = points.length / 3
  const end = bottom + sides
  points.push(...points.slice(0, sides * 3), ...points.slice(-sides * 3))
  for (let i = 1; i < sides - 1; i++)
    index.push(bottom, bottom + i + 1, bottom + i, end, end + i, end + i + 1)
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(points, 3))
  g.setIndex(index)
  g.computeVertexNormals()
  return g
}

export function geometry(draw) {
  const pieces = []
  function add(g, color) {
    g.deleteAttribute('uv')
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
    add(rings(rows, sides, sculpt), color)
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
  function seam(color, radius, points, closed = false) {
    const curve = new T.CatmullRomCurve3(
      points.map((v) => new T.Vector3(...v)),
      closed,
    )
    add(new T.TubeGeometry(curve, points.length * 2, radius, 4, closed), color)
  }
  draw({ add, loft, oval, bar, seam })
  return mergeGeometries(pieces)
}

export function part(parent, draw, shiny = false) {
  const mesh = new T.Mesh(geometry(draw), shiny ? gloss : fabric)
  mesh.castShadow = mesh.receiveShadow = true
  parent.add(mesh)
  return mesh
}

// Fit one continuous piece of cloth to up to four independent frames.
// The frames start at identity and are set directly from each solved pose.
// All trim gets the same weights as the underlying fabric.
export function garment(parent, draw, count, weights) {
  const cloth = geometry(draw)
  const { position } = cloth.attributes
  const indices = new Uint16Array(position.count * 4)
  const influence = new Float32Array(position.count * 4)
  const v = new T.Vector3()
  for (let i = 0; i < position.count; i++) {
    for (let j = 0; j < count; j++) indices[4 * i + j] = j
    influence.set(weights(v.fromBufferAttribute(position, i)), 4 * i)
  }
  cloth.setAttribute('skinIndex', new T.BufferAttribute(indices, 4))
  cloth.setAttribute('skinWeight', new T.BufferAttribute(influence, 4))
  const mesh = new T.SkinnedMesh(cloth, fabric)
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
