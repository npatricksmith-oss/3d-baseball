import { Quaternion, Vector3 as V } from 'three'
import { missedDives } from './events.js'
import { HIP_HALF, legTarget, soleHeight } from './legs.js'
import { sideOf } from './axes.js'
import { across, angle, clamp, ease, forward, joint, lerp, point, turn } from './motion.js'
import { ballAt, poseAt } from './tracks.js'

// A fielder's dive for the ball and the way back to his feet (#249). The
// recording has the moment the glove gets to the ball, where he stops and when
// he is up. The shape in between is drawn here, from the poses in `lying`,
// `kneeling` and the ordinary pose he comes from and goes back to.

// Seconds. He leaves his feet this long before the glove is at the ball.
const LEAVE_S = 0.4
// The simulator's time from the dive until he is up (live.rs, DIVE_GETUP_S).
const GET_UP_S = 1.5
// Down on his chest until this long after the ball when he has to go after it.
const LANDED_S = 0.42
// From his chest onto his hands and knees when he goes after it.
const KNEES_S = 0.36
// From the ball in his glove on hands and knees until he can stand.
const FROM_KNEES_S = 0.62
const GRAVITY = 9.8
// He is highest this long before the glove is at the ball, and comes down on it.
const TOP_S = 0.16
const UP = new V(0, 0, 1)
// The middle of the mitt is this high when it lies on the ground.
export const GLOVE_M = 0.152

// How far his body rolls toward the side the ball comes from, in radians. A
// man who dives across the path of the ball keeps his chest to it: on the glove
// side he goes down on that shoulder, on the other side the glove comes over
// the top. One who runs straight in lands flat.
const ROLL = 0.72
// How far he slides on his chest: seconds of his speed, and at most this far.
const SLIDE_S = 0.085
const SLIDE_M = 0.45

// A ball that goes by him untouched passes this far in front of the glove. When
// it was close enough to reach, the glove comes down there this much too late.
const SHORT_M = 0.24
const LATE_S = 0.13
// One that comes straight at him goes by at least this far beside the glove.
const BESIDE_M = 0.2

// Where the glove is, seen from a ball that goes by it: short of the ball, but never
// on the line it flies along (`from`, level).
function shortOf(heading, from) {
  const back = forward(heading).multiplyScalar(-SHORT_M)
  if (from.lengthSq() < 1e-6) return back
  const along = from.clone().normalize().multiplyScalar(back.dot(from) / from.length())
  const aside = back.clone().sub(along)
  if (aside.length() >= BESIDE_M) return back
  if (aside.length() < 1e-3) aside.copy(across(angle(from)))
  return along.add(aside.setLength(BESIDE_M))
}

// The ball changes its way as it gets to his glove: he knocked it down.
function knocked(ball, at) {
  const [before, after] = [-0.03, 0.01].map((s) =>
    flatten(ballAt(ball, at + s + 0.02).sub(ballAt(ball, at + s))).multiplyScalar(50))
  return after.length() < 0.6 * before.length() || before.angleTo(after) > 0.3
}

const flatten = (v) => v.clone().setZ(0)
const rootAt = (actor, t) => poseAt(actor.track, t).position

const plans = new WeakMap()
// His dives in order, each with the events his ordinary pose is drawn from
// before it and after it.
export function divesFor(play, actor, events) {
  if (!actor.fielding || !Array.isArray(events)) return []
  const kept = plans.get(actor)
  if (kept?.play === play && kept.events === events) return kept.dives
  const caught = events.filter((e) => e.actor === actor && e.diving)
  const short = missedDives(play).filter((e) => e.actor === actor)
  const dives = []
  for (const miss of short) {
    // The glove did not hold the ball. He may still get it before he is up.
    const grab = caught.find((e) => e.at > miss.at && e.at < miss.up)
    dives.push(planDive(play, actor, miss, grab))
  }
  for (const e of caught)
    if (!dives.some((d) => d.grab === e)) dives.push(planDive(play, actor, e, null))
  dives.sort((a, b) => a.at - b.at)
  const list = (n) => events.flatMap((e) => {
    const i = dives.findIndex((d) => (d.grab ?? d.event) === e)
    return i < 0 ? [e] : i < n ? [dives[i].standing] : []
  })
  dives.forEach((d, i) => Object.assign(d, { before: list(i), after: list(i + 1) }))
  plans.set(actor, { play, events, dives })
  return dives
}

function planDive(play, actor, event, grab) {
  const { at } = event
  const root = rootAt(actor, at)
  const out = event.point.clone().sub(root).setZ(0)
  const run = root.clone().sub(rootAt(actor, at - 0.2)).setZ(0).multiplyScalar(5)
  const heading = out.length() > 0.17 ? angle(out) : run.length() > 0.5 ? angle(run) : angle(event.facing ?? run)
  const hold = grab ?? (event.missed ? null : event)
  let up = hold?.riseAt ?? (event.missed ? event.up : at + GET_UP_S)
  // He got the ball at the last moment on his knees: he still has to stand.
  if (grab) up = Math.max(up, Math.min(grab.at + FROM_KNEES_S, (grab.throwAt ?? Infinity) - 0.45))
  const from = event.incoming ? flatten(event.incoming) : new V()
  const cross = from.length() > 1e-3 ? from.normalize().dot(across(heading)) : 0
  const rest = rootAt(actor, at + 0.5)
  const end = rootAt(actor, up)
  const crawl = event.missed ? flatten(end).sub(flatten(rest)) : new V()
  // On his hands and knees he turns to the loose ball.
  let onward = heading
  if (grab) {
    const to = flatten(grab.point).sub(flatten(rest))
    if (to.length() > 0.35) onward = angle(to)
  } else if (crawl.length() > 0.3) onward = angle(crawl)
  const speed = Math.max(0, run.dot(forward(heading)))
  // He goes after a loose ball as soon as he has landed.
  const chases = Boolean(grab) || crawl.length() > 0.15
  // A ball that stops right behind him has him up on his knees at once.
  const after = at + clamp(grab ? grab.at - at - KNEES_S : LANDED_S, 0.12, LANDED_S)
  return {
    actor, at, up, event, grab, hold, heading, speed, rest,
    onward: heading + clamp(turn(0, onward - heading, 1), -2.2, 2.2),
    // Chest to the ball: positive with his right side down.
    roll: -ROLL * clamp(cross, -1, 1),
    chases,
    // From his chest onto his hands and knees, from when until when.
    knees: chases ? [after, after + KNEES_S] : [Math.max(at + 0.3, up - 1.02), Math.max(at + 0.6, up - 0.6)],
    short: event.missed && !knocked(play.ball, at) ? shortOf(heading, from) : null,
    late: out.length() < 1.15,
    slide: Math.min(SLIDE_M, SLIDE_S * speed),
    standing: hold && { ...hold, standing: true, riseAt: up, holdAt: hold.riseAt },
  }
}

// The dive he is in at `t`, from his last running step until he is on his feet.
export const diveAt = (dives, t) => dives.findLast((d) => t > d.at - LEAVE_S && t < d.up + 0.12)
// What the rest of the drawing may look at then.
export const eventsAt = (dives, t, events) => (dives.findLast((d) => t >= d.at) ?? null)?.after ?? dives[0]?.before ?? events

// Laid out behind the glove, in the air and then on his chest.
function lying(dive, t, style, side) {
  const { actor, at, heading, event } = dive
  const S = style.stature
  const dt = t - at
  const glove = -side
  const front = forward(heading)
  // The glove goes with him until it is at the ball, and then slides on.
  const hand = event.point.clone()
  if (dt < 0) hand.add(flatten(rootAt(actor, t)).sub(flatten(rootAt(actor, at))))
  else if (dive.slide) hand.addScaledVector(front, dive.slide * (1 - Math.exp((-dt * dive.speed) / dive.slide)))
  if (dive.short) hand.addScaledVector(dive.short, dive.late ? 1 - ease(dt, 0, LATE_S) : 1)
  const high = Math.max(GLOVE_M, event.point.z)
  // A ball in the air is met with the whole body off the ground. Then he drops.
  // His arm goes down to a low one from a chest that is well up.
  const lift = clamp(0.6 * high + 0.24, 0.32, 0.6)
  const over = 0.5 * GRAVITY * (TOP_S ** 2 - Math.min(TOP_S, Math.abs(dt + TOP_S)) ** 2)
  const air = Math.max(0, dt < 0 ? lift + over : lift - 0.5 * GRAVITY * ((dt + TOP_S) ** 2 - TOP_S ** 2))
  const fall = Math.sqrt((2 * lift) / GRAVITY + TOP_S ** 2) - TOP_S
  const landed = ease(dt, 0, fall)
  hand.z = Math.max(GLOVE_M, dt < 0 ? high + 2 * over : high - (high - GLOVE_M - 0.013) * landed)
  // He settles from his side onto his chest as he slides.
  const roll = dive.roll * lerp(1, dive.speed > 3 ? 0.35 : 0.6, ease(dt, 0.05, 0.4))
  const neck = new V()
  neck.z = (0.325 - 0.07 * ease(dt, 0, 0.25) + 0.05 * Math.abs(Math.sin(roll))) * S + air
  const rise = hand.z - neck.z
  const out = Math.sqrt(Math.max(0.12, (0.655 * S) ** 2 - rise * rise)) - 0.045
  const spot = point(hand, heading, -glove * 0.15 * style.build * Math.cos(roll), -out, 0)
  neck.x = spot.x
  neck.y = spot.y
  const spine = new V().copy(front).multiplyScalar(0.5 * S)
  // He goes up over the ball with his chest first, and comes down level.
  spine.z = lerp(0.11, 0.2, 1 - landed) * S
  const pelvis = neck.clone().sub(spine.setLength(0.518 * S))
  // Long legs trail behind him in the air. As his chest stops on the ground they swing
  // up behind him, one higher than the other, and drop.
  const kick = ease(dt, fall - 0.09, fall + 0.17) * (1 - ease(dt, fall + 0.2, fall + 0.52)) * clamp(dive.speed / 5, 0.35, 1)
  // Some throw up one leg, some both.
  const split = 0.1 + 0.22 * ((actor.playerId ?? actor.id) % 3)
  const feet = [-1, 1].map((s) => {
    const own = s === side ? 1 : split
    const ankle = point(pelvis, heading, s * (0.12 + 0.05 * own), -(0.89 - 0.35 * kick * own) * S, 0)
    ankle.z = lerp(Math.max(0.2, pelvis.z - lerp(0.62, 0.12, own) * S), 0.2, landed) + 0.6 * kick * own
    return { ankle, heel: 1.41 + 0.35 * Math.max(kick, 1 - landed), toe: heading + s * 0.1 }
  })
  // The other hand goes out with the glove, and takes his weight as he lands.
  const bare = point(neck, heading, side * lerp(0.13, 0.33, landed), lerp(0.55, 0.42, landed) * S, 0)
  bare.z = lerp(lerp(neck.z - 0.17, hand.z, 0.5), 0.105, landed)
  return { pelvis, neck, hips: heading, chest: heading, roll, pitch: 1.2, hand, bare, feet, lead: 0.06 }
}

// Hands and knees. He crawls when the recording moves him.
function kneeling(dive, t, style, side, play) {
  const { actor, onward, heading } = dive
  const S = style.stature
  const glove = -side
  const yaw = lerp(heading, onward, ease(t, dive.knees[0] - 0.1, Math.min(dive.knees[0] + 0.5, (dive.grab?.at ?? Infinity) - 0.03)))
  const root = flatten(rootAt(actor, Math.min(t, dive.up)))
  const grab = dive.grab
  let reaching = 0
  if (grab) {
    // Near the ball he keeps back far enough to get the glove down on it.
    reaching = ease(t, grab.at - 0.3, grab.at - 0.02) * (1 - ease(t, grab.at + 0.08, grab.at + 0.35))
    const ahead = flatten(grab.point).sub(flatten(rootAt(actor, grab.at))).dot(forward(yaw))
    root.addScaledVector(forward(yaw), clamp(ahead - 0.8, -0.8, 0.25) * ease(t, grab.at - 0.5, grab.at - 0.05) *
      (1 - ease(t, grab.at + 0.1, dive.up)))
  }
  const gone = root.distanceTo(flatten(dive.rest))
  const beat = (gone / 0.52) * Math.PI
  const going = dive.chases ? ease(gone, 0.02, 0.2) * (1 - reaching) : 0
  const pelvis = point(root, yaw, 0, -0.1, 0.535 * S)
  const neck = pelvis.clone().add(point(new V(), yaw, 0, 0.5 * S, (0.14 - 0.08 * reaching) * S).setLength(0.518 * S))
  const step = (s) => s * Math.cos(beat) * going
  const raised = (s) => Math.max(0, s * Math.sin(beat)) * going
  const under = (s) => {
    const spot = point(neck, yaw, s * 0.21, 0.07 + 0.15 * step(s), 0)
    return spot.setZ(0.112 + 0.09 * raised(s))
  }
  const bare = under(side)
  const hand = under(glove)
  hand.z = Math.max(GLOVE_M, hand.z)
  const has = dive.hold && t > dive.hold.at
  // With the ball in it he keeps the glove off the ground and looks in.
  const keep = point(neck, yaw, glove * 0.12, 0.27, -0.24)
  if (has) hand.lerp(keep, grab ? ease(t, grab.at + 0.05, grab.at + 0.35) : 1)
  if (grab && reaching) {
    const spot = grab.point.clone()
    spot.z = Math.max(GLOVE_M, spot.z)
    if (t < grab.at) hand.lerp(spot, reaching)
    else hand.copy(spot).lerp(keep, ease(t, grab.at + 0.05, grab.at + 0.35))
  }
  // Each knee goes forward with the hand on the other side.
  const thigh = 0.443 * S
  const feet = [-1, 1].map((s) => {
    const knee = -0.13 * S * step(s)
    const height = pelvis.z - Math.sqrt(thigh ** 2 - knee ** 2) + 0.04 * raised(-s)
    const ankle = 0.215 + 0.04 * raised(-s)
    const back = Math.sqrt(thigh ** 2 - (ankle - height) ** 2)
    return { ankle: point(pelvis, yaw, s * 0.14, knee - back, 0).setZ(ankle), heel: 1.3, toe: yaw + s * 0.12 }
  })
  return { pelvis, neck, hips: yaw, chest: yaw, roll: 0, pitch: 1.1, hand, bare, feet, lead: 0 }
}

// How far he turns his head after the ball. One that goes by close to him, or
// right behind him, does not snap his neck round.
function eyesOn(ball, neck, chest, t) {
  let sum = 0
  for (let k = -3; k <= 3; k++) {
    const seen = ballAt(ball, t + 0.045 * k).sub(neck)
    const round = angle(seen) - chest
    sum += Math.sin(round) * (0.8 + 0.3 * Math.cos(round)) * ease(Math.hypot(seen.x, seen.y), 0.3, 1.6)
  }
  return sum / 7
}

// A bent knee that would go through the ground turns out to the side instead.
const KNEE_M = 0.09
function offTheGround(leg, right, s) {
  if (leg.knee.z >= KNEE_M) return
  const axis = leg.ankle.clone().sub(leg.hip).normalize()
  const middle = leg.hip.clone().addScaledVector(axis, leg.knee.clone().sub(leg.hip).dot(axis))
  const bent = leg.knee.clone().sub(middle)
  const aside = axis.clone().cross(bent)
  if (aside.dot(right) * s < 0) aside.negate()
  let [low, high] = [0, Math.PI / 2]
  const at = (a) => bent.clone().multiplyScalar(Math.cos(a)).addScaledVector(aside, Math.sin(a)).add(middle)
  for (let i = 0; i < 14; i++) {
    const a = (low + high) / 2
    if (at(a).z < KNEE_M) low = a
    else high = a
  }
  leg.knee.copy(at(high))
}

function mixed(a, b, u) {
  if (u <= 0) return a
  if (u >= 1) return b
  const between = (key) => a[key].clone().lerp(b[key], u)
  const pelvis = between('pelvis')
  const spine = a.neck.clone().sub(a.pelvis).lerp(b.neck.clone().sub(b.pelvis), u)
  const length = lerp(a.neck.distanceTo(a.pelvis), b.neck.distanceTo(b.pelvis), u)
  return {
    pelvis, neck: pelvis.clone().add(spine.setLength(length)),
    hips: turn(a.hips, b.hips, u), chest: turn(a.chest, b.chest, u),
    roll: lerp(a.roll, b.roll, u), pitch: lerp(a.pitch, b.pitch, u), lead: lerp(a.lead, b.lead, u),
    hand: between('hand'), bare: between('bare'),
    feet: a.feet.map((f, i) => ({
      ankle: f.ankle.clone().lerp(b.feet[i].ankle, u),
      heel: lerp(f.heel, b.feet[i].heel, u), toe: turn(f.toe, b.feet[i].toe, u),
    })),
  }
}

// When the ordinary poses at either end of the dive are read.
export const leaves = (dive) => dive.at - LEAVE_S
export const stands = (dive) => [dive.up + 0.1, dive.up]

// The way an ordinary pose faces while the dive is drawn over it: near the way
// it faces at that end of the dive, so that he turns one way and not back.
const steady = (yaw, end) => end + clamp(turn(0, yaw - end, 1), -0.5, 0.5)

// From one offset at the shoulder to another, round it and not through it.
function swung(from, to, u) {
  const length = lerp(from.length(), to.length(), u)
  const turned = new Quaternion().setFromUnitVectors(from.clone().normalize(), to.clone().normalize())
  return from.clone().applyQuaternion(new Quaternion().slerp(turned, u)).setLength(length)
}

// Draw the dive over `pose`, his ordinary pose at that moment. `ends` are his
// ordinary poses as he leaves his feet, just after he is up and as he is up.
// `grip` turns the glove to the ball.
export function drawDive(pose, dive, play, t, style, throwingSide, ends, grip) {
  const side = throwingSide
  const S = style.stature
  const { at, up } = dive
  const down = lying(dive, t, style, side)
  // Down on his chest, then onto his hands and knees, then up over one foot.
  const toKnees = ease(t, ...dive.knees)
  const shape = t < at ? down : mixed(down, kneeling(dive, t, style, side, play), toKnees)
  const off = t < at ? ease(t, at - LEAVE_S, at - 0.06) : 1
  const rise = ease(t, up - 0.4, up + 0.1)
  const w = off * (1 - rise)

  const base = { pelvis: pose.pelvis, neck: pose.neck, chest: pose.chest, hips: pose.hips }
  const pelvis = base.pelvis.clone().lerp(shape.pelvis, w)
  const spine = base.neck.clone().sub(base.pelvis).lerp(shape.neck.clone().sub(shape.pelvis), w)
  spine.setLength(lerp(base.neck.distanceTo(base.pelvis), 0.518 * S, w))
  const neck = pelvis.clone().add(spine)
  // He turns the short way between the pose he leaves from and the dive.
  const end = ends[t < at ? 0 : 1]
  const chest = shape.chest + turn(0, end.chest - shape.chest, 1) * (1 - w) + (steady(base.chest, end.chest) - end.chest) * (1 - w)
  const hips = chest + turn(0, base.hips - base.chest, 1 - w)
  const out = { ...pose, pelvis, neck, hips, chest, roll: shape.roll * w, prone: w }
  out.hipPitch = lerp(pose.hipPitch ?? 0, shape.pitch, w)
  out.stride = (pose.stride ?? 0) * (1 - w)

  // His eyes stay on the ball, then go where he has to throw.
  const watch = (dive.hold ? 1 - ease(t, dive.hold.at, dive.hold.at + 0.3) : 1) * eyesOn(play.ball, neck, chest, t)
  out.head = chest + lerp(turn(0, pose.head - base.chest, 1), watch, w)
  out.look = lerp(pose.look, dive.hold ? lerp(-0.05, -0.22, ease(t, dive.hold.at, dive.hold.at + 0.25)) : -0.05, w)

  const right = sideOf(out, chest)
  const belt = sideOf(out, hips)
  out.arms = pose.arms.map((from, i) => {
    const s = i ? 1 : -1
    const glove = i === pose.gloveArm
    const own = from.shoulder.clone().sub(base.neck)
    const local = new V(own.dot(across(base.chest)), own.dot(forward(base.chest)), own.z)
    const seat = new V(s * 0.203 * style.build, 0, 0)
    local.lerp(seat, w)
    const shoulder = neck.clone().addScaledVector(right, local.x).addScaledVector(forward(chest), local.y)
    shoulder.z += local.z
    shoulder.addScaledVector(forward(chest), (glove ? 1 : -0.6) * shape.lead * w)
    // The free hand pushes until the first foot is down.
    const free = glove ? 1 - ease(t, up - 0.42, up + 0.06) : 1 - ease(t, up - 0.32, up + 0.08)
    const share = t < at ? (glove ? ease(t, at - LEAVE_S, at - 0.04) : ease(t, at - 0.36, at - 0.02)) : free
    // At full stretch that shoulder slides forward too, so that the glove gets to the ball.
    if (glove) {
      const far = shape.hand.clone().sub(shoulder)
      shoulder.addScaledVector(far.normalize(), share * clamp(shape.hand.distanceTo(shoulder) - 0.715 * S, 0, 0.05))
    }
    const to = (glove ? shape.hand : shape.bare).clone().sub(shoulder).clampLength(0, 0.715 * S)
    // His arm as the ordinary pose has it, on the chest as it is turned now.
    const carried = (v) => {
      const own = v.clone().sub(from.shoulder)
      return own.applyAxisAngle(UP, base.chest - chest)
    }
    const hand = shoulder.clone().add(swung(carried(from.hand), to, share))
    // Down and round to the ball, the mitt does not go through the ground.
    if (glove) hand.z = Math.max(hand.z, lerp(0, GLOVE_M + 0.04 * (t < at ? 1 - share : 0), Math.min(1, 4 * share)))
    // Out in front of the knees on the way up.
    if (t > at) hand.addScaledVector(right, s * 0.1 * Math.sin(Math.PI * share)).addScaledVector(forward(chest), 0.12 * Math.sin(Math.PI * share))
    const span = hand.clone().sub(shoulder)
    if (span.length() > 0.715 * S) hand.copy(shoulder).add(span.setLength(0.715 * S))
    const bent = carried(from.elbow).addScaledVector(carried(from.hand), -0.5)
    const wide = right.clone().multiplyScalar(s * 0.9).addScaledVector(forward(chest), -0.45)
    wide.z += glove ? 0.25 : 0.1
    const pole = bent.lengthSq() > 1e-6 ? bent.normalize().lerp(wide, share) : wide
    const arm = { ...from, shoulder, hand, elbow: joint(shoulder, hand, pole, 0.343 * S) }
    if (!glove) {
      const flat = share * ease(hand.z, 0.4, 0.1)
      arm.open = lerp(from.open, 0.93, share)
      arm.thumbLift = lerp(from.thumbLift ?? 0, -0.5, flat)
      arm.roll = lerp(from.roll ?? 0, lerp(0.35, 0.5, toKnees), flat)
      arm.hinge = lerp(from.hinge ?? 0, lerp(0.7, 1.3, toKnees), flat)
    }
    return arm
  })

  // One foot comes under him, then the other. The first is the one he stands on when
  // he is up: a man who goes on at once steps off with the other.
  const downs = [ease(t, up - 0.52, up - 0.22), ease(t, up - 0.27, up + 0.1)]
  const above = [0, 1].map((i) => Math.max(...ends.slice(1).map(({ legs }) => legs[i].ankle.z - soleHeight(legs[i].heel))))
  const under = Math.abs(above[0] - above[1]) < 0.01 ? pose.gloveArm : above[0] < above[1] ? 0 : 1
  // He leaves the ground off one foot. The other leg already goes out behind him.
  const pushes = ends[0].legs[0].ankle.z > ends[0].legs[1].ankle.z ? 0 : 1
  out.legs = pose.legs.map((leg, i) => {
    const s = i ? 1 : -1
    const first = i === under
    const drives = i === pushes
    const u = t < at + 0.1 ? 1 - ease(t, at - (drives ? 0.16 : LEAVE_S), at + (drives ? 0.05 : -0.08)) : downs[first ? 0 : 1]
    const own = leg.hip.clone().sub(base.pelvis)
    const local = new V(own.dot(across(base.hips)), own.dot(forward(base.hips)), own.z)
    local.lerp(new V(s * HIP_HALF * style.build, 0, 0), w)
    const hip = pelvis.clone().addScaledVector(belt, local.x).addScaledVector(forward(hips), local.y)
    hip.z += local.z
    const foot = shape.feet[i]
    let print = leg.print ?? leg.ankle
    const step = t < at + 0.1 && drives ? ease(t, at - LEAVE_S, at - 0.24) : 0
    let tread = leg.pitch ?? leg.heel
    if (step) {
      // Down flat under him, then up on the toe as he goes over it.
      const spot = point(flatten(rootAt(dive.actor, at - 0.22)), dive.heading, s * 0.11, 0.02, 0)
      tread = lerp(tread, 0.1 + 0.75 * ease(t, at - 0.2, at - 0.05), step)
      print = print.clone().lerp(spot.setZ(soleHeight(tread)), step)
    }
    const ankle = foot.ankle.clone().lerp(print, u)
    const swing = u < 1 ? Math.sin(Math.PI * u) : 0
    const heel = lerp(foot.heel, tread, t < at + 0.1 ? u : ease(u, 0.2, 0.85))
    // Feet turn with the hips, so that the knees do not cross over.
    const toe = hips + lerp(turn(0, foot.toe - shape.hips, 1), turn(0, leg.toe - base.hips, 1), u)
    if (swing > 0 && t >= at + 0.1) {
      ankle.addScaledVector(across(shape.hips), s * 0.13 * swing)
      ankle.z += 0.05 * swing
    }
    // He picks the foot up and does not drag it under him.
    let clear = t >= at + 0.1 ? 0.09 * Math.min(1, 2.4 * swing) : 0
    // Nor the other one, as he brings his body forward over a ball he reached for.
    if (dive.grab && !first) clear = Math.max(clear, 0.06 * ease(t, dive.grab.at + 0.1, dive.grab.at + 0.2) * (1 - u))
    ankle.z = Math.max(ankle.z, soleHeight(heel) + clear)
    // No leg is longer than it is.
    const span = ankle.clone().sub(hip)
    const most = 2.015 * leg.length
    if (span.length() > most) ankle.copy(hip).add(span.setLength(most))
    const drawn = legTarget(hip, ankle, toe, heel, hips, leg.length, lerp(leg.opening, s * 0.03, 1 - u), clear)
    if (w > 0) offTheGround(drawn, right, s)
    return { ...leg, ...drawn }
  })

  if (pose.glove) {
    const held = dive.hold ? ease(t, dive.hold.at - 0.012, dive.hold.at + 0.071) : 0
    const turned = t < at ? off : 1 - ease(t, at + 0.1, at + 0.6)
    const to = (key, rest) => lerp(lerp(pose.glove[key] ?? 0, rest, w), grip?.[key] ?? 0, turned)
    out.glove = {
      ...pose.glove, angle: chest,
      roll: to('roll', 0.2), hinge: to('hinge', 0.35), turn: to('turn', 0), deviation: to('deviation', 0),
      close: Math.max(held, (pose.glove.close ?? 0) * (1 - w)),
    }
  }
  return out
}
