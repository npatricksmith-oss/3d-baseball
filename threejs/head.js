import { Color, Group } from 'three'
import { ease } from './motion.js'
import { part } from './shapes.js'

export function headModel(parent, style, kit, hitter, catcher) {
  const head = new Group()
  parent.add(head)
  head.scale.set(0.91, 0.88, 0.91 + (1 - style.jaw) * 0.24)
  const { skin, hair, beard, jaw } = style
  const shade = new Color(skin).multiplyScalar(0.65)
  const chin = beard === 'stubble' ? new Color(skin).lerp(new Color(hair), 0.37) : hair
  const wide = jaw * 0.081
  const eyes = part(head, ({ oval, seam }) => {
    for (const s of [-1, 1]) {
      const y = s * (0.034 + (jaw - 1) * 0.025)
      const yaw = -s * 0.39
      oval('#b8a492', -0.101, y, 0, 0.006, 0.016, 0.0052, 0, 0, yaw)
      oval('#211917', -0.106, y, 0, 0.004, 0.0058, 0.005, 0, 0, yaw)
      oval('#eddfca', -0.11, y - 0.001, 0.0018, 0.001, 0.0013, 0.0013)
      seam(hair, 0.0014, [
        [-0.11, y - s * 0.014, 0.001],
        [-0.108, y - s * 0.004, 0.0048],
        [-0.102, y + s * 0.009, 0.004],
        [-0.096, y + s * 0.016, 0.001],
      ])
      seam(shade, 0.0013, [
        [-0.108, y - s * 0.012, -0.002],
        [-0.105, y, -0.0049],
        [-0.097, y + s * 0.014, -0.001],
      ])
    }
  })
  eyes.position.z = 0.012
  eyes.receiveShadow = false
  // Shape the cheek, socket, nose and mouth on one continuous surface.
  // A second colour pass follows that contour so the beard and brim
  // shadow wrap around the jaw even in profile.
  const bell = (x) => Math.exp(-x * x)
  const nose = 0.012 + 0.0015 * (style.number % 4)
  const brow = 0.026 + 0.001 * (style.number % 5)
  const mouth = new Color(skin).lerp(new Color('#812f29'), 0.48)
  const faceTint = ({ x, y, z }) => {
    const w = Math.abs(y)
    const color = new Color(skin)
    const underCap = 0.43 * ease(z, -0.015, 0.038)
    const socket = 0.31 * bell((w - 0.035) / 0.025) * bell((z - 0.011) / 0.013)
    const lip = bell((z + 0.058) / 0.009) * (1 - ease(w, 0.018, 0.033))
    if (x < -0.065) {
      color.lerp(mouth, lip)
      color.multiplyScalar(1 - socket - 0.2 * bell((z + 0.073) / 0.006) * bell(w / 0.026))
    }
    const boundary = -0.078 + 0.058 * ease(w, 0.034, 0.095)
    if (beard !== 'none' && beard !== 'moustache' && x < 0.01) {
      const edge = 1 - ease(z, boundary - 0.008, boundary + 0.002)
      const coverage = beard === 'goatee' ? 1 - ease(w, 0.025, 0.043) : 1
      color.lerp(new Color(chin), coverage * edge)
    }
    return color.multiplyScalar(1 - underCap - 0.22 * (1 - ease(z, -0.12, -0.068)))
  }
  const face = part(head, ({ loft, oval, seam }) => {
    const outline = [
      [-0.123, 0.029, 0.028, -0.065],
      [-0.113, 0.056, 0.048 * jaw, -0.049],
      [-0.096, 0.082, 0.066 * jaw, -0.022],
      [-0.075, 0.093, wide, -0.011],
      [-0.042, 0.104, 0.087, -0.002],
      [-0.009, 0.109, 0.094, 0],
      [0.013, 0.107, 0.092, 0],
      [0.033, 0.111, 0.094, 0],
      [0.069, 0.108, 0.096, 0],
      [0.105, 0.086, 0.075, 0],
    ]
    const rows = []
    for (const [i, row] of outline.entries()) {
      if (i) {
        const prev = outline[i - 1]
        const count = Math.ceil((row[0] - prev[0]) / 0.004)
        for (let k = 1; k < count; k++)
          rows.push(row.map((n, j) => prev[j] + ((n - prev[j]) * k) / count))
      }
      rows.push(row)
    }
    loft(faceTint, rows, 72, (v) => {
      if (v.x > -0.04) return
      const w = Math.abs(v.y)
      const { z } = v
      const bridge = bell(w / nose) * (0.014 * bell(z / 0.029) + 0.021 * bell((z + 0.022) / 0.012))
      const cheek = 0.005 * bell((w - 0.052) / 0.026) * bell((z + 0.013) / 0.019)
      const socket = 0.006 * bell((w - 0.035) / 0.019) * bell((z - 0.011) / 0.011)
      const lips =
        (0.009 * bell((z + 0.051) / 0.009) + 0.008 * bell((z + 0.064) / 0.006)) * bell(w / 0.029)
      v.x -= bridge + cheek + lips - socket
    })
    oval(hair, 0.049, 0, 0.013, 0.076, 0.099, 0.103)
    oval(hair, 0.074, 0, -0.034, 0.05, wide, 0.049)
    seam('#44201d', 0.0012, [
      [-0.101, -0.031, -0.061],
      [-0.111, -0.015, -0.057],
      [-0.114, 0, -0.059],
      [-0.111, 0.015, -0.057],
      [-0.101, 0.031, -0.061],
    ])
    for (const s of [-1, 1]) {
      oval(skin, 0.008, s * 0.093, -0.012, 0.018, 0.016, 0.034)
      oval(shade, 0.005, s * 0.106, -0.011, 0.01, 0.004, 0.018)
      oval(hair, -0.013, s * 0.088, 0.014, 0.016, 0.009, 0.045)
      oval(skin, -0.112, nose * s, -0.025, 0.01, 0.009, 0.008)
      oval(new Color(skin).multiplyScalar(0.24), -0.119, 0.011 * s, -0.031, 0.005, 0.005, 0.002)
      seam(hair, 0.0038, [
        [-0.111, s * 0.014, brow - 0.003],
        [-0.104, s * 0.038, brow + 0.001],
        [-0.094, s * 0.052, brow + 0.002],
        [-0.082, s * 0.066, brow - 0.002],
      ])
      if (beard !== 'none') {
        seam(chin, beard === 'stubble' ? 0.004 : 0.006, [
          [-0.114, s * 0.002, -0.044],
          [-0.11, s * 0.018, -0.046],
          [-0.104, s * 0.029, -0.051],
          [-0.1, s * 0.036, -0.059],
        ])
      }
      if (beard === 'beard' || beard === 'goatee')
        seam(hair, 0.0065, [
          [-0.102, s * 0.033, -0.055],
          [-0.098, s * 0.036, -0.071],
          [-0.095, s * 0.03, -0.087],
        ])
    }
  })
  // Keep the brow shading smooth even when the full diamond shares a
  // shadow map. The cap and face still cast onto the shirt and ground.
  face.receiveShadow = false
  part(
    head,
    ({ loft, oval, bar, seam }) => {
      const shell = hitter || catcher
      const crown = shell ? kit.dark : kit.primary
      loft(
        crown,
        [
          [0.038, 0.127, 0.112, 0.007],
          [0.06, 0.136, 0.118, 0.006],
          [0.103, 0.132, 0.114, 0.004],
          [0.133, 0.114, 0.102],
          [0.155, 0.079, 0.071],
          [0.17, 0.029, 0.028],
        ],
        40,
      )
      for (const s of [-1, 1]) {
        seam(kit.dark, 0.0016, [
          [0, 0, 0.17],
          [0.018, s * 0.07, 0.155],
          [0.033, s * 0.102, 0.126],
          [0.04, s * 0.114, 0.062],
        ])
        for (const x of [-0.048, 0.058]) oval(kit.dark, x, s * 0.1, 0.113, 0.006, 0.005, 0.006)
      }
      oval(kit.trim, 0, 0, 0.17, 0.012, 0.012, 0.007)
      if (!catcher) {
        // A curved bill with a dark underside and a contrasting bound edge.
        for (const [z, color] of [
          [0.047, kit.dark],
          [0.052, kit.primary],
        ])
          loft(
            color,
            [
              [z, 0.07, 0.096, -0.14],
              [z + 0.005, 0.07, 0.096, -0.14],
            ],
            40,
            (v) => {
              v.z -= 2.35 * v.y ** 2 + 0.06 * (-v.x - 0.13)
            },
          )
        // A small original diamond mark.
        seam(
          '#fff6db',
          0.0045,
          [
            [-0.129, 0, 0.078],
            [-0.127, 0.022, 0.1],
            [-0.119, 0, 0.124],
            [-0.127, -0.022, 0.1],
          ],
          true,
        )
        oval(kit.trim, -0.132, 0, 0.1, 0.004, 0.008, 0.008)
      }
      if (shell) {
        oval(crown, 0.098, 0, 0.012, 0.054, 0.113, 0.078)
        for (const s of [-1, 1]) {
          oval(crown, 0, 0.109 * s, 0.007, 0.058, 0.02, 0.081)
          oval('#0b1727', -0.004, 0.128 * s, -0.01, 0.021, 0.005, 0.021)
          oval(kit.primary, 0.036, 0.106 * s, 0.094, 0.026, 0.008, 0.008)
        }
      }
      if (!catcher) return
      oval(kit.dark, -0.101, 0, -0.113, 0.046, 0.093, 0.033)
      for (const z of [-0.091, -0.056, -0.021, 0.045])
        seam('#3f4752', 0.006, [
          [-0.03, -0.122, z],
          [-0.146, -0.092, z],
          [-0.172, 0, z],
          [-0.146, 0.092, z],
          [-0.03, 0.122, z],
        ])
      for (const s of [-1, 1]) {
        bar('#434b53', [-0.157, 0.068 * s, -0.1], [-0.157, 0.068 * s, 0.054], 0.006)
        bar('#525861', [-0.174, 0.014 * s, -0.105], [-0.174, 0.014 * s, -0.021], 0.005)
      }
    },
    hitter || catcher,
  )
  return (p, t) => {
    head.position.copy(p.neck).addScaledVector(p.neck.clone().sub(p.pelvis).normalize(), 0.106)
    head.position.z += 0.094
    head.rotation.set(0, p.look, -p.head, 'ZYX')
    const phase = (t + 1.45 + (style.number % 9) / 18) / 3.83
    const blink = Math.max(0, 1 - Math.abs(phase - Math.round(phase)) * 59)
    eyes.scale.z = 1 - 0.97 * blink
    return head.position
  }
}
