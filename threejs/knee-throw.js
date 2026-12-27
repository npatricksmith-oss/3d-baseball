// The catcher's easy throw back to the pitcher after a pitch. Big-league catchers
// make it from the ground: they come up tall on their knees, turn the throwing
// shoulder back a little and flip the ball with a short arm, then stay there until
// the pitcher has it. Read frame by frame from three catchers in MLB broadcasts:
// see MOTION-REFERENCES.md, "The throw back to the pitcher".
import { Vector3 as V } from 'three'
import { across, ease, forward, joint, lerp, point } from './motion.js'
import { CATCHER } from './catcher.js'
import { curve } from './kinetics.js'
import { HIP_HALF, legTarget, soleHeight } from './legs.js'
import { share } from './profiles.js'
import { placed } from './throw-arm.js'
import { easeWrist } from './wrist.js'

// Metres for a man of ordinary size, from the spot where he crouched. The knees rest
// on their shin guards with the toes behind them.
const KNEE = Object.freeze({
  ahead: 0.2, // the middle of a knee
  apart: 0.185,
  ankle: 0.207,
  heel: 1.42,
  hips: 0.02, // how far his hips stay behind his knees
  spine: 0.512,
  // The foot of a man who keeps one knee up.
  foot: { apart: 0.37, ahead: 0.24, heel: 0.05, toe: 0.42 },
})

// Seconds from the release, then degrees at the shoulder and the elbow, as in
// throw-arm.js: upper arm up, upper arm ahead, forearm laid back, bend.
const ARM = [
  [-0.8, 22, 10, 10, 104],
  [-0.68, 20, -14, -8, 86],
  [-0.56, 30, -30, 0, 76],
  [-0.46, 56, -32, 40, 92],
  [-0.36, 82, -24, 96, 108],
  [-0.24, 95, -12, 124, 114],
  [-0.13, 100, -4, 146, 118],
  [-0.06, 104, 6, 158, 100],
  [0, 114, 18, 112, 36],
  [0.05, 110, 34, 66, 34],
  [0.11, 100, 56, 32, 50],
  [0.22, 88, 76, 12, 82],
  [0.36, 80, 96, 0, 88],
  [0.5, 66, 108, -4, 74],
  [0.66, 44, 102, -6, 52],
  [0.84, 26, 56, 0, 42],
  [1.02, 21, 6, 4, 34],
  [1.25, 19, -4, 6, 30],
]
// The mitt comes across in front of his chest, falls away as the ball goes up beside
// his ear and hangs long beside him, out of the way.
const MITT = [
  [-0.8, 40, 56, 20, 108],
  [-0.64, 66, 58, 4, 80],
  [-0.5, 76, 54, -4, 58],
  [-0.38, 70, 40, -14, 50],
  [-0.27, 54, 14, -32, 46],
  [-0.15, 38, -4, -24, 26],
  [0, 30, -2, -12, 24],
  [0.2, 20, 6, -4, 28],
  [1, 14, 8, 0, 30],
]
// How far he turns away and leans to the mitt's side as he lets go. A man with a knee
// up turns farther, leans and bows more, keeps the mitt up longer, and has the ball
// up and his arm down again sooner.
const TWO_KNEES = { hips: 0.32, turn: 0.92, slide: 0.075, lean: 0.12, bow: 0, mitt: 0, up: 0, down: 0 }
const KNEE_UP = { hips: 0.55, turn: 1.15, slide: 0.05, lean: 0.24, bow: 0.1, mitt: 0.07, up: 0.07, down: 0.6 }

// The wrist that holds the mitt, in radians: at his chest, and hanging.
const HELD = { roll: 0.7, hinge: 0.45, deviation: -0.2 }
const HANGS = { roll: 0.7, hinge: 0.2, deviation: 0 }

// Half of them keep the knee on the throwing side up. It stays with the player.
export function kneeUp(actor) {
  const id = actor.playerId ?? 4 * ((actor.id >> 8) & 1) + 1
  return share(id, 0x2f63) < 0.5
}

// Put him on his knees at `release` seconds from letting the ball go. `pose` is any
// pose of his and keeps its small things, such as the fingers.
export function kneelingThrow(pose, actor, home, heading, release, { stature, build }) {
  const throwing = actor.throwingSide ?? 1
  const out = -throwing
  const up = kneeUp(actor)
  const at = (x, y, z) => point(home, heading, x * stature, y * stature, z * stature)

  // Side-on by some 50 degrees at the most, square as the ball goes, and a little past it.
  const back = ease(release, -0.92, -0.52) * (1 - ease(release, -0.24, 0.02))
  const past = ease(release, -0.03, 0.28) * (1 - ease(release, 0.5, 1.05))
  const form = up ? KNEE_UP : TWO_KNEES
  // His weight goes over the knee on the mitt's side with the throw.
  const over = ease(release, -0.2, 0.03) * (1 - ease(release, 0.45, 1))
  const hips = heading + throwing * (form.hips * back - 0.1 * past)
  const chest = heading + throwing * (form.turn * back - 0.38 * past)

  const thigh = 0.443 * stature
  const behind = KNEE.ahead - KNEE.hips - 0.03 * back + 0.02 * past
  const pelvis = at(throwing * (0.012 * back - form.slide * over), behind, 0)
  const flat = Math.hypot(KNEE.apart * stature - HIP_HALF * build, (KNEE.ahead - behind) * stature)
  pelvis.z = CATCHER.kneeHeight + Math.sqrt(thigh * thigh - flat * flat)
  const lean = 0.07 - 0.09 * back + 0.15 * past + 0.05 * ease(release, 0.4, 0.9) + form.bow * over
  const aside = out * form.lean * over
  const spine = KNEE.spine * stature
  const neck = point(pelvis, heading, spine * Math.sin(aside), spine * Math.sin(lean), spine * Math.cos(lean) * Math.cos(aside))

  const legs = [-1, 1].map((side) => {
    const hip = pelvis.clone().addScaledVector(across(hips), side * HIP_HALF * build)
    if (up && side === throwing) {
      const { apart, ahead, heel, toe } = KNEE.foot
      return legTarget(hip, at(side * apart, ahead, 0).setZ(soleHeight(heel)), heading + side * toe, heel, hips, thigh, side * 0.1)
    }
    const knee = at(side * KNEE.apart, KNEE.ahead, 0).setZ(CATCHER.kneeHeight)
    const rise = KNEE.ankle - CATCHER.kneeHeight
    const ankle = knee.clone().addScaledVector(forward(heading), -Math.sqrt(thigh * thigh - rise * rise)).setZ(KNEE.ankle)
    return legTarget(hip, ankle, heading + side * 0.06, KNEE.heel, hips, thigh, 0)
  })

  const length = 0.343 * stature
  const arm = (side, keys) => {
    const shoulder = point(neck, chest, side * 0.203 * build, 0, 0)
    return { shoulder, ...placed({ shoulder, spine: neck.clone().sub(pelvis), chest, side, length },
      keys) }
  }
  const throws = arm(throwing, curve(release + form.up * ease(release, -0.75, -0.55) * (1 - ease(release, -0.3, -0.12)) + form.down * Math.max(0, release - 0.05), ARM))
  const mitt = arm(out, curve(release - form.mitt * ease(release, -0.75, -0.5) * (1 - ease(release, -0.2, 0)), MITT))
  const bring = (own, side, hand, share, wide = 0.8) => {
    const pole = own.elbow.clone().sub(own.shoulder.clone().lerp(own.hand, 0.5)).normalize()
      .lerp(point(new V(), chest, side * wide, -0.3, -0.7).normalize(), share)
    own.hand.lerp(hand, share)
    own.elbow = joint(own.shoulder, own.hand, pole, length)
  }
  // Until the hands part the ball is at his chest, where he brought it from the catch.
  const held = 1 - ease(release, -0.84, -0.66)
  if (held) {
    const high = point(neck, chest, throwing * 0.02, 0.27, -0.1)
    bring(mitt, out, high, held)
    bring(throws, throwing, high.clone().addScaledVector(across(chest), throwing * 0.085), held, 0.25)
  }
  // With a knee up he tucks the mitt in at his belt, and lets it hang after the throw.
  const tuck = up ? ease(release, -0.34, -0.1) * (1 - ease(release, 0.2, 0.48)) : 0
  if (tuck) bring(mitt, out, point(pelvis, hips, -out * 0.02, 0.25, 0.1 * stature), tuck)
  // The bare hand comes back over the raised thigh, not through it.
  const clears = up ? ease(release, 0.34, 0.54) * (1 - ease(release, 0.62, 0.95)) : 0
  if (clears) bring(throws, throwing, point(pelvis, hips, throwing * 0.25, 0.3, 0.14 * stature), 0.85 * clears, 0.1)
  const grips = ease(release, -0.88, -0.72) * (1 - ease(release, 0, 0.1))
  const fingers = { ballGrip: grips, open: lerp(0.35, 0.05, grips), fist: 0 }
  const arms = pose.arms.map((own, i) => ({ ...own, ...(i === pose.gloveArm ? mitt : { ...throws, ...fingers }), guide: undefined }))
  const falls = ease(release, -0.5, -0.2)
  const glove = { ...pose.glove, close: 1 - 0.55 * ease(release, -0.8, -0.5), ...easeWrist(HELD, HANGS, falls), turn: 0 }
  return { ...pose, pelvis, neck, hips, chest, head: heading, look: 0.03, tip: 0, hipPitch: 0.05 * back, stride: 0, legs, arms, glove, received: false }
}
