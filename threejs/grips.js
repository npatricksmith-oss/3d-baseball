// Each row gives curl angles (radians) and sideways offsets for
// the three phalanges, from the base of a finger to its tip. Fitted
// against the 14 mm handle and the 37 mm ball on the weighted mesh.
export const batSlant = 0.799182
export const batReach = 0.090965
export const batDepth = 0.042376

// Where the ball sits in the hand, from the wrist: out at the fingertips, with
// a finger's width of air between it and the palm.
export const ballSeat = { forward: 0.03, side: 0.0149, depth: 0.069 }

export const gripShapes = [
  {
    name: 'thumb',
    bat: [0.99922, 1.2355, 0.8661, 0.93766, 0.3103, -0.1624],
    ball: [0.872, 1.529, 1.062, 0.229, 0.033, -0.475],
  },
  {
    name: 'index',
    bat: [0.2017, 1.45383, 1.35119, -0.13657, 0.02361, -0.06085],
    ball: [0.501, 0.779, 1.312, -0.001, -0.007, -0.01],
  },
  {
    name: 'middle',
    bat: [1.08025, 1.87334, 2.84016, -0.13593, -0.05541, -0.00959],
    ball: [0.587, 0.906, 1.491, 0.082, 0.022, 0.013],
  },
  {
    name: 'ring',
    bat: [1.44156, 1.74994, 2.70014, -0.17829, -0.08731, -0.00738],
    ball: [1.044, 1.47, 2.297, -0.15, -0.09, -0.076],
  },
  {
    name: 'pinky',
    bat: [1.70145, 1.73348, 2.20765, -0.12494, -0.05964, -0.0556],
    ball: [1.088, 1.18, 1.897, 0.192, -0.09, -0.07],
  },
]
