import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { clay, clayRoughness, dirtMaps } from './dirt.js'

// Measure equal-step gradient energy for horizontal/vertical and diagonal pairs,
// plus 4-axis distance-normalized energy on a 3x3 box-smoothed field to expose
// directional striping without conflating white-noise step scaling with waves.
function directionalEnergy(data, size, innerRadius = 0.72) {
  let e0 = 0
  let e90 = 0
  let e45 = 0
  let e135 = 0
  let count = 0
  const half = size / 2
  const sample = (x, y) => data[4 * (y * size + x)]
  for (let y = 1; y < size - 1; y++) {
    for (let x = 1; x < size - 1; x++) {
      const rx = (x - half) / half
      const ry = (y - half) / half
      if (Math.hypot(rx, ry) > innerRadius) continue
      const dx = sample(x + 1, y) - sample(x - 1, y)
      const dy = sample(x, y + 1) - sample(x, y - 1)
      const d45 = sample(x + 1, y - 1) - sample(x - 1, y + 1)
      const d135 = sample(x + 1, y + 1) - sample(x - 1, y - 1)
      e0 += dx * dx
      e90 += dy * dy
      e45 += d45 * d45
      e135 += d135 * d135
      count++
    }
  }
  return {
    horizontal: e0 / count,
    vertical: e90 / count,
    diag45: e45 / count,
    diag135: e135 / count,
  }
}

function smoothBlur(data, size, passes = 2) {
  let src = new Float64Array(size * size)
  for (let i = 0; i < size * size; i++) src[i] = data[4 * i]
  for (let p = 0; p < passes; p++) {
    const dst = new Float64Array(size * size)
    for (let y = 1; y < size - 1; y++) {
      for (let x = 1; x < size - 1; x++) {
        dst[y * size + x] =
          (src[(y - 1) * size + x - 1] +
            2 * src[(y - 1) * size + x] +
            src[(y - 1) * size + x + 1] +
            2 * src[y * size + x - 1] +
            4 * src[y * size + x] +
            2 * src[y * size + x + 1] +
            src[(y + 1) * size + x - 1] +
            2 * src[(y + 1) * size + x] +
            src[(y + 1) * size + x + 1]) /
          16
      }
    }
    src = dst
  }
  return src
}

function waveEnergy(blurred, size, innerRadius = 0.68) {
  let e0 = 0
  let e90 = 0
  let e45 = 0
  let e135 = 0
  let count = 0
  const half = size / 2
  const sample = (x, y) => blurred[y * size + x]
  for (let y = 3; y < size - 3; y++) {
    for (let x = 3; x < size - 3; x++) {
      const rx = (x - half) / half
      const ry = (y - half) / half
      if (Math.hypot(rx, ry) > innerRadius) continue
      const dx = sample(x + 1, y) - sample(x - 1, y)
      const dy = sample(x, y + 1) - sample(x, y - 1)
      const d45 = sample(x + 1, y - 1) - sample(x - 1, y + 1)
      const d135 = sample(x + 1, y + 1) - sample(x - 1, y - 1)
      e0 += dx * dx
      e90 += dy * dy
      e45 += (d45 * d45) / 2
      e135 += (d135 * d135) / 2
      count++
    }
  }
  return {
    horizontal: e0 / count,
    vertical: e90 / count,
    diag45: e45 / count,
    diag135: e135 / count,
  }
}

test('dirtMaps stays isotropic with no directional striping in albedo, bump, or roughness', () => {
  for (const [kind, radius, rubber] of [
    ['base', 3.96, 0],
    ['home', 4.0, 0],
    ['mound', 2.74, 0.4],
  ]) {
    const maps = dirtMaps(kind, radius, rubber)
    for (const [name, tex] of [
      ['map', maps.map],
      ['bumpMap', maps.bumpMap],
      ['roughnessMap', maps.roughnessMap],
    ]) {
      const size = tex.image.width
      const raw = directionalEnergy(tex.image.data, size)
      const orthoRatio = Math.max(raw.horizontal, raw.vertical) / Math.min(raw.horizontal, raw.vertical)
      const diagRatio = Math.max(raw.diag45, raw.diag135) / Math.min(raw.diag45, raw.diag135)
      assert.ok(Math.min(...Object.values(raw)) > 0, `${kind} ${name} should have non-zero texture energy`)
      assert.ok(orthoRatio < 1.25, `${kind} ${name} orthogonal energy ratio too high (${orthoRatio.toFixed(3)}): ${JSON.stringify(raw)}`)
      assert.ok(diagRatio < 1.25, `${kind} ${name} diagonal energy ratio too high (${diagRatio.toFixed(3)}): ${JSON.stringify(raw)}`)

      const wave = waveEnergy(smoothBlur(tex.image.data, size, 3), size)
      const values = Object.values(wave)
      const waveRatio = Math.max(...values) / Math.min(...values)
      assert.ok(waveRatio < 1.4, `${kind} ${name} smoothed wave energy ratio too high (${waveRatio.toFixed(3)}): ${JSON.stringify(wave)}`)
    }
  }
})

test('dirtMaps is deterministic and aligns dimensions, flipY, and color spaces across maps', () => {
  for (const [kind, radius, rubber] of [
    ['base', 3.96, 0],
    ['home', 4.0, 0],
    ['mound', 2.74, 0.4],
  ]) {
    const a = dirtMaps(kind, radius, rubber)
    const b = dirtMaps(kind, radius, rubber)
    assert.equal(a.map.colorSpace, T.SRGBColorSpace)
    assert.equal(a.bumpMap.colorSpace, T.NoColorSpace)
    assert.equal(a.roughnessMap.colorSpace, T.NoColorSpace)
    for (const key of ['map', 'bumpMap', 'roughnessMap']) {
      assert.equal(a[key].flipY, true)
      assert.equal(a[key].image.width, a.map.image.width)
      assert.equal(a[key].image.height, a.map.image.height)
      assert.deepEqual(a[key].image.data, b[key].image.data)
    }
  }
})

test('browser dirtMaps skips rake strokes, spreads base wear angles, and fades painted pixels to clay at the rim', () => {
  const prevDocument = globalThis.document
  const srgbClay = { r: 0, g: 0, b: 0 }
  new T.Color(clay).getRGB(srgbClay, T.SRGBColorSpace)
  const r0 = Math.round(srgbClay.r * 255)
  const g0 = Math.round(srgbClay.g * 255)
  const b0 = Math.round(srgbClay.b * 255)
  const expectedRough = Math.round(clayRoughness * 255)

  const strokes = []
  const rotations = []
  let capturedPixels
  const noop = () => {}
  globalThis.document = {
    createElement() {
      return {
        width: 0,
        height: 0,
        getContext() {
          return {
            fillStyle: '',
            globalAlpha: 1,
            lineWidth: 1,
            strokeStyle: '',
            save: noop,
            restore: noop,
            translate: noop,
            scale: noop,
            rotate(angle) {
              rotations.push(angle)
            },
            beginPath: noop,
            moveTo: noop,
            lineTo: noop,
            arc: noop,
            stroke() {
              strokes.push(this.strokeStyle)
            },
            fillRect: noop,
            createRadialGradient: () => ({ addColorStop: noop }),
            getImageData(_x, _y, w, h) {
              // Feed intentionally bright off-clay pixels everywhere, including the rim,
              // to prove the rim fade restores shared clay/bump/roughness at the border.
              const data = new Uint8ClampedArray(4 * w * h)
              for (let i = 0; i < data.length; i += 4) {
                data[i] = 240
                data[i + 1] = 210
                data[i + 2] = 170
                data[i + 3] = 255
              }
              return { data }
            },
            putImageData(image) {
              capturedPixels = image.data
            },
          }
        },
      }
    },
  }

  try {
    for (const [kind, radius, rubber] of [
      ['base', 3.96, 0],
      ['home', 4.0, 0],
      ['mound', 2.74, 0.4],
    ]) {
      strokes.length = 0
      rotations.length = 0
      capturedPixels = null
      const maps = dirtMaps(kind, radius, rubber)
      assert.equal(strokes.length, 0, `${kind} should not paint directional rake strokes`)
      assert.equal(maps.map.flipY, true)
      assert.equal(maps.bumpMap.flipY, true)
      assert.equal(maps.roughnessMap.flipY, true)

      const w = maps.bumpMap.image.width
      // Corner and outer-edge pixels (r2 >= 0.91) must match the shared infield clay exactly.
      for (const [px, py] of [
        [0, 0],
        [w - 1, 0],
        [0, w - 1],
        [w - 1, w - 1],
        [Math.floor(w / 2), 0],
        [0, Math.floor(w / 2)],
      ]) {
        const i = 4 * (py * w + px)
        assert.equal(capturedPixels[i], r0)
        assert.equal(capturedPixels[i + 1], g0)
        assert.equal(capturedPixels[i + 2], b0)
        assert.equal(maps.bumpMap.image.data[i], 128)
        assert.equal(maps.roughnessMap.image.data[i], expectedRough)
      }

      if (kind === 'base') {
        // Scatter mottling and base cleat scuffs should cover all quadrants instead of one diagonal.
        const bins = [0, 0, 0, 0]
        for (const raw of rotations) {
          const a = ((raw % Math.PI) + Math.PI) % Math.PI
          bins[Math.min(3, Math.floor((a / Math.PI) * 4))]++
        }
        for (const count of bins) {
          assert.ok(count > 80, `base wear angles should span all quadrants, got bins=${JSON.stringify(bins)}`)
        }
      }
    }
  } finally {
    if (prevDocument === undefined) delete globalThis.document
    else globalThis.document = prevDocument
  }
})
