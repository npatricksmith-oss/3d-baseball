import { across, angle, course, ease, forward, lerp, point, turn } from './motion.js'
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
  if (!relay && (event.throwAt != null || !(event.stretchDistance > 1.1))) {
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
  const strideLength = 0.532 + 0.664 * ease(event.stretchDistance, 1.1, 1.85)
  // A low stretch rolls the heel right up. Start the studs farther
  // back so that the tip of the boot still presses on the bag.
  const edge = (0.14 - 0.197 * (1 - ease(event.height, 0.83, 1.29))) * length
  const leave = center(at + 0.81)
    .sub(bag)
    .clampLength(0, 0.47)
  const carry = event.terminal || relay ? 0 : ease(leave.length(), 0.07, 0.18)
  const lateral = leave.dot(across(incoming))
  // Keep the long stride planted on a final throw to first. A tag,
  // relay or continued run needs the recorded route instead.
  const stepThrough = event.base === 1 && event.throwAt == null && !event.tags?.length &&
    !event.diving && event.stretchDistance >= 1.2 && event.height <= 1.8 &&
    center(at).distanceTo(bag) < 0.45 && center(at + 0.6).distanceTo(bag) < 0.9
  const gloveWidth = 0.299
  const plan = {
    stepThrough,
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
        ankle.lerp(point(bag, incoming, side * 0.21, strideLength - 0.12, 0.092), u)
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
        incoming,
        side * (gloveWidth - 0.125 * stride - 0.068 * settle),
        strideLength * stride - 0.148 * back,
        0.092 + 0.156 * Math.sin(Math.PI * stride) + 0.108 * Math.sin(Math.PI * settle),
      )
        .addScaledVector(ready, 1 - out)
        .addScaledVector(leave, settle)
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
