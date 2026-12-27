import { Line3, Matrix4, Vector3 as V } from 'three'
import { segmentDistance } from './arms.js'
import { across, ease, forward, lerp } from './motion.js'
import { physique, profile } from './profiles.js'
import { poseAt } from './tracks.js'

// A tag on a runner who is up, or who slides on a ball in play (#663). The
// recording gives the moment and the two men, not the glove. Here the glove
// comes at him from the fielder's side and stops where its leather meets his
// body. It stays on him while he is in reach. Then the fielder lifts it to
// show the umpire the ball.

// The closed mitt as a capsule: from the pocket toward the fingertips.
const MITT = { reach: 0.13, radius: 0.06, halfWidth: 0.13 }
// The runner's trunk is wider than it is deep, so it is two capsules side
// by side. All radii are to the outside of the uniform, in metres.
const TRUNK = { side: 0.075, radius: 0.085 }
const HEAD = 0.12 // with his helmet on
const LIMBS = { upper: 0.068, lower: 0.045, thigh: 0.065, shin: 0.06 }
// Farther than this the recording has no tag he could reach with his glove.
export const TAG_REACH_M = 2.4
const HOLD_S = 0.3
const GIVE_M = 0.4
const APPROACH_S = 0.28
const LIFT_S = 0.28
const ROOM_M = 0.05
const SETTLE_S = 0.15
const SHOW_S = 0.9
const LOWER_S = 0.45
const STEP = 1 / 120
// The fastest the glove goes past his body, m/s, and how far to each side of
// a faster step the swing is spread. Our choices, no source.
const HAND_MPS = 12
const SWING_STEPS = 8

// `bulk` holds how thick each part of him is for his frame (profiles.js).
// The radii above fit a slim man, so they only grow.
function solids(pose, { build, bulk }) {
  const right = pose.arms[1].shoulder.clone().sub(pose.arms[0].shoulder).setLength(TRUNK.side * build)
  const trunk = TRUNK.radius * build * Math.max(1, bulk.depth)
  const list = [-1, 1].map((side) => [
    pose.pelvis.clone().addScaledVector(right, side), pose.neck.clone().addScaledVector(right, side), trunk])
  const size = (part, by) => LIMBS[part] * Math.max(1, by)
  for (const { shoulder, elbow, hand } of pose.arms)
    list.push([shoulder, elbow, size('upper', bulk.arm)], [elbow, hand, size('lower', bulk.arm)])
  for (const { hip, knee, ankle } of pose.legs)
    list.push([hip, knee, size('thigh', bulk.thigh)], [knee, ankle, size('shin', bulk.calf)])
  const spine = pose.neck.clone().sub(pose.pelvis).normalize()
  list.push([pose.neck.clone().addScaledVector(spine, 0.1), pose.neck.clone().addScaledVector(spine, 0.24), HEAD])
  return list
}

// The same capsules for a man of a usual frame, where nothing needs to touch him.
export const bodyCapsules = (pose) => solids(pose, { build: 1, bulk: { arm: 1, thigh: 1, calf: 1, depth: 1 } })

// Palm toward him with the fingers up, tipped forward. On a man who is down
// the same hand is palm down with the fingers away from the fielder. With `low`
// the fingers point down to the dirt instead.
function hold(toward, low = 0) {
  const up = new V(0, 0, lerp(1, -1, low)).addScaledVector(toward, -toward.z * lerp(1, -1, low)).normalize()
  const fingers = up.clone().add(toward).normalize()
  const web = toward.clone().sub(up).normalize()
  return { fingers, arm: new Matrix4().makeBasis(fingers, web.clone().cross(fingers), web) }
}

// Where on him to aim: the nearest part of his trunk between the belt and
// the ribs or, once he is down, of a leg.
function aimAt(pose, from) {
  const points = [0.15, 0.3, 0.45].map((u) => pose.pelvis.clone().lerp(pose.neck, u))
  if (pose.pelvis.z < 0.65)
    for (const { hip, knee, ankle } of pose.legs)
      points.push(hip.clone().lerp(knee, 0.6), knee.clone().lerp(ankle, 0.3), knee.clone().lerp(ankle, 0.7))
  return points.sort((a, b) => a.distanceToSquared(from) - b.distanceToSquared(from))[0]
}

const shinOf = (pose, from) => pose.legs.map(({ knee, ankle }) => knee.clone().lerp(ankle, 0.97))
  .sort((a, b) => a.distanceToSquared(from) - b.distanceToSquared(from))[0]

const room = (body, point, fingers) => {
  const tip = point.clone().addScaledVector(fingers, MITT.reach)
  return Math.min(...body.map(([a, b, radius]) => segmentDistance(point, tip, a, b) - radius - MITT.radius))
}

// Bring the mitt in along the line to the aim and stop at the first touch.
function firstTouch(body, aim, toward, low) {
  const { fingers } = hold(toward, low)
  const point = aim.clone().addScaledVector(toward, -1)
  for (let i = 0; i < 60; i++) {
    const free = room(body, point, fingers)
    if (free < 0.0005) break
    point.addScaledVector(toward, free)
  }
  return point
}

// Move the mitt the short way out of anything it is in.
function clear(body, point, fingers, margin) {
  const d = 0.002
  for (let i = 0; i < 6; i++) {
    const free = room(body, point, fingers) - margin
    if (free > -0.001) return
    const slope = new V(...['x', 'y', 'z'].map((k) => {
      const near = point.clone()
      near[k] += d
      return room(body, near, fingers) - margin - free
    }))
    if (slope.lengthSq() < 1e-12) return
    point.addScaledVector(slope.normalize(), -free)
  }
}

// Where he shows it: up in front of his glove shoulder.
function showing(pose) {
  const at = pose.arms[pose.gloveArm].shoulder.clone()
    .addScaledVector(forward(pose.chest), 0.34)
    .addScaledVector(across(pose.chest), pose.gloveArm ? 0.2 : -0.2)
  at.z += 0.06
  return at
}

const plans = new WeakMap()
// `poses(t)` gives the runner and the fielder without the tag. Every point
// is kept from the fielder's own position, so he can move while he tags.
export function bodyTag(tag, event, runner, end, poses) {
  // A review of the bare recording and the viewer's finished copy can share
  // a tag, but the runner's route in them differs.
  if (!plans.has(event)) plans.set(event, [])
  const made = plans.get(event)
  const known = made.find((p) => p.tag === tag && p.track === runner.track)
  if (known) return known.plan
  const { actor } = event
  const root = (t) => poseAt(actor.track, t).position
  const apart = (t) => poseAt(runner.track, t).position.sub(root(t))
  const met = apart(tag.at)
  let plan = null
  if (met.length() <= TAG_REACH_M) {
    const { body, fielder } = poses(tag.at)
    const style = { ...profile(runner), bulk: physique(runner) }
    // From his knee he reaches out low, to the shin or the shoe (low-tag.js).
    const kneels = fielder.twoHands > 0.5
    const low = kneels ? 1 : 0
    const from = fielder.arms[fielder.gloveArm].shoulder.clone()
    if (kneels) from.z = 0.3
    const aim = kneels ? shinOf(body, from) : aimAt(body, from)
    const toward = aim.clone().sub(from)
    if (kneels) toward.z = -0.12 * Math.hypot(toward.x, toward.y)
    toward.normalize()
    const offset = firstTouch(solids(body, style), aim, toward, low).sub(root(tag.at))
    const moved = (t) => apart(t).sub(met)
    // The place on him nearest to `point`, with the glove on it from the fielder's side.
    const onLeg = (point, { body, fielder }) => {
      const aim = body.legs.flatMap(({ hip, knee, ankle }) => [[knee, ankle], [hip.clone().lerp(knee, 0.35), knee]])
        .map(([a, b]) => new Line3(a, b).closestPointToPoint(point, true, new V()))
        .sort((a, b) => a.distanceToSquared(point) - b.distanceToSquared(point))[0]
      // At the side of the leg that is toward him, and more on top of it higher up.
      const down = aim.clone().sub(fielder.arms[fielder.gloveArm].shoulder)
      down.z = Math.max(down.z, -lerp(0.25, 0.7, ease(aim.z, 0.12, 0.35)) * Math.hypot(down.x, down.y))
      down.normalize()
      return firstTouch(solids(body, style), aim, down, low)
    }
    // Stay on him until he has gone past, or for a moment if he stops.
    let off = 0
    while (off < HOLD_S && moved(tag.at + off).length() < GIVE_M) off += 0.01
    // With a throw or another tag to make he takes the glove straight off.
    const quick = end < Infinity
    // From his knee he keeps the glove on him as he slides past under it.
    if (!quick && kneels) off = HOLD_S
    const lift = quick ? Infinity : tag.at + off
    const shown = quick ? tag.at + Math.min(off, 0.1, (end - tag.at) / 4) : lift + LIFT_S + SHOW_S
    const lower = quick ? Math.min(LIFT_S, end - shown) : LOWER_S
    const path = follow({
      from: tag.at - APPROACH_S, at: tag.at, until: quick ? shown + lower : lift + LIFT_S + SETTLE_S, root,
      wanted(t, now) {
        if (t <= tag.at) {
          // In from outside. A runner going away is caught up from behind.
          const back = Math.max(0, -moved(t).dot(toward)) + (kneels ? 0.07 : 0.24) * Math.tanh(18 * (tag.at - t))
          return offset.clone().addScaledVector(toward, -back)
        }
        // Give with him, less and less as the arm runs out. Then lift.
        const ride = moved(t)
        const far = ride.length()
        if (far > 1e-6) ride.multiplyScalar((GIVE_M * Math.tanh(far / GIVE_M)) / far)
        // From his knee he slides the glove up the leg that goes past under it.
        if (kneels) ride.multiplyScalar(0.4).copy(onLeg(ride.add(offset).add(root(t)), now)).sub(root(t)).sub(offset)
        return ride.add(offset).lerp(showing(now.fielder).sub(root(t)), raised(t, lift))
      },
      clear(point, t, now) {
        const { fingers } = hold(facing(toward, now.fielder, raised(t, lift)), low * flat(t, lift))
        // Up beside his shoulder the mitt is open to its full width.
        const margin = ROOM_M * ease(Math.abs(t - tag.at), 0, 0.06) + (MITT.halfWidth - MITT.radius) * raised(t, lift)
        clear(solids(now.body, style), point, fingers, margin)
      },
      poses,
    })
    // A runner who stops beside him can be where he would show the glove.
    // He then keeps it as far to the side as the way up had to take it.
    const done = quick ? null : lift + LIFT_S + SETTLE_S
    const aside = quick ? null : path.points.at(-1).clone().sub(showing(poses(done).fielder).sub(root(done)))
    plan = { low, aside, offset, toward, lift, path, shown, lower }
  }
  made.push({ tag, track: runner.track, plan })
  return plan
}

const raised = (t, lift) => (lift === Infinity ? 0 : ease(t, lift, lift + LIFT_S))
// The mitt turns over in the first part of the way up.
const flat = (t, lift) => (lift === Infinity ? 1 : 1 - ease(t, lift, lift + 0.6 * LIFT_S))
const facing = (toward, pose, up) => toward.clone().lerp(forward(pose.chest), up).normalize()

// Work out the glove a step at a time, from where he wants it. If the runner
// or his arm comes through there, the glove is pushed aside. The step at the
// tag itself stays where the two met.
function follow({ from, at, until, root, wanted, clear, poses }) {
  const before = Math.round((at - from) / STEP)
  const steps = Array.from({ length: before + Math.ceil((until - at) / STEP) + 1 }, (_, i) => {
    const t = at + (i - before) * STEP
    const now = poses(t)
    return { t, now, point: wanted(t, now) }
  })
  const soften = (from = 1, to = steps.length - 2) => {
    const old = steps.map(({ point }) => point.clone())
    for (let i = Math.max(from, 1); i <= Math.min(to, steps.length - 2); i++)
      if (i !== before) steps[i].point.multiplyScalar(2).add(old[i - 1]).add(old[i + 1]).multiplyScalar(0.25)
  }
  const free = (step) => {
    if (step === steps[before]) return
    const here = root(step.t)
    step.point.add(here)
    clear(step.point, step.t, step.now)
    step.point.sub(here)
  }
  for (const passes of [4, 2]) {
    steps.forEach(free)
    // Take the corners off the pushes.
    for (let pass = 0; pass < passes; pass++) soften()
  }
  // A runner who goes through the fielder can push the glove out on one side
  // of him and then, a step later, on the other. Spread that swing out until
  // a hand could make it.
  for (let pass = 0; pass < 200; pass++) {
    const fast = steps.findIndex(({ point }, i) => i && point.distanceTo(steps[i - 1].point) > HAND_MPS * STEP)
    if (fast < 0) break
    soften(fast - SWING_STEPS, fast + SWING_STEPS)
  }
  return { from: at - before * STEP, points: steps.map(({ point }) => point) }
}

// The glove at time t: how much of the tag is on, where the pocket is from
// the fielder's own position, and how the mitt is turned.
export function tagGlove({ low, aside, toward, lift, path, shown, lower }, t, pose, root) {
  const { from, points } = path
  const last = points.length - 1
  const step = Math.max(0, Math.min((t - from) / STEP, last))
  const i = Math.min(Math.floor(step), last - 1)
  const point = points[i].clone().lerp(points[i + 1], step - i)
  // Once it is up it stays with his shoulder.
  if (lift < Infinity) point.lerp(showing(pose).add(aside).sub(root), ease(step, last - SETTLE_S / STEP, last))
  const up = raised(t, lift)
  return {
    // He steps back from a long tag as he lifts the glove.
    point, ...hold(facing(toward, pose, up), low * flat(t, lift)), out: 1 - up,
    weight: 1 - ease(t, shown, shown + lower),
  }
}

const lastTags = (events) => events.filter((e) => e.throwAt == null).flatMap((e) => e.tags ?? [])

// How long the picture must run to see the glove lifted after the last tag.
// The recording can stop sooner.
export function tagsShown(events) {
  const tags = lastTags(events)
  return tags.length ? Math.max(...tags.map((tag) => tag.at)) + HOLD_S + LIFT_S + SHOW_S : 0
}

// The runners who keep moving with the man who tagged them until then.
export const taggedLast = (events) => new Set(lastTags(events).map((tag) => tag.runner))
