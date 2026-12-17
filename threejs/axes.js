import { Vector3 as V, MathUtils } from 'three'

// Replay space is Z-up. Facing zero looks down -X and turns towards +Y.
export const { smoothstep: ease, lerp, clamp } = MathUtils
export const forward = (a) => new V(-Math.cos(a), Math.sin(a), 0)
export const across = (a) => new V(Math.sin(a), Math.cos(a), 0)
export const angle = (v) => Math.atan2(v.y, -v.x)
export const turn = (a, b, u) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * u
