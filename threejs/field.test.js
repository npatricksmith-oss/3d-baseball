import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import {
  baseGeometry,
  baseTextures,
  chalkTextures,
  fenceGeometry,
  fenceMaterials,
  groundGrainTexture,
  markings,
  rubberGrainTexture,
  wallPadTextures,
} from './field.js'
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
  const vertices = markings(poles).getAttribute('position')
  for (const [x, y] of poles) {
    const side = Math.sign(x)
    const end = []
    for (let i = 0; i < vertices.count; i++) {
      const u = vertices.getX(i),
        v = vertices.getY(i)
      if (side * u < 2) continue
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

