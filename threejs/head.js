import { Color, Group } from 'three'
import { part } from './shapes.js'

export function headModel(parent, style, kit, hitter, catcher) {
  const head = new Group()
  parent.add(head)
  const { skin, hair, beard, jaw } = style
  const shade = new Color(skin).multiplyScalar(0.65)
  const chin = beard === 'stubble' ? new Color(skin).lerp(new Color(hair), 0.37) : hair
  const wide = jaw * 0.081
  const eyes = part(head, ({ oval, bar }) => {
    for (const s of [-1, 1]) {
      const y = s * (0.036 + (jaw - 1) * 0.025)
      const yaw = -s * 0.39
      oval('#d7bf9f', -0.101, y, 0, 0.006, 0.016, 0.0058, 0, 0, yaw)
      oval('#211917', -0.106, y, 0, 0.004, 0.0057, 0.0053, 0, 0, yaw)
      oval('#eddfca', -0.11, y - 0.001, 0.0018, 0.001, 0.0013, 0.0013)
      bar(hair, [-0.109, y - s * 0.012, 0.004], [-0.096, y + s * 0.015, 0.006], 0.0016)
    }
  })
  eyes.position.z = 0.012
  eyes.receiveShadow = false
  const face = part(head, ({ loft, oval, bar, seam }) => {
    loft(
      skin,
      [
        [-0.124, 0.031, 0.034, -0.063],
        [-0.106, 0.071, 0.063 * jaw, -0.034],
        [-0.073, 0.093, wide, -0.014],
        [-0.036, 0.104, 0.091, -0.004],
        [-0.012, 0.109, 0.095],
        [0.015, 0.106, 0.091],
        [0.035, 0.113, 0.094],
        [0.076, 0.11, 0.097],
        [0.104, 0.086, 0.075],
        [0.128, 0.048, 0.05],
      ],
      24,
    )
    oval(hair, 0.049, 0, 0.013, 0.082, 0.102, 0.103)
    oval(hair, 0.074, 0, -0.034, 0.053, wide, 0.049)
    // Bridge, tip of the nose, lower lip and the shadow below the lip.
    oval(skin, -0.108, 0, -0.005, 0.017, 0.014, 0.041, 0.38)
    oval(skin, -0.121, 0, -0.022, 0.016, 0.019 * jaw, 0.013)
    oval(shade, -0.11, 0, -0.063, 0.004, 0.026, 0.007)
    seam('#462724', 0.0024, [
      [-0.103, -0.033, -0.062],
      [-0.115, 0, -0.059],
      [-0.103, 0.033, -0.062],
    ])
    if (beard !== 'none' && beard !== 'moustache') {
      const width = beard === 'goatee' ? 0.038 : wide * 0.89
      oval(chin, -0.082, 0, -0.105, 0.033, width, 0.031, -0.25)
    }
    for (const s of [-1, 1]) {
      oval(skin, 0.008, s * 0.093, -0.012, 0.018, 0.016, 0.034)
      oval(shade, 0.005, s * 0.106, -0.011, 0.01, 0.004, 0.018)
      oval(hair, -0.013, s * 0.088, 0.014, 0.016, 0.009, 0.045)
      oval(shade, -0.119, 0.011 * s, -0.031, 0.008, 0.006, 0.004)
      // Recessed eyes, brow and a fine upper lid.
      oval(shade, -0.097, s * 0.039, 0.012, 0.006, 0.023, 0.01, 0, 0, -s * 0.4)
      seam(hair, 0.0047, [
        [-0.112, s * 0.017, 0.027],
        [-0.106, s * 0.041, 0.032],
        [-0.087, s * 0.062, 0.029],
      ])
      if (beard !== 'none')
        bar(chin, [-0.114, s * 0.001, -0.046], [-0.101, s * 0.038, -0.06], 0.008, 0.006)
      if (beard === 'goatee' || beard === 'beard')
        bar(hair, [-0.105, s * 0.03, -0.054], [-0.103, s * 0.03, -0.101], 0.009, 0.014)
      if (beard === 'beard' || beard === 'stubble')
        seam(chin, beard === 'beard' ? 0.021 : 0.014, [
          [-0.019, s * 0.08, -0.022],
          [-0.032, s * wide, -0.067],
          [-0.069, s * 0.059, -0.096],
          [-0.091, s * 0.026, -0.102],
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
        24,
      )
      oval(kit.trim, 0, 0, 0.17, 0.012, 0.012, 0.007)
      if (!catcher) {
        oval(kit.dark, -0.143, 0, 0.05, 0.094, 0.107, 0.009, -0.036)
        oval(kit.primary, -0.14, 0, 0.056, 0.094, 0.107, 0.009, -0.036)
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
