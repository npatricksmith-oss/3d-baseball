import { part } from './shapes.js'

export const kits = [
  { primary: '#194887', trim: '#81d1f2', dark: '#11253e', pants: '#f4f1e7' },
  { primary: '#b52d29', trim: '#ffb448', dark: '#281f31', pants: '#dadfe2' },
]
const ivory = '#fff9e9'

// Sewn block numbers. Reverse the artwork when the batter rig is reflected.
function number(bar, value, mirror) {
  const cells = [
    'abcdef',
    'bc',
    'abdeg',
    'abcdg',
    'bcfg',
    'acdfg',
    'acdefg',
    'abc',
    'abcdefg',
    'abcdfg',
  ]
  const edges = ['01', '12', '23', '34', '45', '50', '52']
  const corners = [
    [-1, 1],
    [1, 1],
    [1, 0],
    [1, -1],
    [-1, -1],
    [-1, 0],
  ]
  const digits = String(value).split('')
  digits.forEach((digit, i) => {
    const point = (j) => {
      const [u, v] = corners[j]
      const y = (u * 0.038 + (2 * i - digits.length + 1) * 0.057) * mirror
      return [0.147 - 1.25 * y * y - 0.008 * v * v, y, 0.335 + 0.081 * v]
    }
    for (const key of cells[digit]) {
      const edge = edges[key.charCodeAt(0) - 97]
      bar(ivory, point(edge[0]), point(edge[1]), 0.014)
    }
  })
}

export function uniform(parent, style, kit, catcher, mirror) {
  const waist = part(parent, ({ loft, oval, bar }) => {
    loft(kit.pants, [
      [-0.115, 0.08, 0.136],
      [-0.065, 0.137, 0.18, 0.018],
      [0, 0.148, 0.196, 0.008],
      [0.085, 0.136, 0.176],
    ])
    loft(kit.dark, [
      [0.043, 0.155, 0.191],
      [0.089, 0.151, 0.186],
    ])
    oval('#d1ab6b', -0.154, 0, 0.066, 0.009, 0.037, 0.019)
    for (const y of [-0.1, 0.1]) {
      bar(kit.pants, [-0.128, y, 0.038], [-0.124, y, 0.094], 0.011)
    }
  })
  const body = part(parent, ({ loft, oval, seam, bar }) => {
    loft(
      kit.primary,
      [
        [0.025, 0.115, 0.156],
        [0.092, 0.148, 0.183],
        [0.128, 0.158, 0.196],
        [0.154, 0.148, 0.187],
        [0.18, 0.153, 0.191],
        [0.231, 0.143, 0.188],
        [0.317, 0.151, 0.205, -0.005],
        [0.405, 0.157, 0.232, -0.014],
        [0.46, 0.145, 0.245, -0.01],
        [0.514, 0.124, 0.226],
        [0.549, 0.104, 0.172],
        [0.565, 0.085, 0.105],
      ],
      24,
    )
    loft(kit.dark, [
      [0.529, 0.112, 0.132],
      [0.573, 0.085, 0.101],
    ])
    seam(ivory, 0.006, [
      [-0.066, 0.106, 0.551],
      [-0.128, 0.06, 0.503],
      [-0.17, 0, 0.428],
      [-0.128, -0.06, 0.503],
      [-0.066, -0.106, 0.551],
    ])
    for (const [x, z] of [
      [0.157, 0.135],
      [0.145, 0.225],
      [0.156, 0.31],
      [0.17, 0.396],
    ])
      oval(ivory, -x, 0, z, 0.005, 0.008, 0.008)
    seam(kit.dark, 0.004, [
      [-0.15, 0.012, 0.097],
      [-0.153, 0.012, 0.158],
      [-0.144, 0.012, 0.235],
      [-0.17, 0.012, 0.405],
      [-0.17, 0, 0.427],
    ])
    // Diamond crest on the breast pocket.
    seam(
      ivory,
      0.011,
      [
        [-0.139, -0.103, 0.325],
        [-0.164, -0.055, 0.383],
        [-0.15, -0.103, 0.442],
        [-0.133, -0.151, 0.383],
      ],
      true,
    )
    oval(kit.trim, -0.155, -0.103, 0.383, 0.012, 0.019, 0.022)
    number(bar, style.number, mirror)
    if (!catcher) return
    for (const s of [-1, 1]) {
      seam(kit.dark, 0.032, [
        [0.125, s * 0.103, 0.27],
        [0.09, s * 0.141, 0.513],
        [0, s * 0.148, 0.561],
        [-0.153, s * 0.125, 0.424],
      ])
      oval(kit.dark, -0.045, s * 0.225, 0.478, 0.122, 0.096, 0.103)
    }
    oval(kit.dark, -0.155, 0, 0.315, 0.053, 0.194, 0.263)
    for (let i = 0; i < 6; i++) {
      const z = 0.15 + i * 0.06
      oval(i === 4 ? kit.primary : '#233343', -0.192, 0, z, 0.032, 0.131 + 0.009 * i, 0.039)
    }
  })
  return { body, waist }
}
