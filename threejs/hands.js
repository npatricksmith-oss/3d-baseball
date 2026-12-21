import { Color, Group } from 'three'
import { part } from './shapes.js'

// Pocket at the origin, opening toward local -X. Close the fingers and
// thumb independently so the web folds around the intercepted ball.
export function mitt(parent, catcher, team) {
  const glove = new Group()
  parent.add(glove)
  const leather = team ? '#945039' : '#bf763c'
  const binding = team ? '#361e20' : '#522d21'
  const trim = '#d8a16a'
  const hide = new Color(leather)
  // Separate the leather stalls and darken the valleys between them.
  // Keep the pocket and the outer edge at the measured tag positions.
  const back = ({ y, z }) => {
    const panel = Math.cos(161 * (y + 0.19 * z))
    return hide.clone().multiplyScalar(0.43 + 0.09 * panel - 1.23 * Math.abs(y))
  }
  part(glove, ({ oval, seam, bar }) => {
    oval(back, 0.056, 0, -0.022, 0.062, 0.116, 0.113)
    oval(leather, 0.049, 0, 0, 0.048, 0.111, 0.109)
    oval('#683819', 0.027, 0, 0, 0.025, 0.08, 0.076)
    oval(binding, 0.078, 0, -0.081, 0.034, 0.087, 0.033)
    // Curved welts run from the wrist strap to the fingertips.
    for (const y of [-0.076, -0.038, 0, 0.038, 0.076]) {
      const ridge = [-0.055, -0.024, 0.01, 0.04, 0.065].map(z => {
        const lateral = y - 0.1 * z
        const r = 1 - (lateral / 0.116) ** 2 - ((z + 0.022) / 0.113) ** 2
        return [0.056 + 0.062 * Math.sqrt(Math.max(0, r)), lateral, z]
      })
      seam(binding, 0.0026, ridge)
      // Paired lacing stitches across the finger welts.
      for (const [x, across, z] of ridge.slice(1, 4))
        bar(trim, [x + 0.002, across - 0.004, z - 0.003], [x + 0.002, across + 0.004, z + 0.003], 0.0016)
    }
    const strap = [-0.081, -0.055, 0, 0.055, 0.081].map(y =>
      [0.113 - 3.65 * y * y, y, -0.08 + 1.85 * y * y])
    seam(binding, 0.016, strap)
    seam(trim, 0.0022, strap.map(([x, y, z]) => [x + 0.014, y, z + 0.007]))
    for (const z of [0.024, 0.059, 0.094])
      seam(binding, 0.012, [
        [0, 0, z],
        [-0.005, 0.042, z],
        [-0.012, 0.093, z - 0.026],
      ])
    for (const y of [0.04, 0.072]) bar(leather, [0, y, 0], [-0.01, y, 0.097], 0.008)
  })
  const fingers = part(glove, ({ oval, seam, bar }) => {
    for (let i = 0; i < 4; i++) {
      const y = -0.093 + 0.036 * i
      const z = 0.044 + 0.008 * i
      oval(leather, 0.008, y, z, 0.034, 0.029, 0.081, -0.32, 0.29 - 0.115 * i)
      bar(binding, [0.041, y, 0.017], [0.011, y - 0.012, z + 0.067], 0.004)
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
