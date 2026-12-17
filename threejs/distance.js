// At the scale of an infield overview, jersey buttons are subpixel. Batch
// the same solved poses as coloured, rounded segments in a single draw.
import * as T from 'three'
import { forward } from './motion.js'
import { kits } from './uniform.js'
import { profile } from './profiles.js'

export function distantPlayers(world, count) {
  const unit = new T.CapsuleGeometry(0.5, 1, 2, 7)
  const group = new T.InstancedMesh(unit, new T.MeshLambertMaterial(), count * 22)
  group.instanceMatrix.setUsage(T.DynamicDrawUsage)
  group.frustumCulled = false
  group.castShadow = true
  world.add(group)
  const axis = new T.Vector3(0, 1, 0)
  const segment = new T.Object3D()
  const color = new T.Color()
  function draw(actor, p) {
    const style = profile(actor)
    const kit = kits[style.team]
    const link = (a, b, radius, shade) => {
      const v = b.clone().sub(a)
      v.x *= p.mirror
      segment.position.copy(a).lerp(b, 0.5)
      segment.position.x *= p.mirror
      segment.scale.set(radius * 2, v.length() / 2 + radius * 0.63, radius * 2)
      segment.quaternion.setFromUnitVectors(axis, v.normalize())
      segment.updateMatrix()
      group.setMatrixAt(group.count, segment.matrix)
      group.setColorAt(group.count++, color.set(shade))
    }
    const above = (v, h) => v.clone().setZ(v.z + h)
    const brow = above(p.neck, 0.231)
    link(p.pelvis, above(p.pelvis, 0.052), 0.17 * style.build, kit.pants)
    link(above(p.pelvis, 0.121), p.neck, 0.198 * style.build, kit.primary)
    link(above(p.neck, 0.052), brow, 0.101, style.skin)
    link(brow, above(brow, 0.074), 0.124, actor.fielding ? kit.primary : kit.dark)
    link(brow, brow.clone().addScaledVector(forward(p.head), 0.192), 0.038, kit.dark)
    for (const [i, leg] of p.legs.entries()) {
      const { hip, knee, ankle, heel, toe } = leg
      link(hip, knee, 0.1 * style.build, kit.pants)
      const sock = knee.clone().lerp(ankle, style.socks ? 0.37 : 0.81)
      link(knee, sock, 0.085, kit.pants)
      link(sock, ankle, 0.064, kit.dark)
      const tip = above(ankle, -0.04 - 0.09 * Math.sin(heel))
      tip.addScaledVector(forward(toe), 0.16 * Math.cos(heel))
      link(ankle, tip, 0.069, kit.dark)
      const { shoulder, elbow, hand } = p.arms[i]
      link(shoulder, elbow, 0.086 * style.build, kit.primary)
      link(elbow, hand, 0.051 * style.build, style.skin)
      const glove = i === p.gloveArm
      link(
        hand,
        above(hand, 0.047),
        glove ? 0.115 : 0.061,
        glove ? '#995333' : actor.fielding ? style.skin : kit.pants,
      )
    }
  }
  return {
    begin() {
      group.count = 0
    },
    draw,
    end() {
      group.visible = group.count > 0
      group.instanceMatrix.needsUpdate = true
      if (group.instanceColor) group.instanceColor.needsUpdate = true
    },
  }
}
