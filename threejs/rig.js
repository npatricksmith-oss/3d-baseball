import { Group, Matrix4, Vector3 as V } from 'three'
import { across } from './motion.js'
import { profile } from './profiles.js'
import { cloth, kits, uniform } from './uniform.js'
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
  const thigh = part(rig, ({ loft, oval, seam }) => {
    loft(cloth(kit.pants, 0.065, 0.49), [
      [-0.026, 0.073, 0.073],
      [0.055, 0.089, 0.081],
      [0.078, 0.084, 0.079, 0.004],
      [0.097, 0.09, 0.084, -0.003],
      [0.112, 0.089, 0.081],
      [0.148, 0.102, 0.089],
      [0.281, 0.109, 0.094, -0.008],
      [0.373, 0.114, 0.098],
      [0.455, 0.104, 0.099],
    ])
    oval(kit.pants, 0, 0, 0, 0.088, 0.082, 0.087)
    seam(kit.primary, 0.007, [
      [0, side * 0.081, 0],
      [0, side * 0.087, 0.14],
      [0, side * 0.102, 0.36],
      [0, side * 0.098, 0.46],
    ])
  })
  const shin = part(rig, ({ loft, oval, seam }) => {
    const top = style.socks ? 0.306 : 0.115
    loft(kit.dark, [
      [-0.035, 0.043, 0.043],
      [0.14, 0.051, 0.049],
      [0.242, 0.075, 0.065, 0.009],
      [0.331, 0.074, 0.069],
    ])
    loft(kit.primary, [
      [top - 0.091, 0.072, 0.063],
      [top - 0.042, 0.084, 0.073],
    ])
    loft(ivory, [
      [top - 0.052, 0.084, 0.073],
      [top - 0.043, 0.085, 0.074],
    ])
    loft(kit.pants, [
      [top - 0.029, 0.079, 0.07],
      [top, 0.087, 0.079],
      [top + 0.029, 0.081, 0.074],
      [0.354, 0.085, 0.077],
      [0.45, 0.082, 0.077],
    ])
    seam(kit.primary, 0.006, [
      [0, side * 0.073, top - 0.021],
      [0, side * 0.076, 0.35],
      [0, side * 0.079, 0.45],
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
    loft(kit.dark, [
      [-0.078, 0.147, 0.067, -0.053],
      [-0.058, 0.153, 0.072, -0.05],
      [-0.034, 0.141, 0.071, -0.044],
      [-0.011, 0.099, 0.064, -0.02],
      [0.033, 0.067, 0.061, 0.004],
    ])
    loft(ivory, [
      [-0.09, 0.133, 0.063, -0.041],
      [-0.07, 0.155, 0.071, -0.051],
    ])
    oval(kit.primary, 0.049, 0, -0.026, 0.044, 0.066, 0.043)
    for (const sign of [-1, 1]) {
      bar(kit.trim, [-0.099, sign * 0.064, -0.049], [-0.018, sign * 0.064, -0.02], 0.008)
      for (const x of [-0.13, -0.07, 0.035])
        bar(kit.dark, [x, sign * 0.029, -0.078], [x, sign * 0.029, -0.093], 0.013)
    }
    for (let i = 0; i < 4; i++) {
      const x = -0.13 + 0.018 * i,
        z = -0.016 + 0.009 * i
      bar(ivory, [x, -0.024, z], [x - 0.007, 0.024, z], 0.004)
    }
  })
  return ({ hip, knee, ankle, toe, heel }) => {
    align(thigh, knee, hip, toe, 0.45, style.build * 0.96)
    align(shin, ankle, knee, toe, 0.45, style.build * 0.96)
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
    loft(cloth(kit.primary, 0.11, 0.22), [
      [0.109, 0.084, 0.083],
      [0.151, 0.089, 0.086],
      [0.162, 0.085, 0.082],
      [0.177, 0.088, 0.084, 0.003],
      [0.208, 0.085, 0.081],
      [0.241, 0.088, 0.084, -0.003],
      [0.252, 0.085, 0.082],
      [0.287, 0.092, 0.089],
      [0.336, 0.088, 0.082],
    ])
    loft(kit.trim, [
      [0.116, 0.086, 0.085],
      [0.126, 0.087, 0.086],
    ])
    loft(ivory, [
      [0.137, 0.088, 0.086],
      [0.146, 0.089, 0.087],
    ])
    oval(kit.primary, 0, 0, 0.325, 0.091, 0.088, 0.087)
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
  })
  const hand = gloved ? mitt(rig, catcher, style.team) : fist(rig, style, kit, hitter, side)
  return (p, arm) => {
    align(upper, arm.elbow, arm.shoulder, p.chest, 0.34, style.build * 0.92)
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
  const { body, waist } = uniform(rig, style, kit, catcher, mirror)
  const collar = part(rig, ({ loft }) => {
    loft(style.skin, [
      [0, 0.084, 0.08],
      [0.122, 0.064, 0.061],
      [0.2, 0.061, 0.061],
    ])
  })
  const head = headModel(rig, style, kit, !actor.fielding, catcher)
  const legs = [-1, 1].map((s) => legModel(rig, style, kit, s, catcher))
  const arms = [-1, 1].map((s, i) =>
    armModel(rig, style, kit, s, !actor.fielding, catcher, actor.fielding && i === gloveArm),
  )
  return (p, t) => {
    rig.visible = !!p
    if (!p) return
    waist.position.copy(p.pelvis)
    waist.rotation.z = -p.hips
    waist.scale.set(style.build, style.build * 0.96, 1)
    align(body, p.pelvis, p.neck, p.chest, 0.52, style.build)
    align(collar, p.neck, head(p, t), p.head, 0.2, Math.sqrt(style.build))
    legs.forEach((move, i) => move(p.legs[i]))
    arms.forEach((move, i) => move(p, p.arms[i]))
  }
}
