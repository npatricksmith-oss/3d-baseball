import { Color, Euler, Group, Quaternion, Vector3 } from 'three'
import { cage } from './catcher-gear.js'
import { ease } from './axes.js'
import { layout, onCloth, sew } from './lettering.js'
import { part } from './shapes.js'

// Where a head sits and how it is turned. A helmet and a mask are drawn from here.
export const headTurnOf = (p) => new Quaternion().setFromEuler(new Euler(p.tip ?? 0, p.look, -p.head, 'ZYX'))
export const headCentre = (pivot, turned) => new Vector3(-0.004, 0, 0.039).applyQuaternion(turned).add(pivot)
// The top of the neck for a man in a helmet. Keep the helmet centre used by bat
// clearance and the mask.
export function helmetPivot(p) {
  const pivot = p.neck.clone().addScaledVector(p.neck.clone().sub(p.pelvis).normalize(), 0.106)
  pivot.z += 0.052 - (p.tuck ?? 0)
  return pivot
}

// How far a cloth cap sits below the place of a helmet, m.
const CAP_DOWN = 0.013
// How much the bill of a cap goes down to the front, for each metre of its length.
const BILL_DOWN = 0.165
// The back half of the bill is this many times longer than its front half, and it stops
// in the cap at BILL_END.
const BILL_BACK = 3.6
const BILL_END = -0.05

// How far the edge of a batter's helmet is cut up on the side with no ear flap, m.
const FLAP = 0.088
export function headgear(parent, style, kit, hitter, catcher, mirror = 1, far = false, flap = 1) {
  const lowCap = !hitter && !catcher && !style.plateUmpire
  const head = new Group()
  parent.add(head)
  head.scale.set(0.87, 0.81 + (style.jaw - 1) * 0.2, 0.81)
  // A catcher's mask comes off his helmet for a pop-up, so it is a part of its own.
  const mask = catcher ? new Group() : head
  if (catcher) {
    head.name = 'catcher-helmet'
    mask.name = 'catcher-mask'
    parent.add(mask)
    mask.scale.copy(head.scale)
  }
  part(
    head,
    (tools) => {
      const { add, loft, oval, seam } = tools
      const gear = kit.gear ?? kit.dark
      const bill = kit.bill ?? kit.primary
      const umpire = Boolean(style.umpire)
      const plateMask = Boolean(style.plateUmpire)
      const shell = hitter || catcher
      const crown = shell || umpire ? gear : kit.cap ?? kit.primary
      // A helmet is a shell with straight sides. A cloth cap is a dome: from the band it goes
      // in to the button at its top (MOTION-REFERENCES.md, "Real proportions").
      // The dome of a batter's helmet is round. It had the straight sides of the catcher's
      // shell up to 12 cm and a flat top above them, as a bucket has, and looked large on
      // the head. Its front stays where it was, for the mark on it.
      const panels = hitter ? [
        [0.038, 0.127, 0.112, 0.007],
        [0.048, 0.13, 0.114, 0.006],
        [0.06, 0.132, 0.116, 0.006],
        [0.083, 0.134, 0.116, 0.005],
        [0.103, 0.1295, 0.112, 0.0015],
        [0.12, 0.1215, 0.105, -0.0025],
        [0.133, 0.109, 0.096, -0.003],
        [0.145, 0.093, 0.083, -0.002],
        [0.155, 0.075, 0.067, -0.001],
        [0.164, 0.052, 0.047],
        [0.17, 0.028, 0.027],
      ] : shell ? [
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
      ] : [
        [0.038, 0.127, 0.112, 0.001],
        [0.048, 0.13, 0.114, 0],
        [0.06, 0.132, 0.116, 0],
        [0.083, 0.133, 0.1155, 0],
        [0.103, 0.128, 0.111, 0],
        [0.12, 0.119, 0.103, 0],
        [0.133, 0.107, 0.093],
        [0.145, 0.091, 0.08],
        [0.155, 0.073, 0.064],
        [0.164, 0.051, 0.045],
        [0.17, 0.027, 0.025],
      ]
      // The band of a cap is lower at the back of the head than at the brow.
      const nape = (x, z) => (shell ? 0 : 0.024 * ease(x, -0.075, 0.09) * (1 - ease(z, 0.05, 0.14)))
      const cloth = new Color(crown)
      loft(
        shell ? crown : ({ x, y, z }) => {
          const a = Math.atan2(y, x)
          const band = z < 0.055 ? 0.72 : 1
          return cloth.clone().multiplyScalar(band * (0.92 + 0.08 * Math.cos(6 * a)))
        },
        panels,
        far ? 12 : 40,
        (v, a) => {
          if (shell) return
          v.z -= nape(v.x, v.z)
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
            [x + depth * Math.cos(a), width * Math.sin(a), z - nape(x + depth * Math.cos(a), z)])
          path.push([0, 0, 0.171])
          seam(thread, 0.00145, path)
          const eye = a + Math.PI / 6
          if (Math.cos(eye) > -0.8)
            oval(kit.dark, 0.123 * Math.cos(eye), 0.106 * Math.sin(eye), 0.113, 0.005, 0.005, 0.005)
        }
      }
      if (!catcher) {
        // The button is where the six panels of a cloth cap meet. A helmet has none.
        if (!shell) oval(umpire ? '#262b33' : kit.trim, 0, 0, 0.17, 0.012, 0.012, 0.007)
        // A curved bill with a dark underside and a contrasting bound edge.
        // The plate umpire wears a shorter bill under his mask.
        const billX = plateMask ? -0.118 : -0.146
        // The brim of a helmet is part of its shell: shorter than a cap's bill, and in the
        // shell's colour. It was the cap's bill in the cap's colour.
        const billDepth = plateMask ? 0.052 : shell ? 0.064 : 0.076
        // A bill is about 18 cm wide. It was 15.5.
        const billWide = plateMask ? 0.096 : 0.11
        // A bill is about 5 mm thick. It was two plates of 5 mm, one on the other: a slab.
        for (const [z, thick, color] of [
          [0.0495, 0.0025, kit.dark],
          [0.052, 0.003, umpire ? '#22272f' : shell ? crown : bill],
        ])
          loft(
            color,
            [
              [z, billDepth, billWide, billX],
              [z + thick, billDepth, billWide, billX],
            ],
            40,
            (v) => {
              // The ends of a bill go back along the cap to the temples. The back half of
              // this one was as round as its front, so its ends came to the cap 6 cm from
              // the middle and showed as a step at each side, seen from the front.
              if (v.x > billX) {
                v.x = billX + (v.x - billX) * BILL_BACK
                if (v.x > BILL_END) {
                  v.x = BILL_END
                  v.y *= 0.85
                }
              }
              v.z -= 2.35 * v.y ** 2 + BILL_DOWN * (-v.x - 0.13)
            },
          )
        if (!umpire) {
          // Parallel stitching follows the turned-down visor.
          if (!shell) for (const distance of [0.004, 0.011]) {
            const stitch = Array.from({ length: 19 }, (_, i) => {
              const a = (i - 9) * Math.PI / 18
              const x = billX - (billDepth - distance) * Math.cos(a)
              const y = (billWide - distance) * Math.sin(a)
              return [x, y, 0.055 - 2.35 * y * y - BILL_DOWN * (-x - 0.13)]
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
        // One shell from the crown down over the ears and the back of the
        // head, cut away above the brow. The edge is rolled.
        // A batter's helmet has one ear flap, on the side of his front shoulder, which is toward
        // the pitcher. Each batter is built with his right side to the pitcher (swing.js solves
        // him on +X), and the rig is turned over for one who bats from the right, so the flap
        // is built on the right ear. On the other side the edge goes above the ear and down
        // behind it to the nape.
        const open = (a) => (hitter ? ease(-flap * Math.sin(a), 0.25, 0.7) * (1 - ease(Math.cos(a), 0.45, 0.8)) : 0)
        const edge = (a) => 0.044 - (0.118 - FLAP * open(a)) * ease(Math.cos(a), -0.5, -0.12) + 0.02 * ease(Math.cos(a), 0.25, 0.95)
        const low = [
          [-0.074, 0.123, 0.116, 0.017],
          [-0.052, 0.131, 0.121, 0.016],
          [-0.026, 0.135, 0.123, 0.013],
          [0.002, 0.135, 0.122, 0.01],
          [0.024, 0.133, 0.119, 0.008],
          [0.044, 0.131, 0.116, 0.006],
          [0.062, 0.133, 0.117, 0.006],
        ]
        // The outline of the shell at a height, for a point on its cut edge.
        const at = (a, z) => {
          const i = Math.max(1, low.findIndex(([h]) => h >= z))
          const [b, c] = [low[i - 1], low[i]]
          const u = Math.max(0, Math.min(1, (z - b[0]) / (c[0] - b[0])))
          const mix = (k) => b[k] + (c[k] - b[k]) * u
          return [mix(3) + mix(1) * Math.cos(a), mix(2) * Math.sin(a), z]
        }
        loft(crown, low, far ? 12 : 48, (v, a, [z]) => v.set(...at(a, Math.max(z, edge(a)))))
        if (catcher) {
          // Moulded ribs run from the brow over the dome to the nape.
          for (const s of [-1, 1]) {
            seam(kit.gear ? kit.trim : kit.primary, 0.009, [
              [-0.121, s * 0.034, 0.054], [-0.116, s * 0.042, 0.115],
              [-0.063, s * 0.044, 0.153], [0, s * 0.04, 0.167],
              [0.084, s * 0.05, 0.143], [0.124, s * 0.054, 0.087],
              [0.132, s * 0.054, 0.01],
            ])
            if (!far) for (const x of [-0.04, 0, 0.04])
              oval('#090e17', x, s * (x === 0 ? 0.114 : 0.107), 0.089, 0.014, 0.005, 0.007)
          }
          if (far) return
        }
        seam(catcher ? kit.trim : crown, 0.0052, Array.from({ length: 48 }, (_, i) => {
          const a = (i * Math.PI) / 24
          return at(a, edge(a))
        }), true, 6)
        for (const s of [-1, 1]) {
          // The hole at the ear is flat in the shell. It stood 4 mm out of it, as a knob.
          if (catcher || s * flap > 0) oval('#0b1727', 0.004, 0.1213 * s, -0.012, 0.019, 0.002, 0.019)
          if (!catcher) oval(kit.gear ? kit.trim : kit.primary, 0.036, 0.105 * s, 0.094, 0.026, 0.008, 0.008)
        }
      }
      if (plateMask) faceMask(tools)
    },
    hitter || catcher,
  )
  if (catcher) part(mask, (tools) => cage(tools, kit, far), true)

  function faceMask({ oval, bar, seam }) {
    const gear = kit.gear ?? kit.dark
    // Face mask: dark chin pad, forehead pad (umpire), steel wire bars and harness.
    oval(gear, -0.101, 0, -0.113, 0.046, 0.093, 0.033)
    oval(kit.dark, -0.124, 0, 0.048, 0.024, 0.088, 0.026)
    // Side harness straps back behind the black cap.
    for (const s of [-1, 1]) {
      seam('#1d2229', 0.009, [
        [-0.11, s * 0.104, 0.02],
        [0.01, s * 0.122, 0.01],
        [0.122, s * 0.06, -0.01],
      ])
    }
    // Every bar ends on a frame that runs from the brow, down in front of
    // the ears, to the chin.
    const wire = '#2c323a'
    const frame = [[-0.05, 0.114, 0.047], [-0.044, 0.118, 0.012], [-0.047, 0.117, -0.03], [-0.062, 0.108, -0.072], [-0.086, 0.088, -0.106]]
    for (const s of [-1, 1]) seam(wire, 0.0068, frame.map(([x, y, z]) => [x, s * y, z]), false, 6)
    for (const [z, x, y] of [[-0.091, -0.074, 0.099], [-0.056, -0.055, 0.112], [-0.021, -0.046, 0.117], [0.045, -0.05, 0.114]])
      seam(wire, 0.006, [
        [x, -y, z],
        [-0.143, -0.08, z],
        [-0.172, 0, z],
        [-0.143, 0.08, z],
        [x, y, z],
      ], false, 6)
    for (const s of [-1, 1]) {
      bar('#313840', [-0.157, 0.068 * s, -0.1], [-0.157, 0.068 * s, 0.054], 0.006)
      bar('#3a414a', [-0.174, 0.014 * s, -0.105], [-0.174, 0.014 * s, -0.021], 0.005)
    }
  }
  return (p, pivot) => {
    head.quaternion.copy(headTurnOf(p))
    head.position.copy(headCentre(pivot, head.quaternion))
    // A cap is pulled down to just above the eyebrows. A helmet and a mask stay where they are.
    if (lowCap) head.position.addScaledVector(new Vector3(0, 0, 1).applyQuaternion(head.quaternion), -CAP_DOWN)
    if (!catcher) return
    // On his head, or where mask.js has it: in his hand, in the air or on the ground.
    mask.quaternion.copy(p.mask?.turned ?? head.quaternion)
    mask.position.copy(p.mask?.position ?? head.position)
  }
}
