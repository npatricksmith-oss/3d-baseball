import * as T from 'three'

const V = T.Vector3
const bearing = ([x, y]) => (Math.abs(Math.atan2(x, y)) * 180) / Math.PI

// Ease the seating rim back around each bullpen, retaining the original
// center-field and corner setbacks. The playing boundary never moves.
export function penRecess(point) {
  const angle = bearing(point)
  return 6 * T.MathUtils.smoothstep(angle, 5, 8) * (1 - T.MathUtils.smoothstep(angle, 22, 25))
}

function panels(parent, name, quads, color, side = T.DoubleSide) {
  const positions = []
  for (const [a, b, c, d] of quads) for (const p of [a, b, c, a, c, d]) positions.push(...p)
  if (!positions.length) return
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.computeVertexNormals()
  const mesh = new T.Mesh(geometry, new T.MeshStandardMaterial({ color, side, roughness: 0.96 }))
  mesh.name = name
  mesh.receiveShadow = true
  parent.add(mesh)
}

// Batch the posts, pad caps, rails and bench slats into one draw call.
function hardware(parent) {
  const pieces = []
  function beam(a, b, width, height, color) {
    const delta = b.clone().sub(a)
    const shape = new T.Object3D()
    shape.position.lerpVectors(a, b, 0.5)
    shape.quaternion.setFromUnitVectors(new V(1, 0, 0), delta.clone().normalize())
    shape.scale.set(delta.length(), width, height)
    shape.updateMatrix()
    pieces.push({ matrix: shape.matrix, color })
  }
  function finish() {
    if (!pieces.length) return
    const mesh = new T.InstancedMesh(
      new T.BoxGeometry(),
      new T.MeshStandardMaterial({ roughness: 0.74 }),
      pieces.length,
    )
    mesh.name = 'stadium-trim'
    pieces.forEach(({ matrix, color }, i) => {
      mesh.setMatrixAt(i, matrix)
      mesh.setColorAt(i, new T.Color(color))
    })
    parent.add(mesh)
  }
  return { beam, finish }
}

function fieldSide(parent, park, rim, beam) {
  const deck = [],
    frame = []
  for (const [i, w] of park.foulWalls.entries()) {
    if (w.roof) continue
    const h = Math.min(3.2, w.height)
    const a = new V(...w.from, h),
      b = new V(...w.to, h)
    const j = park.fence.length + i
    // Join every wall section to its actual seating edge. A pole-only
    // cap left the rest looking like a thin free-standing line on grass.
    deck.push([a, b, new V(...rim[j], h), new V(...rim[j - 1], h)])
    const out = new V(a.y - b.y, b.x - a.x, 0).normalize()
    const from = a.clone().addScaledVector(out, 0.095)
    const to = b.clone().addScaledVector(out, 0.095)
    beam(from, to, 0.19, 0.074, '#526966')
    if (h === w.height) continue
    // The posts and cables share the net's inward face. Cameras in the
    // seats look through the back of the screen without a bar across home.
    const top = w.height
    const n = Math.ceil(a.distanceTo(b) / 7)
    const at = (s, z) => from.clone().lerp(to, s).setZ(z)
    for (let k = 0; k <= n; k++) {
      const half = 0.045 / from.distanceTo(to)
      const u = k / n - half,
        v = k / n + half
      frame.push([at(u, h), at(v, h), at(v, top), at(u, top)])
    }
    for (const z of [(h + top) / 2, top]) {
      const width = z === top ? 0.065 : 0.016
      frame.push([at(0, z - width), at(1, z - width), at(1, z), at(0, z)])
    }
  }
  panels(parent, 'backstop-frame', frame, '#334744', T.FrontSide)
  panels(parent, 'foul-deck', deck, '#687378')
}

function pen(parent, park, side, beam) {
  const run = []
  park.fence.forEach((point, i) => {
    const angle = bearing(point)
    if (Math.sign(point[0]) === side && angle >= 8 && angle <= 22)
      run.push(new V(...point, park.heights?.[i] ?? park.height))
  })
  if (run.length < 2 || run[0].distanceTo(run.at(-1)) < 23) return
  const name = side < 0 ? 'left-bullpen' : 'right-bullpen'
  const group = new T.Group()
  group.name = name
  parent.add(group)
  const floor = Math.min(...run.map((v) => v.z)) - 0.32
  const front = run.map((v) => v.clone().setZ(floor))
  const rear = front.map((v) => v.clone().addScaledVector(new V(v.x, v.y - park.rubber, 0).normalize(), 7))
  const turf = [],
    padding = [],
    apron = []
  const back = rear.map((v) => v.clone().addScaledVector(new V(v.x, v.y - park.rubber, 0).normalize(), 1))
  const raised = (v) => v.clone().setZ(floor + 1.1)
  const lining = p => p.clone().addScaledVector(new V(p.x, p.y, 0).normalize(), .055)
  for (let i = 1; i < front.length; i++) {
    apron.push([rear[i - 1], rear[i], back[i], back[i - 1]])
    turf.push([front[i - 1], front[i], rear[i], rear[i - 1]])
    // Offset the inner lining from the ruling fence face to avoid
    // coplanar flicker on the yellow band.
    padding.push([lining(run[i - 1]), lining(run[i]), lining(front[i]), lining(front[i - 1])])
    padding.push([rear[i - 1], rear[i], raised(rear[i]), raised(rear[i - 1])])
  }
  for (const i of [0, front.length - 1]) {
    padding.push([front[i], rear[i], raised(rear[i]), raised(front[i])])
    beam(raised(front[i]), raised(rear[i]), 0.13, 0.08, '#849398')
  }
  panels(group, 'pen-apron', apron, '#626964')
  panels(group, 'pen-turf', turf, '#56814c')
  panels(group, 'pen-padding', padding, park.wallColor ?? '#163d43')
  // Set the lanes along a chord. Both rubber-to-plate distances stay
  // 60 ft 6 in regardless of the local fence radius.
  const along = front.at(-1).clone().sub(front[0]).normalize()
  const out = new V(-along.y, along.x, 0)
  const mid = front[Math.floor(front.length / 2)]
  const local = (s, d, h) =>
    mid
      .clone()
      .addScaledVector(along, s)
      .addScaledVector(out, d)
      .setZ(floor + h)
  const clay = new T.MeshStandardMaterial({ color: '#aa7251', roughness: 1 })
  for (const depth of [1.55, 4.35]) {
    for (const end of [-1, 1]) {
      const z = end < 0 ? 0.24 : 0.025
      const s = end * 0.5 * 60.5 * 0.3048
      const dirt = new T.Mesh(
        new T.CylinderGeometry(end < 0 ? 0.52 : 1, 1.16, z, 28).rotateX(Math.PI / 2),
        clay,
      )
      dirt.position.copy(local(s, depth, z / 2))
      dirt.name = end < 0 ? 'practice-mound' : 'practice-plate'
      group.add(dirt)
      beam(
        local(s - 0.01, depth - 0.24, z + 0.014),
        local(s + 0.01, depth + 0.24, z + 0.014),
        end < 0 ? 0.15 : 0.42,
        0.03,
        '#f2e7d5',
      )
    }
  }
  for (const h of [0.43, 0.79])
    beam(local(-3, 6.22, h), local(3, 6.22, h), h < 0.5 ? 0.48 : 0.12, 0.12, '#ae7952')
  for (const s of [-2.6, 0, 2.6]) beam(local(s, 6.24, 0), local(s, 6.24, 0.86), 0.095, 0.095, '#535957')
}

export function stadiumDetails(world, park, rim) {
  const { beam, finish } = hardware(world)
  if (park.foulWalls?.length) fieldSide(world, park, rim, beam)
  const center = park.fence.filter((p) => bearing(p) <= 8.1)
  const eye = []
  for (let i = 1; i < center.length; i++) {
    const [x, y] = center[i - 1],
      [u, v] = center[i]
    eye.push([
      [x, y + 0.7, 0],
      [u, v + 0.7, 0],
      [u, v + 0.7, 11],
      [x, y + 0.7, 11],
    ])
  }
  panels(world, 'batters-eye', eye, '#102421')
  if (park.foulWalls?.length) for (const side of [-1, 1]) pen(world, park, side, beam)
  finish()
}
