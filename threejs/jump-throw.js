// The jump throw of an infielder deep in the hole (`jump` on a catch). He takes the ball
// backhand on the run, away from first base, and has no time to stop and set his feet. He
// plants the foot on his glove side, swings the other knee up past it, goes straight up
// and throws over the top in the air. That other leg kicks out behind him, away from the target.
// He is still in the air when the ball is gone, and lands on the foot he took off from.
// Read frame by frame from six MLB plays: see MOTION-REFERENCES.md. Times are seconds
// from the release. The tables have the same shape as those of run-throw.js.
export const jumps = (event) => Boolean(event?.jump) && event.throwAt != null && Boolean(event.target) &&
  !event.bag && !event.diving && !event.riseAt && !event.touches?.length && !event.tags?.length

// The foot he goes up from comes down well in front of him on his way, and is under him as he
// leaves the ground. Then he lands on it this far in front of his hips.
export const PLANT = { land: -0.36, under: -0.17, off: -0.17, ahead: 0.24 }

// The leg on his throwing side, from that hip: toward the target, out to that side, and up.
// By stature.
export const KICK = [
  [-0.44, 0.48, 0.06, -0.6], [-0.38, 0.38, 0.08, -0.48], [-0.33, 0.18, 0.13, -0.45], [-0.29, -0.04, 0.2, -0.46], [-0.26, -0.26, 0.24, -0.49], [-0.22, -0.48, 0.24, -0.48],
  [-0.18, -0.62, 0.21, -0.44], [-0.14, -0.7, 0.17, -0.41], [-0.1, -0.73, 0.14, -0.43], [-0.06, -0.68, 0.12, -0.5], [-0.02, -0.59, 0.11, -0.58], [0.03, -0.47, 0.1, -0.67],
  [0.08, -0.35, 0.1, -0.74], [0.14, -0.22, 0.1, -0.8], [0.2, -0.1, 0.1, -0.83], [0.3, 0.06, 0.1, -0.83]
]
// The leg he went up from hangs straight, then comes forward at the target.
export const HANG = [
  [-0.17, 0, 0, -0.875], [-0.13, 0.08, 0, -0.872], [-0.09, 0.2, 0, -0.855], [-0.05, 0.31, 0, -0.822], [-0.01, 0.4, 0, -0.782],
  [0.05, 0.44, 0, -0.76], [0.1, 0.42, 0, -0.77], [0.16, 0.34, 0.02, -0.81], [0.24, 0.24, 0.03, -0.84]
]
// How far the toes of each point down, in radians.
export const KICK_TOES = [[-0.4, 0.8], [-0.3, 0.7], [-0.2, 0.2], [-0.08, 0.35], [0.05, 0.6], [0.2, 0.2]]
export const HANG_TOES = [[-0.17, 1.05], [-0.13, 1], [-0.09, 0.5], [-0.05, 0.15], [0.1, 0], [0.2, 0.1]]

// How far his hips and chest are closed from the target, in degrees.
export const HIPS = [
  [-0.5, 104], [-0.4, 98], [-0.3, 92], [-0.2, 86], [-0.13, 74], [-0.08, 56], [-0.04, 38], [0, 22], [0.05, 9], [0.1, 1], [0.2, -3],
]
export const CHEST = [
  [-0.5, 88], [-0.4, 88], [-0.3, 92], [-0.2, 94], [-0.13, 84], [-0.08, 66], [-0.045, 43], [-0.02, 23], [0, 9], [0.04, -10], [0.09, -23], [0.15, -30], [0.22, -28],
]
// The sines of the lean of his trunk toward the target and to his glove side.
export const TRUNK = [
  [-0.5, 0.02, -0.3], [-0.36, 0.08, -0.16], [-0.27, 0.08, -0.06], [-0.2, 0.05, 0], [-0.13, 0.04, 0.06], [-0.07, 0.08, 0.17],
  [-0.02, 0.17, 0.27], [0.03, 0.25, 0.27], [0.09, 0.28, 0.18], [0.16, 0.24, 0.1], [0.34, 0.2, 0.03], [0.55, 0.12, 0], [0.85, 0.12, 0],
]

// His arm, in the angles of throw-arm.js, until it is laid back: up from that shoulder and
// straight to the side of his cap, with no swing down and back.
export const ARM = [
  [-0.4, 44, 26, 20, 122], [-0.3, 54, 14, 30, 124], [-0.22, 72, -4, 44, 128], [-0.17, 87, -14, 58, 130], [-0.12, 98, -15, 84, 127],
  [-0.08, 104, -10, 114, 119], [-0.055, 106, -2, 142, 109], [-0.04, 107, 5, 158, 100], [-0.025, 107, 14, 160, 78], [-0.012, 107, 22, 140, 52],
]
// The glove comes off in front of that shoulder, and goes down across his chest to his ribs.
export const GLOVE = [
  [-0.4, 44, 66, 16, 112], [-0.22, 62, 72, 24, 100], [-0.16, 58, 62, 40, 112], [-0.1, 46, 48, 48, 118], [-0.05, 38, 36, 50, 120],
  [0, 34, 34, 54, 118], [0.05, 40, 42, 62, 110], [0.1, 52, 54, 66, 96], [0.16, 62, 62, 62, 84], [0.26, 50, 50, 40, 86], [0.38, 20, 28, 0, 90],
]

// How high his hips are over the plant, by stature: down into it, then up off his toes.
const RISES = [[-0.42, 0.88], [-0.33, 0.85], [-0.27, 0.855], [-0.22, 0.905]]
const TOE_OFF = 0.985
const LANDS = 0.94
// His hips at the release, and the ball that he lets go from there: he jumps higher for a higher
// one, and his arm reaches up for the rest.
export const FLIES = { least: 1.05, most: 1.3 }
export const highest = (ball, stature) => Math.min(FLIES.most, Math.max(FLIES.least, ball / stature - 1.05)) * stature
const G = 9.81
// From the moment he leaves the ground his hips fly as any thrown body does, through `high`
// at the release: [seconds, metres], and when he comes down.
export function flight(high, stature) {
  const from = TOE_OFF * stature
  const up = -PLANT.off
  const speed = (high - from) / up + 0.5 * G * up
  const at = (s) => from + speed * s - 0.5 * G * s * s
  const time = (speed + Math.sqrt(speed ** 2 + 2 * G * (from - LANDS * stature))) / G
  const keys = [0, 0.2, 0.4, 0.6, 0.8, 1].map((u) => [PLANT.off + u * time, at(u * time)])
  return {
    lands: PLANT.off + time,
    heights: [...RISES.map(([s, z]) => [s, z * stature]), ...keys, [PLANT.off + time + 0.09, 0.84 * stature], [PLANT.off + time + 0.4, 0.9 * stature]],
  }
}
