import { loadStride, phaseLag, spring } from './kinetics.js'
import { carryArm } from './bat-carry.js'
import { HIGH_GRIP, LEANS_OUT, LOW_START, PIVOTS, SITS, SQUARE, feet, goWithBat, pushedOut, slidUp, squared } from './bunt.js'
import { drawnBat } from './bat-look.js'
import { BOTTOM_GRIP, TOP_GRIP } from './grips.js'
import { battingArms } from './bat-arm.js'
import { loading, strideClock, trunkTurn } from './batting-form.js'
import { batReleaseTime, bodyClock, broughtBack, CHECK, CHECK_S, leaves, swingClock } from './bat-drop.js'
import { goesDown } from './field-slide.js'
import { batHold, holdBat } from './bat-hold.js'
import { ARM_DOWN_S, OPEN, batToss, foldArm, heldAt, planToss, tossArm, tossChest, tossHead } from './bat-toss.js'
import { applyHbpBat, hbpInfo, hbpMotion } from './hbp.js'
import { HIP_HALF, legTarget, soleHeight, studShift, withinReach } from './legs.js'
import { Vector3 as V, MathUtils, Quaternion } from 'three'
import { poseAt, batAt } from './tracks.js'
import { BOX_APART, BOX_OPEN, EASY_SWING, SETTLE_BACK, gait, passThigh, runningArm, runningTorso, tipHips, turnLean, shoulderTip } from './gait.js'
import { across, bagDistance, ease, forward, joint, turn as angleMix } from './motion.js'
import { profile } from './profiles.js'
import { between as angleTo } from './crew-look.js'
import { eyesAt, headTurn, NECK } from './eyes.js'

export { joint }

// Between his two hands, from the end of the knob (m).
const HANDS = (BOTTOM_GRIP + TOP_GRIP) / 2
// His chest follows the first of these points on the handle as he reaches, and
// keeps clear of the second.
const REACHED = 0.077
const CLEARED = 0.127
// The longest his back may be drawn, from his hips to his neck, as a share of
// his height. Standing, it is 0.52.
export const LONGEST_BACK = 0.585
const LONGEST_LEG = 0.88 // from hip to ankle, in statures (withinReach in legs.js)

// In-play pitches have two ball knots at the collision. Look for the first rapid knob descent
// in the last 220 ms, excluding the earlier, slower bat waggle.
export function swingTiming(play) {
  const contact = play.ball.find(([t], i) => i && t === play.ball[i - 1][0])?.[0]
  if (contact == null || play.bat.length < 2) return null
  let launch = contact - 0.15
  for (let i = 1; i < play.bat.length; i++) {
    const [t, knob] = play.bat[i],
      [prev, before] = play.bat[i - 1]
    if (t >= contact) break
    if (t > contact - 0.22 && t > prev && (before[2] - knob[2]) / (t - prev) > 0.65) {
      launch = prev
      break
    }
  }
  return { launch, contact, finish: play.bat.at(-1)[0] }
}

// No pitch or bat samples precede release. In the labelled setup only, roll
// the barrel about the hands. At and after the first knot read the reel as-is.
// It leaves the catcher time to call the pitch before a windup (signs.js).
export const setupStart = -3.2

// With men on the pitcher looks in for the sign and then brings his hands and
// front foot to the set. He stops there at the moment the recording marks as
// his full stop, and the runners take their leads only after it (#241). The
// recording starts at that stop, so the picture starts this much earlier.
// Both times are estimates, in seconds. The first is as long as the sign takes
// (signs.js). A recording with no such moment has him stop at OLD_SET.
const LOOK_IN_S = 1.1
// How far he puts his head back from the line of his trunk, in radians.
const HEAD_BACK = 0.85
export const COME_SET_S = 0.65
const OLD_SET = -2.1
export const setTime = (play) => play.deliveryStart ?? OLD_SET

// When the picture of a play starts. With men on that is as the pitcher looks
// in for the sign. With empty bases it is always before he steps back into his
// windup: recordings made before 2026-12-25 start at -1.65 s, in the middle of it.
export function playStart(play) {
  const start = play.deliveryStart ?? setupStart
  const windup = play.pitch?.call !== 'Pickoff' && play.actors.every((a) => a.fielding || a.id === play.batter)
  return windup ? Math.min(start, setupStart) - (shakesOff(play) ? SHAKE_S : 0)
    : setTime(play) - COME_SET_S - LOOK_IN_S
}

// With the bases empty the pitcher now and then shakes his head at the first
// sign, about once in 15 pitches, and the catcher gives another. No source: the
// share is an estimate. The same pitch always has the same answer.
const SHAKE_S = 0.86
export function shakesOff(play) {
  if (play.index == null || play.pitch?.call === 'Pickoff') return false
  const { id, playerId } = play.actors.find((a) => a.fielding && (a.id & 127) === 1) ?? {}
  return (Math.imul((play.index + 1) ^ Math.imul(playerId ?? id ?? 0, 0x2545), 0x9e3779b1) >>> 16) % 15 === 0
}
// A hitter waiting in the box is almost still: the barrel moves a little,
// slowly, and the hands and shoulders stay quiet (Nathan, 2026-12-21).
// WAGGLE scales the stance's bat rhythm and SLOW its speed.
const WAGGLE = 0.3
const SLOW = 0.5
export function swingBat(play, actor, t) {
  if (!play.bat.length || t > play.bat.at(-1)[0]) return null
  const bat = batAt(drawnBat(play), t)
  const begins = Math.min(0, play.bat[0][0])
  if (t >= begins) return bat
  const { stance } = profile(actor)
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const weight = 1 - ease(t, begins - 0.59, begins)
  const rhythm = t * stance.rate * SLOW
  const sway = WAGGLE * weight
  const tip = stance.rake * weight + Math.sin(rhythm) * stance.tip * sway
  const grip = new V(HANDS, 0, 0).applyQuaternion(bat.rotation).add(bat.position)
  // Tilt back over the shoulder, then roll around the hands. The offset
  // between these rhythms gives the barrel an oval path in setup.
  const roll = 0.124 * Math.cos(rhythm) * sway
  bat.rotation.premultiply(new Quaternion().setFromAxisAngle(new V(1, 0, 0), tip))
  bat.rotation.premultiply(new Quaternion().setFromAxisAngle(new V(0, mirror, 0), roll))
  bat.position.copy(grip).sub(new V(HANDS, 0, 0).applyQuaternion(bat.rotation))
  bat.position.x -= mirror * (0.049 * weight + 0.014 * Math.sin(rhythm) * sway)
  bat.position.y += 0.021 * Math.sin(rhythm * 0.5) * sway - 0.036 * weight
  bat.position.z += stance.hands * weight + 0.024 * Math.cos(rhythm * 0.5) * sway
  return bat
}

// Keep the heel of each hand clear of the shoulder and move the head
// out of the path of the barrel. These corrections affect the pose only.
function makeRoom(neck, pelvis, front, knob, grip, pulling, loading, past, rise) {
  const handle = knob.clone().addScaledVector(grip, CLEARED)
  const gap = 0.15 + pulling * 0.02 + rise * 0.127 - handle.sub(neck).dot(front)
  // Soften both ends of the correction as the grip sweeps past the chest.
  // His hips go with it, or he would only straighten his back for a moment.
  const back = -0.391 * Math.tanh((gap + Math.hypot(gap, 0.042)) / 0.782)
  neck.addScaledVector(front, back)
  if (loading) pelvis.addScaledVector(front, 0.5 * back)

  const head = neck.clone().addScaledVector(neck.clone().sub(pelvis).normalize(), 0.106)
  head.z += 0.094
  const along = MathUtils.clamp(head.clone().sub(knob).dot(grip), 0, 0.864)
  const away = head.sub(knob).addScaledVector(grip, -along)
  const radius = 0.184
  const far = away.length()
  if (loading) {
    // Lean toward the pitcher until the head is outside a cylinder
    // around the bat. This avoids ducking down as the barrel tips.
    const lean = new V(-0.08, 1, -0.11).normalize()
    const dot = away.dot(lean)
    const slope = Math.max(0.2, 1 - grip.dot(lean) ** 2)
    const room = dot * dot + slope * (radius ** 2 - far ** 2)
    if (room <= 0 || (dot >= 0 && far >= radius)) return
    let shift = Math.min(0.165 + 0.35 * Math.max(0, -dot), (Math.sqrt(room) - dot) / slope)
    // When he holds up, the barrel can stop just behind his head. He stays
    // leaned out in front of it. Without the lean he would be clear as well,
    // but he would go back through the bat to get there, in one frame.
    if (dot < 0) shift *= (1 - ease(far, 0.2, 0.3)) * ease(room, 0, 0.003)
    // Once the barrel is past his head there is nothing left to lean away from.
    neck.addScaledVector(lean, shift * (1 - past))
  } else if (far < radius) {
    neck.add(away.setLength(radius - far))
  }
}

// The shoulder can come close to the wrist in the gather. Keep the
// elbow bend perpendicular to that axis even on a very tight fold.
function elbowAt(shoulder, hand, pole, stature) {
  const axis = hand.clone().sub(shoulder).normalize()
  pole.addScaledVector(axis, -axis.dot(pole)).normalize()
  return joint(shoulder, hand, pole, 0.34 * stature)
}

const up = new V(0, 0, 1)
const releaseEnd = 0.38
// A hitter who was given his base is in no hurry to let the bat go. His hands
// come down from beside his ear, and take this much longer, in seconds.
const EASY_RELEASE = 0.08
// A hitter bends into his run as his legs push him out of the box, not
// before: he is fully down once he has gone about this far toward
// first, in metres. The hand-over from his finish lasts at most this
// long after the bat's last sample, in seconds.
const BEND_OVER = 0.8
const handover = 0.65
// From the +X box the front foot's first step toward first skims this
// high, in metres, and bows this far out to its own side on the way, so
// that it comes round the leg that has just crossed over.
const LEAD_LIFT = 0.1
const LEAD_OUT = 0.31
// How far out the same foot bows when he is walking to a base he was given.
const LEAD_OUT_EASY = 0.12
// How much higher his back shoe goes as it swings out round the front one (m).
const SKIM = 0.05
// How much farther to its own side it stays until it is past that foot (m).
const WIDE = 0.06
// How far the heel of that shoe is up when his leg is at its longest.
const PEEL = 0.95
// How high a hitter who held up his swing lifts his front foot to step
// back into his stance, in metres.
const STEP_BACK = 0.07
// From the +X box his front foot spins open (BOX_OPEN). On a base he
// was given it takes this long, in seconds, from when he starts.
const OPEN_S = 0.3
// How long his eyes stay on the spot where he met the ball, in seconds. Read
// from one slow-motion clip (docs/research/swing/13-betts-clip-stance.md).
const EYES_DOWN = 0.08

// Interpolate arm directions in the turning chest frame. Blending
// elbow positions would shorten the bones on the way out of the box.
function letGo(last, chest, neck, arm, side) {
  const lead = side === 1
  const start = last.arms[Number(lead)]
  arm.finishTurn = last.chest - chest
  arm.finishNeck = last.neck
  arm.running = {
    ...arm,
    shoulder: arm.shoulder.clone(),
    elbow: arm.elbow.clone(),
    hand: arm.hand.clone(),
  }
  const { shoulder, elbow, hand, release } = arm
  const rotate = (v) => v.applyAxisAngle(up, last.chest - chest)
  const out = across(chest).multiplyScalar(side)
  function arc(a, b, reach, width, height) {
    const length = MathUtils.lerp(a.length(), b.length(), release)
    const through = forward(chest)
      .multiplyScalar(reach)
      .addScaledVector(out, width)
      .setZ(height)
      .normalize()
    return rotate(a)
      .normalize()
      .multiplyScalar((1 - release) ** 2)
      .addScaledVector(through, 2 * release * (1 - release))
      .addScaledVector(b.normalize(), release ** 2)
      .setLength(length)
  }
  // Once he has carried the bat the arm is already down at his side.
  if (start.carry) {
    const straight = (a, b) => {
      const length = MathUtils.lerp(a.length(), b.length(), release)
      return rotate(a).normalize().multiplyScalar(1 - release).addScaledVector(b.normalize(), release).setLength(length)
    }
    const bones = [straight(start.elbow.clone().sub(start.shoulder), elbow.clone().sub(shoulder)),
      straight(start.hand.clone().sub(start.elbow), hand.clone().sub(elbow))]
    shoulder.lerp(rotate(start.shoulder.clone().sub(last.neck)).add(neck), 1 - release)
    elbow.copy(shoulder).add(bones[0])
    hand.copy(elbow).add(bones[1])
    arm.finishGrip = start
    return
  }
  const upper = arc(
    start.elbow.clone().sub(start.shoulder),
    elbow.clone().sub(shoulder),
    lead ? -0.21 : 0.55,
    lead ? 0.74 : 0.32,
    -0.92,
  )
  const forearm = arc(
    start.hand.clone().sub(start.elbow),
    hand.clone().sub(elbow),
    lead ? 0.85 : 0.75,
    lead ? 0.4 : 0.18,
    lead ? 0.41 : -0.8,
  )
  shoulder.lerp(rotate(start.shoulder.clone().sub(last.neck)).add(neck), 1 - release)
  elbow.copy(shoulder).add(upper)
  hand.copy(elbow).add(forearm)
  arm.finishGrip = start
}

// After planning, only the first step needs a second pose.
// Always take it at the release instant, including on backward seeks.
// The trousers are about 7 cm from the bone to the cloth at the knee,
// so bones closer than this put one leg of them through the other. From the
// +X box the back leg goes past the other knee, and needs more room.
const KNEES_APART = 0.128
const PASSING_KNEES = 0.142
const ANKLE_SIDE = 0.6

// Where two straight bones come closest, as the gap from the second to
// the first.
function between(p1, q1, p2, q2) {
  const d1 = q1.clone().sub(p1)
  const d2 = q2.clone().sub(p2)
  const r = p1.clone().sub(p2)
  const a = d1.lengthSq()
  const e = d2.lengthSq()
  const b = d1.dot(d2)
  const c = d1.dot(r)
  const f = d2.dot(r)
  const den = a * e - b * b
  let s = den > 1e-12 ? MathUtils.clamp((b * f - c * e) / den, 0, 1) : 0
  let u = (b * s + f) / e
  if (u < 0 || u > 1) {
    u = MathUtils.clamp(u, 0, 1)
    s = MathUtils.clamp((b * u - c) / a, 0, 1)
  }
  return p1.clone().addScaledVector(d1, s).sub(p2.clone().addScaledVector(d2, u))
}

// Legs crossing on the way out of the box can put one knee through the
// other leg. Swing each knee about the line from its hip to its ankle,
// away from the other leg, as far as they are short of room. The hips,
// the feet and the lengths of the bones stay as they were.
function partKnees([a, b], apart) {
  for (let pass = 0; pass < 3; pass++) {
    for (const [leg, other] of [[a, b], [b, a]]) {
      // The other shin, and the other thigh below its top part.
      const low = leg.hip.clone().copy(other.hip).lerp(other.knee, 0.4)
      for (const [from, to] of [[other.knee, other.ankle], [low, other.knee]]) {
        const gap = between(leg.knee, leg.ankle, from, to)
        const short = apart - gap.length()
        if (short <= 0) continue
        const axis = leg.ankle.clone().sub(leg.hip).normalize()
        const out = leg.knee.clone().sub(leg.hip)
        out.addScaledVector(axis, -out.dot(axis))
        const radius = out.length()
        if (radius < 1e-6) continue
        // Turning the knee this way moves it away fastest. The share of
        // it that points away fades to nothing where turning cannot help.
        const round = axis.clone().cross(out).normalize()
        const angle = (short * round.dot(gap.normalize())) / Math.max(radius, 0.1)
        leg.knee.sub(leg.hip).applyAxisAngle(axis, angle).add(leg.hip)
      }
    }
  }
  // An ankle bends only so far to the side. The shoe rolls onto its edge for
  // the rest.
  for (const leg of [a, b]) {
    const shin = leg.knee.clone().sub(leg.ankle)
    const rise = shin.z * Math.cos(leg.heel) + shin.dot(forward(leg.toe)) * Math.sin(leg.heel)
    const side = Math.atan2(shin.dot(across(leg.toe)), rise) + leg.bank
    const past = side - MathUtils.clamp(side, -ANKLE_SIDE, ANKLE_SIDE)
    if (!past) continue
    leg.bank -= past
    leg.ankle.z = Math.max(leg.ankle.z, soleHeight(leg.heel) + 0.056 * Math.abs(Math.sin(leg.bank)))
  }
}

// `back` is a hitter who brings his bat back to his stance after the pitch: `t`
// then runs backward from the end of his swing.
export function swingPose(play, actor, t, timing, base, back = false) {
  // One who was given his base tosses the bat away with that hand (bat-toss.js).
  const toss = batToss(play, actor, timing)
  const dropAt = toss?.until ?? batReleaseTime(play, actor, timing) ?? timing.finish
  const opens = toss?.from ?? timing.finish
  const free = toss ? ARM_DOWN_S : releaseEnd
  const last =
    t > opens && t < Math.max(opens + handover, dropAt + free) ? pose(play, actor, opens, timing, base) : null
  if (toss && last) {
    planLetDown(play, actor, timing, base, toss, last)
    if (t <= toss.opens) return lowered(play, actor, t, timing, base, toss, last)
  }
  // The bottom hand lets go later, from where it has carried the bat.
  const carried = dropAt > opens && t > dropAt && t < dropAt + free
    ? pose(play, actor, dropAt, timing, base, last, null, dropAt)
    : null
  // Some take the top hand off the bat before the end of the swing.
  const { oneHand, letsGo } = profile(actor).stance
  const freeAt = timing.contact + letsGo
  const top = oneHand && !timing.take && !timing.checked && freeAt < timing.finish - 0.1 && t > freeAt
    ? { at: freeAt, from: pose(play, actor, freeAt, timing, base, null, null, null, false, back) }
    : null
  return pose(play, actor, t, timing, base, last, carried, dropAt, false, back, top)
}

// A hitter with his base brings the bat down in both hands, then in one (bat-toss.js).
const lowered = (play, actor, t, timing, base, toss, last) =>
  holdBat(pose(play, actor, t, timing, base, last), toss.hold, heldAt(toss, t))
function planLetDown(play, actor, timing, base, toss, last) {
  if (toss.plan) return
  const { stature } = profile(actor)
  const info = hbpInfo(play, actor, timing)
  toss.bat = applyHbpBat(swingBat(play, actor, swingClock(timing, toss.from)) ?? batAt(drawnBat(play), timing.finish), hbpMotion(info, toss.from), actor, last.mirror)
  if (toss.opens > toss.from) toss.hold = batHold(last, toss.bat, stature)
  const at = (t) => lowered(play, actor, t, timing, base, toss, last)
  const s = 0.005
  toss.opened = toss.hold ? at(toss.opens) : last
  toss.plan = planToss(toss, toss.opened, toss.hold && { pose: at(toss.opens - s), s },
    (t) => bodyAt(pose(play, actor, t, timing, base, last, null, null, true)), stature)
}

// The parts of his body that carry the arm with the bat.
const bodyAt = ({ neck, pelvis, chest, arms }) => ({ neck, pelvis, chest, shoulder: arms[1].shoulder })

// Where the bat is while only the bottom hand has it, up the line or on its way
// down to a toss: null before that and once he has let it go.
export function carriedBat(play, actor, t, timing, base) {
  const { arms, mirror, carriedBat: both } = swingPose(play, actor, t, timing, base)
  const { turned, hand, grip } = arms[1]
  if (!turned && !both) return null
  const toss = batToss(play, actor, timing)
  const from = toss ? toss.bat.rotation : batAt(drawnBat(play), timing.finish).rotation
  // In both hands it goes the short way from where it was. One hand turns it with it.
  const tipped = (pose) => {
    if (!pose.carriedBat) return from
    const [a, b] = [from, pose.carriedBat.rotation].map((turn) => new V(1, 0, 0).applyQuaternion(turn))
    return new Quaternion().setFromUnitVectors(a, b).multiply(from).normalize()
  }
  if (both) return { position: both.position, rotation: tipped({ carriedBat: both }).clone() }
  const knob = hand.clone().addScaledVector(grip, -BOTTOM_GRIP)
  const rotation = new Quaternion(turned.x, mirror * turned.y, mirror * turned.z, turned.w)
    .multiply(toss ? tipped(toss.opened) : from).normalize()
  return { position: new V(mirror * knob.x, knob.y, knob.z), rotation }
}

// Where the front foot is for his first step out of the box, at the most: how
// far toward the plate and toward the pitcher from his spot (m).
const PAST = [-0.1, 0.65]
// How far a hitter who held up his swing comes up out of his crouch: as he
// looks into the mitt, and as the bat comes back. On film he is nearly upright.
// More than this pulls his shoulders out, because the bat goes back low.
const STANDS_UP = [0.15, 0.4]
// He has swung on a long base. To go, he picks his front foot up as the bat
// comes round and puts it down again shorter, and pushes off from there while
// the back leg is still stretched behind him. Where to, toward first and
// toward the plate or back from it by the box he stands in (m), when after
// the end of the swing (s) and how high (m).
const SHORTER = { 1: [0.16, -0.12], [-1]: [-0.12, -0.14] }
const AGAIN = [0, 0.17]
const AGAIN_LIFT = 0.07
// How long his leg is from hip to ankle in that step, at the most (m).
const FIRST_REACH = 0.86

// Solve in a common space with the batter on +X, then mirror the whole rig.
function pose(play, actor, t, timing, base, last, carried = null, letsGo = null, planning = false, back = false, top = null) {
  const { launch, contact, finish, take, checked } = timing
  // He has no swing to finish and run out: he never offered at the pitch,
  // or he started and held up. He keeps his bat and his place in the box.
  const kept = take || checked
  const mirror = Math.sign(actor.track[0][1][0]) || 1
  const local = (v) => new V(mirror * v.x, v.y, v.z)
  const style = profile(actor)
  // A hitter who took the pitch has no swing to finish. Given first base
  // (ball four, hit by the pitch), he stands as the take left him until
  // the recording sends him, then turns and jogs down the line upright.
  // One who held up his swing is back in his stance by then.
  // The swing's own clock stops with his bat (`held`), and his body a little
  // later (`t`); `now` is still the play's.
  const leavesAt = leaves(actor.track)
  const went = kept ? leavesAt : null
  // After a miss or a foul he stays too. He finishes his swing over both feet
  // and does not start for first.
  const stays = leavesAt == null
  const toss = batToss(play, actor, timing)
  const dropAt = toss?.from ?? finish
  // A hitter who bunts goes with the bat still in both hands.
  const off = timing.bunt && !stays ? Math.min(finish, Math.max(leavesAt + 0.06, contact + 0.12)) : finish
  const now = t
  const held = swingClock(timing, t)
  // Every hitter loads and strides as the pitch comes, the same way whether
  // he will swing or not (batting-form.js). Held up or missed, he steps back.
  back ||= checked && !timing.bunt && now > finish
  t = bodyClock(timing, held, now, back)
  const clock = strideClock(play, timing, style.stance)
  // A hitter who bunts does not stride. He turns where he stands.
  const { load, stride, lift, step: stepsBack } = timing.bunt
    ? { load: 0, stride: 0, lift: 0, step: false } : loading(clock, t, back)
  const square = timing.bunt ? squared(timing, t) : 0
  const foot = timing.bunt ? feet(timing, t) : { turned: 0, up: 0 }
  // Where his front foot stands, from his spot in the box: in his stance,
  // or out where his stride put it.
  const { stance, stature, build } = style
  const strideTo = [stance.closed, stance.stride]
  const leadSpot = (share) =>
    new V(MathUtils.lerp(stance.open, strideTo[0], share), MathUtils.lerp(stance.width, strideTo[1], share), 0.092)
  // His first step leaves the ground as he starts and lands a walking
  // step later. A hitter running a ball out is already landing his.
  const start = local(poseAt(actor.track, 0).position)
  // Where his front foot is planted when he goes.
  const strode = timing.bunt ? 0 : checked ? loading(clock, swingClock(timing, went ?? finish), went > finish).stride : 1
  const plant = start.clone().add(leadSpot(strode))
  if (timing.bunt) plant.x += PIVOTS.opens
  // His first step has to come past that foot in one stride, also after a long
  // stride at the ball: then the running shoe lands close beside it.
  const stepsPast = plant.clone()
  stepsPast.x = Math.max(plant.x, start.x + PAST[0])
  stepsPast.y = Math.min(plant.y, start.y + PAST[1])
  if (!kept && !stays) stepsPast.add(new V(...SHORTER[mirror], 0))
  // A hitter who stays in the box has no running step to take. His feet
  // stay with his swing, however long the play runs on.
  const afoot = stays ? Math.min(now, finish) : now
  const run = gait(actor, afoot, went == null ? off + 0.13 : went + EASY_SWING + 0.05, {
    mirror, base, pitch: play.pitch, duration: play.duration, stature: style.stature, hit: !kept, plant: stepsPast,
    down: goesDown(play, actor),
  })
  const { root, heading, pace, bank, bob } = run
  const setup = 1 - ease(t, -0.5, 0)
  // His body rides the slow setup rhythm by only a centimetre or so.
  const settle = Math.sin(stance.rate * 0.5 * t) * setup * WAGGLE
  const tap = stance.tap * (0.5 * setup + 0.5 * settle)
  const checkPlate = (1 - ease(t, -2.32, -1.68)) * (0.48 - stance.tap)
  const brought = back ? broughtBack(timing, held) : 0
  const trunk = trunkTurn(clock, timing, t, stance, { load, stride }, back, brought)
  for (const k of Object.keys(SQUARE)) trunk[k] = MathUtils.lerp(trunk[k], SQUARE[k], square)
  if (timing.bunt) trunk.belt *= 1 - square
  const turn = timing.bunt ? 0 : trunk.pivot
  // A checked swing never gets as far as the finish.
  const rise = checked ? 0 : ease(t, contact, finish)
  const exit = stays
    ? 0
    : !kept
      ? ease(t, off - 0.06, off + 0.28)
      : ease(now, went - 0.1, went + 0.5)
  // A swing takes him up out of his stance. On a take he stands up out
  // of it himself once the pitch is by and his hands come down.
  // One who held up his swing begins to stand up before the bat moves, and goes
  // on as it comes back. If he stays he sinks into his stance again as he steps.
  const stood = checked
    ? load * (STANDS_UP[0] * ease(now, finish + CHECK.hold - 0.05, finish + CHECK.hold + CHECK.back) + STANDS_UP[1] * brought)
    : 0
  const crouch = went == null ? 1 - stood
    : 1 - Math.max(exit, take ? ease(now, finish + 0.08, finish + 0.5) : Math.max(brought, stood))
  const hipsTo = angleMix(
    trunk.hips,
    heading + run.body.hips * pace,
    exit,
  )
  // Set up for pitch height and location before launch. Moving the
  // spine with each bat sample would jerk the shoulders at impact.
  const atContact = batAt(play.bat, contact)
  const knobHeight = atContact.position.z
  const horizontal = atContact.position.x * mirror
  const inside = ease(horizontal, 0.535, 0.752)
  const outside = 1 - ease(horizontal, 0.41, 0.555)
  const shift = timing.bunt ? 0 :
    ease(t, contact - 0.162, contact - 0.044) * (1 - ease(t, contact - 0.006, contact + 0.13))
  // The bat of a man who held up stopped short of the ball, so where it is says nothing of the
  // pitch's depth. Following it, he leaned far back and pulled his shoulder out of its place.
  const depth = checked ? 0 : atContact.position.y - 0.395
  const high = ease(knobHeight / stature, 1.17, 1.36)
  const low = 1 - ease(knobHeight / stature, 1.02, 1.32)
  const stepIn = timing.bunt ? 0 :
    ease(t, contact - 0.145, contact - 0.028) * (1 - ease(t, contact + 0.023, contact + 0.19))
  const turnsTo = angleMix(
    trunk.chest + (0.105 * high - 0.255 * low) * stepIn,
    heading + run.body.chest * pace + bank * 0.48,
    kept || stays ? exit : ease(t, finish - 0.04, finish + 0.5),
  )
  const chest = toss ? tossChest(toss, turnsTo, now) : turnsTo
  // His hips go half of the way with his chest as he turns it to toss the bat.
  const hipTurn = hipsTo + 0.5 * (chest - turnsTo)
  const coil = angleMix(chest, hipTurn, 1) - chest
  const hbp = hbpMotion(hbpInfo(play, actor, timing), now)
  const hips =
    (Math.abs(coil) <= 0.79
      ? hipTurn
      : chest + Math.sign(coil) * (0.79 + 0.17 * Math.tanh((Math.abs(coil) - 0.79) / 0.17))) +
    // Hips already coiled for the swing have less room to turn away.
    (hbp?.hipYaw ?? 0) * (1 - 0.35 * load)
  const torsoTurn = chest + (hbp?.chestYaw ?? 0)
  const shoulderTurn = torsoTurn
  // Drive athletically out of the box, then rise as the first strides lengthen.
  // A hitter who runs the ball out sinks slightly and leans with the ground he
  // covers without folding over at the waist; runningTorso carries most of the
  // forward acceleration lean alongside the pitched pelvis.
  // He comes back past the box when he scores: only the start counts.
  const gone = root.clone().sub(start).setZ(0).length()
  const drive = kept || stays
    ? 0
    : run.box
      ? ease(gone, 0.05, BEND_OVER) *
        (1 - Math.max(ease(gone, 3, 9), ease(t, finish + 1.2, finish + 2.4)))
      : ease(t, contact + 0.085, finish + 0.16) * (1 - ease(t, finish + 0.22, finish + 0.85))
  // His weight goes back over the rear leg as he loads, farther with a high
  // kick, and forward with the stride. As he swings, his hips go on toward the
  // front foot and up: that leg straightens and stops them.
  const firm = take || timing.bunt ? 0 : ease(t, contact - 0.16, contact)
  const taller = take || timing.bunt ? 0 : ease(t, contact - 0.115, contact + 0.02)
  const kick = Math.min(1, stance.lift / 0.36)
  const spine = 0.52 * stature
  const over = trunk.over * crouch
  const pelvis = root
    .clone()
    .add(
      new V(
        // He bends at the hips, so they go back as his chest goes over the plate.
        // They sit back a little farther as he loads, to let his hands through.
        (0.34 * spine * Math.sin(over) + 0.08 * load * (1 - 0.5 * firm) * crouch) * (1 - exit),
        (-0.036 * settle -
          0.06 * load * (1 - stride) * crouch -
          0.08 * kick * lift +
          (0.12 + (0.075 - 0.075 * ease(t, contact + 0.08, finish)) * firm) * stride -
          0.02 * ease(t, contact + 0.03, contact + 0.16)) *
          (1 - exit),
        0.93 * stature -
          0.07 * low * stepIn -
          MathUtils.lerp(0.03 + stance.sink, 0.158, stride) * Math.min(crouch, 1 - exit) +
          0.02 * settle -
          0.038 * drive -
          0.02 * load * (1 - stride) * crouch +
          (0.042 + 0.008 * ease(t, contact + 0.08, finish)) * taller * (1 - exit) +
          0.005 * rise * (1 - exit) +
          (bob + 0.036 * run.stand - 0.025 * Math.abs(run.drive)) * exit,
      ),
    )
  pelvis.add(new V(-SITS.plate, SITS.pitcher, -SITS.down).multiplyScalar(square * (1 - exit)))
  // Into a turn the hips go over with the rest of him.
  const turned = turnLean(run, stature)
  pelvis.addScaledVector(across(heading), turned.inside * exit)
  pelvis.z -= turned.drop * exit
  pelvis.addScaledVector(forward(heading), -SETTLE_BACK * run.settle * stature * exit)
  // He drops his hips onto the first step out of the box, a long one for that leg.
  if (run.box && !stays && !kept)
    pelvis.z -= 0.046 * stature * ease(t, off + 0.06, off + 0.2) * (1 - ease(t, off + 0.25, off + 0.42))
  // A hitter who bunted goes from bent knees, and comes up as he runs.
  if (timing.bunt && !stays) pelvis.z -= LOW_START * stature * exit * (1 - ease(gone, 0.4, 3))
  const neck = pelvis
    .clone()
    .add(
      new V(-Math.sin(over), Math.sin(trunk.toward), 0)
        .setZ(Math.sqrt(1 - Math.sin(over) ** 2 - Math.sin(trunk.toward) ** 2))
        .multiplyScalar(spine)
        .lerp(runningTorso(heading, run, stature), exit),
    )
  neck.addScaledVector(forward(heading), 0.03 * drive)
  neck.z -= 0.011 * drive
  if (hbp) {
    pelvis.add(hbp.pelvisShift)
    neck.add(hbp.neckShift)
  }
  if (timing.bunt && !stays) neck.addScaledVector(forward(heading), LEANS_OUT * stature * ease(now, off - 0.06, off + 0.2) * (1 - ease(gone, 0.6, 2.5)))
  if (exit > 0) {
    const offset = neck.clone().sub(pelvis)
    neck.lerp(pelvis.clone().add(offset.setLength(spine)), exit)
  }
  // The box already has a drive lean. Blend the extra anticipation
  // back in fully once the crossover has cleared the front shoe.
  const pushOff = kept || stays ? exit : ease(now, contact, off) * (0.32 + 0.68 * ease(gone, 0.5, 1.2))
  loadStride(run, pelvis, neck, heading, pushOff)
  const bat = applyHbpBat(
    // He holds his bat until he lets it go on his way to first.
    swingBat(play, actor, kept && (went == null || now <= dropAt) ? held : now),
    hbp,
    actor,
    mirror,
  )
  const knob = bat && local(bat.position)
  const grip = bat && local(new V(1, 0, 0).applyQuaternion(bat.rotation))
  // Where each hand is on the bat, from the end of the knob.
  const grips = [timing.bunt ? MathUtils.lerp(TOP_GRIP, HIGH_GRIP, slidUp(timing, t)) : TOP_GRIP, BOTTOM_GRIP]
  const front = forward(torsoTurn)
  const pulling = timing.bunt ? 0 :
    ease(t, Math.min(launch - 0.034, contact - 0.114), contact - 0.061) *
    (1 - ease(t, contact - 0.029, contact + 0.044))
  // As the bat comes round he keeps his chest back from the plate, so that his
  // front arm can reach out to the ball: at contact its elbow is bent 58 degrees
  // on average, against 53 in the lab (docs/research/swing, 6).
  pelvis.x += shift * (0.02 + 0.03 * inside - 0.035 * outside)
  neck.x += shift * (0.1 + 0.08 * inside - 0.041 * outside)
  neck.y += 0.054 * high * stepIn + depth * 0.45 * shift
  const reachBack = timing.bunt ? 0 :
    ease(t, contact - 0.057, contact + 0.014) * (1 - ease(t, contact + 0.012, contact + 0.084))
  const extension = timing.bunt ? 0 :
    ease(t, contact + 0.003, contact + 0.068) * (1 - ease(t, contact + 0.069, contact + 0.167))
  const tilt = (0.085 * turn - 0.022 * (1 - turn) * load - 0.08 * rise + 0.036 * reachBack - 0.03 * extension) * (1 - exit)
  if (bat) {
    // Rise to a high pitch, reach into the outside corner and keep
    // room for both elbows while wrapping around the front shoulder.
    neck.z +=
      0.024 * reachBack +
      0.046 *
        high *
        ease(t, contact - 0.086, contact - 0.016) *
        (1 - ease(t, contact + 0.004, contact + 0.075))
    if (timing.bunt) {
      const hands = grips.map((u) => knob.clone().addScaledVector(grip, u))
      goWithBat(neck, pelvis, torsoTurn, hands, local(pushedOut(play, timing, t)), 0.201 * build, stature, square * (1 - ease(t, finish - 0.15, finish)))
    }
    const wrapped = timing.bunt ? 0 : ease(t, contact + 0.118, contact + 0.261)
    const near = knob.clone().addScaledVector(grip, REACHED).sub(neck).dot(across(torsoTurn))
    const around = wrapped * 0.183 * Math.tanh((0.27 - near) / 0.19)
    neck.addScaledVector(across(torsoTurn), -around)
    pelvis.addScaledVector(across(torsoTurn), -0.69 * around)
    const reachSide = knob.clone().sub(neck).dot(across(torsoTurn))
    neck.addScaledVector(across(torsoTurn), extension * 0.5 * Math.min(0, reachSide + 0.03))
    const offset = knob
      .clone()
      .addScaledVector(grip, REACHED)
      .sub(neck)
      .addScaledVector(across(torsoTurn), -0.201 * build)
    offset.z -= tilt
    const reach = 0.16 * ease(offset.length(), 0.684, 0.965)
    neck.addScaledVector(offset.normalize(), reach)
    pelvis.addScaledVector(offset, reach * 0.26)
    if (!timing.bunt)
      makeRoom(
        neck,
        pelvis,
        front,
        knob,
        grip,
        pulling,
        t < contact,
        ease(t, contact - 0.1, contact - 0.05),
        ease(t, contact + 0.083, contact + 0.204),
      )
    // His hips are already leaving for first while the hands finish.
    // Keep the chest going with them. A hitter who is left leaning back
    // over the plate has to snap forward once he lets go of the bat.
    // He can go only as far as his arms still reach the bat.
    const going = forward(heading).multiplyScalar(root.clone().sub(start).dot(forward(heading)))
    const span = (carry) =>
      Math.max(
        ...[-1, 1].map((side) =>
          neck
            .clone()
            .addScaledVector(going, carry)
            .addScaledVector(across(shoulderTurn), side * 0.201 * build)
            .distanceTo(knob.clone().addScaledVector(grip, grips[side === 1 ? 1 : 0])),
        ),
      )
    const held = span(0)
    const free = span(1)
    const most = 0.62 * stature
    // The bat he bunted with goes with him.
    const share = timing.bunt ? 0 :
      free <= most ? 1 : free === held ? 0 : MathUtils.clamp((most - held) / (free - held), 0, 1)
    neck.addScaledVector(going, share)
    // A hitter who holds up while he leans out keeps his back its own length:
    // his hips give the last of it.
    const long = neck.clone().sub(pelvis)
    if (long.length() > LONGEST_BACK * stature) pelvis.copy(neck).sub(long.setLength(LONGEST_BACK * stature))
  } else if (last && now < dropAt + handover) {
    // Carry the finish with the advancing runner. The old handle
    // position is already behind him by the time both arms are free.
    const anchor = local(poseAt(actor.track, dropAt).position)
    const carried = last.neck.clone().sub(anchor).add(root)
    // He is already tipping toward first as he lets go. Keep that going
    // at the same rate, without a pause, and ease into the running lean.
    // A hitter running the ball out tips with the ground he covers.
    const from = anchor.clone().sub(start).setZ(0).length()
    const tip = run.box
      ? Math.max(
          MathUtils.clamp((gone - from) / Math.max(0.1, BEND_OVER - from), 0, 1),
          ease(t, dropAt + handover - 0.15, dropAt + handover),
        )
      : MathUtils.clamp((now - dropAt) / 0.27, 0, 1)
    const over = 0.8 * tip * (1 - tip) ** 2 + tip * tip * (3 - 2 * tip)
    neck.lerp(carried, 1 - over)
    pelvis.lerp(
      last.pelvis.clone().sub(anchor).add(root),
      1 - (run.box ? over : ease(now, dropAt, dropAt + 0.147)),
    )
  }
  // The top hand after it has left the bat: open at first, then loose.
  function topArm() {
    const shoulder = neck.clone().addScaledVector(across(shoulderTurn), -0.201 * build)
    shoulder.z += 0.015 * run.balance * exit
    const arm = runningArm(shoulder, angleMix(torsoTurn, heading, exit), -1, run, style)
    // A man who stays in the box has it down when his swing ends.
    const release = spring(t - top.at, 0, actor.track.length > 1 ? 0.35 : finish - top.at)
    arm.release = release
    arm.open += 0.4 * Math.sin(Math.PI * ease(release, 0, 0.9)) * (1 - exit)
    if (release < 1) letGo(top.from, torsoTurn, neck, arm, -1)
    return arm
  }
  const hipOffset = tipHips(across(hips).multiplyScalar(HIP_HALF * build),
    (run.body.list * run.pace + turned.roll * Math.cos(hips - heading)) * exit - trunk.belt * (1 - exit))
  if (run.box && mirror === 1 && t > finish && gone < 2) {
    // He reaches out past his front foot with that first step. His hips go
    // out after the shoe, as far as the leg needs.
    const step = run.foot(-1)
    const reach = step.ankle.clone().sub(pelvis).add(hipOffset)
    const spread = Math.sqrt(Math.max(0, (FIRST_REACH * stature) ** 2 - reach.z ** 2))
    const past = Math.hypot(reach.x, reach.y) - spread
    // They start and stop without a jerk.
    const short = (past + Math.hypot(past, 0.04)) / 2
    // Once they are over that shoe they run on past it.
    const ahead = ease(reach.dot(forward(heading)), 0, 0.3)
    reach.setZ(0).setLength(short * ahead * ease(t, finish, finish + 0.12) * (step.initial ? ease(step.travel, 0, 1) : 1))
    pelvis.add(reach)
    neck.add(reach)
  }
  // He stands on the base with one foot on it and the other one beyond it. As he comes back over
  // them his hips go down as far as the farther leg needs, or that shoe would come up.
  const slow = exit * ease(gone, 3, 6) * (1 - ease(run.speed, 0.5, 1.2))
  const tooHigh = slow && Math.max(0, ...[-1, 1].map((side) => {
    const step = run.foot(side)
    if (step.initial) return 0
    const span = step.ankle.clone().sub(pelvis).addScaledVector(hipOffset, -side)
    const flat = (1 - ease(step.heel, 0, 0.15)) * (1 - ease(step.ankle.z, 0.1, 0.13))
    return flat * Math.max(0, -span.z - Math.sqrt(Math.max(0, (LONGEST_LEG * stature) ** 2 - span.x ** 2 - span.y ** 2)))
  }))
  if (tooHigh) {
    pelvis.z -= slow * tooHigh
    neck.z -= slow * tooHigh
  }
  const legs = [],
    arms = []
  for (const side of [-1, 1]) {
    const lead = side === 1
    const hip = pelvis.clone().addScaledVector(hipOffset, side)
    const step = run.foot(side)
    // The front foot lands a little closed and opens after contact.
    let toe = lead ? 0.22 + 0.25 * stride + PIVOTS.front * foot.turned + (take || timing.bunt ? 0 : 0.38 * ease(t, contact, contact + 0.15)) : 1.38 * turn ** 0.75 + PIVOTS.back * foot.turned
    let heel = lead ? 0 : 1.32 * turn ** 0.7 + PIVOTS.heel * foot.turned
    const ankle = start.clone()
    if (lead) {
      ankle.add(leadSpot(stride))
      ankle.x += PIVOTS.opens * foot.turned
      ankle.z += foot.up
      const high = stepsBack ? Math.min(stance.lift, STEP_BACK) : stance.lift
      // Rock over the toe without moving its contact point. Off the ground the
      // toe hangs.
      heel = tap * (1 - load) + (stepsBack ? 0 : 0.42 * lift * Math.min(1, stance.lift / 0.15))
      ankle.addScaledVector(forward(toe), 0.16 * (1 - Math.cos(heel)) + 0.092 * Math.sin(heel))
      ankle.z += 0.16 * Math.sin(heel) + 0.092 * (Math.cos(heel) - 1) + high * lift
      // A high kick brings the knee back toward the other leg.
      ankle.y -= 0.1 * kick * lift * (1 - stride)
    } else {
      // Roll over the ball of the shoe and then its tip as the back heel lifts.
      // His hips pull that foot along as he swings through: it slides on the toe
      // toward the pitcher and round behind the front leg.
      const drag = take || checked || timing.bunt ? 0 : ease(t, contact - 0.05, contact + 0.2)
      ankle.add(new V(-0.13 + 0.1 * drag, -0.3 + 0.02 * drag, soleHeight(heel)))
      ankle.addScaledVector(forward(toe), studShift(heel) - 0.13)
    }
    if (lead && mirror === 1 && (kept ? went != null : run.box)) {
      // From the +X box first base is behind his front shoulder. As the
      // swing comes round, or as he turns to go to a base he was given,
      // his front foot spins open on its heel until it points up the
      // line. Left pointing at the plate it lies across the path of the
      // back foot, which is about to come past it.
      const open = kept ? ease(now, went, went + OPEN_S) : ease(t, contact, finish)
      toe = angleMix(toe, BOX_OPEN, open)
    }
    if (lead && step.initial && t > finish && run.box) {
      // The front foot stays down and pushes him toward first while the
      // back foot comes through. It turns on the ball of the foot and
      // the heel comes up as the hips pass over it.
      const again = ease(t, finish + AGAIN[0], finish + AGAIN[1])
      ankle.lerp(stepsPast, again)
      const push = ease(t, finish + AGAIN[1] + 0.04, step.off)
      const ball = ankle.clone().addScaledVector(forward(toe), 0.13)
      toe = angleMix(toe, heading, 0.6 * push)
      heel = 0.95 * push
      ankle.copy(ball).addScaledVector(forward(toe), studShift(heel) - 0.13)
      ankle.z = soleHeight(heel) + AGAIN_LIFT * Math.sin(Math.PI * again)
    }
    if (step.initial) {
      // A hitter who stays in the box has no first step to start: his feet
      // stay where his stance or his swing put them.
      const travel = stays ? 0 : step.travel
      const lift = Math.sin(Math.PI * travel)
      const from = ankle.clone()
      ankle.lerp(step.ankle, travel)
      if (!lead && mirror === 1) {
        // From the +X box the back foot comes through beside the planted
        // front foot, on its own side of it. A straight line to its
        // print would go through that leg, so it swings out round it.
        const way = step.ankle.clone().sub(from).setZ(0)
        const out = new V(-way.y, way.x, 0).normalize()
        const reach = MathUtils.clamp(plant.clone().sub(from).dot(way) / way.lengthSq(), 0.2, 0.8)
        const wide = BOX_APART + plant.clone().sub(from).dot(out)
        // Widest as it passes that foot, which is past the middle of the step.
        const passing = Math.sin(Math.PI * travel ** (Math.log(0.5) / Math.log(reach)))
        ankle.addScaledVector(out, Math.max(0, wide) * passing)
        // It stays wide of the raised heel of that foot until it is past it.
        ankle.addScaledVector(across(BOX_OPEN), -WIDE * Math.sin(Math.PI * travel ** 3))
        // Off the ground until it is back in from there, or it lands skidding.
        ankle.z += SKIM * passing
      }
      // A hitter walking out of the +X box brings his front foot round
      // the outside of the one that has just stepped, as he does when he
      // runs, only less far.
      if (lead && mirror === 1 && kept) ankle.addScaledVector(across(heading), LEAD_OUT_EASY * lift)
      // His front foot was planted on the far side of the other leg. It
      // comes round behind that leg to its own side, not under that hip.
      if (lead && mirror === 1 && !kept) ankle.addScaledVector(across(heading), LEAD_OUT * lift * lift)
      // Clear the first print as the lead shoe comes across out of the box.
      // The back foot's crossover stays low: he is falling toward first,
      // not marching.
      // A hitter walking out of the box only clears the dirt.
      // From the +X box the lead shoe has nothing to step over, and a
      // high knee would come up into the thigh above it. It leaves the
      // ground at once and then skims low.
      const skim = lead && mirror === 1 && !kept
      ankle.z += skim
        ? LEAD_LIFT * Math.sqrt(lift)
        : (kept ? 0.07 : lead ? 0.17 : run.box || mirror === 1 ? 0.12 : 0.25) * lift
      toe = angleMix(toe, step.toe, travel)
      heel = heel * (1 - travel) + lift * (kept ? 0.4 : 0.69)
      // The back toe drags the last bit as his hips go away from it.
      if (!lead && run.box) withinReach(hip, ankle, 0.44 * stature)
    } else {
      ankle.copy(step.ankle)
      toe = step.toe
      heel = step.heel
      if (!lead && mirror === 1 && run.box && gone < 2.4) {
        const first = 1 - ease(gone, 1.6, 2.4)
        // His hips go away from that first print to the side. The heel comes up
        // as the leg gets long, before the toe pushes off.
        const flat = ankle.clone().addScaledVector(forward(toe), -studShift(heel))
        flat.z -= soleHeight(heel) - soleHeight(0)
        const long = ease(hip.distanceTo(flat) / (0.88 * stature), 0.95, 1.04)
        const since = step.landed == null ? 1 : ease(t, step.landed + 0.02, step.landed + 0.12)
        const peel = PEEL * long * since * first
        if (peel > heel) {
          ankle.addScaledVector(forward(toe), studShift(peel) - studShift(heel))
          ankle.z += soleHeight(peel) - soleHeight(heel)
          heel = peel
        }
        // In the air it comes back under him.
        const aside = ankle.clone().sub(hip).dot(across(heading))
        ankle.addScaledVector(across(heading), -0.18 * aside * first * ease(heel, 1, 1.8))
      }
      withinReach(hip, ankle, 0.44 * stature, 1, Math.min(1, 2 * run.walk))
      // Off the ground behind him the knee has begun to bend, or it folds in one frame.
      // It bends little by little over 10 cm of height, or the shoe jerks up.
      withinReach(hip, ankle, 0.424 * stature, ease(ankle.z - soleHeight(heel), 0.02, 0.1) * (1 - ease(run.walk, 0, 0.5)))
      // Where the leg is too short to keep the shoe flat on a base, he stays on it with his toes.
      const over = ankle.z - 0.09 - soleHeight(heel)
      if (over > 0 && bagDistance(ankle, base) < 0.36)
        heel += Math.min(0.35, over / 0.142) * (1 - ease(step.clear ?? 0, 0, 0.1))
    }
    // Keep the whole sole clear through the crossover as well as in the run.
    const crossover = step.initial && !lead && run.box ? 0.045 * Math.sin(Math.PI * step.travel) : 0
    const clear = step.initial ? crossover : (step.clear ?? 0)
    const leg = legTarget(hip, ankle, toe, heel, hips, 0.44 * stature, side * MathUtils.lerp(0.086, 0.03 - 0.14 * run.walk, exit), clear)
    leg.runner = true
    legs.push(leg)

    const shoulder = neck.clone().addScaledVector(across(shoulderTurn), side * 0.201 * build)
    shoulder.z -= side * ((0.015 + 0.013 * run.sprint) * run.balance + 0.201 * build * shoulderTip(run)) * exit
    if (!bat && lead && toss && planning) {
      arms.push({ shoulder })
      continue
    }
    if (!bat && lead && last && toss?.plan && now <= letsGo) {
      arms.push(tossArm(toss.plan, { neck, pelvis, chest: torsoTurn, shoulder }, now))
      continue
    }
    if (!bat && lead && last && letsGo > dropAt && now <= letsGo) {
      arms.push(carryArm(last, { neck, pelvis, chest: torsoTurn, heading, shoulder, stature }, now - dropAt, Boolean(timing.bunt)))
      continue
    }
    if (!bat && !lead && top) {
      const arm = topArm()
      arms.push(passThigh(arm, leg, hips, side, style, exit * ease(arm.release, 0.15, 0.6)))
      continue
    }
    if (!bat) {
      const from = lead && carried ? carried : toss?.opened ?? last
      const freed = lead && letsGo > dropAt ? letsGo : toss?.opens ?? dropAt
      const arm = runningArm(shoulder, heading, side, run, style)
      if (toss && !lead) foldArm(arm, neck, torsoTurn, stature, toss, now)
      // The upper hand leaves first. Let the lower hand trail the finish.
      const release = spring(now - freed, lead ? 0.6 * phaseLag() : 0, lead && toss ? ARM_DOWN_S : (lead ? releaseEnd : 0.35) + (kept ? EASY_RELEASE : 0))
      arm.release = release
      // Open the fingers as the bat leaves the palm, then relax into the run.
      arm.open = MathUtils.lerp(0.35, arm.open, ease(now - freed, 0.4, 0.76) * ease(run.speed, 4.8, 7.6)) +
        0.585 * Math.sin(Math.PI * ease(release, 0, 0.85))
      if (lead && toss) {
        // The bat has gone: this hand is open and only relaxes.
        arm.empty = 1
        arm.open = MathUtils.lerp(OPEN, 0.35, ease(now - freed, 0.05, 0.4))
      }
      if (from && release < 1) letGo(from, torsoTurn, neck, arm, side)
      arms.push(passThigh(arm, leg, hips, side, style, from ? ease(release, 0.15, 0.6) : 1))
      continue
    }
    const hand = knob.clone().addScaledVector(grip, grips[Number(lead)])
    shoulder.z += side * tilt
    // Allow a small amount of shoulder protraction on a fully extended
    // swing without relaxing the grip constraint.
    if (lead) {
      shoulder.addScaledVector(front, 0.073 * pulling)
      shoulder.z -= (0.02 - high * 0.016) * pulling
    }
    if (lead)
      shoulder.addScaledVector(
        across(torsoTurn),
        -0.03 *
          ease(t, contact - 0.38, contact - 0.15) *
          (1 - ease(t, contact - 0.135, contact - 0.033)),
      )
    const span = hand.clone().sub(shoulder)
    shoulder.addScaledVector(span.clone().normalize(), (lead ? 0.03 : 0.13) * ease(span.length(), 0.6, 0.85))
    const pole = across(torsoTurn)
      .multiplyScalar(side * 1.34)
      .addScaledVector(forward(torsoTurn), lead ? 0.51 : -0.54)
    pole.z = lead
      ? -1.35
      : -0.72 + stance.flare * setup - 1.38 * ease(t, launch - 0.078, contact - 0.035)
    if (lead)
      pole.lerp(
        front.clone().multiplyScalar(1.9).addScaledVector(across(chest), 0.77).setZ(-0.31),
        pulling,
      )
    if (!lead) pole.lerp(new V(0.82, 1.18, -0.82), ease(t, contact + 0.015, contact + 0.116))
    const elbow = elbowAt(shoulder, hand, pole, stature)
    // Bring the lead elbow up as the barrel loads. Turn the forearms
    // over in the finish, rotating about the shoulder-to-grip axis so
    // neither segment stretches and neither hand leaves its anchor.
    const dt = t - contact
    const roll =
      (lead ? -0.64 * (1 - ease(dt, -0.088, 0.038)) : 0) +
      (lead ? 0.55 : -0.42) * ease(dt, 0.02, 0.158)
    const axis = hand.clone().sub(shoulder).normalize()
    elbow.sub(shoulder).applyAxisAngle(axis, roll).add(shoulder)
    arms.push({ shoulder, elbow, hand, grip, release: 0 })
  }
  if (bat && !planning)
    // Until he goes to first a hitter who took the pitch still has his bat.
    battingArms(drawnBat(play), mirror, timing, take ? Math.min(now, dropAt) : held, arms, stature, (at, returning) =>
      pose(play, actor, at, timing, base, null, null, null, true, returning), hbp?.batYaw, back, take ? dropAt : finish)
  // Some let go with the top hand once the bat is round. It relaxes in front of
  // him while the bottom hand takes the bat to the end of the swing.
  if (bat && top) arms[0] = topArm()
  // Once he is in his stride his steps keep his legs apart, as those of any other runner.
  partKnees(legs, (mirror === 1 ? PASSING_KNEES : KNEES_APART) * (1 - ease(t, finish + 2, finish + 3)))
  // He watches the ball down to the bat, keeps his eyes there a moment after it
  // has gone, and looks up. A pitch he leaves alone he follows into the mitt.
  // So does one who holds up, until he steps back into his stance.
  const steps = finish + CHECK_S - CHECK.step
  const until = !checked ? 1 : 1 - (timing.bunt ? ease(now, ...timing.bunt.home) : ease(now, steps, finish + CHECK_S))
  const eye = checked ? now : t
  // His eyes leave the pitcher as he starts his swing, or as he pushes the bunt.
  const looks = timing.bunt ? contact - 0.2 : launch - 0.03
  // He watches a bunt leave the bat, and then finds first base.
  const lookUp = timing.bunt ? [contact + 0.25, contact + 0.7] : [contact + EYES_DOWN, finish]
  const gaze = kept
    ? { yaw: 1.05 * until * ease(eye, clock.plate - 0.2, clock.plate + 0.03), down: 0.5 * until * ease(eye, clock.plate - 0.22, clock.plate) }
    : {
        yaw: 0.5 * ease(t, looks, contact) - 0.88 * ease(t, ...lookUp),
        down: (timing.bunt ? 0.2 : 0.52) * ease(t, looks, contact) - (timing.bunt ? 0.28 : 0.6) * ease(t, ...lookUp),
      }
  // Once he runs his eyes have their own plan. It is made on the field, and
  // this pose may be its mirror image.
  // He looks up as he goes, and toward the bat as he tosses it.
  const lifts = kept && went != null ? 1 - ease(now, went - 0.35, went + 0.05) : 1
  const seen = exit && !kept ? eyesAt(play, actor, now, contact, base) : null
  const eyes = seen && (mirror === 1 ? seen
    : { ...seen, facing: Math.PI - seen.facing, turned: -seen.turned, heading: Math.PI - seen.heading })
  const look = heading + bank * 1.35 + (eyes ? headTurn(heading, eyes) : 0)
  // Bent over out of the box he cannot put his head far back to see a high ball.
  const most = Math.max(0, HEAD_BACK - neck.clone().sub(pelvis).angleTo(new V(0, 0, 1)))
  const wish = eyes ? eyes.ball * (eyes.up + 0.08) - eyes.down : 0
  const raise = exit * (wish > 0 ? most * Math.tanh(wish / Math.max(0.01, most)) : wish)
  const facing = angleMix(
    Math.min(
      torsoTurn + 1.426,
      1.27 - 0.81 * checkPlate + 0.037 * settle - gaze.yaw,
    ),
    // His shoulders swing against his hips as he runs. His neck reaches
    // no farther for it.
    eyes ? torsoTurn + MathUtils.clamp(angleTo(torsoTurn, look), -NECK, NECK) : look,
    stays
      ? 0
      : !kept
        ? ease(t, finish + 0.04, finish + 0.38)
        : ease(now, went - 0.3, went + 0.15),
  )
  return {
    mirror,
    pelvis,
    neck,
    hips,
    stride: run.stride * exit,
    hipPitch: run.hipPitch * exit,
    chest: torsoTurn,
    // His chin is down at his front shoulder until he runs.
    tuck: 0.036 * (1 - exit),
    batYaw: hbp?.batYaw,
    legs,
    arms,
    head: (toss ? tossHead(toss, facing, torsoTurn, now) : facing) + (hbp?.headYaw ?? 0),
    look:
      -0.065 -
      checkPlate +
      0.025 * settle -
      gaze.down * lifts -
      0.1 * drive +
      raise +
      (hbp?.look ?? 0),
  }
}
