import { Color, Group } from 'three'
import { ease } from './motion.js'
import { part } from './shapes.js'

export function headModel(parent, style, kit, hitter, catcher) {
  const head = new Group()
  parent.add(head)
  head.scale.set(0.91, 0.88, 0.91 + (1 - style.jaw) * 0.24)
  const { skin, hair, beard, jaw } = style
  const shade = new Color(skin).multiplyScalar(0.57)
  const wide = jaw * 0.081
  const gaze = 0.034 + (jaw - 1) * 0.025
  const irises = ['#412d26', '#634232', '#586148', '#392521']
  const eyes = part(head, ({ oval, seam }) => {
    for (const s of [-1, 1]) {
      const y = s * gaze
      const yaw = -s * 0.39
      oval('#dfd6bf', -0.101, y, 0, 0.006, 0.016, 0.0056, 0, 0, yaw)
      oval(irises[style.number % 4], -0.106, y, 0, 0.004, 0.0063, 0.0055, 0, 0, yaw)
      oval('#211b19', -0.109, y, 0, 0.002, 0.0038, 0.0041, 0, 0, yaw)
      oval('#ffeee1', -0.111, y - 0.001, 0.0018, 0.001, 0.0014, 0.0014)
      seam(hair, 0.0015, [
        [-0.11, y - s * 0.014, 0.001],
        [-0.108, y - s * 0.004, 0.0048],
        [-0.102, y + s * 0.009, 0.004],
        [-0.096, y + s * 0.016, 0.001],
      ])
      seam(shade, 0.0011, [
        [-0.108, y - s * 0.012, -0.002],
        [-0.105, y, -0.0049],
        [-0.097, y + s * 0.014, -0.001],
      ])
    }
  })
  eyes.position.z = 0.011
  eyes.receiveShadow = false

  // Broad forms and fine shading use the same landmarks. The brow, nose
  // and lips are part of the face, including in the side-on batting view.
  const bell = (x) => Math.exp(-x * x)
  const nose = 0.011 + 0.0016 * (style.number % 4)
  const brow = 0.026 + 0.001 * (style.number % 5)
  const tip = -0.021 - (style.number % 3) * 0.002
  const mouth = new Color(skin).lerp(new Color('#8c352d'), 0.42)
  const fuzz = new Color(hair)
  const flush = new Color('#ac4c37')
  const stripe = new Color('#27242a')
  const eyeBlack = hitter && style.number % 9 === 5
  const faceTint = ({ x, y, z }) => {
    const w = Math.abs(y)
    const color = new Color(skin)
    const underCap = 0.45 * ease(z, -0.011, 0.042)
    if (x < -0.04) {
      const eye = bell((w - gaze) / 0.022)
      const socket = 0.43 * eye * bell((z - 0.012) / 0.013)
      const bridge = bell((w - nose) / 0.007) * bell((z + 0.009) / 0.024)
      const philtrum = bell(w / 0.006) * bell((z + 0.041) / 0.008)
      const lip = bell((z + 0.058) / 0.009) * (1 - ease(w, 0.018, 0.033))
      const jawline = bell((z + 0.074) / 0.006) * bell(w / 0.028)
      const cheek = bell((w - 0.048) / 0.024) * bell((z + 0.023) / 0.021)
      color.lerp(flush, 0.18 * cheek)
      color.lerp(mouth, lip)
      color.multiplyScalar(1 - socket - 0.16 * bridge - 0.21 * philtrum - 0.25 * jawline)
      // A soft, slightly curved strip of eye black for some hitters.
      if (eyeBlack) {
        const smudge = 1 - ease(Math.abs(z + 0.005 - (w - gaze) * 0.16), 0.003, 0.006)
        color.lerp(stripe, 0.86 * smudge * (1 - ease(Math.abs(w - 0.043), 0.017, 0.024)))
      }
    }
    if (beard !== 'none' && x < 0.018) {
      // Soften the hairline around the jaw and leave a gap below the
      // lower lip. Keep the texture fixed on the face across seeks.
      const grain = Math.sin(1805 * y + z * 440) * Math.sin(1056 * z - y * 103)
      const edge = -0.082 + 0.072 * ease(w, 0.025, 0.093)
      const coverage = beard === 'goatee' ? 1 - ease(w, 0.022, 0.042) : 1
      const lower = beard === 'moustache' ? 0 : coverage * (1 - ease(z, edge - 0.006, edge + 0.009))
      const corners =
        beard === 'moustache' ? 0 : bell((w - 0.033) / 0.008) * bell((z + 0.067) / 0.018)
      const upper = -0.046 - 0.01 * ease(w, 0.012, 0.037)
      const trim = beard === 'moustache' ? 0.042 : 0.036
      const moustache =
        (1 - ease(Math.abs(z - upper), 0.002, 0.009)) *
        (1 - ease(w, trim - 0.009, trim)) *
        (0.55 + 0.45 * ease(w, 0, 0.008))
      const tuft = bell(w / 0.011) * bell((z + 0.074) / 0.006) * lower
      const amount = Math.min(1, Math.max(lower, corners, moustache) + tuft)
      const density = beard === 'stubble' ? 0.42 : 0.96
      color.lerp(fuzz, amount * (density + 0.039 * grain) * (1 - ease(x, -0.016, 0.018)))
    }
    return color.multiplyScalar(1 - underCap - 0.23 * (1 - ease(z, -0.12, -0.068)))
  }
  function features({ loft, oval, seam }, close) {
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
        const count = Math.ceil((row[0] - prev[0]) / (close ? 0.004 : 0.018))
        for (let k = 1; k < count; k++)
          rows.push(row.map((n, j) => prev[j] + ((n - prev[j]) * k) / count))
      }
      rows.push(row)
    }
    loft(faceTint, rows, close ? 80 : 28, (v, theta, [z, depth, width, offset]) => {
      // Concentrate the existing rings on the bridge and mouth.
      const angle = theta + 0.54 * Math.sin(theta)
      v.x = offset + depth * Math.cos(angle)
      v.y = width * Math.sin(angle)
      if (v.x > -0.04) return
      const w = Math.abs(v.y)
      const bridge = bell(w / nose) * (0.015 * bell(z / 0.032) + 0.021 * bell((z - tip) / 0.012))
      const wing = 0.014 * bell((w - nose) / 0.008) * bell((z - tip + 0.003) / 0.007)
      const arch = 0.004 * bell((w - gaze) / 0.025) * bell((z - brow) / 0.009)
      const cheek = 0.007 * bell((w - 0.05) / 0.025) * bell((z + 0.013) / 0.017)
      const socket = 0.006 * bell((w - gaze) / 0.019) * bell((z - 0.011) / 0.011)
      const lips =
        (0.01 * bell((z + 0.052) / 0.009) + 0.009 * bell((z + 0.064) / 0.006)) * bell(w / 0.029)
      const chin = 0.004 * bell(w / 0.028) * bell((z + 0.097) / 0.012)
      v.x -= bridge + wing + cheek + arch + lips + chin - socket
    })
    oval(hair, 0.049, 0, 0.013, 0.076, 0.099, 0.103)
    oval(hair, 0.074, 0, -0.034, 0.05, wide, 0.049)
    // In wide shots the iris is less than a pixel. Keep the face,
    // hairline and a dark lash line but omit the fine, moving parts.
    if (!close) {
      for (const s of [-1, 1]) {
        oval(hair, -0.103, gaze * s, 0.013, 0.006, 0.016, 0.005, 0, 0, -s * 0.39)
        oval(skin, 0.008, s * 0.093, -0.012, 0.018, 0.016, 0.034)
      }
      return
    }
    seam('#4b2621', 0.0013, [
      [-0.101, -0.032, -0.061],
      [-0.1125, -0.015, -0.058],
      [-0.117, 0, -0.059],
      [-0.1125, 0.015, -0.058],
      [-0.101, 0.032, -0.061],
    ])
    for (const s of [-1, 1]) {
      oval(skin, 0.008, s * 0.093, -0.012, 0.018, 0.016, 0.034)
      oval(shade, 0.005, s * 0.106, -0.011, 0.01, 0.004, 0.018)
      oval(hair, -0.013, s * 0.088, 0.014, 0.016, 0.009, 0.045)
      oval(
        new Color(skin).multiplyScalar(0.25),
        -0.119,
        0.011 * s,
        tip - 0.007,
        0.005,
        0.005,
        0.002,
      )
      seam(hair, 0.0038, [
        [-0.113, s * 0.014, brow - 0.003],
        [-0.108, s * 0.038, brow + 0.001],
        [-0.097, s * 0.052, brow + 0.002],
        [-0.082, s * 0.066, brow - 0.002],
      ])
      if (style.number % 3 === 0) {
        for (let i = 0; i < 6; i++) {
          const arc = i * 0.21 + 0.1
          const length = 0.058 + 0.009 * Math.sin(i * 2)
          oval(
            hair,
            0.094 * Math.cos(arc),
            s * 0.087 * Math.sin(arc),
            -0.043,
            0.03,
            0.019,
            length,
            -0.18,
          )
        }
      }
    }
  }
  const face = part(head, (draw) => features(draw, true))
  const distant = part(head, (draw) => features(draw, false))
  // Keep the brow shading smooth even when the full diamond shares a
  // shadow map. The cap and face still cast onto the shirt and ground.
  face.receiveShadow = distant.receiveShadow = false
  eyes.castShadow = false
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
  return (p, t, pixelsPerMetre) => {
    distant.visible = pixelsPerMetre < 210
    eyes.visible = face.visible = !distant.visible
    head.position.copy(p.neck).addScaledVector(p.neck.clone().sub(p.pelvis).normalize(), 0.106)
    head.position.z += 0.094
    head.rotation.set(0, p.look, -p.head, 'ZYX')
    const phase = (t + 1.45 + (style.number % 9) / 18) / 3.83
    const blink = Math.max(0, 1 - Math.abs(phase - Math.round(phase)) * 59)
    eyes.scale.z = 1 - 0.97 * blink
    return head.position
  }
}
