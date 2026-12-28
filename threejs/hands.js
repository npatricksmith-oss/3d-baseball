import { Group, Mesh, MeshLambertMaterial, Quaternion, Vector3 } from 'three'
import { clamp, ease, lerp } from './axes.js'
import { leather, pattern } from './glove-pattern.js'

const distant = new MeshLambertMaterial({ vertexColors: true })
const patterns = new Map()
// Roll the open face toward the withdrawing wrist about the diagonal
// from the wrist into the pocket. Only the shell moves on the hand.
const roll = new Vector3(0.58, 0, -0.815).normalize()
const up = new Vector3(0, 1, 0)
const cuff = new Vector3(0.076, 0, -0.068)

// A loose hand backing a low catch can point straight through the
// heel. Fold just the free digits as the two hands meet. Do this after
// the wrists have been solved, fading out as the throwing grip takes over.
export function supportHand(p) {
  const i = 1 - p.gloveArm, bare = p.arms[i]
  if (bare.fingers || !(bare.open > 0.4)) return p
  const distance = bare.hand.distanceTo(p.arms[p.gloveArm].hand)
  const tuck = ease(bare.open, 0.4, 0.7) * (1 - ease(distance, 0.16, 0.23))
  if (!tuck) return p
  const arms = p.arms.slice()
  arms[i] = { ...bare, open: bare.open * (1 - tuck), fist: lerp(bare.fist ?? 0, 0.75, tuck) }
  return { ...p, arms }
}

export function mitt(parent, position, team, far = false) {
  const cut = position === 1 ? 'pitcher' : position === 2 ? 'catcher' : position === 3 ? 'first'
    : position >= 7 && position <= 9 ? 'outfield' : 'infield'
  const key = [cut, Boolean(team), far].join()
  if (!patterns.has(key)) patterns.set(key, sew(cut, team, far))
  const glove = new Group()
  const mesh = new Mesh(patterns.get(key), far ? distant : leather)
  glove.name = 'mitt'
  mesh.castShadow = mesh.receiveShadow = true
  glove.add(mesh)
  parent.add(glove)
  const wrist = new Vector3(), path = new Vector3(), inverse = new Quaternion()
  return (p, arm) => {
    glove.position.copy(arm.hand)
    glove.scale.y = p.gloveArm ? -1 : 1
    glove.quaternion.setFromRotationMatrix(p.glove.frame)
    const hand = p.arms?.[1 - p.gloveArm]
    const progress = p.glove.exchange ?? 0
    // Give the web time to settle even when the hands fly apart on a
    // quick throw. The palm stays open until the ball clears the rim.
    const exchange = progress > 0 ? ease(progress, 0.36, 0.92) *
      (1 - Math.min(ease(progress, 1.1, 1.72), ease(hand.hand.distanceTo(arm.hand), 0.25, 0.67))) : 0
    const low = position === 1 && p.moundLift
      ? ease(p.moundLift, 0, 0.055) * (1 - ease(arm.hand.z, 0.09, 0.25)) : 0
    const spread = Math.max(exchange, low)
    mesh.morphTargetInfluences[0] = (p.glove.close ?? 0) * (1 - spread)
    mesh.morphTargetInfluences[1] = spread
    mesh.position.set(0, 0, 0)
    mesh.quaternion.identity()
    if (exchange && hand?.wrist) {
      inverse.copy(glove.quaternion).invert()
      wrist.subVectors(hand.wrist, arm.hand).applyQuaternion(inverse).normalize()
      path.subVectors(hand.hand, arm.hand).applyQuaternion(inverse)
      const distance = path.length()
      path.normalize()
      const follow = progress >= 1 ? ease(distance, 0.009, 0.043) : 0
      wrist.lerp(path, follow)
      const turn = clamp(wrist.y * glove.scale.y * 1.92, -1, 1)
      const need = ease(wrist.x, -0.52, 0.26) * exchange
      mesh.quaternion.setFromAxisAngle(roll, 1.62 * turn * need)
      if (progress < 1) return
      // In a feed over the fingers, tip the open mitt about the cuff.
      // The ball leaves the palm over a curved rim, not a flat plane.
      path.multiplyScalar(distance)
      path.y *= glove.scale.y
      path.applyQuaternion(inverse.copy(mesh.quaternion).invert())
      const rim = Math.min(0.045, 3 * path.y ** 2 + 1.8 * Math.max(0, path.z) ** 2)
      path.sub(cuff)
      const arc = Math.atan2(path.z, -path.x)
      const span = Math.hypot(path.x, path.z)
      const limit = Math.acos(Math.min(1, (cuff.x + rim) / span))
      const tip = clamp(arc - clamp(arc, -limit, limit), -0.42, 1.82) * exchange
      mesh.position.copy(cuff).applyAxisAngle(up, tip).negate().add(cuff).applyQuaternion(mesh.quaternion)
      mesh.rotateY(tip)
      // Allow the soft edge to give as the ball brushes past it.
      path.applyAxisAngle(up, -tip).add(cuff)
      const give = 4.8 * path.y ** 2 + 1.6 * path.z ** 2
      // The catcher has a short, stiff heel over a thick wrist pad.
      // It stops flexing sooner than the long finger stalls.
      const flex = cut === 'catcher' ? 0.017 * (1 - ease(distance, 0.09, 0.15))
        : 0.033 * (1 - ease(distance, 0.25, 0.32))
      mesh.translateX(clamp(path.x + give, 0, flex) * exchange)
    }
  }
}

function sew(cut, team, far) {
  const catcher = cut === 'catcher', first = cut === 'first', outfield = cut === 'outfield'
  const pitcher = cut === 'pitcher', padded = catcher || first
  const hide = team ? '#a9522e' : '#ce8343'
  const palm = team ? '#b66534' : '#d99451'
  const trim = team ? '#e7ad66' : '#f2c483'
  const welt = team ? '#52281e' : '#65301e'
  const lace = team ? '#45231c' : '#502e1d'
  const { rings, cord, thumbRoll, geometry } = pattern()
  const count = (n) => Array.from({ length: n + 1 }, (_, i) => i / n)
  // The ball is 74 mm across. Keep the seat tangent at the origin.
  // A turned heel shields the cuff (about 45 mm in radius, centred at
  // 76, 0, -68) even where the forearm bends into the palm.
  const cup = (y, z) => {
    const sides = y * y - 2.1 * Math.max(0, Math.abs(y) - 82) ** 2
    return 36.9 + 0.32 * Math.max(0, -z - 27) -
      (padded ? 0.0052 : 0.005) * sides - (outfield ? 0.003 : 0.0028) * Math.max(0, z) ** 2
  }
  const heelTurn = (y, z) => (1 - ease(Math.abs(y), 38, 92)) * ease(-z, 20, 76) * (cut === 'infield' ? 92 : 64)
  // The heel gives under the fingers during a handoff. Roll the binding
  // out with it, leaving the thickness of each stall and tie intact.
  function release(x, y, z) {
    const heel = ease(-z, 25, 74) * (1 - ease(Math.abs(y), 48, 99))
    const floor = 41.5 - 0.0019 * y * y - 0.0011 * Math.max(0, z) ** 2 + (pitcher ? 13 : -5) * heel
    const face = cup(y, z) - heelTurn(y, z)
    const rise = Math.max(0, floor - face) + 20 * ease(y, 26, 97)
    return [x + rise * (1 - heel * ease(x - face, 8, 160)), y, z]
  }
  const on = (y, z, layer = 0) => [cup(y, z) + layer, y, z]
  const high = outfield ? 165 : pitcher ? 145 : 134
  const top = catcher ? 122 : first ? 165 : high
  const thumbTop = catcher ? 91 : first ? 108 : outfield ? 100 : 87

  // The small, distant model has the same footprint and folds, with a
  // single turned edge in place of the separate stalls, piping and ties.
  if (far) {
    const edge = [
      [127, 9], [122, thumbTop - 23], [100, thumbTop],
      [61, (top + thumbTop) / 2 - (pitcher || catcher ? 0 : 12)],
      ...(padded
        ? [[8, top + 6], [-43, top + 4], [-95, top - 19], [catcher ? -140 : -120, top * 0.48]]
        : [[4, top], [-18, top - 12], [-37, top - 2], [-53, top - 15],
           [-72, top - 14], [-91, top - 33], [-110, top - 36], [-124, top - 51]]),
      [catcher ? -142 : -116, 0], [-95, -60], [-60, -101], [0, -109], [57, -101], [99, -60],
    ]
    // Give the coarse triangles extra clearance along the ball's equator.
    rings([0.01, 0.26, 0.64, 1, 1, 0.6, 0.1], edge.length, (r, c, s, i, j) => {
      const y = r * edge[j][0], z = r * edge[j][1]
      const back = z < 0 ? 58 - 37 * ease(Math.abs(y), 45, 99) : 37
      const depth = i > 3 ? back : i === 1 ? 10 : -heelTurn(y, z)
      return [on(y, z, depth), i < 4 ? palm : hide, [0.4, 0.56, 1, 0.64, 0.55, 1, 0.9][i]]
    })
    return geometry(release)
  }
  // Stations along a panel: height, centre, half width, palm and back
  // offsets from the bowl. Roll the sides into a dark recessed seam.
  function surface([z, mid, w, face, back], c, s) {
    const y = mid + w * s
    return on(y, z, lerp(face - heelTurn(y, z), back, (c + 1) / 2))
  }
  function panel(rows, color, sides = 12) {
    rings(rows, sides, (row, c, s) => {
      const p = surface(row, c, s)
      const wear = 0.33 + 0.67 * ease(Math.hypot(p[1] + 9, p[2] - 6), 13, 106)
      const nap = 0.95 + 0.065 * Math.sin(p[1] / 19 + p[2] / 47) + 0.05 * Math.sin(p[2] / 15)
      return [p, c < 0 ? palm : color, (c < 0 ? wear : 1) * nap * (1 - 0.56 * s ** 6)]
    })
  }
  // Continuous heel and palm under all four stalls.
  const base = [
    [-109, 0, 49, -3, 36], [-100, -1, 69, -6, 53], [-79, -2, 82, -4, 63],
    [-51, -4, 91, -4, 60], [-25, -4, 95, 0, 48], [0, 0, 92, 0, 41],
    [25, -12, 81, 1, 37], [43, -19, 56, 4, 28], [50, -25, 32, 10, 19],
  ]
  panel(base, hide, 32)
  const thumb = [
    [-91, 49, 13, -4, 27], [-74, 67, 23, -9, 39], [-47, 84, 29, first ? -31 : -15, 47],
    [-16, 92, 32, first ? -49 : -26, 44], [12, 98, 32, first ? -45 : -24, 40], [thumbTop * 0.55, 104, 26, first ? -37 : -19, 35],
    [thumbTop - 15, 101, 22, first ? -28 : -10, 29], [thumbTop - 4, 99, 15, -6, 24], [thumbTop, 98, 5, 3, 17],
  ]
  // The rolled thumb pad is the edge that sweeps across a sliding
  // runner's sleeve. Keep it proud of the laces on the shallow glove.
  if (cut === 'infield') {
    const pad = [[14, 91, -51], [-30, 111, -31], [-43, 117, -12],
      [-45, 118, 10], [-40, 118, 34], [-36, 112, 59], [-14, 101, 74]]
    cord(hide, 13, pad, 10)
    for (const [x, y, z] of pad.slice(1, -1))
      cord(lace, 2.6, [[x + 2, y - 8, z], [x - 14, y - 5, z],
        [x - 14, y + 6, z + 1], [x, y + 15, z + 3], [x + 24, y + 6, z + 3]])
  }
  if (first) thumbRoll(hide)
  panel(thumb, hide, 16)
  for (const s of [-0.52, 0.57])
    cord(trim, 1.7, thumb.slice(1, -1).map((row) => surface(row, Math.sqrt(1 - s * s), s)))
  cord(welt, 3.3, thumb.map((row) => surface(row, -0.42, 0.91)))
  for (const row of thumb.slice(2, -1))
    cord(lace, 2.8, [-1, -0.65, 0, 0.7, 1].map((c) => surface(row, c, Math.sqrt(1 - c * c) + 0.025)))

  // A mitt has a continuous catching surface. Its outer edge is a long
  // single scoop at first and a thick, shorter crescent behind the plate.
  if (padded) {
    const rim = catcher
      ? [[-70, -70], [-105, -48], [-126, -13], [-130, 21], [-118, 57], [-95, 89], [-62, 110], [-21, 121], [13, 123]]
      : [[-69, -70], [-96, -42], [-112, -4], [-118, 41], [-110, 86], [-94, 121], [-68, 149], [-34, 163], [12, 160]]
    const pad = rim.map(([y, z], i) => {
      const inner = [6, 14, 28, 42, 34, 24, 17, 13, 13][i]
      return [z, (y + inner) / 2, (inner - y) / 2, i < 2 ? 4 : 0, i < 3 ? 44 : 34]
    })
    panel(pad, hide, 24)
    const r = catcher ? 21 : 14
    cord(catcher ? trim : hide, r, rim.map(([y, z]) => on(y + 6, z - 6, 3)), 10)
    cord(welt, 3.4, rim.map(([y, z]) => on(y * 0.84, z * 0.86, -r + 2)))
    for (const side of [-0.43, 0.21, 0.65])
      cord(welt, 2.1, pad.slice(3, -1).map((row) => surface(row, Math.sqrt(1 - side * side), side)))
    for (let i = 1; i < rim.length; i++) {
      const [y0, z0] = rim[i - 1], [y1, z1] = rim[i]
      for (const t of (i % 2 ? [0.18, 0.61] : [0.29, 0.77])) {
        const y = lerp(y0, y1, t) + 6, z = lerp(z0, z1, t) - 6
        const length = Math.hypot(z1 - z0, y1 - y0)
        cord(lace, 2.9, count(5).map((u) => {
          const a = u * Math.PI, d = (r + 1) * Math.sin(a)
          const lean = (t < 0.5 ? 5 : -4) * (u - 0.5)
          return [cup(y, z) + 3 - r * Math.cos(a), y + (lean * (y1 - y0) - d * (z1 - z0)) / length,
            z + (lean * (z1 - z0) + d * (y1 - y0)) / length]
        }))
      }
    }
  } else {
    // Broad knuckles narrow into four slightly splayed stalls. Each has
    // its own turned tip, back welts and a pair of crossed rawhide ties.
    const tips = []
    for (let i = 0; i < 4; i++) {
      const y = -109 + i * 36, z = high - [36, 14, 2, 0][i]
      const rows = [
        [-44, 0.61 * y + 5, 16, 20, 49], [-22, 0.73 * y + 3, 20, 6, 55],
        [5, 0.83 * y + 1, 22, 2, 51], [35, 0.91 * y, 21, -3, 45],
        [z * 0.66, y, 19.5, -4, 39], [z - 17, y, 17, -4, 33],
        [z - 6, y + 1, 14, -2, 29], [z - 1, y + 2, 8, 2, 23], [z, y + 2, 3, 8, 17],
      ]
      panel(rows, hide)
      for (const s of [-0.69, 0.69]) {
        const ridge = rows.slice(0, -1).map((row) => surface(row, 0.74, s))
        cord(welt, 2.7, ridge)
        cord(trim, 1.55, ridge.map(([x, y, z]) => [x + 1.7, y, z]))
      }
      tips.push([y, z])
      if (i) {
        const [py, pz] = tips[i - 1]
        for (const e of [-1, 1])
          cord(lace, 3.1, [
            on(py + 5, pz - 16 - e * 7, -3), on(py + 16, pz - 14, -5),
            on(y - 5, z - 16 + e * 7, -4), on(y - 3, z - 16 + e * 7, 34),
            on(y - 16, z - 17, 36), on(py + 6, pz - 16 - e * 7, 33),
          ])
      }
    }
  }
  // The web shares the bowl and bend of its two attachment points.
  const web = (u, v, d = 0) => {
    const z = lerp(30 - u * 20, lerp(top - 8, thumbTop - 6, u), v)
    return on(lerp(6, 96, u), z + Math.sin(Math.PI * u) * 9 * v, 14 + d)
  }
  function band(low, high, color) {
    rings(count(7), 8, (u, c, s) => [
      web(u, lerp(low, high, (1 - s) / 2), c * 7), color,
    ])
    for (const edge of [low + 0.04, high - 0.04])
      cord(trim, 1.3, count(6).map((u) => web(u, edge, -6)))
  }
  if (pitcher || catcher) {
    band(0, 0.97, catcher ? trim : hide)
    // Stitched two-piece cover conceals the pitcher's grip.
    for (const face of [-1, 1]) {
      const seam = (u, d) => web(u, 0.56 + d, face * 7)
      cord(welt, 2.3, count(7).map((u) => seam(u, 0)))
      for (const u of [0.22, 0.36, 0.5, 0.64, 0.78])
        cord(trim, 1.6, [seam(u - 0.024, -0.047), seam(u, 0.02), seam(u + 0.024, 0.05)])
    }
  } else {
    const posts = outfield ? [0.33, 0.67] : [0.5]
    for (const u of posts)
      rings(count(6), 8, (v, c, s) => [web(u + s * 0.137, v, 6 * c), first ? trim : welt])
    band(0.06, 0.29, hide)
    band(0.74, 0.99, hide)
    if (first) band(0.39, 0.59, hide)
  }
  cord(welt, 5.5, count(10).map((u) => web(u, 1)))
  for (let i = 0; i < 9; i++) {
    const u = (i + 0.48 + 0.085 * Math.sin(i * 2.9)) / 9
    cord(lace, 2.6, [web(u - 0.03, 0.88, -6), web(u, 1.025, -7), web(u + 0.02, 1.05), web(u + 0.04, 0.9, 8)])
  }
  for (const u of [0.12, 0.87]) {
    const d = u < 0.5 ? -0.15 : 0.19
    for (const v of [0.1, 0.36, 0.62, 0.9])
      cord(lace, 2.6, [web(u + d, v - 0.06, -14), web(u, v, -9), web(u, v + 0.045, 9), web(u + d, v + 0.11, 20)])
  }
  // Doubled rawhide tie and two free ends at the top of the web.
  for (const side of [-1, 1]) {
    cord(lace, 3, [web(0.17, 0.9, -4), web(0.16 + 0.05 * side, 1.055, 0),
      web(0.17 - 0.036 * side, 1, 10), web(0.19 + side * 0.08, 0.95, 15),
      web(side > 0 ? 0.4 : 0.05, side > 0 ? 0.91 : 0.81, 18)])
  }
  // Turned side binding and saddle stitches cradling the pocket.
  const arch = count(14).map((t) => {
    const a = Math.PI * (0.16 + t * 0.79)
    return on(77 * Math.cos(a) - 5, 53 * Math.sin(a) - 7, -3)
  })
  cord(welt, 1.65, arch)
  for (const [x, y, z] of arch.filter((_, i) => i % 2 === 0))
    cord(lace, 2.4, [[x + 6, y - 5, z - 4], [x - 2, y - 4, z - 3], [x - 2, y + 6, z + 2], [x + 5, y + 6, z + 3]])
  if (!padded) {
    const binding = [[-54, -91], [-79, -68], [-97, -37], [-107, 0], [-112, 36], [-116, high - 52], [-111, high - 39]]
    cord(welt, 4.5, binding.map(([y, z]) => on(y, z, 1)), 6)
    for (const [y, z] of binding.slice(1, -1))
      cord(lace, 2.6, [on(y + 15, z, -3), on(y - 5, z - 3, -3), on(y - 8, z, 12), on(y + 4, z, 32)])
  }
  // Rolled heel, oval hand opening and curved leather wrist strap.
  const heel = count(12).map((t) => {
    const y = 142 * t - 71, z = -105 + 19 * (2 * t - 1) ** 2
    return on(y, z, -heelTurn(y, z) - 4 + 22 * (2 * t - 1) ** 2)
  })
  cord(welt, 5, heel, 6)
  for (const [i, [x, y, z]] of heel.slice(1, -1).entries()) {
    const kink = 2.3 * Math.sin(i * 1.9)
    cord(i % 4 === 1 ? hide : trim, 2.35, [[x, y - 4, z + 13 + kink], [x - 6, y + kink, z],
      [x, y + 4, z - 5], [x + 13, y + 6, z]])
  }
  const wrist = (y, z, d = 0) => [124 - 0.007 * y * y + d, y, z]
  // The facing turns under the opening and connects it to the back.
  rings([0, 1], 24, (u, c, s) => [wrist(57 * s, -60 - 29 * c, 36 * u - 39), welt])
  const hole = count(24).map((t) => wrist(54 * Math.sin(2 * Math.PI * t), -60 + 27 * Math.cos(2 * Math.PI * t)))
  // Recess the lining under the bound opening, with a raised lower lip.
  rings([0.02, 0.52, 0.92, 1], 24, (t, c, s) => [
    wrist(t * 54 * s, -60 - t * 27 * c, -7 + t * t * 8.5),
    team ? '#713d2a' : '#875437', (0.48 + 0.34 * c) * (1 - 0.5 * t),
  ])
  cord(welt, 5, hole, 6)
  cord(trim, 1.8, hole.map(([x, y, z]) => [x + 4, y, z]))
  rings(count(12), 10, (u, c, s) => [wrist(139 * u - 69.5, -92 - 15 * s + 12 * (2 * u - 1) ** 2, 19 * c - 8), hide])
  for (const s of [-1, 1]) {
    // The strap is threaded back through both ends.
    for (const t of [-1, 1])
      cord(lace, 2.5, [wrist(44 * s, -87 + 8 * t, 9), wrist(52 * s, -86, 15), wrist(62 * s, -85 - 8 * t, 8)])
  }
  for (const d of [-10, 10])
    cord(trim, 1.6, count(12).map((u) => wrist(136 * u - 68, -92 + d + 12 * (2 * u - 1) ** 2, 10)))
  return geometry(release)
}
