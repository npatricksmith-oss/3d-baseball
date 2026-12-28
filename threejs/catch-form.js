import { Vector3 } from 'three'
import { across, angle, clamp, ease, forward, lerp, turn } from './motion.js'
import { poseAt } from './tracks.js'
import { profile } from './profiles.js'

// How a fielder takes the ball. Every threshold is here, in metres,
// metres per second and degrees. Heights are for a player of average
// size and scale with his own.
export const CATCH = {
  waist: 0.95, // at or above: fingers up. Below: fingers down.
  chest: 1.25, // a basket catch is only ever between the waist and here
  overhead: 2.1, // above this he reaches with the glove alone
  shoulderWidth: 0.22, // still this far off the middle of his chest after his last step across: one hand
  acrossSpeed: 4, // moving across or back faster than this: one hand
  stretch: 1.1, // a catch this far off the bag is a one-handed stretch
  shoulderSpeed: 5.5, // near a full sprint, for over the shoulder
  shoulderAngle: 35, // and within this many degrees of straight away
  deadBall: 2.5, // a ball rolling slower than this is picked up on the way he is going
  basketSpeed: 4, // on the run, for a basket catch
  basketFall: 35, // and the ball dropping at least this steeply
  openRun: 50, // most his body stays turned along a run at the catch
  openReach: 40, // most he turns toward a ball wide of his shoulders
  backhand: 0.42, // how far out on his throwing side a backhand catch is
  lineUp: 0.55, // most his last steps carry him sideways to get behind it
  easyFly: 1.2, // an outfielder takes a fly at or above this with the glove alone
  runningFly: 3.5, // and one below it when he runs at least this fast
  behind: 0.08, // the ball comes in this far to the glove side of the middle of his chest
  beside: 0.14, // a fly for the glove alone: this far, beside his head and not in front of his face
  shoulders: [1.45, 1.75], // from here up a ball is over his shoulders
}
// Most outfielders do. One in four still brings the other hand up beside it.
const gloveAlone = (actor) => (actor.id & 127) >= 7 && (actor.playerId ?? actor.id) % 4 !== 3

const deg = Math.PI / 180

// Work out one catch from the recorded flight and route up to that
// moment. `from` is the direction the ball came from, on the ground.
export function catchForm(event) {
  const { actor, at, point, incoming } = event
  const flat = incoming.clone().setZ(0)
  // A ball dropping straight down, or one that has stopped, has no
  // direction of its own. Face the plate, where a batted ball came from.
  const root = poseAt(actor.track, at).position
  const rolling = flat.length() / 0.12
  // One that popped off his own glove says nothing of where the fly came from.
  const from = event.flight ?? angle(rolling > 0.5 ? flat : root.clone().negate())
  const velocity = root.clone().sub(poseAt(actor.track, at - 0.2).position).divideScalar(0.2).setZ(0)
  const speed = velocity.length()
  const away = -velocity.dot(forward(from))
  const sideways = velocity.dot(across(from))
  const offset = point.clone().sub(root).setZ(0)
  const side = offset.dot(across(from))
  const height = event.height / profile(actor).stature
  const fall = Math.atan2(incoming.z, flat.length()) / deg
  const fingers = height >= CATCH.waist ? 1 : -1

  const special = event.diving || event.riseAt != null
  const overShoulder = !special && !event.bag && !!event.caughtInAir &&
    speed >= CATCH.shoulderSpeed && away >= speed * Math.cos(CATCH.shoulderAngle * deg) && fingers > 0
  const basket = !special && !overShoulder && !event.bag && !!event.caughtInAir &&
    speed >= CATCH.basketSpeed && away <= 0 && fall >= CATCH.basketFall &&
    height >= CATCH.waist && height < CATCH.chest
  // Running down a ball that is rolling away or has died, he gets to it
  // from behind and scoops it on the way by.
  const chase = !special && !event.bag && !event.caughtInAir && fingers < 0 && speed > 1 &&
    (away > CATCH.acrossSpeed || rolling < CATCH.deadBall)
  const square = Math.abs(sideways) <= CATCH.acrossSpeed && away <= CATCH.acrossSpeed
  const twoHands = !special && !overShoulder && !basket && !chase && square &&
    offCentre(event, side) <= CATCH.shoulderWidth && height <= CATCH.overhead &&
    !event.tags?.length && !(event.stretchDistance > CATCH.stretch)
  const easy = twoHands && !!event.caughtInAir &&
    (height >= CATCH.easyFly || speed >= CATCH.runningFly) && gloveAlone(actor)
  const kind = special ? 'dive' : overShoulder ? 'shoulder' : basket ? 'basket' : chase ? 'chase' : twoHands && !easy ? 'two' : 'one'
  // A grounder he runs across to on his throwing side he takes backhand, out
  // beyond that foot. See MOTION-REFERENCES.md.
  const backhand = kind === 'one' && !event.bag && !event.caughtInAir && fingers < 0
    ? ease(sideways * (event.throwingSide ?? 1), 2.8, 4) * (1 - ease(Math.abs(away), 2.2, 3.4)) : 0
  return { kind, backhand, from, speed, away, sideways, side, offset, height, fall,
    fingers: basket ? -1 : fingers, facing: bodyFacing(event, kind, { from, velocity, speed, side, offset, sideways, away }) }
}

function bodyFacing(event, kind, { from, velocity, speed, side, offset, sideways, away }) {
  // A dive goes to the ball, wherever it is from him.
  if (event.diving) return offset.length() > 0.17 ? angle(offset) : from
  if (kind === 'shoulder' || kind === 'chase') return angle(velocity)
  if (event.bag) {
    // Reach from the bag along the line to the ball. The direction of
    // a ball right over the bag says nothing about where it came from.
    const line = offset.length() > 0.17 ? turn(0, angle(offset) - from, 1) : 0
    return from + line * ease(event.stretchDistance, 0.5, CATCH.stretch)
  }
  // Square to the ball, unless he is still running across its path or
  // has to reach out to one side.
  const crossing = Math.hypot(sideways, Math.max(0, away))
  const run = speed > 0.1 ? turn(0, angle(velocity) - from, 1) : 0
  const open = clamp(run, -CATCH.openRun * deg, CATCH.openRun * deg) * ease(crossing, 2, 5.5)
  const reach = Math.sign(side) * CATCH.openReach * deg * ease(Math.abs(side), 0.5, 1.1)
  return from + clamp(open + reach, -CATCH.openRun * deg, CATCH.openRun * deg)
}

// How far he steps across for a ball this wide, and what is left over.
const stepAcross = (wide) => CATCH.lineUp * Math.tanh(wide / CATCH.lineUp)
function offCentre(event, side) {
  const wide = side + 0.08 * (event.throwingSide ?? 1)
  if (event.bag) return Math.abs(side)
  // The bare hand is on that side already, so it can come along farther.
  const left = wide - stepAcross(wide)
  return Math.abs(left) * (left * (event.throwingSide ?? 1) > 0 ? 0.65 : 1)
}

// The recorded route ends near the ball, not always behind it. Step
// across so the ball comes in just to the glove side of his chest.
export function lineUp(event) {
  const { form, throwingSide = 1 } = event
  if (!form || form.kind === 'dive' || event.bag || event.reachOnly || event.receive || event.tags?.length)
    return null
  const out = across(form.facing)
  const wide = form.offset.dot(out) + gloveSide(event) * throwingSide
  const back = form.backhand ?? 0
  return out.multiplyScalar(lerp(stepAcross(wide), wide - (CATCH.backhand + 0.08) * throwingSide, back))
}

// How far to the glove side of the middle of his chest he wants the ball.
export function gloveSide(event) {
  const { form } = event
  const alone = form.kind === 'one' && event.caughtInAir && form.fingers > 0 && !form.backhand
  return lerp(CATCH.behind, CATCH.beside, alone ? ease(form.height, ...CATCH.shoulders) : 0)
}

// How much of that step he has taken, `dt` seconds after the catch.
export const stepToBall = (dt) => ease(dt, -0.82, -0.08) * (1 - ease(dt, 0.08, 0.62))

// When he has reached the spot. A fielder waiting under a fly turns to
// the ball as he pulls up, not in the last second before the catch.
export function arrival(event) {
  const { track } = event.actor
  const spot = poseAt(track, event.at).position
  for (let t = event.at; t > track[0][0]; t -= 0.05)
    if (poseAt(track, t).position.distanceTo(spot) > 1) return t
  return track[0][0]
}

export function setForm(event) {
  event.form = catchForm(event)
  event.form.arrive = arrival(event)
  event.facing = forward(event.form.facing)
}

// How far the ball is round from where his body points. On the run the
// chest comes part of the way back to it and the head the rest. For a
// ball from behind he looks back over the shoulder it is coming past.
export function lookBack(event) {
  const { form, throwingSide = 1 } = event
  if (!form || form.kind === 'dive' || event.bag || event.reachOnly || event.receive || event.tags?.length)
    return { chest: 0, head: 0 }
  const body = form.facing
  let round = turn(0, form.from - body, 1)
  if (form.kind === 'shoulder' || form.kind === 'chase') {
    const over = form.offset.dot(across(body))
    round = Math.abs(round) * (Math.abs(over) > 0.12 ? Math.sign(over) : -throwingSide)
  }
  const chest = form.kind === 'chase' ? 0 : clamp(0.45 * round, -0.38, 0.38)
  return { chest, head: form.kind === 'chase' ? 0 : clamp(round, -1.2, 1.2) }
}

// The empty hand beside the pocket, thumb to thumb. On a ground ball
// it waits over the top to trap the ball.
export function coverHand(pocket, chest, side, low) {
  return pocket.clone()
    .addScaledVector(across(chest), side * 0.135 * (1 - low))
    .addScaledVector(forward(chest), -0.045)
    .add(new Vector3(0, 0, -0.02 * (1 - low) + 0.155 * low))
}
