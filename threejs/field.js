import { frontage } from './frontage.js'
import { moundMesh } from './mound.js'
import * as T from 'three'
import { stands, standOutline } from './stands.js'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'
import { clay, clayRoughness, dirtMaps } from './dirt.js'
import { buildDugouts, dugoutSpecs, gateHalfWidth, STAIR_HEADROOM, PIT_DEEP } from './dugouts.js'

const HOME_CENTER_Y = 0.216
const WALL_PAD_WIDTH = 2.3
const WALL_TILE_WIDTH = WALL_PAD_WIDTH * 2
const WALL_PAD_HEIGHT = 2.3

function seededRandom(initialSeed) {
  let seed = initialSeed >>> 0
  return () => {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
    return seed / 0x100000000
  }
}

function clampByte(value, min = 0, max = 255) {
  return Math.min(max, Math.max(min, Math.round(value)))
}

function makeDataTexture(pixels, width, height, colorSpace = T.NoColorSpace, wrapS = T.RepeatWrapping, wrapT = T.RepeatWrapping) {
  const texture = new T.DataTexture(pixels, width, height, T.RGBAFormat)
  texture.colorSpace = colorSpace
  texture.magFilter = T.LinearFilter
  texture.minFilter = T.LinearMipmapLinearFilter
  texture.wrapS = wrapS
  texture.wrapT = wrapT
  texture.generateMipmaps = true
  texture.anisotropy = 4
  texture.needsUpdate = true
  return texture
}

function configureCanvasTexture(canvas, colorSpace, wrapS = T.ClampToEdgeWrapping, wrapT = T.ClampToEdgeWrapping) {
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = colorSpace
  map.wrapS = wrapS
  map.wrapT = wrapT
  map.anisotropy = 4
  return map
}

function stdMesh(parent, shape, materialOptions, x = 0, y = 0, z = 0) {
  const obj = new T.Mesh(shape, new T.MeshStandardMaterial(materialOptions))
  obj.position.set(x, y, z)
  parent.add(obj)
  return obj
}

export function mesh(parent, shape, color, x = 0, y = 0, z = 0) {
  const obj = new T.Mesh(shape, new T.MeshLambertMaterial({ color }))
  obj.position.set(x, y, z)
  parent.add(obj)
  return obj
}

function worldCtx(canvas) {
  const ctx = canvas.getContext('2d')
  // Texture spans 200 m, starting 30 m behind home.
  ctx.scale(canvas.width / 200, -canvas.height / 200)
  ctx.translate(100, -170)
  return ctx
}

// Create small seamless CanvasPatterns so grass blade mottling, clay grit, and
// warning-track cinder aggregate paint rapidly over the 200 m field canvas.
function makePatterns(ctx) {
  function tile(size, draw) {
    const c = document.createElement('canvas')
    c.width = c.height = size
    draw(c.getContext('2d'), size)
    return ctx.createPattern(c, 'repeat')
  }

  const grass = tile(256, (t, n) => {
    const rand = seededRandom(101)
    // Fine turf grain and mowing-axis blade streaks without cloudy polka-dots.
    for (let i = 0; i < 4200; i++) {
      const x = rand() * n
      const y = rand() * n
      const w = 3 + rand() * 7
      const h = 1 + rand() * 1.1
      t.fillStyle = rand() > 0.48 ? 'rgba(235, 255, 205, 0.085)' : 'rgba(14, 36, 14, 0.095)'
      t.fillRect(x, y, w, h)
    }
    for (let i = 0; i < 2400; i++) {
      const x = rand() * n
      const y = rand() * n
      t.fillStyle = rand() > 0.5 ? 'rgba(225, 252, 192, 0.08)' : 'rgba(18, 42, 18, 0.08)'
      t.fillRect(x, y, 1.4, 2 + rand() * 2)
    }
  })

  const grassBump = tile(256, (t, n) => {
    const rand = seededRandom(107)
    t.fillStyle = 'rgb(128,128,128)'
    t.fillRect(0, 0, n, n)
    for (let i = 0; i < 3800; i++) {
      const x = rand() * n
      const y = rand() * n
      const w = 2.5 + rand() * 6
      t.fillStyle = rand() > 0.5 ? 'rgba(192,192,192,0.22)' : 'rgba(68,68,68,0.22)'
      t.fillRect(x, y, w, 1.2)
    }
  })

  const skin = tile(256, (t, n) => {
    const rand = seededRandom(211)
    for (let i = 0; i < 260; i++) {
      const x = rand() * n
      const y = rand() * n
      const r = 3 + rand() * 10
      t.fillStyle = rand() > 0.48 ? 'rgba(234, 193, 141, 0.06)' : 'rgba(80, 47, 38, 0.06)'
      t.beginPath()
      t.arc(x, y, r, 0, Math.PI * 2)
      t.fill()
    }
    for (let i = 0; i < 2200; i++) {
      const x = rand() * n
      const y = rand() * n
      const s = 1 + rand() * 1.6
      t.fillStyle = rand() > 0.5 ? 'rgba(244, 210, 165, 0.14)' : 'rgba(76, 44, 34, 0.14)'
      t.fillRect(x, y, s, s)
    }
  })

  const skinBump = tile(256, (t, n) => {
    const rand = seededRandom(223)
    t.fillStyle = 'rgb(128,128,128)'
    t.fillRect(0, 0, n, n)
    for (let i = 0; i < 2400; i++) {
      const x = rand() * n
      const y = rand() * n
      const s = 1 + rand() * 1.8
      t.fillStyle = rand() > 0.5 ? 'rgba(188,188,188,0.24)' : 'rgba(68,68,68,0.24)'
      t.fillRect(x, y, s, s)
    }
  })

  const track = tile(256, (t, n) => {
    const rand = seededRandom(307)
    for (let i = 0; i < 4200; i++) {
      const x = rand() * n
      const y = rand() * n
      const s = 1 + rand() * 1.8
      t.fillStyle = rand() > 0.45 ? 'rgba(218, 162, 126, 0.24)' : 'rgba(62, 32, 22, 0.26)'
      t.fillRect(x, y, s, s)
    }
  })

  const trackBump = tile(256, (t, n) => {
    const rand = seededRandom(311)
    t.fillStyle = 'rgb(128,128,128)'
    t.fillRect(0, 0, n, n)
    for (let i = 0; i < 4200; i++) {
      const x = rand() * n
      const y = rand() * n
      const s = 1 + rand() * 1.9
      t.fillStyle = rand() > 0.5 ? 'rgba(222,222,222,0.3)' : 'rgba(42,42,42,0.3)'
      t.fillRect(x, y, s, s)
    }
  })

  return { grass, grassBump, skin, skinBump, track, trackBump }
}

// Match bb_physics::Field::dirt_at in fair ground. The 95 ft circle meets
// each foul line at x = ±y, so y² + (y - rubber)² = dirt².
//
// In foul ground the skin goes on past first and third base. The dirt
// strip 3 ft outside each foul line (the base path, and the running lane
// of OBR Appendix 1) continues out to the 95 ft arc, and the arc crosses
// the foul line to meet it. The strip edge is the line y = x - k with
// k = pathHalf · √2, so x² + (x - k - rubber)² = dirt².
export function infieldLayout({ base, rubber, dirt }) {
  const foot = 0.3048
  const pathHalf = 3 * foot
  const crossing = (k) => {
    const x = (k + rubber + Math.sqrt(2 * dirt ** 2 - (k + rubber) ** 2)) / 2
    return Math.atan2(x - k - rubber, x)
  }
  return {
    angle: crossing(0),
    foulAngle: crossing(pathHalf * Math.SQRT2),
    pathHalf,
    // Coordinates along the first and third base lines, starting at home.
    grassStart: 3 * foot,
    firstBaseInset: 2 * foot,
    grassEnd: base - 3 * foot,
  }
}

// The outer edge of the infield skin, counterclockwise from behind home.
// The foul-side edge runs 3 ft outside each foul line from behind home,
// past the bag, to the 95 ft arc. The arc closes the skin in the outfield.
export function skinOutline(p, steps = 96) {
  const { foulAngle, pathHalf } = infieldLayout(p)
  const outline = [[0, -pathHalf * Math.SQRT2]]
  for (let i = 0; i <= steps; i++) {
    const a = foulAngle + (Math.PI - 2 * foulAngle) * i / steps
    outline.push([p.dirt * Math.cos(a), p.rubber + p.dirt * Math.sin(a)])
  }
  return outline
}

// Use one outline for the turf paint, the ground opening and the detailed
// dirt mesh. At first and third the diameter lies on the foul line.
export function dirtRim(x, y, r) {
  const start = x > 0 ? 8 : x < 0 ? 56 : 0
  const count = x === 0 ? 64 : 33
  const rim = []
  for (let i = 0; i < count; i++) {
    const angle = (start + i) * Math.PI / 32
    rim.push(new T.Vector2(x + r * Math.cos(angle), y + r * Math.sin(angle)))
  }
  return rim
}

function turfTextures(p) {
  if (typeof document === 'undefined') return { map: null, bumpMap: null, roughnessMap: null }
  const mapCanvas = document.createElement('canvas')
  mapCanvas.width = mapCanvas.height = 2048
  const roughCanvas = document.createElement('canvas')
  roughCanvas.width = roughCanvas.height = 1024
  const bumpCanvas = document.createElement('canvas')
  bumpCanvas.width = bumpCanvas.height = 1024

  const ctx = worldCtx(mapCanvas)
  const rctx = worldCtx(roughCanvas)
  const bctx = worldCtx(bumpCanvas)
  const patterns = makePatterns(ctx)
  const rand = seededRandom(577)

  const dirt = clay
  const clayRough = `rgb(${clampByte(clayRoughness * 255)},${clampByte(clayRoughness * 255)},${clampByte(clayRoughness * 255)})`
  const darkStripe = '#386d36'
  const lightStripe = '#539149'
  const darkStripeRough = 'rgb(244,244,244)'
  const lightStripeRough = 'rgb(192,192,192)'

  function patchPath(c, x, y, r) {
    c.beginPath()
    for (const point of dirtRim(x, y, r)) c.lineTo(point.x, point.y)
    c.closePath()
  }

  function fillPatch(c, x, y, r, color) {
    c.fillStyle = color
    patchPath(c, x, y, r)
    c.fill()
  }

  function stripe(c, evenColor, oddColor, withTracks = false) {
    for (let i = -15; i < 25; i++) {
      const y = i * 8
      c.fillStyle = i % 2 ? evenColor : oddColor
      c.fillRect(-100, y, 200, 8)
      if (withTracks) {
        // Subtle mower deck edge and roller sheen variation across each pass.
        c.fillStyle = i % 2 ? 'rgba(18, 42, 16, 0.13)' : 'rgba(220, 248, 180, 0.09)'
        c.fillRect(-100, y + 0.12, 200, 0.42)
        c.fillRect(-100, y + 7.46, 200, 0.42)
        c.fillStyle = i % 2 ? 'rgba(210, 240, 170, 0.05)' : 'rgba(20, 44, 18, 0.05)'
        c.fillRect(-100, y + 2.2, 200, 3.6)
      }
    }
  }

  // Base mowing stripes in albedo, paired with directional sheen in roughness
  // (blades leaning away scatter matte ~0.96; leaning toward sheen ~0.75).
  stripe(ctx, darkStripe, lightStripe, true)
  stripe(rctx, darkStripeRough, lightStripeRough)
  bctx.fillStyle = 'rgb(128,128,128)'
  bctx.fillRect(-100, -30, 200, 200)
  stripe(bctx, 'rgb(110,110,110)', 'rgb(146,146,146)')

  // Second lighter cross-mowing pass gives broadcast turf its woven diamond sheen.
  for (const [c, a, b, alpha] of [
    [ctx, darkStripe, lightStripe, 0.3],
    [rctx, darkStripeRough, lightStripeRough, 0.34],
    [bctx, 'rgb(114,114,114)', 'rgb(142,142,142)', 0.28],
  ]) {
    c.save()
    c.translate(0, 23)
    c.rotate(0.56)
    c.globalAlpha = alpha
    stripe(c, a, b, false)
    c.restore()
  }

  // Very subtle broad sunlit/shaded turf tone shifts keep the outfield organic without blotches.
  for (let i = 0; i < 24; i++) {
    const x = (rand() * 2 - 1) * 90
    const y = rand() * 145
    const rx = 14 + rand() * 22
    const ry = 10 + rand() * 18
    const light = rand() > 0.5
    ctx.save()
    ctx.translate(x, y)
    ctx.rotate(rand() * Math.PI)
    ctx.scale(rx, ry)
    const g = ctx.createRadialGradient(0, 0, 0, 0, 0, 1)
    g.addColorStop(0, light ? 'rgba(130, 178, 86, 0.032)' : 'rgba(24, 54, 24, 0.035)')
    g.addColorStop(1, 'rgba(0,0,0,0)')
    ctx.fillStyle = g
    ctx.fillRect(-1, -1, 2, 2)
    ctx.restore()
  }

  // Stamp tiled grass blade grain across albedo and bump (pattern scaled in metres).
  function stampPattern(c, pattern, meterSize, alpha) {
    c.save()
    c.globalAlpha = alpha
    c.scale(meterSize / 256, meterSize / 256)
    c.fillStyle = pattern
    c.fillRect((-100 * 256) / meterSize, (-30 * 256) / meterSize, (200 * 256) / meterSize, (200 * 256) / meterSize)
    c.restore()
  }
  stampPattern(ctx, patterns.grass, 9, 0.95)
  stampPattern(bctx, patterns.grassBump, 8, 0.68)

  const d = p.base / Math.SQRT2
  const { grassStart, firstBaseInset, grassEnd } = infieldLayout(p)

  const skin = skinOutline(p)
  function skinPath(c) {
    c.beginPath()
    for (const [x, y] of skin) c.lineTo(x, y)
    c.closePath()
  }

  function turfLipStroke(c, x, y, r, mode = 'map') {
    c.save()
    patchPath(c, x, y, r + (mode === 'bump' ? 0.10 : 0.09))
    c.strokeStyle = mode === 'bump' ? 'rgb(170,170,170)' : 'rgba(26, 50, 24, 0.4)'
    c.lineWidth = mode === 'bump' ? 0.2 : 0.18
    c.stroke()
    c.restore()
  }

  // Outer cut-turf lips for the infield skin and the grass-facing arcs of home and the bases.
  // Drawing home/base lips before filling skinPath keeps dirt-to-dirt borders completely clean.
  ctx.save()
  skinPath(ctx)
  ctx.strokeStyle = 'rgba(26, 48, 24, 0.56)'
  ctx.lineWidth = 0.72
  ctx.stroke()
  ctx.restore()
  bctx.save()
  skinPath(bctx)
  bctx.strokeStyle = 'rgb(176,176,176)'
  bctx.lineWidth = 0.85
  bctx.stroke()
  bctx.restore()
  for (const x of [-d, d]) {
    turfLipStroke(ctx, x, d, p.cut, 'map')
    turfLipStroke(bctx, x, d, p.cut, 'bump')
  }
  turfLipStroke(ctx, 0, 2 * d, p.cut, 'map')
  turfLipStroke(bctx, 0, 2 * d, p.cut, 'bump')
  turfLipStroke(ctx, 0, HOME_CENTER_Y, p.homeRadius, 'map')
  turfLipStroke(bctx, 0, HOME_CENTER_Y, p.homeRadius, 'bump')

  // Fill infield skin across albedo, roughness, and bump.
  for (const [c, fill] of [
    [ctx, dirt],
    [rctx, clayRough],
    [bctx, 'rgb(128,128,128)'],
  ]) {
    skinPath(c)
    c.fillStyle = fill
    c.fill()
  }

  // Detail strictly inside the infield skin: isotropic soil grit, moisture
  // variation, subtle worn basepaths, and ready-position infielder scuff spots.
  function decorateSkin(c, mode) {
    c.save()
    skinPath(c)
    c.clip()
    if (mode === 'map') {
      stampPattern(c, patterns.skin, 12, 0.85)
    } else if (mode === 'bump') {
      stampPattern(c, patterns.skinBump, 8, 0.68)
    }

    // Moisture/loam blotches: damp darker clay is smoother, dry dusty patches rougher.
    const skinRand = seededRandom(709)
    for (let i = 0; i < 42; i++) {
      const x = (skinRand() * 2 - 1) * p.dirt * 0.95
      const y = skinRand() * (p.rubber + p.dirt)
      const rx = 1.6 + skinRand() * 4.8
      const ry = 1.2 + skinRand() * 3.4
      const damp = skinRand() > 0.48
      c.save()
      c.translate(x, y)
      c.rotate(skinRand() * Math.PI)
      c.scale(rx, ry)
      const g = c.createRadialGradient(0, 0, 0, 0, 0, 1)
      if (mode === 'map') {
        g.addColorStop(0, damp ? 'rgba(92, 54, 38, 0.14)' : 'rgba(228, 182, 132, 0.14)')
      } else if (mode === 'rough') {
        g.addColorStop(0, damp ? 'rgba(182,182,182,0.35)' : 'rgba(246,246,246,0.32)')
      } else {
        g.addColorStop(0, damp ? 'rgba(104,104,104,0.2)' : 'rgba(154,154,154,0.2)')
      }
      g.addColorStop(1, 'rgba(0,0,0,0)')
      c.fillStyle = g
      c.fillRect(-1, -1, 2, 2)
      c.restore()
    }

    // Subtle worn basepaths between home and all three bags.
    c.beginPath()
    c.moveTo(0, 0.2)
    c.lineTo(d, d)
    c.lineTo(0, 2 * d)
    c.lineTo(-d, d)
    c.closePath()
    c.lineJoin = 'round'
    c.lineWidth = 1.7
    if (mode === 'map') c.strokeStyle = 'rgba(232, 186, 134, 0.15)'
    else if (mode === 'rough') c.strokeStyle = 'rgba(240, 240, 240, 0.24)'
    else c.strokeStyle = 'rgba(104, 104, 104, 0.26)'
    c.stroke()

    // Infielder ready-position dirt wear spots just inside the outfield arc.
    for (const [wx, wy] of [
      [-16.2, 21.5],
      [-7.2, 34.5],
      [7.2, 34.5],
      [16.2, 21.5],
    ]) {
      c.save()
      c.translate(wx, wy)
      c.scale(2.8, 1.9)
      const g = c.createRadialGradient(0, 0, 0, 0, 0, 1)
      if (mode === 'map') g.addColorStop(0, 'rgba(84, 50, 36, 0.18)')
      else if (mode === 'rough') g.addColorStop(0, 'rgba(196,196,196,0.3)')
      else g.addColorStop(0, 'rgba(96,96,96,0.28)')
      g.addColorStop(1, 'rgba(0,0,0,0)')
      c.fillStyle = g
      c.fillRect(-1, -1, 2, 2)
      c.restore()
    }

    // Subtle crisp dark seam right inside the skin edge where dirt meets grass.
    skinPath(c)
    if (mode === 'map') c.strokeStyle = 'rgba(68, 40, 28, 0.32)'
    else if (mode === 'rough') c.strokeStyle = 'rgba(202,202,202,0.3)'
    else c.strokeStyle = 'rgba(72,72,72,0.45)'
    c.lineWidth = 0.52
    c.stroke()
    c.restore()
  }
  decorateSkin(ctx, 'map')
  decorateSkin(rctx, 'rough')
  decorateSkin(bctx, 'bump')

  // Infield grass diamond with tighter checkerboard stripes and crisp edge lip.
  function diamondPath(c) {
    c.save()
    c.rotate(Math.PI / 4)
    c.beginPath()
    c.rect(grassStart, firstBaseInset, grassEnd - grassStart, grassEnd - firstBaseInset)
    c.restore()
  }
  diamondPath(ctx)
  ctx.strokeStyle = 'rgba(66, 38, 26, 0.38)'
  ctx.lineWidth = 0.55
  ctx.stroke()
  diamondPath(bctx)
  bctx.strokeStyle = 'rgb(74,74,74)'
  bctx.lineWidth = 0.65
  bctx.stroke()

  for (const [c, a, b, mode] of [
    [ctx, darkStripe, lightStripe, 'map'],
    [rctx, darkStripeRough, lightStripeRough, 'rough'],
    [bctx, 'rgb(110,110,110)', 'rgb(146,146,146)', 'bump'],
  ]) {
    c.save()
    diamondPath(c)
    c.clip()
    stripe(c, a, b, mode === 'map')
    c.save()
    c.translate(0, d)
    c.rotate(Math.PI / 2)
    c.translate(0, -d)
    c.globalAlpha = 0.32
    stripe(c, a, b, false)
    c.restore()
    if (mode === 'map') {
      stampPattern(c, patterns.grass, 8, 0.9)
      for (const x of [-d, d]) turfLipStroke(c, x, d, p.cut, 'map')
      turfLipStroke(c, 0, 2 * d, p.cut, 'map')
      turfLipStroke(c, 0, p.mound, p.moundRadius, 'map')
      diamondPath(c)
      c.strokeStyle = 'rgba(26, 50, 24, 0.48)'
      c.lineWidth = 0.45
      c.stroke()
    } else if (mode === 'bump') {
      stampPattern(c, patterns.grassBump, 8, 0.6)
      for (const x of [-d, d]) turfLipStroke(c, x, d, p.cut, 'bump')
      turfLipStroke(c, 0, 2 * d, p.cut, 'bump')
      turfLipStroke(c, 0, p.mound, p.moundRadius, 'bump')
      diamondPath(c)
      c.strokeStyle = 'rgb(174,174,174)'
      c.lineWidth = 0.45
      c.stroke()
    }
    c.restore()
  }

  // Match the clay at the edge of each detailed patch.
  function cutPatch(x, y, r) {
    fillPatch(ctx, x, y, r, dirt)
    fillPatch(rctx, x, y, r, clayRough)
    fillPatch(bctx, x, y, r, 'rgb(128,128,128)')
  }
  for (const x of [-d, d]) cutPatch(x, d, p.cut)
  cutPatch(0, 2 * d, p.cut)
  cutPatch(0, HOME_CENTER_Y, p.homeRadius)
  cutPatch(0, p.mound, p.moundRadius)

  // Warning track: coarse crushed cinder with curved roller lanes & grass edge lip.
  function fencePath(c) {
    c.beginPath()
    for (const [i, [x, y]] of p.fence.entries()) {
      if (i === 0) c.moveTo(x, y)
      else c.lineTo(x, y)
    }
  }
  ctx.save()
  ctx.lineCap = 'round'
  ctx.lineJoin = 'round'
  fencePath(ctx)
  ctx.strokeStyle = 'rgba(26, 48, 24, 0.4)'
  ctx.lineWidth = 9.6
  ctx.stroke()
  fencePath(ctx)
  ctx.strokeStyle = '#94593f'
  ctx.lineWidth = 9
  ctx.stroke()
  fencePath(ctx)
  // Match aggregate scale in color and relief. CanvasPattern otherwise
  // interprets a single grit texel as a full metre in field coordinates.
  for (const pattern of [patterns.track, patterns.trackBump]) {
    pattern.setTransform(new DOMMatrix().scale(.065))
  }
  ctx.strokeStyle = patterns.track
  ctx.lineWidth = 8.9
  ctx.stroke()
  // Subtle roller/rake lanes following the fence arc.
  for (const [width, color] of [
    [6.6, 'rgba(232, 180, 140, 0.08)'],
    [4.4, 'rgba(68, 36, 24, 0.09)'],
    [2.1, 'rgba(232, 180, 140, 0.07)'],
  ]) {
    fencePath(ctx)
    ctx.strokeStyle = color
    ctx.lineWidth = width
    ctx.stroke()
  }
  ctx.restore()

  rctx.save()
  rctx.lineCap = 'round'
  rctx.lineJoin = 'round'
  fencePath(rctx)
  rctx.strokeStyle = 'rgb(245,245,245)'
  rctx.lineWidth = 9.1
  rctx.stroke()
  rctx.restore()

  bctx.save()
  bctx.lineCap = 'round'
  bctx.lineJoin = 'round'
  fencePath(bctx)
  bctx.strokeStyle = 'rgb(174,174,174)'
  bctx.lineWidth = 9.6
  bctx.stroke()
  fencePath(bctx)
  bctx.strokeStyle = 'rgb(120,120,120)'
  bctx.lineWidth = 9
  bctx.stroke()
  fencePath(bctx)
  bctx.strokeStyle = patterns.trackBump
  bctx.lineWidth = 8.8
  bctx.stroke()
  bctx.restore()

  // A ten-foot foul apron meets the existing outfield cinders at the poles.
  // The turf texture is in metres. The wall follows the centre of each
  // stroke, so half its width is visible from the field. Chalk draws later.
  if (p.foulWalls?.length) {
    function apron(c, layers) {
      c.save()
      c.lineJoin = 'round'
      c.beginPath()
      c.moveTo(...p.foulWalls[0].from)
      for (const w of p.foulWalls) c.lineTo(...w.to)
      for (const [width, fill] of layers) {
        c.strokeStyle = fill
        c.lineWidth = 2 * width
        c.stroke()
      }
      c.restore()
    }
    apron(ctx, [[3.14, 'rgba(29,44,25,.48)'], [3.048, new T.Color(frontage(p).clay).getStyle()],
      [3.04, patterns.track], [1.72, 'rgba(245,184,126,.09)'], [.45, 'rgba(65,32,20,.17)']])
    apron(rctx, [[3.05, '#ededed']])
    apron(bctx, [[3.14, '#969696'], [3.04, patterns.trackBump]])
  }

  return {
    map: configureCanvasTexture(mapCanvas, T.SRGBColorSpace),
    roughnessMap: configureCanvasTexture(roughCanvas, T.NoColorSpace),
    bumpMap: configureCanvasTexture(bumpCanvas, T.NoColorSpace),
  }
}

// The chalk should stay crisp right down to a shoe. Draw all
// markings together as geometry so their width stays independent of the map.
export function markings(poles, base) {
  const foot = 0.3048
  const halfWidth = 0.055
  const shapes = []
  function polygon(points) {
    shapes.push(new T.Shape(points.map(([x, y]) => new T.Vector2(x, y))))
  }
  function line(x, y, endX, endY) {
    const dx = endX - x,
      dy = endY - y
    const scale = halfWidth / Math.hypot(dx, dy)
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
    // Along the line from home, then perpendicular into foul ground.
    const point = (along, foul) => [side * (along + foul) / Math.SQRT2, (along - foul) / Math.SQRT2]
    // OBR Appendix 1. Leave the dugout side open and butt the short
    // strokes against the long one so the corners don't overlap.
    const start = base - 20 * foot
    const front = 15 * foot
    line(...point(start - halfWidth, front), ...point(base + halfWidth, front))
    for (const end of [start, base])
      line(...point(end, front + halfWidth), ...point(end, front + 5 * foot))

    if (side === 1) {
      // Only the outer stripe is chalked. The lane also includes fair dirt.
      const mid = base / 2
      const stripe = 3 * foot
      line(...point(mid - halfWidth, stripe), ...point(base, stripe))
      line(...point(mid, halfWidth), ...point(mid, stripe - halfWidth))
    }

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

// Beveled rubber home plate cap sitting flush over the chalk plate footprint.
function homePlateGeometry() {
  const shape = new T.Shape([
    new T.Vector2(0, 0),
    new T.Vector2(0.216, 0.216),
    new T.Vector2(0.216, 0.432),
    new T.Vector2(-0.216, 0.432),
    new T.Vector2(-0.216, 0.216),
  ])
  return new T.ExtrudeGeometry(shape, {
    depth: 0.004,
    bevelEnabled: true,
    bevelThickness: 0.002,
    bevelSize: 0.004,
    bevelSegments: 1,
  })
}

// Pure DataTexture generators (safe in Node headless tests and fast at startup).
export function groundGrainTexture() {
  const n = 512
  const pixels = new Uint8Array(4 * n * n)
  const rand = seededRandom(13)
  const twoPi = Math.PI * 2
  for (let y = 0; y < n; y++) {
    const ty = (twoPi * y) / n
    for (let x = 0; x < n; x++) {
      const tx = (twoPi * x) / n
      // Periodic fine grain and subtle mowing texture without cloudy patches.
      const broad = Math.sin(tx * 2 + Math.cos(ty * 2)) * Math.cos(ty * 3 - tx)
      const clump = Math.sin(tx * 7 + ty * 5) * 0.6 + Math.cos(tx * 11 - ty * 9) * 0.4
      const rake = Math.cos(ty * 17 + tx * 3)
      const fine = (rand() + rand() - 1) * 40
      const value = clampByte(218 + broad * 5 + clump * 6 + rake * 10 + fine, 152, 255)
      const i = 4 * (y * n + x)
      pixels[i] = pixels[i + 1] = pixels[i + 2] = value
      pixels[i + 3] = 255
    }
  }
  const texture = makeDataTexture(pixels, n, n, T.NoColorSpace)
  texture.repeat.set(25, 25)
  return texture
}

// Two side-by-side vinyl wall cushions per tile so adjacent pads vary subtly.
export function wallPadTextures() {
  const n = 512
  const albedo = new Uint8Array(4 * n * n)
  const bump = new Uint8Array(4 * n * n)
  const rough = new Uint8Array(4 * n * n)
  const rand = seededRandom(887)
  for (let y = 0; y < n; y++) {
    const v = y / n
    // Distance from horizontal pad joint (0 and 1).
    const dyEdge = Math.min(v, 1 - v)
    const hBevel = T.MathUtils.smoothstep(dyEdge, 0.008, 0.055)
    const hGroove = T.MathUtils.smoothstep(dyEdge, 0.0, 0.016)
    const hWelt = Math.exp(-(((dyEdge - 0.032) / 0.008) ** 2))
    for (let x = 0; x < n; x++) {
      const u = x / n
      const panel = u < 0.5 ? 0 : 1
      const localU = (u * 2) % 1
      const dxEdge = Math.min(localU, 1 - localU)
      const vBevel = T.MathUtils.smoothstep(dxEdge, 0.008, 0.075)
      const vGroove = T.MathUtils.smoothstep(dxEdge, 0.0, 0.018)
      const vWelt = Math.exp(-(((dxEdge - 0.04) / 0.01) ** 2))

      const bevel = Math.min(hBevel, vBevel)
      const groove = Math.min(hGroove, vGroove)
      const welt = Math.max(hWelt, vWelt)
      const crown = Math.sin(localU * Math.PI) * Math.sin(v * Math.PI)
      // Gentle vinyl grain & vertical weathering keeps cushions rich up close and wide.
      const grain = (rand() - 0.5) * 14 + Math.sin(u * Math.PI * 64) * Math.sin(v * Math.PI * 64) * 3
      const panelTint = panel === 0 ? 1.0 : 0.96
      const wear = Math.sin(v * Math.PI * 3 + panel * 1.9) * 4 + (1 - v) * -10
      const baseAlbedo = (118 + 124 * groove + 18 * crown + wear + grain * 0.6) * panelTint
      const a = clampByte(baseAlbedo, 92, 255)

      const height = 22 + 190 * bevel + 22 * crown + 12 * welt + grain * 0.9
      const b = clampByte(height, 10, 255)

      // Cushioned vinyl reads satin-matte (~0.70–0.80); seams and scuffs stay matte (~0.94).
      const rv = clampByte(242 - 62 * bevel - 10 * crown + (1 - v) * 10 + grain * 0.5, 168, 250)

      const i = 4 * (y * n + x)
      albedo[i] = albedo[i + 1] = albedo[i + 2] = a
      albedo[i + 3] = 255
      bump[i] = bump[i + 1] = bump[i + 2] = b
      bump[i + 3] = 255
      rough[i] = rough[i + 1] = rough[i + 2] = rv
      rough[i + 3] = 255
    }
  }
  return {
    map: makeDataTexture(albedo, n, n, T.SRGBColorSpace),
    bumpMap: makeDataTexture(bump, n, n, T.NoColorSpace),
    roughnessMap: makeDataTexture(rough, n, n, T.NoColorSpace),
  }
}

export function rubberGrainTexture() {
  const n = 128
  const pixels = new Uint8Array(4 * n * n)
  const rand = seededRandom(349)
  const twoPi = Math.PI * 2
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const dimple = Math.sin((twoPi * x * 12) / n) * Math.sin((twoPi * y * 12) / n)
      const val = clampByte(128 + dimple * 24 + (rand() - 0.5) * 48, 32, 224)
      const i = 4 * (y * n + x)
      pixels[i] = pixels[i + 1] = pixels[i + 2] = val
      pixels[i + 3] = 255
    }
  }
  return makeDataTexture(pixels, n, n, T.NoColorSpace)
}

export function chalkTextures() {
  const n = 256
  const albedo = new Uint8Array(4 * n * n)
  const bump = new Uint8Array(4 * n * n)
  const rough = new Uint8Array(4 * n * n)
  const rand = seededRandom(619)
  const twoPi = Math.PI * 2
  for (let y = 0; y < n; y++) {
    const ty = (twoPi * y) / n
    for (let x = 0; x < n; x++) {
      const tx = (twoPi * x) / n
      const patch = Math.sin(tx * 3 + Math.cos(ty * 2)) * Math.cos(ty * 4 - tx)
      const dust = rand()
      const grit = (rand() - 0.5) * 28
      // Tiny clay specks peeking through dusty chalk keep lines grounded in dirt.
      const claySpeck = dust > 0.945 ? 1 : 0
      const i = 4 * (y * n + x)
      const tone = 240 + patch * 10 + grit * 0.45
      albedo[i] = clampByte(claySpeck ? 196 : tone, 175, 255)
      albedo[i + 1] = clampByte(claySpeck ? 158 : tone - 2, 140, 255)
      albedo[i + 2] = clampByte(claySpeck ? 132 : tone - 7, 118, 250)
      albedo[i + 3] = 255
      const b = clampByte(132 + patch * 18 + grit * 1.6 - claySpeck * 28, 30, 240)
      bump[i] = bump[i + 1] = bump[i + 2] = b
      bump[i + 3] = 255
      const rv = clampByte(242 + patch * 6 + (rand() - 0.5) * 14, 228, 255)
      rough[i] = rough[i + 1] = rough[i + 2] = rv
      rough[i + 3] = 255
    }
  }
  const map = makeDataTexture(albedo, n, n, T.SRGBColorSpace)
  const bumpMap = makeDataTexture(bump, n, n, T.NoColorSpace)
  const roughnessMap = makeDataTexture(rough, n, n, T.NoColorSpace)
  for (const tex of [map, bumpMap, roughnessMap]) tex.repeat.set(1.6, 1.6)
  return { map, bumpMap, roughnessMap }
}

export function baseTextures() {
  const n = 256
  const albedo = new Uint8Array(4 * n * n)
  const bump = new Uint8Array(4 * n * n)
  const rough = new Uint8Array(4 * n * n)
  const rand = seededRandom(433)
  const twoPi = Math.PI * 2
  for (let y = 0; y < n; y++) {
    const v = y / n
    const dy = Math.min(v, 1 - v)
    for (let x = 0; x < n; x++) {
      const u = x / n
      const dx = Math.min(u, 1 - u)
      const edge = Math.min(dx, dy)
      // Molded diamond-grip pebble texture plus subtle stitched seam border.
      const pebble = Math.sin(twoPi * (u + v) * 20) * Math.sin(twoPi * (u - v) * 20)
      const stitch = Math.exp(-(((edge - 0.08) / 0.012) ** 2)) * (Math.sin(twoPi * (u + v) * 28) > 0.2 ? 1 : 0)
      const scuff = Math.sin(u * twoPi * 3 + Math.cos(v * twoPi * 4)) * Math.cos(v * twoPi * 2)
      const grain = (rand() - 0.5) * 16
      const a = clampByte(242 + pebble * 7 + scuff * 9 + grain * 0.5 - stitch * 28, 185, 255)
      const b = clampByte(132 + pebble * 42 + scuff * 10 + grain - stitch * 55, 20, 245)
      const rv = clampByte(202 - pebble * 18 + scuff * 12 + stitch * 26 + grain * 0.4, 170, 242)
      const i = 4 * (y * n + x)
      albedo[i] = albedo[i + 1] = albedo[i + 2] = a
      albedo[i + 3] = 255
      bump[i] = bump[i + 1] = bump[i + 2] = b
      bump[i + 3] = 255
      rough[i] = rough[i + 1] = rough[i + 2] = rv
      rough[i + 3] = 255
    }
  }
  return {
    map: makeDataTexture(albedo, n, n, T.SRGBColorSpace),
    bumpMap: makeDataTexture(bump, n, n, T.NoColorSpace),
    roughnessMap: makeDataTexture(rough, n, n, T.NoColorSpace),
  }
}

export function fenceMaterials() {
  const pad = wallPadTextures()
  const railBump = rubberGrainTexture()
  const wallMat = new T.MeshStandardMaterial({
    color: 'white',
    vertexColors: true,
    map: pad.map,
    bumpMap: pad.bumpMap,
    bumpScale: 0.55,
    roughnessMap: pad.roughnessMap,
    roughness: 1.0,
    metalness: 0.0,
  })
  const railMat = new T.MeshStandardMaterial({
    color: 'white',
    vertexColors: true,
    bumpMap: railBump,
    bumpScale: 0.14,
    roughness: 0.62,
    metalness: 0.0,
  })
  return [wallMat, railMat]
}

// Invented sponsors rooted in the neighbourhoods and landmarks in
// docs/research/city-skylines. Same park ID order as skyline.js.
const localSponsors = [
  ['Back Bay Bakes', 'Fenway Press'], // Boston
  ['Harlem River Ink', 'Bronx Bagels'], // New York Skyliners
  ['Toronto Island Ice', 'Spadina Tea'], // Toronto
  ['Locust Point Rope', 'Patapsco Crab'], // Baltimore
  ['Davis Isles Sail', 'Ybor Roast'], // Tampa
  ['Bridgeport Iron', 'South Side Pie'], // Chicago Smokestacks
  ['Cuyahoga Steel', 'Erie Perch'], // Cleveland
  ['Motor City Gear', 'Elmwood Ink'], // Detroit
  ['KC Stockyard BBQ', 'Kaw River Hay'], // Kansas City
  ['North Loop Flour', 'Mill City Rye'], // Minneapolis
  ['Anaheim Citrus', 'Santa Ana Ice'], // Anaheim
  ['EaDo Freight', 'Bayou City Gas'], // Houston
  ['Trinity Groves Co.', 'Dallas Denim'], // Dallas
  ['SoDo Coffee', 'Puget Sails'], // Seattle
  ['Jack London Wharf', 'East Bay Oak'], // Oakland
  ['Broad St. Pretzels', 'Philly Hoagies'], // Philadelphia
  ['Red Hook Cargo', 'Brooklyn Rye'], // New York Empires
  ['Grant Park Peaches', 'ATL Rail'], // Atlanta
  ['Anacostia Oars', 'Potomac Ink'], // Washington
  ['Little Havana Café', 'Biscayne Dive'], // Miami
  ['Lincoln Park Pies', 'North Ave Sail'], // Chicago Gales
  ['Queen City Chili', 'Ohio River Tow'], // Cincinnati
  ['Allegheny Iron', 'Steel City Ink'], // Pittsburgh
  ['Soulard Spice', 'Arch City Brick'], // St. Louis
  ['Bay View Curds', 'MKE Malt'], // Milwaukee
  ['Bunker Hill Film', 'LA Sunset Ink'], // Los Angeles
  ['Camelback Citrus', 'Papago Clay'], // Phoenix
  ['Five Points Jazz', 'Mile High Ski'], // Denver
  ['San Diego Sails', 'Coronado Surf'], // San Diego
  ['China Basin Boats', 'SF Fog Roast'], // San Francisco
]

// Follow the recorded curve and leave the middle 60 metres unlettered.
export function parkSigns({ id, name, fence, heights, height }) {
  const [leftSponsor, rightSponsor] = (Number.isInteger(id) && localSponsors[id]) ||
    ['Foxglove Mill', 'Pine & Post']
  const signs = []
  for (const [left, right, label, color] of [
    [-57, -44, leftSponsor, '#823426'],
    [30, 49, name, '#143449'],
    [52, 63, rightSponsor, '#225343'],
  ]) {
    if (!label) continue
    const points = fence.map(([x, y], i) => ({ x, y, z: heights?.[i] ?? height }))
      .filter(({ x }) => x >= left && x <= right)
    if (points.length < 2) continue
    const top = Math.min(2.45, ...points.map(p => p.z - 0.3))
    if (top < 1) continue
    const positions = [], uv = [], indices = []
    let length = 0
    for (const [i, { x, y }] of points.entries()) {
      if (i) {
        length += Math.hypot(x - points[i - 1].x, y - points[i - 1].y)
        const j = 2 * i
        indices.push(j - 2, j, j + 1, j - 2, j + 1, j - 1)
      }
      // Offset the paint slightly toward home to avoid flickering on the pads.
      const k = 1 - 0.025 / Math.hypot(x, y)
      positions.push(x * k, y * k, 0.4, x * k, y * k, top)
      uv.push(length, 0, length, 1)
    }
    for (let i = 0; i < uv.length; i += 2) uv[i] /= length
    const geometry = new T.BufferGeometry()
    geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
    geometry.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
    geometry.setIndex(indices)
    geometry.computeVertexNormals()
    signs.push({ geometry, label, color, aspect: length / (top - 0.4) })
  }
  return signs
}

// Read the measured fence at each pole and straightaway center. Place
// the numbers just inside the poles so the yellow uprights stay clear.
export function distanceMarkers({ fence, heights, height }) {
  const last = fence.length - 1
  const middle = fence.reduce((best, p, i) => Math.abs(p[0]) < Math.abs(fence[best][0]) ? i : best, 0)
  const inset = Math.min(9, Math.floor(last / 8))
  return [[0, inset], [middle, middle], [last, last - inset]].map(([measure, at]) => {
    const [x, y] = fence[at]
    const [x0, y0] = fence[Math.max(0, at - 1)]
    const [x1, y1] = fence[Math.min(last, at + 1)]
    const yaw = Math.atan2(y1 - y0, x1 - x0)
    const h = Math.min(1.25, (heights?.[at] ?? height) * .58)
    const feet = Math.round(Math.hypot(...fence[measure]) / .3048)
    return { x: x + .06 * Math.sin(yaw), y: y - .06 * Math.cos(yaw), yaw, h, feet }
  })
}

function signTexture({ label, color, aspect }) {
  const canvas = document.createElement('canvas')
  canvas.width = 1024
  canvas.height = Math.round(canvas.width / aspect)
  const ctx = canvas.getContext('2d')
  ctx.fillStyle = color
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  ctx.strokeStyle = '#dfb96a'
  ctx.lineWidth = 3
  ctx.strokeRect(6, 6, canvas.width - 12, canvas.height - 12)
  ctx.fillStyle = '#fff4d9'
  ctx.font = `bold ${Math.round(canvas.height * 0.82)}px sans-serif`
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.shadowColor = 'rgba(0, 9, 12, .85)'
  ctx.shadowOffsetY = Math.max(2, .024 * canvas.height)
  ctx.shadowBlur = 2
  ctx.fillText(label.toUpperCase(), canvas.width / 2, canvas.height / 2, canvas.width - 48)
  return configureCanvasTexture(canvas, T.SRGBColorSpace)
}

export function nightGround(p) {
  // Grass extends well beyond the playing surface, even under the seats.
  // At night the bank lights stop at the seating rim. The dark ground
  // outside is unlit, just above both existing grass planes.
  const exterior = new T.Shape([
    new T.Vector2(-500, -500), new T.Vector2(500, -500),
    new T.Vector2(500, 500), new T.Vector2(-500, 500),
  ])
  exterior.holes.push(new T.Path(standOutline(p).map(([x, y]) => new T.Vector2(x, y))))
  const surround = new T.Mesh(
    new T.ShapeGeometry(exterior),
    new T.MeshBasicMaterial({ color: '#060d12' }),
  )
  surround.name = 'night-ground'
  surround.position.z = .045
  surround.visible = false
  return surround
}

export function park(parent, p, fraction) {
  const grain = groundGrainTexture()
  const outerGrain = grain.clone()
  outerGrain.repeat.set(90, 90)
  // Leave the playing-surface footprint open so sunken dugout pits stay visible below z = 0.
  const outerShape = new T.Shape([
    new T.Vector2(-500, -500),
    new T.Vector2(500, -500),
    new T.Vector2(500, 500),
    new T.Vector2(-500, 500),
  ])
  outerShape.holes.push(
    new T.Path([
      new T.Vector2(-99.5, -29.5),
      new T.Vector2(-99.5, 169.5),
      new T.Vector2(99.5, 169.5),
      new T.Vector2(99.5, -29.5),
    ]),
  )
  const outerGeometry = new T.ShapeGeometry(outerShape)
  const outerUv = outerGeometry.getAttribute('uv')
  for (let i = 0; i < outerUv.count; i++) {
    outerUv.setXY(i, (outerUv.getX(i) + 500) / 1000, (outerUv.getY(i) + 500) / 1000)
  }
  const outer = stdMesh(
    parent,
    outerGeometry,
    { color: '#447b41', roughness: 0.94, metalness: 0.0, bumpMap: outerGrain, bumpScale: 0.14 },
    0,
    0,
    -0.06,
  )
  outer.receiveShadow = true
  parent.add(nightGround(p))
  // Overlap broad hills behind the trees, keeping the centre-field dip low.
  const random = seededRandom(271)
  const shape = new T.Object3D()
  const hills = new T.InstancedMesh(new T.SphereGeometry(1, 24, 12),
    new T.MeshStandardMaterial({ roughness: 1 }), 16)
  for (let i = 0; i < hills.count; i++) {
    const angle = (i + 0.5) * Math.PI / 8
    shape.position.set(205 * Math.sin(angle), 205 * Math.cos(angle), -3)
    shape.rotation.z = -angle
    shape.scale.set(66, 36, 12 + Math.abs(Math.sin(angle)) * (14 + random() * 15))
    shape.updateMatrix()
    hills.setMatrixAt(i, shape.matrix)
    hills.setColorAt(i, new T.Color().setHSL(0.39, 0.2, 0.25 + random() * 0.08))
  }
  hills.name = 'outer-hills'
  parent.add(hills)

  // Irregular overlapping crowns share a draw call. Keep the outer
  // clumps smaller so individual treetops break up the horizon.
  const layers = 5
  const trees = new T.InstancedMesh(new T.IcosahedronGeometry(1, 1),
    new T.MeshStandardMaterial({ roughness: 1, flatShading: true }), 160 * layers)
  for (let i = 0; i < trees.count / layers; i++) {
    const angle = i * Math.PI * 2 * layers / trees.count
    const radius = 144 + random() * 12
    const width = 4 + random() * 3
    // Mature groves rise above the bleachers, tapering to 7–8 m behind the pitcher.
    const clearance = T.MathUtils.smoothstep(1 - Math.cos(angle), 0.02, 0.08)
    const grove = 0.5 + 0.3 * Math.sin(13 * angle) + 0.2 * Math.cos(21 * angle)
    const height = T.MathUtils.lerp(7 + random(), 15 + 6 * grove + 5 * random(), clearance)
    const hue = 0.29 + random() * 0.14
    for (let layer = 0; layer < layers; layer++) {
      const azimuth = Math.PI / 2 * layer + random() * .5
      const reach = layer ? width * (.55 + .24 * random()) : 0
      const size = layer ? .42 + random() * .31 : 1
      shape.position.set(
        radius * Math.sin(angle) + reach * Math.sin(azimuth),
        radius * Math.cos(angle) + reach * Math.cos(azimuth),
        height * (layer ? .44 + random() * .31 : .38),
      )
      shape.rotation.z = random() * Math.PI
      shape.scale.set(width * size, width * size, height * .5 * size)
      shape.updateMatrix()
      trees.setMatrixAt(layers * i + layer, shape.matrix)
      trees.setColorAt(layers * i + layer, new T.Color().setHSL(hue, .44, .145 + random() * .109))
    }
  }
  trees.name = 'outer-trees'
  parent.add(trees)
  const d = p.base / Math.SQRT2
  const bases = [
    [-d, d],
    [d, d],
    [0, d * 2],
  ]
  playingSurface(parent, p, bases, grain)
  backstop(parent, p)
  buildDugouts(parent, p)
  const updateCrowd = stands(parent, p, fraction)
  const poles = [p.fence[0], p.fence.at(-1)]
  const chalkTex = chalkTextures()
  const chalk = stdMesh(parent, markings(poles, p.base), {
    color: '#f3ede0',
    map: chalkTex.map,
    bumpMap: chalkTex.bumpMap,
    bumpScale: 0.16,
    roughnessMap: chalkTex.roughnessMap,
    roughness: 1.0,
    metalness: 0.0,
    polygonOffset: true,
    polygonOffsetUnits: -2,
  })
  chalk.receiveShadow = true
  const rubberBump = rubberGrainTexture()
  const plate = stdMesh(
    parent,
    homePlateGeometry(),
    { color: '#e9e4d8', bumpMap: rubberBump, bumpScale: 0.14, roughness: 0.68, metalness: 0.0 },
    0,
    0,
    0.001,
  )
  plate.receiveShadow = true
  const bag = baseGeometry()
  const bagTex = baseTextures()
  for (const [x, y] of bases) {
    const base = stdMesh(
      parent,
      bag,
      {
        color: 'white',
        vertexColors: true,
        map: bagTex.map,
        bumpMap: bagTex.bumpMap,
        bumpScale: 0.22,
        roughnessMap: bagTex.roughnessMap,
        roughness: 1.0,
        metalness: 0.0,
      },
      x,
      y,
      0.045,
    )
    base.rotation.z = Math.PI / 4
    base.castShadow = base.receiveShadow = true
  }
  const rubber = stdMesh(
    parent,
    new RoundedBoxGeometry(0.6096, 0.1524, 0.03, 1, 0.006),
    { color: '#ded6c7', bumpMap: rubberBump, bumpScale: 0.18, roughness: 0.72, metalness: 0.0 },
    0,
    p.rubber,
    0.254 - 0.012,
  )
  rubber.castShadow = rubber.receiveShadow = true
  for (const [x, y] of poles) {
    const pole = stdMesh(
      parent,
      new T.CylinderGeometry(0.13, 0.13, 15),
      { color: '#ffc328', roughness: 0.44, metalness: 0.14 },
      x,
      y,
      7.5,
    )
    pole.rotation.x = Math.PI / 2
    pole.castShadow = true
  }
  const fenceMesh = new T.Mesh(fenceGeometry(p), fenceMaterials())
  fenceMesh.castShadow = fenceMesh.receiveShadow = true
  parent.add(fenceMesh)
  for (const { x, y, yaw, h, feet } of distanceMarkers(p)) {
    const map = signTexture({ label: String(feet), color: '#112e32', aspect: 2.25 })
    const panel = stdMesh(parent, new T.PlaneGeometry(2.25 * h, h), { map, roughness: 1 }, x, y, .85 * h)
    panel.rotation.set(Math.PI / 2, 0, yaw, 'ZYX')
    panel.name = 'fence-distance'
  }
  for (const sign of parkSigns(p)) {
    stdMesh(parent, sign.geometry, { map: signTexture(sign), roughness: 1 })
  }
  return updateCrowd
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
    uvs = [],
    wallIndices = [],
    railIndices = []
  function face(a, b, c, d, color, u0, u1, v0a, v0b, v1b, v1a, target) {
    const i = positions.length / 3
    positions.push(...a, ...b, ...c, ...d)
    uvs.push(u0, v0a, u1, v0b, u1, v1b, u0, v1a)
    for (let j = 0; j < 4; j++) colors.push(color.r, color.g, color.b)
    target.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }
  let last
  let arc = 0
  for (const [i, [x, y]] of fence.entries()) {
    // Recordings made before club parks supplied just one height.
    const z = heights === undefined ? height : heights[i]
    const r = Math.hypot(x, y)
    if (!Number.isFinite(z) || z <= 0.14 || z > 15 || !Number.isFinite(r) || !r)
      throw new Error('The replay has an invalid fence profile.')
    const outer = 1 + 0.4 / r
    const next = {
      x,
      y,
      z,
      bottom: [x, y, 0],
      stripe: [x, y, z - 0.14],
      top: [x, y, z],
      back: [x * outer, y * outer, z],
      foot: [x * outer, y * outer, 0],
    }
    if (last) {
      const nextArc = arc + Math.hypot(x - last.x, y - last.y)
      const u0 = arc / WALL_TILE_WIDTH
      const u1 = nextArc / WALL_TILE_WIDTH
      const vp0 = (last.z - 0.14) / WALL_PAD_HEIGHT
      const vp1 = (next.z - 0.14) / WALL_PAD_HEIGHT
      const vb0 = last.z / WALL_PAD_HEIGHT
      const vb1 = next.z / WALL_PAD_HEIGHT
      face(last.bottom, next.bottom, next.stripe, last.stripe, wall, u0, u1, 0, 0, vp1, vp0, wallIndices)
      face(last.stripe, next.stripe, next.top, last.top, rail, u0, u1, 0, 0, 0.35, 0.35, railIndices)
      face(last.top, next.top, next.back, last.back, rail, u0, u1, 0, 0, 1, 1, railIndices)
      face(next.foot, last.foot, last.back, next.back, wall, u1, u0, 0, 0, vb0, vb1, wallIndices)
      arc = nextArc
    }
    last = next
  }
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
  geometry.setAttribute('uv', new T.Float32BufferAttribute(uvs, 2))
  // Two contiguous material groups avoid one draw call per fence segment.
  geometry.setIndex([...wallIndices, ...railIndices])
  geometry.addGroup(0, wallIndices.length, 0)
  geometry.addGroup(wallIndices.length, railIndices.length, 1)
  geometry.computeVertexNormals()
  return geometry
}

// Match the edges of each close view to a hole in the broad map. This
// avoids two layers of lit ground and keeps both surfaces at one depth.
function playingSurface(parent, p, bases, grain = groundGrainTexture()) {
  const shape = new T.Shape([
    new T.Vector2(-100, -30),
    new T.Vector2(-100, 170),
    new T.Vector2(100, 170),
    new T.Vector2(100, -30),
  ])
  function patch(x, y, radius, maps) {
    const rim = dirtRim(x, y, radius)
    shape.holes.push(new T.Path(rim))
    const geometry = y === p.mound && x === 0 ? moundMesh(p) : new T.ShapeGeometry(new T.Shape(rim))
    const uv = geometry.getAttribute('uv')
    for (let i = 0; i < uv.count; i++)
      uv.setXY(i, 0.5 + (geometry.attributes.position.getX(i) - x) / (2 * radius), 0.5 + (geometry.attributes.position.getY(i) - y) / (2 * radius))
    const detail = grain.clone()
    const repeats = grain.repeat.x / 200
    detail.offset.set((100 + x - radius) * repeats, (30 + y - radius) * repeats)
    detail.repeat.setScalar(2 * radius * repeats)
    const disk = stdMesh(
      parent,
      geometry,
      {
        color: 'white',
        map: maps.map,
        bumpMap: maps.bumpMap,
        bumpScale: 0.28,
        roughnessMap: maps.roughnessMap,
        roughness: 1.0,
        metalness: 0.0,
        aoMap: detail,
        aoMapIntensity: 0.35,
      },
      0,
      0,
      -0.01,
    )
    disk.receiveShadow = true
  }
  patch(0, HOME_CENTER_Y, p.homeRadius, dirtMaps('home', p.homeRadius))
  patch(0, p.mound, p.moundRadius, dirtMaps('mound', p.moundRadius, p.rubber - p.mound))
  const scuffs = dirtMaps('base', p.cut)
  for (const [x, y] of bases) patch(x, y, p.cut, scuffs)
  for (const dugout of dugoutSpecs(p)) {
    if (!dugout) continue
    shape.holes.push(new T.Path(dugout.pitCorners.map(([x, y]) => new T.Vector2(x, y))))
  }
  const turfTex = turfTextures(p)
  const ground = stdMesh(
    parent,
    new T.ShapeGeometry(shape),
    {
      color: 'white',
      map: turfTex.map,
      bumpMap: turfTex.bumpMap,
      bumpScale: 0.24,
      roughnessMap: turfTex.roughnessMap,
      roughness: 1.0,
      metalness: 0.0,
      aoMap: grain,
      aoMapIntensity: 0.35,
    },
    0,
    0,
    -0.01,
  )
  // ShapeGeometry emits world coordinates. The 200 m turf map starts
  // 100 m left and 30 m behind the plate.
  const uv = ground.geometry.getAttribute('uv')
  for (let i = 0; i < uv.count; i++) uv.setXY(i, (uv.getX(i) + 100) / 200, (uv.getY(i) + 30) / 200)
  ground.receiveShadow = true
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
      const dx = (PIT_DEEP * (y - v)) / length,
        dy = (PIT_DEEP * (u - x)) / length
      // Leave the centre stairs open above the players' heads. The
      // two front corners still meet the recorded ends of the wall.
      const a = 0.5 - gateHalfWidth(length) / length
      const b = 1 - a
      const depth = STAIR_HEADROOM / PIT_DEEP
      const start = positions.length / 3
      for (const [s, t] of [[0, 0], [1, 0], [1, 1], [0, 1], [a, 0], [a, depth], [b, depth], [b, 0]]) {
        positions.push(x + (u - x) * s + dx * t, y + (v - y) * s + dy * t, roof)
        uv.push(s, t)
      }
      geometry.addGroup(indices.length, 18, 0)
      for (const k of [0, 4, 5, 0, 5, 3, 3, 5, 6, 3, 6, 2, 6, 7, 1, 6, 1, 2])
        indices.push(start + k)
    } else {
      const pad = Math.min(height, 3.2)
      const repeats = height > pad ? 1 : Math.max(1, Math.round(length / 1.45))
      face([x, y, 0], [u, v, 0], [u, v, pad], [x, y, pad], height > pad ? 1 : 3, repeats)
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
  if (typeof document === 'undefined') return null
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
// hitter's silhouette readable through the centre-field lens. Keep the pads
// plain: any emblem here shows up right behind the bat.
function backstop(parent, park) {
  let pads = null
  let texture = null
  let bumpMap = null
  let roughnessMap = null
  if (typeof document !== 'undefined') {
    // A shallow seam and rolled top on each low pad, on the recorded
    // face itself. The roof keeps a flat finish and the backstop its brick.
    const section = document.createElement('canvas')
    section.width = section.height = 128
    const c = section.getContext('2d')
    const tint = new T.Color(park.wallColor).lerp(new T.Color(frontage(park).pad), .4)
    c.fillStyle = tint.getStyle()
    c.fillRect(0, 0, 128, 128)
    c.fillStyle = 'rgba(0,0,0,.28)'
    c.fillRect(0, 0, 2, 128)
    c.fillRect(0, 117, 128, 11)
    c.fillStyle = 'rgba(230,250,252,.18)'
    c.fillRect(2, 1, 124, 3)
    c.fillRect(2, 5, 1, 110)
    pads = new T.CanvasTexture(section)
    pads.wrapS = T.RepeatWrapping
    pads.colorSpace = T.SRGBColorSpace

    const canvas = document.createElement('canvas')
    canvas.width = 2048
    canvas.height = 320
    const ctx = canvas.getContext('2d')
    const bumpCanvas = document.createElement('canvas')
    bumpCanvas.width = 1024
    bumpCanvas.height = 160
    const bctx = bumpCanvas.getContext('2d')
    const roughCanvas = document.createElement('canvas')
    roughCanvas.width = 1024
    roughCanvas.height = 160
    const rctx = roughCanvas.getContext('2d')

    const brick = ['#79584e', '#885c4c', '#936a57', '#805648', '#855948']
    ctx.fillStyle = '#a58676'
    ctx.fillRect(0, 0, 2048, 320)
    bctx.fillStyle = 'rgb(64,64,64)'
    bctx.fillRect(0, 0, 1024, 160)
    rctx.fillStyle = 'rgb(245,245,245)'
    rctx.fillRect(0, 0, 1024, 160)

    for (let j = 0; j < 16; j++) {
      for (let i = -1; i < 74; i++) {
        const bx = i * 28 + (j % 2) * 14
        const by = j * 12
        const hash = Math.abs(i * 31 + j * 23 + i * j * 7)
        ctx.fillStyle = brick[hash % brick.length]
        ctx.fillRect(bx, by, 26.5, 10.5)
        const bh = 205 + (hash % 36)
        bctx.fillStyle = `rgb(${bh},${bh},${bh})`
        bctx.fillRect(bx * 0.5, by * 0.5, 13.25, 5.25)
        const br = 228 + (hash % 18)
        rctx.fillStyle = `rgb(${br},${br},${br})`
        rctx.fillRect(bx * 0.5, by * 0.5, 13.25, 5.25)
      }
    }

    ctx.fillStyle = '#162e34'
    ctx.fillRect(0, 153, 2048, 167)
    bctx.fillStyle = 'rgb(24,24,24)'
    bctx.fillRect(0, 76.5, 1024, 83.5)
    rctx.fillStyle = 'rgb(240,240,240)'
    rctx.fillRect(0, 76.5, 1024, 83.5)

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

      const bx = x * 0.5
      const bg = bctx.createLinearGradient(bx, 0, bx + 51, 0)
      bg.addColorStop(0, 'rgb(30,30,30)')
      bg.addColorStop(0.12, 'rgb(224,224,224)')
      bg.addColorStop(0.88, 'rgb(224,224,224)')
      bg.addColorStop(1, 'rgb(30,30,30)')
      bctx.fillStyle = bg
      bctx.fillRect(bx, 80, 51, 80)

      const rg = rctx.createLinearGradient(bx, 0, bx + 51, 0)
      rg.addColorStop(0, 'rgb(242,242,242)')
      rg.addColorStop(0.12, 'rgb(184,184,184)')
      rg.addColorStop(0.88, 'rgb(184,184,184)')
      rg.addColorStop(1, 'rgb(242,242,242)')
      rctx.fillStyle = rg
      rctx.fillRect(bx, 80, 51, 80)
    }

    // Subtle dirt-splash gradient near the bottom lip of the backstop pads.
    const wear = ctx.createLinearGradient(0, 278, 0, 320)
    wear.addColorStop(0, 'rgba(96, 62, 46, 0)')
    wear.addColorStop(1, 'rgba(96, 62, 46, 0.24)')
    ctx.fillStyle = wear
    ctx.fillRect(0, 278, 2048, 42)
    rctx.fillStyle = 'rgba(246, 246, 246, 0.45)'
    rctx.fillRect(0, 144, 1024, 16)
    texture = configureCanvasTexture(canvas, T.SRGBColorSpace)
    bumpMap = configureCanvasTexture(bumpCanvas, T.NoColorSpace)
    roughnessMap = configureCanvasTexture(roughCanvas, T.NoColorSpace)
  }

  const padMat = new T.MeshStandardMaterial({
    color: 'white',
    map: texture,
    bumpMap,
    bumpScale: 0.42,
    roughnessMap,
    roughness: 1.0,
    metalness: 0.0,
  })
  if (park.foulWalls) {
    const wall = new T.Mesh(foulGeometry(park.foulWalls), [
      new T.MeshStandardMaterial({ color: park.wallColor, roughness: 0.88, metalness: 0.0, side: T.DoubleSide }),
      padMat,
      new T.MeshBasicMaterial({ map: screenMap(), transparent: true, opacity: 0.6, depthWrite: false }),
      new T.MeshStandardMaterial({ map: pads, roughness: .78 }),
    ])
    wall.receiveShadow = true
    parent.add(wall)
    return
  }
  // Recordings before the boundary export used this fixed backdrop.
  const wall = new T.Mesh(new T.PlaneGeometry(20.48, 3.2).rotateX(Math.PI / 2).rotateZ(Math.PI), padMat)
  wall.position.set(0, -13.8, 1.59)
  wall.receiveShadow = true
  parent.add(wall)
  for (const side of [-1, 1]) {
    const wing = wall.clone()
    const angle = Math.PI / 4
    wing.rotation.z = side * angle
    wing.position.x = side * 10.24 * (1 + Math.cos(angle))
    wing.position.y += 10.24 * Math.sin(angle)
    parent.add(wing)
  }
}
