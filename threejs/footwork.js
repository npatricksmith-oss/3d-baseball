import { across, angle, clamp, course, ease, forward, joint, lerp, point, turn } from './motion.js'
import { legTarget, withinReach } from './legs.js'
import { poseAt } from './tracks.js'
import { Vector3 as V } from 'three'

// A defender backing up a base and a runner can share an exact final
// knot. Treat the bag as the inside edge of the covering stance. Only
// use this for players without a catch, throw or recorded base touch.
const covers = new WeakMap()
export function coveringStance(play, track, base) {
  if (covers.has(track)) return covers.get(track)
  const d = base / Math.SQRT2
  const destination = new V(...track.at(-1)[1])
  const bag = [new V(d, d), new V(0, 2 * d), new V(-d, d), new V()].find(
    (b) => b.distanceTo(destination) < 0.45,
  )
  const radius = bag?.lengthSq() === 0 ? 0.58 : 1.03
  const outside = bag && track.findLast(([, p]) => bag.distanceTo(new V(...p)) > radius)
  const shared =
    outside &&
    play.actors.some(
      (a) =>
        !a.fielding &&
        a.track.some(([t, p]) => t > Math.max(1, outside[0]) && bag.distanceTo(new V(...p)) < 0.56),
    )
  let cover = null
  if (shared) {
    const at = outside[0] + 0.25
    const outward = bag.clone().sub(new V(0, d)).normalize()
    const stance = bag.addScaledVector(outward, 0.74)
    const watch = angle(outward) + Math.PI / 2 + 0.34
    const end = turn(course(track, at - 0.49, 0.486)?.heading ?? watch, watch, 1)
    cover = {
      brace: (t) => ease(t, at - 0.67, at + 0.08),
      facing(t) {
        const approach = course(track, Math.min(t, at - 0.36), 0.486)?.heading ?? end
        return lerp(approach, end, ease(t, at - 0.7, at + 0.18))
      },
      center(t) {
        const root = poseAt(track, t).position
        const step = stance.clone().sub(root).clampLength(0, 0.77)
        return root.addScaledVector(step, this.brace(t))
      },
    }
  }
  covers.set(track, cover)
  return cover
}

// For a set stretch, turn on the approach, put the throwing-side
// cleat on the bag, then stride out with the glove. A moving relay
// or a carry onto the bag has different steps after the catch.
const stretches = new WeakMap()
export function receivingStance(event) {
  if (!event?.bag || event.reachOnly || event.touches?.length) return null
  if (stretches.has(event)) return stretches.get(event)
  const { actor, at, bag } = event
  const track = actor.track
  const center = (t) => poseAt(track, t).position
  const relay =
    event.throwAt != null &&
    event.target &&
    event.throwAt - at >= 0.5 &&
    center(at).distanceTo(bag) < 0.12 &&
    center(event.throwAt + 0.32).distanceTo(bag) < 0.12
  // A toss directly over the bag keeps the ordinary square plant.
  // A high throw can be within normal reach. The force still needs a
  // planted cleat and a step away from the runner after the catch.
  // At any base, not only first.
  const stepThrough = event.stretchDistance > 0.25 && event.throwAt == null && !event.tags?.length &&
    !event.diving && center(at).distanceTo(bag) < 0.45 && center(at + 0.6).distanceTo(bag) < 0.9
  if (!relay && !stepThrough && (event.throwAt != null || !(event.stretchDistance > 1.1))) {
    stretches.set(event, null)
    return null
  }
  const incoming = angle(event.facing)
  const end = turn(course(track, at - 0.98)?.heading ?? incoming, incoming, 1)
  // Players still running into position take the last two steps later.
  const late = ease(center(at - 0.56).distanceTo(bag), 0.27, 0.79)
  const delay = 0.105 * late
  const ready = center(at - 0.467 + delay)
    .sub(bag)
    .addScaledVector(forward(incoming), 0.206 * late)
  const length = ease(event.stretchDistance, 1.1, 2.1)
  // Get the lead foot out before the torso reaches full extension.
  const short = stepThrough ? 1 - ease(event.stretchDistance, 1.05, 1.7) : 0
  // Step out long and low, but stay taller over a shorter step for a
  // throw above the shoulders. The leg cannot reach that far from there.
  const tall = ease(event.height, 1.5, 1.7)
  const strideLength = 0.532 + 0.664 *
    ease(event.stretchDistance, lerp(0.7, 1.1, tall), lerp(1.55, 1.85, tall))
  // A low stretch rolls the heel right up. Start the studs farther
  // back so that the tip of the boot still presses on the bag.
  const edge = (0.14 - 0.197 * (1 - ease(event.height, 0.83, 1.29))) * length
  const leave = center(at + 0.81)
    .sub(bag)
    .clampLength(0, 0.47)
  const carry = event.terminal || relay ? 0 : ease(leave.length(), 0.07, 0.18)
  const lateral = leave.dot(across(incoming))
  // For a throw right over the bag, open the step toward the infield.
  // The shoulders can still face the incoming ball independently.
  const mound = angle(new V(-bag.x, 18.44 - bag.y, 0))
  // Throws from near home come straight down the running lane. Open
  // the stride into fair ground so the runner can pass the planted leg.
  // Only first base has that lane. Elsewhere step straight at the throw.
  const open = event.base === 1 ? turn(incoming, Math.PI / 4, 1) - incoming : 0
  const square = short * (1 - ease(event.stretchDistance, 0.85, 1.1))
  const room = stepThrough ? clamp(open - 0.6, 0, 0.65) * (1 - ease(open, 1.3, 1.6)) : 0
  const turnIn = square * clamp(open, -0.55, 1)
  const stepHeading = incoming + (room ? Math.max(room, turnIn) : turnIn)
  const gloveWidth = 0.299
  // He takes the ball in front of his chest. When it comes in over the
  // bag or behind it, that puts his body behind the bag. Set the free
  // foot back under him instead of stepping out and leaning away.
  const body = event.point.clone().sub(bag).dot(forward(incoming)) - 0.39
  const ahead = strideLength * Math.cos(stepHeading - incoming)
  const under = forward(incoming).multiplyScalar(stepThrough ? clamp(body + 0.4 - ahead, -1.1, 0) : 0)
  // At first the hitter runs straight through the bag. On a throw close
  // to it, take the free foot to the infield side and leave him the lane.
  const infield = stepThrough && event.base === 1 ? new V(-1, 1, 0).normalize() : null
  if (infield) {
    const land = point(bag, stepHeading, -(event.throwingSide ?? 1) * 0.174, strideLength, 0).add(under).sub(bag)
    under.addScaledVector(infield, short * Math.max(0, 0.5 - land.dot(infield)))
  }
  // After a force the back foot still comes well clear of the bag. Go
  // off its front or back, not far out to the side: that would leave his
  // feet too wide apart and his knees falling in.
  const clearOf = (print) => {
    const from = print.clone().sub(bag).setZ(0)
    if (from.length() >= 0.42) return print
    const ahead = forward(stepHeading)
    const out = across(stepHeading)
    const wide = clamp(from.setLength(0.42).dot(out), -0.23, 0.23)
    const deep = Math.sqrt(0.42 ** 2 - wide ** 2) * (from.dot(ahead) < -0.05 ? -1 : 1)
    return bag.clone().addScaledVector(out, wide).addScaledVector(ahead, deep).setZ(print.z)
  }
  const plan = {
    stepThrough,
    infield,
    stepHeading,
    short,
    mound,
    pivot:
      relay && ((dt, side, glove, depth) => doublePlay(event, incoming, dt, side, glove, depth)),
    center,
    brace: (t) => ease(t, at - 1.04, at - 0.56),
    facing(t) {
      return lerp(course(track, t, 0.45)?.heading ?? end, end, ease(t, at - 1.15, at - 0.49))
    },
    // After the force, take the back foot off first. Leaving it
    // pinned under the next step would cross the ankles.
    anchor(side, dt) {
      if (stepThrough) {
        const u = ease(dt, 0.08, 0.46)
        const ankle = point(bag, incoming, side * 0.063, edge, 0.092)
        ankle.lerp(clearOf(point(bag, stepHeading, side * 0.19, strideLength - 0.09, 0.092).add(under)), u)
        ankle.z += 0.19 * Math.sin(Math.PI * u)
        return ankle
      }
      const step = carry * ease(dt, 0.324, 0.543)
      // The glove foot is still planted on the other side.
      // Leave at least 0.21 m between the prints on a sideways exit.
      const width = Math.max(0.211, 0.21 - gloveWidth - side * lateral)
      const land = point(bag, incoming, side * width, -0.169, 0.092).add(leave)
      const ankle = point(bag, incoming, side * 0.063, edge, 0.092).lerp(land, step)
      ankle.z += 0.145 * Math.sin(Math.PI * step)
      return ankle
    },
    plant(dt, glove) {
      return glove ? ease(dt - delay, -0.83, -0.569) : ease(dt - delay, -0.565, -0.365)
    },
    stride(dt, side) {
      const out = ease(dt, -0.365 + 0.085 * late, -0.046)
      const back = event.terminal || stepThrough ? 0 : ease(dt, 0.049, 0.311)
      const stride = out - back
      const settle = stepThrough ? 0 : carry * ease(dt, 0.547, 0.758)
      return point(
        bag,
        stepHeading,
        side * (gloveWidth - 0.125 * stride - 0.068 * settle),
        strideLength * stride - 0.148 * back,
        0.092 + 0.156 * Math.sin(Math.PI * stride) + 0.108 * Math.sin(Math.PI * settle),
      )
        .addScaledVector(ready, 1 - out)
        .addScaledVector(leave, settle)
        .addScaledVector(under, stride)
    },
  }
  stretches.set(event, plan)
  return plan
}

// Changing the lead foot twice keeps the ball-side cleat at the bag
// until the catch, and puts the weight over the front leg at release.
function doublePlay(event, incoming, dt, side, glove, depth) {
  const pivot = event.throwAt - event.at
  const aim = turn(incoming, angle(event.target), 1)
  const f = (heading, width, stride) => point(event.bag, heading, side * width, stride, 0.092)
  const mid = lerp(incoming, aim, 0.49)
  const u = dt / pivot
  const release = dt - pivot
  if (glove) {
    const gather = ease(u, 0.043, 0.327)
    const drive = ease(u, 0.613, 0.86)
    const ankle = f(incoming, 0.435, 0.047)
      .lerp(f(mid, 0.276, -0.035), gather)
      .lerp(f(aim, 0.21, 0.322 - depth), drive)
    ankle.z += 0.152 * Math.sin(Math.PI * (gather - drive))
    return { ankle, toe: lerp(lerp(incoming, mid, gather), aim, drive) + side * 0.13 }
  }
  const turnStep = ease(u, 0.329, 0.607)
  const kick = ease(release, -0.034, 0.167)
  const land = ease(release, 0.167, 0.408)
  const ankle = f(incoming, 0.063, 0)
    .lerp(f(aim, 0.207, -0.235 - depth * 0.737), turnStep)
    .lerp(f(aim, 0.261, 0.107 - depth * 0.281), kick)
  ankle.z += 0.174 * Math.sin(Math.PI * turnStep) + 0.235 * (kick - land)
  return { ankle, toe: lerp(incoming + side * 0.62, aim + side * 0.32, turnStep) }
}

// A steal arrives along the lead leg. Set both shoes beside that line,
// with the glove side nearer the incoming runner. On a wide throw the
// first step takes the catch and the second closes the gap to the tag.
export function stealStance(pose, event, slide, t, style) {
  const { at } = event
  const tag = event.tags[0].at
  if (t <= at - 0.73) return
  const { heading } = slide
  const glove = pose.gloveArm ? 1 : -1
  const face = heading + glove * Math.PI / 2
  const toward = forward(face)
  const lane = forward(heading)
  const spot = slide.spot
  const settle = ease(t, at - 0.73, at - 0.12)
  const load = ease(t, Math.max(at, tag - 0.43), tag - 0.018)
  const clear = ease(t, tag + 0.045, tag + 0.44)
  const high = ease(event.height, 0.3, 1.45)
  const scale = style.stature
  const center = spot.clone().addScaledVector(toward, -0.69 * scale)
  const shift = event.point.clone().sub(center).setZ(0)
  shift.setLength(Math.min(1.04, Math.max(0, shift.length() - 0.55)))
  const hips = center.clone().addScaledVector(shift, 1 - load)
    .addScaledVector(toward, 0.1 * load - 0.32 * clear)
    .addScaledVector(lane, 0.10 - 0.05 * load + 0.12 * clear)
  hips.z = scale * (0.62 + 0.21 * high * (1 - load) - 0.11 * load + 0.31 * clear)
  const bend = 0.22 * ease(shift.length(), 0.55, 1) * (1 - load) + 0.81 - 0.43 * high * (1 - load) + 0.25 * load - 0.75 * clear
  const aim = turn(face, angle(event.point.clone().sub(center)), 1)
  const chest = lerp(aim, face, load)
  const neck = point(hips, chest, 0, 0.51 * scale * Math.sin(bend), 0.51 * scale * Math.cos(bend))
  pose.pelvis.lerp(hips, settle)
  pose.neck.lerp(neck, settle)
  pose.hips = turn(pose.hips, face, settle)
  pose.chest = turn(pose.chest, chest, settle)
  pose.head = turn(pose.head, chest, settle)
  pose.look = lerp(pose.look, -0.25 - 0.32 * load + 0.42 * clear, settle)

  for (const [i, side] of [-1, 1].entries()) {
    const active = i === pose.gloveArm
    const plant = active ? ease(t, at - 0.46, at - 0.15) : ease(t, at - 0.73, at - 0.46)
    const step = active ? ease(t, Math.max(at, tag - 0.43), tag - 0.025) : ease(t, tag + 0.04, tag + 0.33)
    const print = point(center, face, side * 0.35, active ? 0.17 : -0.04, 0.092)
    print.addScaledVector(shift, active ? 1 - step : 0.44 * (1 - step))
    if (!active) print.addScaledVector(toward, -0.27 * step)
    const leg = pose.legs[i]
    const ankle = leg.print.clone().lerp(print, plant)
    ankle.z += 0.13 * Math.sin(Math.PI * plant) +
      (active ? Math.min(0.14, shift.length() * 0.36) : 0.1) * Math.sin(Math.PI * step)
    const hip = leg.hip.clone().lerp(point(hips, face, side * style.build * 0.109, 0, 0), settle)
    withinReach(hip, ankle, leg.length, 1 - settle)
    pose.legs[i] = legTarget(hip, ankle, turn(leg.toe, face + side * 0.38, plant),
      leg.pitch * (1 - plant), pose.hips, leg.length, leg.opening)
    const arm = pose.arms[i]
    arm.shoulder.lerp(point(neck, chest, side * style.build * 0.2, 0, active ? -0.09 : 0), settle)
    const present = ease(t, at - 0.42, at - 0.06) * (1 - load)
    const hand = active ? point(neck, face, side * 0.14, 0.31, -0.25).lerp(event.point, present)
      : point(neck, face, side * 0.43, -0.26, -0.24)
    arm.hand.lerp(hand, settle)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, point(new V(), face, side, -0.4, -0.6), 0.343 * scale), settle)
  }
}
