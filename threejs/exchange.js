import { Vector3 } from 'three'
import { PART as APART, softness } from './easy-throw.js'
import { flips } from './flip-throw.js'
import { backCurve } from './spine.js'
import { jumps } from './jump-throw.js'
import { across, angle, clamp, ease, joint, lerp, point, turn } from './motion.js'
import { profile } from './profiles.js'

// An infielder who takes the ball to a base himself and throws it on from there. He runs with
// both hands on it at his chest, and they part only as his foot comes to the base. Read frame
// by frame from film: see MOTION-REFERENCES.md.
export function takesItHimself(event) {
  const role = event.actor.id & 127
  return role > 2 && role < 7 && Boolean(event.target) && event.touches?.length > 0 && !event.bag && !event.tags?.length &&
    !event.receive && !event.diving && !event.riseAt && !event.reachOnly && event.throwAt - event.at >= 0.6 &&
    event.touches[0].at - event.at > 0.3 && event.touches.at(-1).at < event.throwAt
}

// A clean pickup allows both hands to travel with the chest. A tag,
// dive, force, catcher exchange or rushed feed has a different constraint.
export function canGather(event) {
  if (takesItHimself(event)) return true
  return (event.actor.id & 127) > 2 && event.throwAt - event.at >= 0.42 &&
    event.releaseHeight >= 1.25 && !!event.target && !event.receive && !event.diving && !event.riseAt &&
    !event.bag && !event.tags?.length && !event.touches?.length
}

// Keep the bend outside the shirt as the hand moves across the body.
// Rebuild the pole from this frame so seeking never depends on the last elbow.
function guide(arm, target, weight, chest, side, length, own = 0, bent = 0) {
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  const outside = point(new Vector3(), chest, side * 0.74, -0.47 + 0.97 * bent, -0.81 + 0.55 * bent).normalize()
  pole.lerp(outside, weight * (1 - own))
  arm.hand.lerp(target, weight)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, length)
}

// With time to gather before a toss, bring the ball up in front of
// the ribs as the fielder straightens. On a backhand his shoulders can
// still be below his belt, so the chest frame also follows his lean.
export function gathersToss(event) {
  return event.height < 0.35 && flips(event) && event.throwAt - event.at >= 0.5 &&
    !event.bag && !event.tags?.length && !event.touches?.length &&
    !event.receive && !event.diving && !event.riseAt
}

export function gatherToss(pose, event, t) {
  const meet = pose.glove.exchangeAt
  const leave = Math.max(meet + 0.025, event.throwAt - 0.44)
  const end = Math.max(meet + 0.13, event.throwAt - 0.28)
  const lift = ease(t, event.at + 0.032, Math.min(event.at + 0.17, meet - 0.02))
  const weight = lift * (1 - ease(t, leave, end))
  if (!weight) return
  const { stature } = profile(event.actor)
  const { point: centre, back, right, up } = backCurve(pose)(0.68)
  const side = pose.gloveArm ? -1 : 1
  const part = ease(t, meet + 0.045, Math.max(leave, meet + 0.19))
  const peel = ease(t, meet, meet + 0.074)
  // On the way up the knees are directly below his shoulders.
  // Carry the pocket past them, then bring it back to his belt.
  const bent = 1 - ease(up.z, 0.1, 0.8)
  const pocket = centre.addScaledVector(back, -0.405 * stature)
    .addScaledVector(up, (0.29 * bent + 0.065 * (1 - lift)) * stature)
    .addScaledVector(right, -side * (0.024 + 0.17 * part) * stature)
  const cover = 0.14 * (1 - ease(t, event.at + 0.08, meet))
  const palm = pocket.clone().addScaledVector(right, side * (cover + 0.074 * peel + 0.235 * part) * stature)
  const mitt = pose.arms[pose.gloveArm]
  const hand = pose.arms[1 - pose.gloveArm]
  guide(mitt, pocket, weight, pose.chest, -side, 0.343 * stature, 0, bent)
  // A running fielder can already be upright with one knee still at
  // the belt. Keep the throwing elbow out over that knee until the
  // hands part. Only the elbow pole changes, never the ball target.
  const knee = Math.max(...pose.legs.map((leg) => leg.knee.z - leg.hip.z)) / stature
  const raised = ease(knee, -0.31, -0.12) * (1 - ease(t, meet + 0.035, meet + 0.105))
  const elbow = lerp(bent, 1, 0.65 * raised)
  guide(hand, palm, weight * ease(t, event.at + 0.025, meet - 0.085), pose.chest, side, 0.343 * stature, 0, elbow)
  pose.glove.turn = lerp(pose.glove.turn ?? 0, 0, weight)
  pose.glove.roll = lerp(pose.glove.roll, 0.19, weight)
  pose.glove.hinge = lerp(pose.glove.hinge, 0.53, weight)
}

// When the hands part in a jump throw, from the release, and where the glove is before
// that: from his neck to the throwing side, ahead and up, by stature.
const PART = [-0.255, -0.18]
const AT_SHOULDER = [0.2, 0.25, -0.05]

export function gatherBall(pose, event, t) {
  const dt = t - event.at
  const span = event.throwAt - event.at
  const side = pose.gloveArm ? -1 : 1
  const mitt = pose.arms[pose.gloveArm]
  const hand = pose.arms[1 - pose.gloveArm]
  const low = 1 - ease(event.height, 0.3, 1.25)
  const outfield = (event.actor.id & 127) >= 7
  const meet = Math.min(span * 0.35, outfield ? 0.34 : 0.285)
  const split = meet + Math.min(0.046, span * 0.055)
  // An infielder who takes it at his throwing-side foot has his own way up with it.
  const own = pose.funnel ?? 0
  const himself = takesItHimself(event)
  const leave = Math.min(span - 0.12, Math.max(split + 0.16, span - (outfield ? 0.34 : himself ? 0.17 : 0.25)))
  // In a jump throw both hands go up to that shoulder, and part as he leaves the ground.
  const leaps = jumps(event)
  const parts = leaps ? ease(dt, span + PART[0], span + PART[1]) : ease(dt, Math.max(split, leave - (himself ? 0.13 : 0.245)), leave)
  const separate = lerp(parts, ease(dt, Math.max(split, span + APART[0]), Math.max(split + 0.1, span + APART[1])), softness(event))
  // Pick up the target before the shoulders finish coming around. Use
  // the same signed turn from the incoming direction through the pivot.
  if (event.facing) {
    const start = angle(event.facing)
    const yaw = turn(start, angle(event.target), 1) - start
    const lead = ease(dt, 0.035, meet + 0.06) * (1 - ease(dt, meet + 0.06, span - 0.035))
    const offset = turn(pose.chest, pose.head, 1) - pose.chest
    const remaining = 1 - ease(dt, Math.max(span - 0.73, 0.05), span - 0.08)
    const aim = clamp(offset + 0.55 * remaining * yaw, -1.08, 1.08)
    // He looks at the ball until it is at his hip.
    pose.head += lead * (aim - offset) * (1 - own * (1 - ease(dt, 0.2, 0.45)))
  }
  // The leather follows the same handoff as the fingers and the ball.
  pose.glove.exchangeAt = event.at + meet
  pose.glove.exchange = dt / meet
  // Close the fingers while they are in the pocket. Keep the grip
  // through separation until the release animation takes it over.
  const grip = ease(dt, meet - Math.min(0.084, 0.33 * meet), meet)
  hand.ballGrip = Math.max(hand.ballGrip ?? 0, grip * (1 - ease(dt, span - 0.12, span)))
  // From a squat over a low throw at a base the hands come in as he rises, over his knees.
  const squats = event.bag ? 1 - ease(event.height, 0.3, 0.7) : 0
  // From over his cap the glove has farther to come down.
  const high = event.caughtInAir && !event.bag ? ease(event.height / profile(event.actor).stature, 1.45, 1.75) : 0
  const gather = ease(dt, 0.012 + 0.05 * squats + 0.04 * high, lerp(Math.min(0.154 + 0.1 * high, meet * (0.72 + 0.2 * high)), meet, squats)) * (1 - separate)
  if (gather > 0) {
    const { stature } = profile(event.actor)
    const rise = ease(dt, 0.035, split + 0.042)
    // On a delayed return, keep the hands together and settle them
    // toward the belt until the stride begins.
    const wait = ease(dt, split, split + 0.24) * ease(leave - split, 0.29, 0.61) * !leaps
    const depth = 0.296 + 0.071 * Math.sin(Math.PI * rise) - 0.048 * wait
    // Bent over a backhand he keeps the glove down under his chest, where the hands meet.
    const hangs = outfield ? 0 : (event.form?.backhand ?? 0) * low * (1 - ease(dt, meet + 0.06, meet + 0.4))
    const height = lerp(-0.135 - 0.448 * low, -0.155 - 0.37 * hangs, rise) - 0.091 * wait
    const pocket = point(pose.neck, pose.chest, side * lerp(-0.094, 0.034, rise),
      (depth - 0.12 * hangs * rise) * stature, height * stature)
    const length = 0.343 * stature
    pocket.lerp(mitt.hand, own)
    if (leaps) {
      // From the ball he brings them to his belt first.
      pocket.z -= 0.2 * stature * rise * (1 - ease(dt, span - 0.4, span - 0.26))
      const [aside, ahead, up] = AT_SHOULDER
      pocket.lerp(point(pose.neck, pose.chest, side * aside * stature, ahead * stature, up * stature), ease(dt, span - 0.41, span - 0.24))
    }
    // Roll the pocket toward the bare wrist before the grip closes.
    const roll = ease(dt, 0.022, 0.78 * meet) * (1 - separate)
    pose.glove.turn = lerp(pose.glove.turn ?? 0, 0, roll)
    pose.glove.roll = lerp(pose.glove.roll, 0.19, roll)
    pose.glove.hinge = lerp(pose.glove.hinge, 0.53, roll)
    guide(mitt, pocket, gather, pose.chest, -side, length, own)
    const cover = ease(dt, 0.03, meet - 0.029)
    const palm = mitt.hand.clone().addScaledVector(across(pose.chest), side * 0.117 * (1 - cover))
    palm.z += 0.085 * (1 - cover)
    // Once the ball belongs to the fingers, peel the web back around
    // the ball radius so the fingertips can clear the leather.
    const peel = ease(dt, meet, split + 0.025) * (1 - separate)
    palm.addScaledVector(across(pose.chest), side * 0.063 * peel)
    // After a backhand that arm is still stretched out behind him, and comes round last.
    const late = event.form?.backhand ?? 0
    const joins = late ? gather * lerp(1, ease(dt, Math.min(0.09, 0.35 * meet), meet), late) : gather
    guide(hand, palm, joins, pose.chest, side, length, own)
    pose.glove.close *= 1 - 0.77 * ease(dt, meet - 0.041, split) * (1 - separate)
    hand.roll = lerp(hand.roll ?? 0, -0.93, gather)
    hand.hinge = lerp(hand.hinge ?? 0, 0.18, gather)
  }
  return dt < meet ? mitt.hand : hand.hand
}
