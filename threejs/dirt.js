import * as T from 'three'

export const clay = '#ac7052'

// Close-up dirt sits in the same circles as the low-resolution field map.
// Paint once, in metres, so the wear stays still as the camera moves.
export function dirtMap(kind, radius, rubber = 0) {
  const canvas = document.createElement('canvas')
  const n = kind === 'base' ? 512 : 768
  canvas.width = canvas.height = n
  const ctx = canvas.getContext('2d')
  let seed = 443
  const random = () => {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
    return seed / 0x100000000
  }
  ctx.fillStyle = clay
  ctx.fillRect(0, 0, n, n)
  ctx.translate(n / 2, n / 2)
  ctx.scale(n / (2 * radius), -n / (2 * radius))
  const dust = '#eac18d',
    earth = '#502f26'
  function patch(x, y, width, depth, color, opacity, angle = 0) {
    ctx.save()
    ctx.translate(x, y)
    ctx.rotate(angle)
    ctx.scale(width, depth)
    const gradient = ctx.createRadialGradient(0, 0, 0, 0, 0, 1)
    gradient.addColorStop(0, color)
    gradient.addColorStop(1, color + '00')
    ctx.fillStyle = gradient
    ctx.globalAlpha = opacity
    ctx.fillRect(-1, -1, 2, 2)
    ctx.restore()
  }

  // Break up each patch with dragged cleat marks. Concentrate them
  // by the rubber, on the landing side and under the hitters' shoes.
  function wear(x, y, width, depth, direction = 0) {
    patch(x, y, width * 1.7, depth * 1.4, dust, 0.19)
    patch(x, y, width, depth, earth, 0.29)
    for (let i = 0; i < 170; i++) {
      const u = x + (random() + random() - 1) * width
      const v = y + (random() + random() - 1) * depth
      const angle = direction + random() - 0.5
      const length = 0.041 + 0.21 * random()
      patch(u, v, length, 0.015 + 0.069 * random(), random() > 0.5 ? earth : dust, 0.145, angle)
      if (i % 4 === 0) patch(u, v - 0.02, length, 0.012, earth, 0.23, angle)
    }
  }

  for (let i = 0; i < 390; i++) {
    const x = (random() * 2 - 1) * radius,
      y = (random() * 2 - 1) * radius
    if (Math.hypot(x, y) > radius * 0.76) continue
    patch(x, y, 0.11 + 0.54 * random(), 0.08 + 0.27 * random(), i % 2 ? earth : dust, 0.054, -0.2)
  }

  if (kind === 'home') {
    for (const side of [-1, 1]) {
      wear(side * 0.93, -0.25, 0.48, 0.53)
      wear(side * 0.85, 0.52, 0.43, 0.46, -side * 0.43)
    }
    wear(0, -1, 0.78, 0.45)
  } else if (kind === 'mound') {
    patch(0, -0.28, 2.25, 2.32, dust, 0.31)
    wear(0, rubber - 0.21, 0.63, 0.44, Math.PI / 2)
    wear(0, rubber - 1.69, 0.48, 0.66, Math.PI / 2)
    patch(0, rubber, 0.48, 0.17, earth, 0.62)
  } else {
    wear(0, 0, 1.19, 1.14, Math.PI / 4)
    patch(0, 0, 0.59, 0.59, earth, 0.75)
  }

  // A fine grain over broader clumps keeps the dirt readable when
  // mipmapped in a wider view. Fade into the shared clay at the rim.
  const image = ctx.getImageData(0, 0, n, n)
  const pixels = image.data
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const r2 = (((x - n / 2) ** 2 + (y - n / 2) ** 2) * 4) / (n * n)
      const grain = (random() - 0.5) * 31 + (random() - 0.5) * 13
      const i = 4 * (y * n + x)
      const amount = grain * (1 - T.MathUtils.smoothstep(r2, 0.08, 0.91))
      for (let c = 0; c < 3; c++) pixels[i + c] += amount
    }
  }
  ctx.putImageData(image, 0, 0)
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  return map
}
