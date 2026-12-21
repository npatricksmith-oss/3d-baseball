import * as T from 'three'

export const clay = '#ac7052'
export const clayRoughness = 0.87

function seededRandom(initialSeed) {
  let seed = initialSeed >>> 0
  return () => {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
    return seed / 0x100000000
  }
}

function makeDataTexture(pixels, width, height, colorSpace = T.NoColorSpace) {
  const texture = new T.DataTexture(pixels, width, height, T.RGBAFormat)
  texture.colorSpace = colorSpace
  // CanvasTexture defaults to flipY = true; match it so top-to-bottom pixel
  // rows align with the painted albedo map and Node fallback at every UV.
  texture.flipY = true
  texture.magFilter = T.LinearFilter
  texture.minFilter = T.LinearMipmapLinearFilter
  texture.generateMipmaps = true
  texture.anisotropy = 4
  texture.needsUpdate = true
  return texture
}

// Compute the subtle drag-rake furrow height in [-1, 1] for each dirt patch so
// grooves align with the grounds crew's pattern and stay crisp when mipmapped.
function rakeWave(kind, u, v) {
  if (kind === 'home') {
    const r = Math.hypot(u, v)
    return 0.65 * Math.sin(r * 26) + 0.35 * Math.sin((u * 0.7 + v * 0.7) * 19)
  }
  if (kind === 'mound') {
    return 0.7 * Math.sin(u * 30) + 0.3 * Math.sin((v * 20 + u * 8))
  }
  const along = (u + v) * Math.SQRT1_2
  const across = (u - v) * Math.SQRT1_2
  return 0.75 * Math.sin(across * 28) + 0.25 * Math.sin(along * 12)
}

// Close-up dirt sits in the same circles as the low-resolution field map.
// Paint once, in metres, so the wear stays still as the camera moves.
// Returns paired albedo, bump, and roughness maps aligned pixel-for-pixel.
export function dirtMaps(kind, radius, rubber = 0) {
  const n = kind === 'base' ? 512 : 768
  const random = seededRandom(443 + (kind === 'home' ? 11 : kind === 'mound' ? 23 : 37))

  // Headless Node fallback: generate deterministic raked bump/roughness maps
  // and a matching clay albedo DataTexture without requiring a DOM canvas.
  if (typeof document === 'undefined') {
    const size = 64
    const base = { r: 0, g: 0, b: 0 }
    new T.Color(clay).getRGB(base, T.SRGBColorSpace)
    const r0 = Math.round(base.r * 255)
    const g0 = Math.round(base.g * 255)
    const b0 = Math.round(base.b * 255)
    const albedo = new Uint8Array(4 * size * size)
    const bump = new Uint8Array(4 * size * size)
    const rough = new Uint8Array(4 * size * size)
    const baseRough = Math.round(clayRoughness * 255)
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const u = ((x / size) * 2 - 1) * radius
        const v = (1 - (y / size) * 2) * radius
        const r2 = ((x - size / 2) ** 2 + (y - size / 2) ** 2) * 4 / (size * size)
        const fade = 1 - T.MathUtils.smoothstep(r2, 0.08, 0.91)
        const wave = rakeWave(kind, u, v) * fade
        const grain = (random() - 0.5) * fade
        const i = 4 * (y * size + x)
        const shade = Math.round(wave * 8 + grain * 18)
        albedo[i] = Math.min(255, Math.max(0, r0 + shade))
        albedo[i + 1] = Math.min(255, Math.max(0, g0 + shade))
        albedo[i + 2] = Math.min(255, Math.max(0, b0 + shade))
        albedo[i + 3] = 255
        const bv = Math.min(255, Math.max(0, Math.round(128 + wave * 34 + grain * 42)))
        bump[i] = bump[i + 1] = bump[i + 2] = bv
        bump[i + 3] = 255
        const rv = Math.min(255, Math.max(175, Math.round(baseRough + wave * 8 + grain * 18)))
        rough[i] = rough[i + 1] = rough[i + 2] = rv
        rough[i + 3] = 255
      }
    }
    return {
      map: makeDataTexture(albedo, size, size, T.SRGBColorSpace),
      bumpMap: makeDataTexture(bump, size, size, T.NoColorSpace),
      roughnessMap: makeDataTexture(rough, size, size, T.NoColorSpace),
    }
  }

  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = n
  const ctx = canvas.getContext('2d')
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

  // Paint gentle rake bands under cleat wear so dragged spikes break them up.
  if (kind === 'home') {
    for (let r = 0.6; r < radius * 0.94; r += 0.24) {
      ctx.beginPath()
      ctx.arc(0, 0, r, 0, Math.PI * 2)
      ctx.strokeStyle = Math.round(r / 0.24) % 2 ? earth : dust
      ctx.globalAlpha = 0.045
      ctx.lineWidth = 0.1
      ctx.stroke()
    }
  } else if (kind === 'mound') {
    for (let x = -radius * 0.85; x <= radius * 0.85; x += 0.22) {
      ctx.beginPath()
      ctx.moveTo(x, -radius * 0.9)
      ctx.lineTo(x + (random() - 0.5) * 0.08, radius * 0.9)
      ctx.strokeStyle = Math.round((x + radius) / 0.22) % 2 ? earth : dust
      ctx.globalAlpha = 0.048
      ctx.lineWidth = 0.09
      ctx.stroke()
    }
  } else {
    ctx.save()
    ctx.rotate(Math.PI / 4)
    for (let s = -radius * 0.9; s <= radius * 0.9; s += 0.22) {
      ctx.beginPath()
      ctx.moveTo(-radius, s)
      ctx.lineTo(radius, s)
      ctx.strokeStyle = Math.round((s + radius) / 0.22) % 2 ? earth : dust
      ctx.globalAlpha = 0.048
      ctx.lineWidth = 0.09
      ctx.stroke()
    }
    ctx.restore()
  }
  ctx.globalAlpha = 1

  // Break up each patch with dragged cleat marks. Concentrate them
  // by the rubber, on the landing side and under the hitters' shoes.
  function wear(x, y, width, depth, direction = 0) {
    patch(x, y, width * 1.7, depth * 1.4, dust, 0.2)
    patch(x, y, width, depth, earth, 0.34)
    for (let i = 0; i < 200; i++) {
      const u = x + (random() + random() - 1) * width
      const v = y + (random() + random() - 1) * depth
      const angle = direction + random() - 0.5
      const length = 0.041 + 0.22 * random()
      patch(u, v, length, 0.015 + 0.068 * random(), random() > 0.45 ? earth : dust, 0.16, angle)
      if (i % 4 === 0) {
        patch(u, v - 0.02, length, 0.013, earth, 0.28, angle)
        patch(u, v + 0.018, length * 0.85, 0.01, dust, 0.14, angle)
      }
    }
  }

  for (let i = 0; i < 460; i++) {
    const x = (random() * 2 - 1) * radius,
      y = (random() * 2 - 1) * radius
    if (Math.hypot(x, y) > radius * 0.78) continue
    patch(x, y, 0.11 + 0.54 * random(), 0.08 + 0.27 * random(), i % 2 ? earth : dust, 0.065, -0.2)
  }

  if (kind === 'home') {
    for (const side of [-1, 1]) {
      wear(side * 0.93, -0.25, 0.48, 0.53)
      wear(side * 0.85, 0.52, 0.43, 0.46, -side * 0.43)
    }
    wear(0, -1, 0.78, 0.45)
  } else if (kind === 'mound') {
    patch(0, -0.28, 2.25, 2.32, dust, 0.34)
    wear(0, rubber - 0.21, 0.63, 0.44, Math.PI / 2)
    wear(0, rubber - 1.69, 0.48, 0.66, Math.PI / 2)
    patch(0, rubber, 0.48, 0.17, earth, 0.66)
  } else {
    wear(0, 0, 1.19, 1.14, Math.PI / 4)
    patch(0, 0, 0.59, 0.59, earth, 0.78)
  }

  // A fine grain over broader clumps keeps the dirt readable when
  // mipmapped in a wider view. Fade into the shared clay at the rim.
  const image = ctx.getImageData(0, 0, n, n)
  const pixels = image.data
  const bumpPixels = new Uint8Array(4 * n * n)
  const roughPixels = new Uint8Array(4 * n * n)
  const baseRough = Math.round(clayRoughness * 255)
  // Average luminance of base clay '#ac7052' (~126/255) anchors bump/roughness
  // so darker damp clay reads recessed & slightly smoother, dust raised & matte.
  const baseLuma = 0.299 * 172 + 0.587 * 112 + 0.114 * 82
  for (let y = 0; y < n; y++) {
    const v = (1 - (y / n) * 2) * radius
    for (let x = 0; x < n; x++) {
      const u = ((x / n) * 2 - 1) * radius
      const r2 = (((x - n / 2) ** 2 + (y - n / 2) ** 2) * 4) / (n * n)
      const fade = 1 - T.MathUtils.smoothstep(r2, 0.08, 0.91)
      const clod = Math.sin(u * 3.7 + v * 2.1) * Math.cos(v * 4.3 - u * 1.9)
      const wave = rakeWave(kind, u, v)
      const grain = (random() - 0.5) * 31 + (random() - 0.5) * 14
      const i = 4 * (y * n + x)
      const deltaLuma = (0.299 * pixels[i] + 0.587 * pixels[i + 1] + 0.114 * pixels[i + 2]) - baseLuma
      const amount = (grain + wave * 5.5 + clod * 5.0) * fade
      for (let c = 0; c < 3; c++) pixels[i + c] = Math.min(255, Math.max(0, pixels[i + c] + amount))

      // Relief follows cleat wear (dark trenches drop down), dust piles, rake grooves, and grit.
      const height = 128 + (deltaLuma * 1.25 + wave * 28 + clod * 11 + grain * 0.95) * fade
      const bv = Math.min(255, Math.max(0, Math.round(height)))
      bumpPixels[i] = bumpPixels[i + 1] = bumpPixels[i + 2] = bv
      bumpPixels[i + 3] = 255

      // Damp compacted clay is slightly smoother (~0.73), dry dust very matte (~0.97).
      const roughVal = baseRough + (deltaLuma * 0.36 + wave * 4 + grain * 0.25) * fade
      const rv = Math.min(252, Math.max(182, Math.round(roughVal)))
      roughPixels[i] = roughPixels[i + 1] = roughPixels[i + 2] = rv
      roughPixels[i + 3] = 255
    }
  }
  ctx.putImageData(image, 0, 0)
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  map.anisotropy = 4
  return {
    map,
    bumpMap: makeDataTexture(bumpPixels, n, n, T.NoColorSpace),
    roughnessMap: makeDataTexture(roughPixels, n, n, T.NoColorSpace),
  }
}

export function dirtMap(kind, radius, rubber = 0) {
  return dirtMaps(kind, radius, rubber).map
}

