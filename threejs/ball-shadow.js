import * as T from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { moundHeight } from './mound.js'

// The sun's shadow can land far from a fly or miss the shadow map entirely.
// Replace it only between bat contact and the first pickup or catch.
export function ballShadow(world, park) {
  const geometry = new T.PlaneGeometry(1, 1, 16, 16)
  const { position } = geometry.attributes
  const color = new T.Float32BufferAttribute(new Float32Array(position.count * 4).fill(1), 4)
  geometry.setAttribute('color', color)
  const material = new T.MeshBasicMaterial({
    color: 0x10131a, vertexColors: true, transparent: true, depthWrite: false, fog: false,
    polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -2,
  })
  const shadow = new T.Mesh(geometry, material)
  world.add(shadow)

  return (ball, flight, timing, eye, fovScale, height) => {
    shadow.visible = ball.visible && !!timing && flight?.start === timing.contact
    ball.castShadow = !shadow.visible
    if (!shadow.visible) return

    const { x, y, z } = ball.position
    const ground = moundHeight(x, y, park)
    const clearance = Math.max(0, z - ground - BALL_RADIUS)
    // Soften quickly over the first few metres, keeping a dark centre even at the apex.
    const lift = clearance / (clearance + 6)
    const core = 0.72 - 0.66 * lift
    material.opacity = 0.68 - 0.22 * lift
    shadow.position.set(x, y, ground + 0.003)

    // Keep the footprint legible in wide views and compensate for foreshortening
    // along the line of sight when the camera is low.
    const distance = eye.distanceTo(shadow.position)
    const pixel = distance * fovScale / height
    const width = Math.max(2.6 * BALL_RADIUS, 6 * pixel) * (1 + 1.5 * lift)
    const stretch = Math.min(3, Math.sqrt(distance / Math.max(0.001, eye.z - ground)))
    const yaw = Math.atan2(eye.y - y, eye.x - x)
    shadow.rotation.z = yaw
    shadow.scale.set(width * stretch, width, 1)

    // Drape the same soft disc over the mound so the slope can't cut it in half.
    const cos = Math.cos(yaw), sin = Math.sin(yaw)
    for (let i = 0; i < position.count; i++) {
      const u = position.getX(i), v = position.getY(i)
      color.setW(i, 1 - T.MathUtils.smoothstep(2 * Math.hypot(u, v), core, 1))
      const dx = u * shadow.scale.x, dy = v * shadow.scale.y
      position.setZ(i, moundHeight(x + cos * dx - sin * dy, y + sin * dx + cos * dy, park) - ground)
    }
    position.needsUpdate = color.needsUpdate = true
  }
}
