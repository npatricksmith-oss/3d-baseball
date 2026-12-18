import { Euler, Matrix4, Vector3 } from 'three'
import { geometry } from './shapes.js'

const ivory = '#f8f7ed'

export function drawCleat({ loft, oval, bar }, kit) {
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
}

// Use the same rings and studs as the rendered shoe. The nearest bag
// is a 46 cm square rotated 45 degrees with a 26 mm rounded shoulder.
let vertices
const vertex = new Vector3()
const rotation = new Euler()
const matrix = new Matrix4()

export function cleatRise({ ankle, toe, heel, bank }, offset) {
  vertices ??= geometry((draw) => drawCleat(draw, {})).attributes.position
  offset.z = ankle.z
  matrix.makeRotationFromEuler(rotation.set(bank, -heel, -toe, 'ZYX')).setPosition(offset)
  let rise = -Infinity
  for (let j = 0; j < vertices.count; j++) {
    const { x, y, z } = vertex.fromBufferAttribute(vertices, j).applyMatrix4(matrix)
    if (z + rise >= 0.09) continue
    const u = Math.max(0, Math.abs(x + y) / Math.SQRT2 - 0.204)
    const v = Math.max(0, Math.abs(x - y) / Math.SQRT2 - 0.204)
    const r2 = 0.026 ** 2 - u * u - v * v
    if (r2 > 0) rise = Math.max(rise, 0.064 + Math.sqrt(r2) - z)
  }
  return Math.min(0.09, rise)
}
