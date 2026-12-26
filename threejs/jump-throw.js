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

// The leg on his throwing side, from his hips: toward the target, out to that side, and up.
// By stature.
export const KICK = [
  [-0.4, 0.34, 0.1, -0.52], [-0.32, 0.3, 0.12, -0.48], [-0.28, 0.1, 0.18, -0.47], [-0.25, -0.14, 0.23, -0.5], [-0.22, -0.4, 0.25, -0.55],
  [-0.19, -0.56, 0.24, -0.56], [-0.16, -0.66, 0.21, -0.53], [-0.13, -0.71, 0.18, -0.49], [-0.09, -0.72, 0.16, -0.46], [-0.06, -0.7, 0.14, -0.44],
  [-0.02, -0.64, 0.12, -0.43], [0.02, -0.56, 0.11, -0.45], [0.06, -0.48, 0.1, -0.5], [0.1, -0.4, 0.1, -0.57], [0.17, -0.18, 0.1, -0.68],
  [0.25, 0.06, 0.1, -0.76],
]
// The leg he went up from hangs straight, then comes forward at the target.
export const HANG = [
  [-0.17, 0, 0.03, -0.86], [-0.13, 0.1, 0.04, -0.86], [-0.09, 0.24, 0.05, -0.83], [-0.05, 0.35, 0.06, -0.79], [-0.01, 0.43, 0.06, -0.75],
  [0.05, 0.47, 0.06, -0.74], [0.1, 0.44, 0.06, -0.76], [0.2, 0.34, 0.08, -0.82],
]
// How far the toes of each point down, in radians.
export const KICK_TOES = [[-0.4, 0.8], [-0.3, 0.7], [-0.2, 0.2], [-0.08, 0.35], [0.05, 0.6], [0.2, 0.2]]
export const HANG_TOES = [[-0.17, 1.05], [-0.12, 1], [-0.07, 0.5], [-0.02, 0.15], [0.1, 0], [0.2, 0.1]]

// How far his hips and chest are closed from the target, in degrees.
export const HIPS = [
  [-0.5, 104], [-0.4, 98], [-0.3, 92], [-0.2, 88], [-0.12, 78], [-0.06, 62], [0, 44], [0.05, 30], [0.1, 20], [0.2, 10],
]
export const CHEST = [
  [-0.5, 88], [-0.4, 88], [-0.3, 92], [-0.2, 94], [-0.13, 86], [-0.07, 68], [-0.035, 48], [0, 26], [0.04, 8], [0.1, -8], [0.2, -14],
]
// The sines of the lean of his trunk toward the target and to his glove side.
export const TRUNK = [
  [-0.5, -0.06, -0.3], [-0.36, -0.12, -0.16], [-0.27, -0.13, -0.06], [-0.2, -0.12, 0], [-0.13, -0.12, 0.05], [-0.07, -0.08, 0.13],
  [0, 0.06, 0.2], [0.05, 0.16, 0.2], [0.12, 0.24, 0.14], [0.2, 0.24, 0.08], [0.34, 0.2, 0.03], [0.55, 0.12, 0], [0.85, 0.12, 0],
]

// His arm, in the angles of throw-arm.js, until it is laid back: up from that shoulder and
// straight to the side of his cap, with no swing down and back.
export const ARM = [
  [-0.4, 46, 26, 30, 122], [-0.3, 62, 8, 48, 122], [-0.22, 82, -8, 76, 122], [-0.17, 93, -13, 92, 122], [-0.12, 101, -10, 108, 119],
  [-0.08, 106, -4, 128, 112], [-0.055, 108, 4, 150, 102], [-0.04, 106, 12, 160, 84],
]
// The glove comes off in front of that shoulder, and goes down across his chest to his ribs.
export const GLOVE = [
  [-0.4, 44, 66, 16, 112], [-0.22, 64, 72, 14, 98], [-0.16, 62, 62, 14, 106], [-0.1, 52, 46, 8, 112], [-0.05, 40, 28, 4, 114],
  [0, 32, 24, 8, 114], [0.08, 38, 38, 26, 112], [0.2, 40, 42, 32, 106], [0.36, 20, 28, 0, 90],
]

// How high his hips are over the plant, by stature: down into it, then up off his toes.
const RISES = [[-0.42, 0.88], [-0.33, 0.85], [-0.27, 0.855], [-0.22, 0.905]]
const TOE_OFF = 0.985
const LANDS = 0.94
// His hips at the release, and the ball that he lets go from there: he jumps higher for a higher
// one, and his arm reaches up for the rest.
export const FLIES = { least: 1.05, most: 1.3 }
export const highest = (ball, stature) => Math.min(FLIES.most, Math.max(FLIES.least, ball / stature - 1.14)) * stature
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
