import { Group, Matrix4, Quaternion, Vector3 as V } from 'three'
import { part } from './shapes.js'

const up = new V(0, 0, 1)

// Pocket at the origin, opening toward local -X. Close the fingers and
// thumb independently so the web folds around the intercepted ball.
export function mitt(parent, catcher, team) {
  const glove = new Group()
  parent.add(glove)
  const leather = team ? '#945039' : '#bf763c'
  const binding = team ? '#361e20' : '#522d21'
  const trim = '#e6af73'
  part(glove, ({ oval, seam, bar }) => {
    oval(binding, 0.056, 0, -0.022, 0.062, 0.116, 0.113)
    oval(leather, 0.049, 0, 0, 0.048, 0.111, 0.109)
    oval('#683819', 0.027, 0, 0, 0.025, 0.08, 0.076)
    oval(binding, 0.078, 0, -0.081, 0.034, 0.087, 0.033)
    bar(trim, [0.107, -0.032, -0.082], [0.107, 0.032, -0.082], 0.01)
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
  return (p, arm) => {
    glove.position.copy(arm.hand)
    glove.scale.set(1, (p.gloveArm ? -1 : 1) * (catcher ? 1.14 : 1), catcher ? 1.07 : 1)
    glove.rotation.set(p.glove.tilt, 0, -p.glove.angle, 'ZYX')
    fingers.rotation.y = -p.glove.close * 0.73
    fingers.rotation.x = -p.glove.close * 0.4
    thumb.rotation.z = p.glove.close * 0.81
    // The forearm ends at the cuff, behind the pocket and its web.
    return new V(0.076, 0, -0.068).applyQuaternion(glove.quaternion).add(arm.hand)
  }
}

// The replay hand anchor is the ball centre. Rest the palm behind that
// point and uncurl the fingers as the ball leaves the throwing hand.
function throwingHand(parent, skin, side) {
  const wrist = new Group()
  parent.add(wrist)
  wrist.scale.y = side
  part(wrist, ({ oval }) => {
    oval(skin, 0.045, 0, 0, 0.058, 0.025, 0.049)
    oval(skin, 0.025, -0.022, 0.031, 0.042, 0.017, 0.019, 0.35, 0, 0.44)
  })
  const fingers = part(wrist, ({ oval }) => {
    for (let i = 0; i < 4; i++) {
      const z = i * 0.021 - 0.031
      const length = [0.05, 0.067, 0.075, 0.069][i]
      oval(skin, -0.013, 0, z, 0.026, 0.012, 0.011, 0, 0, 0.15)
      oval(skin, -length * 0.69, -0.014, z, length * 0.39, 0.01, 0.01, 0, 0, 0.55)
    }
  })
  fingers.position.x = 0.009
  const inward = new V(1, 0, 0)
  return ({ hand, elbow, open = 0.35 }) => {
    const arm = elbow.clone().sub(hand).normalize()
    wrist.position.copy(hand).addScaledVector(arm, 0.032 * (1 - open))
    wrist.quaternion.setFromUnitVectors(inward, arm)
    fingers.rotation.z = 1.22 * (1 - open)
  }
}

export function fist(parent, style, kit, hitter, side) {
  if (!hitter) return throwingHand(parent, style.skin, side)
  const palm = '#efece1'
  const hand = part(parent, ({ oval, bar }) => {
    oval(palm, 0.026, 0, 0, 0.035, 0.047, 0.055)
    for (let i = 0; i < 4; i++) {
      const z = i * 0.023 - 0.035
      oval(palm, -0.009, 0.019, z, 0.037, 0.024, 0.013)
      oval(palm, -0.032, -0.003, z, 0.014, 0.031, 0.012)
      bar(kit.dark, [-0.035, 0.023, z], [-0.028, 0.032, z], 0.006)
    }
    oval(palm, 0, -0.032, 0.019, 0.042, 0.017, 0.019, 0.38)
    oval(kit.primary, 0.056, 0, 0, 0.009, 0.033, 0.031)
    bar('#fff9e6', [0.065, -0.017, -0.009], [0.065, 0.016, 0.009], 0.006)
  })
  hand.scale.y = side
  return ({ hand: pos, elbow, grip, release }) => {
    hand.position.copy(pos)
    const arm = elbow.clone().sub(pos).normalize()
    const relaxed = new Quaternion().setFromUnitVectors(up, arm)
    if (!grip || release >= 1) hand.quaternion.copy(relaxed)
    else {
      const y = grip.clone().cross(arm).normalize()
      const x = y.clone().cross(grip)
      hand.quaternion
        .setFromRotationMatrix(new Matrix4().makeBasis(x, y, grip))
        .slerp(relaxed, release)
    }
  }
}
