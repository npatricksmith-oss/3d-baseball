import { Color, Group, Vector3 } from 'three'
import { layout, onCloth, sew } from './lettering.js'
import { part } from './shapes.js'

export function headgear(parent, style, kit, hitter, catcher, mirror = 1) {
  const head = new Group()
  parent.add(head)
  head.scale.set(0.87, 0.81 + (style.jaw - 1) * 0.2, 0.81)
  part(
    head,
    ({ add, loft, oval, bar, seam }) => {
      const gear = kit.gear ?? kit.dark
      const bill = kit.bill ?? kit.primary
      const umpire = Boolean(style.umpire)
      const plateMask = Boolean(style.plateUmpire)
      const shell = hitter || catcher
      const crown = shell || umpire ? gear : kit.cap ?? kit.primary
      const panels = [
        [0.038, 0.127, 0.112, 0.007],
        [0.048, 0.13, 0.114, 0.006],
        [0.06, 0.132, 0.116, 0.006],
        [0.083, 0.134, 0.116, 0.005],
        [0.103, 0.132, 0.114, 0.004],
        [0.12, 0.126, 0.11, 0.002],
        [0.133, 0.114, 0.102],
        [0.145, 0.098, 0.089],
        [0.155, 0.079, 0.071],
        [0.164, 0.055, 0.051],
        [0.17, 0.029, 0.028],
      ]
      const cloth = new Color(crown)
      loft(
        shell ? crown : ({ x, y, z }) => {
          const a = Math.atan2(y, x)
          const band = z < 0.055 ? 0.72 : 1
          return cloth.clone().multiplyScalar(band * (0.92 + 0.08 * Math.cos(6 * a)))
        },
        panels,
        40,
        (v, a) => {
          if (shell) return
          const dart = 0.0015 * Math.cos(6 * a) * Math.sin(22 * (v.z - 0.038))
          v.x -= dart * Math.cos(a)
          v.y -= dart * Math.sin(a)
        },
      )
      if (!shell) {
        // Sew the six panels to the actual crown profile.
        const thread = cloth.clone().multiplyScalar(0.56)
        for (let k = 0; k < 6; k++) {
          const a = k * Math.PI / 3
          const path = panels.map(([z, depth, width, x = 0]) =>
            [x + depth * Math.cos(a), width * Math.sin(a), z])
          path.push([0, 0, 0.171])
          seam(thread, 0.00145, path)
          const eye = a + Math.PI / 6
          if (Math.cos(eye) > -0.8)
            oval(kit.dark, 0.13 * Math.cos(eye), 0.112 * Math.sin(eye), 0.113, 0.005, 0.005, 0.005)
        }
      }
      oval(umpire ? '#262b33' : kit.trim, 0, 0, 0.17, 0.012, 0.012, 0.007)
      if (!catcher) {
        // A curved bill with a dark underside and a contrasting bound edge.
        // The plate umpire wears a shorter bill under his mask.
        const billX = plateMask ? -0.118 : -0.14
        const billDepth = plateMask ? 0.052 : 0.07
        for (const [z, color] of [
          [0.047, kit.dark],
          [0.052, umpire ? '#22272f' : bill],
        ])
          loft(
            color,
            [
              [z, billDepth, 0.096, billX],
              [z + 0.005, billDepth, 0.096, billX],
            ],
            40,
            (v) => {
              v.z -= 2.35 * v.y ** 2 + 0.132 * (-v.x - 0.13)
            },
          )
        if (!umpire) {
          // Parallel stitching follows the turned-down visor.
          for (const distance of [0.004, 0.011]) {
            const stitch = Array.from({ length: 19 }, (_, i) => {
              const a = (i - 9) * Math.PI / 18
              const x = billX - (billDepth - distance) * Math.cos(a)
              const y = (0.096 - distance) * Math.sin(a)
              return [x, y, 0.057 - 2.35 * y * y - 0.132 * (-x - 0.13)]
            })
            seam(new Color(bill).multiplyScalar(0.58), 0.0012, stitch)
          }
          if (kit.initial) {
            // The first letter of the club's city.
            const { paths } = layout(kit.initial)
            sew(add, paths.map((path) => path.map(([x, y]) => [0.017 * x, 0.127 - 0.0125 * y])), [
              [0.0092, 0.0022, kit.trim],
              [0.0062, 0.0036, kit.light],
            ], (y, z, offset) => onCloth(panels, null, Math.PI + y / 0.112, z, offset), mirror, 0.012)
          } else {
            // A small original diamond mark.
            seam(
              '#fff6db',
              0.003,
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
        }
      }
      if (shell) {
        oval(crown, 0.098, 0, 0.012, 0.054, 0.113, 0.078)
        for (const s of [-1, 1]) {
          oval(crown, 0, 0.109 * s, 0.007, 0.058, 0.02, 0.081)
          oval('#0b1727', -0.004, 0.128 * s, -0.01, 0.021, 0.005, 0.021)
          oval(kit.gear ? kit.trim : kit.primary, 0.036, 0.106 * s, 0.094, 0.026, 0.008, 0.008)
        }
      }
      if (!catcher && !plateMask) return
      // Face mask: dark chin pad, forehead pad (umpire), steel wire bars and harness.
      oval(gear, -0.101, 0, -0.113, 0.046, 0.093, 0.033)
      if (plateMask) {
        oval(kit.dark, -0.124, 0, 0.048, 0.024, 0.088, 0.026)
        // Side harness straps back behind the black cap.
        for (const s of [-1, 1]) {
          seam('#1d2229', 0.009, [
            [-0.11, s * 0.104, 0.02],
            [0.01, s * 0.122, 0.01],
            [0.122, s * 0.06, -0.01],
          ])
        }
      }
      for (const z of [-0.091, -0.056, -0.021, 0.045])
        seam(plateMask ? '#2c323a' : '#3f4752', 0.006, [
          [-0.03, -0.122, z],
          [-0.146, -0.092, z],
          [-0.172, 0, z],
          [-0.146, 0.092, z],
          [-0.03, 0.122, z],
        ])
      for (const s of [-1, 1]) {
        bar(plateMask ? '#313840' : '#434b53', [-0.157, 0.068 * s, -0.1], [-0.157, 0.068 * s, 0.054], 0.006)
        bar(plateMask ? '#3a414a' : '#525861', [-0.174, 0.014 * s, -0.105], [-0.174, 0.014 * s, -0.021], 0.005)
      }
    },
    hitter || catcher,
  )
  return (p, pivot) => {
    head.rotation.set(0, p.look, -p.head, 'ZYX')
    head.position.copy(pivot).add(new Vector3(-0.004, 0, 0.039).applyQuaternion(head.quaternion))
  }
}
