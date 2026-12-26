// How the handle lies in a hand, in the frame of the palm: how far it leans
// from straight across towards the finger tips at the index finger, and how
// far its middle is from the wrist along the hand and in front of it (m).
// It crosses the base of the fingers, not the middle of the palm. First the
// top hand, then the lead hand, where it lies more along the hand, because the
// lead wrist is the one that lets the barrel go.
export const batSlant = [0.35, 0.85]
export const batReach = [0.086, 0.092]
export const batDepth = 0.038

// The middle of each hand on the bat, from the end of the knob (m). The heel
// of the bottom hand is against the knob and the top hand touches it.
export const BOTTOM_GRIP = 0.053
export const TOP_GRIP = 0.143

// The radius of the taped handle (m). Bare, a bat of 0.93 inch has 11.8 mm
// (docs/physics-spec.md, 6.1).
export const HANDLE = 0.0127
// Batting gloves make his fingers thicker and longer than the bare hand of the
// model, but not his thumb: the size of the thumb and of the fingers round the bat.
export const GLOVED = [0.97, 1.25]

// Where the ball sits in the hand, from the wrist: out at the fingertips, with
// a finger's width of air between it and the palm.
export const ballSeat = { forward: 0.03, side: 0.0149, depth: 0.069 }

// `bat`: a finger leans sideways towards the index finger and turns about its
// own length, then bends at its knuckle, its middle joint and its last joint.
// The three bones of the thumb each have a bearing in the palm (from the middle
// finger towards the index side) and a rise out of it. All in radians, first
// for the top hand, then for the lead hand.
// `ball`: curl angles (radians) and sideways offsets for the three bones, from
// the base of a finger to its tip.
// Fitted against the taped handle and the 37 mm ball on the weighted mesh.
export const gripShapes = [
  {
    name: 'thumb',
    bat: [
      [0.525, 1.089, -0.036, 0.803, -0.146, -0.145],
      [-0.004, 0.915, -0.226, 0.777, -0.456, 0.353],
    ],
    ball: [0.872, 1.529, 1.062, 0.229, 0.033, -0.475],
  },
  {
    name: 'index',
    bat: [
      [-0.4164, 0.2249, 0.9137, 1.2184, 0.7355],
      [-0.3343, 0.0046, 0.18, 1.3458, 0.7024],
    ],
    ball: [0.501, 0.779, 1.312, -0.001, -0.007, -0.01],
  },
  {
    name: 'middle',
    bat: [
      [-0.108, 0.0008, 1.2619, 1.2361, 0.7707],
      [-0.0992, -0.0443, 0.8508, 1.4445, 0.8032],
    ],
    ball: [0.587, 0.906, 1.491, 0.082, 0.022, 0.013],
  },
  {
    name: 'ring',
    bat: [
      [0.0025, -0.0929, 1.2904, 1.0543, 0.6766],
      [0.0799, -0.1502, 1.0571, 1.3101, 0.4543],
    ],
    ball: [1.044, 1.47, 2.297, -0.15, -0.09, -0.076],
  },
  {
    name: 'pinky',
    bat: [
      [0.1884, -0.261, 1.255, 0.8178, 0.4582],
      [0.3653, -0.371, 1.0855, 1.1891, 0.2499],
    ],
    ball: [1.088, 1.18, 1.897, 0.192, -0.09, -0.07],
  },
]
