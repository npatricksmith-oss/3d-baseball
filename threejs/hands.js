import { Color, Group } from 'three'
import { part } from './shapes.js'

// Pocket at the origin, opening toward local -X. Close the fingers and
// thumb independently so the web folds around the intercepted ball.
export function mitt(parent, catcher, team) {
  const glove = new Group()
  parent.add(glove)
  const leather = team ? '#8c482d' : '#b36a32'
  const binding = team ? '#301c1a' : '#482419'
  const trim = '#d2975c'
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
