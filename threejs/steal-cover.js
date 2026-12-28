import { across, angle, clamp, course, ease, forward, joint, lerp, point, turn } from './motion.js'
import { airborne, legTarget, withinReach } from './legs.js'
import { stealSlide } from './field-slide.js'
import { poseAt } from './tracks.js'
import { Vector3 as V } from 'three'

// The man who covers second or third on a steal (#655). He shuffles toward
// the bag square to the hitter, sprints once the pitch has gone by, and
// straddles the bag with his chest to the throw. He leaves the straddle only
// for a throw he cannot reach from it. The recorded route, catch and tag set
// every time here. Distances are metres.
const BRAKE = 0.32 // s after the recorded arrival that his body comes to rest
const STANCE = { width: 0.41, feet: -0.12, hips: -0.36 } // from the bag, along the way he faces
const REACH = { glove: 0.55, bare: 0.3, ahead: 0.3, behind: 0.08 } // taken without a step
const FRONT_EDGE = 0.24 // from the middle of the bag toward the runner
// For a low throw, or with time in hand, he goes down on the knee of his throwing
// side, and stays there until he has shown the ball (see MOTION-REFERENCES.md).
// Once he has made the tag he steps back off the runner's path, to the side he already
// has his back to: the runner slides on past the bag there and then gets up on it (#1024).
const OFF_PATH = { far: 0.8, from: 0.05, step: 0.26, next: 0.15, knee: 0.1 }
const KNEEL = { low: 0.9, time: 0.3, hips: 0.5, lean: 0.9, out: 0.27, foot: -0.42, side: 0.3, ankle: 0.207, heel: 1.42 }
const READ = 0.22 // s after the catcher lets go that he can move with the throw
const LAG = 0.2 // how far the back foot stays behind on a step out to a throw

// He gets to a wide throw, and back again, in shuffle steps. One each is
// enough for a short way. For more, both feet land once in between, near
// enough to his hips for his legs to reach. Each step is when it starts and
// lands, as shares of the time, and how much of the way the foot has then done.
const ONE_STEP = 0.9
const SHORT = [[[0, 0.62, 1]], [[0.36, 1, 1]]]
const LONG = [[[0, 0.28, 0.33], [0.5, 0.8, 1]], [[0.27, 0.54, 0.71], [0.7, 1, 1]]]
function shuffle(u, distance, leads) {
  const steps = (distance > ONE_STEP ? LONG : SHORT)[leads ? 0 : 1]
  let done = 0
  let lift = 0
  let last = 0
  for (const [from, to, share] of steps) {
    const swing = ease(u, from, to)
    done += (share - last) * swing
    lift += Math.sin(Math.PI * swing)
    last = share
  }
  return { done, lift }
}

const smooth = (t, from, length) => ease(t, from, from + Math.max(length, 0.02))

const plans = new WeakMap()
export function stealCover(play, actor, event, base = 27.432) {
  if (!actor.fielding || event?.actor !== actor || event.tags?.length !== 1 || event.throwAt != null ||
      !play.pitch || play.pitch.contact != null) return null
  if (plans.has(event)) return plans.get(event)
  const runner = play.actors.find((a) => a.id === event.tags[0].runner)
  const slide = stealSlide(play, runner)
  const plan = slide && layOut(play, actor, event, slide, base)
  plans.set(event, plan)
  return plan
}

function layOut(play, actor, event, slide, base) {
  const d = base / Math.SQRT2
  const bag = play.pitch.before.bases.indexOf(event.tags[0].runner) ? new V(-d, d) : new V(0, 2 * d)
  const { track } = actor
  const { at } = event
  const tag = event.tags[0].at
  const lane = angle(bag.clone().sub(slide.from ? new V(0, 2 * d) : new V(d, d)))
  // Face 45 degrees off the runner's path, on the side the throw comes from.
  // At second that is square to the catcher. At third it is toward the
  // mound, so that neither foot is in the runner's way.
  const back = lane + Math.PI
  const face = back + Math.sign(turn(0, angle(bag.clone().negate()) - back, 1)) * Math.PI / 4
  const out = forward(face)
  const right = across(face)
  const path = forward(lane)
  const aside = path.clone().multiplyScalar(out.dot(path)).sub(out).normalize()
  const glove = (event.throwingSide ?? 1) > 0 ? -1 : 1

  // The recorded run stops dead at full speed. Start to brake before it
  // ends and finish after it, a little behind the bag.
  const root = (t) => poseAt(track, t).position.setZ(0)
  const arrive = track.find(([, p]) => bag.distanceTo(new V(...p)) < 0.02)?.[0] ?? at
  const rest = Math.max(arrive + 0.05, Math.min(arrive + BRAKE, at - 0.12))
  const brake = 2 * arrive - rest
  const from = root(brake)
  const stop = bag.clone().addScaledVector(out, STANCE.hips)
  const run = from.distanceTo(bag)
  const center = (t) => {
    if (t <= brake) return root(t)
    const u = clamp((t - brake) / (rest - brake), 0, 1)
    return from.clone().lerp(stop, run ? u * (2 - u) : 1)
  }

  const plate = play.catches?.[0]?.at ?? 0.45
  const start = course(track, 0)?.start ?? plate
  const square = (t) => angle(root(Math.min(t, plate)).negate())
  const facing = (t) => {
    const way = course(track, Math.min(t, brake), 0.45)?.heading ?? face
    const sprint = turn(way, square(t), 1 - ease(t, plate, plate + 0.3))
    return turn(sprint, face, ease(t, brake - 0.08, rest))
  }
  const brace = (t) => Math.max(
    smooth(t, start - 0.1, 0.3) * (1 - ease(t, plate, plate + 0.28)), ease(t, brake, rest))

  // How far he has to leave the straddle for this throw.
  const off = event.point.clone().sub(bag).setZ(0)
  const wide = off.dot(right)
  const ahead = off.dot(out)
  const reach = Math.sign(wide) === glove ? REACH.glove : REACH.bare
  const step = right.clone().multiplyScalar(Math.sign(wide) * Math.max(0, Math.abs(wide) - reach))
    .addScaledVector(out, ahead > 0 ? Math.max(0, ahead - REACH.ahead) : Math.min(0, ahead + REACH.behind))
  step.clampLength(0, 1.7)
  // He sees where it is going once it is on its way, and a longer way takes
  // him more time.
  const thrown = (play.catches?.[0]?.throwAt ?? at - 1) + READ
  const early = Math.max(rest - 0.05, thrown, at - 0.62 - 0.35 * ease(step.length(), 0.6, 1.7))
  const leave = Math.min(early, at - 0.2)
  const lead = step.length() > 0.02 && Math.abs(wide) > reach ? Math.sign(wide) : glove
  const low = event.height < KNEEL.low
  const kneels = step.length() < 0.3 && (low || tag - at > KNEEL.time)
  const kneelAt = low ? at - 0.26 : at
  return {
    kneels, kneelAt, slide, bag, face, out, right, aside, glove, at, tag, rest, brake, plate, brace, facing, center, leave,
    point: event.point, start, height: event.height, step, lead,
    near: Math.sign(from.clone().sub(bag).dot(right)) || 1,
    // The runner may be standing on the bag by a late tag. Give him room.
    room: 0.38 * ease(tag - slide.end, 0.3, 0.8),
  }
}

// Until the pitch has gone by he can still have a ball to field. He keeps
// both hands in front of him instead of pumping his arms.
function shuffleHands(pose, { start, plate }, t, scale) {
  const ready = smooth(t, start - 0.05, 0.25) * (1 - ease(t, plate + 0.02, plate + 0.3))
  if (!ready) return
  for (const [i, side] of [-1, 1].entries()) {
    const arm = pose.arms[i]
    arm.hand.lerp(point(pose.neck, pose.chest, side * 0.2, 0.36 * scale, -0.42), ready)
    const pole = point(new V(), pose.chest, side, -0.5, -0.8)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * scale), ready)
  }
}

// Set the whole body over the bag. `plan` comes from stealCover.
export function straddle(pose, plan, t, style) {
  const { bag, face, out, right, aside, at, tag, rest, step, lead, leave, room } = plan
  const scale = style.stature
  shuffleHands(pose, plan, t, scale)
  const from = rest - 0.42
  if (t <= from) return
  const settle = smooth(t, from, 0.46)
  // Out to a wide throw, back to the bag, then clear of the runner.
  const distance = step.length()
  const until = tag - 0.03
  const back = Math.max(at + 0.03, until - 0.75)
  const going = clamp((t - leave) / (at - 0.02 - leave), 0, 1)
  const coming = clamp((t - back) / (until - back), 0, 1)
  const down = ease(coming, 0, 1)
  const longer = plan.kneels ? OFF_PATH.knee : 0
  const goes = tag + OFF_PATH.from + longer
  const clear = ease(t, goes, goes + OFF_PATH.step + OFF_PATH.next + 0.5 * longer)
  const knee = plan.kneels ? smooth(t, plan.kneelAt, 0.28) * (1 - clear) : 0
  const taking = ease(t, at - 0.34, at - 0.04) * (1 - down)
  const high = ease(plan.height / scale, 0.3, 1.5)
  const over = ease(plan.height / scale, 1.5, 2.1)

  const hips = bag.clone()
    .addScaledVector(out, STANCE.hips * scale - room * down)
    .addScaledVector(aside, OFF_PATH.far * clear)
    .addScaledVector(step, ease(going, 0, 1) * (1 - down))
  // On his knee he slides his weight out toward the runner.
  hips.addScaledVector(forward(plan.slide.heading), -KNEEL.out * knee * down)
  const low = lerp(0.68, lerp(0.58, 0.72, high) + 0.16 * over, taking)
  hips.z = scale * lerp(lerp(lerp(low, 0.53 + 0.25 * room, down), KNEEL.hips, knee), 0.86, clear)
  const lean = lerp(lerp(lerp(lerp(0.5, lerp(0.92, 0.24, high), taking), 1.02 - 0.5 * room, down), KNEEL.lean, knee * down), 0.2, clear)
  const toBall = turn(0, angle(plan.point.clone().sub(hips)) - face, 1)
  const toTag = turn(0, plan.slide.heading + Math.PI - face, 1)
  const chest = face + lerp(clamp(0.6 * toBall, -0.6, 0.6) * taking, lerp(0.4, 0.7, knee) * toTag, down * (1 - clear))
  const neck = point(hips, chest, 0, 0.51 * scale * Math.sin(lean), 0.51 * scale * Math.cos(lean))
  pose.kneels = knee
  pose.pelvis.lerp(hips, settle)
  pose.neck.lerp(neck, settle)
  pose.hips = turn(pose.hips, face, settle)
  pose.chest = turn(pose.chest, chest, settle)
  pose.head = turn(pose.head, chest, settle * Math.max(taking, down))
  pose.look = lerp(pose.look, lerp(-0.12 - 0.3 * (1 - high) * taking, -0.5, down) + 0.4 * clear, settle)
  if (pose.hipPitch != null) pose.hipPitch *= 1 - settle

  const edge = bag.clone().addScaledVector(forward(plan.slide.heading), -FRONT_EDGE)
  for (const [i, side] of [-1, 1].entries()) {
    // The foot on the side he comes from lands first, then he steps over.
    const first = side === plan.near
    const plant = first ? smooth(t, rest - 0.4, 0.26) : smooth(t, rest - 0.19, 0.27)
    const print = bag.clone().addScaledVector(out, STANCE.feet).addScaledVector(right, side * STANCE.width * scale)
    const leads = side === lead
    const away = shuffle(going, distance, leads)
    const again = shuffle(coming, distance, !leads)
    const far = step.clone().multiplyScalar(leads ? 1 : Math.max(0, 1 - LAG / Math.max(distance, 0.01)))
    // The foot on that side goes first, so that his feet do not cross.
    const begins = goes + (side * aside.dot(right) > 0 ? 0 : OFF_PATH.next)
    const off = ease(t, begins, begins + OFF_PATH.step + 0.5 * longer)
    print.addScaledVector(far, away.done * (1 - again.done)).addScaledVector(out, -room * again.done).addScaledVector(aside, OFF_PATH.far * off)
    const leg = pose.legs[i]
    const gap = Math.hypot(leg.print.x - print.x, leg.print.y - print.y)
    const ankle = leg.print.clone().lerp(print.setZ(0.092), plant)
    const height = (length) => 0.11 * ease(length, 0.02, 0.4)
    ankle.z += (first ? 0.1 : 0.19) * Math.sin(Math.PI * plant) * ease(gap, 0.02, 0.4) + away.lift * height(far.length()) +
      again.lift * height(far.length() + room) + 0.09 * Math.sin(Math.PI * off)
    const kneel = side === -plan.glove ? knee : 0
    if (kneel) {
      const lift = 0.05 * Math.sin(Math.PI * kneel)
      ankle.lerp(point(hips, face, side * KNEEL.side, KNEEL.foot * scale, 0).setZ(KNEEL.ankle), kneel)
      ankle.z += lift
    }
    const hip = leg.hip.clone().lerp(point(hips, face, side * style.build * 0.109, 0, 0), settle)
    // A foot on its way comes along with his hips. One on the ground stays put.
    withinReach(hip, ankle, leg.length, Math.max(1 - settle, airborne(ankle, 0)))
    pose.legs[i] = legTarget(hip, ankle, turn(leg.toe, face + side * lerp(0.34, 0.1, kneel), plant),
      lerp(leg.pitch * (1 - plant), KNEEL.heel, kneel), pose.hips, leg.length, leg.opening)
    // A step across can land on the edge of the bag. Fit the studs to it.
    pose.legs[i].fitStuds = true

    const arm = pose.arms[i]
    arm.shoulder.lerp(point(neck, chest, side * style.build * 0.2, 0, 0), settle)
    let hand
    if (i === pose.gloveArm) {
      // A chest-high target, then let the ball come all the way to him.
      hand = point(neck, chest, side * 0.07, 0.4 * scale, -0.2)
      hand.lerp(plan.point, ease(t, at - 0.3, at - 0.03))
      // Over to the front edge first, then straight down. Stay above the
      // legs of a runner who is already sliding in there.
      if (t > at) {
        const u = clamp((t - at) / (tag - at), 0, 1)
        const late = tag > plan.slide.end + 0.001
        const drop = edge.clone().addScaledVector(out, -0.6 * room).setZ(late ? 0.66 : 0.4)
        const across = ease(u, 0, 0.7)
        hand.set(lerp(plan.point.x, drop.x, across), lerp(plan.point.y, drop.y, across),
          lerp(plan.point.z, drop.z, late ? ease(t, at, Math.min(at + 0.13, tag)) : ease(u, 0.2, 1)))
      }
      hand.lerp(point(neck, chest, side * 0.12, 0.33 * scale, -0.2), clear)
    } else {
      hand = point(neck, chest, side * 0.17, 0.33 * scale, -0.28)
        .lerp(point(neck, chest, side * 0.36, 0.12, -0.34), Math.max(taking, down) * (1 - clear))
      // On his knee he rests that hand on the thigh.
      const { hip: top, knee: end } = pose.legs[i]
      if (kneel) hand.lerp(top.clone().lerp(end, 0.55).add(point(new V(), face, side * 0.05, 0.05, 0.1)), kneel)
    }
    arm.hand.lerp(hand, settle)
    const pole = point(new V(), chest, side, -0.4, -0.6)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * scale), settle)
  }
}
