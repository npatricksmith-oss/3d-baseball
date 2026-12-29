// How a man's arms and trunk are bent in one drawn pose, in the terms a doctor
// uses: what his elbows, wrists, shoulders and spine do, how long the arms are
// drawn, and how far a hand is inside his own clothes or body. The checks in
// upper-body.test.js measure every frame of a game with it.
import { Vector3 as V } from 'three'
import { across, sideOf } from './axes.js'
import { segmentDistance, shoulderCap, solveArm } from './arms.js'
import { swingArm } from './bat-arm.js'
import { fittedBody, profile } from './profiles.js'
import { backCurve } from './spine.js'

const degrees = 180 / Math.PI
const cross = (a, b) => new V().crossVectors(a, b)
const between = (a, b) => a.angleTo(b) * degrees
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)) * degrees

// Solve the arms as rig.js does before it draws them.
export function drawnArms(pose, stature) {
  const caps = pose.arms.map((arm) => shoulderCap(pose, arm))
  const seats = caps.map((cap) => cap.clone())
  pose.arms.forEach((arm, i) => {
    if (arm.grip || arm.finishGrip) swingArm(pose, arm, caps[i], i ? 1 : -1, stature)
    else solveArm(arm, caps[i], i ? 1 : -1, stature, pose.gloveArm === i ? pose.glove : null)
  })
  return { caps, seats }
}

// The shirt's outline up the spine from the belt (uniform.js): height as a
// share of the trunk, then half its depth and half its width in metres.
// The shirt hangs over the belt in front and behind. At the sides of the waist
// it must stay this narrow, because the elbows of a man who runs go there.
const shirt = [
  [0.02, 0.115, 0.156], [0.2, 0.169, 0.203], [0.45, 0.148, 0.2],
  [0.65, 0.153, 0.217], [0.82, 0.15, 0.238], [0.93, 0.138, 0.25], [1, 0.123, 0.232],
]

// How deep a point is inside the shirt, in metres. Less than zero is outside.
function insideShirt(point, pelvis, trunk, { up, ahead, right, back }, build, body) {
  const from = point.clone().sub(pelvis)
  const h = from.dot(up) / trunk
  if (h <= shirt[0][0] || h >= 1) return -Infinity
  // The shirt goes round his back, which is a curve when he bends.
  from.subVectors(point, back(h).point)
  const i = shirt.findIndex(([z]) => z >= h)
  const [a, b] = [shirt[i - 1], shirt[i]]
  const u = (h - a[0]) / (b[0] - a[0])
  const chest = Math.min(1, Math.max(0, (h - 0.25) / 0.35))
  const depth = (a[1] + (b[1] - a[1]) * u) * build * (body.waist + (body.depth - body.waist) * chest)
  const width = (a[2] + (b[2] - a[2]) * u) * build * (body.waist + (body.chest - body.waist) * chest)
  const r = Math.hypot(from.dot(ahead) / depth, from.dot(right) / width)
  return r < 1e-6 ? depth : (1 / r - 1) * Math.hypot(from.dot(ahead), from.dot(right))
}

export function bodyAngles(pose, actor) {
  const { stature, build } = profile(actor)
  const { caps, seats } = drawnArms(pose, stature)
  const spine = pose.neck.clone().sub(pose.pelvis)
  const trunk = spine.length()
  const up = spine.clone().normalize()
  const right = sideOf(pose, pose.chest)
  right.addScaledVector(up, -right.dot(up)).normalize()
  const ahead = cross(up, right)
  const body = fittedBody(actor)
  const curve = backCurve(pose)
  // Bending at the waist is counted from upright and from where his hips face.
  const belt = across(pose.hips)
  const face = new V(-Math.cos(pose.hips), Math.sin(pose.hips), 0)
  const m = {
    'shoulder line': between(pose.arms[1].shoulder.clone().sub(pose.arms[0].shoulder), right),
    'trunk length': trunk / (0.51 * stature),
    'trunk twist': wrap(pose.chest - pose.hips),
    'trunk forward': Math.atan2(up.dot(face), up.z) * degrees,
    'trunk sideways': Math.asin(Math.max(-1, Math.min(1, up.dot(belt)))) * degrees,
  }
  const arms = pose.arms.map((arm, i) => {
    const s = i ? 1 : -1
    const cap = caps[i]
    const out = right.clone().multiplyScalar(s)
    const upper = arm.elbow.clone().sub(cap)
    const fore = arm.wrist.clone().sub(arm.elbow)
    const seat = cap.clone().sub(pose.neck)
    const a = {
      'upper arm length': upper.length() / (0.315 * stature),
      'forearm length': fore.length() / (0.272 * stature),
      'shoulder pulled': cap.distanceTo(seats[i]) / stature,
      'elbow bend': between(upper, fore),
    }
    upper.normalize()
    fore.normalize()
    a['arm raised'] = between(upper, up.clone().negate())
    a['arm behind'] = Math.asin(-upper.dot(ahead)) * degrees
    a['arm crossing'] = Math.asin(-upper.dot(out)) * degrees
    // Straight out to the side is 0, straight ahead 90, and more is across
    // the chest. Behind the back is less than zero.
    a['arm across'] = Math.atan2(upper.dot(ahead), upper.dot(out)) * degrees
    // How far the upper arm is rolled about its own length. With the elbow bent
    // and the hanging arm at his side, a forearm that points ahead is 0. Raise
    // that arm to the side, then sweep it level round to the front, and it is
    // still 0 with the forearm across his chest. Rolled out (a cocked throw) is
    // more than zero, rolled in (a hand behind the back) is less.
    const down = up.clone().negate()
    const axis = cross(down, upper)
    const by = Math.atan2(axis.length(), down.dot(upper))
    if (axis.lengthSq() < 1e-12) axis.copy(ahead)
    axis.normalize()
    const zero = ahead.clone().applyAxisAngle(axis, by)
    const rolled = out.clone().applyAxisAngle(axis, by)
    a['shoulder roll'] = wrap(Math.atan2(fore.dot(rolled), fore.dot(zero))
      + (a['arm across'] / degrees) * (1 - Math.cos(by)))
    // The forearm's own frame: toward the wrist, back toward the shoulder, and
    // the elbow's hinge (arms.js). The palm turns about the first.
    const back = upper.clone().addScaledVector(fore, -upper.dot(fore)).negate().normalize()
    const hinge = cross(fore, back)
    const e = arm.palm.elements
    const palm = [0, 4, 8].map((k) => new V(e[k], e[k + 1], e[k + 2]).normalize())
    const [x, y, z] = palm.map((v) => new V(v.dot(fore), v.dot(back), v.dot(hinge)))
    // First the forearm turns the palm up or down, then the wrist bends toward
    // the palm or its back, then sideways: the order arms.js puts them in.
    a['palm up'] = s * Math.atan2(-z.y, z.z) * degrees
    a['wrist toward palm'] = s * Math.asin(Math.max(-1, Math.min(1, z.x))) * degrees
    a['wrist toward thumb'] = Math.atan2(-y.x, x.x) * degrees
    const frame = { up, ahead, right, back: curve }
    const inside = (p, r) => insideShirt(p, pose.pelvis, trunk, frame, build, body) + r
    const middle = arm.wrist.clone().addScaledVector(palm[0], 0.06)
    a['hand in shirt'] = Math.max(inside(middle, 0.02), inside(arm.wrist, 0.03))
    a['forearm in shirt'] = Math.max(...[0.25, 0.5, 0.75].map((u) => inside(arm.elbow.clone().lerp(arm.wrist, u), 0.035)))
    a['elbow in shirt'] = inside(arm.elbow, 0.04)
    const legs = pose.legs.flatMap(({ hip, knee, ankle }) => [[hip, knee, 0.085], [knee, ankle, 0.06]])
    const gap = (p, q, r) => Math.max(...legs.map(([a1, b1, leg]) => leg * build + r - segmentDistance(p, q, a1, b1)))
    a['hand in leg'] = gap(arm.wrist, middle, 0.025)
    a['forearm in leg'] = gap(arm.elbow, arm.wrist, 0.035)
    const head = pose.neck.clone().addScaledVector(up, 0.106)
    head.z += 0.09
    a['hand in head'] = 0.11 + 0.025 - segmentDistance(arm.wrist, middle, head, head)
    a['forearm in head'] = 0.11 + 0.035 - segmentDistance(arm.elbow, arm.wrist, head, head)
    return { m: a, upper, fore, cap, elbow: arm.elbow, wrist: arm.wrist, back, palm }
  })
  return { trunk: m, arms, frame: { up, right, ahead }, neck: pose.neck, pelvis: pose.pelvis }
}
