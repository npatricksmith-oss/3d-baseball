// Pick a single opening for a transfer. Following the instantaneous
// bearing of the ball flips the web when the hand passes the wrist.
// Work from the recorded motion so a seek gives the same opening.
import { Vector3 } from 'three'
import { shoulderCap, solveArm } from './arms.js'
import { canGather, gathersToss } from './exchange.js'
import { PART } from './easy-throw.js'
import { ease } from './axes.js'
import { profile } from './profiles.js'

const transfers = new WeakMap()
const poses = new WeakMap()
const pending = new WeakMap()
const edgeRoll = new Vector3(0.48, 0, -Math.sqrt(1 - 0.48 ** 2))
const up = new Vector3(0, 1, 0)
const cuff = new Vector3(0.076, 0, -0.068)

// Reuse the fit across both detail levels. These probe poses never
// drive the hands or the ball.
export function trackTransfer(glove, event, t, sample) {
  if (glove?.exchange > 0.26) poses.set(glove, { event, t, sample })
}

function* withdrawal(event, start, sample) {
  const points = []
  const size = profile(event.actor).stature
  let wrist
  function probe(t, record) {
    const pose = sample(t)
    const i = pose.gloveArm
    const arm = pose.arms[i], hand = pose.arms[1 - i]
    const distance = hand.hand.distanceTo(arm.hand)
    if (distance < 0.31 || t === start) {
      solveArm(arm, shoulderCap(pose, arm), i ? 1 : -1, size, pose.glove)
      const inverse = pose.glove.frame.clone().invert()
      const local = (p) => {
        const v = p.clone().sub(arm.hand).applyMatrix4(inverse)
        if (i) v.y *= -1
        return v
      }
      if (t === start) {
        solveArm(hand, shoulderCap(pose, hand), i ? -1 : 1, size)
        wrist = local(hand.wrist)
      }
      const point = local(hand.hand)
      if (record && distance > 0.006) points.push({ t, distance, point })
      return { point, distance }
    }
    return { distance }
  }

  const span = event.throwAt - start
  const position = event.actor.id & 127
  const returning = position === 1 && span >= 0.7 && event.kind === 'easy'
  // Test the direction halfway through the bare hand's 100 ms reach
  // in tags.js. When the ball heads out through the mouth, only the
  // local leather needs to flex. On a slow return from the mound the
  // throwing arm can double back across the body as the pitcher sets.
  if (span > 0.1) {
    const { point } = probe(start + 0.048)
    yield
    const clear = point && point.x + 3 * point.y ** 2 + 2 * Math.max(0, point.z) ** 2 < -0.004
    if (clear) {
      if (position !== 1 || span < 0.7) return null
      const late = probe(start + 0.54 * span)
      yield
      if (!late.point || late.point.x < -0.04) {
        if (!returning) return null
        const apart = probe(event.throwAt + PART[0] - 0.035)
        yield
        if (!apart.point || apart.point.x < -0.04) return null
      }
    }
  }
  // A pitcher can bring the hands back together as he sets. Resolve
  // the exit and the turn into the throw at a finer cadence than the
  // intervening hold, skipping ahead when the hands are well apart.
  if (returning) {
    const turn = event.throwAt + PART[0] - 0.12
    for (let t = start; t < event.throwAt + PART[1];) {
      const { distance } = probe(t, true)
      yield
      if (t < start + 0.085) t += 0.04
      else if (t >= turn) t += 0.03
      else t = Math.min(turn, t + (distance < 0.19 ? 0.08 : 0.25))
    }
    return { points, wrist, width: 0.095 }
  }
  // A rushed throw across the heel needs a fixed turn fitted to the
  // whole close pass. End a quick feed once the hand is out of reach.
  for (let t = start; t < event.throwAt;) {
    const { distance } = probe(t, true)
    yield
    if (distance > 0.31 && (event.bag || position === 2 || span < 0.5)) break
    t += distance > 0.37 ? 0.04 : distance > 0.21 ? 0.02 : 0.008
  }
  return { points, wrist }
}

// Approximate the open pocket by its shallow bowl and rounded edge.
// Prefer a small turn that clears the whole exit and faces the bare
// fingers. Stay within a comfortable wrist roll unless the ball would
// strike the heel. The fit only runs once per transfer.
function fit(points, wrist, diagonal) {
  let best = { cost: Infinity }
  const p = new Vector3()
  for (let i = -20; i <= 20; i++) {
    const turn = i * 0.15
    const reach = wrist.clone().applyAxisAngle(diagonal, -turn)
    const strain = 0.008 * i * i + Math.max(0, Math.abs(i) - 14) ** 2 + 15 * Math.max(0, reach.x + 0.05)
    for (const tilt of [0, 0.17, 0.46, -0.18]) {
      const effort = strain + 1.6 * tilt ** 2
      if (effort >= best.cost) continue
      let pressure = 0
      for (const { point, distance } of points) {
        if (distance < 0.007) continue
        p.copy(point).applyAxisAngle(diagonal, -turn).sub(cuff).applyAxisAngle(up, -tilt).add(cuff)
        const { x, y, z } = p
        const gap = -x - 2.6 * y * y - 1.8 * Math.max(z, 0) ** 2
        const edge = Math.max(Math.abs(y) - 0.13, z - 0.16, -z - 0.096, 0)
        const need = Math.abs(y) > 0.15 || z > 0.18 || z < -0.11
          ? 0.039 - Math.hypot(Math.max(gap + 0.038, 0), edge)
          : 0.001 - gap
        pressure = Math.max(pressure, need)
        if (effort + 1000 * pressure >= best.cost) break
      }
      const cost = effort + 1000 * pressure
      if (cost < best.cost) best = { cost, turn, tilt, pressure }
    }
  }
  return best
}

function* plan(event, start, sample) {
  if (start == null) {
    start = sample(event.at).glove.exchangeAt
    yield
  }
  const path = yield* withdrawal(event, start, sample)
  if (!path) return null
  const { points, wrist, width = 0.024 } = path
  let diagonal = cuff.clone().normalize()
  let choice = fit(points, wrist, diagonal)
  // A throw across the body can take the ball back under the heel.
  // Only then allow the roll to move from the wrist to its outer edge.
  if (choice.pressure > 0.002) {
    diagonal = edgeRoll
    choice = fit(points, wrist, diagonal)
  }
  const { turn, tilt, pressure } = choice
  // Let the edge give as the ball brushes past it. Ease the pressure
  // over adjacent frames instead of popping back on the next sample.
  const allowance = Math.min((event.actor.id & 127) === 2 ? 0.034 : 0.051, pressure + 0.012)
  for (const row of points) {
    const { x, y, z } = row.point.applyAxisAngle(diagonal, -turn).sub(cuff).applyAxisAngle(up, -tilt).add(cuff)
    const give = x + 4 * y * y + 2 * Math.max(0, z) ** 2 + 0.014 * ease(-z, 0.04, 0.08)
    const near = 1 - ease(row.distance, 0.21, 0.29)
    row.lift = 0.034 * ease(pressure, 0.003, 0.027) * ease(-z, 0.038, 0.082) * ease(give, -0.01, 0.015) * near
    // The raised heel and the scoop at first base stand proud of the palm.
    const scoop = (event.actor.id & 127) === 3 ? 0.018 * ease(Math.abs(y), 0.04, 0.08) : 0
    const pad = 0.008 * ease(-z, 0.055, 0.088) + scoop
    row.flex = Math.min(allowance + pad, Math.max(0, give + pad)) * (1 - ease(Math.abs(y), 0.085, 0.14)) * near
  }
  const settle = Math.min((points.at(-1)?.t ?? start) + width, event.throwAt - 0.105)
  return { turn, tilt, points, settle, diagonal, width }
}

// Spread the probe poses over the flight. A seek straight to the throw
// finishes the very same sequence immediately, even halfway through a fit.
function advance(event, start, sample, deadline) {
  if (!pending.has(event)) pending.set(event, plan(event, start, sample))
  const work = pending.get(event)
  do {
    const { done, value } = work.next()
    if (done) {
      pending.delete(event)
      transfers.set(event, value)
      break
    }
  } while (!deadline || performance.now() < deadline)
}

// Both gathers already guide the bare hand out through the mouth.
function straight(event) {
  return canGather(event) || gathersToss(event)
}

export function prepareOpening(event, sample) {
  if (transfers.has(event) || straight(event)) return false
  advance(event, null, sample, performance.now() + 0.9)
  return true
}

export function openForTransfer(mesh, pose) {
  const { glove } = pose
  mesh.position.set(0, 0, 0)
  mesh.quaternion.identity()
  const frame = poses.get(glove)
  if (!frame) return 0
  const { event, t, sample } = frame
  if (!straight(event) && !transfers.has(event)) advance(event, glove.exchangeAt, sample)
  const opening = transfers.get(event)
  const settle = opening?.settle ??
    Math.min(event.throwAt - 0.105, Math.max(glove.exchangeAt + 0.12, event.throwAt - 0.25))
  const open = ease(glove.exchange, 0.26, 0.975) * (1 - ease(t, settle, settle + 0.105))
  if (!open) return 0
  const give = open * ease(glove.exchange, 0.98, 1.06)
  if (!opening) {
    // The ball follows this hand. Flex away from it in pocket space
    // without turning the web or looking up any other frame.
    const hand = pose.arms[1 - pose.gloveArm].hand
    const local = hand.clone().sub(pose.arms[pose.gloveArm].hand).applyMatrix4(glove.frame.clone().invert())
    const { x, y, z } = local
    const rim = 0.012 * ease(Math.abs(y), 0.04, 0.1)
    const flex = Math.min(0.042, Math.max(0, x + 3 * y * y + 2 * Math.max(0, z) ** 2 + 0.005 + rim))
    mesh.translateX(flex * give * (1 - ease(local.length(), 0.13, 0.22)))
    return open
  }
  const { turn, tilt, points, diagonal } = opening
  const tip = tilt * open * ease(glove.exchange, 0.9, 1.16)
  mesh.quaternion.setFromAxisAngle(diagonal, turn * open)
  mesh.position.copy(cuff).applyAxisAngle(up, tip).negate().add(cuff).applyQuaternion(mesh.quaternion)
  mesh.rotateY(tip)
  let flex = 0, lift = 0
  for (const row of points) {
    const pulse = 1 - ease(Math.abs(t - row.t), 0.01, 0.031 + opening.width)
    flex = Math.max(flex, row.flex * pulse)
    lift = Math.max(lift, row.lift * pulse)
  }
  mesh.translateZ(lift * give)
  mesh.translateX(flex * give)
  return open
}
