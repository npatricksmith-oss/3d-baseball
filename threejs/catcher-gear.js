// Protective shells in the same local frames as the jersey and shins.
// A wide shot keeps the outline, team colours and independently moving cage.
const lining = '#171c26'
const steel = '#929ba5'

// The harness: the height of the band round the back in the shirt's pattern (below the digits
// of the number), half the width of the webbing, and how far it lies off the cloth, m.
const CROSS = 0.213, WEB = 0.012, LIES = 0.007
// Half the depth and half the width of the shirt at a height, and its middle, from its rows.
function shirtAt(rows, z) {
  const found = rows.findIndex((row) => row[0] >= z)
  const i = Math.max(1, found < 0 ? rows.length - 1 : found)
  const a = rows[i - 1], b = rows[i]
  const u = Math.max(0, Math.min(1, (z - a[0]) / (b[0] - a[0])))
  return [1, 2, 3].map((k) => (a[k] ?? 0) + ((b[k] ?? 0) - (a[k] ?? 0)) * u)
}
// A point `off` outside the shirt's pattern, `y` from the middle, on the back or on the front.
function onShirt(rows, z, y, off, front) {
  const [deep, wide, middle] = shirtAt(rows, z)
  const sin = Math.max(-1, Math.min(1, y / (wide + off)))
  return [middle + (deep + off) * Math.sqrt(1 - sin * sin) * (front ? -1 : 1), (wide + off) * sin, z]
}
export function chestProtector({ loft, seam, oval }, kit, far, shirt) {
  const shell = kit.gear ?? kit.dark
  // The yoke had the colour of the shirt when the club has no gear colour. The pad then seemed
  // to end a hand below the collar. It has the pad's colour there; the piping stays in the trim.
  const accent = kit.gear ? kit.trim : shell
  // Wrap around the ribs. The sides rise into the shoulder straps, leaving
  // a scoop under the throat. The centre stands clear of the shirt buttons.
  const wrap = (v) => {
    v.x += 1.65 * v.y ** 2
    // From far away he wears it over the whole body, not over a fitted shirt.
    if (far) v.x -= 0.018 * Math.max(0, Math.min(1, (0.42 - v.z) / 0.1))
    if (v.z > 0.46) v.z += (v.z - 0.46) * 4 * Math.abs(v.y)
  }
  const outline = [
    [0.128, 0.014, 0.086, -0.175], [0.147, 0.021, 0.129, -0.174],
    [0.273, 0.024, 0.164, -0.166], [0.385, 0.027, 0.192, -0.185],
    // Above the chest the pad goes back to the collar with the shirt. Its top stood 3 to 4 cm
    // off the upper chest, since the shirt has that slope.
    [0.446, 0.026, 0.19, -0.163], [0.492, 0.022, 0.153, -0.128],
    [0.506, 0.013, 0.134, -0.113],
  ]
  loft(shell, outline, far ? 12 : 32, wrap)
  // The harness is flat webbing that lies on the shirt: one band round the back below the
  // number, and a strap from it over each shoulder, outside the digits. The straps were round
  // tubes on fixed points, 2 to 3 cm off the back, and stood round the catcher as a hoop.
  // The far body is slimmer than the shirt of the near body.
  const lies = far ? -0.014 : LIES
  const [deep, wide, middle] = shirtAt(shirt, CROSS)
  loft(shell, [
    [CROSS - WEB, deep + lies - 0.005, wide + lies - 0.005, middle], [CROSS - WEB + 0.001, deep + lies, wide + lies, middle],
    [CROSS + WEB - 0.001, deep + lies, wide + lies, middle], [CROSS + WEB, deep + lies - 0.005, wide + lies - 0.005, middle],
  ], far ? 12 : 32)
  for (const s of [-1, 1]) {
    for (const edge of far ? [0] : [-1, 1]) {
      const y = (z) => 0.12 + 0.012 * Math.min(1, (z - CROSS) / 0.3) + edge * 0.0042
      seam(shell, far ? 0.01 : 0.0052, [
        ...[CROSS, 0.27, 0.33, 0.39, 0.45, 0.5, 0.53, 0.544].map((z) => onShirt(shirt, z, s * y(z), lies * (far ? 0.5 : 1), false)),
        ...[0.544, 0.53, 0.5, 0.46].map((z) => onShirt(shirt, z, s * y(z), lies + 0.004, true)),
      ])
    }
    oval(shell, -0.074, s * 0.193, 0.489, 0.058, 0.085, 0.064, 0, -s * 0.38)
  }
  // Overlapping rows of foam with rolled edges and a contrasting yoke.
  for (const [z, x, w] of [
    [0.17, -0.192, 0.119], [0.226, -0.189, 0.132], [0.282, -0.191, 0.146],
    [0.338, -0.202, 0.157], [0.394, -0.211, 0.17], [0.45, -0.186, 0.166],
  ]) {
    const yoke = z === 0.45
    if (far && !yoke) continue
    loft(yoke ? accent : shell, [
      [z - 0.026, 0.008, w * 0.89, x], [z - 0.019, 0.014, w, x],
      [z + 0.019, 0.014, w, x], [z + 0.026, 0.008, w * 0.93, x],
    ], far ? 12 : 24, wrap)
  }
  if (far) return
  for (const s of [-1, 1]) {
    seam(kit.trim, 0.004, outline.map(([z, , w, x]) =>
      [x - 0.004 + 1.65 * w ** 2, s * w, z + Math.max(0, z - 0.46) * 4 * w]))
    seam(accent, 0.007, [[-0.14, s * 0.146, 0.45], [-0.125, s * 0.207, 0.498], [-0.09, s * 0.261, 0.49]])
  }
}

// The knee cup projects 104 + 33 mm from the shin. A low block can put
// the bare knee closer than that to the dirt. Seat both the drawn trousers
// and the guard on the shell, leaving the recorded pose and feet alone.
export function fitKneePads(pose, width) {
  const height = 0.137 * width
  if (pose.legs.every(({ knee }) => knee.z >= height)) return pose
  const legs = pose.legs.map((leg) => leg.knee.z < height
    ? { ...leg, knee: leg.knee.clone().setZ(height) }
    : leg)
  return { ...pose, legs }
}

export function legGuard({ loft, oval, seam }, kit, far) {
  const shell = kit.gear ?? kit.dark
  const accent = kit.gear ? kit.trim : kit.primary
  const curve = (v) => { v.x += 5 * v.y ** 2 }
  // Taper from the calf to the instep, then overlap the knee cup.
  loft(shell, [
    [0.027, 0.01, 0.045, -0.083], [0.061, 0.022, 0.071, -0.081],
    [0.21, 0.024, 0.085, -0.083], [0.35, 0.024, 0.09, -0.088],
    [0.404, 0.018, 0.078, -0.089],
  ], far ? 10 : 24, curve)
  oval(shell, -0.067, 0, 0.443, 0.059, 0.092, 0.096)
  oval(accent, -0.104, 0, 0.443, 0.033, 0.075, 0.071)
  for (const [z, r] of [[0.105, 0.081], [0.235, 0.094], [0.331, 0.095]])
    loft(lining, [[z, r, r * 0.94, 0.009], [z + 0.025, r, r * 0.94, 0.009]], far ? 10 : 24)
  if (far) return
  loft(accent, [
    [0.067, 0.007, 0.023, -0.104], [0.19, 0.009, 0.049, -0.106],
    [0.32, 0.01, 0.058, -0.111], [0.362, 0.006, 0.042, -0.111],
  ], 20, curve)
  for (const s of [-1, 1]) {
    seam(kit.trim, 0.0035, [[-0.079, s * 0.061, 0.066], [-0.073, s * 0.077, 0.21], [-0.078, s * 0.08, 0.354]])
    oval(steel, -0.066, s * 0.092, 0.436, 0.011, 0.005, 0.011)
  }
}

// The helmet stays on. Only the padded wire frame follows the mask toss.
export function cage({ seam, oval, bar }, kit, far) {
  const shell = kit.gear ?? kit.dark
  oval(shell, -0.119, 0, -0.108, 0.035, 0.097, 0.035)
  oval(shell, -0.13, 0, 0.054, 0.023, 0.093, 0.025)
  const wire = far ? 0.009 : 0.0056
  // Paired uprights outside the sight lines, with an open window at eye level.
  for (const s of [-1, 1]) {
    seam(lining, 0.009, [[-0.05, s * 0.115, 0.05], [-0.044, s * 0.121, 0], [-0.063, s * 0.112, -0.073], [-0.112, s * 0.086, -0.117]])
    seam(steel, wire, [[-0.141, s * 0.077, 0.061], [-0.151, s * 0.075, -0.028], [-0.146, s * 0.065, -0.101]])
    if (!far) {
      bar(steel, [-0.175, s * 0.015, -0.026], [-0.172, s * 0.015, -0.103], wire)
      oval(kit.trim, -0.049, s * 0.123, 0.025, 0.009, 0.005, 0.009)
    }
  }
  for (const [z, x, y] of [[0.056, -0.05, 0.114], [-0.026, -0.046, 0.12], [-0.063, -0.058, 0.114], [-0.1, -0.088, 0.099]]) {
    seam(steel, wire, [
      [x, -y, z], [-0.149, -0.072, z], [-0.177, 0, z], [-0.149, 0.072, z], [x, y, z],
    ], false, far ? 4 : 6)
  }
  if (!far) seam(lining, 0.008, [[-0.115, -0.081, -0.112], [-0.141, -0.049, -0.144], [-0.15, 0, -0.15], [-0.141, 0.049, -0.144], [-0.115, 0.081, -0.112]])
}
