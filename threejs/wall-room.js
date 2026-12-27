import { Vector3 } from 'three'
import { across, angle, clamp, ease, forward, lerp } from './axes.js'
import { walls } from './ease-down.js'
import { solveLeg } from './legs.js'
import { joint } from './motion.js'
import { poseAt } from './tracks.js'
import { handToTheWall, meetTheWall, wallPlan } from './wall-play.js'

// The recording knows where the walls are, and keeps a fielder's place on
// the field in front of them. His pose is worked out as if he stood in the
// open. Against a wall his arm would go back through the padding, so bring
// each hand, elbow and shoe to the near side of it. The hand then slides
// along the wall and the elbow folds: a short throw, as he has no room for
// a long one.

// How near a wall his recorded place has to be for a limb to reach it.
const NEAR_M = 1.9
// Room for the flesh round each joint, in metres.
const TRUNK_M = 0.17
// More when he only stands there: room for the elbow, which else goes into his ribs.
const ARM_ROOM_M = 0.1
const HAND_M = 0.13
const JOINT_M = 0.08
const SHOE_M = 0.05
const TOE_M = 0.19

const sidesOf = new WeakMap()

// The walls close to a point, each with the direction out through it.
function near(park, root) {
  let sides = sidesOf.get(park)
  if (!sides) sidesOf.set(park, (sides = walls(park).filter((w) => w.height > 0)))
  const found = []
  for (const { from, to, height } of sides) {
    const dx = to[0] - from[0]
    const dy = to[1] - from[1]
    const length = Math.hypot(dx, dy)
    if (!length) continue
    const along = ((root.x - from[0]) * dx + (root.y - from[1]) * dy) / length
    const off = ((root.x - from[0]) * dy - (root.y - from[1]) * dx) / length
    if (Math.abs(off) > NEAR_M || along < -NEAR_M || along > length + NEAR_M) continue
    const out = off > 0 ? -1 : 1
    found.push({ from, height, length, x: dx / length, y: dy / length, nx: (out * dy) / length, ny: (-out * dx) / length })
  }
  return found
}

// Move a point back in front of the walls, leaving `room`. A hand above the
// top of the padding is free to reach over it: `reaches` is 1 as the glove meets the ball there.
function clear(point, sides, room, reaches = 0) {
  let moved = 0
  for (const w of sides) {
    const x = point.x - w.from[0]
    const y = point.y - w.from[1]
    const along = x * w.x + y * w.y
    const past = x * w.nx + y * w.ny
    // Behind a bend in the wall a point lies past the end of both panels.
    const ends = 0.05 + Math.max(0, past)
    if (along < -ends || along > w.length + ends) continue
    const free = lerp(ease(point.z, w.height - 0.1, w.height + 0.2), 1, reaches * ease(point.z, w.height - 0.03, w.height + 0.05))
    const over = (past + room) * (1 - free)
    if (over <= 0) continue
    point.x -= w.nx * over
    point.y -= w.ny * over
    moved = Math.max(moved, over)
  }
  return moved
}

// Turn an elbow or a knee that is still in the wall out of it: the least turn
// about the line from shoulder to hand, or from hip to shoe, that does it.
const TURNS = 24
function fold(from, bend, to, sides) {
  const deep = (at) => clear(at.clone(), sides, JOINT_M)
  if (deep(bend) < 0.005) return
  const axis = to.clone().sub(from).normalize()
  const middle = from.clone().addScaledVector(axis, bend.clone().sub(from).dot(axis))
  const arm = bend.clone().sub(middle)
  const turned = (angle) => arm.clone().applyAxisAngle(axis, angle).add(middle)
  let best = { angle: 0, depth: deep(bend) }
  for (let i = 1; i <= TURNS && best.depth >= 0.005; i++)
    for (const side of [1, -1]) {
      const angle = (side * i * Math.PI) / TURNS
      const depth = deep(turned(angle))
      if (depth < best.depth) best = { angle, depth, from: (side * (i - 1) * Math.PI) / TURNS }
    }
  // Only as far as he needs, so that it turns smoothly from one picture to the next.
  if (best.depth < 0.005)
    for (let i = 0; i < 8; i++) {
      const angle = (best.from + best.angle) / 2
      if (deep(turned(angle)) < 0.005) best.angle = angle
      else best.from = angle
    }
  bend.copy(turned(best.angle))
}

// A knee with no room in front of it opens out to its own side, never back.
const OPEN = 1.3
function openKnee(leg, sides, side) {
  const { hip, knee, ankle } = leg
  const at = knee.clone()
  const past = clear(at, sides, JOINT_M)
  if (!past) return
  const middle = hip.clone().lerp(ankle, 0.5)
  const bend = knee.clone().sub(middle)
  // As far round as takes the bend out of the wall.
  const turn = OPEN * ease(past / Math.max(0.05, bend.length()), 0, 1.2)
  const axis = hip.clone().sub(ankle).normalize()
  const out = across(leg.toe).multiplyScalar(side)
  const way = Math.sign(axis.clone().cross(bend).dot(out)) || 1
  knee.copy(middle).add(bend.applyAxisAngle(axis, way * turn))
  clear(knee, sides, 0.02)
}

// Swing an elbow round the line from the shoulder to the hand, only as far as it
// takes to clear the walls. It moves evenly as he and his hand do.
function swing({ shoulder, elbow, hand }, sides, share) {
  const middle = shoulder.clone().lerp(hand, 0.5)
  const axis = hand.clone().sub(shoulder).normalize()
  // Twice, for a corner.
  for (const w of [...sides, ...sides]) {
    const bend = elbow.clone().sub(middle)
    const long = bend.length()
    const off = new Vector3(-w.nx, -w.ny, 0).addScaledVector(axis, w.nx * axis.x + w.ny * axis.y)
    const most = off.length()
    if (long < 1e-4 || most < 1e-4) continue
    off.divideScalar(most)
    const [x, y] = [elbow.x - w.from[0], elbow.y - w.from[1]]
    const along = x * w.x + y * w.y
    const here = share * (1 - ease(Math.max(-along, along - w.length), 0.05, 0.3)) * (1 - ease(elbow.z, w.height - 0.1, w.height + 0.2))
    if (!here) continue
    const past = (middle.x - w.from[0]) * w.nx + (middle.y - w.from[1]) * w.ny + JOINT_M
    const widest = Math.acos(clamp(past / (long * most), -1, 1))
    const now = off.angleTo(bend)
    if (now <= widest) continue
    const round = new Vector3().crossVectors(off, bend)
    if (round.lengthSq() < 1e-10) round.copy(axis)
    // One that points straight at the wall goes straight away from it, so that it
    // does not jump from one side to the other.
    const kept = widest * Math.min(1, (1.4 * Math.sin(now)) / Math.max(1e-6, Math.sin(widest)))
    elbow.copy(middle).add(off.multiplyScalar(long).applyAxisAngle(round.normalize(), now + (kept - now) * here))
  }
}

// His shoe in front of the walls. True when that moved it.
function clearShoe({ print, toe }, sides) {
  const before = print.clone()
  clear(print, sides, SHOE_M)
  const tip = print.clone().addScaledVector(forward(toe), TOE_M)
  const at = tip.clone()
  clear(tip, sides, SHOE_M)
  print.add(tip.sub(at))
  return print.distanceTo(before) > 1e-6
}

// How far his hips come down when the walls push them so far from a shoe that his leg
// would be too short for it: his other knee bends.
const STRAIGHT = 2.03 // from the hip to the ankle, in thighs
function overStride(legs, shift) {
  return Math.max(0, ...legs.filter((leg) => leg.print).map(({ hip, ankle, print, length }) => {
    const moved = hip.clone().add(shift).sub(print)
    const most = Math.max(STRAIGHT * length, hip.distanceTo(ankle))
    return moved.z - Math.sqrt(Math.max(0, most ** 2 - moved.x ** 2 - moved.y ** 2))
  }))
}

export function offTheWall(pose, actor, t, park, events, play, contact) {
  if (!park || !actor.fielding) return pose
  const plan = play ? wallPlan(play, actor, park, events, contact) : null
  meetTheWall(pose, actor, t, park, plan)
  const sides = near(park, poseAt(actor.track, t).position)
  if (!sides.length) return pose
  // He loads for a throw by leaning back over his rear leg. Here he has to
  // stay up over his feet, so bring the whole trunk forward. His hands come
  // with it, except where the ball is recorded as it meets or leaves them.
  const own = events?.filter((e) => e.actor === actor) ?? []
  const apart = Math.min(1, ...own.flatMap((e) => [e.at, e.throwAt]).filter(Number.isFinite).map((at) => Math.abs(t - at)))
  // From when he is through with the ball and the wall.
  const through = Math.max(...[...own.flatMap((e) => [e.at, e.throwAt]), ...(plan?.bumps ?? []).map(({ at }) => at + 1), ...(plan?.feels ?? []).map(({ to }) => to)].filter(Number.isFinite))
  const room = TRUNK_M + ARM_ROOM_M * ease(t - through, 0.4, 1)
  const shift = new Vector3()
  const trunk = [pose.neck, pose.pelvis, ...pose.arms.map((a) => a.shoulder), ...pose.legs.map((l) => l.hip)]
  for (let i = 0; i < 2; i++)
    for (const joint of trunk) {
      const at = joint.clone().add(shift)
      const start = at.clone()
      clear(at, sides, room)
      shift.add(at.sub(start))
    }
  const stepped = pose.legs.map((leg) => Boolean(leg.print) && clearShoe(leg, sides))
  if (shift.lengthSq() || stepped.some(Boolean)) shift.z -= overStride(pose.legs, shift)
  const meets = 1 - ease(apart, 0.03, 0.25)
  const thrown = own.find((e) => e.throwAt != null && e.target && Math.abs(t - e.throwAt) < 0.5)
  const lengths = pose.arms.map((a) => (a.shoulder.distanceTo(a.elbow) + a.elbow.distanceTo(a.hand)) / 2)
  if (shift.lengthSq()) {
    pose.neck.add(shift)
    pose.pelvis.add(shift)
    for (const leg of pose.legs) leg.hip.add(shift)
    for (const arm of pose.arms) {
      arm.shoulder.add(shift)
      arm.elbow.add(shift)
      arm.hand.addScaledVector(shift, 1 - meets)
    }
  }
  for (const [i, arm] of pose.arms.entries()) {
    const { shoulder, elbow, hand } = arm
    const length = lengths[i]
    const bend = elbow.clone().sub(shoulder.clone().lerp(hand, 0.5))
    // With the wall behind him he throws with a short arm: the ball by his ear
    // and the elbow low, out to that side.
    const near = thrown && i === 1 - pose.gloveArm ? sides[0] : null
    if (near) {
      const release = t - thrown.throwAt
      const out = new Vector3(-near.nx, -near.ny, 0)
      const aside = across(angle(thrown.target)).multiplyScalar(i ? 1 : -1)
      aside.addScaledVector(out, 0.35 - aside.dot(out)).normalize()
      const past = (shoulder.x - near.from[0]) * near.nx + (shoulder.y - near.from[1]) * near.ny
      const share = ease(past, -0.75, -0.4) * ease(release, -0.42, -0.2) * (1 - ease(release, 0.02, 0.2))
      const ear = shoulder.clone().addScaledVector(aside, 0.4 * length).addScaledVector(out, 0.15 * length)
      ear.z += 0.5 * length
      // Beside his head, not against it.
      const beside = ear.clone().sub(pose.neck).setZ(0)
      const gap = beside.length()
      const clearOf = 0.86 * length - gap
      ear.addScaledVector(beside, (0.5 * (clearOf + Math.hypot(clearOf, 0.04))) / Math.max(gap, 0.05))
      hand.lerp(ear, share * (1 - ease(release, -0.13, -0.01)))
      bend.lerp(aside.setZ(-1 + ease(release, -0.13, -0.01)).normalize().multiplyScalar(bend.length()), share)
    }
    const moved = clear(hand, sides, HAND_M, i === pose.gloveArm ? meets : 0)
    // Only as the ball meets or leaves it may the hand stay out of the trunk's reach.
    const span = hand.clone().sub(shoulder)
    const over = span.length() - 1.98 * length
    if (over > 0) hand.addScaledVector(span.normalize(), -over * ease(apart, 0.01, 0.07))
    if (moved || near || shift.lengthSq()) elbow.copy(joint(shoulder, hand, bend, length))
    fold(shoulder, elbow, hand, sides)
  }
  for (const [i, leg] of pose.legs.entries()) {
    if (!leg.print) continue
    if (shift.lengthSq() || stepped[i]) solveLeg(leg)
    openKnee(leg, sides, i ? 1 : -1)
    fold(leg.hip, leg.knee, leg.ankle, sides)
  }
  handToTheWall(pose, actor, t, park, plan, {
    clear: (at, room) => clear(at, sides, room),
    swing: (arm, share) => swing(arm, sides, share),
  })
  return pose
}
