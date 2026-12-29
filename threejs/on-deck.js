import * as T from 'three'
import { Vector3 as V } from 'three'
import { dugoutSpecs, onDeckCircle } from './dugouts.js'
import { part } from './shapes.js'

const FT = 0.3048
// Official 5-foot diameter next batter's box (MLB OBR Appendix 2).
export const ON_DECK_RADIUS = 2.5 * FT
// Match playingSurface turf elevation in field.js (-0.01 m) so the beveled
// rubber mat sits flush in the grass with no floating gap.
export const MAT_BASE_Z = -0.01
export const MAT_TOP_Z = 0.004
const MAT_RIM_OUTSET = 0.045
const EQUIP_BASE_Z = -0.008

function cssColor(value, fallback) {
  if (typeof value === 'string' && value.trim()) return value.trim()
  if (Number.isInteger(value) && value >= 0 && value <= 0xffffff) {
    return `#${value.toString(16).padStart(6, '0')}`
  }
  return fallback
}

// Which team's on-deck equipment belongs on the grass at this moment.
// During a half-inning change, both circles stay clear while players cross the
// field; the incoming batting team's gear appears once the leadoff hitter steps out.
export function onDeckBattingTeam(play, sideChange, t) {
  if (
    sideChange &&
    t > play.duration &&
    sideChange.prevBatting != null &&
    sideChange.nextBatting != null &&
    sideChange.prevBatting !== sideChange.nextBatting
  ) {
    return t - play.duration >= (sideChange.walkUpAt ?? 0) ? sideChange.nextBatting : null
  }
  if (play?.pitch?.before?.top != null) return play.pitch.before.top ? 0 : 1
  if (play?.batter != null) return (play.batter >> 8) & 1
  const fielder = play?.actors?.find((a) => a.fielding)
  if (fielder) return 1 - ((fielder.id >> 8) & 1)
  return 0
}

// Home-club palette and monogram for both on-deck mats (both circles carry the
// home club's branding in MLB ballparks).
export function onDeckBranding(park, uniforms) {
  const homeKit = uniforms?.[1]
  const wallColor = cssColor(park?.wallColor, '#163d43')
  const primary = cssColor(homeKit?.cap ?? homeKit?.numeral, wallColor)
  const accent = cssColor(homeKit?.trim ?? homeKit?.bill, '#e8c45a')
  const kitInitial = typeof homeKit?.initial === 'string' ? homeKit.initial.trim() : ''
  const parkMatch = typeof park?.name === 'string' ? park.name.match(/[A-Za-z]/) : null
  const initial = (kitInitial || parkMatch?.[0] || 'B').slice(0, 1).toUpperCase()
  return { key: `${primary}|${accent}|${initial}`, primary, accent, initial }
}

// Procedural 512x512 textured rubber/turf mat face with outer border rings,
// home-club emblem, baseball stitch arcs, and subtle cleat/dirt wear.
function matTexture(branding) {
  if (typeof document === 'undefined') return null
  const size = 512
  const half = size / 2
  const canvas = document.createElement('canvas')
  canvas.width = size
  canvas.height = size
  const ctx = canvas.getContext('2d')

  // Deterministic PRNG for turf grain and game-day wear.
  let seed = 0x51a7c3d
  const rand = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return seed / 0x100000000
  }

  // Dyed short-turf / rubberized base toned slightly toward charcoal so it
  // reads naturally under outdoor sunlight.
  const base = new T.Color(branding.primary).lerp(new T.Color('#161b20'), 0.22)
  ctx.fillStyle = `#${base.getHexString()}`
  ctx.fillRect(0, 0, size, size)

  // Subtle radial darkening toward the rim.
  const grad = ctx.createRadialGradient(half, half, 40, half, half, half)
  grad.addColorStop(0, 'rgba(255,255,255,0.06)')
  grad.addColorStop(0.76, 'rgba(0,0,0,0.02)')
  grad.addColorStop(1, 'rgba(0,0,0,0.22)')
  ctx.fillStyle = grad
  ctx.fillRect(0, 0, size, size)

  // Fine pebble/synthetic-turf grain.
  for (let i = 0; i < 4200; i++) {
    const r = Math.sqrt(rand()) * (half - 4)
    const a = rand() * Math.PI * 2
    const x = half + r * Math.cos(a)
    const y = half + r * Math.sin(a)
    ctx.fillStyle = rand() > 0.5 ? 'rgba(255,255,255,0.045)' : 'rgba(0,0,0,0.08)'
    ctx.fillRect(x, y, 2, 2)
  }

  // Outer ivory border ring + inner club-accent pinstripe.
  ctx.beginPath()
  ctx.arc(half, half, half - 22, 0, Math.PI * 2)
  ctx.strokeStyle = '#f2eee2'
  ctx.lineWidth = 18
  ctx.stroke()

  ctx.beginPath()
  ctx.arc(half, half, half - 44, 0, Math.PI * 2)
  ctx.strokeStyle = branding.accent
  ctx.lineWidth = 7
  ctx.stroke()

  // Central medallion circle.
  const medR = 136
  const medFill = new T.Color(branding.primary).lerp(new T.Color('#0c1116'), 0.34)
  ctx.beginPath()
  ctx.arc(half, half, medR, 0, Math.PI * 2)
  ctx.fillStyle = `#${medFill.getHexString()}`
  ctx.fill()
  ctx.strokeStyle = '#f2eee2'
  ctx.lineWidth = 6
  ctx.stroke()

  // Subtle curved baseball-stitch seams flanking the monogram.
  ctx.save()
  ctx.beginPath()
  ctx.arc(half, half, medR - 6, 0, Math.PI * 2)
  ctx.clip()
  ctx.strokeStyle = 'rgba(242,238,226,0.34)'
  ctx.lineWidth = 3.5
  for (const side of [-1, 1]) {
    ctx.beginPath()
    ctx.arc(half + side * 176, half, 86, side < 0 ? -0.95 : Math.PI - 0.95, side < 0 ? 0.95 : Math.PI + 0.95)
    ctx.stroke()
    // Short diagonal stitch ticks along each seam.
    for (let k = -4; k <= 4; k++) {
      const th = (side < 0 ? 0 : Math.PI) + k * 0.19
      const cx = half + side * 176 + 86 * Math.cos(th)
      const cy = half + 86 * Math.sin(th)
      ctx.beginPath()
      ctx.moveTo(cx - 5, cy - 3)
      ctx.lineTo(cx + 5, cy + 3)
      ctx.stroke()
    }
  }
  ctx.restore()

  // Centered home-club initial.
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.font = 'bold 172px Georgia, "Times New Roman", serif'
  ctx.lineWidth = 9
  ctx.strokeStyle = branding.accent
  ctx.strokeText(branding.initial, half, half + 10)
  ctx.fillStyle = '#f6f2e6'
  ctx.fillText(branding.initial, half, half + 10)

  // Subtle game-day cleat scuffs and infield-dirt dust across the stance area.
  ctx.save()
  ctx.beginPath()
  ctx.arc(half, half, half - 6, 0, Math.PI * 2)
  ctx.clip()
  for (let i = 0; i < 18; i++) {
    const cx = half + (rand() - 0.5) * 280
    const cy = half + (rand() - 0.5) * 280
    const rad = 14 + rand() * 32
    const a0 = rand() * Math.PI * 2
    ctx.beginPath()
    ctx.arc(cx, cy, rad, a0, a0 + 0.45 + rand() * 0.45)
    ctx.strokeStyle = 'rgba(176,144,108,0.14)'
    ctx.lineWidth = 2 + rand() * 3
    ctx.stroke()
  }
  for (let i = 0; i < 420; i++) {
    const r = (0.15 + rand() * 0.78) * half
    const a = rand() * Math.PI * 2
    ctx.fillStyle = `rgba(182,150,114,${(0.05 + rand() * 0.1).toFixed(3)})`
    const s = 1.5 + rand() * 2.5
    ctx.fillRect(half + r * Math.cos(a), half + r * Math.sin(a), s, s)
  }
  ctx.restore()

  const tex = new T.CanvasTexture(canvas)
  tex.colorSpace = T.SRGBColorSpace
  tex.anisotropy = 4
  return tex
}

function buildMat(topMaterial, faceAngle) {
  const matGroup = new T.Group()
  matGroup.name = 'on-deck-mat'

  const height = MAT_TOP_Z - MAT_BASE_Z
  const rimGeom = new T.CylinderGeometry(ON_DECK_RADIUS, ON_DECK_RADIUS + MAT_RIM_OUTSET, height, 48)
  rimGeom.rotateX(Math.PI / 2)
  const rimMat = new T.MeshStandardMaterial({ color: '#1f2428', roughness: 0.86, metalness: 0.0 })
  const rim = new T.Mesh(rimGeom, rimMat)
  rim.name = 'on-deck-rim'
  rim.position.z = (MAT_BASE_Z + MAT_TOP_Z) / 2
  rim.receiveShadow = true
  matGroup.add(rim)

  const face = new T.Mesh(new T.CircleGeometry(ON_DECK_RADIUS, 48), topMaterial)
  face.name = 'on-deck-face'
  face.position.z = MAT_TOP_Z + 0.0008
  face.rotation.z = faceAngle
  face.receiveShadow = true
  matGroup.add(face)

  return matGroup
}

// Flat low-profile equipment cluster just outside the mat along local +Y. No upright racks or buckets.
function buildEquipment(accentColor) {
  const group = new T.Group()
  group.name = 'on-deck-equipment'

  const yEdge = ON_DECK_RADIUS + 0.40
  part(group, ({ add, oval }) => {
    // 1. Weighted warm-up bat lying flat across the cluster.
    const batYaw = 0.14
    const batX = -0.04
    const batY = yEdge + 0.26
    // Mid-height between knob (r = 0.024) and barrel (r = 0.036); tilt ~0.8° so
    // both ends rest flush on EQUIP_BASE_Z with zero hover.
    const batZ = EQUIP_BASE_Z + 0.03
    const batTilt = -Math.atan2(0.012, 0.84)

    // Handle, taper, thick weighted barrel, knob.
    const seg = (color, s0, s1, r0, r1) => {
      const len = s1 - s0
      const g = new T.CylinderGeometry(r1, r0, len, 14)
      g.translate(0, (s0 + s1) / 2 - 0.44, 0)
      g.rotateZ(-Math.PI / 2)
      g.rotateY(batTilt)
      g.rotateZ(batYaw)
      g.translate(batX, batY, batZ)
      add(g, color)
    }
    // Knob + grip tape.
    seg('#171a1e', 0.0, 0.02, 0.024, 0.022)
    seg('#171a1e', 0.02, 0.26, 0.013, 0.013)
    // Dark weighted training bat body.
    seg('#22262b', 0.26, 0.4, 0.013, 0.02)
    seg('#22262b', 0.4, 0.56, 0.02, 0.035)
    // Bright band marks it as a heavy warm-up bat so nobody swings it at the plate.
    seg('#d14b28', 0.56, 0.61, 0.0355, 0.0355)
    seg('#22262b', 0.61, 0.855, 0.036, 0.034)
    seg('#1d2024', 0.855, 0.88, 0.034, 0.026)

    // 2. Batting doughnut lying flat on the turf.
    const donutX = -0.24
    const donutY = yEdge + 0.08
    const donut = new T.TorusGeometry(0.056, 0.022, 12, 24)
    donut.translate(donutX, donutY, EQUIP_BASE_Z + 0.022)
    add(donut, '#c94426')
    const collar = new T.TorusGeometry(0.036, 0.008, 8, 20)
    collar.translate(donutX, donutY, EQUIP_BASE_Z + 0.02)
    add(collar, '#22262b')

    // 3. Weighted bat sleeve (Pow'r Wrap / Varo style) lying flat beside the doughnut.
    const sleeveYaw = -0.44
    const sleeveX = 0.06
    const sleeveY = yEdge + 0.1
    const sleeveZ = EQUIP_BASE_Z + 0.042
    const sleevePart = (color, s0, s1, r0, r1) => {
      const g = new T.CylinderGeometry(r1, r0, s1 - s0, 14)
      g.translate(0, (s0 + s1) / 2 - 0.12, 0)
      g.rotateZ(-Math.PI / 2)
      g.rotateZ(sleeveYaw)
      g.translate(sleeveX, sleeveY, sleeveZ)
      add(g, color)
    }
    sleevePart('#252b31', 0.0, 0.09, 0.033, 0.038)
    sleevePart(accentColor, 0.09, 0.125, 0.0385, 0.04)
    sleevePart('#252b31', 0.125, 0.24, 0.04, 0.042)

    // 4. Folded pine tar rag with dark amber-brown tar stains tucked inside.
    const ragX = 0.34
    const ragY = yEdge + 0.08
    const ragYaw = 0.22
    const fold = (color, dx, dy, dz, w, d, h, yaw = 0) => {
      const g = new T.BoxGeometry(w, d, h)
      g.rotateZ(ragYaw + yaw)
      g.translate(ragX + dx, ragY + dy, EQUIP_BASE_Z + dz)
      add(g, color)
    }
    fold('#c5b89e', 0, 0, 0.008, 0.19, 0.13, 0.015)
    fold('#b6a689', -0.018, 0.01, 0.016, 0.145, 0.102, 0.011, -0.18)
    oval('#4a2c15', ragX + 0.012, ragY - 0.006, EQUIP_BASE_Z + 0.02, 0.048, 0.033, 0.005, 0, 0, 0.18)
    oval('#2f1b0c', ragX + 0.024, ragY + 0.006, EQUIP_BASE_Z + 0.022, 0.03, 0.021, 0.004, 0, 0, 0.55)

    // 5. Hitter's rosin bag: plump stitched canvas pouch resting directly on the turf.
    const bagX = 0.43
    const bagY = yEdge + 0.27
    const bagYaw = -0.24
    const dx = Math.cos(bagYaw)
    const dy = Math.sin(bagYaw)
    oval('#ebe6da', bagX, bagY, EQUIP_BASE_Z + 0.015, 0.068, 0.048, 0.016, 0, 0, bagYaw)
    oval('#dfd9cc', bagX - dx * 0.052, bagY - dy * 0.052, EQUIP_BASE_Z + 0.01, 0.022, 0.034, 0.01, 0, 0, bagYaw)
    oval('#dfd9cc', bagX + dx * 0.052, bagY + dy * 0.052, EQUIP_BASE_Z + 0.01, 0.022, 0.034, 0.01, 0, 0, bagYaw)
    oval('#f4f0e7', bagX - dy * 0.006, bagY + dx * 0.006, EQUIP_BASE_Z + 0.023, 0.042, 0.024, 0.009, 0, 0, bagYaw + 0.12)
    oval('#d5cec1', bagX + dx * 0.01, bagY + dy * 0.01, EQUIP_BASE_Z + 0.026, 0.024, 0.012, 0.004, 0, 0, bagYaw - 0.15)
  })

  return group
}

// Build both 5-foot on-deck circle mats and each side's low-profile gear cluster.
// Returns update(battingTeam, uniforms) with update.group attached for inspection.
export function buildOnDeckCircles(parent, park, uniforms) {
  const group = new T.Group()
  group.name = 'on-deck-circles'

  const specs = dugoutSpecs(park)
  let branding = onDeckBranding(park, uniforms)
  let texture = matTexture(branding)
  const topMaterial = new T.MeshStandardMaterial({
    color: texture ? '#ffffff' : branding.primary,
    map: texture,
    roughness: 0.9,
    metalness: 0.0,
    polygonOffset: true,
    polygonOffsetUnits: -1,
  })

  const equipment = [null, null]

  for (const team of [0, 1]) {
    const d = specs[team]
    const spot = onDeckCircle(team, park)
    const circle = new T.Group()
    circle.name = team ? 'on-deck-home' : 'on-deck-away'
    circle.position.copy(spot)

    // Use (d.along, d.out, +Z) just like buildDugouts so the basis is always
    // right-handed (det = +1) and local +Y always points toward the dugout curb.
    const axisX = d
      ? d.along.clone()
      : new V(0, 1, 0)
    const axisY = d
      ? d.out.clone()
      : new V(team ? 1 : -1, 0, 0)
    if (axisX.x * axisY.y - axisX.y * axisY.x < 0) axisX.negate()
    const basis = new T.Matrix4().makeBasis(axisX, axisY, new V(0, 0, 1))
    circle.quaternion.setFromRotationMatrix(basis)

    // Orient the mat emblem so its upright top faces toward center field (+Y),
    // reading cleanly from behind-home, action, birds-eye, and overhead cameras.
    const faceAngle = Math.atan2(-axisX.y, axisY.y)

    circle.add(buildMat(topMaterial, faceAngle))
    const gear = buildEquipment(branding.accent)
    // Turn away from the stair approach, toward the backstop. Leave
    // a little outward bias so the plate approach clears the near end.
    gear.rotation.z = Math.sign(axisX.y) * (Math.PI / 2 - 0.28)
    gear.visible = false
    equipment[team] = gear
    circle.add(gear)

    group.add(circle)
  }

  parent?.add(group)

  const update = (battingTeam, nextUniforms) => {
    equipment[0].visible = battingTeam === 0
    equipment[1].visible = battingTeam === 1

    const next = onDeckBranding(park, nextUniforms)
    if (next.key !== branding.key) {
      const nextTex = matTexture(next)
      texture?.dispose()
      texture = nextTex
      // The sleeve stripe is baked into the merged equipment mesh.
      // Uniforms arrive after scene construction and can change on replay.
      if (next.accent !== branding.accent) {
        for (const gear of equipment) {
          const mesh = gear.children[0]
          mesh.geometry.dispose()
          mesh.geometry = buildEquipment(next.accent).children[0].geometry
        }
      }
      branding = next
      topMaterial.map = texture
      topMaterial.color.set(texture ? '#ffffff' : branding.primary)
      topMaterial.needsUpdate = true
    }
  }
  update.group = group
  return update
}
