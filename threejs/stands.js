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
