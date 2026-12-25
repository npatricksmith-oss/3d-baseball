import { Matrix4 as M, Vector3 as V, MathUtils } from 'three'

// Replay space is Z-up. Facing zero looks down -X and turns towards +Y.
export const { smoothstep: ease, lerp, clamp } = MathUtils
export const forward = (a) => new V(-Math.cos(a), Math.sin(a), 0)
export const across = (a) => new V(Math.sin(a), Math.cos(a), 0)
export const angle = (v) => Math.atan2(v.y, -v.x)
export const turn = (a, b, u) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * u

// Keep a second direction to control twist. Using the shortest rotation
// between the two long axes alone can spin a forearm through a half turn.
export function basis(along, hint) {
  const x = along.clone().normalize()
  const z = new V().crossVectors(x, hint).normalize()
  return new M().makeBasis(x, new V().crossVectors(z, x), z)
}

// To his right, square to his spine. A man in a dive rolls about it: `roll`
// turns his right side down.
export const sideOf = (pose, yaw) => pose.roll
  ? across(yaw).applyAxisAngle(pose.neck.clone().sub(pose.pelvis).normalize(), pose.roll)
  : across(yaw)
