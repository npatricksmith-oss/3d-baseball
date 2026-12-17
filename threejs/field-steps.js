import { across, angle, clamp, ease, lerp, point, turn } from './motion.js'

// Build around the two instants that matter, the plant at the glove and
// (when present) the brace for the throw. Intermediate steps change sides.
const pickups = new WeakMap()
function plan(event, sample) {
  const { at, throwAt, actor } = event
  const { throwingSide } = sample(at)
  const intervals = throwAt == null ? 0 : Math.max(2, Math.round((throwAt - at) / 0.218))
  const steps = [[], []]
  const first = (intervals % 2 ? 1 : -1) * throwingSide
  const end = Math.max((throwAt ?? at) + 0.92, actor.track.at(-1)[0] + 0.67)
  // Include the previous and next landing for each foot at both ends.
  const last = Math.ceil((end - (throwAt ?? at)) / 0.225) + intervals
  for (let i = -8; i <= last; i++) {
    const t =
      i <= 0
        ? at + i * 0.216
        : i <= intervals
          ? lerp(at, throwAt, i / intervals)
          : (throwAt ?? at) + (i - intervals) * 0.225
    const side = i % 2 ? -first : first
    const frame = sample(t)
    const { hips, pelvis, heading, speed, low, outfield } = frame
    const run = ease(speed, 1.25, 6.5)
    // A rotating, crouching player can shift faster than his root.
    // Widen the stance and spend less time on one leg in that case.
    const before = sample(t - 0.09),
      after = sample(t + 0.09)
    const sideSpeed = (f) => Math.abs(f.pelvis.clone().sub(pelvis).dot(across(f.hips))) / 0.09
    const lateral = Math.max(sideSpeed(before), sideSpeed(after))
    const rate = Math.abs(Math.sin(before.hips - after.hips)) / 0.18
    const span = after.pelvis.sub(before.pelvis).setZ(0)
    const support = clamp(
      Math.min(
        0.54 / Math.max(1, span.length() / 0.18),
        0.283 / Math.max(1, lateral),
        0.806 / Math.max(1, rate),
      ),
      0.062,
      0.233,
    )
    const land = t - support / 2
    let off = t + support / 2
    const width =
      lerp(0.204, 0.128, run) +
      0.116 * low +
      0.122 * ease(lateral, 0.32, 2.7) +
      0.049 * ease(rate, 1.5, 5.1)
    const ankle = point(pelvis, hips, side * width, side * 0.054 * (1 - run) + 0.248 * low, 0).setZ(
      0.092,
    )
    const toe = heading + side * (0.166 + 0.375 * low)
    if (intervals && i === intervals && event.target) {
      const aim = angle(event.target)
      const brace = point(pelvis, aim, side * 0.17, outfield ? 0.368 : 0.318, 0).setZ(0.092)
      ankle.lerp(brace, 1 - ease(speed, 0.55, 3.4))
      off += 0.067 * (1 - run) * (1 - ease(lateral, 0.34, 1.7))
    }
    steps[side > 0 ? 1 : 0].push({ ankle, toe, land, off, run, low })
  }
  return steps
}

export function pickupSteps(event, t, sample) {
  if (
    !event ||
    event.diving ||
    event.riseAt ||
    event.bag ||
    event.reachOnly ||
    event.touches?.length ||
    !(event.height <= 0.45) ||
    t < event.at - 1.24
  )
    return
  if (!pickups.has(event)) pickups.set(event, plan(event, sample))
  const steps = pickups.get(event)
  return {
    weight: ease(t - event.at, -1.24, -0.91),
    foot(side, pelvis, hips) {
      const list = steps[side > 0 ? 1 : 0]
      const i = Math.max(
        0,
        list.findLastIndex((s) => t >= s.land),
      )
      const a = list[i],
        b = list[i + 1]
      if (!b || t <= a.off) return { ankle: a.ankle, toe: a.toe, heel: 0 }
      const u = clamp((t - a.off) / (b.land - a.off), 0, 1)
      const travel = ease(u, 0, 1)
      const run = lerp(a.run, b.run, travel)
      const low = Math.max(lerp(a.low, b.low, travel), 1 - ease(pelvis.z, 0.545, 0.763))
      const distance = a.ankle.distanceTo(b.ankle)
      const shift = ease(distance, 0, 0.226)
      const lift = Math.sin(Math.PI * u)
      const recovery = Math.sin(Math.PI * (u + 0.135 * lift)) ** 2
      const ankle = a.ankle.clone().lerp(b.ankle, travel)
      // Swing by the outside of the hip, not straight between two
      // footprints that may be on opposite sides of a turn.
      const sweep = point(
        pelvis,
        hips,
        side * (0.212 + low * 0.156),
        -(0.19 + 0.177 * run) * Math.cos(Math.PI * u) + low * 0.213,
        0,
      ).setZ(0.092)
      ankle.lerp(sweep, ease(u, 0, 0.25) * (1 - ease(u, 0.75, 1)) * shift)
      ankle.z += (0.111 + 0.245 * run) * (1 - 0.795 * low) * recovery * shift
      const toe = turn(a.toe, b.toe, travel)
      const heel = (0.365 + 0.73 * run) * recovery * shift * (1 - 0.67 * low)
      return { ankle, toe, heel }
    },
  }
}
