import * as T from 'three'

// A subdued grandstand gives the running silhouettes a continuous
// background. Rows, aisles, seats and spectators share one repeating map.
function terraceMap() {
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
      rect('#354e60', x + 2, y, 28, 19)
      rect('#4f697b', x + 3, y, 26, 3)
      if (random() < 0.16) continue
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

export function stands(world, park) {
  const positions = [],
    uv = [],
    indices = []
  function tier(curve, z, rise, depth, v0 = 0, v1 = 1) {
    let distance = 0
    for (let i = 0; i < curve.length; i++) {
      const [x, y] = curve[i]
      const away = new T.Vector2(x, y - park.rubber).normalize()
      const j = positions.length / 3
      if (i) {
        const [px, py] = curve[i - 1]
        distance += Math.hypot(x - px, y - py)
        indices.push(j - 2, j, j + 1, j - 2, j + 1, j - 1)
      }
      positions.push(x, y, z, x + away.x * depth, y + away.y * depth, z + rise)
      uv.push(distance / 38, v0, distance / 38, v1)
    }
  }
  // Only the field-facing surfaces render. The distant inspection
  // cameras can therefore see through the backs of the stands.
  const outline = standOutline(park)
  // Subdivide long baselines so the rows run level through the corners.
  const rim = []
  for (let i = 1; i < outline.length; i++) {
    const a = new T.Vector2(...outline[i - 1]),
      b = new T.Vector2(...outline[i])
    const count = Math.ceil(a.distanceTo(b) / 3)
    for (let j = 0; j < count; j++)
      rim.push(
        a
          .clone()
          .lerp(b, j / count)
          .toArray(),
      )
  }
  rim.push(rim[0])
  // The step faces are upright. Tilting a single seating plane would
  // make spectators lean across each other as a runner passes them.
  const recessed = (depth) =>
    rim.map(([x, y]) => {
      const n = new T.Vector2(x, y - park.rubber).setLength(depth)
      return [x + n.x, y + n.y]
    })
  tier(rim, -0.02, 2.46, 0, 0, 0.074)
  tier(rim, 2.44, 0.92, 0, 0.037, 0.099)
  tier(rim, 2.44, 7.22, 15.3, 0, 0.032)
  for (let row = 0; row < 17; row++) {
    const top = 1 - ((16 - row) * 54) / 1024
    tier(recessed(1.1 + row * 0.86), 2.85 + row * 0.408, 0.98, 0, top - 53 / 1024, top)
  }
  tier(recessed(15.3), 9.66, 0.81, 0, 0, 0.079)
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  geometry.setIndex(indices)
  world.add(new T.Mesh(geometry, new T.MeshBasicMaterial({ map: terraceMap(), alphaTest: 0.48 })))
  world.add(fieldLights(park))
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

// Build tall galvanized steel stadium light towers with angled 4x7 lamp banks
// aimed at the diamond. Lamps stay unlit in day games; pass { lit: true } to
// illuminate them for night lighting.
export function fieldLights(park, { lit = false } = {}) {
  const group = new T.Group()
  group.name = 'field-lights'

  const steelMat = new T.MeshStandardMaterial({ color: '#8f98a0', roughness: 0.48, metalness: 0.62 })
  const darkMat = new T.MeshStandardMaterial({ color: '#2b333a', roughness: 0.6, metalness: 0.45 })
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

  // Shared geometries across all six towers keep draw cost low.
  const mastHeight = LIGHT_HEIGHT - 2.2
  const mastGeom = new T.CylinderGeometry(0.32, 0.58, mastHeight, 10)
  mastGeom.rotateX(Math.PI / 2)
  const collarGeom = new T.CylinderGeometry(0.68, 0.78, 1.8, 10)
  collarGeom.rotateX(Math.PI / 2)
  const armGeom = new T.BoxGeometry(0.55, 1.6, 0.48)
  const strutGeom = new T.CylinderGeometry(0.08, 0.08, 2.5, 6)
  strutGeom.rotateX(Math.PI / 2)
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

    const mast = new T.Mesh(mastGeom, steelMat)
    mast.position.z = mastHeight / 2
    mast.castShadow = false
    tower.add(mast)

    const collar = new T.Mesh(collarGeom, darkMat)
    collar.position.z = 10.6
    tower.add(collar)

    const arm = new T.Mesh(armGeom, steelMat)
    arm.position.set(0, 0.7, LIGHT_HEIGHT - 1.6)
    tower.add(arm)

    for (const sx of [-1.4, 1.4]) {
      const strut = new T.Mesh(strutGeom, steelMat)
      strut.position.set(sx * 0.55, 0.65, LIGHT_HEIGHT - 2.95)
      strut.rotation.x = -0.58
      strut.rotation.z = sx * -0.28
      tower.add(strut)
    }

    const bank = new T.Group()
    bank.name = 'light-bank'
    bank.position.set(0, 1.45, LIGHT_HEIGHT)
    // Pitch the bank downward so lamps aim across the infield and outfield.
    const pitch = Math.atan2(pos.height, Math.max(pos.distance, 1))
    bank.rotation.x = -pitch
    tower.add(bank)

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

// The old fixed bowl cut across the playable foul ground in larger parks.
// Move each corner away from the rubber, keeping the wrap at both poles.
export function standOutline(park) {
  if (park.foulWalls) {
    const outline = [...park.fence, ...park.foulWalls.map((panel) => panel.to)]
    return outline.map(([x, y]) => {
      const offset = new T.Vector2(x, y - park.rubber).setLength(6)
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
