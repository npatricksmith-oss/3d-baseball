// Metres in section. Depth zero is the recorded dead-ball line. Everything
// except the narrow flush threshold sits on the spectator side of that line.
export const PIT_DEEP = 3.2
export const STEP_RUN = .4
export const STEP_RISE = .3
export const PIT_STEPS = 3
export const PIT_FLOOR = -STEP_RISE * PIT_STEPS
export const BENCH_RISER = .125
export const BENCH_SEAT_Z = PIT_FLOOR + BENCH_RISER + .45
export const ROOF_THICK = .12
export const CANOPY_START = 1.95
export const RAIL_TOP = .54
export const RAIL_STEP = PIT_FLOOR + .26
export const LANDING = 1.45
export const BOARD_DEPTH = .91

// Two clear flights, each with a handrail outside either edge. Measure
// from the middle, increasing away from home, so the two clubs mirror.
export const gateOffset = length => length * .26
export const gateHalfWidth = length => Math.min(1.28, length * .08)
export const stairClearance = (length, offset) =>
  gateHalfWidth(length) - Math.abs(Math.abs(offset) - gateOffset(length))

export function railRuns(length) {
  const near = length / 2 - gateOffset(length)
  const half = gateHalfWidth(length)
  return [[.06, near - half], [near + half, length - near - half], [length - near + half, length - .06]]
}

// Walkers use the same tread heights as shoes and the modeled flights.
export function pitLevel(length, offset, depth) {
  if (stairClearance(length, offset) < 0 && depth < BOARD_DEPTH) return RAIL_STEP
  if (depth >= 2.04 && offset > 1.4 - length / 2 && offset < length / 2 - .55)
    return PIT_FLOOR + BENCH_RISER
  return -STEP_RISE * Math.min(PIT_STEPS, 1 + Math.floor(depth / STEP_RUN))
}
