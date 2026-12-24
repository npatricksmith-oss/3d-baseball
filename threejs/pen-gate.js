import * as T from 'three'

const V = T.Vector3
// Seen from home a bullpen lies behind the fence from 8 to 22 degrees off center.
const PEN = [8, 22]
export const PEN_LENGTH_M = 23
const GATE_WIDTH = 1.5
const GATE_HEIGHT = 2.15
// From the end of the pen nearest center field to the middle of the gate.
const GATE_FROM_END = 1.8

export const bearing = ([x, y]) => (Math.abs(Math.atan2(x, y)) * 180) / Math.PI

// The top of the fence in front of the bullpen on one side (-1 left, 1 right), or null if there is no room for one.
export function penRun(park, side) {
  const run = []
  park.fence.forEach((point, i) => {
    const at = bearing(point)
    if (Math.sign(point[0]) === side && at >= PEN[0] && at <= PEN[1])
      run.push(new V(...point, park.heights?.[i] ?? park.height))
  })
  return run.length < 2 || run[0].distanceTo(run.at(-1)) < PEN_LENGTH_M ? null : run
}

// The gate in the fence, under the bullpen floor. `inside` is where a man starts behind it.
export function penGate(park, side) {
  const run = park?.fence && park.foulWalls?.length ? penRun(park, side) : null
  if (!run) return null
  if (bearing(run[0].toArray()) > bearing(run.at(-1).toArray())) run.reverse()
  let left = GATE_FROM_END
  let i = 1
  while (i < run.length - 1 && left > run[i].clone().sub(run[i - 1]).setZ(0).length()) {
    left -= run[i].clone().sub(run[i - 1]).setZ(0).length()
    i++
  }
  const along = run[i].clone().sub(run[i - 1]).setZ(0).normalize()
  const at = run[i - 1].clone().setZ(0).addScaledVector(along, left)
  const out = new V(-along.y, along.x, 0)
  if (out.dot(at) < 0) out.negate()
  return {
    side, at, along, out,
    height: Math.min(GATE_HEIGHT, Math.min(run[i].z, run[i - 1].z) - 0.2),
    inside: at.clone().addScaledVector(out, 1.3),
  }
}

// Each club has the bullpen on the side of its own dugout (visitors at third base), or the only one there is.
export function gateOf(park, team) {
  const side = team ? 1 : -1
  return penGate(park, side) ?? penGate(park, -side)
}

// The gate stands just in front of the fence, with a dark opening behind it. Returns a function that opens it.
export function drawPenGates(parent, park) {
  const gates = new Map()
  for (const side of [-1, 1]) {
    const gate = penGate(park, side)
    if (!gate) continue
    const group = new T.Group()
    group.name = side < 0 ? 'left-pen-gate' : 'right-pen-gate'
    group.position.copy(gate.at)
    // Local x runs along the fence and y into the park behind it.
    group.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(
      new V(gate.out.y, -gate.out.x, 0), gate.out, new V(0, 0, 1)))
    const box = (into, [w, d, h], [x, y, z], color) => {
      const part = new T.Mesh(new T.BoxGeometry(w, d, h), new T.MeshStandardMaterial({ color, roughness: 0.8 }))
      part.position.set(x, y, z)
      part.receiveShadow = true
      into.add(part)
      return part
    }
    const h = gate.height
    const dark = box(group, [GATE_WIDTH, 0.01, h], [0, -0.05, h / 2], '#0b0f0e')
    dark.name = 'opening'
    dark.visible = false
    const wall = new T.Color(park.wallColor ?? '#163d43')
    const leaf = new T.Group()
    leaf.name = 'leaf'
    leaf.position.set(-side * GATE_WIDTH / 2, -0.16, 0)
    const middle = side * GATE_WIDTH / 2
    box(leaf, [GATE_WIDTH, 0.03, h], [middle, 0, h / 2], wall.clone().multiplyScalar(0.8))
    const rail = '#8b979a'
    for (const z of [0.05, h - 0.035]) box(leaf, [GATE_WIDTH, 0.12, 0.07], [middle, 0, z], rail)
    for (const x of [0.035, GATE_WIDTH - 0.035]) box(leaf, [0.07, 0.12, h], [side * x, 0, h / 2], rail)
    group.add(leaf)
    parent.add(group)
    gates.set(side, { dark, leaf, side })
  }
  return (side, open) => {
    for (const gate of gates.values()) {
      const u = gate.side === side ? open : 0
      gate.dark.visible = u > 0
      gate.leaf.rotation.z = -gate.side * u * 1.75
    }
  }
}
