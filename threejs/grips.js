// Each row gives curl angles (radians) and sideways offsets for
// the three phalanges, from the base of a finger to its tip. Fitted
// against the 14 mm handle and the 37 mm ball on the weighted mesh.
export const gripShapes = [
  {
    name: 'thumb',
    bat: [0.941, 1.389, 0.526, 0.602, -0.076, -0.276],
    ball: [0.985, 1.529, 1.032, 0.274, -0.019, -0.655],
  },
  {
    name: 'index',
    bat: [1.012, 1.658, 2.693, -0.056, 0.006, 0.003],
    ball: [0.426, 0.862, 1.537, 0.014, -0.03, -0.04],
  },
  {
    name: 'middle',
    bat: [1.219, 2.042, 2.987, 0.062, 0.014, 0.012],
    ball: [0.549, 1.019, 1.678, 0.022, 0.022, 0.043],
  },
  {
    name: 'ring',
    bat: [1.267, 1.751, 2.779, 0.091, 0.011, 0.027],
    ball: [0.812, 1.613, 2.59, -0.15, -0.09, -0.053],
  },
  {
    name: 'pinky',
    bat: [1.059, 1.507, 2.187, 0.215, 0.077, 0.012],
    ball: [0.818, 1.975, 3.112, -0.176, -0.128, 0.02],
  },
]
