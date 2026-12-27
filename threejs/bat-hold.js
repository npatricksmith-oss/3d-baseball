import { Matrix4, Quaternion, Vector3 as V } from 'three'
import { shoulderCap, solveArm } from './arms.js'
import { across, basis, clamp, ease, forward, lerp } from './axes.js'
import { gripChain } from './bat-arm.js'
import { BOTTOM_GRIP, TOP_GRIP, batDepth, batReach, batSlant } from './grips.js'

// How a hitter holds his bat while he waits, walks to the plate and gets into
// his stance (#235). One number says where the bat is:
//   0    down at his side in the bottom hand, barrel low and ahead of him
//   0.5  up in front of his chest in both hands
//   1    his own stance
// The barrel goes up and down in front of him, so it never crosses his legs or
// the catcher. Everything is in the hitter's mirrored space (swing.js): his
// front arm, the one with the bottom hand, is arms[1].
export const DOWN = 0
export const FRONT = 0.5
export const STANCE = 1

// The least angle between his upper arm and his forearm.
const FOLDED = 34.5 * Math.PI / 180
const X = new V(1, 0, 0)
const Z = new V(0, 0, 1)
// Out to the front-arm side, ahead and up, from the middle of his hips. Shares of his height.
const HANDS = [[0.32, 0.05, -0.2], [0.1, 0.35, 0.13]]
const BARREL = [[0.2, 0.62, -0.76], [-0.1, 0.46, 0.88]]
// How much of a free arm's swing the arm with the bat has. The bat goes with it
// in one piece: as the arm comes forward the barrel comes up.
// It goes back less far, because the thigh of that side is then in front.
const BAT_SWING = 0.5
const BAT_BACK = 0.36
// Which way each elbow bends: out to its own side, ahead and up.
const ELBOWS = [[0.45, -0.75, -0.45], [0.6, -0.25, -0.75]]
const STEPS = 40
const TURNS = 60

const flip = (v) => new V(-v.x, v.y, v.z)

// The same body on the other side of the mirror, for a man whose next pose is there.
export function inMirror(pose, mirror) {
  if (pose.mirror === mirror) return pose
  const across = (a) => Math.PI - a
  const limb = (from) => Object.fromEntries(Object.entries(from).map(([key, value]) =>
    [key, value instanceof V ? flip(value) : key === 'toe' ? across(value) : key === 'opening' || key === 'bank' ? -value : value]))
  return {
    ...pose, mirror,
    gloveArm: pose.gloveArm == null ? pose.gloveArm : 1 - pose.gloveArm,
    hips: across(pose.hips), chest: across(pose.chest), head: across(pose.head),
    pelvis: flip(pose.pelvis), neck: flip(pose.neck),
    arms: [limb(pose.arms[1]), limb(pose.arms[0])],
    legs: [limb(pose.legs[1]), limb(pose.legs[0])],
  }
}

// A hitter who bats left has his pose stored as its mirror image, also as he runs the bases. This is
// the man where he is drawn, for anybody who has to reach him or keep off him.
export const asDrawn = (pose) => (pose.mirror < 0 ? inMirror(pose, 1) : pose)

// His chest's own axes, from the middle of his hips.
function chestFrame({ pelvis, chest }) {
  const turn = new Quaternion().setFromRotationMatrix(
    new Matrix4().makeBasis(across(chest), forward(chest), new V(0, 0, 1)))
  const back = turn.clone().invert()
  return {
    turn, back,
    into: (p) => p.clone().sub(pelvis).applyQuaternion(back),
    out: (p) => p.clone().applyQuaternion(turn).add(pelvis),
  }
}

const mix = (rows, stance, k) => k < FRONT
  ? rows[0].clone().lerp(rows[1], k / FRONT)
  : rows[1].clone().lerp(stance, (k - FRONT) / (1 - FRONT))

const slerp = (a, b, u) => a.clone().applyQuaternion(
  new Quaternion().slerp(new Quaternion().setFromUnitVectors(a, b), u))

export function bend(cap, wrist, pole, upper, lower) {
  const axis = wrist.clone().sub(cap)
  const reach = axis.length()
  axis.normalize()
  const along = clamp((upper ** 2 - lower ** 2 + reach ** 2) / (2 * reach), -upper, upper)
  const out = pole.clone().addScaledVector(axis, -pole.dot(axis)).normalize()
  return cap.clone().addScaledVector(axis, along).addScaledVector(out, Math.sqrt(Math.max(0, upper ** 2 - along ** 2)))
}

// How far a wrist and forearm are from an easy hold, in the angles of bat-arm.js.
export function strain(cap, elbow, wrist, palm, side) {
  const fore = wrist.clone().sub(elbow).normalize()
  const upper = elbow.clone().sub(cap).normalize()
  const hand = fore.clone().applyQuaternion(palm.clone().invert())
  const flex = Math.asin(clamp(hand.z, -1, 1))
  const bent = Math.atan2(hand.y, hand.x)
  const thumb = new V(0, 1, 0).applyQuaternion(palm).projectOnPlane(fore).normalize()
  const inside = upper.projectOnPlane(fore).negate().normalize()
  const roll = -side * Math.atan2(thumb.clone().cross(inside).dot(fore), thumb.dot(inside))
  const over = (x, limit) => (x / limit) ** 2 + 20 * Math.max(0, Math.abs(x) / limit - 0.85) ** 2
  return over(flex, 1.15) + over(bent, 0.76) + over(roll - 0.75, 1.1)
}

// Work out once, from his stance and his bat in it, how each hand sits on the
// handle all the way down. `bat` has the knob and the rotation in world space.
export function batHold(stance, bat, stature) {
  const frame = chestFrame(stance)
  const knob = new V(stance.mirror * bat.position.x, bat.position.y, bat.position.z)
  const shaft = X.clone().applyQuaternion(bat.rotation)
  shaft.x *= stance.mirror
  const lines = {
    hand: { rows: HANDS.map((v) => new V(...v).multiplyScalar(stature)), stance: frame.into(knob.addScaledVector(shaft, BOTTOM_GRIP)) },
    barrel: { rows: BARREL.map((v) => new V(...v).normalize()), stance: shaft.applyQuaternion(frame.back).normalize() },
  }
  const barrelAt = (k) => k < FRONT ? slerp(lines.barrel.rows[0], lines.barrel.rows[1], k / FRONT)
    : slerp(lines.barrel.rows[1], lines.barrel.stance, (k - FRONT) / (1 - FRONT))
  const handAt = (k, i) => {
    const hand = mix(lines.hand.rows, lines.hand.stance, k)
    // Up first and then in, so that the barrel passes outside his knee.
    const u = Math.min(1, k / FRONT)
    hand.x += (lines.hand.rows[0].x - lines.hand.rows[1].x) * u * (1 - u)
    return hand.addScaledVector(barrelAt(k), i ? 0 : TOP_GRIP - BOTTOM_GRIP)
  }

  const arms = [0, 1].map((i) => {
    const side = i ? 1 : -1
    const held = gripChain(stance.arms[i], side, stature)
    const [cap, elbow, wrist] = [held.cap, held.elbow, held.wrist].map(frame.into)
    const palm = frame.back.clone().multiply(new Quaternion().setFromRotationMatrix(held.palm))
    const pole = elbow.clone().sub(cap.clone().lerp(wrist, 0.5)).normalize()
    const standing = new V(side * 0.19, 0, 0.44).multiplyScalar(stature)
    const poles = ELBOWS.map(([x, y, z]) => new V(side * x, y, z).normalize())
    // Out of his stance the bat lies along his bottom hand again (grips.js).
    const { slide = i } = stance.arms[i]
    const slideAt = (k) => lerp(i, slide, ease(k, FRONT, 1))
    const leansAt = (k) => new Quaternion().setFromAxisAngle(Z, lerp(...batSlant, slideAt(k)) - lerp(...batSlant, slide))
    const offsetAt = (k) => new V(lerp(...batReach, slideAt(k)), 0, -side * batDepth)
    const arm = {
      side, cap, slideAt, offsetAt,
      upper: elbow.distanceTo(cap), lower: wrist.distanceTo(elbow),
      poleAt: (k) => mix(poles, pole, k),
    }
    // Follow the bat down from the stance, then turn each hand round the handle
    // as little as an easy wrist needs.
    const rows = []
    let turned = palm
    let before = barrelAt(1)
    for (let n = STEPS; n >= 0; n--) {
      const k = n / STEPS
      const along = barrelAt(k)
      turned = new Quaternion().setFromUnitVectors(before, along).multiply(turned)
      before = along
      const u = ease(k, FRONT, 1)
      const shoulder = standing.clone().lerp(cap, u)
      const [upper, lower] = [lerp(0.315 * stature, arm.upper, u), lerp(0.272 * stature, arm.lower, u)]
      const hand = handAt(k, i)
      const offset = offsetAt(k)
      const leant = turned.clone().multiply(leansAt(k))
      const costs = Array.from({ length: TURNS }, (_, j) => {
        const q = new Quaternion().setFromAxisAngle(along, (j / TURNS) * 2 * Math.PI).multiply(leant)
        const cuff = hand.clone().sub(offset.clone().applyQuaternion(q))
        const reach = Math.max(0, cuff.distanceTo(shoulder) - 0.98 * (upper + lower))
        return { q, cost: strain(shoulder, bend(shoulder, cuff, arm.poleAt(k), upper, lower), cuff, q, side) + 400 * reach * reach }
      })
      const last = rows.at(-1)
      for (const [j, row] of costs.entries()) {
        if (!last) {
          row.total = j ? Infinity : 0
          continue
        }
        row.total = Infinity
        for (let d = -4; d <= 4; d++) {
          const from = (j + d + TURNS) % TURNS
          const total = last[from].total + 0.12 * d * d + row.cost
          if (total < row.total) Object.assign(row, { total, from })
        }
      }
      rows.push(costs)
    }
    const palms = Array(STEPS + 1)
    let j = rows.at(-1).reduce((best, row, at, all) => (row.total < all[best].total ? at : best), 0)
    for (let n = rows.length - 1; n >= 0; n--) {
      palms[STEPS - n] = rows[n][j].q
      j = rows[n][j].from
    }
    arm.palmAt = (k) => {
      const at = clamp(k, 0, 1) * STEPS
      const n = Math.min(STEPS - 1, Math.floor(at))
      const q = palms[n].clone().slerp(palms[n + 1], at - n)
      // Keep the handle in the fingers between two steps.
      const [low, high] = [n, n + 1].map((m) => barrelAt(m / STEPS).applyQuaternion(palms[m].clone().invert()))
      const handle = low.lerp(high, at - n).applyQuaternion(q)
      return new Quaternion().setFromUnitVectors(handle.normalize(), barrelAt(k)).multiply(q)
    }
    return arm
  })
  return { arms, handAt, barrelAt, stature }
}

// Put the bat in his hands: the same body with new arms. Below about 0.3 his top
// hand is off the bat and swings as it did in `pose`.
export function holdBat(pose, hold, k) {
  const { stature } = hold
  const frame = chestFrame(pose)
  const u = ease(k, FRONT, 1)
  // At his side the bat goes with the arm as he walks, less far than a free hand.
  const { shoulder: joint } = pose.arms[1]
  const free = pose.arms[1].elbow.clone().sub(joint)
  const ahead = Math.atan2(free.dot(forward(pose.chest)), -free.z)
  const swing = new Quaternion().setFromAxisAngle(across(pose.chest),
    lerp(BAT_BACK, BAT_SWING, ease(ahead, -0.3, 0.3)) * ahead * (1 - ease(k, 0, 0.18)))
  const barrel = hold.barrelAt(k).applyQuaternion(frame.turn).applyQuaternion(swing)
  const handAt = (i) => frame.out(hold.handAt(k, i)).sub(joint).applyQuaternion(swing).add(joint)
  const arms = hold.arms.map((arm, i) => {
    const { side } = arm
    const free = { ...pose.arms[i] }
    for (const key of ['shoulder', 'elbow', 'hand']) free[key] = free[key].clone()
    delete free.carry
    const natural = shoulderCap(pose, free)
    const palm = swing.clone().multiply(frame.turn).multiply(arm.palmAt(k))
    const hand = handAt(i)
    const wrist = hand.clone().sub(arm.offsetAt(k).applyQuaternion(palm))
    const cap = natural.clone().lerp(frame.out(arm.cap), u)
    const [upper, lower] = [lerp(0.315 * stature, arm.upper, u), lerp(0.272 * stature, arm.lower, u)]
    // A shoulder gives a little before an arm is straight or an elbow is folded shut.
    const gap = wrist.clone().sub(cap)
    const reach = gap.length()
    const most = 0.995 * (upper + lower)
    const least = Math.sqrt(upper ** 2 + lower ** 2 - 2 * upper * lower * Math.cos(FOLDED))
    cap.addScaledVector(gap.normalize(), reach - clamp(reach, least, most))
    const pole = arm.poleAt(k).applyQuaternion(frame.turn)
    const on = i ? 1 : ease(k, 0.2, 0.44)
    if (on < 1) {
      const loose = natural.clone()
      delete free.grip
      delete free.finishGrip
      delete free.guide
      solveArm(free, loose, side, stature)
      const swung = free.elbow.clone().sub(loose.clone().lerp(free.wrist, 0.5)).normalize()
      cap.lerp(loose, 1 - on)
      wrist.lerp(free.wrist, 1 - on)
      palm.slerp(new Quaternion().setFromRotationMatrix(free.palm), 1 - on)
      hand.lerp(free.hand, 1 - on)
      pole.lerp(swung, 1 - on)
    }
    const elbow = bend(cap, wrist, pole, upper, lower)
    return {
      shoulder: pose.arms[i].shoulder.clone(), elbow, hand, grip: barrel.clone(), release: 1 - on, open: free.open ?? 0.35, slide: arm.slideAt(k),
      carry: {
        cap, elbow: elbow.clone(), wrist, palm: new Matrix4().makeRotationFromQuaternion(palm),
        upper: elbow.clone().sub(cap).normalize(), fore: wrist.clone().sub(elbow).normalize(),
      },
    }
  })
  const knob = handAt(1).addScaledVector(barrel, -BOTTOM_GRIP)
  const shaft = barrel.clone()
  shaft.x *= pose.mirror
  knob.x *= pose.mirror
  return { ...pose, arms, carriedBat: { position: knob, rotation: new Quaternion().setFromUnitVectors(X, shaft) } }
}
