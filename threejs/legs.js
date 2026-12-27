import { Vector3 } from 'three'
import { across, angle, clamp, ease, forward, turn } from './axes.js'

// Half the distance between the centres of the hip joints, in metres.
export const HIP_HALF = 0.092

// Radians in replay space. At a full squat the knee approaches 145°.
// A small bend at extension prevents the straight-leg singularity.
const maxBend = (145 * Math.PI) / 180
const maxSide = Math.sin((32 * Math.PI) / 180)

// Two equal links meet on the circle about the hip-to-ankle axis.
// Choose its forward point using the transverse toe axis. Projecting
// a fixed forward vector instead reverses the bend when a heel kicks up.
function kneeAt(hip, ankle, toe, length, opening) {
  const axis = ankle.clone().sub(hip)
  const half = axis.length() * 0.5
  const pole = across(toe + opening).cross(axis)
  if (pole.lengthSq() < 1e-10) pole.copy(forward(toe + opening))
  const flex = length * length - half * half
  const reach = Math.sqrt(0.5 * (flex + Math.hypot(flex, 0.0045)) + 0.0004)
  const bend = Math.min(reach, half * Math.tan(maxBend / 2))
  return hip.clone().lerp(ankle, 0.5).addScaledVector(pole.normalize(), bend)
}

// Envelope of the rear studs, front studs, bevel and toe cap.
export function soleHeight(heel) {
  const c = Math.cos(heel),
    s = Math.sin(heel)
  return Math.max(
    0.09 * c - 0.082 * s,
    0.092 * c - 0.056 * s,
    0.092 * c + 0.13 * s,
    0.083 * c + 0.142 * s,
    0.072 * c + 0.158 * s,
    0.055 * c + 0.181 * s,
    0.047 * c + 0.19 * s,
    0.035 * c + 0.203 * s,
  )
}

export function studShift(angle) {
  return (angle < 0 ? -0.056 : 0.13) * (1 - Math.cos(angle)) + 0.092 * Math.sin(angle)
}

function limitFlex(leg, shin, tilt) {
  const flex = tilt - leg.heel
  if (flex > 0.715) {
    shin.applyAxisAngle(across(leg.toe), Math.min(0.055, flex - 0.715))
    leg.knee.copy(leg.ankle).add(shin)
  }
}

// The bag contact was measured on the solved cleat. Keep its pitch
// and bank fixed so a second roll cannot move the supporting stud.
export function liftLeg(leg, rise) {
  const { hip, ankle, toe, length, opening } = leg
  ankle.z += rise
  leg.knee = kneeAt(hip, ankle, toe, length, opening)
  const shin = leg.knee.clone().sub(ankle)
  limitFlex(leg, shin, Math.atan2(shin.dot(forward(toe)), shin.z))
}

// A leg is as long as it is. Where the ankle is asked to be farther from
// the hip than the leg can reach, bring it back along the line to the
// hip. A foot left behind then comes up off the ground and trails,
// and a foot reaching ahead waits for the hips, rather than the thigh
// and shin being drawn longer than they are. The knee solver already
// allows 1.5%. A walk lands on a straight leg a little ahead of its
// reach and keeps that print, so `slack` lets it have 5%.
export function withinReach(hip, ankle, length, share = 1, slack = 0) {
  const span = ankle.clone().sub(hip)
  const over = (span.length() - (2.015 + 0.085 * slack) * length) * share
  if (over > 0) ankle.addScaledVector(span.normalize(), -over)
  return Math.max(0, over)
}

// A leg in the air that gets near its full length does so more and more slowly. The
// knee would otherwise open or fold by half a turn in one picture there.
export function trails(hip, ankle, length, share = 1) {
  const span = ankle.clone().sub(hip)
  const [from, most] = [1.7 * length, 1.99 * length]
  const over = span.length() - from
  if (over <= 0) return
  const kept = from + (most - from) * Math.tanh(over / (most - from))
  ankle.addScaledVector(span.normalize(), (kept - from - over) * share)
}

// A planted foot cannot come to the hips, so the hips have to go to it.
// Returns how far they must move over their feet, down and along the
// ground, for each leg to reach its own shoe. `lift` is how much higher
// than its print a shoe on a bag is drawn, and `grip` how firmly he still
// stands on it. A shoe in the air asks for nothing: it is brought in by
// `withinReach` instead. In between it asks for only part of the way, and for less
// and less, or hips held far back would jump as the shoe leaves the ground.
// `slack` is how far the roll of the shoe onto its edge brings the ankle to him.
const LET_GO = 0.12
export function overFeet(legs) {
  const shift = new Vector3()
  for (let i = 0; i < 8; i++) {
    let far = 0
    for (const { hip, print, pitch, length, lift = 0, grip = 1, slack = 0 } of legs) {
      const held = grip * (1 - airborne(print, pitch))
      if (!held) continue
      const span = print.clone().sub(hip).sub(shift)
      span.z += lift
      const over = span.length() - 2.015 * length - slack - LET_GO * (1 - held) * (1 + (1 - held) ** 3 / held)
      if (over <= 0) continue
      far = Math.max(far, over)
      shift.addScaledVector(span.normalize(), over)
    }
    if (far < 1e-4) break
  }
  return shift
}

// How far a shoe has left the ground: 0 on it, 1 once it is swinging.
export const airborne = (ankle, heel) => ease(ankle.z - soleHeight(heel), 0.02, 0.06)

export function solveLeg(leg, ground = 0) {
  const { hip, ankle, toe, length, opening } = leg
  const ahead = forward(toe)
  // Start from the original print on both dirt and a raised base.
  const initial = leg.pitch
  const start = leg.print
  ankle.copy(start)
  ankle.z += ground
  leg.heel = initial
  const roll = 1 - ease(ankle.z - ground - soleHeight(initial), 0.008, 0.144)
  for (let i = 0; i < 5; i++) {
    leg.knee = kneeAt(hip, ankle, toe, length, opening)
    const shin = leg.knee.clone().sub(ankle)
    const tilt = Math.atan2(shin.dot(ahead), shin.z)
    // Allow a few degrees at the knee to keep a flat support. Beyond
    // this, rock the cleat about the studs, then refit the knee.
    const angle = clamp(initial, tilt - (0.46 + 0.31 * roll), tilt + 0.995)
    if (Math.abs(angle - leg.heel) < 1e-6 || i === 4) {
      limitFlex(leg, shin, tilt)
      break
    }
    leg.heel = angle
    ankle.copy(start).addScaledVector(ahead, (studShift(angle) - studShift(initial)) * roll)
    // A swinging shoe keeps its whole sole leg.clear above the dirt,
    // however far the solver has to pitch the toe down.
    ankle.z = ground + Math.max(start.z, soleHeight(angle) + (leg.clear ?? 0))
  }
  // When the legs split, transfer the weight to the inside edge of
  // the cleat. Rotate about the studs, not about the ankle centre.
  const shin = leg.knee.clone().sub(ankle).normalize()
  const transverse = across(toe)
  const lateral = shin.dot(transverse)
  leg.bank = 0
  if (Math.abs(lateral) > maxSide) {
    const rise = shin.z * Math.cos(leg.heel) + shin.dot(ahead) * Math.sin(leg.heel)
    const limit = Math.asin(maxSide / Math.hypot(rise, lateral))
    const bank = clamp(Math.sign(lateral) * limit - Math.atan2(lateral, rise), -0.31, 0.31)
    leg.bank = bank
    const shift = 0.042 * Math.sign(bank) * (Math.cos(bank) - 1) - 0.092 * Math.sin(bank)
    ankle.addScaledVector(transverse, shift * roll)
    // The edge of the drawn shoe, to within some millimetres for each roll and pitch.
    const edge = 0.038 + 0.006 * ease(leg.heel, 0.1, 0.6)
    ankle.z = Math.max(ankle.z, ground + soleHeight(leg.heel) * Math.cos(bank) + edge * Math.abs(Math.sin(bank)))
    leg.knee = kneeAt(hip, ankle, toe, length, opening)
    // Rolling the shoe moves the knee, so check the ankle's bend again.
    const rolled = leg.knee.clone().sub(ankle)
    limitFlex(leg, rolled, Math.atan2(rolled.dot(ahead), rolled.z))
  }
  if (leg.under) outFromUnder(leg)
  return leg
}

// The toe of a shoe in the air points no farther from the way of its knee than an ankle
// and a hip let it. `share` is how much of it that is.
const TOE_OFF_KNEE = 0.4
export function toeWithKnee(leg, share) {
  // Across the plane that the thigh and the shin bend in.
  const hinge = leg.knee.clone().sub(leg.hip).cross(leg.ankle.clone().sub(leg.knee)).divideScalar(leg.length ** 2)
  const way = new Vector3(hinge.y, -hinge.x, 0)
  const off = turn(0, leg.toe - angle(way), 1)
  leg.toe += (clamp(off, -TOE_OFF_KNEE, TOE_OFF_KNEE) - off) * share * ease(way.length(), 0.05, 0.15)
}

// The other end of `withinReach`: a knee bends only so far. Hips that sink
// low over a back foot whose heel comes up would have the thigh and shin
// drawn shorter than they are, so that foot goes out along the ground.
// Only a leg marked `under` does this: one in a long tag.
function outFromUnder(leg) {
  const { hip, ankle, toe, length, opening } = leg
  const least = 2.03 * length * Math.cos(maxBend / 2)
  const span = ankle.clone().sub(hip)
  const flat = Math.hypot(span.x, span.y)
  if (span.length() >= least || flat < 1e-3) return
  const out = Math.sqrt(least * least - span.z * span.z) / flat
  ankle.x = hip.x + span.x * out
  ankle.y = hip.y + span.y * out
  leg.knee = kneeAt(hip, ankle, toe, length, opening)
}

// How far a shoe turns from the hips, rad.
export const TOE_TURN = 1.28

export function legTarget(hip, ankle, toe, heel, hips, length, opening, clear = 0, guide = 1) {
  const delta = turn(hips, toe, 1) - hips
  if (Math.abs(delta) > TOE_TURN) toe = hips + clamp(delta, -TOE_TURN, TOE_TURN)
  const hipSide = across(hips)
  // Guide the knee back under the hip on a cross-step. A fixed out-toed
  // pole can put a raised thigh almost parallel to the belt.
  const thigh = kneeAt(hip, ankle, toe, length, opening).sub(hip).normalize()
  const lateral = thigh.dot(hipSide)
  const bias = ease(Math.abs(lateral), 0.763, 0.97) * Math.sign(lateral)
  // `guide` fades the toe's share of it for a step that is already turning
  // the shoe round. Coming on in mid-air it spun the foot too fast.
  if (bias) {
    toe -= bias * 0.379 * guide
    opening -= bias * 0.21
  }
  if (clear) ankle.z = Math.max(ankle.z, soleHeight(heel) + clear)
  return solveLeg({ hip, ankle, toe, pitch: heel, print: ankle.clone(), length, opening, clear })
}
