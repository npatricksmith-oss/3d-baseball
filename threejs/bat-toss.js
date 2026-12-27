import { Matrix4, Quaternion, Vector3 as V } from 'three'
import { shoulderCap } from './arms.js'
import { across, clamp, ease, forward, lerp } from './axes.js'
import { gripChain } from './bat-arm.js'
import { CHECK, CHECK_S, leaves } from './bat-drop.js'
import { bend, STANCE, strain } from './bat-hold.js'
import { BOTTOM_GRIP, batDepth, batReach, batSlant } from './grips.js'
import { joint, path } from './motion.js'
import { profile } from './profiles.js'

// A hitter who is given first base does not drop his bat at the plate. He brings it
// down in front of him with both hands and lets go with the top one. The bat swings
// down at the end of his front arm, and he tosses it underhand toward his own
// dugout, where the bat boy picks it up. Times and
// shapes are from MLB clips: MOTION-REFERENCES.md, "The bat after a walk".
// Everything here is in the hitter's mirrored space (swing.js), in metres,
// seconds and radians.

// The bat starts down this long before he goes, and at least this long after it
// stops moving. The top hand opens when it is just below his chest.
const LOWERS = 0.4
const STILL = 0.03
const BOTH_S = 0.22
// Where it is then, as a share of the way up from his side to his stance.
const BELOW_CHEST = 0.42
// From there to the end of his arm's swing it takes at least this long.
const SHORTEST = 0.76
// When the bat leaves his hand, after he goes. His first steps to first base
// turn his front arm to the first-base dugout, so he takes them first. With the
// third-base dugout behind him he tosses the bat before he turns away.
const LEAVES = { first: 0.75, third: 0.3 }
// The arm swings back until this long before the release, and up after it.
const BACK = 0.25
const UP_S = 0.24
const DONE = 0.3
// Then the fingers are this far open (retarget.js).
export const OPEN = 0.55
// How long the arm takes from there down to his side as he jogs.
export const ARM_DOWN_S = 0.62

// How far to each side of his chest he can toss: across himself and out to the
// side of his front arm. He turns his chest until the dugout is between them, but no
// more than the last of these.
const ACROSS = 0.6
const OUTWARD = 0.5
const MOST = 1.25
const TURN_IN = 0.5
const TURN_OUT = 0.75

const UP = new V(0, 0, 1)
const DOWN = new V(0, 0, -1)
// Where the hand is from the shoulder (shares of his height) and which way the
// barrel points: out to the side of the front arm, ahead and up from his chest. The
// barrel comes over in front of him on its way down and then hangs ahead of his leg.
// The arm swings back a little before it goes up.
export const SHAPE = {
  round: { hand: [0.05, 0.45, -0.25], barrel: [-0.8, 0.5, -0.2] },
  over: { hand: [0.12, 0.33, -0.32], barrel: [0.2, 0.76, 0.03] },
  hangs: { hand: [0.1, 0.17, -0.47], barrel: [0.32, 0.38, -0.9] },
  back: { hand: [0.2, 0.04, -0.5], barrel: [0.41, 0.71, -0.71] },
}
// As it leaves the hand and where the hand stops the arm is in the line of the toss.
// One hitter's hand stops low and another's floats up beside his face. How long the
// arm is, its angle from straight down, the angle of the barrel, and how far the
// hand is ahead of his chest, square to that line.
export const LINE = {
  leaves: { reach: 0.62, arm: 0.72, barrel: 1.15, ahead: -0.06 },
  low: { reach: 0.45, arm: 1.05, barrel: 1.9, ahead: 0.1 },
  high: { reach: 0.4, arm: 2, barrel: 2.9, ahead: 0.12 },
}
const ROOM = 0.3
const BEHIND = -0.5
const BARREL_M = 0.8636
// The end of the barrel stays this far off the dirt.
const CLEAR = 0.09
const COM = 0.56 - BOTTOM_GRIP
// He throws the bat this fast toward the dugout and up, and it turns this fast.
// The first number of each pair is for one hitter and the second for another.
const AWAY = [3.8, 4.8]
const RISE = [0.7, 1]
const TURNS_AT = [2, 3.6]

const NOT_GIVEN = ['Foul', 'CalledStrike', 'SwingingStrike']
// Slower than this the bat falls against his back leg as he runs past it.
const LETS_FALL = 0.6

const STEP = 1 / 60
const TURNS = 60

// Which way his own dugout is: 1 is the first-base side, for the home team.
function dugoutSide(play, actor) {
  const top = play.pitch?.before?.top
  return top == null ? Math.sign(actor.track[0][1][0]) || 1 : top ? -1 : 1
}

const tosses = new WeakMap()
// When he tosses the bat and where to. Null for a hitter who swung or who stays.
export function batToss(play, actor, timing) {
  if (!timing || !(timing.take || timing.checked)) return null
  const known = tosses.get(timing)
  if (known?.actor === actor) return known.toss
  const went = leaves(actor.track)
  const toss = went == null ? null : planTimes(play, actor, timing, went)
  tosses.set(timing, { actor, toss })
  return toss
}

function planTimes(play, actor, timing, went) {
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const side = dugoutSide(play, actor)
  // One who held up his swing lets the bat down from where it stopped, out in front
  // of him, with one hand at once.
  // If there is time to step back into his stance first, he does.
  const { finish } = timing
  const again = went - LOWERS >= finish + CHECK_S
  const oneHand = timing.checked && !again
  const from = oneHand ? finish + CHECK.hold : Math.max(finish + STILL, went - LOWERS)
  const at = Math.max(from + SHORTEST, went + (side > 0 ? LEAVES.first : LEAVES.third))
  const { far, spin, floats } = profile(actor).stance
  const turns = lerp(...TURNS_AT, spin)
  const away = new V(side * mirror, -0.04, 0).normalize()
  // The faster it turns, the faster his hand comes up, and the bat with it.
  const speed = away.clone().multiplyScalar(lerp(...AWAY, far)).setZ(lerp(...RISE, (far + spin) % 1) + turns * COM)
  // One who runs on a foul or a third strike only lets it fall to that side.
  if (NOT_GIVEN.includes(play.pitch?.call)) speed.multiplyScalar(LETS_FALL)
  return { from, opens: oneHand ? from : from + BOTH_S, at, until: at + DONE, away, speed, turns, floats, mirror, plan: null }
}

// Which way his chest would face the toss, counted from the plate round past the
// pitcher, as his chest is.
const aimOf = (away) => (away.x > 0 ? Math.PI - Math.atan2(away.y, away.x) : Math.atan2(away.y, -away.x))

// His chest at time `t`, turned as far as the toss needs from where it would be.
export function tossChest({ at, away }, chest, t) {
  const wide = aimOf(away) - chest
  const short = clamp(wide - clamp(wide, -ACROSS, OUTWARD), -MOST, MOST)
  return chest + short * ease(t, at - TURN_IN, at - 0.06) * (1 - ease(t, at + 0.08, at + TURN_OUT))
}

const inPlane = (away, angle) => DOWN.clone().multiplyScalar(Math.cos(angle)).addScaledVector(away, Math.sin(angle))
const sideways = (chest, [out, ahead, up]) =>
  across(chest).multiplyScalar(out).addScaledVector(forward(chest), ahead).addScaledVector(UP, up)

// The shoulder of the arm with the bat: it goes from where the swing pulled it
// to its own place.
function capOf(plan, body, t) {
  const { last, start, from } = plan
  const held = start.cap.clone().sub(last.neck).applyAxisAngle(UP, last.chest - body.chest).add(body.neck)
  return held.lerp(shoulderCap(body, { shoulder: body.shoulder }), ease(t, from, from + 0.3))
}

// Where the hand and the barrel are at time `t`.
function handAndBarrel(plan, cap, t) {
  const barrel = path(t, plan.barrel).normalize()
  const hand = path(t, plan.hand).add(cap)
  const short = CLEAR - (hand.z + (BARREL_M - BOTTOM_GRIP) * barrel.z)
  hand.z += (short + Math.hypot(short, 0.03)) / 2 * (1 - ease(t, plan.at - 0.12, plan.at))
  return { hand, barrel }
}

function elbowPole(plan, body, t) {
  const pole = sideways(body.chest, [0.55, -0.5, -0.65])
  return plan.pole.clone().applyAxisAngle(UP, plan.last.chest - body.chest).lerp(pole, ease(t, plan.from, plan.from + 0.35))
}

const slideAt = (plan, t) => lerp(plan.slide, 1, ease(t, plan.from, plan.from + 0.35))
const slant = (slide) => new Quaternion().setFromAxisAngle(UP, lerp(...batSlant, slide))
const palmFrom = (plan, handle, t) => handle.clone().multiply(slant(slideAt(plan, t)))
const wristFrom = (hand, palm, slide) =>
  hand.clone().sub(new V(lerp(...batReach, slide), 0, -batDepth).applyQuaternion(palm))

function bones(plan, t) {
  const { start, stature, from } = plan
  const u = ease(t, from, from + 0.3)
  return [
    lerp(start.elbow.distanceTo(start.cap), 0.315 * stature, u),
    lerp(start.wrist.distanceTo(start.elbow), 0.272 * stature, u),
  ]
}

// The bat comes down in both hands, faster and faster (bat-hold.js).
export const heldAt = ({ from, opens }, t) => lerp(STANCE, BELOW_CHEST, clamp((t - from) / (opens - from), 0, 1) ** 1.3)

// He looks where he tosses it, as far round as his neck turns with ease.
const EASY_NECK = 1
export const tossHead = ({ at, away }, head, chest, t) =>
  lerp(head, chest + clamp(aimOf(away) - chest, -EASY_NECK, EASY_NECK), ease(t, at - 0.45, at - 0.05) * (1 - ease(t, at + 0.3, at + 0.8)))

// The hand that let go first stays folded in front of his belt until the bat is on
// its way. How far it is still there, 0 to 1, and where: from his neck, out to
// that side, ahead and up (share of his height).
const foldedAt = ({ at }, t) => 1 - ease(t, at + 0.05, at + 0.6)
// It swings a little with the toss: ahead and down as the bat goes.
const FOLDED = [-0.03, 0.245, -0.28]
const SWINGS = [-0.05, 0.05, -0.06]
export function foldArm(arm, neck, chest, stature, { at }, t) {
  const share = foldedAt({ at }, t)
  const swing = ease(t, at - 0.3, at + 0.05) * (1 - ease(t, at + 0.05, at + 0.5))
  const hand = sideways(chest, FOLDED.map((x, i) => x + SWINGS[i] * swing)).multiplyScalar(stature).add(neck)
  arm.hand.lerp(hand, share)
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
    .lerp(sideways(chest, [-0.75, -0.35, -0.6]), share)
  arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, 0.34 * stature))
}

// Work the arm out once. `last` is his pose as the top hand opens, `earlier` is the
// arm a moment before it if the bat was on its way down by then, and `body(t)` is the rest of him after it: chest, neck, pelvis and
// the shoulder of the arm.
export function planToss(toss, last, earlier, body, stature) {
  const { opens: from, at, until, away, floats } = toss
  const start = gripChain(last.arms[1], 1, stature)
  const plan = {
    from, at, until, last, start, stature, slide: last.arms[1].slide ?? 1,
    pole: start.elbow.clone().sub(start.cap.clone().lerp(start.wrist, 0.5)).normalize(),
  }
  const back = at - BACK
  const over = lerp(from, back, clamp((earlier ? 0.24 : 0.32) / (back - from), 0, earlier ? 0.55 : 0.65))
  // With time to walk first, the bat hangs from his hand on the way, once his front
  // leg has come past it.
  const hangs = back - from > 0.6 ? [Math.max(from + 0.42, at - 0.6), back - 0.16] : []
  const chests = (t) => body(t).chest
  const inBody = (key, t) => [
    sideways(chests(t), SHAPE[key].hand).multiplyScalar(stature), sideways(chests(t), SHAPE[key].barrel).normalize(),
  ]
  const stops = Object.fromEntries(Object.keys(LINE.low).map((key) => [key, lerp(LINE.low[key], LINE.high[key], floats)]))
  const inLine = ({ reach, arm, ahead }, t) => {
    const front = forward(chests(t))
    // Across himself he reaches out farther, past the leg that steps out.
    const inside = Math.max(0, -away.dot(across(chests(t))))
    front.addScaledVector(away, -front.dot(away)).multiplyScalar((ahead + ROOM * inside) * stature)
    return inPlane(away, arm).multiplyScalar(reach * stature).add(front)
  }
  const still = new V()
  // Both go on as fast as the two hands had them.
  const early = earlier && gripChain(earlier.pose.arms[1], 1, stature)
  const moving = (of) => !earlier ? still : of(last.arms[1], start).clone().sub(of(earlier.pose.arms[1], early)).divideScalar(earlier.s)
  const slow = (t, h = 0.01) => capOf(plan, body(t + h), t + h).sub(capOf(plan, body(t - h), t - h)).divideScalar(2 * h)
  // The hand's own speed as it opens: what the middle of the bat has, less what
  // the turn of the bat gives it.
  const turning = away.clone().multiplyScalar(Math.cos(LINE.leaves.barrel)).addScaledVector(UP, Math.sin(LINE.leaves.barrel))
    .multiplyScalar(toss.turns)
  const leaving = toss.speed.clone().addScaledVector(turning, -COM).sub(slow(at))
  const top = at + UP_S
  const down = [[over, 'over'], ...hangs.map((t) => [t, 'hangs']), [back, 'back']].map(([t, key]) => [t, ...inBody(key, t)])
  // A bat that still points behind him comes round low in front of him, not through him.
  const points = last.arms[1].grip.clone().normalize()
  if (points.dot(down[0][2]) < BEHIND) down.unshift([lerp(from, over, 0.5), ...inBody('round', lerp(from, over, 0.5))])
  plan.hand = [
    [from, last.arms[1].hand.clone().sub(start.cap), moving((arm, chain) => arm.hand.clone().sub(chain.cap))],
    ...down.map(([t, hand]) => [t, hand]),
    [at, inLine(LINE.leaves, at), leaving],
    [top, inLine(stops, top)],
    [until, inLine(stops, until).addScaledVector(UP, 0.01), still],
  ]
  plan.barrel = [
    [from, points, moving((arm) => arm.grip)],
    ...down.map(([t, , barrel]) => [t, barrel]),
    [at, inPlane(away, LINE.leaves.barrel), turning],
    [top, inPlane(away, stops.barrel)],
    [until, inPlane(away, stops.barrel + 0.05), still],
  ]
  // Turn the hand round the handle as little as an easy wrist needs.
  const count = Math.ceil((until - from) / STEP)
  plan.step = (until - from) / count
  const rows = []
  let handle = new Quaternion().setFromRotationMatrix(start.palm).multiply(slant(plan.slide).invert())
  let before = null
  for (let n = 0; n <= count; n++) {
    const t = from + n * plan.step
    const now = body(t)
    const cap = capOf(plan, now, t)
    const { hand, barrel } = handAndBarrel(plan, cap, t)
    if (before) handle = new Quaternion().setFromUnitVectors(before, barrel).multiply(handle)
    before = barrel
    const [upper, lower] = bones(plan, t)
    const pole = elbowPole(plan, now, t)
    const row = Array.from({ length: TURNS }, (_, j) => {
      const palm = palmFrom(plan, handle.clone().premultiply(new Quaternion().setFromAxisAngle(barrel, (j / TURNS) * 2 * Math.PI)), t)
      const wrist = wristFrom(hand, palm, slideAt(plan, t))
      const reach = Math.max(0, wrist.distanceTo(cap) - 0.98 * (upper + lower))
      const cost = strain(cap, bend(cap, wrist, pole, upper, lower), wrist, palm, 1) + 400 * reach * reach
      return { cost, total: n || j ? Infinity : 0 }
    })
    const last = rows.at(-1)
    if (last) for (const [j, each] of row.entries())
      for (let d = -4; d <= 4; d++) {
        const from = (j + d + TURNS) % TURNS
        const total = last[from].total + 0.06 * d * d + each.cost
        if (total < each.total) Object.assign(each, { total, d })
      }
    rows.push(Object.assign(row, { handle }))
  }
  // Back along the easiest way, as one smooth turn round the handle.
  let j = rows.at(-1).reduce((best, each, at, all) => (each.total < all[best].total ? at : best), 0)
  const steps = []
  for (let n = count; n > 0; n--) {
    const { d } = rows[n][j]
    steps.unshift(-d)
    j = (j + d + TURNS) % TURNS
  }
  let turns = [0]
  for (const d of steps) turns.push(turns.at(-1) + (d / TURNS) * 2 * Math.PI)
  for (let pass = 0; pass < 12; pass++)
    turns = turns.map((x, i) => (i && i < count ? (turns[i - 1] + 2 * x + turns[i + 1]) / 4 : x))
  plan.handles = rows.map(({ handle }) => handle)
  plan.turns = turns
  return plan
}

// How the handle is turned at time `t`: its Y axis is the barrel.
function handleAt(plan, barrel, t) {
  const n = clamp((t - plan.from) / plan.step, 0, plan.turns.length - 1)
  const i = Math.min(plan.turns.length - 2, Math.floor(n))
  const handle = plan.handles[i].clone().slerp(plan.handles[i + 1], n - i)
  handle.premultiply(new Quaternion().setFromUnitVectors(new V(0, 1, 0).applyQuaternion(handle), barrel))
  return handle.premultiply(new Quaternion().setFromAxisAngle(barrel, lerp(plan.turns[i], plan.turns[i + 1], n - i)))
}

// His front arm at time `t` of the toss, in the same terms as carryArm (bat-carry.js).
export function tossArm(plan, body, t) {
  const { last, stature } = plan
  const first = last.arms[1]
  const u = ease(t, plan.from, plan.from + 0.3)
  const cap = capOf(plan, body, t)
  const { hand, barrel } = handAndBarrel(plan, cap, t)
  const slide = slideAt(plan, t)
  const handle = handleAt(plan, barrel, t)
  const palm = palmFrom(plan, handle, t)
  const wrist = wristFrom(hand, palm, slide)
  const [upper, lower] = bones(plan, t)
  // The shoulder gives a little before the arm is quite straight.
  const gap = wrist.clone().sub(cap)
  const over = gap.length() - 0.985 * (upper + lower)
  if (over > 0) cap.addScaledVector(gap.normalize(), over)
  const pole = elbowPole(plan, body, t)
  const elbow = bend(cap, wrist, pole, upper, lower)
  const shoulder = first.shoulder.clone().sub(last.neck).applyAxisAngle(UP, last.chest - body.chest).add(body.neck)
    .lerp(body.shoulder, u)
  return {
    shoulder, elbow: joint(shoulder, hand, pole, 0.34 * stature), hand, grip: barrel, slide,
    release: ease(t, plan.at, plan.at + 0.07), open: lerp(0.95, OPEN, ease(t, plan.at + 0.08, plan.until)),
    turned: handle.clone().multiply(plan.handles[0].clone().invert()),
    carry: {
      cap, elbow, wrist, palm: new Matrix4().makeRotationFromQuaternion(palm),
      upper: elbow.clone().sub(cap).normalize(), fore: wrist.clone().sub(elbow).normalize(),
    },
  }
}
