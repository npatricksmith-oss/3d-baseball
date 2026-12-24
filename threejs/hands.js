import { Color, Group } from 'three'
import { part } from './shapes.js'

// Pocket at the origin, opening toward local -X. Close the fingers and
// thumb independently so the web folds around the intercepted ball.
// Catchers wear a round padded mitt and first basemen a long scoop, neither
// with separate fingers. Everyone else wears a glove with four of them.
export function mitt(parent, position, team) {
  const catcher = position === 2
  const glove = new Group()
  parent.add(glove)
  const colors = {
    leather: team ? '#8c482d' : '#b36a32',
    binding: team ? '#301c1a' : '#482419',
    trim: '#d2975c',
  }
  const make = catcher ? catchersMitt : position === 3 ? firstMitt : fieldersGlove
  const { fingers, thumb } = make(glove, colors)
  glove.name = 'mitt'
  return (p, arm) => {
    glove.position.copy(arm.hand)
    glove.scale.set(1, (p.gloveArm ? -1 : 1) * (catcher ? 1.14 : 1), catcher ? 1.07 : 1)
    glove.quaternion.setFromRotationMatrix(p.glove.frame)
    fingers.rotation.y = -p.glove.close * 0.73
    fingers.rotation.x = -p.glove.close * 0.4
    thumb.rotation.z = p.glove.close * 0.81
  }
}

function fieldersGlove(glove, { leather, binding, trim }) {
  const hide = new Color(leather)
  // Keep the old palm plane and the contact edges of the thumb and
  // fingers. The back tapers into a wrist opening below four stalls.
  const back = ({ y, z }) => hide.clone().multiplyScalar(
    0.48 + 0.27 * Math.cos(136 * (y - 0.11 * z)) ** 2 - 0.8 * Math.abs(y))
  part(glove, ({ loft, oval, seam, bar }) => {
    loft(back, [
      [-0.121, 0.017, 0.051, 0.073],
      [-0.101, 0.029, 0.076, 0.069],
      [-0.077, 0.041, 0.093, 0.062],
      [-0.046, 0.042, 0.106, 0.051],
      [-0.012, 0.035, 0.109, 0.041],
      [0.022, 0.026, 0.091, 0.034, -0.015],
      [0.054, 0.017, 0.065, 0.021, -0.035],
    ], 20)
    // Cupped heel, palm and padded wrist strap.
    oval('#60321e', 0.028, 0, -0.016, 0.024, 0.08, 0.069)
    oval(binding, 0.094, 0, -0.075, 0.012, 0.062, 0.033)
    const strap = [-0.073, -0.045, 0, 0.045, 0.073].map(y =>
      [0.108 - 5 * y * y, y, -0.099 + 1.4 * y * y])
    seam(leather, 0.017, strap)
    for (const dz of [-0.009, 0.009])
      seam(trim, 0.0017, strap.map(([x, y, z]) => [x + 0.014, y, z + dz]))
    oval(binding, 0.124, 0, -0.1, 0.004, 0.029, 0.012)
    // The leather ridges stop short of the hinge and fold with the
    // fingers above it. Stitches cross the welts along the outside.
    for (let i = 0; i < 4; i++) {
      const y = -0.092 + 0.036 * i
      const base = 0.57 * y + 0.013
      const welt = [[0.089, base, -0.064], [0.088, 0.72 * y, -0.031],
        [0.061, 0.91 * y, 0.005], [0.036, y, 0.032]]
      seam(leather, 0.018, welt)
      seam(binding, 0.0028, welt.map(([x,y,z]) => [x + 0.011, y - 0.012, z]))
      for (const [x, across, z] of welt.slice(0, 3))
        bar(trim, [x + 0.016, across - 0.016, z - 0.003], [x + 0.019, across - 0.006, z + 0.003], 0.0016)
    }
    // Open H web with a doubled crossbar and contrasting laces.
    for (const z of [0.013, 0.078, 0.094])
      seam(binding, 0.008, [[0, 0.008, z], [-0.005, 0.056, z], [-0.017, 0.107, z - 0.014]])
    for (const y of [0.044, 0.074]) {
      bar(leather, [0.008, y, -0.026], [-0.01, y, 0.096], 0.008)
      for (const z of [0.012, 0.085])
        bar(trim, [-0.018, y - 0.007, z - 0.009], [-0.018, y + 0.007, z + 0.009], 0.0024)
    }
  })
  const fingers = part(glove, ({ oval, seam, bar }) => {
    for (let i = 0; i < 4; i++) {
      const y = -0.093 + 0.036 * i
      const z = 0.044 + 0.008 * i
      oval(leather, 0.008, y, z, 0.034, 0.029, 0.081, -0.32, 0.29 - 0.115 * i)
      seam(binding, 0.0035, [[0.041, y, 0.017], [0.034, y, z + 0.008],
        [0.011, y - 0.012, z + 0.057], [-0.012, y - 0.014, z + 0.073]])
      bar(trim, [0.018, y - 0.014, z + 0.049], [0.01, y, z + 0.061], 0.0026)
      bar(trim, [-0.04, y - 0.012, z + 0.049], [-0.04, y, z + 0.06], 0.0035)
    }
    seam(binding, 0.009, [
      [-0.012, -0.12, 0],
      [-0.037, -0.115, 0.09],
      [-0.036, -0.055, 0.124],
      [-0.029, 0.019, 0.133],
    ])
  })
  const thumb = part(glove, ({ oval, seam }) => {
    oval(leather, -0.003, 0.098, -0.011, 0.044, 0.041, 0.123, -0.39, -0.25)
    seam(binding, 0.008, [
      [-0.036, 0.089, -0.078],
      [-0.046, 0.13, 0.031],
      [-0.051, 0.112, 0.086],
    ])
  })
  return { fingers, thumb }
}

// The parts a mitt without separate fingers shares with any other: the back
// of the hand, the padded heel and the wrist strap.
function mittBack(glove, { leather, binding, trim }, spread) {
  const hide = new Color(leather)
  const shade = ({ y }) => hide.clone().multiplyScalar(0.82 - 0.9 * Math.abs(y))
  part(glove, ({ loft, oval, seam, pad }) => {
    loft(shade, [
      [-0.121, 0.017, 0.051, 0.073],
      [-0.101, 0.029, 0.076, 0.069],
      [-0.077, 0.041, 0.094 * spread, 0.062],
      [-0.046, 0.042, 0.108 * spread, 0.051],
      [-0.012, 0.036, 0.109 * spread, 0.041],
      [0.022, 0.028, 0.095 * spread, 0.033, -0.012],
      [0.044, 0.021, 0.078, 0.026, -0.024],
      [0.057, 0.013, 0.06, 0.022, -0.032],
      [0.063, 0.004, 0.036, 0.021, -0.034],
    ], 24)
    // The pocket is worn dark where the ball lands.
    pad(({ y, z }) => hide.clone().multiplyScalar(0.44 + 26 * (y * y + (z + 0.012) ** 2)),
      [0, -0.016], [0.022, 0.086 * spread, 0.074], (y, z) => 1.6 * (y * y + Math.max(0, z) ** 2) - 0.024 - 0.6 * heel(z))
    oval(binding, 0.094, 0, -0.075, 0.012, 0.062, 0.033)
    const strap = [-0.073, -0.045, 0, 0.045, 0.073].map((y) =>
      [0.108 - 5 * y * y, y, -0.099 + 1.4 * y * y])
    seam(leather, 0.017, strap, false, 8)
    for (const dz of [-0.009, 0.009])
      seam(trim, 0.0017, strap.map(([x, y, z]) => [x + 0.016, y, z + dz]))
    oval(binding, 0.127, 0, -0.1, 0.004, 0.029, 0.012)
  })
}

// Below the hinge the leather runs back toward the wrist, so a closed mitt
// stays in one piece at the heel.
const heel = (z) => 0.62 * (Math.hypot(Math.min(0, z), 0.018) - 0.018)

// The fingers fold over this pad, so no gap opens across the back of the hand.
const knuckles = (pad, color, across) =>
  pad(color, [-0.03, 0.006], [0.031, across, 0.05], (y, z) => 1.4 * (y + 0.02) ** 2 - 0.012 - 0.3 * heel(z))

// The stuffed roll around a rim, rounded off where it ends.
function roll({ seam, oval }, color, rim, radius) {
  seam(color, radius, rim, false, 8)
  for (const end of [rim[0], rim.at(-1)]) oval(color, ...end, radius, radius, radius)
}

// Lace along a rim, a stitch every few centimetres.
function lacing(seam, color, rim, out) {
  for (let i = 0; i + 1 < rim.length; i++) {
    const [a, b] = [rim[i], rim[i + 1]]
    const mid = a.map((v, k) => (v + b[k]) / 2)
    seam(color, 0.0022, [
      [mid[0] - out, mid[1], mid[2]],
      [mid[0], mid[1] + 0.35 * (b[1] - a[1]), mid[2] + 0.35 * (b[2] - a[2])],
      [mid[0] + out, mid[1], mid[2]],
    ])
  }
}

function catchersMitt(glove, colors) {
  const { leather, binding, trim } = colors
  const hide = new Color(leather)
  mittBack(glove, colors, 1)
  const cup = (y, z) => 2.6 * ((y + 0.01) ** 2 + Math.max(0, z) ** 2) - 0.006 - heel(z)
  const on = (y, z, x = 0) => [x - cup(y, z), y, z]
  // Thick stuffing all the way round, in one piece from the heel to the web.
  const fingers = part(glove, (draw) => {
    const { seam, pad } = draw
    pad(({ y, z }) => hide.clone().multiplyScalar(0.62 + 0.38 * Math.min(1, 62 * (y * y + z * z))),
      [-0.041, 0.034], [0.021, 0.08, 0.09], cup, 0.3)
    const rim = [[0.012, 0.121], [-0.025, 0.127], [-0.066, 0.113], [-0.098, 0.082], [-0.115, 0.042], [-0.118, 0], [-0.108, -0.036]]
    roll(draw, leather, rim.map(([y, z]) => on(y, z)), 0.019)
    seam(binding, 0.0042, rim.map(([y, z]) => on(y * 0.87, z * 0.87, -0.018)))
    lacing(seam, trim, rim.map(([y, z]) => on(y * 1.02, z * 1.02)), 0.02)
    knuckles(pad, hide.clone().multiplyScalar(0.55), 0.085)
    // Two long seams on the back show where the four fingers lie together.
    for (const y of [-0.064, -0.022])
      seam(binding, 0.0032, [0, 0.035, 0.07, 0.098].map((z) => on(y * (1 - z), z, 0.021 - 0.9 * z * z)))
  })
  const thumb = part(glove, (draw) => {
    const { seam, bar, pad } = draw
    pad(leather, [0.083, -0.004], [0.031, 0.037, 0.093], cup, -0.22)
    const rim = [[0.088, -0.066], [0.112, -0.03], [0.12, 0.012], [0.113, 0.054], [0.092, 0.091]]
    roll(draw, leather, rim.map(([y, z]) => on(y, z)), 0.018)
    seam(binding, 0.0042, rim.map(([y, z]) => on(y * 0.87, z * 0.87, -0.018)))
    lacing(seam, trim, rim.map(([y, z]) => on(y * 1.02, z * 1.02)), 0.019)
    // The closed web, laced at the top between the thumb and the fingers.
    pad(() => hide.clone().multiplyScalar(0.7), [0.05, 0.079], [0.008, 0.045, 0.033], cup, -0.5)
    seam(binding, 0.0055, [[0.012, 0.117], [0.05, 0.109], [0.09, 0.082]].map(([y, z]) => on(y, z)), false, 6)
    for (const u of [-0.02, -0.004, 0.012])
      for (const x of [-0.008, 0.008])
        bar(binding, on(0.018 + u * 0.4, 0.092 + u, x), on(0.084 + u * 0.4, 0.062 + u, x), 0.003)
  })
  return { fingers, thumb }
}

function firstMitt(glove, colors) {
  const { leather, binding, trim } = colors
  const hide = new Color(leather)
  mittBack(glove, colors, 0.97)
  // Longer than it is wide, thin at the tip, curved like a scoop.
  const cup = (y, z) => 3.1 * (y + 0.03) ** 2 + 1.1 * Math.max(0, z) ** 2 - 0.004 - heel(z)
  const on = (y, z, x = 0) => [x - cup(y, z), y, z]
  const fingers = part(glove, (draw) => {
    const { seam, pad } = draw
    pad(({ z }) => hide.clone().multiplyScalar(0.7 + 2.2 * Math.max(0, Math.min(0.13, z))),
      [-0.046, 0.055], [0.016, 0.069, 0.103], cup, 0.12)
    const rim = [[0.018, 0.142], [-0.012, 0.158], [-0.046, 0.158], [-0.081, 0.136], [-0.103, 0.094], [-0.113, 0.048], [-0.114, 0], [-0.105, -0.034]]
    roll(draw, leather, rim.map(([y, z]) => on(y, z)), 0.0125)
    seam(binding, 0.0038, rim.map(([y, z]) => on(y * 0.88, z * 0.92, -0.013)))
    lacing(seam, trim, rim.map(([y, z]) => on(y * 1.015, z * 1.015)), 0.0135)
    knuckles(pad, hide.clone().multiplyScalar(0.55), 0.08)
    for (const y of [-0.076, -0.046, -0.016])
      seam(binding, 0.003, [0, 0.04, 0.08, 0.122].map((z) => on(y * (1 - z), z, 0.017 - 0.55 * z * z)))
  })
  const thumb = part(glove, (draw) => {
    const { seam, bar, pad } = draw
    pad(leather, [0.08, 0.004], [0.027, 0.032, 0.1], cup, -0.16)
    const rim = [[0.086, -0.068], [0.106, -0.03], [0.113, 0.016], [0.107, 0.062], [0.088, 0.108]]
    roll(draw, leather, rim.map(([y, z]) => on(y, z)), 0.0125)
    seam(binding, 0.0038, rim.map(([y, z]) => on(y * 0.88, z * 0.92, -0.013)))
    lacing(seam, trim, rim.map(([y, z]) => on(y * 1.015, z * 1.015)), 0.0135)
    // One long post up the web with short crossbars.
    seam(binding, 0.0075, [[0.044, 0.02], [0.05, 0.07], [0.052, 0.128]].map(([y, z]) => on(y, z)), false, 6)
    seam(binding, 0.0075, [[0.018, 0.14], [0.052, 0.134], [0.088, 0.108]].map(([y, z]) => on(y, z)), false, 6)
    for (const z of [0.046, 0.07, 0.094, 0.116])
      bar(leather, on(0.016, z + 0.008), on(0.092, z - 0.012), 0.0065)
  })
  return { fingers, thumb }
}
