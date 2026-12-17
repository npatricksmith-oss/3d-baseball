import { Color, Group, Matrix4, Vector3 as V } from 'three'
import { across, ease } from './motion.js'
import { profile } from './profiles.js'
import { cloth, kits, trousers, uniform } from './uniform.js'
import { part } from './shapes.js'
import { headModel } from './head.js'
import { fist, mitt } from './hands.js'

const ivory = '#f8f7ed'

// Keep stripes and pads facing the same way as the joint. The local Z
// axis runs along the bone. Width is independent of the solved length.
function align(mesh, from, to, angle, length, width = 1) {
  const z = to.clone().sub(from)
  mesh.scale.set(width, width, z.length() / length)
  z.normalize()
  const x = across(angle).cross(z).normalize()
  const y = z.clone().cross(x)
  mesh.position.copy(from)
  mesh.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(x, y, z))
}

function legModel(rig, style, kit, side, catcher) {
  const [calf, bend, thigh, belt] = trousers(rig, style, kit, side)
  const shin = part(rig, ({ loft, oval }) => {
    const top = style.socks ? 0.306 : 0.115
    const calf = style.socks ? 0.069 : 0.052
    loft(kit.dark, [
      [-0.035, 0.043, 0.043],
      [0.061, 0.05, 0.046],
      [top - 0.008, calf, calf * 0.92],
    ])
    loft(kit.primary, [
      [top - 0.074, calf * 0.95, calf * 0.89],
      [top - 0.032, calf + 0.002, calf * 0.96],
    ])
    loft(ivory, [
      [top - 0.056, calf, calf * 0.936],
      [top - 0.048, calf + 0.002, calf * 0.95],
    ])
    if (catcher) {
      oval(kit.dark, -0.06, 0, 0.228, 0.057, 0.082, 0.214)
      oval(kit.dark, -0.057, 0, 0.437, 0.076, 0.098, 0.104)
      oval(kit.primary, -0.116, 0, 0.426, 0.027, 0.072, 0.078)
      for (const z of [0.113, 0.219, 0.325])
        loft(kit.dark, [
          [z, 0.095, 0.086],
          [z + 0.027, 0.093, 0.085],
        ])
    }
  })
  const shoe = part(rig, ({ loft, oval, bar }) => {
    // The batter pivots 13 cm ahead of the ankle. Roll the sole up
    // beyond the studs so the toe box clears the dirt on a heel lift.
    loft(ivory, [
      [-0.09, 0.106, 0.06, -0.024],
      [-0.083, 0.117, 0.066, -0.025],
      [-0.072, 0.129, 0.071, -0.029],
      [-0.055, 0.143, 0.067, -0.038],
      [-0.04, 0.144, 0.062, -0.053],
    ])
    loft(kit.dark, [
      [-0.075, 0.126, 0.071, -0.026],
      [-0.062, 0.136, 0.074, -0.034],
      [-0.047, 0.145, 0.073, -0.045],
      [-0.035, 0.151, 0.071, -0.052],
      [-0.023, 0.132, 0.068, -0.041],
      [-0.011, 0.099, 0.064, -0.02],
      [0.033, 0.067, 0.061, 0.004],
    ])
    oval(kit.primary, 0.051, 0, -0.026, 0.047, 0.066, 0.043)
    for (const sign of [-1, 1]) {
      bar(kit.trim, [-0.106, sign * 0.065, -0.055], [-0.02, sign * 0.064, -0.019], 0.005, 0.01)
      bar(kit.primary, [-0.072, sign * 0.07, -0.06], [0.017, sign * 0.065, -0.024], 0.005, 0.009)
      for (const x of [-0.116, -0.062, 0.042])
        bar(kit.dark, [x, sign * 0.029, -0.078], [x, sign * 0.029, -0.092], 0.014, 0.01)
    }
    for (let i = 0; i < 4; i++) {
      const x = -0.124 + 0.017 * i,
        z = -0.014 + 0.009 * i
      bar(ivory, [x, -0.024, z], [x + 0.012, 0.024, z + 0.005], 0.0035)
      bar(ivory, [x, 0.024, z], [x + 0.012, -0.024, z + 0.005], 0.0035)
    }
  })
  shoe.name = 'cleat'
  return ({ hip, knee, ankle, toe, heel }, waist) => {
    align(thigh, knee, hip, toe, 0.45, style.build * 0.96)
    align(shin, ankle, knee, toe, 0.45, style.build * 0.96)
    // Both trouser panels pivot on the same centre. An intermediate
    // frame preserves the volume of the knee when the heel folds up.
    calf.position.copy(knee)
    calf.quaternion.copy(shin.quaternion)
    calf.scale.copy(shin.scale)
    bend.position.copy(knee)
    bend.quaternion.copy(calf.quaternion).slerp(thigh.quaternion, 0.5)
    bend.scale.copy(calf.scale).lerp(thigh.scale, 0.5)
    // Bring the top of the seam around with the belt during a hip turn.
    belt.position.set(0, side * 0.102 * style.build, -0.45)
    belt.position.applyQuaternion(waist.quaternion).add(waist.position)
    belt.quaternion.copy(waist.quaternion)
    belt.scale.copy(waist.scale)
    shoe.position.copy(ankle)
    shoe.rotation.set(0, -heel, -toe, 'ZYX')
  }
}

function armModel(rig, style, kit, side, hitter, catcher, gloved) {
  const sleeve = (style.sleeves & (side === 1 ? 2 : 1)) !== 0
  const under = sleeve ? kit.dark : style.skin
  const upper = part(rig, ({ loft, oval }) => {
    loft(under, [
      [0, 0.056, 0.056],
      [0.086, 0.071, 0.063],
      [0.162, 0.077, 0.069],
      [0.28, 0.071, 0.065],
    ])
    oval(under, 0, 0, 0, 0.058, 0.059, 0.06)
    if (hitter && side === 1 && style.guard) {
      // Elastic above the joint and a separate cuff below it let the
      // leading elbow fold completely on a high finish.
      loft(kit.primary, [
        [0.024, 0.068, 0.064],
        [0.075, 0.076, 0.07],
      ])
      loft(kit.trim, [
        [0.036, 0.071, 0.068],
        [0.059, 0.075, 0.07],
      ])
    }
    loft(cloth(kit.primary, 0.11, 0.22), [
      [0.109, 0.084, 0.083],
      [0.151, 0.089, 0.086],
      [0.162, 0.085, 0.082],
      [0.177, 0.088, 0.084, 0.003],
      [0.208, 0.085, 0.081],
      [0.241, 0.088, 0.084, -0.003],
      [0.252, 0.085, 0.082],
      [0.286, 0.091, 0.086],
      [0.318, 0.092, 0.086],
      [0.349, 0.086, 0.081],
      [0.381, 0.072, 0.069],
      [0.402, 0.049, 0.046],
      [0.415, 0.024, 0.022],
      [0.417, 0.011, 0.01],
    ])
    loft(kit.trim, [
      [0.116, 0.086, 0.085],
      [0.126, 0.087, 0.086],
    ])
    loft(ivory, [
      [0.137, 0.088, 0.086],
      [0.146, 0.089, 0.087],
    ])
  })
  const fore = part(rig, ({ loft }) => {
    loft(under, [
      [0, 0.034, 0.036],
      [0.076, 0.039, 0.04],
      [0.162, 0.048, 0.052],
      [0.247, 0.061, 0.061],
      [0.303, 0.059, 0.058],
      [0.34, 0.052, 0.05],
    ])
    if (hitter || sleeve) {
      loft(hitter ? ivory : kit.primary, [
        [0.043, 0.046, 0.045],
        [0.113, 0.046, 0.047],
      ])
      loft(kit.dark, [
        [0.057, 0.047, 0.046],
        [0.097, 0.048, 0.048],
      ])
    }
    if (hitter && side === 1 && style.guard) {
      loft(kit.dark, [
        [0.19, 0.056, 0.058],
        [0.225, 0.065, 0.065],
        [0.321, 0.067, 0.067],
        [0.35, 0.061, 0.062],
      ])
      loft(style.team ? ivory : kit.primary, [
        [0.2, 0.061, 0.062],
        [0.216, 0.068, 0.068],
        [0.295, 0.071, 0.069],
        [0.322, 0.068, 0.068],
      ])
      loft(kit.trim, [
        [0.225, 0.069, 0.069],
        [0.234, 0.07, 0.069],
      ])
    }
  })
  const hand = gloved ? mitt(rig, catcher, style.team) : fist(rig, style, kit, hitter, side)
  return (p, arm, cap) => {
    align(upper, arm.elbow, cap, p.chest, 0.34, style.build * 0.92)
    const wrist = gloved ? hand(p, arm) : arm.hand
    align(fore, wrist, arm.elbow, p.chest, 0.34, style.build * 0.92)
    if (!gloved) hand(arm)
  }
}

export function playerRig(world, actor, mirror, gloveArm) {
  const style = profile(actor)
  const kit = kits[style.team]
  const catcher = actor.fielding && (actor.id & 127) === 2
  const rig = new Group()
  world.add(rig)
  rig.scale.x = mirror
  const { hem, body, shoulders, waist } = uniform(rig, style, kit, catcher, mirror)
  const collar = part(rig, ({ loft }) => {
    const tint = ({ x, z }) =>
      new Color(style.skin).multiplyScalar(1 - 0.42 * ease(z - x * 0.31, 0.063, 0.125))
    loft(tint, [
      [0, 0.092, 0.083],
      [0.057, 0.074, 0.071, 0.003],
      [0.08, 0.065, 0.062, 0.007],
      [0.12, 0.061, 0.058, 0.012],
      [0.155, 0.067, 0.057, 0.012],
      [0.2, 0.061, 0.059, 0.005],
    ])
  })
  const head = headModel(rig, style, kit, !actor.fielding, catcher)
  const legs = [-1, 1].map((s) => legModel(rig, style, kit, s, catcher))
  const arms = [-1, 1].map((s, i) =>
    armModel(rig, style, kit, s, !actor.fielding, catcher, actor.fielding && i === gloveArm),
  )
  return (p, t, pixelsPerMetre = Infinity) => {
    rig.visible = !!p
    if (!p) return
    waist.position.copy(p.pelvis)
    waist.rotation.z = -p.hips
    waist.scale.set(style.build, style.build * 0.96, 1)
    hem.position.copy(waist.position)
    hem.quaternion.copy(waist.quaternion)
    hem.scale.copy(waist.scale)
    align(body, p.pelvis, p.neck, p.chest, 0.52, style.build)
    align(collar, p.neck, head(p, t, pixelsPerMetre), p.head, 0.2, Math.sqrt(style.build))
    legs.forEach((move, i) => move(p.legs[i], waist))
    const down = p.pelvis.clone().sub(p.neck).setLength(0.045)
    arms.forEach((move, i) => {
      // The deltoid lies just below the neck. Translate the shoulder
      // seam with the sleeve, even as the throwing elbow rises above it.
      const arm = p.arms[i]
      const cap = arm.shoulder.clone().lerp(p.neck, 0.055).add(down)
      const panel = shoulders[i]
      panel.quaternion.copy(body.quaternion)
      panel.scale.copy(body.scale)
      const anchor = new V(0, i ? 0.19 : -0.19, 0.475)
      anchor.multiply(panel.scale).applyQuaternion(panel.quaternion)
      panel.position.copy(cap).sub(anchor)
      move(p, arm, cap)
    })
  }
}
