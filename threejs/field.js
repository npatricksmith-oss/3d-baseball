import * as T from 'three'
import { stands } from './stands.js'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'
import { clay, dirtMap } from './dirt.js'

export function mesh(parent, shape, color, x = 0, y = 0, z = 0) {
  const obj = new T.Mesh(shape, new T.MeshLambertMaterial({ color }))
  obj.position.set(x, y, z)
  parent.add(obj)
  return obj
}

function turf(p) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 2048
  const ctx = canvas.getContext('2d')
  // Texture spans 200 m, starting 30 m behind home.
  ctx.scale(canvas.width / 200, -canvas.height / 200)
  ctx.translate(100, -170)
  const dirt = clay
  function circle(x, y, r, color = dirt) {
    ctx.fillStyle = color
    ctx.beginPath()
    ctx.arc(x, y, r, 0, Math.PI * 2)
    ctx.fill()
  }
  function stripe() {
    for (let i = -15; i < 25; i++) {
      ctx.fillStyle = i % 2 ? '#407942' : '#518a49'
      ctx.fillRect(-100, i * 8, 200, 8)
    }
  }
  stripe()
  // Mowing passes leave a second, lighter set of registration lines.
  ctx.save()
  ctx.translate(0, 23)
  ctx.rotate(0.56)
  ctx.globalAlpha = 0.36
  stripe()
  ctx.restore()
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

// The chalk should stay crisp right down to a shoe. Draw all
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
    for (const edge of [-0.68, 1.15]) line(side * 0.325, edge, side * 1.635, edge)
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
    new T.MeshLambertMaterial(),
    160,
  )
  const tree = new T.Object3D()
  for (let i = 0; i < trees.count; i++) {
    const angle = (i * 2 * Math.PI) / trees.count
    const radius = 150 + 6 * Math.cos(i * 5)
    tree.position.set(radius * Math.sin(angle), radius * Math.cos(angle), 2)
    tree.scale.set(6, 6, 7 + 3 * Math.sin(i * 7))
    tree.updateMatrix()
    trees.setMatrixAt(i, tree.matrix)
    trees.setColorAt(i, new T.Color(i % 2 ? '#1c513e' : '#286347'))
  }
  parent.add(trees)
  const d = p.base / Math.SQRT2
  const bases = [
    [-d, d],
    [d, d],
    [0, d * 2],
  ]
  playingSurface(parent, p, bases)
  backstop(parent, p)
  stands(parent, p)
  const poles = [p.fence[0], p.fence.at(-1)]
  const chalk = mesh(parent, markings(poles), '#eee8d9')
  chalk.receiveShadow = true
  chalk.material.polygonOffset = true
  chalk.material.polygonOffsetUnits = -2
  const bag = baseGeometry()
  for (const [x, y] of bases) {
    const base = mesh(parent, bag, 'white', x, y, 0.045)
    base.rotation.z = Math.PI / 4
    base.material.vertexColors = true
    base.castShadow = base.receiveShadow = true
  }
  const rubber = mesh(
    parent,
    new RoundedBoxGeometry(0.61, 0.15, 0.03, 1, 0.008),
    '#ded6c7',
    0,
    p.rubber,
    0.015,
  )
  rubber.castShadow = rubber.receiveShadow = true
  for (const [x, y] of poles) {
    mesh(parent, new T.CylinderGeometry(0.13, 0.13, 15), '#ffc328', x, y, 7.5).rotation.x =
      Math.PI / 2
  }
  parent.add(new T.Mesh(fenceGeometry(p), new T.MeshLambertMaterial({ vertexColors: true })))
}

// Join adjacent wall sections at the recorded tops. The yellow band ends
// at the ruling height so a ball clearing the fence is visible above it.
export function fenceGeometry({ fence, height, heights, wallColor }) {
  if (heights !== undefined && (!Array.isArray(heights) || heights.length !== fence.length))
    throw new Error('The replay has an incomplete fence profile.')
  const wall = new T.Color(Number.isInteger(wallColor) ? wallColor : '#163d43')
  const rail = new T.Color('#ffc328')
  const positions = [],
    colors = [],
    indices = []
  function face(a, b, c, d, color) {
    const i = positions.length / 3
    positions.push(...a, ...b, ...c, ...d)
    for (let j = 0; j < 4; j++) colors.push(color.r, color.g, color.b)
    indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }
  let last
  for (const [i, [x, y]] of fence.entries()) {
    // Recordings made before club parks supplied just one height.
    const z = heights === undefined ? height : heights[i]
    const r = Math.hypot(x, y)
    if (!Number.isFinite(z) || z <= 0.14 || z > 15 || !Number.isFinite(r) || !r)
      throw new Error('The replay has an invalid fence profile.')
    const outer = 1 + 0.4 / r
    const next = {
      bottom: [x, y, 0],
      stripe: [x, y, z - 0.14],
      top: [x, y, z],
      back: [x * outer, y * outer, z],
      foot: [x * outer, y * outer, 0],
    }
    if (last) {
      face(last.bottom, next.bottom, next.stripe, last.stripe, wall)
      face(last.stripe, next.stripe, next.top, last.top, rail)
      face(last.top, next.top, next.back, last.back, rail)
      face(next.foot, last.foot, last.back, next.back, wall)
    }
    last = next
  }
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
  geometry.setIndex(indices)
  geometry.computeVertexNormals()
  return geometry
}

// Match the edges of each close view to a hole in the broad map. This
// avoids two layers of lit ground and keeps both surfaces at one depth.
function playingSurface(parent, p, bases) {
  const shape = new T.Shape([
    new T.Vector2(-100, -30),
    new T.Vector2(-100, 170),
    new T.Vector2(100, 170),
    new T.Vector2(100, -30),
  ])
  const grain = surfaceDetail()
  function patch(x, y, radius, map) {
    const circle = new T.CircleGeometry(radius, 64).translate(x, y, 0)
    const vertices = circle.getAttribute('position')
    const rim = []
    // Skip the centre and the repeated first point.
    for (let i = 1; i < vertices.count - 1; i++)
      rim.push(new T.Vector2(vertices.getX(i), vertices.getY(i)))
    shape.holes.push(new T.Path(rim))
    const disk = mesh(parent, circle, 'white', 0, 0, -0.01)
    disk.receiveShadow = true
    disk.material.map = map
    const detail = grain.clone()
    const repeats = grain.repeat.x / 200
    detail.offset.set((100 + x - radius) * repeats, (30 + y - radius) * repeats)
    detail.repeat.setScalar(2 * radius * repeats)
    disk.material.aoMap = detail
  }
  patch(0, 0.216, p.homeRadius, dirtMap('home', p.homeRadius))
  patch(0, p.mound, p.moundRadius, dirtMap('mound', p.moundRadius, p.rubber - p.mound))
  const scuffs = dirtMap('base', p.cut)
  for (const [x, y] of bases) patch(x, y, p.cut, scuffs)
  const ground = mesh(parent, new T.ShapeGeometry(shape), 'white', 0, 0, -0.01)
  // ShapeGeometry emits world coordinates. The 200 m turf map starts
  // 100 m left and 30 m behind the plate.
  const uv = ground.geometry.getAttribute('uv')
  for (let i = 0; i < uv.count; i++) uv.setXY(i, (uv.getX(i) + 100) / 200, (uv.getY(i) + 30) / 200)
  ground.receiveShadow = true
  ground.material.map = turf(p)
  ground.material.aoMap = grain
}

// Keep the top at the 9 cm height used by fitToBase. The lower lip
// picks up the colour of the dirt, the top receives the runner's shadow.
export function baseGeometry() {
  const bag = new RoundedBoxGeometry(0.46, 0.46, 0.09, 2, 0.026)
  const vertices = bag.getAttribute('position')
  const colors = []
  const top = new T.Color('#e4dece')
  const edge = new T.Color('#ac8f72')
  for (let i = 0; i < vertices.count; i++) {
    const u = T.MathUtils.smoothstep(vertices.getZ(i), -0.045, 0.025)
    colors.push(...edge.clone().lerp(top, u).toArray())
  }
  bag.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
  return bag
}

// Small-scale surface detail gives a planted shoe something to register
// against, including when the camera is tracking the runner.
function surfaceDetail() {
  const n = 256
  const pixels = new Uint8Array(4 * n * n)
  let seed = 13
  function noise() {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
    return seed / 0x100000000
  }
  for (let i = 0; i < n * n; i++) {
    const x = i % n,
      y = Math.floor(i / n)
    const rake = Math.cos((2 * Math.PI * (y * 17 + x * 3)) / n)
    const value = Math.min(255, 91 + 135 * noise() + 64 * noise() + 12 * rake)
    pixels.set([value, value, value, 255], i * 4)
  }
  const texture = new T.DataTexture(pixels, n, n)
  texture.magFilter = T.LinearFilter
  texture.minFilter = T.LinearMipmapLinearFilter
  texture.wrapS = texture.wrapT = T.RepeatWrapping
  texture.repeat.set(60, 60)
  texture.generateMipmaps = true
  texture.needsUpdate = true
  return texture
}

// The front face runs clockwise from the right pole around home to left.
// Leave the dugouts open, and extend the roof away from the playing field.
export function foulGeometry(panels) {
  const geometry = new T.BufferGeometry()
  const positions = [],
    uv = [],
    indices = []
  function face(a, b, c, d, material, repeat = 1) {
    const i = positions.length / 3
    positions.push(...a, ...b, ...c, ...d)
    uv.push(0, 0, repeat, 0, repeat, 1, 0, 1)
    geometry.addGroup(indices.length, 6, material)
    indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }
  for (const { from, to, height, roof } of panels) {
    const [x, y] = from,
      [u, v] = to
    const length = Math.hypot(u - x, v - y)
    if (![x, y, u, v, height].every(Number.isFinite) || !length || height < 0 || height > 15)
      throw new Error('Invalid foul wall.')
    if (height === 0) {
      if (!Number.isFinite(roof) || roof <= 0 || roof > 15) throw new Error('Invalid dugout roof.')
      const dx = (3 * (y - v)) / length,
        dy = (3 * (u - x)) / length
      face([x, y, roof], [u, v, roof], [u + dx, v + dy, roof], [x + dx, y + dy, roof], 0)
    } else {
      const pad = Math.min(height, 3.2)
      face([x, y, 0], [u, v, 0], [u, v, pad], [x, y, pad], height > pad ? 1 : 0)
      if (height > pad)
        face([x, y, pad], [u, v, pad], [u, v, height], [x, y, height], 2, length / (height - pad))
    }
  }
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  geometry.setIndex(indices)
  geometry.computeVertexNormals()
  return geometry
}

function screenMap() {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 512
  const ctx = canvas.getContext('2d')
  ctx.fillStyle = '#142932'
  for (let i = 0; i < 512; i += 16) {
    ctx.fillRect(i, 0, 1, 512)
    ctx.fillRect(0, i, 512, 1)
  }
  const map = new T.CanvasTexture(canvas)
  map.wrapS = T.RepeatWrapping
  map.colorSpace = T.SRGBColorSpace
  return map
}

// A dark, padded backdrop behind the plate keeps white leather and the
// hitter's silhouette readable through the centre-field lens.
function backstop(parent, park) {
  const canvas = document.createElement('canvas')
  canvas.width = 2048
  canvas.height = 320
  const ctx = canvas.getContext('2d')
  const brick = ['#79584e', '#885c4c', '#936a57', '#805648', '#855948']
  ctx.fillStyle = '#a58676'
  ctx.fillRect(0, 0, 2048, 320)
  for (let j = 0; j < 16; j++) {
    for (let i = -1; i < 74; i++) {
      ctx.fillStyle = brick[Math.abs(i * 31 + j * 23 + i * j * 7) % brick.length]
      ctx.fillRect(i * 28 + (j % 2) * 14, j * 12, 26.5, 10.5)
    }
  }
  ctx.fillStyle = '#162e34'
  ctx.fillRect(0, 153, 2048, 167)
  for (let i = 0; i < 20; i++) {
    const x = i * 102.4
    const g = ctx.createLinearGradient(x, 0, x + 102, 0)
    g.addColorStop(0, '#132e36')
    g.addColorStop(0.09, '#20424b')
    g.addColorStop(0.9, '#1d3c45')
    g.addColorStop(1, '#112c34')
    ctx.fillStyle = g
    ctx.fillRect(x, 160, 102, 160)
    ctx.fillStyle = '#406067'
    ctx.fillRect(x + 3, 158, 96, 3)
  }
  for (const x of [462, 1586]) {
    ctx.save()
    ctx.translate(x, 232)
    ctx.rotate(Math.PI / 4)
    ctx.strokeStyle = '#b1beb1'
    ctx.lineWidth = 4
    ctx.strokeRect(-28, -28, 56, 56)
    ctx.fillStyle = '#dfb365'
    ctx.fillRect(-15, -15, 30, 30)
    ctx.restore()
  }
  const texture = new T.CanvasTexture(canvas)
  texture.colorSpace = T.SRGBColorSpace
  if (park.foulWalls) {
    parent.add(new T.Mesh(foulGeometry(park.foulWalls), [
      new T.MeshLambertMaterial({ color: park.wallColor }),
      new T.MeshLambertMaterial({ map: texture }),
      new T.MeshBasicMaterial({ map: screenMap(), transparent: true, opacity: 0.6, depthWrite: false }),
    ]))
    return
  }
  // Recordings before the boundary export used this fixed backdrop.
  const wall = mesh(
    parent,
    new T.PlaneGeometry(20.48, 3.2).rotateX(Math.PI / 2).rotateZ(Math.PI),
    'white',
    0,
    -13.8,
    1.59,
  )
  wall.material.map = texture
  for (const side of [-1, 1]) {
    const wing = wall.clone()
    const angle = Math.PI / 4
    wing.rotation.z = side * angle
    wing.position.x = side * 10.24 * (1 + Math.cos(angle))
    wing.position.y += 10.24 * Math.sin(angle)
    parent.add(wing)
  }
}
