import { poseAt } from './tracks.js'
import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { HIP_HALF, legTarget, soleHeight, toeWithKnee } from './legs.js'
import { across, angle, ease, forward, joint, lerp, point, turn } from './motion.js'
import { besideShoe, betweenShoes } from './gait.js'

// How high the top of a bag stands above the dirt (field.js), in metres.
const BAG_TOP = 0.09

// Every runner's dive back to his base: to beat a pickoff (play.dive), or on
// a ball in play, mostly after a catch (play.divesBack). One who was a step
// from the bag when he left his feet has no room for the motion and is drawn
// on them. From 0.57 m he has 0.13 s to get down, and his head would drop at
// more than 14 m/s.
const DIVE_ROOM = 0.6
// A tag in the air ends the recorded dive there. He still takes this long to
// get down to the ground, in seconds.
const DIVE_DOWN_S = 0.3
const backDives = new WeakMap()
export function divesBack(play) {
  if (!backDives.has(play)) backDives.set(play, [
    ...(play.dive ? [play.dive] : []),
    ...(play.divesBack ?? [])
      .filter(({ from, to }) => Math.hypot(to[0] - from[0], to[1] - from[1]) > DIVE_ROOM)
      .map((dive) => (dive.touch == null ? { ...dive, end: Math.max(dive.end, dive.leave + DIVE_DOWN_S) } : dive)),
  ])
  return backDives.get(play)
}

// He gets up off his stomach from this moment on, unless he waits longer
// for a man who takes a ball right over him (bag-room.js).
export const riseAt = (dive, tag) => Math.max(dive.rise ?? 0, dive.end + 0.27, tag ?? dive.end)

// The recording has the path of the reaching hand separately from the
// running track. Lay the body out behind it, then push back up over the bag.
// `ends` is where he is once he is up: beside the bag if the throw got away and he set off.
const LEFT_BAG_M = 0.5
export function diveBack(pose, dive, tag, t, style, ends = null) {
  const { leave, end, up } = dive
  const touch = dive.touch ?? Infinity
  if (t <= leave || t > up) return
  const from = new V(...dive.from)
  const to = new V(...dive.to)
  const heading = angle(to.clone().sub(from))
  const glide = t < end ? (t - leave) / (end - leave) : 1
  // Get the leading cleat under the body before pushing off the bag.
  // The hip travels forward into a crouch while the chest stays low.
  const start = riseAt(dive, tag)
  const phase = (t - start) / Math.max(0.001, up - start)
  const gather = ease(phase, 0, 0.6)
  const stand = ease(phase, 0.59, 1)
  const reach = ease(glide, 0, 1)
  const hand = from.lerp(to, glide)
  // The open fingers extend 47 mm below the hand target. Descend at
  // 1.5 m/s onto the 9 cm bag, stopping short if the tag ends the glide.
  const descent = Math.min(0.4, 1.5 * ((dive.touch ?? end) - Math.min(t, end)))
  // As the shoulder comes over the fingers, the palm rotates down.
  // Compensate for the extra fingertip reach until the stud takes over.
  const palm = 0.049 * gather - 0.011 * (1 - gather) * ease(gather, 0, 0.1)
  hand.z = 0.137 + descent + palm
  const neck = point(hand, heading, -0.16, -0.55 * style.stature, 0)
  prone(pose, { heading, hand, neck, reach, phase, gather, stand, bag: touch === end && to, stepsOff: Boolean(ends) && Math.hypot(ends.x - to.x, ends.y - to.y) > LEFT_BAG_M, drawn: gather }, style)
}

const CHEST_UP = 0.3
const ROLL = 0.5
const OVER = 0.6
const HIPS_BEHIND = 0.15
const LEGS_BEHIND = 0.24
// Laid out behind the reaching hand, then up. `reach` is how much of him is
// down there and `phase` how far he is with getting up: the hips come forward
// into a crouch (`gather`), then he stands (`stand`). `mirror` is 1 when the
// right hand reaches and -1 for the left. `bag` is the middle of the base he
// steps onto, if he does, and with `stepsOff` he may step down off it again.
// `flying` is how much his hips are still up behind his chest and `legsUp` how
// much his legs are, one well above the other. They come down last.
// `prop` how far he has pushed his chest up on his arms. `over` is how far he has rolled
// onto the side of the reaching hand: his chest opens to the other side. `drawn` is how far
// he has drawn his feet up under him.
const RIDE_M = 0.09
const OVER_SHOE_M = 0.14
const CLEAR_M = 0.03
function prone(pose, { heading, hand, neck, reach, phase, gather, stand, bag, stepsOff = false, mirror = 1, flying = 0, legsUp = flying, longLegs = legsUp, prop = 0, over = prop, drawn = ease(phase, 0, 0.27) }, style) {
  const span = style.stature
  const weight = reach * (1 - stand)
  neck.setZ(0.33 * span)
  const pelvis = point(neck, heading, 0, -0.5 * span, -0.14 * span)
  const down = pelvis.clone()
  pelvis.addScaledVector(point(new V(), heading, 0, 0.48, lerp(0.29, 0.4, over)), gather * span)
  neck.addScaledVector(point(new V(), heading, 0, 0.45, 0.36), gather * span)
  neck.addScaledVector(point(new V(), heading, 0, 0.3, 1), CHEST_UP * span * prop)
  pelvis.z += HIPS_BEHIND * span * flying
  // Sliding on over the base, he goes up over it: his chest, his hips, his knees, then his shoes.
  const above = (p) => (bag ? reach * (1 - ease(Math.hypot(p.x - bag.x, p.y - bag.y), 0.16, 0.46)) : 0)
  const ride = (p) => RIDE_M * (1 - gather) * above(p)
  const knees = 0.8 * ride(point(down, heading, 0, -0.42 * span, 0))
  neck.z += ride(point(neck, heading, 0, -0.18 * span, 0))
  pelvis.z += Math.max(ride(pelvis), knees)
  const spine = pose.neck.clone().sub(pose.pelvis)
  spine.lerp(neck.clone().sub(pelvis), lerp(weight, ease(weight, 0, 0.6), flying)).setLength(0.52 * span)
  pose.pelvis.lerp(pelvis, weight)
  pose.neck.copy(pose.pelvis).add(spine)
  // His head turns with his chest: each the short way round, they could go opposite ways.
  const aside = turn(0, pose.head - pose.chest, 1 - weight)
  for (const key of ['hips', 'chest']) pose[key] = turn(pose[key], heading, weight)
  pose.head = pose.chest + aside
  pose.chest -= ROLL * mirror * over * weight
  pose.roll = lerp(pose.roll ?? 0, OVER * mirror, over * (1 - gather) * weight)
  if (pose.hipPitch != null) pose.hipPitch *= 1 - weight
  pose.look = lerp(pose.look, lerp(-0.42, -0.1, flying), weight)

  // The foot that comes up first is set before the other one, which steps past it.
  for (const side of [-mirror, mirror]) {
    const i = side < 0 ? 0 : 1
    const arm = pose.arms[i]
    const leads = side === mirror
    const target = leads ? hand.clone() : point(neck, heading, -0.42 * mirror, lerp(0.12, 0.45, flying), 0).setZ(0.055 + 0.032 * gather)
    // On the dirt the shoulder of the hand on the base is ahead and down.
    const rolled = (leads ? 1 : -1) * over * (1 - gather)
    arm.shoulder.lerp(point(neck, heading, side * 0.19 * style.build, 0.07 * rolled, -0.19 * Math.sin(OVER) * rolled), weight)
    // In the air both arms reach out low ahead of him together.
    target.lerp(point(arm.shoulder, heading, 0, 0.42 * span, 0).setZ(Math.max(0.1, arm.shoulder.z - 0.5 * span)), flying)
    arm.hand.lerp(target, lerp(weight, ease(weight, 0, 0.5), flying))
    const pole = point(new V(), heading, side, -0.38, -0.24)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * span), weight)
    arm.open = lerp(arm.open, 0.94, weight)
    arm.fist = lerp(arm.fist ?? 0, 0, weight)
    arm.roll = (leads ? 0.25 : 0.45) * weight
    arm.hinge = (leads ? 0.4 : 0.8) * weight

    const leg = pose.legs[i]
    const hip = leg.hip.lerp(point(pelvis, heading, side * HIP_HALF * style.build, 0, 0), weight)
    // Swing the other foot wide of the knee. The trailing foot follows
    // after the lead foot is down. A runner tagged short stays off the bag.
    // Until then he is on his hands and that knee.
    const step = leads ? ease(phase, 0.5, 1) : ease(phase, 0.24, 0.62)
    // The foot that steps onto the bag is set down on top of it. Aimed at
    // the dirt underneath, it came in below the top and through the side.
    // It goes where he then stands, if that is on the bag, so that it stays
    // there as he gets up.
    // He can be in the middle of a step as he stands up: then the shoe ends where that step has it.
    let plant = leg.print.clone().lerp(leg.ankle, ease(phase, 0.8, 1))
    if (!leads && bag) {
      const onBag = 1 - ease(Math.hypot(plant.x - bag.x, plant.y - bag.y), 0.16, 0.34)
      plant = point(bag, heading, -0.16 * mirror, -0.025, 0).lerp(plant, onBag).setZ(0.092 + BAG_TOP)
      // If he then stands beside the bag, he steps down off it as he comes up. Where the shoe is
      // still over it, `fitToBase` holds it up, as it does for the man who stands there.
      if (stepsOff) {
        const off = ease(phase, 0.8, 1)
        plant.lerp(leg.ankle, off)
        plant.z += 0.1 * (1 - onBag) * Math.sin(Math.PI * off)
      }
    }
    // The leg he pushed off with is still the lower one in the air.
    const trail = point(down, heading, side * lerp(0.23, 0.32, over), (-0.86 + (leads ? 0.65 : 0.4) * drawn) * span, 0).setZ(0.21 + (leads ? 1.5 : 0.6) * LEGS_BEHIND * span * legsUp)
    trail.z += Math.max(ride(trail), knees)
    const ankle = leg.print.clone().lerp(trail, lerp(reach, ease(reach, 0, 0.68), longLegs)).lerp(plant, step)
    if (phase > 0) {
      // The trailing toe needs room to clear the rounded edge of the bag
      // and swing past the planted shoe before settling into the stance.
      const lift = Math.sin(Math.PI * step)
      // The trailing foot is put down from above. It stays up while it
      // swings in beside the bag, then comes straight down.
      ankle.z += leads ? 0.15 * Math.sqrt(lift) + 0.065 * ease(step, 0.5, 0.75) * (1 - ease(step, 0.88, 1)) : 0.09 * lift + 0.08 * ease(step, 0.35, 0.65) * (1 - ease(step, 0.8, 1))
      ankle.addScaledVector(across(heading), side * (leads ? 0.19 * (1 + step) : 0.26) * lift)
      // Where it goes across the other shoe he picks it up over that one.
      if (leads && step > 0) {
        const [, apart] = betweenShoes({ ankle, toe: turn(leg.toe, heading + side * 0.08, reach * (1 - step)) }, pose.legs[1 - i])
        ankle.z += OVER_SHOE_M * (1 - ease(apart, 0, 0.16)) * Math.min(1, 2 * lift)
      }
    } else ankle.z += 0.18 * (1 - longLegs) * Math.sin(Math.PI * reach)
    const trailWeight = reach * (1 - step)
    // He leaves the ground with his legs long behind him, and no longer than they are.
    const legged = ankle.clone().sub(hip)
    const most = 1.99 * leg.length
    const excess = legged.length() - most + 0.02
    if (excess > 0) ankle.addScaledVector(legged.normalize(), -Math.sqrt(trailWeight) * (excess - 0.02 * (1 - Math.exp(-excess / 0.02))))
    const heel = lerp(leg.heel, 1.41, trailWeight)
    // In the air his toes do not touch the dirt.
    if (flying) ankle.z = Math.max(ankle.z, soleHeight(heel) + CLEAR_M * Math.min(1, 4 * flying))
    // As he gets up after he slid on over the base, a shoe that he left behind comes along with him.
    const left = ankle.clone().sub(hip)
    if (left.length() > most) ankle.copy(hip).addScaledVector(left, most / left.length())
    const toe = turn(leg.toe, heading + side * 0.08, trailWeight)
    pose.legs[i] = legTarget(
      hip, ankle, toe, heel, pose.hips, leg.length, leg.opening,
    )
    const solved = pose.legs[i]
    // While the cleat swings around the hip, fold the knee out to
    // the side. The standing solver points it into the dirt here.
    const fold = ease(step, 0, 0.16) * (1 - ease(step, 0.62, 0.95))
    if (fold > 0) {
      const guide = point(new V(), heading, (leads ? 0.3 : 0.5) * side, 1, leads ? -0.25 : 0.1)
      const bent = joint(hip, solved.ankle, guide, leg.length)
      solved.knee.lerp(bent, fold)
    }
    // His knees come under him on the dirt and take his weight until he steps up.
    if (gather && stand < 1) {
      const down = point(new V(), heading, 0.3 * side, 0.45, -0.85)
      let kneel = joint(hip, solved.ankle, down, leg.length)
      // With the base under a knee he keeps it up off it.
      const over = above(kneel)
      if (over) kneel = joint(hip, solved.ankle, down.setZ(lerp(-0.85, 0.2, over)), leg.length)
      solved.knee.lerp(kneel, gather * (1 - fold) * (1 - ease(step, 0.6, 0.95)))
    }
    if (fold > 0 || (gather && stand < 1)) {
      // Between two bends of the knee the thigh and the shin keep their lengths, and no knee
      // goes into the dirt. As he slides over the base it stays as high as it is.
      const half = solved.ankle.clone().add(hip).multiplyScalar(0.5)
      const bent = joint(hip, solved.ankle, solved.knee.clone().sub(half), leg.length)
      solved.knee.lerp(bent.setZ(Math.max(bent.z, 0.08)), 1 - ease(above(solved.knee), 0.1, 0.7) * (1 - ease(gather, 0.3, 0.7)))
    }
    toeWithKnee(solved, ease(step, 0, 0.15) * (1 - ease(step, 0.8, 1)))
    solved.runner = true
  }
}

// steal::slide_track ends the short running samples with one long glide
// to the earlier of touch and tag, then an optional stationary sample.
// The export names the runners who go in head first (play.headFirst). Draw the
// others feet first, including the trail runner of a double steal, without
// inferring a slide on an ordinary walk. With no throw he goes in standing up.
// If the throw gets away he is up again at once (`up`) and runs on from the bag.
const steals = new WeakMap()
// How far past the base the recording has him slide on, head first.
const SLID_ON_S = 0.9
const pastOf = (track, spot, heading, end) => track.reduce((far, [t, at]) =>
  t > end && t < end + SLID_ON_S ? Math.max(far, new V(...at).sub(spot).dot(forward(heading))) : far, 0)
export function stealSlide(play, actor) {
  const { pitch } = play
  if (!actor || actor.fielding || !pitch || pitch.contact != null || pitch.call === 'Pickoff' ||
      pitch.hitBatter || pitch.call === 'HitByPitch' ||
      play.dive || play.pivotSlide || play.slides?.some(s => s.runner === actor.id) ||
      play.catches && !play.catches.some(c => c.throwAt != null || c.tags?.length)) return null
  const from = pitch.before?.bases?.indexOf(actor.id)
  if (from !== 0 && from !== 1) return null
  // One who is out walks off after his slide (steal-finish.js).
  const track = actor.recorded ?? actor.track
  if (steals.has(track)) return steals.get(track)
  let slide = null
  let up
  for (let i = track.length - 1; i > 0; i--) {
    const [end, to] = track[i]
    const [start, origin] = track[i - 1]
    const delta = new V(...to).sub(new V(...origin))
    if (delta.length() < 0.001) continue
    // Steps he runs after the slide, away from the bag he slid into.
    if (from && delta.x > 0 && delta.y < 0 || !from && delta.x < 0 && delta.y < 0) {
      up = start
      continue
    }
    // Head first he slides on past the base and comes back, in steps of a tenth of a second.
    if (end - start < 0.101 && end - (up ?? track.at(-1)[0]) > -2.3) continue
    const tagged = play.catches?.some(c => c.tags?.some(tag => tag.runner === actor.id))
    if (end - start <= 0.451 && (tagged || end - start >= 0.449) &&
        delta.length() > 1 && delta.x < 0 && (from ? delta.y < 0 : delta.y > 0)) {
      // On a caught steal the raw track ends short. finishSteals extends it to the bag.
      const short = from ? Math.abs(to[0] + to[1]) / Math.SQRT2 : Math.abs(to[0]) * Math.SQRT2
      slide = { from, start, end, at: end, heading: angle(delta), spot: new V(...to),
        speed: delta.length() / (end - start), headFirst: play.headFirst?.includes(actor.id) ?? false,
        up, short, touched: short < 0.07, past: pastOf(track, new V(...to), angle(delta), end) }
    }
    break
  }
  steals.set(track, slide)
  return slide
}

// The recorded track follows the runner through a close force to the bag.
// As his feet come forward the hips drop behind that point. Keep one heel
// at second while the other knee folds, then gather over the planted foot.
const SINK_S = 0.24
const DOWN_S = 0.5
const CARRIED = 0.13 // how much higher he holds the leading heel until he is near the base (m)
const LIES_BACK = [0.35, 0.8] // how far his back is from upright, in radians
const POINTED = 0.75 // how far the toes of the leg he lies on point, in radians
// The knee goes round the line from hip to ankle, `share` of the way to `guide`.
function kneeRound({ hip, ankle, knee, length }, guide, share) {
  const line = ankle.clone().sub(hip).normalize()
  const from = knee.clone().sub(hip).projectOnPlane(line).normalize()
  const to = guide.clone().projectOnPlane(line).normalize()
  const way = Math.atan2(from.clone().cross(to).dot(line), from.dot(to))
  return joint(hip, ankle, from.applyAxisAngle(line, way * share), length)
}

// A shoe goes with a shin that lies down: on its outer side, with the toes pointed.
function layOver(leg, share) {
  if (!share) return
  const upright = across(leg.toe)
  const hinge = leg.ankle.clone().sub(leg.knee).cross(leg.knee.clone().sub(leg.hip)).normalize()
  const shin = leg.ankle.clone().sub(leg.knee).normalize()
  const front = leg.knee.clone().sub(leg.hip).projectOnPlane(shin).normalize()
  const toes = front.multiplyScalar(Math.cos(POINTED)).addScaledVector(shin, Math.sin(POINTED))
  const top = shin.negate().projectOnPlane(toes).normalize()
  const back = toes.negate()
  const flat = new Quaternion().setFromRotationMatrix(new Matrix4().makeBasis(back, top.clone().cross(back), top))
  const now = new Quaternion().setFromEuler(new Euler(leg.bank, -leg.heel, -leg.toe, 'ZYX'))
  const { x, y, z } = new Euler().setFromQuaternion(now.slerp(flat, share), 'ZYX')
  leg.bank = x
  leg.heel = -y
  leg.toe = turn(leg.toe, -z, 1)
  leg.side = upright.lerp(hinge, share).normalize()
}

export function feetFirst(pose, actor, slide, t, style) {
  // On a steal the recording has no separate time for his foot on the base.
  const { end, at = end } = slide
  // His hips begin to sink over the foot he takes off from.
  const start = (slide.start ?? Math.min(at - 0.06, end - 0.43)) - SINK_S
  if (t <= start) return
  const { stature, build } = style
  // The leg he puts out in front, the same on each of his slides. The other
  // one folds under him. `mirror` is 1 when the right leg leads.
  const lead = style.sliding.leg
  const mirror = lead ? 1 : -1
  const heading = slide.heading ?? Math.PI / 4
  // A runner who is safe pops up when the simulation has him up (slide.up).
  // One who was forced out takes the longer recovery.
  const rise = (slide.up ?? end + FEET_FIRST_UP_S) - end
  const down = ease(t, start, slide.speed ? Math.min(start + DOWN_S, end) : start + DOWN_S)
  const gather = ease(t, end + 0.08 * rise, end + 0.6 * rise)
  const stand = ease(t, end + 0.5 * rise, end + rise)
  const weight = down * (1 - stand)
  if (!weight) return
  const root = poseAt(actor.track, t).position
  // The track follows his body. His leading foot is ahead of it and is on
  // the bag first, then waits there while the body comes up to it.
  if (slide.reach) {
    const ahead = slide.toward.clone().sub(root)
    const left = ahead.length()
    if (left > 1e-6) root.addScaledVector(ahead, Math.min(slide.reach * down, left) / left)
  }
  const seat = point(root, heading, -0.06 * mirror, (-0.89 + 0.68 * gather) * stature,
    0.17 + 0.56 * gather * (2 - gather))
  // The heel stops at the recorded instant. Absorb the last fraction
  // of a stride at the knee, with the belt settling over the next beat.
  if (slide.speed) {
    const span = 0.085
    const dt = t - end
    const follow = 1 - Math.max(0, 1 - Math.abs(dt) / span) ** 2
    seat.addScaledVector(forward(heading), slide.speed * span / 4 * follow * (1 - gather))
  }
  const lies = lerp(LIES_BACK[0], LIES_BACK[1], style.sliding.back ?? 0.5)
  // He sits up as he stops.
  const lean = lerp(lerp(-lies, -0.4, ease(t, at, end + 0.15)), 0.53, gather)
  const back = point(new V(), heading, -LEAN_OVER * mirror * (1 - gather), Math.sin(lean), Math.cos(lean))
  const spine = pose.neck.clone().sub(pose.pelvis).lerp(back, weight).setLength(0.52 * stature)
  pose.pelvis.lerp(seat, weight)
  pose.neck.copy(pose.pelvis).add(spine)
  // His shoulders come square to the base first.
  const early = ease(weight, 0, 0.55)
  pose.hips = turn(pose.hips, heading, weight)
  for (const key of ['chest', 'head']) pose[key] = turn(pose[key], heading, early)
  if (pose.hipPitch != null) pose.hipPitch = lerp(pose.hipPitch, -0.25 * (1 - gather), weight)
  pose.look = lerp(pose.look, 0.26 * (1 - gather), weight)

  // The other shin lies flat across under him with that knee out on the dirt. He
  // comes up over it: the foot stays there while the knee swings forward, and trails him up
  // as the front leg takes his weight.
  const curl = lerp(0.3, 1.2, gather)
  const off = ease(gather, 0.5, 1)
  const tucked = point(root, heading, lerp(0.03, -0.13, gather) * mirror, lerp(-0.67, -0.5, off) * stature, 0)
    .setZ(lerp(0.105, soleHeight(curl), gather) + 0.1 * off)
  // The arm over the leading leg stays low until he is nearly down. Then he throws it up.
  const spent = Math.min(at, start + 0.75)
  const thrown = ease(t, start + 0.24, start + 0.6) * (1 - 0.5 * ease(t, spent, spent + 0.35) - 0.4 * ease(t, end - 0.3, end + 0.3) * !slide.touched)
  const low = ease(t, start + 0.22, start + DOWN_S)
  // Over his head, or with the elbow bent and the hand no higher than it.
  const raised = lerp(0.42, 0.2, style.sliding.back ?? 0.5)

  const shoes = [-1, 1].map((side, i) => {
    const leg = pose.legs[i]
    // Raise the heel on approach so it rides over the bag’s shoulder. With
    // a reach, the foot is there at the touch, before the body stops, and
    // comes down partway, then the rest as he gathers himself.
    const land = slide.reach ? at : end
    const raise = ease(t, land - 0.22, land - 0.1)
    const settle = 1 - ease(t, land - 0.033, land + 0.067)
    const lift = slide.speed != null
      ? 0.11 * raise * settle
      : raise * (0.06 * (1 - gather) + (slide.reach ? 0.05 * settle : 0))
    const leads = i === lead
    const print = leads
      ? point(root, heading, 0.04 * mirror, -0.024, 0.118 + lift + CARRIED * ease(t, start + 0.2, start + 0.4) * (1 - ease(t, land - 0.2, land - 0.02)))
      : tucked
    // On the way down the leading foot goes out first, and the other one
    // trails behind the knee that comes down.
    const falling = 4 * down * (1 - down)
    const ankle = leg.print.clone().lerp(print, ease(weight, 0, leads ? 0.6 : 0.5))
    if (!leads) ankle.add(point(new V(), heading, 0.08 * side, -0.1, 0).multiplyScalar(falling)).setZ(ankle.z + 0.1 * falling)
    // Safe, he stands up on the bag. His trailing foot steps up onto it
    // from the dirt and must not be dragged through its side.
    // Nor may the foot he put out in front, if he came down short of the bag.
    if (!leads || slide.touched === false) ankle.z += (slide.stepUp ?? STEP_UP) * 4 * stand * (1 - stand)
    if (!leads) {
      // That foot is under him before his hips are down. They cannot pass over it any
      // more then: a knee folds only so far.
      const from = ankle.clone().sub(leg.hip.clone().lerp(point(seat, heading, side * HIP_HALF * build, 0, 0), weight))
      const under = 0.81 * leg.length + 0.75 * from.z
      const late = Math.max(0, under - from.dot(forward(heading))) * ease(down, 0, 0.2) * (1 - gather)
      ankle.addScaledVector(forward(heading), late)
      from.addScaledVector(forward(heading), late)
      // The heel that comes up to his seat as he runs goes down before that.
      const flat = Math.hypot(from.x, from.y)
      const near = 0.64 * leg.length
      // Ease the heel down along a tangent before it passes under the hip.
      // Following the circle all the way to its side drops it almost vertically.
      const drop = flat < 0.6 * near ? Math.sqrt(near ** 2 - flat ** 2) : 1.25 * near - 0.75 * flat
      if (drop > 0) ankle.z = Math.min(ankle.z, lerp(leg.hip.z, seat.z, weight) - drop)
    }
    // Put out on the way in, he slides on across the base, and his legs ride up over it. The
    // leading heel brushes the top.
    if (slide.over) {
      const near = Math.hypot(ankle.x - slide.over.x, ankle.y - slide.over.y)
      const height = 0.215 - (leads ? 0.03 * (1 - ease(near, 0.08, 0.24)) : 0)
      ankle.z += Math.max(0, height - ankle.z) * (1 - ease(near, 0.36, 0.62)) * (1 - stand)
    }
    const toe = turn(leg.toe, heading + (leads ? 0 : 1.05 * mirror * (1 - gather)), weight)
    return { ankle, toe }
  })
  // On its way out in front the leading foot passes the other one with room between the shoes.
  // The other shoe is on its side by then, with the toe turned in (layOver).
  const laid = { ...shoes[1 - lead], toe: turn(pose.legs[1 - lead].toe, heading + 1.15 * mirror * (1 - gather), Math.max(weight, ease(down, 0, 0.5) * (1 - stand))) }
  const wide = mirror * besideShoe(shoes[lead].ankle, shoes[lead].toe, laid, across(heading), mirror)
  // It goes round a little wider than that, because its toe comes past that shoe at an angle.
  shoes[lead].ankle.addScaledVector(across(heading), 1.8 * wide * ease(down, 0, 0.1) * (1 - gather))

  for (const [i, side] of [-1, 1].entries()) {
    const leg = pose.legs[i]
    const leads = i === lead
    const { ankle, toe } = shoes[i]
    const hip = leg.hip.lerp(point(seat, heading, side * HIP_HALF * build, 0, 0), weight)
    const heel = lerp(leg.heel, leads ? -1.19 * (1 - gather) : curl, weight)
    // As the leading foot comes forward, pitching its toe up can put the
    // heel in the dirt before the runner is down. Carry it clear through
    // the transition, leaving the recorded touch and final plant alone.
    const clear = slide.reach && leads ? 0.04 * 4 * down * (1 - down) : 0
    pose.legs[i] = legTarget(hip, ankle, toe, heel, pose.hips, leg.length, leg.opening, clear)
    const solved = pose.legs[i]
    solved.runner = true
    if (!leads) {
      // The knee turns out as soon as he begins to go down.
      const fold = ease(down, 0, 0.5) * (1 - stand)
      // Straight out to the side until his hips are down behind that shoe.
      const behind = ease(solved.ankle.clone().sub(solved.hip).dot(forward(heading)), 0, 0.2 * stature)
      const guide = point(new V(), heading, -lerp(0.75, 0.1, gather) * mirror, lerp(0.65 * behind, 0.75, gather), lerp(-0.1 * behind, -0.1, gather))
      solved.knee.copy(kneeRound(solved, guide, fold))
      layOver(solved, fold * (1 - ease(gather, 0.3, 1)))
    }

    const arm = pose.arms[i]
    arm.shoulder.lerp(point(pose.neck, heading, side * 0.205 * build, 0, -0.04), early)
    // The other arm is out behind him for balance, and that hand goes to the dirt last. Both come forward as
    // he draws his feet back under him to stand.
    const free = leads
      ? point(arm.shoulder, heading, side * 0.2, lerp(0.42, 0.34, thrown), lerp(-0.3, raised, thrown) * stature)
      : point(arm.shoulder, heading, side * lerp(0.3, 0.2, low), lerp(-0.46, -0.2, low) * stature, 0)
        .setZ(Math.max(0.06, arm.shoulder.z - lerp(0.2, 0.5, low) * stature))
    const ready = point(arm.shoulder, heading, side * 0.22, 0.3, -0.34)
    arm.hand.lerp(free.lerp(ready, gather), early)
    const pole = point(new V(), heading, side, -0.3, -0.75)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * stature), early)
    arm.open = lerp(arm.open, 0.89, weight)
    arm.fist = lerp(arm.fist ?? 0, 0, weight)
  }
}

// A runner sliding into second, third or home on a ball in play (play.slides).
// He faces the way he was running when he left his feet. A slide cut short
// by an out or the end of the play has no touch, and ends where he was.
// A runner who hurries in late and drops a step from the bag has no room
// for the motion: he is drawn on his feet (null). At home there is no bag to
// stop him or to step up on: he goes on over the plate.
const SLIDE_REACH = 0.4
const HEAD_FIRST_MPS = 5.5 // his speed as his hand gets to the bag on a ball in play
// From the end of a feet-first slide to standing.
export const FEET_FIRST_UP_S = 1.18
// From lying on the base to standing on it, as MLB runners do.
export const HEAD_FIRST_UP_S = 1.75
const STEP_UP = 0.1
// How far he leans over to the side of the folded leg, in statures of trunk.
const LEAN_OVER = 0.16
const SLIDE_ROOM = 1.5
const BAG_M = 27.432 / Math.SQRT2
const BAGS = { 2: new V(0, 2 * BAG_M, 0), 3: new V(-BAG_M, BAG_M, 0) }
export function slideIn(actor, slide) {
  const from = poseAt(actor.track, slide.start).position
  // The track has a sample every 0.1 s. A runner who touched the bag is at
  // rest on it by the sample after his body stops.
  const touched = slide.at != null
  const past = slide.base === 4
  // Head first he does not stay on the middle of it: `slide.spot` is where his path stopped.
  const toward = slide.spot ? new V(...slide.spot) : poseAt(actor.track, slide.end + 0.1).position
  const run = toward.clone().sub(from)
  if (run.length() < 0.05) return null
  const heading = angle(run)
  // His leading foot stays ahead of a body that never reached the bag.
  const bag = BAGS[slide.base]
  if (!past && !touched && toward.distanceTo(bag) < SLIDE_REACH) toward.copy(bag)
  else if (past || !touched) toward.addScaledVector(run.normalize(), SLIDE_REACH)
  if (toward.distanceTo(from) < SLIDE_ROOM) return null
  const over = !past && !touched && toward.clone().sub(bag).dot(run) > 0.05 ? bag : null
  // That foot is there before his body stops.
  let at = slide.at ?? slide.start + 0.2
  if (!touched) while (at < slide.end && toward.distanceTo(poseAt(actor.track, at).position) > SLIDE_REACH) at += 0.01
  // Put out sliding, he takes the longer recovery of a runner who is out.
  const up = touched ? slide.up : undefined
  return {
    ...slide, at, touched, up, toward, spot: past && touched ? new V() : toward, heading, past: slide.spot ? pastOf(actor.track, toward, heading, slide.end) : 0, reach: SLIDE_REACH, stepUp: past ? 0 : STEP_UP, over,
  }
}

// A man who is on the ground at a base, after a slide or a dive back, gets up
// from there. The gait does not plan where his feet stay (#247).
export const goesDown = (play, actor) =>
  [...(play.slides ?? []), ...divesBack(play)].some((e) => e.runner === actor.id) || Boolean(stealSlide(play, actor))

// Head first into a base (MOTION-REFERENCES.md, "Head first, feet first and
// round a tag"). His hand is on the base when his foot would have been, and
// his body comes on a little behind it as the arm gives. With a man and the
// ball waiting there he goes by on the far side of the base from him
// (slide.away: 1 to his own right, -1 to his left) and reaches across with the
// near hand. He gets to his hands and knees, then up.
const ARM = 0.67 // shoulder to the palm of a nearly straight arm, in statures
const GIVE = 0.15 // how far his body comes on as the arm folds
const SHORT_M = 0.48
const WIDE = { bag: 0.36, plate: 0.6 }
const OVER_IT_M = [0.75, 1.1]
const BOW_S = 0.36
const BOW = 1
function bowOver(pose, heading, angle) {
  const spine = pose.neck.clone().sub(pose.pelvis)
  const gone = spine.clone().applyAxisAngle(across(heading), -angle).sub(spine)
  pose.neck.add(gone)
  for (const arm of pose.arms) {
    arm.shoulder.add(gone)
    arm.elbow.add(gone)
    arm.hand.add(gone)
  }
  // Both arms go down and out ahead of him together.
  const down = 0.8 * ease(angle, 0.25 * BOW, BOW)
  for (const [i, side] of [-1, 1].entries()) {
    const arm = pose.arms[i]
    const length = arm.shoulder.distanceTo(arm.elbow)
    arm.hand.lerp(point(arm.shoulder, heading, side * 0.06, 0.55 * length, -1.65 * length), down)
    const pole = arm.elbow.clone().sub(arm.shoulder).lerp(point(new V(), heading, side * 0.5, -1, 0), down)
    arm.elbow.copy(joint(arm.shoulder, arm.hand, pole, length))
  }
  if (pose.hipPitch != null) pose.hipPitch += 0.6 * angle
}
// How far a man who slid in head first turns to the base as he gets up, on his hands and knees
// and round the hand that keeps it, in radians.
const TURNS_TO_BASE = 0.85
const TURNS_BACK = 2.2 // one who slid on over it

export function headFirst(pose, actor, slide, t, style) {
  const { at, end, touched = true } = slide
  const start = slide.start
  if (t <= start - BOW_S) return
  const { stature, build } = style
  const { heading } = slide
  // Over the last step his chest goes down over the foot he will push off.
  if (t < at) bowOver(pose, heading, BOW * ease(t, start - BOW_S, start))
  const off = start - 0.06
  if (t <= off) return
  const home = slide.base === 4
  const up = slide.up ?? end + HEAD_FIRST_UP_S
  if (t > up) return
  const away = slide.away ?? 0
  const mirror = away ? -away : 1
  const ahead = slide.reach ?? 0
  // He pushes up off the dirt while he still slides on.
  const lying = Math.max(touched && !home ? Math.max(at + 0.2, end - 0.15) : end + 0.1, slide.tag ?? 0)
  const phase = (t - lying) / Math.max(0.001, up - lying)
  const gather = ease(phase, 0, 0.34)
  const stand = ease(phase, 0.55, 1)
  const down = lerp(start, at, 0.62)
  const reach = ease(t, off, down)

  // Where his hand would be with the arm straight ahead of him.
  const { spot } = slide
  const root = poseAt(actor.track, t).position
  const along = spot.clone().sub(root).dot(forward(heading)) - ahead * ease(t, start, at)
  const line = root.clone().addScaledVector(forward(heading), ahead * ease(t, start, at))
  // Out just short of the bag, his hand stops in front of it, with room for the glove.
  if (!touched && slide.short < SHORT_M)
    line.addScaledVector(forward(heading), (slide.short - SHORT_M) * ease(t, start, at))
  // He slides on past the base as far as the recording has him.
  const on = home || !touched || t < at ? 0 : Math.max(0, root.clone().sub(spot).dot(forward(heading)))
  if (!home && touched && along < 0) line.addScaledVector(forward(heading), along + on)
  if (!home && touched && t > at) {
    const speed = slide.speed ?? HEAD_FIRST_MPS
    // The recording that takes him past the base has this in it.
    const give = Math.max(0, GIVE - (slide.past ?? 0))
    line.addScaledVector(forward(heading), give * (1 - Math.exp((-speed * (t - at)) / GIVE)))
  }
  const wide = away * (home ? WIDE.plate : WIDE.bag) * stature * ease(t, start, lerp(start, at, 0.8))
  const behind = away ? 0.44 : 0.55
  const neck = point(line, heading, wide - (away ? 0 : 0.16 * mirror), -behind * stature, 0)
  // The palm comes down onto the top of the bag, or the plate, and stays there
  // as long as his arm is long enough. Out short of the bag, his hand is still
  // up at the height of the bag when it meets the glove, then goes down.
  const floor = home ? 0.047 : lerp(0.137, 0.047, touched ? 0 : ease(t, end + 0.02, end + 0.25))
  const palm = 0.049 * gather - 0.011 * (1 - gather) * ease(gather, 0, 0.1)
  const hand = line.clone()
  // On a steal the track already takes the hand to the bag. Keep it moving
  // at the recorded speed through an early tag, low enough to meet the mitt.
  const tagged = slide.tag < at
  // His hand keeps the base as he slides on over it, unless he goes so far that it stays out in
  // front of him. Then his body goes over the base and his feet end at it.
  const overIt = ease(slide.past ?? 0, OVER_IT_M[0], OVER_IT_M[1])
  if (touched && (!tagged || t >= at)) hand.lerp(spot, ease(t, at - 0.1, at) * (1 - overIt * ease(on, 0, 0.3)))
  // Then he turns round and puts that hand back on the base, and gets up facing it.
  const back = home ? 0 : overIt * gather
  const faced = heading + (home ? 0 : lerp(TURNS_TO_BASE, TURNS_BACK, overIt) * mirror * gather)
  if (back) {
    hand.lerp(spot, back)
    neck.lerp(point(spot, faced, -0.16 * mirror, -0.6 * stature, 0), back)
  }
  if (away) hand.addScaledVector(across(heading), away * (home ? 0.08 : 0.1) * ease(t, start, at))
  if (home && touched) hand.lerp(point(neck, heading, 0.3 * mirror, 0.3, 0), ease(t, at + 0.03, at + 0.3))
  const offBag = home || !touched ? 0 : ease(Math.hypot(hand.x - spot.x, hand.y - spot.y), 0.2, 0.36) * overIt
  hand.z = lerp(floor, 0.047, offBag) + Math.min(0.06, 1.5 * Math.max(0, (tagged ? slide.tag : at) - t)) + palm
  const shoulder = point(neck, heading, mirror * 0.203 * build, 0, 0).setZ(0.33 * stature)
  const arm = hand.clone().sub(shoulder)
  if (arm.length() > ARM * stature) {
    const flat = Math.sqrt(Math.max(0.01, (ARM * stature) ** 2 - arm.z ** 2))
    const { z } = hand
    hand.copy(shoulder).addScaledVector(arm.setZ(0).normalize(), flat).setZ(z)
  }
  prone(pose, { heading: faced, hand, neck, reach, phase, gather, stand, bag: !home && touched && spot, stepsOff: true, mirror,
    flying: 4 * reach * (1 - reach), longLegs: 1, legsUp: ease(reach, 0.15, 0.85) * (1 - ease(t, down - 0.06, down + 0.14)), prop: ease(t, at + 0.1, at + 0.45) * (1 - gather), over: ease(t, at - 0.1, at + 0.2) }, style)
}
