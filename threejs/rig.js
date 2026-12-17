import * as T from 'three'
import { mesh } from './field.js'

const navy = '#122339',
  white = '#f5f2e9',
  skin = '#bb764d'
const axis = new T.Vector3(0, 1, 0)
export function playerRig(world, defense = false) {
  const kit = defense ? '#1755a0' : '#d53925'
  const rig = new T.Group()
  world.add(rig)
  function oval(parent, color, x, y, z, a, b, c) {
    const part = mesh(parent, new T.SphereGeometry(1, 24, 16), color, x, y, z)
    part.scale.set(a, b, c)
    return part
  }
  function link(color, a, b) {
    const part = mesh(rig, new T.CylinderGeometry(b, a, 1, 16), color)
    return (from, to) => {
      const dir = to.clone().sub(from)
      part.position.copy(from).lerp(to, 0.5)
      part.scale.y = dir.length()
      part.quaternion.setFromUnitVectors(axis, dir.normalize())
    }
  }
  const waist = oval(rig, white, 0, 0, 0, 0.16, 0.205, 0.14)
  const belt = oval(rig, navy, 0, 0, 0, 0.17, 0.21, 0.057)
  const jersey = oval(rig, kit, 0, 0, 0, 0.17, 0.24, 0.335)
  const buckle = oval(rig, '#cca067', 0, 0, 0, 0.018, 0.04, 0.028)
  for (const z of [-0.38, -0.14, 0.1, 0.34, 0.58]) {
    oval(jersey, white, -Math.sqrt(1 - z * z), 0, z, 0.046, 0.034, 0.023)
  }
  const collar = link(skin, 0.09, 0.085)
  const helmet = new T.Group()
  rig.add(helmet)
  oval(helmet, skin, 0, 0, 0, 0.132, 0.119, 0.159)
  oval(helmet, skin, -0.124, 0, -0.014, 0.026, 0.024, 0.035)
  oval(helmet, kit, 0.012, 0, 0.071, 0.158, 0.148, 0.128)
  oval(helmet, kit, -0.146, 0, 0.063, 0.122, 0.14, 0.017)
  for (const side of [-1, 1]) {
    oval(helmet, navy, -0.119, side * 0.046, 0.01, 0.01, 0.013, 0.012)
    if (!defense) oval(helmet, kit, 0, side * 0.117, 0, 0.064, 0.027, 0.089)
  }
  const limbs = [0, 1].map((i) => {
    const thigh = link(white, 0.116, 0.085),
      shin = link(white, 0.087, 0.06),
      sock = link(navy, 0.074, 0.057)
    const kneeBall = oval(rig, white, 0, 0, 0, 0.088, 0.088, 0.088)
    const shoe = new T.Group()
    rig.add(shoe)
    oval(shoe, navy, -0.053, 0, -0.022, 0.158, 0.073, 0.067)
    oval(shoe, white, -0.055, 0, -0.073, 0.158, 0.074, 0.02)
    const shadow = oval(rig, '#673e2d', 0, 0, 0.009, 0.19, 0.093, 0.003)
    const sleeve = link(kit, 0.097, 0.078),
      upper = link(navy, 0.078, 0.064),
      fore = link(skin, 0.069, 0.046)
    const cap = oval(rig, kit, 0, 0, 0, 0.098, 0.098, 0.098)
    const joint = oval(rig, navy, 0, 0, 0, 0.067, 0.067, 0.067)
    const glove = new T.Group()
    rig.add(glove)
    const bare = oval(
      glove,
      defense ? skin : white,
      0,
      0,
      0,
      0.061,
      0.06,
      0.062,
    )
    const mitt = new T.Group()
    glove.add(mitt)
    if (defense) {
      mitt.scale.y = i ? -1 : 1
      oval(mitt, '#693517', 0, 0, 0, 0.086, 0.125, 0.13)
      for (let j = -2; j <= 2; j++) {
        const finger = oval(
          mitt,
          '#ae602c',
          -0.025,
          j * 0.047,
          0.058,
          0.059,
          0.033,
          0.106,
        )
        finger.rotation.x = -j * 0.14
      }
      oval(mitt, '#442715', -0.074, 0, 0.014, 0.025, 0.086, 0.094)
    }
    return (
      { hip, knee, ankle, toe, heel },
      { shoulder, elbow, hand },
      gloved,
    ) => {
      thigh(hip, knee)
      shin(knee, ankle)
      sock(knee.clone().lerp(ankle, 0.44), ankle)
      kneeBall.position.copy(knee)
      shoe.position.copy(ankle)
      shoe.rotation.set(0, -heel, -toe, 'ZYX')
      shadow.position.copy(ankle).setZ(0.009)
      shadow.rotation.z = -toe
      cap.position.copy(shoulder)
      const seam = shoulder.clone().lerp(elbow, 0.62)
      sleeve(shoulder, seam)
      upper(seam, elbow)
      fore(elbow, hand)
      joint.position.copy(elbow)
      mitt.visible = gloved
      bare.visible = !gloved
      glove.position.copy(hand)
      glove.rotation.z = -toe
    }
  })
  return (p) => {
    rig.visible = !!p
    if (!p) return
    rig.scale.x = p.mirror
    waist.position.copy(p.pelvis)
    waist.rotation.z = -p.hips
    belt.position.copy(p.pelvis)
    belt.position.z += 0.068
    belt.rotation.z = -p.hips
    buckle.position.copy(belt.position)
    buckle.position.x -= 0.166 * Math.cos(p.hips)
    buckle.position.y += 0.166 * Math.sin(p.hips)
    buckle.rotation.z = -p.hips
    jersey.position.copy(p.pelvis).lerp(p.neck, 0.55)
    const spine = p.neck.clone().sub(p.pelvis).normalize()
    jersey.quaternion.setFromUnitVectors(new T.Vector3(0, 0, 1), spine)
    jersey.rotateZ(-p.chest)
    helmet.position.copy(p.neck).addScaledVector(spine, 0.217)
    helmet.rotation.z = -p.head
    collar(p.neck, helmet.position)
    limbs.forEach((move, i) =>
      move(p.legs[i], p.arms[i], defense && i === (p.gloveArm ?? 0)),
    )
  }
}
