// Each row gives curl angles (radians) and sideways offsets for
// the three phalanges, from the base of a finger to its tip. Fitted
// against the 14 mm handle and the 37 mm ball on the weighted mesh.
export const batSlant = 0.799182
export const batReach = 0.090965
export const batDepth = 0.042376

export const gripShapes = [
  {
    name: 'thumb',
    bat: [0.99922, 1.2355, 0.8661, 0.93766, 0.3103, -0.1624],
    ball: [0.985, 1.529, 1.032, 0.274, -0.019, -0.655],
  },
  {
    name: 'index',
    bat: [0.2017, 1.45383, 1.35119, -0.13657, 0.02361, -0.06085],
    ball: [0.426, 0.862, 1.537, 0.014, -0.03, -0.04],
  },
  {
    name: 'middle',
    bat: [1.08025, 1.87334, 2.84016, -0.13593, -0.05541, -0.00959],
    ball: [0.549, 1.019, 1.678, 0.022, 0.022, 0.043],
  },
  {
    name: 'ring',
    bat: [1.44156, 1.74994, 2.70014, -0.17829, -0.08731, -0.00738],
    ball: [0.812, 1.613, 2.59, -0.15, -0.09, -0.053],
  },
  {
    name: 'pinky',
    bat: [1.70145, 1.73348, 2.20765, -0.12494, -0.05964, -0.0556],
    ball: [0.818, 1.975, 3.112, -0.176, -0.128, 0.02],
  },
]
