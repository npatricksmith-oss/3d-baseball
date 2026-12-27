import { Matrix4, Vector3 as V } from 'three'
import { across, angle, clamp, ease, forward, lerp, turn } from './axes.js'
import { playerPose } from './defense.js'
import { nearest, walls } from './ease-down.js'
import { solveLeg } from './legs.js'
import { joint } from './motion.js'
import { profile } from './profiles.js'
import { ballAt, poseAt } from './tracks.js'
import { wristFor } from './wrist.js'

// What a fielder does when he comes to a wall (#253). The recording has him slow
// down for it, stops him 0.3 m in front of it, and gives the height of a catch he
// has to jump for. The viewer adds what his body does:
// - He leans back as he pulls up.
// - Under a ball in the air he puts his free hand out and feels for the wall.
// - One who still gets there at a run puts his hands out, goes into the padding
//   and comes back off it.
// Where he is, and when, stays as recorded. Sources in MOTION-REFERENCES.md.
// Metres and seconds, estimated by eye.
const TOUCH_M = 0.42 // his body is at the wall
const FEEL_M = 1.45 // he starts to feel for the wall from here
const FEEL_LEAST_S = 0.45 // not worth it for less
const HAND_OUT_S = 0.34
const HAND_IN_S = 0.26
const BUMP_MPS = [1, 4.2] // no bump at all, and the hardest one
const CHEST_M = 0.3 // from his neck to the wall as his chest or shoulder meets it
const BUMP_S = 0.07 // from the first touch to the deepest point
const BRACE_S = 0.4 // his hands stay on the wall this long after a bump
const LEAN_MPS2 = [1, 7] // braking for the wall
const LEAN_M = 0.17
const LEAN_FROM_M = 5
const PALM_M = 0.035 // the palm on the padding
const GLOVE_M = 0.12 // the hand in the glove from the padding
const ARM = 0.67 // share of his stature
const DT = 1 / 30

const sidesOf = new WeakMap()
const sidesIn = (park) => {
  if (!sidesOf.has(park)) sidesOf.set(park, walls(park).filter((w) => w.height > 0.6))
  return sidesOf.get(park)
}

// The nearest wall to a spot: how far, and which way.
function wallBy(park, { x, y }) {
  let best = null
  for (const w of sidesIn(park)) {
    const gap = nearest(w.from, w.to, x, y)
    if (!best || gap < best.gap) best = { gap, w }
  }
  if (!best) return null
  const { from, to, height } = best.w
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]]
  const u = clamp(((x - from[0]) * dx + (y - from[1]) * dy) / (dx * dx + dy * dy || 1), 0, 1)
  const way = new V(from[0] + u * dx - x, from[1] + u * dy - y, 0)
  return { gap: best.gap, height, way: way.lengthSq() > 1e-6 ? way.normalize() : null }
}

// When nobody can catch the ball any more: it is down, taken, or over a wall.
function ballDone(play, events, contact) {
  let end = events.find((e) => e.at > contact)?.at ?? Infinity
  for (const [t, [, , z]] of play.ball) {
    if (t <= contact + 0.2 || z > 0.12) continue
    end = Math.min(end, t)
    break
  }
  return Math.min(end, play.ball.at(-1)[0])
}

// Each time he comes to a wall, from his route.
const plans = new WeakMap()
export function wallPlan(play, actor, park, events, contact) {
  if (!park || !actor.fielding || !Array.isArray(events)) return null
  const known = plans.get(actor.track)
  if (known?.events === events && known.park === park) return known.plan
  const plan = findPlan(play, actor, park, events, contact)
  plans.set(actor.track, { events, park, plan })
  return plan
}

function findPlan(play, actor, park, events, contact) {
  const { track } = actor
  const own = events.filter((e) => e.actor === actor && !e.reachOnly)
  const caught = own.find((e) => e.caughtInAir)
  const until = caught ? caught.at : ballDone(play, events, contact)
  // His route can end as he stops there, with the ball still in the air.
  const end = Math.max(track.at(-1)[0], until)
  const gaps = []
  for (let t = Math.max(track[0][0], contact); t <= end + DT;) {
    const { gap } = wallBy(park, poseAt(track, t).position) ?? { gap: Infinity }
    gaps.push([t, gap])
    // Far away he needs this long to get there.
    t += Math.max(DT, Math.min(1, (gap - LEAN_FROM_M) / 11))
  }
  if (!gaps.some(([, gap]) => gap < FEEL_M)) return null
  const feels = []
  const bumps = []
  let near = null
  let at = gaps[0][1] < TOUCH_M
  for (const [i, [t, gap]] of gaps.entries()) {
    if (gap < FEEL_M) near ??= t
    if (near != null && (gap >= FEEL_M || i === gaps.length - 1)) {
      // He stays at the wall after his route ends there.
      const to = Math.min(gap < FEEL_M ? Infinity : t, until - 0.12)
      if (to - near > FEEL_LEAST_S) feels.push({ from: near, to })
      near = null
    }
    if (!at && gap < TOUCH_M) {
      const before = wallBy(park, poseAt(track, t - 0.12).position).gap
      const speed = (before - gap) / 0.12
      if (speed > BUMP_MPS[0]) bumps.push(bump(park, track, t, speed))
      at = true
    } else if (gap > TOUCH_M + 0.3) at = false
  }
  return { feels, bumps, own, reaches: reachable(play, actor, park, events, contact) }
}

function bump(park, track, t, speed) {
  const at = stopsAt(park, track, t)
  const spot = poseAt(track, at).position
  const { way, gap, height } = wallBy(park, spot)
  return { at, speed, hard: ease(speed, ...BUMP_MPS), way: way ?? new V(), height, plane: way ? spot.dot(way) + gap : 0 }
}

// When the wall stops him, just after he comes within reach of it.
function stopsAt(park, track, from) {
  const gap = (t) => wallBy(park, poseAt(track, t).position).gap
  const step = 1 / 240
  for (let t = from - 0.04; t < from + 0.25; t += step)
    if (gap(t) < TOUCH_M && gap(t) - gap(t + step) < 0.3 * step) return t
  return from
}

// An arm does not go far across his chest: 0 with the wall on the other side of
// him, 1 when he can reach it with that hand. He turns in a few frames, so take
// the mean over a short time, and the arm starts to come away before that.
const ACROSS = [0.5, 1]
const BACK = [2.4, 2.9]
const GLOVE_BACK = [1.6, 2.1] // nor does the glove go far behind him
const TURNS_S = 0.24
const TURN_HZ = 20
function reachable(play, actor, park, events, contact) {
  const known = new Map()
  // Where the wall is from his chest: 0 in front of him, positive on his bare side.
  const at = (k) => {
    if (!known.has(k)) {
      const t = k / TURN_HZ
      const { chest, gloveArm } = playerPose(play, actor, t, contact, events, park.base)
      const way = wallBy(park, poseAt(actor.track, t).position)?.way
      known.set(k, way ? turn(0, angle(way) - chest, 1) * (gloveArm ? -1 : 1) : 0)
    }
    return known.get(k)
  }
  return (t, glove = false) => {
    let [sum, all] = [0, 0]
    for (let k = Math.ceil((t - TURNS_S) * TURN_HZ); k <= (t + TURNS_S) * TURN_HZ; k++) {
      const share = 1 - ease(Math.abs(t - k / TURN_HZ), 0, TURNS_S)
      const off = glove ? at(k) : -at(k)
      const across = ease(off, ...ACROSS)
      sum += share * (1 - (glove ? Math.max(across, ease(-off, ...GLOVE_BACK)) : across * (1 - ease(off, ...BACK))))
      all += share
    }
    return sum / all
  }
}

// His hands are needed for a ball: 0 then, 1 when they are free.
function freeHand(own, t) {
  let free = 1
  for (const e of own) {
    // With one hand on the wall he can still jump and catch with the other.
    const oneHand = e.caughtInAir && !e.diving && e.height > 1.5 && e.form?.kind !== 'two'
    // From the ground both hands come up first.
    const up = 0.2 * (1 - ease(e.height, 0.5, 1.2))
    if (!oneHand) free *= 1 - ease(t, e.at - 0.45, e.at - 0.18) * (1 - ease(t, e.at + 0.04 + up, e.at + 0.3 + up))
    if (e.diving || e.riseAt) free *= 1 - ease(t, e.at - 0.6, e.at - 0.4) * (1 - ease(t, e.riseAt ?? e.at, (e.riseAt ?? e.at) + 0.4))
    if (e.throwAt != null) free *= 1 - ease(t, e.throwAt - 1.15, e.throwAt - 0.85) * (1 - ease(t, e.throwAt + 0.4, e.throwAt + 0.7))
    for (const { at } of [...e.tags ?? [], ...e.touches ?? []]) free *= 1 - ease(t, at - 0.6, at - 0.35) * (1 - ease(t, at + 0.2, at + 0.5))
  }
  return free
}

const braceEnd = ({ at, hard }) => at + BRACE_S * (0.5 + 0.5 * hard) + HAND_IN_S
const bracing = (bump, t) =>
  ease(t, bump.at - HAND_OUT_S, bump.at - 0.03) * (1 - ease(t, braceEnd(bump) - HAND_IN_S, braceEnd(bump)))

function handWeight(plan, t) {
  let away = 1
  for (const { from, to } of plan.feels) away *= 1 - ease(t, from, from + HAND_OUT_S) * (1 - ease(t, to - HAND_IN_S, to))
  for (const bump of plan.bumps) away *= 1 - bracing(bump, t)
  return (1 - away) * freeHand(plan.own, t)
}

// The glove is for the ball: it goes to the wall only long before he catches one,
// and not with the ball in it.
function freeGlove(own, t) {
  let free = 1
  for (const e of own) free *= 1 - ease(t, e.at - 1.25, e.at - 0.95) * (1 - ease(t, (e.throwAt ?? Infinity) + 0.4, (e.throwAt ?? Infinity) + 0.7))
  return free
}

// He keeps the ball in his glove until his free hand is off the wall.
export function keepsInGlove(plan, event) {
  if (!plan || event.throwAt == null) return event
  const last = plan.bumps.filter((b) => b.at > event.at - HAND_OUT_S && b.at < event.throwAt - 1).at(-1)
  return last ? { ...event, at: Math.max(event.at, Math.min(braceEnd(last) - 0.1, event.throwAt - 0.85)) } : event
}

// How he slows down, from his route: which way, and how hard.
function braking(track, t) {
  const at = (s) => poseAt(track, s).position.setZ(0)
  const h = 0.16
  // The mean of a few moments: the recording can change his speed at once.
  const mean = new V()
  for (const s of [-0.09, -0.045, 0, 0.045, 0.09]) {
    const [a, b, c] = [at(t + s - h), at(t + s), at(t + s + h)]
    const pull = a.clone().add(c).addScaledVector(b, -2).divideScalar(h ** 2)
    const pace = c.sub(a).divideScalar(2 * h)
    const speed = pace.length()
    if (speed < 0.3) continue
    const slows = Math.max(0, -pull.dot(pace) / speed)
    mean.addScaledVector(pace, -slows / speed * ease(speed, 0.3, 1.5) / 5)
  }
  return mean
}

// Move the trunk, his arms with it, over feet that stay where they are.
function shiftTrunk(pose, hips, neck) {
  const back = pose.neck.distanceTo(pose.pelvis)
  // His hips go along for what his back would have to stretch.
  const spine = pose.neck.clone().add(neck).sub(pose.pelvis).sub(hips)
  const over = spine.length() - back
  if (over > 0) hips = hips.clone().add(spine.setLength(over))
  pose.pelvis.add(hips)
  pose.neck.add(neck)
  for (const arm of pose.arms) for (const key of ['shoulder', 'elbow', 'hand']) arm[key].add(neck)
  for (const leg of pose.legs) {
    leg.hip.add(hips)
    if (leg.print) solveLeg(leg)
  }
}

// His trunk as he pulls up for the wall and goes into it. Not while his glove
// or his throwing hand has to be at the recorded place of the ball.
export function meetTheWall(pose, actor, t, park, plan) {
  if (!plan || pose.prone === 1) return
  const wall = wallBy(park, poseAt(actor.track, t).position)
  if (!wall || wall.gap > LEAN_FROM_M) return
  let free = 1 - (pose.prone ?? 0)
  for (const e of plan.own)
    for (const at of [e.at, e.throwAt]) if (at != null) free *= ease(Math.abs(t - at), 0.12, 0.45)
  if (!free) return
  const back = braking(actor.track, t)
  // The wall, and not his legs, takes the last of his speed.
  const legs = plan.bumps.reduce((left, { at }) => left * (1 - ease(t, at - 0.16, at - 0.02) * (1 - ease(t, at, at + 1))), 1)
  const lean = legs * LEAN_M * ease(back.length(), ...LEAN_MPS2) * (1 - ease(wall.gap, 0.6 * LEAN_FROM_M, LEAN_FROM_M))
  const hips = back.setLength(0.35 * lean).setZ(-0.3 * lean)
  const neck = hips.clone().setZ(0).divideScalar(0.35).setZ(-0.3 * lean)
  for (const { at, hard, speed, way, plane } of plan.bumps) {
    // A hard one takes him all the way in, off his heels or up from a ball he holds.
    const meets = ease(t, at - 0.28, at + 0.04) * (1 - ease(t, at + 0.1, at + 0.4))
    const short = clamp(plane - pose.neck.dot(way) - CHEST_M, 0, 0.45) * hard * meets
    hips.addScaledVector(way, 0.6 * short)
    neck.addScaledVector(way, short)
    // His chest goes on at the speed he had, and the padding takes it.
    const since = Math.max(0, t - at)
    const into = Math.min(speed, BUMP_MPS[1]) * since * Math.exp(-since / BUMP_S)
    const off = 0.15 * hard * ease(t, at + 0.14, at + 0.36) * (1 - ease(t, at + 0.5, at + 0.95))
    const down = 0.08 * hard * ease(t, at, at + 0.16) * (1 - ease(t, at + 0.25, at + 0.7))
    hips.addScaledVector(way, 0.35 * into - 0.3 * off).z -= down
    neck.addScaledVector(way, into - off).z -= down
  }
  if (neck.lengthSq() < 1e-8) return
  shiftTrunk(pose, hips.multiplyScalar(free), neck.multiplyScalar(free))
}

// The open palm on the padding. With the wall on the side of his glove he uses
// the glove, if he does not need it.
export function handToTheWall(pose, actor, t, park, plan, keep) {
  const weight = plan ? handWeight(plan, t) * (1 - (pose.prone ?? 0)) : 0
  if (!weight) return
  const spot = poseAt(actor.track, t).position
  let wall = wallBy(park, spot)
  if (!wall?.way) return
  // In a corner his hand stays on the wall he ran into.
  const met = plan.bumps.find((b) => bracing(b, t) && b.way.dot(wall.way) < 0.9)
  if (met) wall = { ...met, gap: met.plane - spot.dot(met.way) }
  const { stature } = profile(actor)
  const glove = pose.gloveArm ?? 0
  const bare = weight * plan.reaches(t)
  if (bare) putHand(pose, 1 - glove, bare, spot, wall, stature, keep)
  const other = (weight - bare) * plan.reaches(t, true) * freeGlove(plan.own, t)
  if (other) putHand(pose, glove, other, spot, wall, stature, keep)
}

function putHand(pose, i, w, spot, wall, stature, keep) {
  const side = i ? 1 : -1
  const arm = pose.arms[i]
  const { way } = wall
  const mitt = i === pose.gloveArm
  const room = mitt ? GLOVE_M : PALM_M
  const out = across(pose.chest).multiplyScalar(side)
  // Where the wall is, seen from his chest: 0 in front of him, positive on the
  // side of this arm.
  const round = turn(0, angle(way) - pose.chest, 1) * side
  const behind = ease(Math.abs(round), 1.5, 2.6)
  // His hand goes out in front of its shoulder, or ahead of him on a wall beside him.
  const aside = out.clone().addScaledVector(forward(pose.chest), 0.9)
  aside.addScaledVector(way, -aside.dot(way))
  // To his side, but not into the wall.
  const wide = out.clone().addScaledVector(way, -Math.max(0, out.dot(way)))
  const target = spot.clone().addScaledVector(way, wall.gap - room).addScaledVector(aside, 0.3 * stature)
  target.z = Math.min(lerp(1.22, 0.95, behind) * stature, wall.height - 0.07)
  // Clear of the other hand, which can have the ball in front of his chest.
  const off = target.clone().sub(pose.arms[1 - i].hand)
  const between = 0.24 - off.length()
  off.addScaledVector(aside, 0.1)
  off.addScaledVector(way, -off.dot(way)).normalize()
  target.addScaledVector(off, 0.5 * (between + Math.hypot(between, 0.05)))
  // On his way in he reaches it first straight across from his shoulder, and a little higher.
  const most = ARM * stature
  const straight = arm.shoulder.clone().addScaledVector(way, target.clone().sub(arm.shoulder).dot(way))
  straight.z = clamp(arm.shoulder.z - 0.2, target.z, Math.max(target.z, wall.height - 0.07))
  if (target.distanceTo(arm.shoulder) > most) {
    let [far, near] = [0, 1]
    for (let k = 0; k < 10; k++) {
      const u = (far + near) / 2
      if (target.clone().lerp(straight, u).distanceTo(arm.shoulder) > most) far = u
      else near = u
    }
    target.lerp(straight, near)
  }
  keep.clear(target, room)
  // Out toward it for as long as it is out of reach.
  const span = target.clone().sub(arm.shoulder)
  if (span.length() > most) target.copy(arm.shoulder).add(span.setLength(most))
  const guide = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  arm.hand.lerp(target, w)
  const swing = Math.sin(Math.PI * w)
  arm.hand.addScaledVector(wide, 0.1 * stature * swing)
  keep.clear(arm.hand, room)
  // The elbow hangs under his arm, or is out to the side with the wall behind him.
  // On the way there and back it goes round the side away from the wall.
  const beside = Math.max(0, out.dot(way)) ** 2
  const pole = out.clone().multiplyScalar(lerp(0.6, 1, behind) * (1 - beside)).addScaledVector(forward(pose.chest), lerp(-0.5, -0.15, behind)).setZ(lerp(-0.5, -0.3, behind)).normalize()
  guide.lerp(pole, w).addScaledVector(way.clone().setZ(3), -0.35 * swing * (1 - ease(wall.gap, 0.4, 1.2)))
  arm.elbow = joint(arm.shoulder, arm.hand, guide, 0.343 * stature)
  keep.swing(arm, ease(w, 0, 0.4))
  delete arm.guide
  if (!mitt) arm.open = lerp(arm.open ?? 0.35, 1, w)
  if (arm.ballGrip) arm.ballGrip *= 1 - w
  // The fingers go on along the line of the forearm, or up if it points at the wall.
  const fingers = arm.hand.clone().sub(arm.elbow).normalize().setZ(0.35 + (arm.hand.z - arm.elbow.z) / (0.27 * stature))
  fingers.addScaledVector(way, -fingers.dot(way)).normalize()
  const back = way.clone().negate()
  const frame = new Matrix4().makeBasis(back, fingers.clone().cross(back), fingers)
  const from = mitt ? pose.glove : arm
  const swung = mitt ? (from.turn ?? 0) * (1 - w) : 0
  const wrist = { roll: from.roll ?? 0, hinge: from.hinge ?? 0, deviation: from.deviation ?? 0 }
  const flat = inReach(wristFor(pose, arm, side, stature, frame, wrist, swung))
  for (const key of ['roll', 'hinge', 'deviation']) from[key] = lerp(wrist[key], flat[key], w)
  if (mitt) from.turn = swung
}

// The nearest a wrist goes to these angles (MOTION-REFERENCES.md, "Arms and trunk").
function inReach({ roll, hinge, deviation }) {
  // The same hold, with the hand not bent back to front.
  if (Math.abs(deviation) > Math.PI / 2) {
    roll -= Math.sign(roll) * Math.PI
    hinge = (hinge < 0 ? -1 : 1) * Math.PI - hinge
    deviation -= Math.sign(deviation) * Math.PI
  }
  return { roll: clamp(roll, -1.5, 1.6), hinge: clamp(hinge, -1.15, 1.2), deviation: clamp(deviation, -0.6, 0.6) }
}
