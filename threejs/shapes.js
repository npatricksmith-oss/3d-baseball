// Batch the trim, seams and other rigid details on a bone into one mesh.
// Everything in the player model is generated here, in metres, with Z up.
import * as T from 'three'
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js'

const fabric = new T.MeshLambertMaterial({ vertexColors: true })
const gloss = new T.MeshPhongMaterial({ vertexColors: true, shininess: 26 })
const yAxis = new T.Vector3(0, 1, 0)

function rings(rows, sides) {
  const points = []
  const index = []
  for (const [z, depth, width, x = 0, y = 0] of rows) {
    const start = points.length / 3
    for (let i = 0; i < sides; i++) {
      const theta = (2 * Math.PI * i) / sides
      points.push(x + depth * Math.cos(theta), y + width * Math.sin(theta), z)
      if (!start) continue
      const j = start + i,
        k = start + ((i + 1) % sides)
      index.push(j - sides, k - sides, j, j, k - sides, k)
    }
  }
  const end = points.length / 3 - sides
  for (let i = 1; i < sides - 1; i++) index.push(0, i + 1, i, end, end + i, end + i + 1)
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(points, 3))
  g.setIndex(index)
  g.computeVertexNormals()
  return g
}

export function part(parent, draw, shiny = false) {
  const pieces = []
  function add(g, color) {
    g.deleteAttribute('uv')
    const c = new T.Color(color)
    const data = new Float32Array(g.attributes.position.count * 3)
    for (let i = 0; i < data.length; i += 3) c.toArray(data, i)
    g.setAttribute('color', new T.BufferAttribute(data, 3))
    pieces.push(g)
  }
  function loft(color, rows, sides = 16) {
    add(rings(rows, sides), color)
  }
  function oval(color, x, y, z, a, b, c, tilt = 0, roll = 0, yaw = 0) {
    add(
      new T.SphereGeometry(1, 10, 6)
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
  const mesh = new T.Mesh(mergeGeometries(pieces), shiny ? gloss : fabric)
  mesh.castShadow = mesh.receiveShadow = true
  parent.add(mesh)
  return mesh
}
