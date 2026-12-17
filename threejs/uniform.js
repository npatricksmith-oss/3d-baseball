import { Color, Shape, ShapeGeometry, Vector3 } from 'three'
import { ease } from './motion.js'
import { garment, part } from './shapes.js'

export const kits = [
  { primary: '#194887', trim: '#81d1f2', dark: '#11253e', pants: '#f4f1e7' },
  { primary: '#b52d29', trim: '#ffb448', dark: '#281f31', pants: '#dadfe2' },
]
const ivory = '#fff9e9'

// Gather the jersey into the belt. Each fold wraps only partway around
// the waist, climbing diagonally toward the ribs. Keep the placket clear.
function drape(v, theta) {
  const side = Math.sin(theta)
  const seam = Math.abs(side)
  const height = v.z + 0.018 * Math.sin(3 * theta) + 0.017 * side
  const tuck = Math.exp(-(((height - 0.16) / 0.074) ** 2))
  const fold = 0.007 * Math.sin(108 * height) + 0.003 * Math.cos(154 * height + 2 * theta)
  const ripple = 0.004 * Math.sin(11 * theta + 12 * v.z) * Math.sin(v.z * 6)
  const depth = (fold * tuck + ripple) * seam
  v.x += depth * Math.cos(theta)
  v.y += depth * side
}

// Short shadows in the folds and at the seams remain visible when the
// field camera is too far away for the shadow map to pick them up.
export function cloth(color, hem, top) {
  const dye = new Color(color)
  return ({ z, y }) => {
    const edge = Math.max(0, 1 - Math.abs(z - hem) / 0.052)
    const underarm = Math.max(0, 1 - Math.abs(z - top) / 0.14)
    return dye
      .clone()
      .multiplyScalar(1 - 0.27 * edge - 0.23 * underarm * Math.min(1, Math.abs(y) * 5))
  }
}

// Rest coordinates run up the leg, with zero at the kneecap. Loose
// fabric gathers above the cuff and on the inside of a bent knee.
export function trousers(parent, style, kit, side) {
  const hem = style.socks ? -0.144 : -0.335
  function cut({ loft, seam }) {
    const rows = [
      [hem - 0.029, 0.076, 0.07],
      [hem - 0.016, 0.082, 0.074],
      [hem, 0.087, 0.077],
      [hem + 0.016, 0.082, 0.074],
      [hem + 0.029, 0.085, 0.076],
      ...(style.socks
        ? []
        : [
            [-0.28, 0.084, 0.073],
            [-0.22, 0.086, 0.076, 0.005],
            [-0.164, 0.092, 0.082, 0.01],
            [-0.116, 0.085, 0.075, 0.004],
          ]),
      [-0.094, 0.08, 0.073],
      [-0.071, 0.082, 0.074],
      [-0.052, 0.081, 0.075, -0.002],
      [-0.031, 0.085, 0.077, -0.002],
      [0, 0.087, 0.078, -0.003],
      [0.031, 0.085, 0.079],
      [0.056, 0.088, 0.08],
      [0.078, 0.087, 0.079, 0.002],
      [0.096, 0.093, 0.083],
      [0.116, 0.094, 0.082],
      [0.146, 0.099, 0.086, -0.003],
      [0.199, 0.106, 0.091, -0.009],
      [0.278, 0.113, 0.096, -0.01],
      [0.344, 0.121, 0.099, -0.004],
      [0.385, 0.123, 0.101, 0.002],
      [0.423, 0.118, 0.098, 0.006],
      [0.459, 0.109, 0.096, 0.008],
      [0.474, 0.101, 0.093, 0.006],
      [0.49, 0.091, 0.086, 0.003],
    ]
    loft(cloth(kit.pants, hem - 0.03, 0.464), rows, 24, (v, theta) => {
      const depth = Math.cos(theta)
      const wave = Math.sin(118 * v.z + 3 * Math.sin(theta) + 2 * depth)
      const fold =
        0.006 *
        wave *
        (1 - Math.abs(Math.sin(theta)) ** 6) *
        (1 - ease(Math.abs(v.z), 0.092, 0.19)) *
        (0.75 + 0.25 * depth)
      v.x += depth * fold
      v.y += Math.sin(theta) * fold
    })
    seam(
      kit.primary,
      0.0055,
      rows.map(([z, , width, x = 0]) => [x, side * width, z]),
    )
  }
  return garment(parent, cut, 4, ({ z }) => {
    const low = 1 - ease(z, -0.14, 0)
    const high = ease(z, 0, 0.14)
    const belt = ease(z, 0.273, 0.488)
    return [low, 1 - low - high, high - belt, belt]
  })
}

// Flat outlined tackle twill. The strokes follow the curve of the back,
// including on a mirrored hitter. Corners are clipped like a varsity font.
function number(add, value, mirror, kit) {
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
  const digits = String(value)
  for (const [i, digit] of [...digits].entries()) {
    const center = (2 * i - digits.length + 1) * 0.058
    for (const key of cells[digit]) {
      const edge = edges[key.charCodeAt(0) - 97]
      const [a, b] = corners[edge[0]]
      const [c, d] = corners[edge[1]]
      for (const [width, offset, color] of [
        [0.016, 0, kit.dark],
        [0.012, 0.002, ivory],
      ]) {
        const y = center + (a + c) * 0.018
        const z = 0.332 + (b + d) * 0.039
        const w = width + Math.abs(a - c) * 0.018
        const h = width + Math.abs(b - d) * 0.039
        const bevel = width * 0.7
        const shape = new Shape()
        shape.moveTo(-w + bevel, -h)
        shape.lineTo(w - bevel, -h)
        shape.lineTo(w, -h + bevel)
        shape.lineTo(w, h - bevel)
        shape.lineTo(w - bevel, h)
        shape.lineTo(-w + bevel, h)
        shape.lineTo(-w, h - bevel)
        shape.lineTo(-w, -h + bevel)
        const patch = new ShapeGeometry(shape)
        const vertices = patch.attributes.position
        for (let j = 0; j < vertices.count; j++) {
          const u = y * mirror + vertices.getX(j)
          const v = z + vertices.getY(j)
          vertices.setXYZ(j, 0.153 + offset - 1.33 * u * u - 0.57 * (v - 0.32) ** 2, u, v)
        }
        patch.computeVertexNormals()
        add(patch, color)
      }
    }
  }
}

export function uniform(parent, style, kit, catcher, mirror) {
  const waist = part(parent, ({ loft, oval, bar }) => {
    loft(cloth(kit.pants, -0.1, 0.077), [
      [-0.098, 0.045, 0.088],
      [-0.093, 0.072, 0.111, 0.016],
      [-0.081, 0.1, 0.138, 0.019],
      [-0.057, 0.123, 0.155, 0.02],
      [-0.016, 0.14, 0.172, 0.01],
      [0.024, 0.144, 0.187, 0.004],
      [0.049, 0.15, 0.191],
      [0.077, 0.136, 0.176],
    ])
    loft(kit.dark, [
      [0.043, 0.155, 0.191],
      [0.089, 0.151, 0.186],
    ])
    oval('#d1ab6b', -0.154, 0, 0.066, 0.009, 0.037, 0.019)
    for (const y of [-0.1, 0.1]) {
      for (const side of [-1, 1])
        bar(kit.pants, [side * 0.128, y, 0.038], [side * 0.124, y, 0.094], 0.01)
    }
  })
  function jersey({ loft, oval, seam, add }) {
    const shirt = [
      [0.025, 0.115, 0.156],
      [0.092, 0.148, 0.183],
      [0.106, 0.156, 0.19],
      [0.118, 0.159, 0.192],
      [0.128, 0.158, 0.191],
      [0.141, 0.152, 0.186],
      [0.154, 0.148, 0.187],
      [0.167, 0.15, 0.186],
      [0.18, 0.153, 0.189],
      [0.195, 0.15, 0.189],
      [0.212, 0.146, 0.188],
      [0.231, 0.143, 0.188],
      [0.27, 0.146, 0.195, -0.002],
      [0.317, 0.151, 0.205, -0.005],
      [0.405, 0.157, 0.235, -0.014],
      [0.449, 0.149, 0.253, -0.01],
      [0.481, 0.138, 0.256, -0.004],
      [0.505, 0.131, 0.246],
      [0.528, 0.12, 0.211],
      [0.548, 0.106, 0.151],
      [0.562, 0.087, 0.102],
    ]
    loft(cloth(kit.primary, 0.081, 0.37), shirt, 48, drape)
    // Place piping on the actual folds, not on a straight line through them.
    for (const side of [-1, 1]) {
      const panel = shirt.slice(1, -2).map(([z, depth, width, x = 0]) => {
        const theta = side * (Math.PI / 2 + 0.33 + 0.24 * Math.sin(6 * z))
        const v = new Vector3(x + depth * Math.cos(theta), width * Math.sin(theta), z)
        drape(v, theta)
        return v.toArray()
      })
      seam(kit.trim, 0.003, panel)
    }
    loft(kit.dark, [
      [0.529, 0.112, 0.132],
      [0.573, 0.085, 0.101],
    ])
    // Fit the two edges of the V to the curved chest. They rise with
    // the same shoulder weights as the fabric beneath them.
    const opening = [[0.425, 0.154, 0.242, -0.013], ...shirt.slice(-5, -1)]
    for (const side of [-1, 1]) {
      const trim = opening.map(([z, depth, width, x = 0]) => {
        const y = side * (z - 0.425) * 0.787
        const theta = Math.PI - Math.asin(y / width)
        const v = new Vector3(x + depth * Math.cos(theta), y, z)
        drape(v, theta)
        v.x -= 0.003
        return v.toArray()
      })
      seam(ivory, 0.0047, trim)
    }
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
    number(add, style.number, mirror, kit)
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
  }
  // Anchor the hem to the belt. As the arm reaches, let the panel
  // above the ribs follow its own shoulder without shifting the collar.
  const [hem, body, left, right] = garment(parent, jersey, 4, ({ y, z }) => {
    const tuck = 1 - ease(z, 0.088, 0.27)
    const lift = ease(z, 0.29, 0.487) * ease(Math.abs(y), 0.058, 0.196)
    return [tuck, 1 - tuck - lift, y < 0 ? lift : 0, y > 0 ? lift : 0]
  })
  return { hem, body, shoulders: [left, right], waist }
}
