import { Group, Vector3 } from 'three'
import { part } from './shapes.js'

export function headgear(parent, style, kit, hitter, catcher) {
  const head = new Group()
  parent.add(head)
  head.scale.set(0.87, 0.81 + (style.jaw - 1) * 0.2, 0.81)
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
  return (p) => {
    const pivot = p.neck.clone().addScaledVector(p.neck.clone().sub(p.pelvis).normalize(), 0.106)
    pivot.z += 0.052
    head.rotation.set(0, p.look, -p.head, 'ZYX')
    head.position.copy(pivot).add(new Vector3(-0.004, 0, 0.039).applyQuaternion(head.quaternion))
    return pivot
  }
}
