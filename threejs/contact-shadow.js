import * as T from 'three'
import { soleHeight } from './legs.js'
import { forward } from './motion.js'

// The directional shadow alone can detach from the sole in a wide shot.
// Fade a short ambient shadow under each cleat as it comes off the dirt.
export function contactShadows(world, count) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 64
  const ctx = canvas.getContext('2d')
  const shade = ctx.createRadialGradient(32, 32, 0, 32, 32, 32)
  shade.addColorStop(0, 'rgba(27, 18, 18, .76)')
  shade.addColorStop(0.40, 'rgba(32, 20, 21, .38)')
  shade.addColorStop(1, 'rgba(32, 20, 21, 0)')
  ctx.fillStyle = shade
  ctx.fillRect(0, 0, 64, 64)
  const material = new T.MeshBasicMaterial({
    map: new T.CanvasTexture(canvas),
    transparent: true,
    depthWrite: false,
    polygonOffset: true,
    polygonOffsetFactor: -1,
    polygonOffsetUnits: -2,
  })
  const stamps = new T.InstancedMesh(new T.PlaneGeometry(1, 1), material, count * 2)
  stamps.frustumCulled = false
  stamps.instanceMatrix.setUsage(T.DynamicDrawUsage)
  world.add(stamps)
  const shoe = new T.Object3D()
  return {
    begin() {
      stamps.count = 0
    },
    draw({ legs, mirror, moundLift = 0 }) {
      for (const { ankle, toe, heel, floor = 0 } of legs) {
        // A high heel can still have weight on the toe. Follow the
        // lowest stud and shorten the contact patch as the foot rolls.
        const height = ankle.z - soleHeight(heel) - floor
        const near = 1 - T.MathUtils.smoothstep(height, 0, 0.26)
        if (near <= 0) continue
        shoe.position.copy(ankle).addScaledVector(forward(toe), 0.052 + 0.065 * Math.sin(heel))
        shoe.position.x *= mirror
        shoe.position.z = floor + moundLift + 0.002
        shoe.rotation.z = -toe * mirror
        shoe.scale.set((0.56 - 0.21 * Math.abs(Math.sin(heel))) * near, 0.3 * near, 1)
        shoe.updateMatrix()
        stamps.setMatrixAt(stamps.count++, shoe.matrix)
      }
    },
    end() {
      stamps.instanceMatrix.needsUpdate = true
    },
  }
}
