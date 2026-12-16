import * as T from 'three'

export function mesh(parent, shape, color, x = 0, y = 0, z = 0) {
  const obj = new T.Mesh(shape, new T.MeshStandardMaterial({ color }))
  obj.position.set(x, y, z)
  parent.add(obj)
  return obj
}

function turf(p) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 1024
  const ctx = canvas.getContext('2d')
  // Texture spans 200 m, starting 30 m behind home.
  ctx.scale(canvas.width / 200, -canvas.height / 200)
  ctx.translate(100, -170)
  const dirt = '#bc7650'
  function circle(x, y, r, color = dirt) {
    ctx.fillStyle = color
    ctx.beginPath()
    ctx.arc(x, y, r, 0, Math.PI * 2)
    ctx.fill()
  }
  function stripe() {
    for (let i = -15; i < 25; i++) {
      ctx.fillStyle = i % 2 ? '#49854b' : '#528f51'
      ctx.fillRect(-100, i * 8, 200, 8)
    }
  }
  stripe()
  const d = p.base / Math.SQRT2
  ctx.fillStyle = dirt
  ctx.beginPath()
  ctx.moveTo(0, -2)
  ctx.lineTo(d + 2, d)
  ctx.arc(0, p.rubber, p.dirt, 0.56, Math.PI - 0.56)
  ctx.lineTo(-d - 2, d)
  ctx.fill()
  ctx.save()
  ctx.translate(0, d)
  ctx.rotate(Math.PI / 4)
  const half = p.base / 2 - 0.9
  ctx.beginPath()
  ctx.rect(-half, -half, half * 2, half * 2)
  ctx.clip()
  ctx.rotate(-Math.PI / 4)
  ctx.translate(0, -d)
  stripe()
  ctx.restore()
  for (const x of [-d, d]) circle(x, d, p.cut)
  circle(0, 2 * d, p.cut)
  circle(0, 0.216, p.homeRadius)
  circle(0, p.mound, p.moundRadius)
  ctx.beginPath()
  for (const [x, y] of p.fence) ctx.lineTo(x, y)
  ctx.lineWidth = 9
  ctx.strokeStyle = '#a46445'
  ctx.stroke()
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  return map
}

// At 1024 texels across 200 m, chalk is narrower than one texel. Draw all
// markings together as geometry so their width stays independent of the map.
export function markings(poles) {
  const shapes = []
  function polygon(points) {
    shapes.push(new T.Shape(points.map(([x, y]) => new T.Vector2(x, y))))
  }
  function line(x, y, endX, endY) {
    const dx = endX - x,
      dy = endY - y
    const scale = 0.055 / Math.hypot(dx, dy)
    const u = -dy * scale,
      v = dx * scale
    polygon([
      [x + u, y + v],
      [endX + u, endY + v],
      [endX - u, endY - v],
      [x - u, y - v],
    ])
  }
  for (const [x, y] of poles) {
    const side = Math.sign(x)
    line(side * 1.3, 1.3, x, y)
    const inner = side * 0.38,
      outer = side * 1.58
    for (const edge of [inner, outer]) line(edge, -0.68, edge, 1.15)
    for (const edge of [-0.68, 1.15])
      line(side * 0.325, edge, side * 1.635, edge)
  }
  polygon([
    [0, 0],
    [0.216, 0.216],
    [0.216, 0.432],
    [-0.216, 0.432],
    [-0.216, 0.216],
  ])
  return new T.ShapeGeometry(shapes)
}

export function park(parent, p) {
  mesh(parent, new T.PlaneGeometry(1000, 1000), '#49854b', 0, 0, -0.06)
  // A low tree line beyond the fence, drawn in one call.
  const trees = new T.InstancedMesh(
    new T.IcosahedronGeometry(1, 0),
    new T.MeshStandardMaterial(),
    160,
  )
  const tree = new T.Object3D()
  for (let i = 0; i < trees.count; i++) {
    const angle = (i * 2 * Math.PI) / trees.count
    const radius = 150 + 6 * Math.cos(i * 5)
    tree.position.set(radius * Math.sin(angle), radius * Math.cos(angle), 2)
    tree.scale.set(8, 8, 8 + 5 * Math.sin(i * 7))
    tree.updateMatrix()
    trees.setMatrixAt(i, tree.matrix)
    trees.setColorAt(i, new T.Color(i % 2 ? '#1c513e' : '#286347'))
  }
  parent.add(trees)
  const ground = mesh(
    parent,
    new T.PlaneGeometry(200, 200),
    'white',
    0,
    70,
    -0.01,
  )
  ground.material.map = turf(p)
  const poles = [p.fence[0], p.fence.at(-1)]
  const chalk = mesh(parent, markings(poles), '#fff9df')
  chalk.material.polygonOffset = true
  chalk.material.polygonOffsetUnits = -2
  const d = p.base / Math.SQRT2
  for (const [x, y] of [
    [-d, d],
    [d, d],
    [0, d * 2],
  ]) {
    mesh(
      parent,
      new T.BoxGeometry(0.46, 0.46, 0.09),
      'white',
      x,
      y,
      0.045,
    ).rotation.z = Math.PI / 4
  }
  mesh(parent, new T.BoxGeometry(0.61, 0.15, 0.03), 'white', 0, p.rubber, 0.015)
  for (const [x, y] of poles) {
    mesh(
      parent,
      new T.CylinderGeometry(0.13, 0.13, 15),
      '#ffc328',
      x,
      y,
      7.5,
    ).rotation.x = Math.PI / 2
  }
  for (let i = 1; i < p.fence.length; i++) {
    const [x, y] = p.fence[i - 1],
      [a, b] = p.fence[i]
    const length = Math.hypot(a - x, b - y)
    const panel = new T.Group()
    parent.add(panel)
    panel.position.set((a + x) / 2, (b + y) / 2, 0)
    panel.rotation.z = Math.atan2(b - y, a - x)
    mesh(
      panel,
      new T.BoxGeometry(length + 0.04, 0.4, p.height),
      '#163d43',
      0,
      0.2,
      p.height / 2,
    )
    mesh(
      panel,
      new T.BoxGeometry(length + 0.04, 0.44, 0.14),
      '#ffc328',
      0,
      0.2,
      p.height,
    )
  }
}
