import * as T from 'three'
import { solveLeg } from './legs.js'

const foot = .3048
// Every park has the same mound (sim: ground.rs).
export const PITCHERS_MOUND = { rubber: 60.75 * foot, mound: 59 * foot, moundRadius: 9 * foot }
// OBR Appendix 3. Coordinates relative to the center of the 18-foot disk.
// Keep the 5 x 34 inch table flat and lose one inch per foot toward home.
// Blend the unprescribed shoulders to the circular lip. See ground.rs.
export function moundHeight(x, y, park) {
  const radius = park.moundRadius
  const dy = y - park.mound
  if (Math.abs(x) >= radius || Math.abs(dy) >= radius) return 0
  const r = Math.hypot(x, dy)
  if (r >= radius) return 0
  const front = park.rubber - .75 * foot
  const rise = Math.min(10 * foot / 12, (y - front + 10 * foot) / 12)
  const flatY = T.MathUtils.clamp(dy, front - park.mound - 6 * foot, front - park.mound + 34 * foot / 12)
  const edge = Math.hypot(2.5 * foot, flatY)
  return Math.max(0, rise) * Math.min(1, (radius - r) / (radius - edge))
}

export function moundMesh(park) {
  // The outer ring uses exactly the same 64 vertices as the hole in the turf.
  const g = new T.CircleGeometry(park.moundRadius, 64)
  const points = [0, park.mound, .264]
  const faces = []
  for (let ring = 1; ring <= 48; ring++) {
    const first = 1 + (ring - 1) * 64
    for (let i = 0; i < 64; i++) {
      const x = g.attributes.position.getX(i + 1) * ring / 48
      const y = park.mound + g.attributes.position.getY(i + 1) * ring / 48
      const z = moundHeight(x, y, park)
      points.push(x, y, z + .01 * Math.min(1, z / .04))
      const a = first + i, b = first + (i + 1) % 64
      if (ring === 1) faces.push(0, a, b)
      else faces.push(a - 64, a, b, a - 64, b, b - 64)
    }
  }
  g.setAttribute('position', new T.Float32BufferAttribute(points, 3))
  g.setAttribute('uv', new T.Float32BufferAttribute(new Float32Array(points.length / 3 * 2), 2))
  g.setIndex(faces)
  g.computeVertexNormals()
  return g
}

// Player poses are in level-ground coordinates. Raise the rig once and
// solve each leg relative to it. Keep the throwing hand on the recorded
// release point instead of lifting the pitch itself. A throw to a base
// leaves the hand after the replay's zero, at pose.releaseAt.
export function fitMound(pose, park, t) {
  const lift = moundHeight(pose.pelvis.x, pose.pelvis.y, park)
  pose.moundLift = lift
  for (const leg of pose.legs) {
    const ground = moundHeight(leg.ankle.x, leg.ankle.y, park)
    if (!ground && !lift) continue
    const delta = ground - lift
    if (leg.print) solveLeg(leg, delta)
    else {
      leg.ankle.z += delta
      leg.knee.z += delta / 2
    }
    leg.floor = delta
  }
  if (!lift) return
  for (const arm of pose.arms) {
    if (arm.ballGrip == null) continue
    const drop = lift * (1 - T.MathUtils.smoothstep(Math.abs(t - (pose.releaseAt ?? 0)), 0, .12))
    arm.hand.z -= drop
    if (arm.elbowOnMound) arm.elbow = arm.elbowOnMound
    else arm.elbow.z -= drop / 2
  }
}
