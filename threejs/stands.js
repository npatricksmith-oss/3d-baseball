import { boxLayout } from './field-boxes.js'
import { penRecess, stadiumDetails } from './park-details.js'
import { crowd } from './crowd.js'
import * as T from 'three'

// A subdued grandstand gives the running silhouettes a continuous
// background. Rows, aisles, seats and spectators share one repeating map.
function terraceMap(park, fraction) {
  const seats = new T.Color(park.wallColor ?? '#354e60').lerp(new T.Color('#54738a'), .32)
  const seat = seats.getStyle()
  const trim = seats.lerp(new T.Color('#e9f0f5'), .28).getStyle()
  const canvas = document.createElement('canvas')
  canvas.width = 2048
  canvas.height = 1024
  const ctx = canvas.getContext('2d')
  let seed = 73
  const random = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return seed / 0x100000000
  }
  function rect(color, x, y, w, h) {
    ctx.fillStyle = color
    ctx.fillRect(x, y, w, h)
  }
  const shirts = ['#587698', '#9d4743', '#c3c7c3', '#415267', '#243747', '#264e72', '#958065']
  const skin = ['#c18a6b', '#855038', '#b17b52', '#583c32']

  for (let row = 0; row < 17; row++) {
    const y = 22 + row * 54
    rect('#18232e', 0, y + 6, 2048, 25)
    for (let col = 0; col < 64; col++) {
      const x = col * 32
      if (col % 16 < 2) {
        rect('#69727a', x, y + 6, 32, 23)
        rect('#404f59', x, y + 10, 32, 2)
        continue
      }
      rect(seat, x + 2, y, 28, 19)
      rect(trim, x + 3, y, 26, 3)
      if (random() > .76 * fraction) continue
      const cx = x + 16 + random() * 6 - 3
      const top = y - random() * 6
      const shirt = shirts[Math.floor(random() * shirts.length)]
      ctx.fillStyle = shirt
      ctx.beginPath()
      ctx.roundRect(cx - 12, top, 24, 27, 7)
      ctx.fill()
      rect('rgba(0,0,0,.2)', cx - 11, top + 9, 22, 15)
      ctx.fillStyle = skin[Math.floor(random() * skin.length)]
      ctx.beginPath()
      ctx.ellipse(cx, top - 4, 5, 7, 0, 0, Math.PI * 2)
      ctx.fill()
      rect(random() > 0.76 ? '#972e33' : '#192838', cx - 6, top - 11, 12, 5)
      rect('#152631', cx - 5, top - 7, 14, 2)
    }
  }
  ctx.globalCompositeOperation = 'source-atop'
  const shade = ctx.createLinearGradient(0, 0, 0, 930)
  shade.addColorStop(0, 'rgba(7,19,35,.72)')
  shade.addColorStop(0.48, 'rgba(7,19,35,.3)')
  shade.addColorStop(1, 'rgba(7,19,35,.45)')
  rect(shade, 0, 0, canvas.width, 930)
  ctx.globalCompositeOperation = 'source-over'
  rect('#172734', 0, 940, 2048, 84)
  rect('#75888e', 0, 944, 2048, 4)
  rect('#925633', 0, 963, 2048, 5)
  for (let x = 0; x < 2048; x += 64) rect('#192837', x, 924, 3, 19)
  rect('#2a3e49', 0, 923, 2048, 3)
  const texture = new T.CanvasTexture(canvas)
  texture.wrapS = T.RepeatWrapping
  texture.colorSpace = T.SRGBColorSpace
  return texture
}

// Append a rectangular steel beam running from 3D point a to b into merged
// position/normal/index arrays so railings and tower trusses share few draw calls.
function pushBeam(target, a, b, width, depth = width) {
  const dir = b.clone().sub(a)
  const len = dir.length()
  if (len < 1e-4) return
  dir.divideScalar(len)
  const ref = Math.abs(dir.z) < 0.9 ? new T.Vector3(0, 0, 1) : new T.Vector3(1, 0, 0)
  const side = new T.Vector3().crossVectors(dir, ref).normalize().multiplyScalar(width / 2)
  const up = new T.Vector3().crossVectors(side, dir).normalize().multiplyScalar(depth / 2)

  const ring = (center) => [
    center.clone().sub(side).sub(up),
    center.clone().add(side).sub(up),
    center.clone().add(side).add(up),
    center.clone().sub(side).add(up),
  ]
  const r0 = ring(a)
  const r1 = ring(b)
  const faces = [
    [r0[0], r0[1], r1[1], r1[0]],
    [r0[1], r0[2], r1[2], r1[1]],
    [r0[2], r0[3], r1[3], r1[2]],
    [r0[3], r0[0], r1[0], r1[3]],
    [r0[3], r0[2], r0[1], r0[0]],
    [r1[0], r1[1], r1[2], r1[3]],
  ]
  for (const [p0, p1, p2, p3] of faces) {
    const i = target.positions.length / 3
    const n = new T.Vector3()
      .crossVectors(p1.clone().sub(p0), p2.clone().sub(p0))
      .normalize()
    for (const p of [p0, p1, p2, p3]) {
      target.positions.push(p.x, p.y, p.z)
      target.normals.push(n.x, n.y, n.z)
    }
    target.indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }
}

function makeMergedGeometry(target) {
  const geom = new T.BufferGeometry()
  geom.setAttribute('position', new T.Float32BufferAttribute(target.positions, 3))
  geom.setAttribute('normal', new T.Float32BufferAttribute(target.normals, 3))
  geom.setIndex(target.indices)
  return geom
}

function newBuffer() {
  return { positions: [], normals: [], indices: [] }
}

const BOWL_DEPTH = 15.3
const BOWL_BASE_Z = 2.44
const BOWL_RISE = 7.22
const FRONT_PARAPET_TOP = 3.36
const REAR_PARAPET_TOP = 10.47
const RAIL_HEIGHT = 0.88
const ROOF_FRONT_DEPTH = 10.6
const ROOF_REAR_DEPTH = 15.5
const ROOF_FRONT_Z = 16.0
const ROOF_REAR_Z = 14.3
const ROOF_THICKNESS = 0.56

function bowlZ(depth) {
  return BOWL_BASE_Z + (depth / BOWL_DEPTH) * BOWL_RISE
}

function buildRim(outline, rubber, layout, fenceLength) {
  const low = new Set()
  const rim = [], original = []
  function span(line, from, to, lowered = false) {
    const a = new T.Vector2(...from), b = new T.Vector2(...to)
    const count = Math.ceil(a.distanceTo(b) / 3)
    for (let j = 0; j < count; j++) {
      if (lowered) low.add(line.length)
      line.push(a.clone().lerp(b, j / count).toArray())
    }
  }
  // Finish the original outfield at each pole before turning out to
  // the field boxes. Keep the seating texture aligned from pole to pole.
  const first = fenceLength - 1
  let pole = 0
  for (let i = 0; i < outline.length - 1; i++) {
    span(original, outline[i], outline[i + 1])
    if (i < first || !layout.sections.size) {
      span(rim, outline[i], outline[i + 1])
      continue
    }
    if (i === first) {
      pole = rim.length
      span(rim, outline[i], layout.upper[i], true)
    }
    span(rim, layout.upper[i], layout.upper[i + 1], layout.sections.has(i))
  }
  if (layout.sections.size) span(rim, layout.upper.at(-1), outline[0], true)
  rim.push(rim[0])
  original.push(original[0])
  const normals = rim.map(([x, y]) => new T.Vector2(x, y - rubber).normalize())
  return { rim, normals, low, original, pole }
}

function aisleIndices(rim) {
  const picked = []
  const last = rim.length - 1
  let since = 0
  for (let i = 0; i < last; i++) {
    const prev = rim[(i - 1 + last) % last]
    const curr = rim[i]
    const next = rim[(i + 1) % last]
    const step = i ? Math.hypot(curr[0] - prev[0], curr[1] - prev[1]) : 0
    since += step
    const v1x = curr[0] - prev[0],
      v1y = curr[1] - prev[1]
    const v2x = next[0] - curr[0],
      v2y = next[1] - curr[1]
    const l1 = Math.hypot(v1x, v1y) || 1
    const l2 = Math.hypot(v2x, v2y) || 1
    const dot = Math.max(-1, Math.min(1, (v1x * v2x + v1y * v2y) / (l1 * l2)))
    const corner = Math.acos(dot) > 0.24
    if (i === 0 || (corner && since >= 6) || since >= 11.5) {
      picked.push(i)
      since = 0
    }
  }
  return picked
}

function buildRailings(rim, normals, low) {
  const railMat = new T.MeshStandardMaterial({ color: '#9ba7b2', roughness: 0.44, metalness: 0.58 })
  const frontBuf = newBuffer()
  const aisleBuf = newBuffer()
  const postMatrices = []
  const tmp = new T.Matrix4()

  const addPost = (x, y, z0, z1) => {
    const h = z1 - z0
    if (h <= 0.05) return
    tmp.makeScale(1, 1, h).setPosition(x, y, z0 + h / 2)
    postMatrices.push(tmp.clone())
  }

  // Continuous safety railings along the front parapet top and rear concourse edge.
  for (let i = 1; i < rim.length; i++) {
    const [x0, y0] = rim[i - 1],
      [x1, y1] = rim[i]
    const n0 = normals[i - 1],
      n1 = normals[i]
    if (!low.has(i - 1)) {
      // Slightly inset behind the front face so posts sit squarely on top of the parapet.
      const f0 = new T.Vector3(x0 + n0.x * 0.14, y0 + n0.y * 0.14, FRONT_PARAPET_TOP)
      const f1 = new T.Vector3(x1 + n1.x * 0.14, y1 + n1.y * 0.14, FRONT_PARAPET_TOP)
      pushBeam(frontBuf, f0.clone().setZ(FRONT_PARAPET_TOP + RAIL_HEIGHT), f1.clone().setZ(FRONT_PARAPET_TOP + RAIL_HEIGHT), 0.09, 0.07)
      pushBeam(frontBuf, f0.clone().setZ(FRONT_PARAPET_TOP + RAIL_HEIGHT * 0.5), f1.clone().setZ(FRONT_PARAPET_TOP + RAIL_HEIGHT * 0.5), 0.055, 0.045)
      addPost(f0.x, f0.y, FRONT_PARAPET_TOP, FRONT_PARAPET_TOP + RAIL_HEIGHT)
    }

    const r0 = new T.Vector3(x0 + n0.x * BOWL_DEPTH, y0 + n0.y * BOWL_DEPTH, REAR_PARAPET_TOP)
    const r1 = new T.Vector3(x1 + n1.x * BOWL_DEPTH, y1 + n1.y * BOWL_DEPTH, REAR_PARAPET_TOP)
    pushBeam(frontBuf, r0.clone().setZ(REAR_PARAPET_TOP + RAIL_HEIGHT), r1.clone().setZ(REAR_PARAPET_TOP + RAIL_HEIGHT), 0.09, 0.07)
    pushBeam(frontBuf, r0.clone().setZ(REAR_PARAPET_TOP + RAIL_HEIGHT * 0.5), r1.clone().setZ(REAR_PARAPET_TOP + RAIL_HEIGHT * 0.5), 0.055, 0.045)
    if (i % 2 === 1) addPost(r0.x, r0.y, REAR_PARAPET_TOP, REAR_PARAPET_TOP + RAIL_HEIGHT)
  }

  // Stepped handrails up the seating aisles and corners.
  const aisles = aisleIndices(rim)
  for (const idx of aisles) {
    const [x, y] = rim[idx]
    const n = normals[idx]
    const d0 = 1.2,
      d1 = BOWL_DEPTH - 0.5
    const z0 = bowlZ(d0),
      z1 = bowlZ(d1)
    const p0 = new T.Vector3(x + n.x * d0, y + n.y * d0, z0)
    const p1 = new T.Vector3(x + n.x * d1, y + n.y * d1, z1)
    pushBeam(aisleBuf, p0.clone().setZ(z0 + 0.86), p1.clone().setZ(z1 + 0.86), 0.085, 0.065)
    pushBeam(aisleBuf, p0.clone().setZ(z0 + 0.44), p1.clone().setZ(z1 + 0.44), 0.05, 0.04)
    for (let s = 0; s <= 4; s++) {
      const f = s / 4
      const px = p0.x + (p1.x - p0.x) * f
      const py = p0.y + (p1.y - p0.y) * f
      const pz = z0 + (z1 - z0) * f
      addPost(px, py, pz, pz + 0.86)
    }
  }

  const frontGroup = new T.Group()
  frontGroup.name = 'front-railings'
  frontGroup.add(new T.Mesh(makeMergedGeometry(frontBuf), railMat))

  const postGeom = new T.BoxGeometry(0.065, 0.065, 1)
  const posts = new T.InstancedMesh(postGeom, railMat, postMatrices.length)
  posts.name = 'railing-posts'
  postMatrices.forEach((m, i) => posts.setMatrixAt(i, m))
  frontGroup.add(posts)

  const aisleGroup = new T.Group()
  aisleGroup.name = 'aisle-railings'
  aisleGroup.add(new T.Mesh(makeMergedGeometry(aisleBuf), railMat))

  return { frontGroup, aisleGroup, aisles }
}

// Seal the setback gap behind both foul poles so there is no open void
// between the outfield fence, foul side wall, and stand front parapet.
function buildPoleClosures(park, outline) {
  const group = new T.Group()
  group.name = 'pole-closures'
  if (!park.fence?.length) return group

  const wallMat = new T.MeshStandardMaterial({
    color: '#20313d',
    roughness: 0.85,
    metalness: 0.08,
    side: T.DoubleSide,
  })
  const capMat = new T.MeshStandardMaterial({
    color: '#46525c',
    roughness: 0.88,
    metalness: 0.05,
    side: T.DoubleSide,
  })
  const wallBuf = newBuffer()
  const capBuf = newBuffer()

  const addQuad = (target, a, b, c, d) => {
    const i = target.positions.length / 3
    const n = new T.Vector3().crossVectors(b.clone().sub(a), c.clone().sub(a)).normalize()
    for (const p of [a, b, c, d]) {
      target.positions.push(p.x, p.y, p.z)
      target.normals.push(n.x, n.y, n.z)
    }
    target.indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }

  const poles = [
    { pt: park.fence[0], height: park.heights?.[0] ?? park.height ?? 2.44, side: -1, rimIdx: 0 },
    {
      pt: park.fence.at(-1),
      height: park.heights?.at(-1) ?? park.height ?? 2.44,
      side: 1,
      rimIdx: park.fence.length - 1,
    },
  ]

  for (const { pt, height, side, rimIdx } of poles) {
    const [px, py] = pt
    const away = new T.Vector2(px, py - park.rubber).normalize()
    const rimPt = park.foulWalls
      ? outline[rimIdx]
      : outline.reduce((best, cand) =>
          Math.hypot(cand[0] - px, cand[1] - py) < Math.hypot(best[0] - px, best[1] - py) ? cand : best,
        )
    const [rx, ry] = rimPt
    const startX = px + away.x * 0.14
    const startY = py + away.y * 0.14
    const zPole = Math.max(2.44, Math.min(height, FRONT_PARAPET_TOP))
    const zRim = Math.max(FRONT_PARAPET_TOP, zPole)

    // Solid wing wall closing the corner behind the foul pole to the stand parapet.
    const wing = new T.Vector3(rx - startX, ry - startY, 0)
    const perp = new T.Vector3(-wing.y, wing.x, 0).normalize().multiplyScalar(0.24 * side)
    const p0 = new T.Vector3(startX, startY, -0.05)
    const p1 = new T.Vector3(rx, ry, -0.05)
    const p2 = new T.Vector3(rx, ry, zRim)
    const p3 = new T.Vector3(startX, startY, zPole)
    addQuad(wallBuf, p0.clone().add(perp), p1.clone().add(perp), p2.clone().add(perp), p3.clone().add(perp))
    addQuad(wallBuf, p1.clone().sub(perp), p0.clone().sub(perp), p3.clone().sub(perp), p2.clone().sub(perp))
    addQuad(capBuf, p3.clone().sub(perp), p2.clone().sub(perp), p2.clone().add(perp), p3.clone().add(perp))
    addQuad(wallBuf, p0.clone().sub(perp), p0.clone().add(perp), p3.clone().add(perp), p3.clone().sub(perp))

    // Secondary end-panel filling the setback between the end of the fence and the stand rim.
    const fNext = side < 0 ? park.fence[Math.min(4, park.fence.length - 1)] : park.fence[Math.max(0, park.fence.length - 5)]
    const rNextIdx = side < 0 ? Math.min(4, outline.length - 1) : Math.max(0, park.fence.length - 5)
    const rNext = outline[rNextIdx]
    if (fNext && rNext) {
      const f0 = new T.Vector3(px + away.x * 0.14, py + away.y * 0.14, Math.min(height, 2.44))
      const f1 = new T.Vector3(fNext[0] + away.x * 0.14, fNext[1] + away.y * 0.14, Math.min(height, 2.44))
      const rn0 = new T.Vector3(rx, ry, 2.44)
      const rn1 = new T.Vector3(rNext[0], rNext[1], 2.44)
      addQuad(capBuf, f0, f1, rn1, rn0)
      addQuad(
        wallBuf,
        new T.Vector3(f0.x, f0.y, -0.05),
        new T.Vector3(f1.x, f1.y, -0.05),
        f1,
        f0,
      )
    }
  }

  group.add(new T.Mesh(makeMergedGeometry(wallBuf), wallMat))
  group.add(new T.Mesh(makeMergedGeometry(capBuf), capMat))
  return group
}

// Compute the continuous grandstand roof span wrapping behind home and down
// both baselines, stopping well short of the foul poles so corner seats stay open.
function roofSpan(rim, park) {
  const poleY = park.fence?.length ? Math.min(park.fence[0][1], park.fence.at(-1)[1]) : 71.1
  const cutoffY = poleY * 0.42
  const n = rim.length - 1
  const covered = rim.slice(0, n).map(([, y]) => y <= cutoffY)
  // Find the contiguous arc behind home plate (contains the minimum-Y point).
  let homeIdx = 0
  for (let i = 1; i < n; i++) {
    if (rim[i][1] < rim[homeIdx][1]) homeIdx = i
  }
  if (!covered[homeIdx]) return { indices: [], homeIdx }
  let start = homeIdx
  while (covered[(start - 1 + n) % n] && ((start - 1 + n) % n) !== homeIdx) {
    start = (start - 1 + n) % n
  }
  const indices = []
  let cur = start
  while (covered[cur]) {
    indices.push(cur)
    cur = (cur + 1) % n
    if (cur === start) break
  }
  return { indices, homeIdx }
}

function buildRoofAndPressBox(rim, normals, aisles, park) {
  const roofGroup = new T.Group()
  roofGroup.name = 'stand-roof'
  const pressGroup = new T.Group()
  pressGroup.name = 'press-box'

  const { indices, homeIdx } = roofSpan(rim, park)
  if (indices.length < 2) return { roofGroup, pressGroup }

  const roofTopMat = new T.MeshStandardMaterial({ color: '#687580', roughness: 0.72, metalness: 0.25 })
  const roofBottomMat = new T.MeshStandardMaterial({ color: '#2b3d4a', roughness: 0.8, metalness: 0.18 })
  const fasciaMat = new T.MeshStandardMaterial({ color: '#324250', roughness: 0.56, metalness: 0.35 })
  const steelMat = new T.MeshStandardMaterial({ color: '#83909b', roughness: 0.44, metalness: 0.58 })

  const topBuf = newBuffer()
  const botBuf = newBuffer()
  const fasciaBuf = newBuffer()
  const trimBuf = newBuffer()
  const postBuf = newBuffer()

  const addQuad = (target, a, b, c, d) => {
    const i = target.positions.length / 3
    const n = new T.Vector3().crossVectors(b.clone().sub(a), c.clone().sub(a)).normalize()
    for (const p of [a, b, c, d]) {
      target.positions.push(p.x, p.y, p.z)
      target.normals.push(n.x, n.y, n.z)
    }
    target.indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }

  for (let k = 1; k < indices.length; k++) {
    const i0 = indices[k - 1]
    const i1 = indices[k]
    const n0 = normals[i0],
      n1 = normals[i1]
    const f0 = new T.Vector3(rim[i0][0] + n0.x * ROOF_FRONT_DEPTH, rim[i0][1] + n0.y * ROOF_FRONT_DEPTH, ROOF_FRONT_Z)
    const f1 = new T.Vector3(rim[i1][0] + n1.x * ROOF_FRONT_DEPTH, rim[i1][1] + n1.y * ROOF_FRONT_DEPTH, ROOF_FRONT_Z)
    const r0 = new T.Vector3(rim[i0][0] + n0.x * ROOF_REAR_DEPTH, rim[i0][1] + n0.y * ROOF_REAR_DEPTH, ROOF_REAR_Z)
    const r1 = new T.Vector3(rim[i1][0] + n1.x * ROOF_REAR_DEPTH, rim[i1][1] + n1.y * ROOF_REAR_DEPTH, ROOF_REAR_Z)
    const up = new T.Vector3(0, 0, ROOF_THICKNESS)
    // Top roof deck, soffit underside, front fascia, and rear fascia.
    addQuad(topBuf, f0.clone().add(up), r0.clone().add(up), r1.clone().add(up), f1.clone().add(up))
    addQuad(botBuf, f0, f1, r1, r0)
    addQuad(fasciaBuf, f0, f0.clone().add(up), f1.clone().add(up), f1)
    addQuad(fasciaBuf, r1, r1.clone().add(up), r0.clone().add(up), r0)
    if (k === 1) addQuad(fasciaBuf, r0, r0.clone().add(up), f0.clone().add(up), f0)
    if (k === indices.length - 1) addQuad(fasciaBuf, f1, f1.clone().add(up), r1.clone().add(up), r1)
    // Crisp galvanized front drip-edge trim along the bottom & top of the fascia.
    pushBeam(trimBuf, f0.clone().setZ(ROOF_FRONT_Z + 0.04), f1.clone().setZ(ROOF_FRONT_Z + 0.04), 0.12, 0.09)
    pushBeam(trimBuf, f0.clone().setZ(ROOF_FRONT_Z + ROOF_THICKNESS), f1.clone().setZ(ROOF_FRONT_Z + ROOF_THICKNESS), 0.14, 0.08)
  }

  // Support posts and angled front braces at aisles covered by the canopy.
  const coveredSet = new Set(indices)
  const postDepth = 14.5
  const postZBot = bowlZ(postDepth)
  const roofAt = (d) => ROOF_FRONT_Z + ((d - ROOF_FRONT_DEPTH) / (ROOF_REAR_DEPTH - ROOF_FRONT_DEPTH)) * (ROOF_REAR_Z - ROOF_FRONT_Z)
  for (const idx of aisles) {
    if (!coveredSet.has(idx)) continue
    const [x, y] = rim[idx]
    const n = normals[idx]
    const base = new T.Vector3(x + n.x * postDepth, y + n.y * postDepth, postZBot)
    const top = new T.Vector3(base.x, base.y, roofAt(postDepth) + 0.08)
    pushBeam(postBuf, base, top, 0.28, 0.28)
    const braceStart = new T.Vector3(base.x, base.y, roofAt(postDepth) - 2.1)
    const braceEnd = new T.Vector3(x + n.x * (ROOF_FRONT_DEPTH + 1.1), y + n.y * (ROOF_FRONT_DEPTH + 1.1), roofAt(ROOF_FRONT_DEPTH + 1.1) + 0.04)
    pushBeam(postBuf, braceStart, braceEnd, 0.16, 0.16)
  }

  roofGroup.add(new T.Mesh(makeMergedGeometry(topBuf), roofTopMat))
  roofGroup.add(new T.Mesh(makeMergedGeometry(botBuf), roofBottomMat))
  roofGroup.add(new T.Mesh(makeMergedGeometry(fasciaBuf), fasciaMat))
  roofGroup.add(new T.Mesh(makeMergedGeometry(trimBuf), steelMat))
  roofGroup.add(new T.Mesh(makeMergedGeometry(postBuf), steelMat))

  // Press box centered behind home plate on top of the rear canopy, well
  // behind Broadcast High Home (depth ~8 m, z = 19.8) and Stands Home (depth ~3.8 m, z = 8).
  const homeY = rim[homeIdx][1]
  const wallMat = new T.MeshStandardMaterial({ color: '#314250', roughness: 0.72, metalness: 0.18 })
  const trimMat = new T.MeshStandardMaterial({ color: '#6b7a86', roughness: 0.46, metalness: 0.5 })
  const glassMat = new T.MeshStandardMaterial({ color: '#163144', roughness: 0.14, metalness: 0.75 })

  const boxWidth = 18.0
  const boxDepth = 4.6
  const boxHeight = 3.8
  const boxCenterY = homeY - (ROOF_FRONT_DEPTH + 0.8 + boxDepth / 2)
  const boxBaseZ = 15.1

  const core = new T.Mesh(new T.BoxGeometry(15.2, 4.0, boxBaseZ + 0.4), wallMat)
  core.position.set(0, homeY - (BOWL_DEPTH + 1.2), (boxBaseZ + 0.4) / 2)
  pressGroup.add(core)

  const room = new T.Mesh(new T.BoxGeometry(boxWidth, boxDepth, boxHeight), wallMat)
  room.name = 'press-box-room'
  room.position.set(0, boxCenterY, boxBaseZ + boxHeight / 2)
  pressGroup.add(room)

  const cap = new T.Mesh(new T.BoxGeometry(boxWidth + 1.0, boxDepth + 1.2, 0.52), trimMat)
  cap.position.set(0, boxCenterY + 0.25, boxBaseZ + boxHeight + 0.26)
  pressGroup.add(cap)

  const sill = new T.Mesh(new T.BoxGeometry(boxWidth + 0.4, 0.45, 0.22), trimMat)
  sill.position.set(0, boxCenterY + boxDepth / 2 + 0.08, boxBaseZ + 1.15)
  pressGroup.add(sill)

  const glass = new T.Mesh(new T.BoxGeometry(boxWidth - 0.8, 0.12, 1.85), glassMat)
  glass.name = 'press-box-glass'
  glass.position.set(0, boxCenterY + boxDepth / 2 + 0.04, boxBaseZ + 2.15)
  pressGroup.add(glass)

  for (let m = -3; m <= 3; m++) {
    const mullion = new T.Mesh(new T.BoxGeometry(0.14, 0.2, 1.92), trimMat)
    mullion.position.set(m * 2.4, boxCenterY + boxDepth / 2 + 0.06, boxBaseZ + 2.15)
    pressGroup.add(mullion)
  }

  return { roofGroup, pressGroup }
}

// Build a single shared tapered 4-leg open steel lattice frame used by all six
// stadium light towers so the masts show authentic open X-braced trusswork.
function latticeMastGeometry(height, baseHalf = 1.15, topHalf = 0.42, bays = 9) {
  const buf = newBuffer()
  const corner = (z, sx, sy) => {
    const t = z / height
    const w = baseHalf + (topHalf - baseHalf) * t
    return new T.Vector3(sx * w, sy * w, z)
  }
  const corners = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ]
  for (let b = 0; b < bays; b++) {
    const z0 = (b / bays) * height
    const z1 = ((b + 1) / bays) * height
    const t = (b + 0.5) / bays
    const legSize = 0.13 - 0.04 * t
    const braceSize = 0.065 - 0.015 * t
    for (let c = 0; c < 4; c++) {
      const [sx0, sy0] = corners[c]
      const [sx1, sy1] = corners[(c + 1) % 4]
      const p00 = corner(z0, sx0, sy0)
      const p01 = corner(z1, sx0, sy0)
      const p10 = corner(z0, sx1, sy1)
      const p11 = corner(z1, sx1, sy1)
      // Corner angle leg and horizontal girt ring.
      pushBeam(buf, p00, p01, legSize)
      pushBeam(buf, p01, p11, braceSize)
      // Diagonal X-bracing across each bay face.
      pushBeam(buf, p00, p11, braceSize * 0.85)
      pushBeam(buf, p10, p01, braceSize * 0.85)
    }
  }
  // Base tie ring just above concrete footings.
  for (let c = 0; c < 4; c++) {
    const [sx0, sy0] = corners[c]
    const [sx1, sy1] = corners[(c + 1) % 4]
    pushBeam(buf, corner(0.35, sx0, sy0), corner(0.35, sx1, sy1), 0.08)
  }
  return makeMergedGeometry(buf)
}

export function stands(world, park, fraction = .85) {
  const positions = [],
    uv = [],
    indices = []
  function tier(curve, z, rise, depth, v0 = 0, v1 = 1, parapet = false) {
    let distance = 0
    for (let i = 0; i < curve.length; i++) {
      const [x, y] = curve[i]
      const away = new T.Vector2(x, y - park.rubber).normalize()
      const j = positions.length / 3
      if (i) {
        const [px, py] = curve[i - 1]
        distance += Math.hypot(x - px, y - py)
        if (!parapet || !low.has(i - 1)) indices.push(j - 2, j, j + 1, j - 2, j + 1, j - 1)
      }
      positions.push(x, y, z, x + away.x * depth, y + away.y * depth, z + rise)
      uv.push(distance / 38, v0, distance / 38, v1)
    }
  }
  // Only the field-facing surfaces render. The distant inspection
  // cameras can therefore see through the backs of the stands.
  const outline = standOutline(park)
  const layout = boxLayout(park, outline)
  const { rim, normals, low, original, pole } = buildRim(outline, park.rubber, layout, park.fence.length)
  // The step faces are upright. Tilting a single seating plane would
  // make spectators lean across each other as a runner passes them.
  const recessed = (depth) =>
    rim.map(([x, y], i) => [x + normals[i].x * depth, y + normals[i].y * depth])
  tier(rim, -0.02, 2.46, 0, 0, 0.074, true)
  tier(rim, BOWL_BASE_Z, 0.92, 0, 0.037, 0.099, true)
  tier(rim, BOWL_BASE_Z, BOWL_RISE, BOWL_DEPTH, 0, 0.032)
  for (let row = 0; row < 17; row++) {
    const top = 1 - ((16 - row) * 54) / 1024
    tier(recessed(1.1 + row * 0.86), 2.85 + row * 0.408, 0.98, 0, top - 53 / 1024, top)
  }
  tier(recessed(BOWL_DEPTH), 9.66, 0.81, 0, 0, 0.079)
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  geometry.setIndex(indices)
  world.add(new T.Mesh(geometry, new T.MeshBasicMaterial({ map: terraceMap(park, fraction), alphaTest: 0.48 })))

  const { frontGroup, aisleGroup, aisles } = buildRailings(rim, normals, low)
  world.add(frontGroup, aisleGroup)
  world.add(buildPoleClosures(park, layout.upper))
  const boxes = stadiumDetails(world, park, layout, BOWL_BASE_Z)
  const { roofGroup, pressGroup } = buildRoofAndPressBox(rim, normals, aisles, park)
  world.add(roofGroup, pressGroup)
  world.add(fieldLights(park))
  return crowd(world, park, original, fraction, { boxes, upper: rim, pole })
}

const LIGHT_BEARINGS_DEG = [-110, -46, -20, 20, 46, 110]
const LIGHT_SETBACK = 16.8
const LIGHT_HEIGHT = 34

// Compute world (x, y) placements for the stadium light towers behind the
// seating bowl. Each tower picks the rim point closest to its bearing from the
// rubber and sits outside the top parapet so it adapts to every club park.
export function lightTowerPositions(park) {
  const outline = standOutline(park)
  const samples = []
  for (let i = 1; i < outline.length; i++) {
    const a = new T.Vector2(...outline[i - 1])
    const b = new T.Vector2(...outline[i])
    const count = Math.max(1, Math.ceil(a.distanceTo(b) / 2))
    for (let j = 0; j < count; j++) {
      samples.push(a.clone().lerp(b, j / count))
    }
  }
  const target = new T.Vector2(0, park.rubber + 6)
  return LIGHT_BEARINGS_DEG.map((deg) => {
    const rad = (deg * Math.PI) / 180
    let best = samples[0]
    let bestDiff = Infinity
    for (const p of samples) {
      const bearing = Math.atan2(p.x, p.y - park.rubber)
      let diff = Math.abs(bearing - rad)
      if (diff > Math.PI) diff = 2 * Math.PI - diff
      if (diff < bestDiff) {
        bestDiff = diff
        best = p
      }
    }
    const away = new T.Vector2(best.x, best.y - park.rubber).normalize()
    const x = best.x + away.x * LIGHT_SETBACK
    const y = best.y + away.y * LIGHT_SETBACK
    const toField = target.clone().sub(new T.Vector2(x, y))
    const yaw = Math.atan2(toField.x, toField.y)
    return { x, y, yaw, height: LIGHT_HEIGHT, distance: toField.length(), bearingDeg: deg }
  })
}

// Build tall galvanized open-steel lattice stadium light towers with angled 4x7
// lamp banks aimed at the diamond. Lamps stay unlit in day games; pass { lit: true }
// to illuminate them for night lighting.
export function fieldLights(park, { lit = false } = {}) {
  const group = new T.Group()
  group.name = 'field-lights'

  const steelMat = new T.MeshStandardMaterial({ color: '#8f98a0', roughness: 0.48, metalness: 0.62 })
  const darkMat = new T.MeshStandardMaterial({ color: '#2b333a', roughness: 0.6, metalness: 0.45 })
  const concreteMat = new T.MeshStandardMaterial({ color: '#7a7e7c', roughness: 0.9, metalness: 0.05 })
  const lensMat = new T.MeshStandardMaterial({
    color: lit ? '#fffaf0' : '#bcc7d0',
    roughness: lit ? 0.15 : 0.28,
    metalness: lit ? 0.1 : 0.55,
    emissive: lit ? '#fff1d0' : '#000000',
    emissiveIntensity: lit ? 1.4 : 0,
  })
  const beaconMat = new T.MeshStandardMaterial({
    color: lit ? '#ff3b30' : '#6c2422',
    roughness: 0.35,
    metalness: 0.2,
    emissive: lit ? '#ff2a1f' : '#000000',
    emissiveIntensity: lit ? 0.8 : 0,
  })

  // A small highlight around each bank makes it read as a light source
  // even when the individual lamps are smaller than one screen pixel.
  const pixels = new Uint8Array(64 * 64 * 4)
  for (let y = 0; y < 64; y++) {
    for (let x = 0; x < 64; x++) {
      const r = Math.hypot(x - 31.5, y - 31.5) / 32
      const intensity = Math.max(0, 1 - r) ** 3
      pixels.set([255, 255, 255, Math.round(224 * intensity)], (y * 64 + x) * 4)
    }
  }
  const glow = new T.DataTexture(pixels, 64, 64)
  glow.magFilter = T.LinearFilter
  glow.needsUpdate = true
  const halo = new T.SpriteMaterial({
    map: glow, color: '#dae9ff', blending: T.AdditiveBlending, depthWrite: false, fog: false,
  })
  halo.visible = lit
  group.userData.illuminate = on => {
    halo.visible = on
    lensMat.emissive.setHex(0xfff1d0)
    lensMat.emissiveIntensity = on ? 1.8 : 0
    beaconMat.emissive.setHex(0xff2a1f)
    beaconMat.emissiveIntensity = on ? .8 : 0
  }

  // Shared geometries across all six towers keep draw cost low.
  const mastHeight = LIGHT_HEIGHT - 2.2
  const latticeGeom = latticeMastGeometry(mastHeight)
  const footingGeom = new T.BoxGeometry(0.52, 0.52, 0.9)
  const capPlateGeom = new T.BoxGeometry(1.06, 1.06, 0.32)
  const armGeom = new T.BoxGeometry(0.55, 1.6, 0.48)
  const strutBuf = newBuffer()
  for (const sx of [-1, 1]) {
    pushBeam(
      strutBuf,
      new T.Vector3(sx * 0.44, 0.36, mastHeight - 1.35),
      new T.Vector3(sx * 1.15, 1.3, LIGHT_HEIGHT - 1.8),
      0.13,
    )
  }
  const headStrutGeom = makeMergedGeometry(strutBuf)
  const backingGeom = new T.BoxGeometry(7.8, 0.38, 3.6)
  const railGeom = new T.BoxGeometry(8.1, 0.18, 0.16)
  const sideRailGeom = new T.BoxGeometry(0.18, 0.22, 3.7)
  const catwalkGeom = new T.BoxGeometry(8.0, 0.72, 0.1)
  const housingGeom = new T.BoxGeometry(0.86, 0.22, 0.56)
  const lensGeom = new T.PlaneGeometry(0.72, 0.42)
  lensGeom.rotateX(-Math.PI / 2)
  const beaconGeom = new T.SphereGeometry(0.14, 8, 6)

  for (const pos of lightTowerPositions(park)) {
    const tower = new T.Group()
    tower.name = `light-tower-${pos.bearingDeg}`
    tower.position.set(pos.x, pos.y, 0)
    // Local +Y points inward toward the infield; local +Z points straight up.
    tower.rotation.z = -pos.yaw

    const mast = new T.Mesh(latticeGeom, steelMat)
    mast.name = 'tower-lattice'
    mast.userData.isLatticeFrame = true
    mast.castShadow = false
    tower.add(mast)

    for (const [fx, fy] of [
      [-1.15, -1.15],
      [1.15, -1.15],
      [1.15, 1.15],
      [-1.15, 1.15],
    ]) {
      const footing = new T.Mesh(footingGeom, concreteMat)
      footing.position.set(fx, fy, 0.4)
      tower.add(footing)
    }

    const capPlate = new T.Mesh(capPlateGeom, darkMat)
    capPlate.position.z = mastHeight
    tower.add(capPlate)

    const arm = new T.Mesh(armGeom, steelMat)
    arm.position.set(0, 0.7, LIGHT_HEIGHT - 1.6)
    tower.add(arm)

    const struts = new T.Mesh(headStrutGeom, steelMat)
    tower.add(struts)

    const bank = new T.Group()
    bank.name = 'light-bank'
    bank.position.set(0, 1.45, LIGHT_HEIGHT)
    // Pitch the bank downward so lamps aim across the infield and outfield.
    const pitch = Math.atan2(pos.height, Math.max(pos.distance, 1))
    bank.rotation.x = -pitch
    tower.add(bank)
    const glare = new T.Sprite(halo)
    glare.name = 'floodlight-glow'
    glare.position.y = .55
    glare.scale.set(20, 13, 1)
    bank.add(glare)

    const backing = new T.Mesh(backingGeom, darkMat)
    backing.position.y = -0.22
    bank.add(backing)

    for (const rz of [-1.72, -0.58, 0.58, 1.72]) {
      const rail = new T.Mesh(railGeom, steelMat)
      rail.position.set(0, 0.02, rz)
      bank.add(rail)
    }
    for (const rx of [-3.92, 3.92]) {
      const side = new T.Mesh(sideRailGeom, steelMat)
      side.position.set(rx, 0.02, 0)
      bank.add(side)
    }

    const catwalk = new T.Mesh(catwalkGeom, steelMat)
    catwalk.position.set(0, 0.25, -2.02)
    bank.add(catwalk)

    for (let row = 0; row < 4; row++) {
      const lz = -1.2 + row * 0.8
      for (let col = 0; col < 7; col++) {
        const lx = -3.0 + col * 1.0
        const housing = new T.Mesh(housingGeom, steelMat)
        housing.position.set(lx, 0.05, lz)
        bank.add(housing)

        const lens = new T.Mesh(lensGeom, lensMat)
        // Normal points along local +Y (toward the diamond).
        lens.position.set(lx, 0.17, lz)
        lens.userData.isLightLens = true
        bank.add(lens)
      }
    }

    for (const bx of [-3.6, 3.6]) {
      const beacon = new T.Mesh(beaconGeom, beaconMat)
      beacon.position.set(bx, -0.1, 1.98)
      bank.add(beacon)
    }

    group.add(tower)
  }

  return group
}

// Most offsets follow the seating bowl. Above the dugouts the rim
// follows the actual rear wall so the roof meets it at both ends.
export const BACKSTOP_SETBACK = 1.0
export const DUGOUT_SETBACK = 3.4
export const FENCE_SETBACK = 2.0

// The old fixed bowl cut across the playable foul ground in larger parks.
// Move each corner away from the rubber, keeping the wrap at both poles.
export function standOutline(park) {
  if (park.foulWalls) {
    const nFence = park.fence.length
    const walls = park.foulWalls
    const outline = [...park.fence, ...walls.map((panel) => panel.to)]
    return outline.map(([x, y], idx) => {
      let setback = FENCE_SETBACK + (idx < nFence ? penRecess([x, y]) : 0)
      if (idx >= nFence) {
        const wi = idx - nFence
        if (wi < walls.length - 1) {
          const prev = walls[wi]
          const next = walls[wi + 1]
          if (prev.roof || next.roof) {
            const { from, to } = prev.roof ? prev : next
            const out = new T.Vector2(from[1] - to[1], to[0] - from[0]).setLength(DUGOUT_SETBACK)
            return [x + out.x, y + out.y]
          }
          if (prev.height > 3.2 || next.height > 3.2) setback = BACKSTOP_SETBACK
        }
      }
      const offset = new T.Vector2(x, y - park.rubber).setLength(setback)
      return [x + offset.x, y + offset.y]
    })
  }
  const left = park.fence[0],
    right = park.fence.at(-1)
  return [
    [10.24, -13.86],
    [-10.24, -13.86],
    [-26, 1.9],
    [left[0] - 15, left[1] - 10],
    ...park.fence.map(([x, y]) => [x * 1.055, y * 1.055]),
    [right[0] + 15, right[1] - 10],
    [26, 1.9],
    [10.24, -13.86],
  ]
}
