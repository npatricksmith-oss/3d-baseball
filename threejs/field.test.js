import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { skylineCities } from './skyline.js'
import {
  baseGeometry,
  baseTextures,
  chalkTextures,
  dirtRim,
  fenceGeometry,
  fenceMaterials,
  groundGrainTexture,
  infieldLayout,
  markings,
  parkSigns,
  rubberGrainTexture,
  skinOutline,
  wallPadTextures,
} from './field.js'
import { exportReplay } from './replay-fixtures.js'
import { clay, clayRoughness, dirtMaps } from './dirt.js'

function channelStats(texture) {
  const data = texture.image.data
  let min = 255
  let max = 0
  let sum = 0
  const count = data.length / 4
  for (let i = 0; i < data.length; i += 4) {
    const v = data[i]
    if (v < min) min = v
    if (v > max) max = v
    sum += v
  }
  return { min, max, mean: sum / count }
}

test('each chalk strip ends at its own foul pole in an asymmetric park', () => {
  const poles = [
    [-67, 67],
    [78, 78],
  ]
  const base = 27.432
  const vertices = markings(poles, base).getAttribute('position')
  for (const [x, y] of poles) {
    const side = Math.sign(x)
    const end = []
    for (let i = 0; i < vertices.count; i++) {
      const u = vertices.getX(i),
        v = vertices.getY(i)
      // Only the foul lines extend beyond the bags and coaches' boxes.
      if ((side * u + v) / Math.SQRT2 < base + 1) continue
      assert.ok(side * u + v <= side * x + y + 1e-5)
      end.push([u, v])
    }
    assert.equal(end.length, 2)
    assert.ok(Math.abs((end[0][0] + end[1][0]) / 2 - x) < 1e-5)
    assert.ok(Math.abs((end[0][1] + end[1][1]) / 2 - y) < 1e-5)
  }
})

test('the rounded bags have a flat top at the height of a planted cleat', () => {
  const bag = baseGeometry()
  bag.computeBoundingBox()
  const { min, max } = bag.boundingBox
  assert.ok(Math.abs(max.x - min.x - 0.46) < 1e-6)
  assert.ok(Math.abs(max.y - min.y - 0.46) < 1e-6)
  assert.ok(Math.abs(max.z - min.z - 0.09) < 1e-6)
  const top = bag.getAttribute('position')
  const normal = bag.getAttribute('normal')
  const corners = new Set()
  for (let i = 0; i < top.count; i++) {
    if (normal.getZ(i) < 0.999 || top.getZ(i) !== max.z) continue
    const x = top.getX(i)
    const y = top.getY(i)
    if (Math.min(Math.abs(x), Math.abs(y)) > 0.2) corners.add([Math.sign(x), Math.sign(y)].join())
  }
  assert.equal(corners.size, 4)
})

test('the yellow rail follows each wall top and older parks keep a level fence', () => {
  const fence = [[-70, 70], [-40, 104], [0, 120], [40, 110], [76, 76]]
  const profile = [8.8, 4.3, 2.74, 2.6, 2.44]
  const clubColor = 0x2b5f48
  const expectedWall = new T.Color(clubColor)
  const expectedRail = new T.Color('#ffc328')
  for (const heights of [profile, undefined]) {
    const height = 8.8
    const mesh = fenceGeometry({ fence, height, heights, wallColor: clubColor })
    const v = mesh.getAttribute('position')
    const n = mesh.getAttribute('normal')
    const uv = mesh.getAttribute('uv')
    const col = mesh.getAttribute('color')
    assert.ok(uv && uv.count === v.count)
    for (let j = 0; j < uv.count; j++) {
      assert.ok(Number.isFinite(uv.getX(j)) && Number.isFinite(uv.getY(j)))
    }
    assert.equal(mesh.groups.length, 2)
    assert.equal(mesh.groups[0].materialIndex, 0)
    assert.equal(mesh.groups[1].materialIndex, 1)
    assert.equal(mesh.groups[0].count + mesh.groups[1].count, mesh.getIndex().count)
    assert.equal(mesh.groups[0].count, (fence.length - 1) * 12)
    assert.equal(mesh.groups[1].count, (fence.length - 1) * 12)
    for (const [i, [x, y]] of fence.entries()) {
      const front = []
      for (let j = 0; j < v.count; j++) {
        if (v.getX(j) === x && v.getY(j) === y) front.push(v.getZ(j))
      }
      assert.equal(Math.min(...front), 0)
      assert.ok(Math.abs(Math.max(...front) - (heights?.[i] ?? height)) < 1e-5)
    }
    // Both turf-facing panels and the top must face the cameras, and colors stay faithful.
    for (let i = 0; i < n.count; i += 16) {
      assert.ok(n.getY(i) < 0 && n.getY(i + 4) < 0)
      assert.ok(n.getZ(i + 8) > 0)
      assert.ok(Math.abs(col.getX(i) - expectedWall.r) < 1e-5)
      assert.ok(Math.abs(col.getY(i) - expectedWall.g) < 1e-5)
      assert.ok(Math.abs(col.getZ(i) - expectedWall.b) < 1e-5)
      assert.ok(Math.abs(col.getX(i + 4) - expectedRail.r) < 1e-5)
      assert.ok(Math.abs(col.getY(i + 4) - expectedRail.g) < 1e-5)
      assert.ok(Math.abs(col.getZ(i + 4) - expectedRail.b) < 1e-5)
    }
    // UVs advance continuously across curved wall segments so padding seams never bunch up.
    assert.ok(uv.getX(17) > uv.getX(1))
    assert.equal(uv.getX(16), uv.getX(1))
  }
})

test('bad fence profiles cannot silently change the displayed park', () => {
  const fence = [[-70, 70], [0, 120], [76, 76]]
  for (const heights of [[3, 4], [3, -1, 3], [3, null, 3], [3, 1e99, 3]])
    assert.throws(() => fenceGeometry({ fence, height: 3, heights }), /fence profile/)
})

test('procedural PBR field textures and fence materials use proper color spaces and non-glossy roughness', () => {
  const grain = groundGrainTexture()
  assert.equal(grain.colorSpace, T.NoColorSpace)
  assert.equal(grain.wrapS, T.RepeatWrapping)
  assert.equal(grain.wrapT, T.RepeatWrapping)
  assert.equal(grain.generateMipmaps, true)
  const grainStats = channelStats(grain)
  assert.ok(grainStats.min >= 128 && grainStats.max - grainStats.min > 60)

  const pad = wallPadTextures()
  assert.equal(pad.map.colorSpace, T.SRGBColorSpace)
  assert.equal(pad.bumpMap.colorSpace, T.NoColorSpace)
  assert.equal(pad.roughnessMap.colorSpace, T.NoColorSpace)
  const n = pad.map.image.width
  const seamIdx = 4 * (Math.floor(n / 2) * n)
  const centerIdx = 4 * (Math.floor(n / 2) * n + Math.floor(n / 4))
  assert.ok(pad.map.image.data[seamIdx] + 60 < pad.map.image.data[centerIdx])
  assert.ok(pad.bumpMap.image.data[seamIdx] + 100 < pad.bumpMap.image.data[centerIdx])
  assert.ok(pad.roughnessMap.image.data[seamIdx] > pad.roughnessMap.image.data[centerIdx])
  const padRough = channelStats(pad.roughnessMap)
  assert.ok(padRough.min >= 165 && padRough.max <= 255)

  const chalk = chalkTextures()
  assert.equal(chalk.map.colorSpace, T.SRGBColorSpace)
  assert.equal(chalk.bumpMap.colorSpace, T.NoColorSpace)
  assert.equal(chalk.roughnessMap.colorSpace, T.NoColorSpace)
  const chalkRough = channelStats(chalk.roughnessMap)
  assert.ok(chalkRough.min >= 225)

  const base = baseTextures()
  assert.equal(base.map.colorSpace, T.SRGBColorSpace)
  assert.equal(base.bumpMap.colorSpace, T.NoColorSpace)
  assert.equal(base.roughnessMap.colorSpace, T.NoColorSpace)
  const baseBump = channelStats(base.bumpMap)
  assert.ok(baseBump.max - baseBump.min > 80)

  const rubber = rubberGrainTexture()
  assert.equal(rubber.colorSpace, T.NoColorSpace)
  const rubberStats = channelStats(rubber)
  assert.ok(rubberStats.max - rubberStats.min > 40)

  const [wallMat, railMat] = fenceMaterials()
  for (const mat of [wallMat, railMat]) {
    assert.ok(mat instanceof T.MeshStandardMaterial)
    assert.equal(mat.vertexColors, true)
    assert.equal(mat.metalness, 0)
  }
  assert.equal(wallMat.roughness, 1)
  assert.ok(wallMat.map && wallMat.bumpMap && wallMat.roughnessMap)
  assert.ok(railMat.roughness >= 0.5 && railMat.roughness <= 0.8)
  assert.ok(railMat.bumpMap)
})

test('dirtMaps stays canvas-free in Node and fades smoothly to shared clay at the rim', () => {
  const srgbClay = { r: 0, g: 0, b: 0 }
  new T.Color(clay).getRGB(srgbClay, T.SRGBColorSpace)
  const r0 = Math.round(srgbClay.r * 255)
  const expectedRough = Math.round(clayRoughness * 255)
  for (const [kind, radius, rubber] of [
    ['home', 4, 0],
    ['mound', 2.7, 0.4],
    ['base', 3.9, 0],
  ]) {
    const maps = dirtMaps(kind, radius, rubber)
    assert.equal(maps.map.colorSpace, T.SRGBColorSpace)
    assert.equal(maps.bumpMap.colorSpace, T.NoColorSpace)
    assert.equal(maps.roughnessMap.colorSpace, T.NoColorSpace)
    const bumpStats = channelStats(maps.bumpMap)
    assert.ok(bumpStats.max - bumpStats.min > 40)
    const roughStats = channelStats(maps.roughnessMap)
    assert.ok(roughStats.min >= 175 && roughStats.max <= 255)
    // Corner pixel sits outside r2 >= 0.91 so albedo, bump, and roughness fade completely to shared rim values.
    assert.equal(maps.map.image.data[0], r0)
    assert.equal(maps.bumpMap.image.data[0], 128)
    assert.equal(maps.roughnessMap.image.data[0], expectedRough)
  }
})

function sampleTex(texture, u, v, data) {
  const w = texture.image.width
  const h = texture.image.height
  const px = Math.min(w - 1, Math.max(0, Math.floor(u * w)))
  const py = Math.min(h - 1, Math.max(0, Math.floor((texture.flipY ? 1 - v : v) * h)))
  const i = 4 * (py * w + px)
  return data[i]
}

test('dirtMaps aligns map, bumpMap, and roughnessMap vertically on the mound', () => {
  // Node fallback path: all three textures must share flipY and identical vertical correlation.
  const nodeMaps = dirtMaps('mound', 2.7, 0.4)
  assert.equal(nodeMaps.map.flipY, true)
  assert.equal(nodeMaps.bumpMap.flipY, true)
  assert.equal(nodeMaps.roughnessMap.flipY, true)
  for (const [u, v] of [[0.5, 0.62], [0.5, 0.25], [0.38, 0.45]]) {
    const baseAlbedo = sampleTex(nodeMaps.map, 0, 0, nodeMaps.map.image.data)
    const baseRough = sampleTex(nodeMaps.roughnessMap, 0, 0, nodeMaps.roughnessMap.image.data)
    const dAlbedo = sampleTex(nodeMaps.map, u, v, nodeMaps.map.image.data) - baseAlbedo
    const dBump = sampleTex(nodeMaps.bumpMap, u, v, nodeMaps.bumpMap.image.data) - 128
    const dRough = sampleTex(nodeMaps.roughnessMap, u, v, nodeMaps.roughnessMap.image.data) - baseRough
    assert.equal(Math.sign(dBump), Math.sign(dAlbedo))
    assert.equal(Math.sign(dRough), Math.sign(dAlbedo))
  }

  // Browser canvas path: paint an asymmetric dark rubber/wear band near +v (UV v ~ 0.65)
  // and bright dust near -v (UV v ~ 0.25) and confirm bump/roughness match map at those UVs.
  const prevDocument = globalThis.document
  let capturedPixels
  const baseClay = { r: 0, g: 0, b: 0 }
  new T.Color(clay).getRGB(baseClay, T.SRGBColorSpace)
  const r0 = Math.round(baseClay.r * 255)
  const g0 = Math.round(baseClay.g * 255)
  const b0 = Math.round(baseClay.b * 255)
  const noop = () => {}
  globalThis.document = {
    createElement() {
      const canvas = {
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
            rotate: noop,
            beginPath: noop,
            moveTo: noop,
            lineTo: noop,
            arc: noop,
            stroke: noop,
            fillRect: noop,
            createRadialGradient: () => ({ addColorStop: noop }),
            getImageData(_x, _y, w, h) {
              const data = new Uint8ClampedArray(4 * w * h)
              for (let y = 0; y < h; y++) {
                // Simulate top-half dark damp rubber strip (+y world, top rows) and bottom-half bright dry dust.
                const topDark = y < h * 0.42 && y > h * 0.25
                const bottomDust = y > h * 0.66 && y < h * 0.82
                const dr = topDark ? -65 : bottomDust ? 48 : 0
                for (let x = 0; x < w; x++) {
                  const i = 4 * (y * w + x)
                  data[i] = Math.min(255, Math.max(0, r0 + dr))
                  data[i + 1] = Math.min(255, Math.max(0, g0 + dr))
                  data[i + 2] = Math.min(255, Math.max(0, b0 + dr))
                  data[i + 3] = 255
                }
              }
              return { data }
            },
            putImageData(image) {
              capturedPixels = image.data
            },
          }
        },
      }
      return canvas
    },
  }
  try {
    const maps = dirtMaps('mound', 2.7, 0.4)
    assert.equal(maps.map.flipY, true)
    assert.equal(maps.bumpMap.flipY, true)
    assert.equal(maps.roughnessMap.flipY, true)
    assert.ok(capturedPixels)

    const topUv = 0.66 // top-half rubber band (row ~ 0.34 * h)
    const botUv = 0.26 // bottom-half bright dust (row ~ 0.74 * h)
    const topAlbedo = sampleTex(maps.map, 0.5, topUv, capturedPixels)
    const botAlbedo = sampleTex(maps.map, 0.5, botUv, capturedPixels)
    const topBump = sampleTex(maps.bumpMap, 0.5, topUv, maps.bumpMap.image.data)
    const botBump = sampleTex(maps.bumpMap, 0.5, botUv, maps.bumpMap.image.data)
    const topRough = sampleTex(maps.roughnessMap, 0.5, topUv, maps.roughnessMap.image.data)
    const botRough = sampleTex(maps.roughnessMap, 0.5, botUv, maps.roughnessMap.image.data)

    assert.ok(topAlbedo < botAlbedo, `expected top darker than bottom: ${topAlbedo} vs ${botAlbedo}`)
    assert.ok(topBump < 128 && botBump > 128, `expected recessed top & raised bottom bump: ${topBump} vs ${botBump}`)
    assert.ok(topRough < botRough, `expected smoother top & rougher bottom: ${topRough} vs ${botRough}`)
  } finally {
    if (prevDocument === undefined) delete globalThis.document
    else globalThis.document = prevDocument
  }
})



test('park lettering clears the centre sightline and stays below sloping rails', () => {
  const fence = Array.from({ length: 141 }, (_, i) => [i - 70, 120 - (i - 70) ** 2 / 200])
  const heights = fence.map(([x]) => 2 + x / 100)
  const signs = parkSigns({ name: 'Test Park', fence, heights })
  assert.equal(signs.length, 3)
  for (const { geometry } of signs) {
    const { position, uv, normal } = geometry.attributes
    assert.equal(uv.getX(0), 0)
    assert.equal(uv.getX(uv.count - 1), 1)
    for (let i = 0; i < position.count; i++) {
      const x = position.getX(i)
      assert.ok(Math.abs(x) > 29.9)
      assert.ok(position.getZ(i) < heights[Math.round(x) + 70] - 0.14)
      assert.ok(normal.getY(i) < 0)
    }
  }
  assert.equal(parkSigns({ fence, height: 3 }).length, 2)
})

test('each skyline has its own pair of local sponsors, with fictional signs for older parks', () => {
  const fence = Array.from({ length: 141 }, (_, i) => [i - 70, 110])
  const sponsors = id => parkSigns({ id, fence, height: 3 }).map(sign => sign.label)
  const fallback = sponsors(255)
  assert.deepEqual(sponsors(undefined), fallback)
  assert.deepEqual(sponsors(-1), fallback)
  const labels = new Set(fallback)
  for (let id = 0; id < skylineCities; id++) {
    const pair = sponsors(id)
    assert.equal(pair.length, 2)
    for (const label of pair) {
      assert.ok(label.trim() && !labels.has(label), label)
      labels.add(label)
    }
  }
})

test('the outer dirt arc meets both foul lines beyond the bags', () => {
  const base = 27.432
  for (const [rubber, dirt] of [[18.5166, 28.956], [18.1, 27], [19, 30]]) {
    const { angle } = infieldLayout({ base, rubber, dirt })
    for (const a of [angle, Math.PI - angle]) {
      const x = dirt * Math.cos(a)
      const y = rubber + dirt * Math.sin(a)
      assert.ok(Math.abs(Math.abs(x) - y) < 1e-9)
      assert.ok(Math.hypot(x, y) > base)
    }
  }
})

// Even-odd point-in-polygon test on [x, y] pairs.
function inside([x, y], outline) {
  let hit = false
  for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) {
    const [xi, yi] = outline[i]
    const [xj, yj] = outline[j]
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) hit = !hit
  }
  return hit
}

function segmentDistance([x, y], [ax, ay], [bx, by]) {
  const dx = bx - ax
  const dy = by - ay
  const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)))
  return Math.hypot(x - ax - t * dx, y - ay - t * dy)
}

// Along (u) and outside (v) each foul line, in metres from home.
function foulPoint(side, u, v) {
  return [side * (u + v) / Math.SQRT2, (u - v) / Math.SQRT2]
}

test('both coach boxes open toward the dugouts and only first has a running-lane stripe', () => {
  const foot = 0.3048
  const chalk = new T.Mesh(markings([[-67, 67], [78, 78]], 90 * foot))
  for (const side of [-1, 1]) {
    // Probe the rendered faces, including their winding on the mirrored side.
    function painted(along, foul) {
      const [x, y] = foulPoint(side, along * foot, foul * foot)
      const ray = new T.Raycaster(new T.Vector3(x, y, 1), new T.Vector3(0, 0, -1))
      return ray.intersectObject(chalk).length > 0
    }
    for (const u of [70, 80, 90]) {
      assert.ok(painted(u, 15))
      assert.equal(painted(u, 18), u !== 80)
    }
    assert.ok(!painted(80, 20))
    assert.ok(!painted(69, 15) && !painted(91, 15))
    assert.equal(painted(45, 1.5), side === 1)
    for (const u of [44, 46, 67, 89, 91]) {
      assert.equal(painted(u, 3), side === 1 && u > 45 && u < 90)
      assert.ok(!painted(u, -3))
    }
  }
})

test('the skin runs 3 ft into foul ground past first and third base out to the 95 ft arc', () => {
  const foot = 0.3048
  const base = 90 * foot
  for (const [rubber, dirt] of [[60.75 * foot, 95 * foot], [18.1, 27], [19, 30]]) {
    const p = { base, rubber, dirt }
    const { angle, foulAngle, pathHalf } = infieldLayout(p)
    assert.equal(pathHalf, 3 * foot)
    // The arc ends 3 ft outside each foul line, past where it crosses the line.
    assert.ok(foulAngle < angle)
    for (const a of [foulAngle, Math.PI - foulAngle]) {
      const x = dirt * Math.cos(a)
      const y = rubber + dirt * Math.sin(a)
      assert.ok(Math.abs((Math.abs(x) - y) / Math.SQRT2 - pathHalf) < 1e-9)
    }
    const outline = skinOutline(p)
    for (const [x, y] of outline) assert.ok(Math.hypot(x, y - rubber) <= dirt + 1e-9)
    // Where the arc crosses each foul line, measured along the line.
    const reach = Math.SQRT2 * dirt * Math.cos(angle)
    assert.ok(reach > base + 5 * foot)
    for (const side of [-1, 1]) {
      // Dirt on both sides of the chalk from home, past the bag, to the arc.
      for (let u = 2 * foot; u < reach - 1.5 * foot; u += 0.5) {
        assert.ok(inside(foulPoint(side, u, 1.5 * foot), outline), `foul side ${side} at ${u}`)
        assert.ok(inside(foulPoint(side, u, -0.5 * foot), outline), `fair side ${side} at ${u}`)
      }
      // Grass beyond the 3 ft strip and beyond the arc.
      for (let u = 2 * foot; u < reach; u += 0.5)
        assert.ok(!inside(foulPoint(side, u, 4 * foot), outline), `grass ${side} at ${u}`)
      assert.ok(!inside(foulPoint(side, reach + 2 * foot, 1.5 * foot), outline))
      assert.ok(!inside(foulPoint(side, reach + 2 * foot, -1.5 * foot), outline))
    }
  }
})

test('every park keeps the foul-ground skin well inside its foul walls', () => {
  for (const id of [...Array(30).keys(), 255]) {
    const { park } = exportReplay(1, null, id === 255 ? undefined : id)
    const outline = skinOutline(park)
    const { angle } = infieldLayout(park)
    const reach = Math.SQRT2 * park.dirt * Math.cos(angle)
    for (const side of [-1, 1])
      assert.ok(inside(foulPoint(side, park.base + 3, 0.45), outline), `${park.name} past the bag`)
    assert.ok(park.foulWalls.length)
    for (const point of outline) {
      for (const wall of park.foulWalls) {
        const gap = segmentDistance(point, wall.from, wall.to)
        assert.ok(gap > 5, `${park.name}: skin ${gap.toFixed(2)} m from a foul wall`)
      }
    }
    assert.ok(reach > park.base, park.name)
  }
})

test('the first-base grass starts two feet in and the other edges three feet in', () => {
  const foot = 0.3048
  const base = 90 * foot
  const layout = infieldLayout({ base, rubber: 60.75 * foot, dirt: 95 * foot })
  assert.equal(layout.firstBaseInset, 2 * foot)
  assert.equal(layout.pathHalf, 3 * foot)
  assert.equal(layout.grassStart, 3 * foot)
  assert.equal(layout.grassEnd, base - 3 * foot)
})

test('first and third base dirt cutouts stop at the chalk', () => {
  for (const side of [-1, 1]) {
    const rim = dirtRim(side * 19.4, 19.4, 3.96)
    assert.ok(rim.every(({ x, y }) => y >= Math.abs(x) - 1e-9))
    assert.ok(rim.some(({ x, y }) => y > Math.abs(x) + 3))
    for (const { x, y } of [rim[0], rim.at(-1)]) assert.ok(Math.abs(y - Math.abs(x)) < 1e-9)
  }
})

test('home plate keeps a full circle of dirt on both sides of the foul lines', () => {
  const center = 0.216
  const radius = 3.9624
  const rim = dirtRim(0, center, radius)
  for (const { x, y } of rim) assert.ok(Math.abs(Math.hypot(x, y - center) - radius) < 1e-9)
  for (const sign of [-1, 1]) {
    assert.ok(rim.some(p => sign * p.x > radius * 0.99))
    assert.ok(rim.some(p => sign * (p.y - center) > radius * 0.99))
  }
})
