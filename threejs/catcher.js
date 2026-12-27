import { Matrix4, Quaternion, Vector3 as V } from 'three'
import { segmentDistance } from './arms.js'
import { across, clamp, ease, forward, joint, lerp, path, point, turn } from './motion.js'
import { HIP_HALF, legTarget, soleHeight } from './legs.js'
import { BALL_RADIUS } from './ball-trail.js'
import { hbpBallAt, looseBall } from './hbp.js'
import { callAt } from './signs.js'
import { STRIKE_ZONE } from './strike-zone.js'
import { ballAt, poseAt } from './tracks.js'
import { easeWrist, wristFor } from './wrist.js'

// How a catcher sets up, receives, frames and blocks. Metres, seconds and
// radians. README.md, "How the catcher works", explains each in plain words.
export const CATCHER = Object.freeze({
  // A pitch crossing the plate this far off either side moves his near foot.
  // Anything closer he takes by swaying over planted feet.
  stepOutside: 0.1,
  sway: 0.17,
  step: [0.1, 0.34],
  stepTime: [0.1, 0.3],
  // Below this height at the mitt, or on a bounce, he blocks.
  blockHeight: 0.13,
  blockTime: [-0.25, -0.03],
  // For one that gets away he slides his whole body over behind it, up to this far, and starts sooner.
  slideMost: 0.55,
  slideTime: [-0.36, -0.1],
  smother: 0.5,
  blockDepth: -0.47,
  // The middle of a knee resting on its shin guard.
  kneeHeight: 0.125,
  // After release the mitt drops before it works up through the ball.
  drop: 0.05,
  dropTime: 0.13,
  // A frame is full from 2 cm inside the edge to 10 cm outside, and gone
  // 9 cm inside and 16 cm outside.
  frameInside: [0.09, 0.02],
  frameOutside: [0.1, 0.16],
  frameShift: 0.045,
  // A low pitch he carries farther, so it can be seen. The mitt is this far
  // under the ball this long before the catch, and never stops coming up.
  lowShift: 0.1,
  lowTime: 0.14,
  under: 0.1,
  underTime: 0.15,
  // He turns the mitt over, palm up, only for a ball this low at the mitt
  // that missed the zone by this much, down or down and to the side.
  palmUpHeight: 0.34,
  palmUpMiss: 0.1,
  frameRoll: 0.17,
  frameHinge: 0.38,
  // How far the fingers lie across his body for the lowest ball, in radians.
  // His elbow comes up as they do: thumb under with the elbow down would turn
  // the forearm farther than it goes.
  across: 1,
  elbowUp: 0.6,
  // The tilt of the fingers that sets the elbow while he holds the ball.
  heldTilt: -0.3,
  // The most the wrist cocks sideways, as a sine: 27 degrees.
  wristSide: 0.45,
  // The mitt finishes its small move, then holds dead still.
  frameTime: 0.08,
  stick: 0.33,
  // Bringing the bare hand from behind his leg to the ball.
  transfer: 0.38,
  // How far his elbow comes up on the way, in metres: it stays below his shoulder.
  elbowGather: -0.05,
  // With a runner stealing it comes up before the catch, and is there before
  // he lunges: any later and his elbow has to whip around his own chest.
  stealReach: [-0.65, -0.25],
  pullTime: [0, 0.2], // the ball from the catch to his chest, on a throw
  pullUp: 0.85, // how much of his lean is gone by then
  // How deep the ball meets the mitt in the export (three_replay).
  gloveDepth: -0.43,
  // For the sign his glove forearm lies across his belly, and he presses a
  // keypad on it this far up from the hand, with the bare hand this far off it.
  keypad: 0.19,
  pressFrom: [0.085, 0.055],
  // From the shoulder to the pocket, as a share of stature. Straight is 0.66.
  reach: 0.535,
  blockReach: 0.62,
})

const role = (actor) => (actor.fielding ? actor.id & 127 : 0)

// With a man on, or two strikes, a ball in the dirt costs something: a base
// or a batter running to first. Every catcher comes up into the ready crouch
// (Nathan, 2026-12-23, #639). So does one on an old reel without the count.
export function catcherStance(play, actor) {
  const before = play.pitch?.before
  if (!before || before.strikes >= 2 || before.bases?.some((id) => id != null)) return 'secondary'
  return kneels(actor) ? 'knee' : 'primary'
}

// Nearly every big-league catcher now receives on a knee with nobody on.
// Three in four do here. It stays with the player when he changes clubs.
export function kneels(actor) {
  const id = actor.playerId ?? 4 * ((actor.id >> 8) & 1) + 1
  return (Math.imul(id ^ 0x5bd1, 0x9e3779b1) >>> 16) % 4 !== 0
}

// Where the pitch passes a depth. Follow the recording as far as the pitch
// goes, then carry its last velocity on to the mitt.
function crossing(ball, y, until) {
  const i = ball.findIndex(([, p]) => p[1] <= y)
  if (i > 0 && ball[i][0] <= until + 1e-6) {
    let lo = ball[i - 1][0]
    let hi = ball[i][0]
    for (let n = 0; n < 24; n++) {
      const mid = (lo + hi) / 2
      if (ballAt(ball, mid).y > y) lo = mid
      else hi = mid
    }
    return { at: hi, point: ballAt(ball, hi) }
  }
  const at = until - 0.002
  const last = ballAt(ball, at)
  const v = last.clone().sub(ballAt(ball, at - 0.006)).multiplyScalar(1 / 0.006)
  if (v.y > -5) return null
  const dt = (last.y - y) / -v.y
  last.addScaledVector(v, dt)
  last.z -= 0.5 * 9.81 * dt * dt
  return { at: at + dt, point: last }
}

const band = (outside) =>
  ease(outside, -CATCHER.frameInside[0], -CATCHER.frameInside[1]) *
  (1 - ease(outside, ...CATCHER.frameOutside))

const reads = new WeakMap()
// Everything the catcher reads off the flight. It depends only on the
// recording, so any frame can be asked for in any order.
export function readPitch(play, event, contact) {
  const cached = reads.get(play)
  if (cached && cached.event === event && cached.contact === contact) return cached
  const { ball, pitch } = play
  const read = { event, contact, point: null, bounce: null, landed: false, block: false, frame: new V(), frameTime: CATCHER.frameTime, step: 0, borderline: 0 }
  reads.set(play, read)
  if (!ball?.length || pitch?.call === 'Pickoff') return read
  // A foul tip only brushes the bat: he catches it as any other pitch.
  const hit = pitch ? pitch.contact != null && pitch.call !== 'FoulTip' : true
  const struck = pitch?.hitBatter || pitch?.call === 'HitByPitch'
  // One that got away from him came to him long before he had it.
  const loose = pitch?.loose
  const held = !hit && !loose && event ? event.at : null
  const until = held ?? loose?.at ?? (hit ? contact : ball.at(-1)[0])
  const plate = crossing(ball, STRIKE_ZONE.plateY, until)
  if (!plate) return read
  // The sim stops a pitch where it lands. Hits on a batter fly on.
  const landed = !hit && !struck && !event && !loose && pitch && ball.at(-1)[1][2] < 0.05
  const mitt = held != null ? { at: event.at, point: event.point.clone() }
    : loose ? { at: loose.at, point: ballAt(ball, loose.at) } : crossing(ball, CATCHER.gloveDepth, until)
  // A ball hit over the plate never gets as far as his mitt.
  if (!mitt) return read
  read.plate = plate.point
  read.at = mitt.at
  read.point = mitt.point
  read.landed = Boolean(landed)
  // On a steal the event ends in a throw. He comes up through the ball.
  read.thrown = held != null && !event.receive
  read.block = landed || (!read.thrown && mitt.point.z < CATCHER.blockHeight)
  if (loose && ball.some(([at, [, , z]]) => at < loose.at && z < 0.06) && mitt.point.z < CATCHER.smother) {
    read.block = true
    read.slides = true
  }
  if (landed) {
    read.bounce = blockedBall(ball)
    read.at = read.bounce.meet
    read.point = read.bounce.point.clone().setZ(0.13)
  }
  const side = Math.sign(plate.point.x) || 1
  const wide = Math.abs(plate.point.x) - STRIKE_ZONE.halfWidth
  const high = plate.point.z - STRIKE_ZONE.top
  const low = STRIKE_ZONE.bottom - plate.point.z
  read.wide = wide
  read.high = high
  read.low = low
  if (wide > CATCHER.stepOutside)
    read.step = side * clamp(Math.abs(read.point.x) - 0.2, ...CATCHER.step)
  read.palmUp = held != null && !read.block && !read.thrown && low > 0 &&
    read.point.z < CATCHER.palmUpHeight && Math.hypot(Math.max(0, wide), low) > CATCHER.palmUpMiss
  // Frame only what could be called a strike.
  if (!read.block && !read.thrown && !read.palmUp && !loose) {
    const near = 1 - ease(Math.max(wide, high, low), ...CATCHER.frameOutside)
    read.corner = -side * band(wide) * near
    read.lift = band(low) * near
    read.top = band(high) * near
    // Bring a high strike down only a touch. Never let the mitt drift up.
    read.frame.set(read.corner, 0, read.lift - 0.35 * read.top)
    read.borderline = Math.min(1, read.frame.length())
    read.frame.multiplyScalar(CATCHER.frameShift).clampLength(0, CATCHER.frameShift)
    // A low pitch keeps coming up, no higher than just inside the zone.
    const room = Math.max(CATCHER.frameShift, STRIKE_ZONE.bottom + 0.03 - read.point.z)
    read.frame.z = lerp(read.frame.z, Math.min(CATCHER.lowShift, room), read.lift)
    read.frameTime = lerp(CATCHER.frameTime, CATCHER.lowTime, read.lift)
  }
  return read
}

// The sim stops a pitch where it lands. Carry it the last step into the
// catcher off one hop, then let it die in front of him. The first hop keeps
// the pace a ball in the dirt keeps in hbp.js. The rest is the viewer's own.
function blockedBall(ball) {
  const at = ball.at(-1)[0]
  const from = new V(...ball.at(-1)[1]).setZ(BALL_RADIUS)
  const v = ballAt(ball, at - 0.001).sub(ballAt(ball, at - 0.007)).multiplyScalar(1 / 0.006)
  v.set(0.62 * v.x, 0.62 * Math.min(v.y, -10), 0.44 * Math.abs(v.z))
  const flight = Math.max(0.004, (from.y - CATCHER.blockDepth) / -v.y)
  const point = from.clone().addScaledVector(v, flight)
  point.z = Math.max(BALL_RADIUS, point.z - 4.905 * flight * flight)
  const meet = at + flight
  return { at, from, v, meet, point, off: looseBall(point, [-0.5 * point.x, 1.5, 0.8], meet) }
}

// Where a ball in the dirt is once it has landed. Null on any other pitch.
export function dirtBallAt(play, event, contact, t) {
  const { bounce } = readPitch(play, event, contact)
  if (!bounce || t < bounce.at) return null
  if (t >= bounce.meet) return hbpBallAt(bounce.off, t)
  const dt = t - bounce.at
  const at = bounce.from.clone().addScaledVector(bounce.v, dt)
  return at.setZ(Math.max(BALL_RADIUS, at.z - 4.905 * dt * dt))
}

// He stays down for a pitch that ends in his mitt or in the dirt, and comes
// up when the ball is hit, thrown or off the batter.
export function catcherDown(play, actor, event, t, contact) {
  if (role(actor) !== 2) return 0
  if (event?.receive) return 1
  // Up and after a pitch that got away from him.
  const loose = play.pitch?.loose
  if (loose) return 1 - ease(t, loose.go - 0.08, loose.go + 0.3)
  // Another fielder's play, or a ball still in the dirt in front of him.
  if (!event && readPitch(play, event, contact).landed) return 1
  // To throw he comes up with the ball, and is on his feet half way to the release.
  if (event && readPitch(play, event, contact).thrown) {
    return 1 - ease(t, event.at - 0.03, event.at + 0.42 * (event.throwAt - event.at))
  }
  return 1 - ease(t, contact + 0.065, contact + 0.51)
}

// How long the picture must run for the held mitt and the hand to the ball.
export function catcherDone(play, event) {
  if (event?.receive) return event.at + readPitch(play, event, event.at).frameTime + CATCHER.stick + CATCHER.transfer
  const { bounce } = readPitch(play, event, play.pitch?.contact ?? 0)
  return bounce ? bounce.meet + 0.65 : 0
}

// The direction the mitt faces. `fingers` turns them from straight up, toward
// the glove side or, below zero, across the body. Half a turn is straight down.
function mittFrame(heading, out, fingers, yaw, pitch) {
  const lean = out * fingers
  const f = across(heading).multiplyScalar(Math.sin(lean)).setZ(Math.cos(lean))
  const pocket = forward(heading + yaw).multiplyScalar(Math.cos(pitch)).setZ(Math.sin(pitch))
  f.addScaledVector(pocket, -f.dot(pocket)).normalize()
  const x = pocket.negate()
  return new Matrix4().makeBasis(x, f.clone().cross(x), f)
}

// The same mitt from the way the palm faces and roughly where the fingers go.
function palmFrame(palm, fingers) {
  const f = fingers.clone().addScaledVector(palm, -fingers.dot(palm)).normalize()
  const x = palm.clone().negate()
  return new Matrix4().makeBasis(x, f.clone().cross(x), f)
}

// The mitt on a straight wrist, rolled about the forearm from thumb up:
// a quarter turn is palm up, less a quarter is palm down.
function rolled(forearm, throwing, roll) {
  const thumb = new V(0, 0, 1).addScaledVector(forearm, -forearm.z).normalize()
  const palm = forearm.clone().cross(thumb).multiplyScalar(throwing * Math.cos(roll)).addScaledVector(thumb, Math.sin(roll))
  return palmFrame(palm, forearm)
}

// Turn the mitt over from `a` to `b` as a forearm does it, and bend the wrist
// from the one to the other on the way. A blend of the two could go round
// either way, and through a wrist that is bent double. While the forearm is on
// the move it must not steer an end of the turn that is behind him: `left` and
// `leaving` put a plain hand there in place of `a` and of `b`.
function rollOver(a, b, forearm, throwing, u, left, leaving) {
  const zero = rolled(forearm, throwing, 0).transpose()
  const [from, to] = [[a, -0.75 * Math.PI, -Math.PI, left], [b, Math.PI / 2, Math.PI / 2, leaving]].map(([frame, near, plain, w]) => {
    const palm = new V(-1, 0, 0).transformDirection(frame).transformDirection(zero)
    // The palm at no roll is -x here, and the thumb is along y, up or down by his hand.
    const roll = turn(near, Math.atan2(throwing * palm.y, -palm.x), 1)
    const wrist = new Quaternion().setFromRotationMatrix(rolled(forearm, throwing, roll).transpose().multiply(frame))
    return { roll: lerp(roll, plain, w), wrist: wrist.slerp(new Quaternion(), w) }
  })
  return rolled(forearm, throwing, lerp(from.roll, to.roll, u))
    .multiply(new Matrix4().makeRotationFromQuaternion(bend(from.wrist, to.wrist, u)))
}

// From one bend of the wrist to another by way of a straight hand. A slerp takes the
// short way round, and for two bends far apart that way can change between two frames.
function bend(a, b, u) {
  const [p, q] = [a, b].map((e) => e.toArray().map((v) => (e.w < 0 ? -v : v)))
  return new Quaternion(...p.map((v, i) => lerp(v, q[i], u))).normalize()
}

// A wrist bends back a long way but only a little to either side. Swing the
// fingers toward the forearm's own line until that sideways bend is one a
// wrist can make. A forearm pointing at the pitcher leaves them free.
function withinWrist(fingers, forearm, heading, out, side = CATCHER.wristSide) {
  const along = Math.atan2(out * forearm.dot(across(heading)), forearm.z)
  const flat = Math.hypot(forearm.dot(across(heading)), forearm.z)
  const free = Math.PI - (Math.PI - Math.asin(Math.min(1, side / Math.max(flat, side)))) * ease(flat, 0.45, 0.72)
  return along + clamp(turn(along, fingers, 1) - along, -free, free)
}

const mix = (a, b, u) => a.clone().lerp(b, u)

// Keep the back its own length.
function straighten(pelvis, neck, spine) {
  const back = neck.clone().sub(pelvis).setLength(spine)
  neck.copy(pelvis).add(back)
}

// He goes after a pitch that got away bent low, and comes up as he gets his speed.
export function chaseLow(pose, play, actor, t) {
  const loose = play.pitch?.loose
  if (!loose) return
  const got = play.catches?.find((c) => c.id === actor.id)?.at ?? actor.track.at(-1)[0]
  const low = ease(t, loose.go - 0.08, loose.go + 0.3) * (1 - ease(t, loose.go + 0.6, loose.go + 1.3)) * (1 - ease(t, got - 0.5, got - 0.2))
  const way = poseAt(actor.track, t + 0.15).position.sub(poseAt(actor.track, t).position).setZ(0)
  if (low <= 0 || way.length() < 1e-3) return
  const axis = new V(0, 0, 1).cross(way.normalize())
  const bend = 0.42 * low * ease(way.dot(forward(pose.hips)), -0.2, 0.7)
  const { pelvis } = pose
  const over = (v) => v.sub(pelvis).applyAxisAngle(axis, bend).add(pelvis)
  over(pose.neck)
  for (const arm of pose.arms) for (const v of new Set([arm.shoulder, arm.elbow, arm.hand])) over(v)
}

// Draw the catcher over the ordinary fielder's pose, by `down`.
export function receivePitch(pose, play, actor, event, t, contact, style, settle) {
  const down = catcherDown(play, actor, event, t, contact)
  if (!down) return
  const read = readPitch(play, event, contact)
  const stance = catcherStance(play, actor)
  const { stature, build } = style
  const throwing = pose.gloveArm === 0 ? 1 : -1
  const out = -throwing
  const root = new V(...actor.track[0][1])
  const heading = Math.atan2(-root.y, root.x)
  const at = (x, y, z) => point(root, heading, x, y, z)
  const squat = ((actor.playerId ?? 4 * style.team) % 5 - 2) / 2
  const knee = stance === 'knee'
  const ready = stance === 'secondary'
  const caught = read.point ? t - read.at : -10
  const sees = read.point ? ease(t, 0.06, read.at - 0.03) : 0
  const blocks = read.block ? ease(caught, ...(read.slides ? CATCHER.slideTime : CATCHER.blockTime)) : 0

  // Before the pitcher starts he calls the pitch.
  const { hold: call, press } = t < 0 ? callAt(play, t) : { hold: 0, press: 0 }

  // After the hold he brings the ball to his chest and the bare hand to it.
  const held = read.frameTime + CATCHER.stick
  const gather = event?.receive && !read.block ? ease(caught, held, held + CATCHER.transfer) : 0

  // To throw he takes the ball to his chest at once, on the side of his
  // throwing arm, and comes up out of his lean as he does.
  const pull = read.thrown ? ease(caught, ...CATCHER.pullTime) : 0

  // Small shifts of weight between signs, done before the pitcher strides.
  const rock = (1 - ease(t, -0.85, -0.12)) *
    Math.sin((3.6 + 0.4 * squat) * t + squat + (play.index ?? 0) * 1.7)

  // Sway to a pitch near the zone. For a wide one the near foot goes first.
  const wide = read.point ? read.point.clone().sub(root).dot(across(heading)) : 0
  const stepped = ease(t, ...CATCHER.stepTime)
  const stepSide = Math.sign(read.step)
  // Behind a ball that gets away he puts his body, not only his mitt.
  const sway = clamp(0.62 * wide, -CATCHER.sway, CATCHER.sway) * sees +
    0.62 * read.step * ease(t, CATCHER.stepTime[0] + 0.03, CATCHER.stepTime[1] + 0.06)
  const kneels = read.slides ? clamp(wide, -CATCHER.slideMost, CATCHER.slideMost) : sway
  // A steal pulls him up and forward onto the ball.
  const pop = read.thrown ? ease(t, read.at - 0.2, read.at) : 0

  const back = knee ? -0.1 : ready ? -0.17 : -0.15
  const seat = knee ? 0.452 : ready ? 0.497 - 0.021 * squat : 0.405 - 0.012 * squat
  const lean = knee ? 0.42 : ready ? 0.45 : 0.4
  // For a pitch over his head he comes up over his knees.
  const tall = read.point ? sees * ease(read.point.z, 1.2, 1.5) : 0
  const pelvis = at(0.034 * rock + sway * (1 - 0.6 * tall), back + 0.2 * pop + 0.17 * tall, (seat + 0.08 * pop + 0.08 * tall) * stature)
  const spine = 0.512 * stature
  const neck = point(pelvis, heading, 0.012 * rock, Math.sin(lean) * spine, Math.cos(lean) * spine)
  // The target stays below his chin.
  const chin = neck.z - 0.07
  // Turn the glove shoulder a little toward the pitcher.
  const open = 0.13 * throwing * (1 - blocks)
  // His glove shoulder goes round toward second with the ball.
  const chest = heading + open + 0.45 * throwing * pull
  const shoulderAt = (side) => point(neck, chest, side * 0.203 * build, 0, 0)

  // The knee on the dirt stays put. His hips ride over it, one thigh away.
  const hipOffset = across(heading).multiplyScalar(HIP_HALF * build)
  const thigh = 0.443 * stature
  const planted = at(out * 0.15, 0.19 * stature, CATCHER.kneeHeight)
    .addScaledVector(across(heading), stepSide === out ? read.step * stepped : 0)
  // They go no farther to the side of it than the thigh reaches, and for a ball
  // over his head only half that: any farther and they drop instead of rising.
  const highReach = read.point ? sees * ease(read.point.z / stature, 1, 1.3) : 0
  const sit = () => {
    if (!knee) return
    const gap = pelvis.clone().addScaledVector(hipOffset, out).sub(planted)
    const far = Math.max(0, 1 - lerp(1, 0.5, highReach) * thigh / Math.hypot(gap.x, gap.y))
    const back = new V(far * gap.x, far * gap.y, 0)
    for (const p of [pelvis, neck, gap]) p.sub(back)
    const flat = Math.hypot(gap.x, gap.y)
    const rise = Math.sqrt(Math.max(thigh * thigh - flat * flat, 0.09 * thigh * thigh)) - gap.z
    pelvis.z += rise
    neck.z += rise
  }
  sit()

  // Bend from the hips until the ball is a relaxed arm's length away. The
  // elbow then keeps its bend, and the chest goes to the ball.
  if (read.point && !read.block) {
    const from = { pelvis: pelvis.clone(), neck: neck.clone() }
    for (let i = 0; i < 4; i++) {
      const gap = read.point.clone().sub(shoulderAt(out))
      const over = Math.max(0, gap.length() - CATCHER.reach * stature)
      const pull = gap.setLength(Math.min(over, 0.42))
      // Most of it comes from the waist, the rest from sinking the hips.
      neck.add(pull)
      pelvis.add(new V(0.42 * pull.x, 0.42 * pull.y, Math.max(-0.05 * stature, 0.2 * pull.z)))
      straighten(pelvis, neck, spine)
      sit()
    }
    // He straightens up again as he takes the ball out.
    const bent = sees * (1 - gather) * (1 - CATCHER.pullUp * pull)
    pelvis.lerpVectors(from.pelvis, pelvis, bent)
    neck.lerpVectors(from.neck, neck, bent)
    straighten(pelvis, neck, spine)
    sit()
  }
  if (blocks) {
    // Hips low, back round, chest out over the mitt.
    const low = at(kneels, -0.24, 0.4 * stature)
    pelvis.lerp(low, blocks)
    neck.lerp(point(low, heading, 0, 0.375 * stature, 0.345 * stature), blocks)
    straighten(pelvis, neck, spine)
    // For a ball well in front or to the side his chest goes down after it.
    for (let i = 0; i < 4 && read.point; i++) {
      const gap = read.point.clone().sub(shoulderAt(out))
      const over = Math.max(0, gap.length() - CATCHER.blockReach * stature)
      const pull = gap.setLength(Math.min(over, 0.3) * blocks)
      neck.add(pull)
      pelvis.add(new V(0.6 * pull.x, 0.6 * pull.y, 0))
      straighten(pelvis, neck, spine)
    }
  }

  // Feet. The knee that is down lies behind him on its toes.
  function foot(side) {
    const glove = side === out
    const own = settle[side > 0 ? 1 : 0]
    const half = knee ? (glove ? 0.13 : 0.4) : ready ? 0.3 + 0.027 * squat : 0.238 + 0.014 * squat
    const ahead = knee ? (glove ? -0.235 : 0.13) : ready ? (glove ? 0.075 : -0.045) : 0.03
    let ankle = at(side * (half + own.lateral), ahead + own.ahead, soleHeight(own.heel) + own.lift)
    let heel = own.heel
    let toe = heading + side * (knee && !glove ? 0.62 : 0.44)
    let spread = side * (knee ? (glove ? 0.02 : 0.1) : 0.1)
    if (knee && glove) {
      ankle = at(side * half, ahead * stature, 0.207)
      heel = 1.42
      toe = heading + side * 0.12
    }
    if (stepSide === side) {
      const lift = knee && glove ? 0 : 0.055
      ankle.addScaledVector(across(heading), read.step * stepped)
      ankle.z += lift * Math.sin(Math.PI * stepped)
    }
    if (blocks) {
      // The leg that pushed him over trails out to the side, nearly straight, until he gathers it in.
      const trails = ease(-side * kneels, 0.12, 0.35) * (read.slides ? 1 - ease(caught, 0.05, 0.3) : 0)
      const kneel = at(kneels + side * (0.27 + 0.42 * trails), lerp(-0.445, -0.2, trails) * stature,
        lerp(0.207, soleHeight(0.5), trails))
      ankle.lerp(kneel, blocks)
      ankle.z += 0.04 * Math.sin(Math.PI * blocks) * (knee && glove ? 0 : 1)
      heel = lerp(heel, lerp(1.42, 0.5, trails), blocks)
      toe = lerp(toe, heading + side * lerp(0.34, 0.8, trails), blocks)
      spread = lerp(spread, side * 0.12, blocks)
    }
    return { ankle, heel, toe, spread }
  }

  const legs = [-1, 1].map((side) => {
    const mine = foot(side)
    const own = pose.legs[side > 0 ? 1 : 0]
    const hip = pelvis.clone().addScaledVector(hipOffset, side)
    if (knee && side === out) {
      // Open the leg just enough to put the knee on its spot.
      const axis = mine.ankle.clone().sub(hip).normalize()
      const bend = planted.clone().sub(hip)
      bend.addScaledVector(axis, -bend.dot(axis))
      const toward = turn(heading, Math.atan2(bend.y, -bend.x), 1)
      mine.spread = lerp(toward - mine.toe, mine.spread, blocks)
    }
    if (down === 1)
      return legTarget(hip, mine.ankle, mine.toe, mine.heel, heading, 0.443 * stature, mine.spread)
    // Pick the shoe up on the way to where the live play puts it.
    const u = 1 - down
    const ankle = mix(mine.ankle, own.print, u)
    const gap = Math.hypot(own.print.x - mine.ankle.x, own.print.y - mine.ankle.y)
    ankle.z += 0.09 * Math.sin(Math.PI * u) * ease(gap, 0.01, 0.12)
    return legTarget(mix(hip, own.hip, u), ankle, turn(mine.toe, own.toe, u),
      lerp(mine.heel, own.pitch, u), turn(heading, pose.hips, u), 0.443 * stature,
      lerp(mine.spread, own.opening, u), own.clear)
  })

  // The mitt. Show a steady target in the zone, let it drop at release,
  // then come up and in through the ball.
  const show = ease(t, -2.1, -0.87)
  const goal = read.plate ?? new V(0, 0, 0.72)
  const target = at(
    clamp(0.75 * goal.x, -0.15, 0.15),
    0.44,
    Math.min(clamp(goal.z - 0.02, STRIKE_ZONE.bottom + 0.09, STRIKE_ZONE.top - 0.14), chin),
  )
  // Waiting, his forearm lies on his thigh and the mitt hangs between his legs.
  const rest = at(out * 0.1, 0.35, 0.335)
  const shown = mix(rest, target, show)
  const mid = STRIKE_ZONE.bottom + 0.5 * STRIKE_ZONE.height
  // For the sign the mitt hangs in front of his belly, across his body.
  let mitt = call ? mix(shown, at(throwing * 0.17, 0.33, 0.64 * neck.z), call) : shown
  if (read.point && t > 0) {
    const drop = target.clone().setZ(target.z - CATCHER.drop)
    const meet = read.point
    const from = new V(1.5 * read.frame.x, -0.035, 1.5 * Math.max(0, read.frame.z))
    // Even a strike down the middle is met from slightly underneath.
    from.z = Math.max(from.z, 0.022 * (1 - ease(meet.z, mid, STRIKE_ZONE.top)))
    if (read.block) from.set(0, -0.03, 0)
    const approach = meet.clone().sub(from)
    if (read.block) approach.z = meet.z
    // A block gets down early and waits there.
    const lift = read.lift ?? 0
    const deep = read.palmUp ? 0.6 : lift
    const early = read.block ? 0.06 : lerp(0.055, CATCHER.underTime, deep)
    approach.z = Math.min(approach.z, meet.z - CATCHER.under * deep)
    const end = meet.clone().add(read.frame)
    const still = new V()
    const through = end.clone().sub(approach).multiplyScalar(0.62 / (early + read.frameTime))
    // Going under a low one, he never stops on the way down or at the ball.
    const falling = approach.clone().sub(drop).multiplyScalar(deep / Math.max(0.1, read.at - early - CATCHER.dropTime))
    mitt = path(t, [
      [0, target, still],
      [CATCHER.dropTime, drop, falling],
      [read.at - early, approach, through.clone().multiplyScalar(1 - deep)],
      [read.at, meet, through.multiplyScalar(1 + 0.6 * lift)],
      [read.at + read.frameTime, end, still],
      [read.at + 10, end, still],
    ])
  }
  const chestHigh = point(neck, chest, throwing * 0.02, 0.27, -0.1)
  if (gather) {
    mitt = mix(mitt, chestHigh, gather)
  }

  if (pull) mitt = mix(mitt, point(neck, chest, throwing * 0.05, 0.27, -0.14), pull)

  // From behind his leg the hand comes straight up past the hip, then
  // forward over the thigh. It never goes through the leg.
  const front = forward(heading)
  function around(from, to, u) {
    const { hip, knee: cap } = legs[throwing > 0 ? 1 : 0]
    const top = Math.max(hip.z, cap.z)
    const up = from.clone().addScaledVector(across(heading), throwing * 0.18).setZ(top + 0.15)
    const over = mix(from, to, 0.7).addScaledVector(across(heading), throwing * 0.05).setZ(top + 0.22)
    const [a, b, c] = [mix(from, up, u), mix(up, over, u), mix(over, to, u)]
    return mix(mix(a, b, u), mix(b, c, u), u)
  }

  // The bare hand is a fist, put away behind him in every stance: behind the
  // shin guard and below the thigh (Nathan, 2026-12-23). It comes out only for
  // the ball, a block or a steal.
  const leg = legs[throwing > 0 ? 1 : 0]
  const [behind, beside] = knee ? [0.13, 0.06] : ready ? [0.17, 0.03] : [0.13, 0.13]
  const hidden = leg.ankle.clone().addScaledVector(front, -behind).addScaledVector(across(heading), throwing * beside)
  hidden.z += 0.17 * stature
  let fist = hidden.clone()
  const cover = mitt.clone().addScaledVector(front, -0.13)
  cover.z += 0.06
  if (blocks) fist = around(fist, cover, blocks)
  // How far the hand has come from there to the mitt, and where it meets it:
  // beside the pocket for a held ball, behind the mitt for one to throw.
  const bring = read.thrown ? ease(caught, ...CATCHER.stealReach) : gather
  const meets = read.thrown
    ? mitt.clone().addScaledVector(front, -0.165).addScaledVector(across(heading), throwing * 0.035)
    : chestHigh.clone().addScaledVector(across(chest), throwing * 0.085).addScaledVector(front, 0.01)
  if (read.thrown) meets.z -= 0.035
  if (bring) fist = around(hidden, meets, bring)
  // To the keypad on the outside of his glove forearm, and off it again.
  const keypad = mitt.clone().addScaledVector(across(heading), out * CATCHER.keypad)
    .addScaledVector(front, lerp(...CATCHER.pressFrom, press))
  keypad.z += 0.05
  if (call) fist = around(hidden, keypad, call)

  // For a ball near the dirt that nobody could call a strike he turns the mitt
  // over, and turns it back as he brings the ball in.
  const over = read.palmUp ? ease(t, 0.05, read.at - 0.04) * (1 - gather) : 0

  // High in the zone the fingers point up. Lower, they lie across his body
  // with the thumb under the ball. Only a ball near the dirt that nobody could
  // call a strike makes him turn it over, by way of thumb up.
  const height = read.point && t > 0 && !read.palmUp ? lerp(target.z, read.point.z, sees) : target.z
  const work = read.point ? ease(caught, -0.05, read.frameTime) : 0
  const hinge = CATCHER.frameHinge * (read.lift ?? 0) * sees * (1 - work)
  const fingers = lerp(-0.5, -0.16 - CATCHER.across * (1 - ease(height, 0.27, 0.93)), show) - hinge
  // Keep the bare arm inside its reach. The mitt always meets the ball.
  const roll = 0.03 * blocks
  function armAt(side, hand) {
    const glove = side === out
    const shoulder = shoulderAt(side)
    shoulder.z -= roll
    shoulder.addScaledVector(front, 0.05 * blocks)
    if (!glove) {
      const span = hand.clone().sub(shoulder).clampLength(0, 0.635 * stature)
      hand = shoulder.clone().add(span)
    }
    // Elbow out and under. Behind the leg the bare elbow points back.
    const elbowFor = (hand, behind, block = blocks) => {
      const pole = point(new V(), heading, side * lerp(glove ? 0.95 : 0.7, 0.7, behind), lerp(-0.12, -0.5, behind),
        lerp(-0.8, -0.1, behind))
      // With the ball at his chest it hangs the same after every pitch. Left up
      // from a low one, it bends his wrist too far for as long as he holds it.
      const tilt = lerp(fingers, CATCHER.heldTilt, gather)
      if (glove) pole.z = lerp(lerp(-0.8, CATCHER.elbowUp, clamp(-tilt / 1.4, 0, 1)), -0.35, call)
      // Palm up, the elbow comes in behind the mitt, by way of below it.
      if (glove) pole.lerp(point(new V(), heading, side * 0.12, -0.9, -0.35), over).z -= 0.5 * Math.sin(Math.PI * over)
      if (block) pole.lerp(point(new V(), heading, side * 0.75, -0.55, -0.1), block)
      const clear = clearance(shoulder, hand, pole, legs, side, heading, stature, build, !glove && !behind)
      return joint(shoulder, hand, clear, 0.343 * stature)
    }
    const moved = bring || blocks || call
    if (glove || !moved) return { shoulder, hand, elbow: elbowFor(hand, glove ? 0 : 1) }
    // Bringing the hand out from behind his leg, the elbow goes from its one
    // place to the other by way of a spot out behind him.
    const there = bring ? elbowFor(meets, 0) : call ? elbowFor(keypad, 0) : elbowFor(cover, 1, 1)
    const wish = mix(elbowFor(hidden, 1, 0), there, moved)
      .add(point(new V(), heading, side * 0.3, -0.3, gather ? CATCHER.elbowGather : 0.3).multiplyScalar(Math.sin(Math.PI * moved)))
    return { shoulder, hand, elbow: joint(shoulder, hand, wish.sub(shoulder.clone().lerp(hand, 0.5)), 0.343 * stature) }
  }
  const gloveIndex = pose.gloveArm
  const mine = []
  mine[gloveIndex] = armAt(out, mitt)
  mine[1 - gloveIndex] = armAt(throwing, fist)

  // The pocket turns in from the corner, or up from the knees, as he catches.
  const corner = read.corner ?? 0
  const yaw = CATCHER.frameRoll * corner * (work - 0.4 * sees)
  const tip = 0.05 + 0.16 * (read.lift ?? 0) * (work - 0.5 * sees) - 0.1 * (read.top ?? 0) * work
  const forearm = mine[gloveIndex].hand.clone().sub(mine[gloveIndex].elbow).normalize()
  let frame = mittFrame(heading, out, withinWrist(fingers, forearm, heading, out), yaw, tip)
  if (blocks) {
    // On a wide one the arm comes down aslant, and the mitt with it.
    const down = withinWrist(-Math.PI * 0.97, forearm, heading, out, 0.35)
    frame = blend(frame, mittFrame(heading, out, down, 0, -0.12), blocks)
  }
  if (call) frame = blend(frame, mittFrame(heading, out, -1.5, 0, -0.1), call)
  if (gather) frame = blend(frame, mittFrame(heading, out, -0.75, throwing * 0.75, 0.42), gather)
  if (over) {
    // The hand rolls over about his forearm: palm to the pitcher, then thumb
    // up as in a handshake, then palm up with the fingers down along the
    // forearm. The lower the ball, the flatter the palm. A ball on his glove
    // side is met with the fingers out and the thumb on top.
    const tilt = lerp(1, 0.5, ease(read.point.z, 0.13, 0.33))
    const palm = front.clone().multiplyScalar(Math.cos(tilt)).setZ(Math.sin(tilt))
    const aside = 0.8 * ease(out * wide, 0.05, 0.4)
    const down = across(heading).multiplyScalar(out * aside).setZ(-0.6).addScaledVector(forearm, 1)
    frame = rollOver(frame, palmFrame(palm, down), forearm, throwing, over,
      ease(over, 0, 0.3) * (1 - ease(gather, 0.1, 0.6)), ease(gather, 0, 0.5))
  }

  // Eyes on the ball with a level, quiet head.
  // When it gets away from him he looks round for it.
  const lost = play.pitch?.loose ? ease(caught, 0.06, 0.3) : 0
  const seen = t <= 0 || !read.point ? new V(...play.ball[0][1]) : ballAt(play.ball, lost ? t : Math.min(t, read.at))
  const sight = seen.sub(neck)
  const away = clamp(Math.sin(Math.atan2(sight.y, -sight.x) - heading), -1, 1) * ease(Math.hypot(sight.x, sight.y), 0.5, 5)
  const head = heading + clamp(0.8 * away, -lerp(0.3, 1, lost), lerp(0.3, 1, lost))
  let look = lerp(-0.02, clamp(((read.point?.z ?? 0.7) - 0.95) * 0.5, -0.34, 0.02), sees)
  look = lerp(look, lerp(-0.62, -0.25, lost), blocks)
  // A look down at the keypad.
  look = lerp(look, -0.55, call)

  // The wrist that holds the mitt so, before any of him starts to get up.
  const wrist = wristFor({ pelvis, neck }, { ...pose.arms[gloveIndex], ...mine[gloveIndex] },
    out, stature, frame, { roll: 1.5, hinge: 0.4 })
  const { glove } = pose
  const u = 1 - down
  if (event?.receive) glove.close = ease(caught, -0.012, 0.05)
  else if (read.block) glove.close = 0

  pose.pelvis.lerpVectors(pelvis, pose.pelvis, u)
  pose.neck.lerpVectors(neck, pose.neck, u)
  pose.hips = turn(heading, pose.hips, u)
  pose.chest = turn(chest, pose.chest, u)
  pose.head = turn(head, pose.head, u)
  pose.look = lerp(look, pose.look, u)
  pose.hipPitch = lerp(0.12, pose.hipPitch ?? 0, u)
  pose.legs = legs
  for (const i of [0, 1]) {
    const arm = pose.arms[i]
    const own = mine[i]
    arm.shoulder.lerpVectors(own.shoulder, arm.shoulder, u)
    arm.hand.lerpVectors(own.hand, arm.hand, u)
    arm.elbow.lerpVectors(own.elbow, arm.elbow, u)
    if (i === gloveIndex) continue
    // Open the fist only when it reaches the ball.
    const fisted = down * (1 - bring) * (1 - call)
    arm.fist = fisted
    arm.open = lerp(arm.open ?? 0.35, bring ? 0.3 : 0.25 * call, down)
    arm.roll = lerp(arm.roll ?? 0, 0, down)
    arm.hinge = lerp(arm.hinge ?? 0, 0, down)
  }
  Object.assign(glove, easeWrist(wrist, glove, u))
  glove.turn = 0
  // fieldingAt leaves the mitt alone: it is already on the recorded ball.
  pose.received = down === 1 && Boolean(event?.receive)
}

function blend(a, b, u) {
  const x = new V(), y = new V(), z = new V(), p = new V(), q = new V(), r = new V()
  a.extractBasis(x, y, z)
  b.extractBasis(p, q, r)
  // Go around by the glove side when the two fingers directions oppose.
  const f = z.lerp(r, u).addScaledVector(y, -0.6 * Math.sin(Math.PI * u) * ease(-z.dot(r), 0, 0.9)).normalize()
  const back = x.lerp(p, u)
  back.addScaledVector(f, -back.dot(f)).normalize()
  return new Matrix4().makeBasis(back, f.clone().cross(back), f)
}

// Turn the elbow about the line from shoulder to hand, outward from its
// natural place, until the arm clears both legs.
function clearance(shoulder, hand, pole, legs, side, heading, stature, build, tucks) {
  const axis = hand.clone().sub(shoulder).normalize()
  const flat = pole.clone().addScaledVector(axis, -pole.dot(axis)).normalize()
  const want = (0.135 + 0.02) * build
  const short = (angle) => {
    const turned = flat.clone().applyAxisAngle(axis, angle)
    const elbow = joint(shoulder, hand, turned.clone(), 0.343 * stature)
    let miss = 0
    for (const { hip, knee, ankle } of legs)
      for (const [a, b] of [[hip, knee], [knee, ankle]])
        miss += Math.max(0, want - segmentDistance(shoulder, elbow, a, b)) ** 2 +
          Math.max(0, want - segmentDistance(elbow, hand, a, b)) ** 2
    return { miss, turned }
  }
  // Weigh every place by how clear it is, so the elbow glides between them.
  const sum = new V()
  const outward = across(heading).multiplyScalar(side)
  const [N, W, K, O] = tucks ? [14, 400, 0.3, 0.8] : [6, 260, 0.5, 0.8]
  for (let i = -N; i <= N; i++) {
    const { miss, turned } = short(i * 0.14)
    sum.addScaledVector(turned, Math.exp(-W * miss - K * Math.abs(i) + O * outward.dot(turned)))
  }
  return sum.lengthSq() > 1e-12 ? sum.normalize() : flat
}

