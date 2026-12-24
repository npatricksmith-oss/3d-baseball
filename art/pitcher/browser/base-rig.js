// Puts BASE 05 on the pitcher of the browser viewer, for the comparison only (README.md).
// `retarget` is the client's BbBase::Retarget (BbBaseRetarget.inl) line for line, in its
// frame: cm, X left, Y forward, Z up. check.mjs holds the two against each other.
import { Matrix3, Matrix4, Quaternion as Q, Vector3 as V } from 'three'

const clamp = (x, a, b) => Math.max(a, Math.min(b, x))
const turned = (q, v) => v.clone().applyQuaternion(q)
const about = (axis, angle) => new Q().setFromAxisAngle(axis, angle)
const mul = (...qs) => qs.reduce((a, b) => a.clone().multiply(b))
const sub = (a, b) => a.clone().sub(b)
const cross = (a, b) => a.clone().cross(b)
const slerp = (a, b, t) => a.clone().slerp(b, t)
const align = (parent, rest, goal) =>
  new Q().setFromUnitVectors(turned(parent, rest.clone().normalize()), goal.clone().normalize()).multiply(parent)

// B: 34 bind points. S: { pelvis, hip, chest, head, shoulder[], elbow[], wrist[], knee[],
// ankle[], foot[], grip[], roll[], flex[] }, side 0 the glove hand of a right-hander.
// `hand[side]` replaces roll and flex with the hand's own turn.
export function retarget(B, S) {
  const J = []
  const child = (i, parent, q) => {
    J[i] = { p: turned(J[parent].q, sub(B[i], B[parent])).add(J[parent].p), q }
  }
  J[0] = { p: new V(), q: new Q() }
  J[1] = { p: S.pelvis.clone(), q: S.hip.clone() }
  for (let i = 2; i <= 6; i++) child(i, i - 1, slerp(S.hip, S.chest, (i - 1) / 5))
  const rest = B[11].clone().add(B[23]).multiplyScalar(0.5).sub(B[6])
  const shift = S.shoulder[0].clone().add(S.shoulder[1]).multiplyScalar(0.5).sub(J[6].p).sub(turned(S.chest, rest))
  for (let i = 2; i <= 6; i++) J[i].p.addScaledVector(shift, (i - 1) / 5)
  for (let i = 7; i <= 9; i++) child(i, i - 1, slerp(S.chest, S.head, (i - 6) / 3))
  for (const side of [0, 1]) {
    const a = 10 + 12 * side
    child(a, 6, S.chest)
    const e = S.elbow[side], w = S.wrist[side], k = S.knee[side], ankle = S.ankle[side]
    const upper = sub(e, S.shoulder[side]).normalize()
    const fore = sub(w, e).normalize()
    const swing = align(S.chest, sub(B[a + 2], B[a + 1]), upper)
    const reach = align(swing, sub(B[a + 3], B[a + 2]), fore)
    const bindAxis = cross(sub(B[a + 2], B[a + 1]), sub(B[a + 3], B[a + 2])).normalize()
    const from = turned(reach, bindAxis)
    const axis = cross(upper, fore)
    const weight = clamp((axis.length() - 0.06) / 0.22, 0, 1)
    const twist = weight * Math.atan2(cross(from, axis).dot(fore), from.dot(axis))
    const straight = align(reach, sub(B[a + 9], B[a + 3]), fore)
    let palm = twist + (S.roll?.[side] ?? 0)
    let hand
    if (S.hand) {
      // The viewer already knows how the hand is turned. Share its roll with the forearm.
      hand = S.hand[side].clone()
      const own = hand.clone().multiply(straight.clone().invert())
      palm = 2 * Math.atan2(new V(own.x, own.y, own.z).dot(fore), own.w)
      palm -= 2 * Math.PI * Math.round((palm - twist) / (2 * Math.PI))
    } else {
      hand = align(mul(about(fore, palm), reach), sub(B[a + 9], B[a + 3]), fore)
      const flex = S.flex[side]
      if (flex) hand = mul(about(cross(fore, axis).normalize(), flex), hand)
    }
    const u = mul(about(upper, 0.23 * twist), swing)
    const l = mul(about(fore, 0.63 * palm), reach)
    J[a].q = slerp(S.chest, swing, 0.22)
    J[a + 1] = { p: S.shoulder[side].clone(), q: u }
    J[a + 2] = { p: e.clone(), q: l }
    J[a + 3] = { p: w.clone(), q: hand }
    child(a + 4, 1, S.hip)
    const thigh = align(S.hip, sub(B[a + 5], B[a + 4]), sub(k, J[a + 4].p))
    const calf = align(thigh, sub(B[a + 6], B[a + 5]), sub(ankle, k))
    J[a + 4].q = thigh
    J[a + 5] = { p: k.clone(), q: calf }
    const ahead = new V(0, 1, 0)
    const toe = turned(S.foot[side], ahead)
    const tip = clamp((-toe.z - 0.3) / 0.45, 0, 1)
    const lift = clamp((ankle.z - k.z + 37) / 40, 0, 1)
    const mix = lift + (1 - lift) * tip * tip * (3 - 2 * tip)
    J[a + 6] = { p: ankle.clone(), q: slerp(S.foot[side], align(calf, ahead, toe), mix * mix * (3 - 2 * mix)) }
    J[a + 7] = { p: e.clone(), q: slerp(u, l, 0.5) }
    J[a + 8] = { p: k.clone(), q: slerp(thigh, calf, 0.5) }
    const grip = S.grip[side]
    const sign = side ? -1 : 1
    const along = sub(B[a + 9], B[a + 3]).normalize()
    const across = cross(cross(along, sub(B[a + 11], B[a + 3])), along).normalize()
    const thumb = new V(0.36835, -sign * 0.04873, -sign * 0.42844)
    child(a + 9, a + 3, mul(J[a + 3].q, about(across, sign * 0.241 * grip)))
    child(a + 10, a + 9, mul(J[a + 9].q, about(across, sign * 0.674 * grip)))
    child(a + 11, a + 3, mul(J[a + 3].q, about(thumb.clone().normalize(), -thumb.length() * grip)))
  }
  return J
}

// The same pose seen in a mirror, for a left-hander: sides swapped, X turned over.
const partner = (i) => (i < 10 ? i : i < 22 ? i + 12 : i - 12)
export const mirrored = (J) =>
  J.map((_, i) => {
    const { p, q } = J[partner(i)]
    return { p: new V(-p.x, p.y, p.z), q: new Q(q.x, -q.y, -q.z, q.w) }
  })

// Between that frame and the model's own: metres, Y up, +Z ahead, right-handed.
export const toModel = ({ p, q }) => ({ p: new V(p.x, p.z, p.y).multiplyScalar(0.01), q: new Q(-q.x, -q.z, -q.y, q.w) })
export const fromModel = (v) => new V(v.x, v.z, v.y).multiplyScalar(100)
const fromModelTurn = (q) => new Q(-q.x, -q.z, -q.y, q.w)

export const bindPoints = (skeleton) =>
  skeleton.boneInverses.map((m) => fromModel(new V().setFromMatrixPosition(m).negate()))

// Joints in model space straight on to the bones, whose bind frames are all parallel.
export function setBones(skeleton, joints) {
  const world = joints.map(({ p, q }) => new Matrix4().compose(p, q, new V(1, 1, 1)))
  const order = new Map(skeleton.bones.map((bone, i) => [bone, i]))
  skeleton.bones.forEach((bone, i) => {
    const up = order.get(bone.parent)
    bone.matrixAutoUpdate = false
    bone.matrix.copy(world[i])
    if (up !== undefined) bone.matrix.premultiply(world[up].clone().invert())
    bone.matrixWorldNeedsUpdate = true
  })
}

// The nearest pure turn to a bone that may also be stretched or sheared.
function turnOf(matrix) {
  const r = new Matrix3().setFromMatrix4(matrix)
  for (let n = 0; n < 12; n++) {
    const next = r.clone().invert().transpose()
    r.elements.forEach((x, i) => (r.elements[i] = (x + next.elements[i]) / 2))
  }
  return new Q().setFromRotationMatrix(new Matrix4().setFromMatrix3(r))
}

const palmFrame = (hand, middle, index, pinky) => {
  const along = sub(middle, hand).normalize()
  const side = sub(index, pinky)
  side.addScaledVector(along, -side.dot(along)).normalize()
  return new Matrix4().makeBasis(along, side, cross(along, side))
}

// Reads the 53 joints of the viewer's pitcher and returns the pose BASE 05 needs.
// `inside` maps the drawn picture to the model's frame. `scale` is his size against BASE 05.
export function poseFrom(skeleton, inside, scale, palms, grips) {
  const at = {}
  const rest = {}
  skeleton.bones.forEach((bone, i) => {
    at[bone.name] = inside.clone().multiply(bone.matrixWorld)
    rest[bone.name] = new V().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
  })
  const point = (name) => fromModel(new V().setFromMatrixPosition(at[name])).divideScalar(scale)
  const turn = (name) => fromModelTurn(turnOf(at[name]))
  const both = (name, get = point) => ['_l', '_r'].map((s) => get(name + s))
  const hips = both('thigh')
  const hand = ['_l', '_r'].map((s, i) => {
    const mine = palmFrame(rest['hand' + s], rest['middle_01' + s], rest['index_01' + s], rest['pinky_01' + s])
    const bind = new Q().setFromRotationMatrix(palms[i].clone().multiply(mine.transpose())).invert()
    return fromModelTurn(turnOf(at['hand' + s]).multiply(bind))
  })
  return {
    pelvis: hips[0].clone().add(hips[1]).multiplyScalar(0.5),
    hip: turn('pelvis'), chest: turn('spine_03'), head: turn('head'),
    shoulder: both('upperarm'), elbow: both('lowerarm'), wrist: both('hand'),
    knee: both('calf'), ankle: both('foot'), foot: both('foot', turn),
    hand, grip: grips,
  }
}

// BASE 05's own palms, from the joints the skeleton was fitted to (player-master-05).
export const palmsOf = (guides) =>
  ['_l', '_r'].map((s) => {
    const [hand, middle, index, pinky] = ['hand', 'middle_01', 'index_01', 'pinky_01'].map((name) => {
      const [x, y, z] = guides[name + s]
      return new V(x, z, -y)
    })
    return palmFrame(hand, middle, index, pinky)
  })

// Where the ball sits in the closed hand, from the hand joint in bind space (GripOffset), cm.
export const GRIP = [new V(1.70668, 2.61081, -11.52564), new V(-1.70668, 2.61081, -11.52564)]
