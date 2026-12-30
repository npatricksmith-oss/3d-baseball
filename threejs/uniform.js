import { BufferGeometry, Color, Group, PlaneGeometry, SRGBColorSpace, Vector3 } from 'three'
import { chestProtector } from './catcher-gear.js'
import { layout, onCloth, pinstripes, ribbon, sew } from './lettering.js'
import { ease, lerp } from './motion.js'
import { garment, part } from './shapes.js'
import { inArmhole, onArmhole } from './shoulder.js'

export const kits = [
  { primary: '#194887', trim: '#81d1f2', dark: '#11253e', pants: '#f4f1e7' },
  { primary: '#b52d29', trim: '#ffb448', dark: '#281f31', pants: '#dadfe2' },
]
// Pale blue shirt, charcoal trousers, black cap and gear (player-visuals.md §12).
export const umpireKit = {
  primary: '#7ca8cf',
  trim: '#1d242e',
  dark: '#181c22',
  pants: '#444a52',
  umpire: true,
}
const ivory = '#fff9e9'

// Pitchers may not wear white or gray exposed undershirts (OBR 3.03(c)).
function isWhiteOrGray(color) {
  const { r, g, b } = new Color(color).getRGB({ r: 0, g: 0, b: 0 }, SRGBColorSpace)
  const srgb = [r, g, b].map((v) => Math.round(v * 255))
  const brightness = (299 * srgb[0] + 587 * srgb[1] + 114 * srgb[2]) / 1000
  const spread = Math.max(...srgb) - Math.min(...srgb)
  return brightness >= 180 || (brightness >= 100 && spread <= 24)
}

export function undershirtColor(kit, pitcher = false) {
  if (!pitcher || !isWhiteOrGray(kit.dark)) return kit.dark
  return !isWhiteOrGray(kit.primary) ? kit.primary : '#18202c'
}

// Gather the jersey into the belt. Each fold wraps only partway around
// the waist, climbing diagonally toward the ribs. Keep the placket clear.
function drape(v, theta) {
  const side = Math.sin(theta)
  const seam = Math.abs(side)
  const height = v.z + 0.018 * Math.sin(3 * theta) + 0.017 * side
  const tuck = Math.exp(-(((height - 0.16) / 0.074) ** 2))
  const fold = 0.007 * Math.sin(108 * height) + 0.003 * Math.cos(154 * height + 2 * theta)
  const ripple = 0.004 * Math.sin(11 * theta + 12 * v.z) * Math.sin(v.z * 6)
  // Tension fans from the armpit into the tucked waist, leaving
  // the placket and the middle of the back smooth for the number.
  const pull = Math.exp(-(((v.z - 0.29) / 0.119) ** 2)) * seam ** 2
  const rib = Math.sin(76 * v.z + 6 * Math.cos(theta) + 1.4 * side)
  const depth = (1.15 * fold * tuck + ripple) * seam + 0.006 * pull * rib * ease(seam, 0.56, 0.9)
  v.x += depth * Math.cos(theta)
  v.y += depth * side
}

// Short shadows in the folds and at the seams remain visible when the
// field camera is too far away for the shadow map to pick them up.
export function cloth(color, hem, top, trunk = false, folds = false) {
  const dye = new Color(color)
  return ({ z, y, x }) => {
    const valley = folds ? FOLD_SHADE * foldValley(x, Math.abs(y), z) : 0
    const edge = Math.max(0, 1 - Math.abs(z - hem) / 0.052)
    // On the trunk the shadow stops at the armpit: above it is the side of the shoulder.
    const underarm = Math.max(0, 1 - Math.abs(z - top) / (trunk && z > top ? 0.04 : 0.14))
    const crease = Math.sin(83 * z + 24 * x + 13 * y + 0.9 * Math.sin(41 * z + 28 * y))
    const fold = 0.087 * Math.max(0, crease) ** 2 * (0.24 + 0.76 * Math.abs(y) * 4)
    // On the trunk the shadow is under the arm only. Across the chest it was a dark band
    // under two light domes, which looked like chest muscles through a loose shirt.
    const dark = trunk ? ease(Math.abs(y), 0.15, 0.22) : Math.min(1, Math.abs(y) * 5)
    return dye
      .clone()
      .multiplyScalar((1 - fold - 0.34 * edge - 0.29 * underarm * dark) * (1 - valley))
  }
}

// Rest coordinates run up the leg, with zero at the kneecap. Loose
// fabric gathers above the cuff and on the inside of a bent knee.
// A waist is an oval, wider than it is deep.
export const BELT = { deep: 0.87, wide: 0.97 }
// Where the middle of the body is for one leg, from that leg's own middle.
const MIDDLE = 0.102 / BELT.wide

// Where long trousers end, from the knee: at the top of the shoe. They ended 5 cm higher, in a
// band at the ankle, and the leg was narrow at the knee and wide at the calf.
const LONG_HEM = -0.45
// How deep the folds above an open hem are, and how much lower the hem is at the heel, m.
const HEM_FOLD = 0.005, HEM_HEEL = 0.042
// How far the hem of long trousers stands out behind the leg, round the heel of the shoe, m.
const HEM_BEHIND = 0.02

// How far above and below the kneecap the cloth turns from the thigh to the shin, m. With 14 cm
// a bent leg was a hose with no knee.
const KNEE_BEND = 0.05
// How far the cloth below the seat hangs behind the thigh, m.
const SEAT_SLACK = 0.014
// How far the kneecap stands out in front, m.
const KNEECAP = 0.007
export function trousers(parent, style, kit, side, tapered = false) {
  const hem = style.socks ? -0.144 : LONG_HEM
  let surface
  function cut({ add, loft, seam }) {
    const rows = [
      // Trousers to the knee end in a band that holds them on the calf. Long ones hang
      // straight down to the top of the shoe, open at the hem.
      ...(style.socks
        ? [
            [hem - 0.029, 0.076, 0.07],
            [hem - 0.016, 0.082, 0.074],
            [hem, 0.087, 0.077],
            [hem + 0.016, 0.082, 0.074],
            [hem + 0.029, 0.085, 0.076],
          ]
        : [
            [hem + 0.012, 0.066, 0.06, 0.004],
            [hem - 0.002, 0.08, 0.072, 0.004],
            [hem, 0.082, 0.074, 0.004],
            // Rows 1 cm apart, for the folds of the cloth that lies on the shoe.
            ...Array.from({ length: 13 }, (_, i) => {
              const up = (i + 1) / 14
              return [hem + 0.14 * up, lerp(0.082, 0.084, up), lerp(0.074, 0.076, up), lerp(0.004, 0.0055, up)]
            }),
            [-0.31, 0.084, 0.076, 0.0055],
            [-0.28, 0.0845, 0.076, 0.006],
            [-0.22, 0.086, 0.077, 0.007],
            [-0.164, 0.087, 0.078, 0.007],
            [-0.116, 0.086, 0.077, 0.004],
          ]),
      [-0.094, 0.08, 0.073],
      [-0.071, 0.082, 0.074],
      [-0.052, 0.081, 0.075, -0.002],
      [-0.031, 0.085, 0.077, -0.002],
      [0, 0.087, 0.078, -0.003],
      [0.031, 0.085, 0.079],
      [0.056, 0.088, 0.08],
      [0.078, 0.087, 0.079, 0.002],
      [0.096, 0.093, 0.083],
      [0.116, 0.094, 0.082],
      [0.146, 0.099, 0.086, -0.003],
      [0.199, 0.106, 0.091, -0.009],
      [0.278, 0.113, 0.096, -0.01],
      [0.311, 0.118, 0.098, -0.007],
      [0.344, 0.121, 0.099, -0.004],
      [0.365, 0.123, 0.1, -0.001],
      [0.385, 0.123, 0.101, 0.002],
      [0.404, 0.121, 0.1, 0.004],
      [0.423, 0.118, 0.098, 0.006],
      [0.441, 0.114, 0.097, 0.007],
      [0.459, 0.109, 0.096, 0.008],
      [0.474, 0.101, 0.093, 0.006],
      [0.49, 0.091, 0.086, 0.003],
      [0.513, 0.084, 0.079],
    ]
    // The knee is narrower than the quadriceps. Let the volume
    // build high on the outer thigh and taper back into the seat.
    // Fit the stripe and cloth to the same outline.
    const { thigh, calf, hips, waist } = style.body
    for (const row of rows) {
      const z = row[0]
      const quad = ease(z, 0.025, 0.21) * (1 - ease(z, 0.342, 0.43))
      const knee = 1 - ease(Math.abs(z), 0.02, 0.114)
      const shin = ease(-z, 0.062, 0.18) * (1 - ease(-z, 0.22, 0.34))
      // A hitter's shin guard goes on over the cloth, so his trousers go in to the ankle.
      const ankle = tapered ? 1.25 * ease(-z, 0.20, 0.34) : 0
      // The folded cloth used to add a second layer of bulk over
      // the quads. Taper both dimensions into a snug knee and cuff.
      row[1] *= 0.94 + (thigh - 0.96) * quad + (calf - 0.96) * shin - 0.02 * knee - 0.13 * ankle
      row[2] *= 0.95 + (thigh - 0.95) * quad + (calf - 0.97) * shin - 0.03 * knee - 0.14 * ankle
      // The front of the thigh stays behind the buckle of a man who stands.
      // An athlete's thigh is larger in front, on the quadriceps. Behind, the top of the leg stays
      // where it was: two round legs under the seat showed as two buttocks.
      const forward = 0.6 * row[1] * (thigh - 0.93) * ease(z, 0.16, 0.27)
      row[3] = (row[3] ?? 0) + 0.004 * quad + 0.008 * shin - forward
    }
    // Each circular leg opens into half of a common waist ellipse.
    // The two inner edges share the same belt frame above the crotch.
    function seat(v, theta) {
      const a = (side * theta / (2 * Math.PI) + 1.125) % 1
      const outer = a < 0.75
      const arc = outer ? a * Math.PI / 0.75 : (1 - a) * 4 * Math.PI
      // The cloth goes straight across from one buttock to the other, down to where the
      // legs part. Only below that is each leg round by itself.
      const rear = Math.max(0, Math.cos(arc)) ** 0.5
      const blend = lerp(ease(v.z, 0.299, 0.45), ease(v.z, 0.262, 0.352), rear)
      if (!blend) return
      // The belt bone already carries waist scale. Widen at the hip
      // and round the back, tapering to the exact belt radius on top.
      const seat = (1 - ease(v.z, 0.412, 0.492)) * (hips / waist - 1)
      const width = (0.196 - 0.017 * ease(v.z, 0.428, 0.499)) * (1 + seat)
      // The seat stands 2 cm behind the belt, as on the players in the photos. It was 1.5 cm.
      const glute = kit.umpire ? 0 : Math.exp(-(((v.z - 0.385) / 0.07) ** 2))
      const x = (0.154 - 0.012 * ease(v.z, 0.472, 0.499)) * Math.cos(arc) * (1 + seat) +
        glute * (0.023 + 0.009 * Math.sin(arc) ** 2)
      const y = outer ? width * Math.sin(arc) : 0
      v.x += (x - v.x) * blend
      v.y += (side * (y - MIDDLE) - v.y) * blend
    }
    // Long trousers that hang open lie on the shoe: the hem is lower at the heel than on the
    // laces, and the cloth above it is in folds. A level hem 8 cm above the ground, on a leg
    // as wide at the ankle as at the calf, was a pipe (MOTION-REFERENCES.md, "Trousers").
    const open = !style.socks && !tapered
    const drapeLeg = (v, theta) => {
      seat(v, theta)
      const depth = Math.cos(theta)
      // Below the seat the cloth hangs down to the back of the thigh. It went in under the
      // buttock as tights do, and the seat stood out sharply in the side view.
      if (!kit.umpire) v.x += SEAT_SLACK * Math.max(0, depth) ** 2 * ease(v.z, 0.1, 0.27) * (1 - ease(v.z, 0.3, 0.385))
      if (open && v.z < hem + 0.2) {
        const height = v.z - hem
        const stack = Math.sin(190 * height + 1.6 * Math.sin(theta + 0.9)) * (1 - ease(height, 0.03, 0.13)) * ease(height, 0, 0.012)
        // The folds are deepest at the front, where the shoe holds the cloth up.
        const push = HEM_FOLD * stack * (0.65 - 0.35 * depth)
        v.x += depth * push
        v.y += Math.sin(theta) * push
        v.z -= HEM_HEEL * (0.5 + 0.5 * depth) ** 1.4 * (1 - ease(height, 0.02, 0.2))
        // The cloth goes round the back of the shoe. The heel of the shoe is 12 cm high and stood
        // 1 to 1.4 cm behind the cloth: its top came out through the back of the leg.
        v.x += HEM_BEHIND * Math.max(0, depth) ** 2 * (1 - ease(height, 0.05, 0.13))
      }
      const wave = Math.sin(118 * v.z + 3 * Math.sin(theta) + 2 * depth)
      const fold =
        0.0035 *
        wave *
        (1 - Math.abs(Math.sin(theta)) ** 6) *
        (1 - ease(Math.abs(v.z), 0.06, 0.14)) *
        // The folds are behind the knee. On its front the cloth is tight: folds there made the
        // outline of a bent leg wavy, as a stuffed hose.
        ease(depth, -0.35, 0.6)
      v.x += depth * fold
      v.y += Math.sin(theta) * fold
      // The kneecap, under the cloth.
      v.x -= KNEECAP * Math.max(0, -depth) ** 2 * Math.exp(-(((v.z - 0.008) / 0.034) ** 2))
    }
    // A point of the cloth of this leg, by its angle round the leg and its height (seat.js).
    surface = (theta, z) => {
      const found = rows.findIndex((row) => row[0] >= z)
      const i = Math.max(1, found < 0 ? rows.length - 1 : found)
      const lo = rows[i - 1], hi = rows[i]
      const u = Math.max(0, Math.min(1, (z - lo[0]) / (hi[0] - lo[0])))
      const [deep, wide, middle] = [1, 2, 3].map((k) => (lo[k] ?? 0) + ((hi[k] ?? 0) - (lo[k] ?? 0)) * u)
      const v = new Vector3(middle + deep * Math.cos(theta), wide * Math.sin(theta), z)
      drapeLeg(v, theta)
      return v
    }
    loft(cloth(kit.pants, hem - 0.03, 0.512), rows, 24, drapeLeg)
    if (kit.cut === 'pins' && kit.pants === kit.primary)
      pinstripes(add, rows, drapeLeg, pinColor(kit), 14, hem + 0.02, 0.48)
    seam(
      kit.umpire ? '#363b42' : kit.primary,
      0.0039,
      // The stripe goes down to the hem and lies in the folds of the cloth there. It ended
      // above the hem of long trousers, on the line of the cloth before its folds, and its
      // end showed in pieces. The two lowest rows of an open leg are turned in, inside it.
      (open ? rows.slice(2) : rows).map(([z, , width, x = 0]) => {
        const v = new Vector3(x, side * width, z)
        drapeLeg(v, side * Math.PI / 2)
        return v.toArray()
      }),
    )
  }
  const weights = ({ x, y, z }) => {
    const low = 1 - ease(z, -KNEE_BEND, 0)
    const high = ease(z, 0, KNEE_BEND)
    // The middle of the seat stays with the belt, so that a stride does not open it.
    const rear = ease(x, 0.04, 0.13) * (1 - ease(Math.abs(y + side * MIDDLE), 0.02, 0.13))
    const belt = ease(z, 0.262 - 0.03 * rear, 0.43 - 0.085 * rear)
    return [low, 1 - low - high, high - belt, belt]
  }
  const bones = garment(parent, cut, 4, weights)
  bones.cloth = { surface, weights, tint: kit.pants }
  // The two legs meet in the middle of the seat and of the front. Light them there as one
  // piece of cloth: a normal that leans to the other leg draws a dark line between them.
  bones[0].parent.name = 'trousers'
  const { position, normal } = bones[0].parent.geometry.attributes
  const n = new Vector3()
  for (let i = 0; i < position.count; i++) {
    const joined = ease(position.getZ(i), 0.3, 0.36) * (1 - ease(Math.abs(position.getY(i) + side * MIDDLE), 0.002, 0.03))
    if (!joined) continue
    n.fromBufferAttribute(normal, i)
    n.y *= 1 - joined
    if (n.lengthSq() > 1e-6) normal.setXYZ(i, ...n.normalize().toArray())
  }
  return bones
}

// Outline each continuous stroke of the uniform number, including
// diagonal strokes and the slab at the foot of the one. Coordinates run
// across the back, then down the shirt. Keep the two layers on the
// surface as the shoulder seams and the belt move independently.
// prettier-ignore
const digits = [
  [[-1, 0.4], [-0.59, 0], [0.59, 0], [1, 0.4], [1, 3.6], [0.59, 4], [-0.59, 4], [-1, 3.6], [-1, 0.4]],
  [[-0.8, 0.61], [0, 0], [0, 4]],
  [[-1, 0.95], [-1, 0.36], [-0.64, 0], [0.64, 0], [1, 0.36], [1, 1.44], [-1, 3.09], [-1, 4], [1, 4], [1, 3.25]],
  [[-1, 0.76], [-1, 0.31], [-0.66, 0], [0.66, 0], [1, 0.31], [1, 1.62], [0.62, 2], [1, 2.38], [1, 3.65], [0.66, 4], [-0.66, 4], [-1, 3.65], [-1, 3.22]],
  [[0.58, 4.38], [0.58, 0], [0.17, 0], [-1, 2.23], [-1, 2.74], [1.34, 2.74]],
  [[1.26, 0], [-1, 0], [-1, 1.91], [0.62, 1.91], [1, 2.26], [1, 3.65], [0.62, 4], [-0.62, 4], [-1, 3.65], [-1, 3.24]],
  [[1, 0.77], [1, 0.34], [0.62, 0], [-0.62, 0], [-1, 0.34], [-1, 3.62], [-0.62, 4], [0.62, 4], [1, 3.62], [1, 2.22], [0.62, 1.86], [-1, 1.86]],
  [[-1, 0.81], [-1, 0], [1, 0], [1, 0.49], [-0.52, 3.21], [-0.52, 4.35]],
  [[-1, 0.38], [-0.62, 0], [0.62, 0], [1, 0.38], [1, 1.65], [0.62, 2], [-0.62, 2], [-1, 2.35], [-1, 3.62], [-0.62, 4], [0.62, 4], [1, 3.62], [1, 2.35], [0.62, 2], [-0.62, 2], [-1, 1.65], [-1, 0.38]],
]
digits[9] = digits[6].map(([x, y]) => [-x, 4 - y])
// A quarter of the height of a digit in the shirt's pattern. On the back of a man of 1.90 m the
// pattern is drawn 1.28 times as high, so a digit with its outline is 21 cm, as the 8 inch
// (20.3 cm) numbers of real shirts. With 0.043 a digit was 25 cm high and narrow, and the
// number ended near the belt.
const DIGIT_HIGH = 0.036
function number(add, value, mirror, kit, shirt, top = 0.423) {
  const string = String(value)
  const paths = []
  for (const [i, digit] of [...string].entries()) {
    const centre = (2 * i - string.length + 1) * 0.06
    const strokes = [digits[digit]]
    if (digit === '1') strokes.push([[-0.94, 4], [0.94, 4]])
    if (digit === '3') strokes.push([[-0.39, 2], [0.77, 2]])
    for (const points of strokes)
      paths.push(points.map(([x, y]) => [centre + 0.036 * x, top - DIGIT_HIGH * y]))
  }
  sew(add, paths, [
    [0.019, 0.0037, kit.numeral ? kit.trim : kit.dark],
    [0.014, 0.0063, kit.numeral ?? ivory],
  ], (y, z, offset) => {
    const hi = shirt.findIndex(([h]) => h >= z)
    const a = shirt[hi - 1],
      b = shirt[hi]
    const u = (z - a[0]) / (b[0] - a[0])
    const shape = (k) => (1 - u) * (a[k] ?? 0) + u * (b[k] ?? 0)
    const theta = Math.asin(y / shape(2))
    const point = new Vector3(shape(3) + shape(1) * Math.cos(theta) + offset, y, z)
    drape(point, theta)
    return point
  }, mirror)
}

// A shallow arch across the shoulder blades. A panel's edge lowers both
// the surname and the number. Fit the word between the sleeves or straps.
const NAME_WIDE = 0.21
function jerseyBack(add, style, mirror, kit, shirt, catcher) {
  const { width, paths } = layout(style.family ?? '')
  if (!paths.length) return number(add, style.number, mirror, kit, shirt)
  const top = kit.cut === 'yoke' ? YOKE_Z - 0.016 : 0.484
  // The back is flat (FLAT_BACK), so a wide name goes farther to the sides than on an oval.
  // The name stays between the armholes, where the cloth over each shoulder begins: 30 cm of
  // name went into them, and its first and last letters were cut and drawn out into spikes.
  const across = Math.min(0.0175, (catcher ? 0.17 : NAME_WIDE) / width)
  const height = 0.009 + 0.2 * across
  const stroke = 0.32 * across
  const radius = 0.82
  const arch = ([x, y]) => {
    const angle = (x * across) / radius
    const r = radius - y * height
    return [r * Math.sin(angle), top - radius + r * Math.cos(angle)]
  }
  sew(add, paths.map((path) => path.map(arch)), [
    [stroke * 1.4, 0.0037, kit.numeral ? kit.trim : kit.dark],
    [stroke, 0.0063, kit.numeral ?? ivory],
  ], (arc, z, offset) => onCloth(shirt, drape, chestAngle(arc), z, offset), mirror, 0.02)
  number(add, style.number, mirror, kit, shirt, top - 0.106)
}

// The club name runs around the chest, below the open collar. Long names get
// narrower letters. They stop short of the sleeves.
const WORD_Z = 0.4
const WORD_ARC = 0.345
// Distance around the chest from the placket, for each angle.
const chestArc = Array.from({ length: 101 }, () => 0)
for (let i = 1; i <= 100; i++) {
  const a = ((i - 0.5) * Math.PI) / 200
  chestArc[i] = chestArc[i - 1] + Math.hypot(0.157 * Math.sin(a), 0.225 * Math.cos(a)) * (Math.PI / 200)
}
function chestAngle(arc) {
  const s = Math.min(Math.abs(arc), chestArc[99])
  const i = chestArc.findIndex((length) => length > s)
  const u = (s - chestArc[i - 1]) / (chestArc[i] - chestArc[i - 1])
  return (Math.sign(arc) * (i - 1 + u) * Math.PI) / 200
}
function clubName(add, word, mirror, kit, shirt) {
  const { width, paths } = layout(word)
  if (!width) return
  const across = Math.min(0.018, WORD_ARC / width)
  const height = 0.04 + 1.6 * across
  const stroke = 0.0014 + 0.29 * across
  sew(add, paths.map((path) => path.map(([x, y]) => [x * across, WORD_Z + height * (0.5 - y / 4)])), [
    [stroke + 0.0028, 0.0075, kit.trim],
    [stroke, 0.0098, kit.numeral],
  ], (s, z, offset) => onCloth(shirt, drape, Math.PI + chestAngle(s), z, offset), mirror, 0.02)
}

// Five shirt cuts (docs/player-visuals.md, League uniforms). The league names
// one for each club. An older recording names none and gets the plain shirt.
export const cuts = ['pins', 'bands', 'raglan', 'yoke', 'piping']
const YOKE_Z = 0.452
// The collar opens in a V at the front.
const TOP_BUTTON = 0.449
const placket = z => 0.014 + 0.05 * ease(z, 0.478, 0.56)
const inCollar = (y, z) => z > TOP_BUTTON && Math.abs(y) < placket(z)
export function pinColor(kit) {
  return new Color(kit.primary).lerp(new Color(kit.numeral), 0.42)
}
// Two rows close together keep a color change sharp.
// More rings of cloth over the top of the shoulders, with the same shape. There the rows of the
// pattern are 4 cm apart on the cloth, and the edge of an armhole (shoulder.js) that goes
// across such a wide ring has teeth.
// The heights between which the folds at the waist are. A fold is 6 cm from top to top, and
// the rows of the pattern there are 1 to 2 cm apart: on the short side of a man who leans, the
// folds were a line of teeth in his outline. With rows 6 mm apart a fold is a round wave.
const WAIST_FOLDS = [0.089, 0.27]
function fineTop(rows) {
  return rows.flatMap((row, i) => {
    const next = rows[i + 1]
    const waist = next && row[0] >= WAIST_FOLDS[0] && next[0] <= WAIST_FOLDS[1]
    if (!next || (next[0] <= 0.5 && !waist)) return [row]
    const parts = Math.ceil((next[0] - row[0]) / (waist ? 0.006 : 0.004))
    return Array.from({ length: parts }, (_, k) => row.map((v, j) => v + (((next[j] ?? 0) - (v ?? 0)) * k) / parts))
  })
}
function splitAt(rows, z) {
  const i = rows.findIndex(([h]) => h > z)
  const a = rows[i - 1], b = rows[i]
  const row = (at) => {
    const u = (at - a[0]) / (b[0] - a[0])
    return [at, ...[1, 2, 3].map((k) => (1 - u) * (a[k] ?? 0) + u * (b[k] ?? 0))]
  }
  return [...rows.slice(0, i), row(z + 0.0005), ...rows.slice(i)]
}
function shirtCut(add, kit, shirt) {
  const width = (theta) => 0.225 * Math.sin(theta)
  const front = (theta) => Math.cos(theta) < 0
  if (kit.cut === 'pins') {
    pinstripes(add, shirt, drape, pinColor(kit), 36, 0.1, 0.52,
      (theta, z) => !front(theta) || !inCollar(width(theta), z))
  }
  const round = (z, half, color, keep) => {
    let points = []
    const close = () => {
      if (points.length > 1) ribbon(add, shirt, drape, color, points, [0, half])
      points = []
    }
    for (let i = 0; i <= 96; i++) {
      const theta = (2 * Math.PI * i) / 96
      if (keep(theta)) points.push([theta, z])
      else close()
    }
    close()
  }
  if (kit.cut === 'bands') {
    // Across the chest only, to leave the back number clear.
    round(0.454, 0.006, kit.trim, theta => front(theta) && !inCollar(width(theta), 0.454))
    round(0.353, 0.006, kit.trim, front)
  }
  if (kit.cut === 'yoke') round(YOKE_Z, 0.004, kit.numeral, (theta) => !front(theta) || !inCollar(width(theta), YOKE_Z))
}

// The shirt's height from the belt to the neck as it is cut, and the heights of
// the two places between them where it bends with his back.
export const SHIRT = 0.52
const LOIN = 0.16, RIBS = 0.28

// The ribbed neckband of the undershirt: its rows, how much higher it is at the back of the
// neck than at the throat, and how far the inset below it stays under its top edge.
const NECKBAND = [
  [0.522, 0.075, 0.094, -0.01],
  [0.54, 0.0735, 0.085, -0.0045],
  [0.55, 0.0675, 0.08, -0.0035],
  [0.553, 0.0655, 0.078, -0.0035],
]
const neckbandLift = (angle) => 0.005 * Math.cos(angle) - 0.009
// The height of a point of the collar, kept `under` below the top edge of the neckband. The
// neckband is lower at the throat than at the back of the neck. The top of the shirt, its
// piping and the inset were level, 2 cm above the neckband at the throat: the line of the
// collar on the neck was flat, with a dark point of the inset at each side of the neck.
// Only at the front. At the sides and the back of the neck the collar of the shirt is the
// higher of the two, with the neckband inside it: there a neckband above the collar showed
// from the side as a dark flap in front of the neck.
function belowNeckband(x, y, z, under) {
  const [top, deep, wide, middle] = NECKBAND[NECKBAND.length - 1]
  const angle = Math.atan2(y / wide, (x - middle) / deep)
  return lerp(z, Math.min(z, top + neckbandLift(angle) - under), ease(-Math.cos(angle), 0, 0.3))
}

// Cut the undershirt to the piping curve, tapering to a point beneath
// the top button. Sample the arc evenly so the fabric follows the bend
// at the neck. The inset is part of the same skinned mesh as the jersey.
function collarInset(add, shirt, front, insert) {
  // Turn the top edge under the neckband so no shirt shows through
  // the join when the camera looks down over a shoulder.
  const rows = [[0.553, 0.06, 0.066, -0.005], ...shirt.filter(([z]) => z >= TOP_BUTTON).reverse()]
  const steps = 24
  const inset = new PlaneGeometry(2, 1, steps, rows.length - 1)
  const { position, uv } = inset.attributes
  for (let i = 0; i < position.count; i++) {
    const row = rows[Math.floor(i / (steps + 1))]
    const [z, , width] = row
    const half = z === TOP_BUTTON ? 0.002 : Math.min(width, placket(z) + 0.002)
    const angle = -position.getX(i) * Math.asin(half / width)
    const [x, y] = front(row, width * Math.sin(angle), 0.0016)
    position.setXYZ(i, x, y, belowNeckband(x, y, z + 0.001 * ease(z, 0.49, 0.556), 0.003))
    uv.setXY(i, -y / 0.24, (z + x) / 0.24)
  }
  add(inset, ({ y, z }) => {
    const shadow = 0.18 * ease(Math.abs(y) - placket(z), -0.01, 0)
    return insert.clone().multiplyScalar(1 - shadow - 0.35 * ease(z, 0.487, 0.558))
  })
}

// The rows of the shirt from the belt to the collar: height, half its depth, half its width,
// and how far its middle is behind the line of the back (less than 0 is in front of it).
function shirtRows(catcher) {
  // The cloth stands out over the top of the belt and hangs 1.2 cm down over it. From the side
  // the trunk goes in from the chest to the belt, and the back goes in from the shoulder
  // blades: it was a box, 31 cm deep at the waist and 27 cm at the chest (MOTION-REFERENCES.md,
  // "Trunk, neck, hair, cap and sleeves"). At the waist the shirt is as wide as the belt.
  const shirt = [
    [0.025, 0.115, 0.156],
    // The cloth comes out over the belt in 1.5 mm of height, as a ledge. It came out in 5 mm,
    // and that slope went through the wall of the belt in a line of teeth, seen from below
    // when a man leans away. At the sides the cloth was inside the top of the belt.
    // The ledge is 2 mm lower than it was, and the roll above it is twice as full (`BLOUSE`):
    // the shirt ended in a neat level line at the top of the belt, as a tight vest.
    [0.0765, 0.1382, 0.175, -0.0045],
    [0.078, 0.151, 0.186, -0.005],
    [0.089, 0.155, 0.187, -0.005],
    [0.103, 0.156, 0.184, -0.005],
    [0.118, 0.155, 0.181, -0.005],
    [0.128, 0.153, 0.181, -0.005],
    [0.141, 0.15, 0.181, -0.005],
    [0.154, 0.147, 0.181, -0.005],
    [0.167, 0.144, 0.181, -0.005],
    [0.18, 0.1424, 0.181, -0.0056],
    [0.195, 0.1408, 0.181, -0.0064],
    [0.212, 0.1395, 0.181, -0.006],
    [0.231, 0.1393, 0.182, -0.0057],
    [0.25, 0.1406, 0.185, -0.0058],
    [0.27, 0.143, 0.19, -0.008],
    [0.294, 0.1444, 0.196, -0.0086],
    [0.317, 0.145, 0.203, -0.012],
    [0.339, 0.1447, 0.21, -0.0173],
    [0.36, 0.1448, 0.216, -0.0212],
    [0.382, 0.1452, 0.225, -0.0218],
    [0.405, 0.1415, 0.231, -0.0185],
    // From the shoulder blades the back goes forward to the neck in one slope, and the cloth
    // is highest at the neck (MOTION-REFERENCES.md, "The side outline"). The rows were as
    // deep behind the neck as in front of it, so the cloth stood 5 cm behind the neck and
    // 8 cm behind it there was a hump as high as the collar. Below the slope the back is
    // 2 cm nearer the arms, which hung in the front half of the body.
    [0.427, 0.1325, 0.238, -0.0135],
    [TOP_BUTTON, 0.121, 0.245, -0.009],
    [0.468, 0.1105, 0.25, -0.0065],
    [0.481, 0.104, 0.252, -0.006],
    [0.5, 0.093, 0.247, -0.004],
    [0.519, 0.086, 0.232, -0.007],
    [0.534, 0.0795, 0.203, -0.0085],
    [0.545, 0.079, 0.16, -0.005],
    [0.552, 0.0745, 0.118, -0.0015],
    [0.556, 0.0715, 0.088, 0.0005],
  ]
  // A catcher's pad holds his shirt flat on his belly and chest.
  if (catcher) for (const row of shirt) if (row[0] > 0.07 && row[0] < 0.35) row[1] -= row[0] < 0.15 ? 0.011 : 0.006
  return shirt
}

export function uniform(parent, style, kit, catcher, mirror, far = false) {
  const waist = far ? new Group() : part(parent, ({ loft, oval, bar, seam }) => {
    // The legs carry the outside of the seat. Close the underside
    // between them when a stride or deep squat pulls the panels apart.
    loft(kit.pants, [
      [-0.081, 0.04, 0.05],
      [-0.057, 0.083, 0.088],
      [-0.024, 0.121, 0.11],
      [0.042, 0.117, 0.145],
    ])
    const thread = new Color(kit.pants).multiplyScalar(0.74)
    for (const sign of [-1, 1]) {
      seam(thread, 0.0027, [
        [0.152, sign * 0.04, 0.006],
        [0.143, sign * 0.076, 0.01],
        [0.123, sign * 0.118, 0.013],
      ])
    }
    loft(kit.dark, [
      [0.043, 0.155, 0.191],
      [0.089, 0.151, 0.186],
    ])
    const brass = '#cfa963'
    for (const sign of [-1, 1]) {
      // A buckle of 5 cm by 3 cm. It was 7 cm by 3.5 cm, a sixth of the width of his waist.
      const y = sign * 0.025,
        z = 0.066 + sign * 0.014
      bar(brass, [-0.158, y, 0.052], [-0.158, y, 0.08], 0.0035)
      bar(brass, [-0.158, -0.025, z], [-0.158, 0.025, z], 0.0035)
    }
    bar(brass, [-0.159, -0.026, 0.066], [-0.16, 0.007, 0.066], 0.0025)
    oval(kit.dark, -0.154, 0, 0.066, 0.003, 0.024, 0.012)
    for (const y of [-0.1, 0.1]) {
      for (const side of [-1, 1])
        bar(kit.pants, [side * 0.128, y, 0.038], [side * 0.124, y, 0.094], 0.01)
    }
    if (style.plateUmpire) {
      // Twin black canvas ball bags hung from the plate umpire's belt.
      for (const side of [-1, 1]) {
        oval(kit.dark, -0.02, side * 0.215, -0.025, 0.068, 0.036, 0.105)
      }
    }
  })
  function jersey({ loft, oval, seam, add }) {
    const shirt = shirtRows(catcher)
    // Darken the collar and the folds under the breast and belt.
    const jerseyTint = cloth(kit.primary, 0.081, 0.37, true, true)
    const insert = new Color(undershirtColor(kit, style.pitcher))
    const yokeTint = kit.cut === 'yoke' ? cloth(kit.trim, 0.081, 0.37, true) : null
    loft(({ x, y, z }) => {
      const dye = (yokeTint && z > YOKE_Z ? yokeTint : jerseyTint)({ x, y, z })
      const gather = Math.exp(-(((z - 0.15) / 0.061) ** 2))
      const tension = Math.sin(108 * z + 13 * y + 1.7 * Math.sin(24 * x))
      // The shadow of the head is on the collar, not on the top of the shoulders.
      const shade = 1 - 0.23 * gather * (0.5 + 0.5 * tension) - 0.35 * ease(z, 0.487, 0.558) * (1 - ease(Math.abs(y), 0.07, 0.13))
      return dye.multiplyScalar(shade)
    }, fineTop(yokeTint ? splitAt(shirt, YOKE_Z) : shirt), 48, (v, angle) => {
      drape(v, angle)
      // Tuck the top of the chest beneath the crew neck.
      if (!kit.umpire) v.z = belowNeckband(v.x, v.y, v.z - 0.007 * ease(v.z, 0.526, 0.56) * ease(-v.x, 0, 0.04), 0.005)
    })
    if (kit.umpire) {
      // Classic umpire polo collar, short dark placket and chest pocket; no number or team crest.
      // The collar lies down on his shoulders, close round the neck.
      loft(kit.dark, [
        [0.553, 0.092, 0.133, -0.003],
        [0.555, 0.08, 0.107, -0.004],
        [0.557, 0.069, 0.078, -0.005],
        [0.56, 0.065, 0.073, -0.005],
      ], 36)
      // The placket goes up to the collar.
      seam(kit.trim, 0.006, [
        [-0.168, 0, 0.355],
        [-0.168, 0, 0.445],
        [-0.159, 0, 0.468],
        [-0.151, 0, 0.481],
        [-0.14, 0, 0.5],
        [-0.132, 0, 0.519],
        [-0.12, 0, 0.534],
        [-0.107, 0, 0.547],
      ])
      for (const z of [0.382, 0.425]) oval('#2e3640', -0.172, 0, z, 0.004, 0.006, 0.006)
      // Left breast pocket outline.
      seam('#5c85ab', 0.0035, [
        [-0.154, -0.064, 0.422],
        [-0.141, -0.142, 0.422],
        [-0.138, -0.142, 0.338],
        [-0.149, -0.064, 0.338],
      ], true)
      return
    }
    // Place piping on the actual folds, not on a straight line through them.
    for (const side of [-1, 1]) {
      const panel = shirt.slice(1, -10).map(([z, depth, width, x = 0]) => {
        const theta = side * (Math.PI / 2 + 0.33 + 0.24 * Math.sin(6 * z))
        const v = new Vector3(x + depth * Math.cos(theta), width * Math.sin(theta), z)
        drape(v, theta)
        return v.toArray()
      })
      seam(kit.trim, 0.003, panel)
    }
    // The ribbed neckband tucks into the jersey instead of sitting
    // on a horizontal disc at the top of the shoulders.
    // Its top edge turns in to the neck. An upright band met the skin at a small angle, in a
    // ragged line with dark points up the side of the neck.
    const [bandTop, , , bandMid] = NECKBAND[NECKBAND.length - 1]
    // Inside its edge the undershirt is closed, above the flat top end of the shirt. The band
    // was an open ring: when a man put his head back in a throw, the top end of the shirt
    // showed in the shirt's colour between his throat and the band, and the ends of the band
    // showed as dark points.
    loft(insert, [...NECKBAND, [bandTop + 0.004, 0.055, 0.066, bandMid], [bandTop + 0.012, 0.03, 0.036, bandMid], [bandTop + 0.014, 0.001, 0.001, bandMid]], 36, (v, a) => { v.z += neckbandLift(a) })
    const front = ([z, depth, width, x = 0], y, offset) => {
      const theta = Math.PI - Math.asin(y / width)
      const v = new Vector3(x + depth * Math.cos(theta), y, z)
      drape(v, theta)
      v.x -= offset
      return v.toArray()
    }
    shirtCut(add, kit, shirt)
    collarInset(add, shirt, front, insert)
    // Two stitched sides to the placket, opening into a short V.
    const piping = new Color(kit.primary).multiplyScalar(0.49)
    for (const side of [-1, 1]) {
      // From the top of the V to the side of the neck the piping goes round the edge of the
      // shirt. As one straight piece it lay inside the edge, and the cloth hid it from the side.
      const [rimZ, rimDeep, rimWide, rimMid] = shirt[shirt.length - 1]
      const open = front(shirt[shirt.length - 2], side * placket(shirt[shirt.length - 2][0]), 0.002)
      const from = Math.atan2(Math.abs(open[1]) / rimWide, (rimMid - open[0]) / rimDeep)
      const rim = [1, 2].map((k) => {
        const a = from + (Math.PI / 2 - from) * k / 3
        return [rimMid - 1.02 * rimDeep * Math.cos(a), side * 1.02 * rimWide * Math.sin(a), rimZ + 0.001]
      })
      const panel = [...shirt.slice(1, -1).map(row => front(row, side * placket(row[0]), 0.002)), ...rim,
        [-0.002, side * 0.09, 0.557], [0.05, side * 0.067, 0.558], [0.074, 0, 0.559],
      ].map(([x, y, z]) => [x, y, kit.umpire ? z : belowNeckband(x, y, z, 0.004)])
      seam(piping, 0.0033, panel)
      // Raise the braid over its dark backing where it turns into the V.
      const braid = panel.map(([x, y, z]) => [
        x - 0.001 - 0.0018 * ease(z, 0.41, 0.446), y + side * 0.002, z + 0.002,
      ])
      seam(kit.cut === 'piping' ? kit.trim : ivory, kit.cut === 'piping' ? 0.0042 : 0.0022, braid)
    }
    for (const row of shirt.filter(([z]) => [0.118, 0.18, 0.25, 0.317, 0.382, TOP_BUTTON].includes(z))) {
      // The club name covers the button behind it.
      if (kit.word && row[0] === 0.382) continue
      const [x, y, z] = front(row, 0, 0.003)
      oval(piping, x, y, z - 0.001, 0.003, 0.0074, 0.0074)
      oval(ivory, x - 0.002, y, z, 0.003, 0.006, 0.006)
    }
    if (kit.word) {
      // The chest protector covers a catcher's.
      if (!catcher) clubName(add, kit.word, mirror, kit, shirt)
    } else {
      // Embroidered diamond and a pair of crossed bats. Conform the
      // badge to the left breast so a raised shoulder carries it.
      const badge = (u, v, offset) => {
        const y = -0.097 + u * 0.041, z = 0.389 + v * 0.049
        const i = shirt.findIndex(row => row[0] >= z)
        const lo = shirt[i - 1], hi = shirt[i]
        const f = (z - lo[0]) / (hi[0] - lo[0])
        const row = [z, ...[1, 2, 3].map(k => (lo[k] ?? 0) * (1 - f) + f * (hi[k] ?? 0))]
        return front(row, y, offset)
      }
      for (const [tint, radius, height] of [[kit.dark, 0.006, 0.003], [ivory, 0.0034, 0.006]]) {
        seam(tint, radius, [[0, -1], [0.82, 0], [0, 1], [-0.82, 0]].map(([u,v]) => badge(u,v,height)), true)
      }
      for (const side of [-1, 1])
        seam(kit.trim, 0.003, [badge(side * 0.32, -0.42, 0.005), badge(0, 0, 0.006), badge(-side * 0.33, 0.43, 0.005)])
      oval(ivory, ...badge(0, 0.19, 0.01), 0.004, 0.007, 0.007)
    }
    if (style.number != null) jerseyBack(add, style, mirror, kit, shirt, catcher)
    if (catcher) chestProtector({ loft, seam, oval }, kit, false, shirt)
  }
  // In wide shots the Field mesh already supplies the shirt and belt.
  const draw = far ? (tools) => chestProtector(tools, kit, true, shirtRows(true)) : jersey
  // Anchor the hem to the belt. As the arm reaches, let the panel
  // above the ribs follow its own shoulder without shifting the collar.
  // Between the two, the cloth follows the back at LOIN and RIBS.
  const weights = ({ x, y, z }) => {
    // Toward the front it stays with the belt for longer. A catcher's pad holds his shirt
    // flat there.
    const belly = catcher ? 0 : 0.055 * ease(-x, 0.02, 0.11)
    // A catcher's pad is on this front too. With the cloth's old change from bone to bone, two of
    // its six rows of foam were pressed to nothing at mid-chest when he squats, and the other
    // four kept their height: a stiff pad gives the same at each of its rows.
    const front = far ? 0 : ease(-x, 0.02, 0.11)
    // From far away there is only the pad, which is stiff down to its edge.
    const hem = far ? 0.055 : 0
    // A shoulder panel of a man who stands is `STANDS` below its place in the pattern, and the
    // cloth that it holds is lower by its share of that. The bones of the back hold each
    // point by that height, where it is on the man. By its height in the pattern, the cloth
    // at the side of the chest went with the top of the chest, and the cloth at the same
    // height in the middle went with the ribs, so the two did not bend at the same height.
    const reach = panelReach(y, z)
    const stood = z + STANDS * reach
    const zones = [ease(stood, 0.088 - hem + 0.4 * belly, 0.19 - hem + belly), ease(stood, 0.17 + 0.8 * belly, 0.29 + 0.6 * belly), ease(stood, 0.28 + 0.4 * belly, 0.41)]
    // On the front, each bone lets go of the cloth at an even rate from its own height to the
    // height of the next bone (`FRONT`). When a man bends forward, the front of his shirt is
    // 10 cm shorter. With a short change from one bone to the next, half of that was in 5 cm
    // of cloth below the chest: one hard shelf across the shirt.
    const ramp = (k) => Math.max(0, Math.min(1, (stood - FRONT[k]) / (FRONT[k + 1] - FRONT[k])))
    const even = [ramp(0), ramp(1), ramp(2)]
    const [low, middle, high] = zones.map((zone, k) => zone + (even[k] - zone) * front)
    // A panel turns with the top of the chest, so it holds no more than the top of the chest
    // does. The rest of its share is in the shape of the cloth (`shapeJersey`).
    const lift = Math.min(reach, high)
    return [1 - low, low * (1 - middle), middle * (1 - high), high - lift, y < 0 ? lift : 0, y > 0 ? lift : 0]
  }
  const shaped = (point) => { const w = weights(point); return panelReach(point.y, point.z) - w[4] - w[5] }
  const [hem, loin, ribs, body, left, right] = garment(parent, draw, 6, weights)
  body.parent.name = 'jersey'
  const { geometry } = body.parent
  // The cloth of the shirt is the first piece of the jersey: one ring of points for each row.
  // The cloth over a shoulder (shoulder.js) starts on it, and moves with it there.
  const rings = fineTop(kit.cut === 'yoke' ? splitAt(shirtRows(catcher), YOKE_Z) : shirtRows(catcher))
  const pattern = far ? null : geometry.attributes.position.array.slice()
  shapeJersey(geometry, style.body, catcher, shirtRows(catcher), shaped)
  const shirt = far ? null : { at: clothAt(geometry, pattern, rings.map((row) => row[0])), weights, bones: [hem, loin, ribs, body, left, right] }
  if (shirt) cutArmholes(geometry, pattern, rings, shirt, shirtRows(catcher))
  const folds = !kit.umpire && !catcher ? jerseyFolds(body.parent) : null
  return { hem, back: [[loin, LOIN], [ribs, RIBS], [body, SHIRT]], body, shoulders: [left, right], waist, folds, shirt }
}

// The shirt has a hole for each arm, and the cloth of the shoulder (shoulder.js) starts on its
// edge. With the shirt whole under that cloth, the two were one above the other for some
// centimetres, and their line had teeth. The cloth of the shirt ends in points that are exactly
// on the edge. Trim that is all inside the hole goes too.
// A point this many times as far from the middle line as the cloth is not on the cloth.
const STANDS_OUT = 1.04
function cutArmholes(geometry, pattern, rings, shirt, rows) {
  const { index, attributes: { position, normal, color, skinIndex, skinWeight } } = geometry
  const heights = rings.map((row) => row[0])
  const cloth = CLOTH_STRIDE * rings.length
  const rowAt = (z) => {
    const found = rows.findIndex((row) => row[0] >= z)
    const i = Math.max(1, found < 0 ? rows.length - 1 : found)
    const a = rows[i - 1], b = rows[i]
    const u = Math.max(0, Math.min(1, (z - a[0]) / (b[0] - a[0])))
    return [1, 2, 3].map((k) => (a[k] ?? 0) + ((b[k] ?? 0) - (a[k] ?? 0)) * u)
  }
  // Where each point is in the pattern: columns from the side seam of its own side, and height.
  const place = (i) => {
    if (i < cloth) {
      const column = i % CLOTH_STRIDE
      return [column <= 24 ? column - 12 : column - 36, heights[Math.floor(i / CLOTH_STRIDE)], column <= 24 ? 1 : -1]
    }
    const [x, y, z] = [0, 1, 2].map((k) => pattern[3 * i + k])
    const [deep, wide, middle] = rowAt(z)
    return [(Math.atan2(Math.abs(y) / wide, (x - middle) / deep) / (2 * Math.PI)) * 48 - 12, z, Math.sign(y) || 1,
      Math.hypot((x - middle) / deep, y / wide)]
  }
  const inside = new Float32Array(position.count)
  for (let i = 0; i < position.count; i++) {
    const [columns, z, , out] = place(i)
    // A catcher's pad and its straps stand out from the shirt, over the hole. They are not
    // trim on the cloth: cut with the cloth, the caps of the pad on his shoulders had holes
    // with teeth.
    inside[i] = z > 0.25 && !(out > STANDS_OUT) ? inArmhole(columns, z) : 2
  }
  const kept = [], edge = new Set()
  for (let i = 0; i < index.count; i += 3) {
    const face = [0, 1, 2].map((k) => index.getX(i + k))
    if (face.every((j) => inside[j] < 1)) continue
    kept.push(...face)
    for (const j of face) if (inside[j] < 1 && j < cloth) edge.add(j)
  }
  geometry.setIndex(kept)
  for (const i of edge) {
    const [columns, z, side] = place(i)
    const [toColumns, toZ] = onArmhole(columns, z)
    const point = shirt.at((side > 0 ? 12 : 36) + toColumns, toZ)
    position.setXYZ(i, ...point.position.toArray())
    normal.setXYZ(i, ...point.normal.toArray())
    color.setXYZ(i, ...point.color.toArray())
    const four = shirt.weights(point.pattern).map((w, j) => [w, j]).sort((a, b) => b[0] - a[0] || a[1] - b[1]).slice(0, 4)
    const sum = four.reduce((total, [w]) => total + w, 0)
    skinIndex.setXYZW(i, ...four.map(([, j]) => j))
    skinWeight.setXYZW(i, ...four.map(([w]) => w / sum))
  }
}

// A point of the shirt's cloth: `column` goes round the body (0 at the middle of the back, 12 at
// the right side, 24 at the front, 36 at the left side) and `z` is the height of the pattern
// above the belt. It gives where the point is now, which way the cloth faces there, its colour,
// and where it was in the pattern, which is what its skin weights come from.
const CLOTH_SIDES = 48
const CLOTH_STRIDE = CLOTH_SIDES + 1
function clothAt(geometry, pattern, heights) {
  // As the cloth is now: the armholes are cut after this.
  const [position, normal, color] = ['position', 'normal', 'color'].map((name) => ({ array: geometry.attributes[name].array.slice() }))
  const read = (array, i) => new Vector3(array[3 * i], array[3 * i + 1], array[3 * i + 2])
  return (column, z) => {
    const found = heights.findIndex((h) => h >= z)
    const row = Math.max(1, found < 0 ? heights.length - 1 : found)
    const v = Math.max(0, Math.min(1, (z - heights[row - 1]) / (heights[row] - heights[row - 1])))
    const turn = ((column % CLOTH_SIDES) + CLOTH_SIDES) % CLOTH_SIDES
    const first = Math.floor(turn), u = turn - first
    // Each square of the cloth is two triangles: stay on the one the point is in.
    const blend = (array) => {
      const [a, b, c, d] = [[row - 1, first], [row - 1, first + 1], [row, first], [row, first + 1]].map(([r, c]) => read(array, r * CLOTH_STRIDE + c))
      return u + v <= 1
        ? a.clone().addScaledVector(b.sub(a), u).addScaledVector(c.sub(a), v)
        : d.clone().addScaledVector(c.sub(d), 1 - u).addScaledVector(b.sub(d), 1 - v)
    }
    return { position: blend(position.array), normal: blend(normal.array).normalize(), color: blend(color.array), pattern: blend(pattern) }
  }
}

// How much lower the collar is at the throat than at the back of the neck, m.
const COLLAR_TILT = 0.026
// How far the cloth goes up to lie on the top of the shoulder, m.
const YOKE_RISE = 0.043

// Sculpt the complete garment once in its bind pose so the buttons,
// crest, piping and number follow the same chest and waist as the cloth.
// Negative X is the front. Leave the shoulder joint and opening free.
// How square the trunk is from above, between the belt and the collar: 2 is an oval. A real
// back is flat from one shoulder blade to the other, and a chest is flat from one side to the
// other (MOTION-REFERENCES.md, "The side outline"). An oval was 3 to 5 cm in front of the
// shoulder blades, where the body came out through the cloth, and it made the chest a keel.
// How deep a fold of the shirt is, and how far the cloth stands out above the belt, as a
// share of the body's half width there (about 17 cm).
const FOLD = 0.045, BLOUSE = 0.2
// How much darker the bottom of a fold is. Less light comes into a fold, and without this
// shade a fold of 1.5 cm does not show on dark cloth in soft light.
const FOLD_SHADE = 0.38
const FLANK_SMOOTH = 0.75
// How deep in a fold a point of the shirt is, from 0 to 1. `side` is its distance from the
// middle line. The placket and the number on the back stay flat.
function foldValley(x, side, z) {
  const back = ease(x, 0.053, 0.121)
  const clear = ease(side, 0.04, 0.1) * (1 - back * (1 - ease(side, 0.105, 0.15) * (1 - ease(z, 0.16, 0.21))))
  const hang = ease(z, 0.045, 0.1) * (1 - ease(z, 0.26, 0.37))
  const wave = Math.sin(58 * z - 26 * side + 1.1 * Math.sin(31 * z + 40 * side))
  // No fold on the line of the side piping: a fold there was deeper than the cloth between
  // its two nearest columns of points, and the piping showed in short pieces.
  const round = Math.atan2(side / 0.22, x / 0.12)
  const piping = ease(Math.abs(round - (Math.PI / 2 + 0.33 + 0.24 * Math.sin(6 * z))), 0.1, 0.3)
  // At the flank a fold is seen from its end, as a tooth in the outline of the man: a valley
  // of 1.5 cm in 5 cm of height. Real cloth has a smooth line there. A fold is a quarter as
  // deep at the side seam, and has its full depth on the front and on the back.
  const flank = 1 - FLANK_SMOOTH * (1 - ease(Math.abs(round - Math.PI / 2), 0.3, 0.8))
  return Math.max(0, wave) ** 2 * hang * clear * piping * flank
}
const FLAT_BACK = 2.7, FLAT_CHEST = 2.5
// Half the width of the shirt at the points of the shoulders, before the build of the man.
const SHOULDER_END = 0.2

// The heights on the front of the shirt where the belt, the loin, the ribs and the top of the
// chest each hold all of the cloth.
const FRONT = [0.1, 0.19, 0.27, 0.45]
// The cloth that a shoulder panel holds, by its place in the pattern, and how far a panel of a
// man who stands is below its place in the pattern (the pattern has the shoulders high).
const STANDS = -0.077
const panelReach = (y, z) => ease(z, 0.29, 0.487) * ease(Math.abs(y), 0.058, 0.196)

function shapeJersey(geometry, body, padded, rows, shaped = () => 0) {
  const p = geometry.attributes.position
  const rowAt = (z) => {
    const found = rows.findIndex((row) => row[0] >= z)
    const i = Math.max(1, found < 0 ? rows.length - 1 : found)
    const a = rows[i - 1], b = rows[i]
    const u = Math.max(0, Math.min(1, (z - a[0]) / (b[0] - a[0])))
    return [1, 2, 3].map((k) => (a[k] ?? 0) + ((b[k] ?? 0) - (a[k] ?? 0)) * u)
  }
  for (let i = 0; i < p.count; i++) {
    let x = p.getX(i), y = p.getY(i)
    const z = p.getZ(i)
    const stays = shaped({ x, y, z })
    // The corners of the oval go out. The middle of the back, of the chest and of each side stay.
    const square = ease(z, 0.2, 0.36) * (1 - ease(z, 0.505, 0.55))
    if (square > 0) {
      const [deep, wide, middle] = rowAt(z)
      const u = (x - middle) / deep, v = y / wide
      const r = Math.hypot(u, v)
      if (r > 0.3) {
        // The chest goes round into the slope below the collar. With the full square up to the
        // collar, the side view had a notch there.
        const n = 2 + square * (u > 0 ? FLAT_BACK - 2 : padded ? 0 : (FLAT_CHEST - 2) * (1 - ease(z, 0.31, 0.43)))
        const grow = (r / (Math.abs(u) ** n + Math.abs(v) ** n) ** (1 / n) - 1) * ease(r, 0.3, 0.8)
        x += (x - middle) * grow
        y += y * grow
      }
    }
    const side = Math.abs(y)
    const rib = ease(z, 0.184, 0.391)
    const collar = ease(z, 0.462, 0.554)
    const taper = (1 - rib) * ease(z, 0.088, 0.27)
    const upper = rib * (1 - collar)
    const width = 1 + (body.waist - 1) * taper + (body.chest - 1) * upper
    // Continue the chest taper almost to the collar. Releasing it at
    // shoulder height creates a bump behind the neck in profile.
    const depth = 1 + (body.waist - 1) * taper +
      (body.depth - 1) * rib * (1 - ease(z, 0.505, 0.566))
    // Shoulder blades show under the kit. A loose shirt hides almost all of the chest muscles.
    const contour = Math.exp(-(((side - 0.098) / 0.075) ** 2 + ((z - 0.394) / 0.071) ** 2))
    const sternum = 1 - ease(side, 0.005, 0.057)
    const front = ease(-x, 0.04, 0.123)
    const back = ease(x, 0.053, 0.121)
    // The cloth hangs over the hollow of the loin, from the ribs to the belt.
    const loin = back * Math.exp(-(((z - 0.222) / 0.062) ** 2))
    const shape = (0.004 * back - 0.003 * front) * contour + 0.001 * front * sternum * upper + 0.002 * loin
    const flank = 1 - 0.01 * Math.exp(-(((z - 0.236) / 0.097) ** 2))
    // Lower the opening at the throat, including the piping.
    const throat = ease(z, 0.455, 0.553) * (1 - ease(side, 0.045, 0.105))
    // The base of a neck is not level: the pit of the throat is about 8 cm below the bone at
    // the back of the neck (ANSUR II). The collar goes down with it to the front.
    const tilt = COLLAR_TILT * ease(z, 0.462, 0.55) * ease(-x, -0.08, 0.075) * (1 - ease(side, 0.1, 0.17))
    // The cloth lies on the top of the shoulder, out to its point. It was 2 cm below the
    // body there, and the shoulder had the shape of a ball that came out of a slope.
    const yoke = YOKE_RISE * ease(side, 0.085, 0.175) * ease(z, 0.41, 0.52)
    const drop = throat * (0.006 + 0.017 * front) + tilt - yoke
    // The shirt ends at the point of the shoulder, and from there the head of the sleeve is the
    // surface. The shirt went 4 cm farther out, nearly level with the sleeve head, and the line
    // between the two was ragged.
    const end = ease(z, 0.39, 0.45) * Math.max(0, side - SHOULDER_END)
    y -= Math.sign(y) * 0.7 * end
    // Loose cloth hangs in folds from the chest to the belt and lies uneven over the belt
    // (MOTION-REFERENCES.md, "Cloth that hangs"). The folds are valleys only, so nothing
    // under the shirt comes through. The placket and the number on the back stay flat.
    // The roll of cloth over the belt is fullest at the front and the back. At the sides the
    // forearms hang near it.
    // At the front it is 0.6 of that: when a man bends forward the roll stays with the belt, and
    // a full one hung in front of his thighs as a lip.
    const blouse = BLOUSE * Math.exp(-(((z - 0.09) / 0.03) ** 2)) * (0.7 + 0.3 * Math.sin(4.3 * Math.atan2(y, x) + 0.6)) *
      (1 - 0.5 * ease(side, 0.1, 0.17)) * (1 - 0.4 * ease(-x, 0.03, 0.1))
    // A catcher's pad lies on the front of the shirt: no folds there.
    const valley = padded && x < 0 ? 0 : foldValley(x, side, z)
    const loose = 1 - FOLD * valley + blouse
    p.setXYZ(i, (x * depth + shape) * loose, y * width * flank * loose, z - drop - 0.5 * end + stays * STANDS)
  }
  geometry.computeVertexNormals()
}

// Two compression shapes in the jersey's rest coordinates. The side
// seams travel with the folds. The placket and back number stay clear.
// Build the normals once and let the GPU blend them with the cloth.
function jerseyFolds(mesh) {
  const g = mesh.geometry
  const { position } = g.attributes
  g.morphAttributes.position = []
  g.morphAttributes.normal = []
  for (const side of [-1, 1]) {
    const pattern = new BufferGeometry().setIndex(g.index)
    const p = position.clone()
    pattern.setAttribute('position', p)
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i), y = p.getY(i), z = p.getZ(i)
      const sideWeight = ease(side * y, 0.102, 0.176)
      const waist = ease(z, 0.091, 0.154) * (1 - ease(z, 0.221, 0.348))
      const fold = 0.007 * waist * sideWeight * Math.sin(55 * z + 17 * x + side * 0.7)
      p.setXYZ(i, x + fold * x * 6, y + fold * y * 5, z - 0.014 * waist * sideWeight)
    }
    pattern.computeVertexNormals()
    const n = pattern.attributes.normal
    g.morphAttributes.position.push(p)
    g.morphAttributes.normal.push(n)
  }
  mesh.updateMorphTargets()
  return mesh.morphTargetInfluences
}
