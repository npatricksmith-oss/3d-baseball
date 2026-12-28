import { Vector3 as V } from 'three'
import { across, angle, clamp, ease, forward, joint, lerp, point, turn } from './motion.js'
import { segmentDistance } from './arms.js'
import { bodyCapsules } from './body-tag.js'
import { HIP_HALF, legTarget, withinReach } from './legs.js'
import { poseAt } from './tracks.js'

// A man who takes a throw at the plate or at a base and tags a runner who slides.
// He goes down on the knee of his glove side and sits back over that heel, for a low
// throw before the ball comes, and stays down until he has shown the ball. From the catch to the tag the
// glove stays low and out in front of him, with the bare hand at it. He goes out to
// the runner from his knee. He does not stand up and bend down again. See
// MOTION-REFERENCES.md. The recording has only the two places and the two moments.
// Distances are metres, times are seconds.
const LOW = 1 // a throw below this he takes on his knee
const TIME = 0.42 // he needs this long to get down after a higher one
const FAR = 1.1 // farther than this from the catch to that place he steps out to him
const PACE = 4.1 // but no faster than this on the average, m/s
const DOWN = 0.42 // how long he takes to get down, and up again
const UP = 0.62
const STAYS = 0.6 // after the tag
const HIPS = 0.42
const KNEE = { side: 0.13, back: -0.15, ankle: 0.13, heel: 2.3 }
// The other foot is flat, out to the side, with the knee up over it.
const FOOT = { side: 0.47, ahead: -0.12, open: 1.25, out: 0.95 }
// The runner takes him along: how far his hips turn, his chest besides, in radians,
// and how far he goes. He is carried up and over him, chest first. His other knee comes down too.
const FOLLOWS = { hips: 0.55, chest: 0.6, along: 0.36, back: 0, up: 0.22, chestUp: 0.62 }
const ARM = 1.04 // from his hips to the glove at the tag, along the ground
const BESIDE = 0.88 // from the runner's way
const NEARER = 0.62
const SLIDING = 0.62 // a runner's hips are lower than this

const plans = new WeakMap()
// `runnerAt(t)` is the runner as he is drawn.
export function lowTag(event, runner, runnerAt) {
  if (!event?.tags?.length || event.throwAt != null || event.diving || event.riseAt || event.reachOnly || !event.incoming?.lengthSq()) return null
  if (plans.has(event)) return plans.get(event)
  const plan = layOut(event, runner, runnerAt)
  plans.set(event, plan)
  return plan
}

function layOut(event, runner, runnerAt) {
  const { at } = event
  const tag = event.tags.at(-1).at
  const { track } = event.actor
  if (event.height > 1.6) return null
  const him = runner && runnerAt(tag)
  if (!him || him.pelvis.z > SLIDING) return null
  const from = poseAt(track, at).position.setZ(0)
  // He has to be there already.
  if (poseAt(track, at - 0.3).position.distanceTo(from) > 0.45) return null
  const shoe = him.legs.map((l) => l.ankle).sort((a, b) => a.distanceTo(from) - b.distanceTo(from))[0].clone().setZ(0)
  // The runner slides on past the tag. He is beside that way, where the throw comes
  // from, and a little nearer to the base than the shoe he tags.
  const past = poseAt(track, at).position
  const lane = shoe.clone().sub(poseAt(runner.track, tag - 0.45).position).setZ(0).normalize()
  const beside = new V(-lane.y, lane.x, 0)
  const off = event.point.clone().sub(shoe).dot(beside)
  const side = Math.sign(Math.abs(off) > 0.25 ? off : event.incoming.dot(beside)) || 1
  const along = clamp(past.sub(shoe).dot(lane), 0, NEARER)
  from.copy(shoe).addScaledVector(lane, along).addScaledVector(beside, side * BESIDE)
  const gap = from.distanceTo(poseAt(track, at).position)
  if (gap > FAR && gap > PACE * (tag - at - 0.06)) return null
  const far = gap > FAR
  const way = shoe.clone().sub(from)
  const facing = angle(way)
  const ball = event.point.clone().sub(from).setZ(0)
  // Down before the catch only for a low ball in front of him. Any other he takes on his feet.
  const to = turn(0, angle(ball) - facing, 1)
  const early = !far && event.height < LOW && ball.length() < 0.95 && Math.abs(to) < 1.9
  if (!early && tag - at < TIME) return null
  return {
    at, tag, from, shoe, lane, facing, runnerAt, point: event.point, height: event.height, ball,
    // At the catch he is turned part of the way to the throw.
    open: early ? clamp(0.4 * to, -0.8, 0.8) : 0,
    go: Math.max(0, way.length() - ARM),
    start: early ? at - DOWN - 0.02 : at + 0.02,
    // On his way out to the runner he stays low, and comes down on that knee with the tag.
    far, down: far ? tag - at - 0.04 : DOWN,
    rises: tag + STAYS,
    end: tag + STAYS + UP,
    stands: point(from, facing, 0, -0.2, 0),
    after: Math.sign(lane.dot(across(facing))) || 1,
    glove: (event.throwingSide ?? 1) > 0 ? -1 : 1,
  }
}

// How much more room the runner needs after the tag, in metres: his slide ends in
// many ways, and the man on his knee stays clear of his trunk and legs.
const MOST_ROOM = 0.35
function roomFor(pose, plan, style) {
  const solid = (p) => bodyCapsules(p).filter((_, i) => i < 2 || i > 5)
  let room = 0
  for (let t = plan.tag; t < plan.tag + 1.5; t += 0.1) {
    const him = solid(plan.runnerAt(t))
    for (let tries = 0; tries < 3; tries++) {
      const man = solid(kneeling(pose, plan, t, style, room))
      const gap = Math.min(...man.flatMap(([p, q, r]) => him.map(([s, u, v]) => segmentDistance(p, q, s, u) - r - v)))
      const share = ease(t, plan.tag + 0.02, plan.tag + 0.34)
      if (gap > 0 || share < 0.1) break
      room = Math.min(MOST_ROOM, room + (0.01 - gap) / share)
    }
  }
  return room
}

// The man on his knee. `pose` is his ordinary one, which gives his frame.
export function kneelToTag(pose, plan, t, style) {
  plan.room ??= roomFor(pose, plan, style)
  return kneeling(pose, plan, t, style, plan.room)
}

function kneeling(pose, plan, t, style, room) {
  const { at, tag, from, shoe, point: caught, glove } = plan
  const scale = style.stature
  const turned = ease(t, at - 0.02, Math.min(tag - 0.12, at + 0.32))
  const out = ease(t, Math.max(at + 0.04, tag - 0.42), tag)
  const after = ease(t, tag + 0.02, tag + 0.34)
  const hips = plan.facing + plan.open * (1 - turned) + plan.after * FOLLOWS.hips * after
  const pelvis = point(from, plan.facing, 0, -0.16 + plan.go * out, (HIPS - 0.03 * out + FOLLOWS.up * after) * scale)
    .addScaledVector(plan.lane, FOLLOWS.along * after).addScaledVector(forward(plan.facing), -(FOLLOWS.back + room) * after)
  const low = 1 - ease(plan.height, 0.3, 1.1)
  const shown = ease(t, tag + 0.3, tag + STAYS + 0.1)
  const lean = lerp(lerp(lerp(0.4, 0.86, low), 0.78, turned), 1.1, out) - Math.max(0.3 * shown, FOLLOWS.chestUp * after)
  const chest = hips - 0.12 * glove * out + plan.after * FOLLOWS.chest * after * (1 - shown)
  const neck = point(pelvis, chest, 0, 0.51 * scale * Math.sin(lean), 0.51 * scale * Math.cos(lean))

  const legs = pose.legs.map((leg, i) => {
    const side = i ? 1 : -1
    const hip = point(pelvis, hips, side * style.build * HIP_HALF, 0, 0)
    if (side !== glove) {
      // This foot takes one step out with him.
      const step = plan.go * ease(t, Math.max(at + 0.03, tag - 0.4), tag - 0.1)
      const flat = point(from, plan.facing, side * FOOT.side * scale, -0.1 + FOOT.ahead * scale + step, 0.092)
      flat.z += 0.07 * ease(plan.go, 0.05, 0.3) * Math.sin(Math.PI * step / Math.max(plan.go, 0.01))
      const ankle = flat.lerp(point(pelvis, hips, side * 0.32, (KNEE.back - 0.12) * scale, 0).setZ(KNEE.ankle), after)
      return legTarget(hip, ankle, hips + side * lerp(FOOT.out, 0.45, after), KNEE.heel * after, hips, leg.length, side * lerp(FOOT.open, 0.1, after))
    }
    // The knee is ahead of him and slides on. The toe of that shoe stays behind.
    const ankle = point(from, plan.facing, side * KNEE.side, -0.1 + KNEE.back * scale + 0.6 * plan.go * out, KNEE.ankle)
    ankle.lerp(point(pelvis, hips, side * KNEE.side, KNEE.back * scale, 0).setZ(KNEE.ankle), after)
    withinReach(hip, ankle, leg.length)
    return legTarget(hip, ankle, hips + side * 0.12, KNEE.heel, hips, leg.length, side * 0.1)
  })

  // The glove goes from the ball to a place low in front of the runner's shoe.
  const wait = shoe.clone().addScaledVector(forward(plan.facing), -0.26).setZ(0.18)
  const hand = caught.clone().lerp(wait, ease(t, at + 0.02, Math.max(at + 0.12, tag - 0.16)))
  // Both arms are out for the throw well before it comes.
  if (t < at) hand.copy(point(neck, chest, glove * 0.05, 0.5 * scale, -0.3)).lerp(caught, ease(t, at - 0.42, at - 0.14))
  hand.lerp(point(neck, chest, glove * 0.1, 0.36 * scale, -0.2), shown)
  const arms = pose.arms.map((arm, i) => {
    const side = i ? 1 : -1
    const shoulder = point(neck, chest, side * style.build * 0.2, 0, 0)
    const palm = hand.clone()
    // The bare hand is beside the glove and a little behind it.
    // The arms go round the runner as he comes in under them.
    const round = after * (1 - shown)
    if (side !== glove) palm.add(point(new V(), chest, side * lerp(0.13, 0.34, round), lerp(-0.1, 0, round), lerp(0.03, 0.12, round)))
    palm.sub(shoulder).clampLength(0, 0.675 * scale).add(shoulder)
    const pole = point(new V(), chest, side, -0.4 * (1 - round), lerp(-0.6, 0.5, round))
    return { ...arm, shoulder, hand: palm, elbow: joint(shoulder, palm, pole, 0.343 * scale) }
  })
  return { ...pose, pelvis, neck, hips, chest, hipPitch: 0, head: chest, look: lerp(lerp(-0.4, -0.62, out), -0.15, Math.max(shown, 0.5 * after)), legs, arms, twoHands: 1 - Math.max(shown, 0.9 * after) }
}

// How far he is down: 0 to 1. He gets up in `afterTag` (defense.js).
export const kneelShare = (plan, t) => clamp((t - plan.start) / plan.down, 0, 1)
