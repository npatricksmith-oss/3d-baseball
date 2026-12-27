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
// leaves the ground. Then he lands on it this far in front of his hips at the target, and runs on over it.
export const PLANT = { land: -0.36, under: -0.17, off: -0.17, ahead: 0.1 }

// The leg on his throwing side, from that hip: toward the target, out to that side, and up.
// By stature.
export const KICK = [
  [-0.44, 0.38, -0.14, -0.56], [-0.38, 0.24, -0.18, -0.46], [-0.33, 0.06, -0.1, -0.47], [-0.29, -0.12, 0.05, -0.53], [-0.26, -0.27, 0.14, -0.55], [-0.22, -0.48, 0.22, -0.5],
  [-0.18, -0.63, 0.2, -0.43], [-0.14, -0.69, 0.18, -0.405], [-0.1, -0.71, 0.14, -0.42], [-0.06, -0.66, 0.12, -0.51], [-0.02, -0.58, 0.11, -0.6], [0.03, -0.46, 0.1, -0.7],
  [0.08, -0.33, 0.1, -0.77], [0.14, -0.18, 0.1, -0.82], [0.2, -0.07, 0.1, -0.84], [0.3, 0.06, 0.1, -0.83]
]
// The leg he went up from hangs straight, then comes forward at the target.
export const HANG = [
  [-0.17, 0, 0, -0.875], [-0.13, 0.04, 0, -0.875], [-0.09, 0.1, 0, -0.87], [-0.05, 0.18, 0, -0.857], [-0.01, 0.26, 0, -0.836],
  [0.05, 0.33, 0, -0.81], [0.1, 0.34, 0, -0.805], [0.16, 0.31, 0.02, -0.82], [0.24, 0.24, 0.03, -0.84]
]
// How far the toes of each point down, in radians.
export const KICK_TOES = [[-0.4, 0.8], [-0.3, 0.7], [-0.2, 0.2], [-0.08, 0.35], [0.05, 0.6], [0.2, 0.2]]
// How far that knee and foot are turned out from his hips, in radians: the knee comes up to the
// side, not in front of him.
export const KICK_OUT = [[-0.4, 0], [-0.31, 0.35], [-0.24, 0.72], [-0.17, 0.98], [-0.09, 1.18], [-0.02, 0.65], [0.05, 0]]
export const HANG_TOES = [[-0.17, 1.05], [-0.13, 1], [-0.09, 0.5], [-0.05, 0.15], [0.1, 0], [0.2, 0.1]]

// How far his hips and chest are closed from the target, in degrees.
export const HIPS = [
  [-0.5, 104], [-0.4, 98], [-0.3, 92], [-0.2, 86], [-0.13, 70], [-0.08, 45], [-0.04, 26], [0, 13], [0.05, 6], [0.1, 1], [0.2, -3],
]
export const CHEST = [
  [-0.5, 88], [-0.4, 88], [-0.3, 92], [-0.2, 94], [-0.13, 84], [-0.08, 66], [-0.045, 37], [-0.02, 13], [0, -2], [0.04, -15], [0.09, -23], [0.15, -30], [0.22, -28],
]
// How far his belt tips up over the leg that kicks, in radians.
export const BELT = [[-0.36, 0], [-0.24, 0.16], [-0.14, 0.26], [-0.02, 0.26], [0.08, 0.12], [0.2, 0]]
// The sines of the lean of his trunk toward the target and to his glove side.
export const TRUNK = [
  [-0.5, 0.08, -0.3], [-0.38, 0.19, -0.16], [-0.27, 0.13, -0.06], [-0.2, 0.05, 0], [-0.13, 0.04, 0.06], [-0.07, 0.08, 0.17],
  [-0.02, 0.17, 0.27], [0.03, 0.22, 0.27], [0.09, 0.25, 0.18], [0.16, 0.24, 0.1], [0.34, 0.2, 0.03], [0.55, 0.12, 0], [0.85, 0.12, 0],
]

// His arm, in the angles of throw-arm.js, until it is laid back: up from that shoulder and
// straight to the side of his cap, with no swing down and back.
export const ARM = [
  [-0.4, 44, 26, 20, 122], [-0.3, 54, 14, 26, 124], [-0.22, 64, 0, 28, 136], [-0.17, 74, -10, 34, 142], [-0.12, 88, -14, 58, 140],
  [-0.08, 104, -10, 106, 122], [-0.055, 107, -4, 148, 108], [-0.04, 108, 0, 170, 92], [-0.025, 110, 10, 164, 70], [-0.012, 107, 22, 140, 52],
]
// Then it goes on out at the target at the height of his face, and folds in to his belt.
export const FOLLOW = [
  [0, 124, 30, 90, 14], [0.02, 121, 56, 42, 16], [0.04, 108, 76, 12, 22], [0.065, 94, 90, 0, 28], [0.09, 78, 100, 0, 42], [0.14, 52, 106, 6, 70], [0.2, 38, 98, 14, 78], [0.3, 30, 80, 16, 64], [0.42, 25, 74, 16, 44],
]
// The glove comes off in front of that shoulder, and goes down across his chest to his ribs.
export const GLOVE = [
  [-0.4, 44, 66, 16, 112], [-0.22, 62, 72, 24, 100], [-0.16, 54, 68, 44, 122], [-0.1, 36, 60, 62, 137], [-0.05, 28, 52, 72, 138],
  [0, 28, 50, 78, 130], [0.05, 46, 66, 84, 106], [0.1, 70, 84, 90, 82], [0.16, 82, 90, 92, 72], [0.26, 64, 70, 50, 80], [0.38, 20, 28, 0, 90],
]

// How high his hips are over the plant, by stature: down into it, then up off his toes.
const RISES = [[-0.42, 0.85], [-0.33, 0.82], [-0.27, 0.87], [-0.22, 0.955]]
const TOE_OFF = 1.04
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
