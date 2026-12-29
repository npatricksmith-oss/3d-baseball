import { BufferGeometry, Color, Float32BufferAttribute, MeshLambertMaterial } from 'three'
import { ease, lerp } from './axes.js'
import { cleatWhite } from './cleat.js'
import { undershirtColor } from './uniform.js'

// Keep the actual weighted silhouette at infield scale. The exported Field
// mesh has one attribute per uniform panel and a cap bound to the head.
// Only the colour buffer differs between roster slots.
const ivory = '#fff9e9'
const fieldMaterial = new MeshLambertMaterial({ vertexColors: true })
// The edges of the clothes are straight lines in the rest pose, not the edges of the few
// triangles: those gave a torn shirt, torn sleeves and torn trousers (MOTION-REFERENCES.md,
// "The far body"). Each point has a second colour for the far side of its line (`other`, with
// the distance to the line in `cut`), and the belt's colour for a band (`belt`, `band`).
fieldMaterial.onBeforeCompile = (shader) => {
  shader.vertexShader = shader.vertexShader
    .replace('#include <common>', `#include <common>
      attribute vec3 other;
      attribute vec3 belt;
      attribute vec4 numeral;
      attribute float cut;
      attribute float band;
      varying vec3 vOther;
      varying vec3 vBelt;
      varying vec4 vNumeral;
      varying vec3 vRest;
      varying float vCut;
      varying float vBand;`)
    .replace('#include <color_vertex>', `#include <color_vertex>
      vOther = other;
      vBelt = belt;
      vNumeral = numeral;
      vRest = position;
      vCut = cut;
      vBand = band;`)
  shader.fragmentShader = shader.fragmentShader
    .replace('#include <common>', `#include <common>
      varying vec3 vOther;
      varying vec3 vBelt;
      varying vec4 vNumeral;
      varying vec3 vRest;
      varying float vCut;
      varying float vBand;
      // The lit bars of each digit: top, top right, bottom right, bottom, bottom left, top
      // left, middle.
      const int BARS[10] = int[10](63, 6, 91, 79, 102, 109, 125, 7, 127, 111);
      float bar(vec2 q, vec2 low, vec2 high, vec2 soft) {
        vec2 inside = smoothstep(low - soft, low + soft, q) * (1.0 - smoothstep(high - soft, high + soft, q));
        return inside.x * inside.y;
      }
      // How much of this point of the back is covered by the number. A digit is 1 high.
      float backNumber(vec2 q, int bars, vec2 soft) {
        float w = ${(DIGIT_HALF / DIGIT_HIGH).toFixed(4)}, t = ${(DIGIT_STROKE / DIGIT_HIGH).toFixed(4)};
        float on = 0.0;
        if ((bars & 1) != 0) on = max(on, bar(q, vec2(-w, 0.0), vec2(w, t), soft));
        if ((bars & 2) != 0) on = max(on, bar(q, vec2(w - t, 0.0), vec2(w, 0.5 + 0.5 * t), soft));
        if ((bars & 4) != 0) on = max(on, bar(q, vec2(w - t, 0.5 - 0.5 * t), vec2(w, 1.0), soft));
        if ((bars & 8) != 0) on = max(on, bar(q, vec2(-w, 1.0 - t), vec2(w, 1.0), soft));
        if ((bars & 16) != 0) on = max(on, bar(q, vec2(-w, 0.5 - 0.5 * t), vec2(t - w, 1.0), soft));
        if ((bars & 32) != 0) on = max(on, bar(q, vec2(-w, 0.0), vec2(t - w, 0.5 + 0.5 * t), soft));
        if ((bars & 64) != 0) on = max(on, bar(q, vec2(-w, 0.5 - 0.5 * t), vec2(w, 0.5 + 0.5 * t), soft));
        return on;
      }`)
    .replace('#include <color_fragment>', `
      float cutWide = max(fwidth(vCut), 1e-5);
      vec3 kitColor = mix(vOther, vColor.rgb, smoothstep(-cutWide, cutWide, vCut));
      float bandWide = max(fwidth(vBand), 1e-5);
      kitColor = mix(kitColor, vBelt, 1.0 - smoothstep(-bandWide, bandWide, abs(vBand) - ${BELT_HALF.toFixed(4)}));
      if (vNumeral.a > -0.5 && vRest.z < 0.0) {
        float value = floor(vNumeral.a + 0.5);
        float turned = value > 99.5 ? -1.0 : 1.0;
        value -= value > 99.5 ? 100.0 : 0.0;
        float count = value > 9.5 ? 2.0 : 1.0;
        // From behind, the first digit is on the side of the left arm (x above 0).
        float across = 0.5 * count - turned * vRest.x / ${DIGIT_PITCH.toFixed(4)};
        float down = (${NUMBER_TOP.toFixed(4)} - vRest.y) / ${DIGIT_HIGH.toFixed(4)};
        if (across > 0.0 && across < count && down > -0.1 && down < 1.1) {
          float place = floor(across);
          float digit = count > 1.5 ? (place < 0.5 ? floor(value / 10.0) : mod(value, 10.0)) : value;
          vec2 q = vec2((fract(across) - 0.5) * ${(DIGIT_PITCH / DIGIT_HIGH).toFixed(4)}, down);
          // A 1 is in the middle of its place, not at the right edge.
          if (abs(digit - 1.0) < 0.5) q.x += ${((DIGIT_HALF - 0.5 * DIGIT_STROKE) / DIGIT_HIGH).toFixed(4)};
          kitColor = mix(kitColor, vNumeral.rgb, backNumber(q, BARS[int(digit + 0.5)], max(vec2(fwidth(across) * ${(DIGIT_PITCH / DIGIT_HIGH).toFixed(4)}, fwidth(down)), vec2(1e-5))));
        }
      }
      diffuseColor.rgb *= kitColor;`)
}
fieldMaterial.customProgramCacheKey = () => 'field-kit'

// The lines of the kit in the rest pose of the model, m (y is up, z is forward). They are
// where the near body has them on the standing man.
// The top of the belt, where the shirt ends, and half the height of the belt.
const BELT_TOP = 1.004
const BELT_HALF = 0.0215
// The collar: its height at the middle of the neck, and how much it goes down to the front.
const COLLAR = [1.507, 0.42]
// The upper arm, from the shoulder joint to the elbow, and where the sleeve ends along it.
const SHOULDER = [0.195, 1.395, 0.02]
const ELBOW = [0.365, 1.204, 0.017]
const SLEEVE_END = 0.198
// The lower edge of knee trousers, and the top of the shoe.
const KNEE_HEM = 0.365
const SHOE_TOP = 0.09
// The lower leg, from the knee to the ankle. Long trousers are loose round it.
const KNEE = [0.15, 0.514, 0.029]
const ANKLE = [0.199, 0.072, 0.017]

// The number on the back, as on the near body: the height of its top, the height of a
// digit, half its width, the width of its bars, and the distance from one digit to the next.
const NUMBER_TOP = 1.355
const DIGIT_HIGH = 0.188
const DIGIT_HALF = 0.044
const DIGIT_STROKE = 0.028
const DIGIT_PITCH = 0.12

const armAxis = ELBOW.map((v, i) => v - SHOULDER[i])
const armLength = Math.hypot(...armAxis)
// How far a point is along the upper arm of its side, from the shoulder joint.
const alongArm = (x, y, z) =>
  ((Math.abs(x) - SHOULDER[0]) * armAxis[0] + (y - SHOULDER[1]) * armAxis[1] + (z - SHOULDER[2]) * armAxis[2]) / armLength
const collarAt = (z) => COLLAR[0] - COLLAR[1] * (z - 0.02)

// The model's foot is bare, with toes. A shoe has one round cap over them: put the points of
// the toes on that cap.
const TOE_CAP = { middle: [0.207, 0.028, 0.1], size: [0.05, 0.034, 0.095] }
function shoes(position, normal, panels) {
  const shod = position.clone(), smooth = normal.clone()
  const { middle, size } = TOE_CAP
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i), y = position.getY(i), z = position.getZ(i)
    if (panels.getX(i) !== 2 || y > 0.09 || z < 0.1) continue
    const side = Math.sign(x)
    const d = [(side * x - middle[0]) / size[0], (y - middle[1]) / size[1], (z - middle[2]) / size[2]]
    const r = Math.hypot(...d) || 1
    const on = ease(z, 0.1, 0.122)
    shod.setXYZ(i,
      side * lerp(side * x, middle[0] + size[0] * d[0] / r, on),
      Math.max(0, lerp(y, middle[1] + size[1] * d[1] / r, on)),
      lerp(z, middle[2] + size[2] * d[2] / r, on))
    // The cap is smooth: its light is that of the round shape, not of the toes.
    const n = d.map((v, k) => v / size[k])
    const length = Math.hypot(...n) || 1
    smooth.setXYZ(i,
      lerp(normal.getX(i), side * n[0] / length, on),
      lerp(normal.getY(i), n[1] / length, on),
      lerp(normal.getZ(i), n[2] / length, on))
  }
  return { position: shod, normal: smooth }
}

// The model is a slim man in the seat: 90 cm round on a man of 1.87 m, and players of that
// height are 105 (ANSUR II). The far body gets wider hips and a seat that is deeper behind, to
// the size of the near body's trousers. Each is [from, full from, full to, to] in height of
// the rest pose, then how much. The thighs are wider for a player too (`fittedBody`), and that
// makes the belt wider: `WAIST` takes the belt back in. The model's waist at the navel is 82 cm
// round on that man, and the men of the survey are 91 (32 cm wide, 22 deep): `NAVEL` makes it
// 88, so that the far body is not a slim man from the belt up. The knee stays as it is.
const HIPS = [0.8, 0.91, 0.93, 0.985, 0.14]
const SEAT = [0.76, 0.82, 0.87, 0.94, 0.5]
const WAIST = [0.95, 0.99, 1.04, 1.09, -0.07]
const NAVEL = [1.02, 1.09, 1.13, 1.24, 0.125]
const SEAT_MIDDLE = 0.02
const WAIST_MIDDLE = 0.05
const swell = ([from, full, to, end], y) => ease(y, from, full) * (1 - ease(y, to, end))
function fullSeat(position, panels) {
  const shaped = position.clone()
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i), y = position.getY(i), z = position.getZ(i)
    if (y < SEAT[0] || y > NAVEL[3]) continue
    // Each point of a level moves by its place alone, whatever its panel, so that points which
    // two panels share stay together. The arms and the hands are farther out and stay.
    const trunk = 1 - ease(Math.abs(x), 0.22, 0.27)
    const waist = 1 + trunk * (WAIST[4] * swell(WAIST, y) + NAVEL[4] * swell(NAVEL, y))
    shaped.setX(i, x * (1 + trunk * HIPS[4] * swell(HIPS, y)) * waist)
    const deep = z < SEAT_MIDDLE ? SEAT_MIDDLE + (z - SEAT_MIDDLE) * (1 + trunk * SEAT[4] * swell(SEAT, y)) : z
    shaped.setZ(i, WAIST_MIDDLE + (deep - WAIST_MIDDLE) * waist)
  }
  return shaped
}

// Long trousers are straight from the knee to the shoe. The model's leg is a bare calf and
// ankle there. One shape for all men who wear them.
let straightLegs
const shod = []
function longTrousers(position, panels) {
  if (straightLegs) return straightLegs
  straightLegs = position.clone()
  const axis = ANKLE.map((v, i) => v - KNEE[i])
  const length = Math.hypot(...axis)
  for (let i = 0; i < position.count; i++) {
    const panel = panels.getX(i)
    const x = position.getX(i), y = position.getY(i), z = position.getZ(i)
    if ((panel !== 1 && panel !== 2 && panel !== 7) || y > KNEE[1] || y < SHOE_TOP - 0.01) continue
    const side = Math.sign(x)
    const t = ((side * x - KNEE[0]) * axis[0] + (y - KNEE[1]) * axis[1] + (z - KNEE[2]) * axis[2]) / length ** 2
    const u = Math.max(0, Math.min(1, t))
    const at = KNEE.map((v, k) => v + axis[k] * u)
    const dx = side * x - at[0], dz = z - at[2]
    const r = Math.hypot(dx, dz)
    if (r < 1e-5) continue
    // The cloth is 7 cm from the middle of the leg at the knee and 6 cm at the shoe.
    const cloth = 0.07 - 0.01 * u
    const grow = Math.max(1, lerp(1, cloth / r, ease(u, 0.05, 0.3)))
    straightLegs.setX(i, side * (at[0] + dx * grow))
    straightLegs.setZ(i, at[2] + dz * grow)
  }
  return straightLegs
}
export function fieldKit(player, style, kit, hitter, gloveArm, mirror = 1) {
  const { pants, dark, primary } = kit
  const undershirt = undershirtColor(kit, style.pitcher)
  const palette = [
    primary,
    pants,
    style.pitcher ? undershirt : dark,
    style.skin,
    style.sleeves & 1 ? undershirt : style.skin,
    style.sleeves & 2 ? undershirt : style.skin,
    hitter ? '#f2eee2' : style.skin,
    style.socks ? kit.gear ?? dark : pants,
    hitter || style.umpire ? kit.gear ?? dark : kit.cap ?? primary,
  ].map((shade) => new Color(shade))
  const sleeve = new Color(kit.sleeve ?? primary)
  const yoke = new Color(kit.trim)
  const sock = new Color(kit.gear ?? dark)
  const boot = new Color(cleatWhite)
  const sole = new Color(0x595956)
  const hair = new Color(style.hair ?? '#3a2a1c')
  const belt = new Color(dark)
  const original = player.geometry
  const { _panel: panels, ...attributes } = original.attributes
  const colors = new Float32Array(panels.count * 3)
  const others = new Float32Array(panels.count * 3)
  const belts = new Float32Array(panels.count * 3)
  const numerals = new Float32Array(panels.count * 4).fill(-1)
  const numeral = new Color(kit.numeral ?? ivory).multiplyScalar(0.95)
  const worn = style.umpire || style.number == null || style.number === '' ? -1 : Number(style.number)
  const digits = Number.isInteger(worn) && worn >= 0 && worn < 100 ? worn : -1
  const cuts = new Float32Array(panels.count).fill(1)
  const bands = new Float32Array(panels.count).fill(9)
  // Carry the deep shadows under the cap, sleeves and belt into the
  // one-draw field mesh, where the shadow map cannot resolve them.
  const shade = new Color()
  const long = !style.socks && !style.umpire
  for (let i = 0; i < panels.count; i++) {
    const panel = panels.getX(i)
    const y = attributes.position.getY(i)
    const z = attributes.position.getZ(i)
    const wide = attributes.position.getX(i)
    const x = Math.abs(wide)
    const shirtLight = 0.9 - 0.21 * (1 - ease(y, 1.04, 1.21))
    const legLight = 0.94 - 0.25 * ease(y, 0.78, 1.06) * (1 - ease(x, 0.03, 0.17))
    const skinLight = 0.98 - 0.32 * ease(y, 1.62, 1.7) - 0.29 * (1 - ease(y, 1.51, 1.59))
    let light = 1, otherLight = 1
    if (panel === 0) light = shirtLight
    if (panel === 1) light = legLight
    if (panel === 3) light = skinLight
    if (panel === 4 || panel === 5) light -= 0.26 * ease(y, 1.21, 1.31)
    // Panel 2 includes both socks and shoes. Keep the white upper and
    // dark sole visible when switching to the single-draw field mesh.
    let color = palette[panel]
    // The colour on the far side of this point's line, and the distance to the line.
    let other = color, cut = 1
    // Panel 0 is the shirt with its sleeves. Colored sleeves and shoulders
    // tell a club from across the field. Lettering is too small to draw here.
    const shirt = kit.cut === 'yoke' && y > 1.41 ? yoke : palette[0]
    const arm = palette[wide > 0 ? 4 : 5]
    const leg = palette[1]
    const lower = long ? leg : style.socks ? palette[7] : leg
    if (panel === 0 && x > 0.2 && y > 1.2) {
      // A sleeve ends in one line across the arm.
      color = sleeve
      other = arm
      cut = SLEEVE_END - alongArm(x, y, z)
    } else if (panel === 0 && y > 1.25) {
      // The collar is one line round the neck, lower at the throat.
      color = shirt
      other = palette[3]
      otherLight = skinLight
      cut = collarAt(z) - y
    } else if (panel === 0) {
      other = leg
      otherLight = legLight
      cut = y - BELT_TOP
    }
    if (panel === 4 || panel === 5) {
      other = sleeve
      otherLight = 0.9
      cut = alongArm(x, y, z) - SLEEVE_END
    }
    if (panel === 3) {
      // Hair below the cap: the back of the head down to the nape, and short over the ear.
      const grown = ease(y, 1.572, 1.598) * (1 - ease(z, 0.005, 0.05))
      color = palette[3].clone().lerp(hair, 0.92 * grown)
      other = shirt
      otherLight = 0.9
      cut = y - collarAt(z)
    }
    if (panel === 1) {
      if (y > 0.7 || long) {
        other = palette[0]
        otherLight = shirtLight
        cut = BELT_TOP - y
      } else {
        other = lower
        cut = y - KNEE_HEM
      }
    }
    if (panel === 7) {
      color = lower
      if (!long) {
        other = leg
        cut = KNEE_HEM - y
      }
    }
    if (panel === 2 && y < 0.7) {
      // Socks and shoes. Long trousers go down to the top of the shoe.
      color = long ? leg : kit.gear ? sock : palette[2]
      if (!style.umpire) {
        other = y < 0.003 ? sole : boot
        cut = y - SHOE_TOP
        if (y < 0.003) color = sole
      }
    } else if (panel === 2 && y < 1.2) {
      // The dark piece at the waist is under the shirt, the belt and the trousers.
      color = palette[0]
      other = leg
      light = shirtLight
      otherLight = legLight
      cut = y - BELT_TOP
    }
    // Every point of the trunk and the thighs has its height from the belt, so that the band
    // is exact in each triangle.
    if (panel <= 2 && y > 0.3 && y < 1.25 && x < 0.27) bands[i] = y - (BELT_TOP - BELT_HALF)
    shade.copy(color).multiplyScalar(light).toArray(colors, i * 3)
    shade.copy(other).multiplyScalar(otherLight === 1 && other === color ? light : otherLight).toArray(others, i * 3)
    shade.copy(belt).multiplyScalar(0.92).toArray(belts, i * 3)
    cuts[i] = cut
    // A mirrored man has his number the right way round: 100 more says so.
    if (panel === 0) numerals.set([numeral.r, numeral.g, numeral.b, digits < 0 || mirror > 0 ? digits : digits + 100], i * 4)
  }
  // Panel 8 is the field cap, including its bill. The catcher wears a
  // separate helmet. Panel 6 includes both hands. Hide the glove hand as
  // on the close model, so its fingertips never emerge through the web.
  // In the bind pose the left arm is on the positive X side.
  const geometry = new BufferGeometry()
  if (style.catcher || gloveArm != null) {
    const indices = []
    for (let i = 0; i < original.index.count; i += 3) {
      const a = original.index.getX(i)
      const panel = panels.getX(a)
      if (panel === 8 && style.catcher) continue
      if (panel === 6 && (attributes.position.getX(a) > 0 ? 0 : 1) === gloveArm) continue
      indices.push(a, original.index.getX(i + 1), original.index.getX(i + 2))
    }
    geometry.setIndex(indices)
  } else geometry.setIndex(original.index)
  for (const [key, attribute] of Object.entries(attributes)) geometry.setAttribute(key, attribute)
  // An umpire keeps the model's own seat. One shape for all players, one for all umpires.
  const crew = style.umpire ? 1 : 0
  shod[crew] ??= shoes(crew ? attributes.position : fullSeat(attributes.position, panels), attributes.normal, panels)
  geometry.setAttribute('position', long ? longTrousers(shod[crew].position, panels) : shod[crew].position)
  geometry.setAttribute('normal', shod[crew].normal)
  geometry.setAttribute('color', new Float32BufferAttribute(colors, 3))
  geometry.setAttribute('other', new Float32BufferAttribute(others, 3))
  geometry.setAttribute('belt', new Float32BufferAttribute(belts, 3))
  geometry.setAttribute('numeral', new Float32BufferAttribute(numerals, 4))
  geometry.setAttribute('cut', new Float32BufferAttribute(cuts, 1))
  geometry.setAttribute('band', new Float32BufferAttribute(bands, 1))
  player.geometry = geometry
  player.material = fieldMaterial
}
