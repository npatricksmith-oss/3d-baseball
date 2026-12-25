import { ballAt, poseAt } from './tracks.js'
import { Vector3 as V } from 'three'
import { legTarget, soleHeight } from './legs.js'
import { across, angle, ease, forward, joint, lerp, point, turn } from './motion.js'

// The replay switches straight from the intercept to a low carry at
// the fielder’s feet, sometimes two metres back. Keep the glove in front
// of the chest while the free hand braces and the elbows come under it.
export function divingStop(event, t, root, heading, side, stature, ball) {
  if (!event?.diving) return null
  const dt = t - event.at
  const weight =
    ease(dt, -0.483, -0.021) *
    // He has the ball before he starts up, however soon the rise is recorded.
    (event.riseAt ? 1 - ease(t, Math.max(event.riseAt - 0.31, event.at + 0.03), Math.max(event.riseAt + 0.02, event.at + 0.25)) : 1)
  if (!weight) return null
  const long = ease(event.offset, 1.65, 2.25)
  const short = 1 - ease(event.offset, 0.69, 1.43)
  // With no ball in the glove he stays laid out, then gathers himself to rise.
  const rise = event.missed ? ease(t, event.riseAt - 0.8, event.riseAt - 0.3) : null
  const gather = event.terminal ? 0 : rise ?? ease(dt, 0.011, 0.299 + 0.216 * long)
  const plant = event.terminal ? 0 : rise ?? ease(dt, 0.003, 0.242 + 0.194 * long)
  const launch = 1 - ease(dt, -0.3, 0.015)
  const settle = event.terminal || event.missed ? ease(dt, 0, 0.46) * (1 - plant) : 0
  const web = event.point.clone()
  if (dt < 0) web.add(root).sub(poseAt(event.actor.track, event.at).position)
  if (event.missed) web.z = lerp(web.z, 0.131, ease(dt, 0, 0.3))
  web.z = Math.max(web.z, 0.131)
  if (gather) {
    const low = event.missed ? 0.3 : ballAt(ball, event.heldAt).z
    web.lerp(point(root, heading, -side * 0.014, 0, low - 0.014), gather)
  }
  const extension = (0.57 - 0.134 * short) * stature - 0.098 * settle
  const neck = point(
    web,
    heading,
    side * lerp(0.162, 0.069, gather),
    -lerp(extension, 0.27, plant),
    0,
  )
  let tilt = lerp(1.3 - 0.227 * short - 0.45 * launch, 0.68 + 0.341 * long, plant)
  neck.z = lerp(
    0.407 + 0.136 * short - 0.063 * settle + 0.234 * launch,
    0.295 + 0.518 * stature * Math.cos(tilt),
    plant,
  )
  // For a high diving catch raise the chest about the hips so the
  // pocket stays inside arm reach as he lands. Keep the spine length.
  if (event.terminal) {
    const spine = 0.518 * stature
    const hipHeight = neck.z - spine * Math.cos(tilt)
    const lift = Math.max(0, web.z - neck.z - 0.36 * stature)
    neck.z = Math.min(neck.z + lift, hipHeight + spine)
    tilt = Math.acos(Math.min(1, (neck.z - hipHeight) / spine))
  }
  const pelvis = point(
    neck,
    heading,
    0,
    -0.518 * stature * Math.sin(tilt),
    -0.518 * stature * Math.cos(tilt),
  )
  pelvis.z = lerp(pelvis.z, 0.295, plant)
  const push = ease(plant, 0.456, 0.993) * (1 - 0.752 * long)
  const brace = point(neck, heading, side * 0.366, 0.229 + 0.073 * plant, 0).setZ(
    0.052 -
      0.005 * ease(stature, 1.005, 1.049) +
      0.067 * push +
      0.16 * launch +
      0.009 * Math.sin(Math.PI * push),
  )
  return { weight, pelvis, neck, web, brace, push }
}

// Trail both feet for a full dive. For a shorter stop drop onto the
// throwing-side knee. Bring the lead cleat under the body before rising,
// and clear the turf whenever either foot swings forward during the rise.
export function diveStep(event, t, glove, side, hip, pelvis, heading, style) {
  const dt = t - event.at
  const riseAt = event.riseAt
  const up = riseAt ? t - riseAt : -10
  // With no ball to throw he runs off the planted foot sooner.
  const early = event.missed ? 0.03 : 0
  const weight =
    ease(dt, -0.51, -0.177) *
    (1 - (glove ? ease(up, 0.175 - early, 0.361 - early) : ease(up, 0.084, 0.274)))
  if (!weight) return null
  const extended = !glove || event.offset > 1.7 || event.terminal
  const stand = !glove ? 0 : extended ? ease(up, -0.101, 0.104) : ease(up, -0.22, -0.032)
  const lift = Math.sin(Math.PI * stand)
  const incoming = angle(event.facing)
  const trail = extended ? 0.209 + (glove ? 0.102 : 0.049) * (1 - ease(dt, -0.036, 0.27)) : 0.099
  // Solve the length of the trailing step with the bent knee on
  // the turf. Keep the studs down until the other foot is under him.
  const rise = (hip.z + trail) * 0.5 - 0.093
  const lateral = 0.242 - 0.109 * style.build
  const step = (0.875 * style.stature) ** 2 - (hip.z - trail) ** 2
  const kneeDown =
    4 * ((0.443 * style.stature) ** 2 + 0.001 - rise ** 2) - (hip.z - trail) ** 2 - lateral ** 2
  const impact = ease(dt, -0.166, 0.014) * (1 - ease(hip.z, 0.304, 0.497))
  const span = Math.sqrt(Math.max(0.164, lerp(step, kneeDown, impact)))
  const landing = point(
    pelvis,
    heading,
    side * (extended ? 0.242 : 0.447),
    extended ? -span : 0.48,
    0,
  )
  landing.z = trail
  if (stand) {
    const pivot = point(
      poseAt(event.actor.track, riseAt + 0.073).position,
      incoming,
      side * (extended ? 0.279 : 0.472),
      -0.112,
      0.092,
    )
    landing.lerp(pivot, stand)
    landing.addScaledVector(across(heading), side * (extended ? 0.135 : 0.062) * lift)
    landing.z += (extended ? 0.045 : 0.068) * lift
  }
  const toe =
    turn(
      heading + side * (extended ? 0.064 : 0.567),
      incoming + side * (extended ? 0.24 : 0.549),
      stand,
    ) +
    side * 0.333 * lift
  const heel = (extended ? 1.413 : -0.092) * (1 - stand)
  // Keep the entire sole above the turf while bringing either shoe forward
  // as the fielder rises. Preserve planted contact before and after the swing.
  let clear = 0
  if (riseAt && dt > 0.25) {
    if (glove) {
      // As the dive pose fades out, the glove foot begins moving with the pelvis
      // before stand peaks; clear the turf modestly until the step swings through.
      const preLift = ease(up, -0.32, -0.20) * (1 - stand) * 0.055
      clear = Math.max((extended ? 0.11 : 0.09) * lift, preLift)
    } else {
      // Keep the trailing cleat just clear while the pelvis rises; defense.js lifts
      // it higher once stop.weight fades and the foot swings into the first stride.
      clear = 0.055 * ease(up, -0.31, -0.18)
    }
  }
  if (clear > 0) landing.z = Math.max(landing.z, soleHeight(heel) + clear)
  return { ankle: landing, weight, toe, heel, clear }
}

// How high the top of a bag stands above the dirt (field.js), in metres.
const BAG_TOP = 0.09

// Every runner's dive back to his base: to beat a pickoff (play.dive), or on
// a ball in play, mostly after a catch (play.divesBack). One who was a step
// from the bag when he left his feet has no room for the motion and is drawn
// on them.
const DIVE_ROOM = 0.5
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
export function diveBack(pose, dive, tag, t, style) {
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
  prone(pose, { heading, hand, neck, reach, phase, gather, stand, bag: touch === end && to }, style)
}

// Laid out behind the reaching hand, then up. `reach` is how much of him is
// down there and `phase` how far he is with getting up: the hips come forward
// into a crouch (`gather`), then he stands (`stand`). `mirror` is 1 when the
// right hand reaches and -1 for the left. `bag` is the middle of the base he
// steps onto, if he does.
function prone(pose, { heading, hand, neck, reach, phase, gather, stand, bag, mirror = 1 }, style) {
  const span = style.stature
  const weight = reach * (1 - stand)
  neck.setZ(0.33 * span)
  const pelvis = point(neck, heading, 0, -0.5 * span, -0.14 * span)
  const down = pelvis.clone()
  pelvis.addScaledVector(point(new V(), heading, 0, 0.48, 0.29), gather * span)
  neck.addScaledVector(point(new V(), heading, 0, 0.45, 0.36), gather * span)
  const spine = pose.neck.clone().sub(pose.pelvis)
  spine.lerp(neck.clone().sub(pelvis), weight).setLength(0.52 * span)
  pose.pelvis.lerp(pelvis, weight)
  pose.neck.copy(pose.pelvis).add(spine)
  for (const key of ['hips', 'chest', 'head']) pose[key] = turn(pose[key], heading, weight)
  if (pose.hipPitch != null) pose.hipPitch *= 1 - weight
  pose.look = lerp(pose.look, -0.42, weight)

  for (const [i, side] of [-1, 1].entries()) {
    const arm = pose.arms[i]
    const leads = side === mirror
    const target = leads ? hand : point(neck, heading, -0.36 * mirror, 0.22, 0).setZ(0.055 + 0.032 * gather)
    arm.shoulder.lerp(point(neck, heading, side * 0.203 * style.build, 0, 0), weight)
    arm.hand.lerp(target, weight)
    const pole = point(new V(), heading, side, -0.38, -0.24)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * span), weight)
    arm.open = lerp(arm.open, 0.94, weight)
    arm.roll = (leads ? 0.25 : 0.45) * weight
    arm.hinge = (leads ? 0.4 : 0.8) * weight

    const leg = pose.legs[i]
    const hip = leg.hip.lerp(point(pelvis, heading, side * 0.11 * style.build, 0, 0), weight)
    // Swing the other foot wide of the knee. The trailing foot follows
    // after the lead foot is down. A runner tagged short stays off the bag.
    const step = leads ? ease(phase, 0.05, 1) : gather
    // The foot that steps onto the bag is set down on top of it. Aimed at
    // the dirt underneath, it came in below the top and through the side.
    // It goes where he then stands, if that is on the bag, so that it stays
    // there as he gets up.
    let plant = leg.print
    if (!leads && bag) {
      const onBag = Math.hypot(plant.x - bag.x, plant.y - bag.y) < 0.2
      plant = (onBag ? plant.clone() : point(bag, heading, -0.16 * mirror, -0.025, 0)).setZ(0.092 + BAG_TOP)
    }
    const trail = point(down, heading, side * 0.23, -0.86 * span, 0).setZ(0.21)
    const ankle = leg.print.clone().lerp(trail, reach).lerp(plant, step)
    if (phase > 0) {
      // The trailing toe needs room to clear the rounded edge of the bag
      // and swing past the planted shoe before settling into the stance.
      const lift = Math.sin(Math.PI * step)
      // The trailing foot is put down from above. It stays up while it
      // swings in beside the bag, then comes straight down.
      ankle.z += leads ? 0.15 * Math.sqrt(lift) : 0.09 * lift
      ankle.addScaledVector(across(heading), side * (leads ? 0.19 * (1 + step) : 0.34) * lift)
    } else ankle.z += 0.22 * Math.sin(Math.PI * reach)
    const trailWeight = reach * (1 - step)
    const toe = turn(leg.toe, heading + side * 0.08, trailWeight)
    pose.legs[i] = legTarget(
      hip, ankle, toe, lerp(leg.heel, 1.41, trailWeight), pose.hips, leg.length, leg.opening,
    )
    const solved = pose.legs[i]
    // While the cleat swings around the hip, fold the knee out to
    // the side. The standing solver points it into the dirt here.
    const fold = ease(step, 0, 0.16) * (1 - ease(step, 0.62, 0.95))
    if (fold > 0) {
      const guide = point(new V(), heading, side, 1, 0.22)
      const bent = joint(hip, solved.ankle, guide, leg.length)
      solved.knee.lerp(bent, fold)
    }
    solved.runner = true
  }
}

// steal::slide_track ends the short running samples with one long glide
// to the earlier of touch and tag, then an optional stationary sample.
// The export names the runners who go in head first (play.headFirst). Draw the
// others feet first, including the trail runner of a double steal, without
// inferring a slide on an ordinary walk. With no throw he goes in standing up.
const steals = new WeakMap()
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
  for (let i = track.length - 1; i > 0; i--) {
    const [end, to] = track[i]
    const [start, origin] = track[i - 1]
    const delta = new V(...to).sub(new V(...origin))
    if (delta.length() < 0.001) continue
    const tagged = play.catches?.some(c => c.tags?.some(tag => tag.runner === actor.id))
    if (end - start <= 0.451 && (tagged || end - start >= 0.449) &&
        delta.length() > 1 && delta.x < 0 && (from ? delta.y < 0 : delta.y > 0)) {
      // How far from the bag the glide stops. Tagged short of it, he never gets there.
      const short = from ? Math.abs(to[0] + to[1]) / Math.SQRT2 : Math.abs(to[0]) * Math.SQRT2
      slide = { from, start, end, heading: angle(delta), spot: new V(...to),
        speed: delta.length() / (end - start), headFirst: play.headFirst?.includes(actor.id) ?? false,
        short, touched: short < 0.07 }
    }
    break
  }
  steals.set(track, slide)
  return slide
}

// The recorded track follows the runner through a close force to the bag.
// As his feet come forward the hips drop behind that point. Keep one heel
// at second while the other knee folds, then gather over the planted foot.
export function feetFirst(pose, actor, slide, t, style) {
  const { at, end } = slide
  const start = slide.start ?? Math.min(at - 0.06, end - 0.43)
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
  const down = ease(t, start, slide.speed ? Math.min(start + 0.32, end) : start + 0.32)
  const gather = ease(t, end + 0.27 * rise, end + 0.67 * rise)
  const stand = ease(t, end + 0.56 * rise, end + rise)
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
  const seat = point(root, heading, -0.075 * mirror, (-0.83 + 0.53 * gather) * stature,
    0.19 + 0.33 * gather)
  // The heel stops at the recorded instant. Absorb the last fraction
  // of a stride at the knee, with the belt settling over the next beat.
  if (slide.speed) {
    const span = 0.085
    const dt = t - end
    const follow = 1 - Math.max(0, 1 - Math.abs(dt) / span) ** 2
    seat.addScaledVector(forward(heading), slide.speed * span / 4 * follow * (1 - gather))
  }
  const lean = -0.61 + 1.14 * gather
  const back = point(new V(), heading, 0, Math.sin(lean), Math.cos(lean))
  const spine = pose.neck.clone().sub(pose.pelvis).lerp(back, weight).setLength(0.52 * stature)
  pose.pelvis.lerp(seat, weight)
  pose.neck.copy(pose.pelvis).add(spine)
  for (const key of ['hips', 'chest', 'head']) pose[key] = turn(pose[key], heading, weight)
  if (pose.hipPitch != null) pose.hipPitch *= 1 - weight
  pose.look = lerp(pose.look, 0.26 * (1 - gather), weight)

  for (const [i, side] of [-1, 1].entries()) {
    const leg = pose.legs[i]
    const hip = leg.hip.lerp(point(seat, heading, side * 0.105 * build, 0, 0), weight)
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
      ? point(root, heading, 0.04 * mirror, -0.024, 0.118 + lift)
      : point(seat, heading, -0.285 * mirror, 0.36 * (1 - gather), 0).setZ(0.105)
    const ankle = leg.print.clone().lerp(print, weight)
    // Safe, he stands up on the bag. His trailing foot steps up onto it
    // from the dirt and must not be dragged through its side.
    if (slide.stepUp && !leads) ankle.z += slide.stepUp * 4 * stand * (1 - stand)
    const toe = turn(leg.toe, heading + (leads ? 0 : -0.54 * mirror), weight)
    const heel = lerp(leg.heel, (leads ? -1.19 : -0.25) * (1 - gather), weight)
    // As the leading foot comes forward, pitching its toe up can put the
    // heel in the dirt before the runner is down. Carry it clear through
    // the transition, leaving the recorded touch and final plant alone.
    const clear = slide.reach && leads ? 0.04 * 4 * down * (1 - down) : 0
    pose.legs[i] = legTarget(hip, ankle, toe, heel, pose.hips, leg.length, leg.opening, clear)
    pose.legs[i].runner = true

    const arm = pose.arms[i]
    arm.shoulder.lerp(point(pose.neck, heading, side * 0.205 * build, 0, -0.04), weight)
    // Keep the arm opposite the leading leg ahead until
    // the runner draws his feet back under him to stand.
    const counter = slide.reach ? 0.1 * (1 - gather) : 0
    arm.hand.lerp(point(arm.shoulder, heading, side * 0.363, 0.32 - side * mirror * counter, 0.18 - 0.48 * gather), weight)
    const pole = point(new V(), heading, side, -0.3, -0.75)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * stature), weight)
    arm.open = lerp(arm.open, 0.89, weight)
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
const SLIDE_ROOM = 1.5
export function slideIn(actor, slide) {
  const from = poseAt(actor.track, slide.start).position
  // The track has a sample every 0.1 s. A runner who touched the bag is at
  // rest on it by the sample after his body stops.
  const touched = slide.at != null
  const past = slide.base === 4
  const toward = poseAt(actor.track, touched ? slide.end + 0.1 : slide.end).position
  const run = toward.clone().sub(from)
  if (run.length() < 0.05) return null
  const heading = angle(run)
  // His leading foot stays ahead of a body that never reached the bag.
  if (!touched || past) toward.addScaledVector(run.normalize(), SLIDE_REACH)
  if (toward.distanceTo(from) < SLIDE_ROOM) return null
  // Put out sliding, he takes the longer recovery of a runner who is out.
  const up = touched ? slide.up : undefined
  return {
    ...slide, at: slide.at ?? slide.end, touched, up, toward, spot: past && touched ? new V() : toward, heading, reach: SLIDE_REACH, stepUp: past ? 0 : STEP_UP,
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
export function headFirst(pose, actor, slide, t, style) {
  const { at, end, touched = true } = slide
  const start = slide.start
  if (t <= start) return
  const { stature, build } = style
  const { heading } = slide
  const home = slide.base === 4
  const up = slide.up ?? end + HEAD_FIRST_UP_S
  if (t > up) return
  const away = slide.away ?? 0
  const mirror = away ? -away : 1
  const ahead = slide.reach ?? 0
  const lying = Math.max(end + 0.27, slide.tag ?? end)
  const phase = (t - lying) / Math.max(0.001, up - lying)
  const gather = ease(phase, 0, 0.6)
  const stand = ease(phase, 0.59, 1)
  const reach = ease(t, start, lerp(start, at, 0.85))

  // Where his hand would be with the arm straight ahead of him.
  const { spot } = slide
  const root = poseAt(actor.track, t).position
  const along = spot.clone().sub(root).dot(forward(heading)) - ahead * ease(t, start, at)
  const line = root.clone().addScaledVector(forward(heading), ahead * ease(t, start, at))
  // Out just short of the bag, his hand stops in front of it, with room for the glove.
  if (!touched && slide.short < SHORT_M)
    line.addScaledVector(forward(heading), (slide.short - SHORT_M) * ease(t, start, at))
  if (!home && touched && along < 0) line.addScaledVector(forward(heading), along)
  if (!home && touched && t > at) {
    const speed = slide.speed ?? HEAD_FIRST_MPS
    line.addScaledVector(forward(heading), GIVE * (1 - Math.exp((-speed * (t - at)) / GIVE)))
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
  if (touched) hand.lerp(spot, ease(t, at - 0.1, at))
  if (away) hand.addScaledVector(across(heading), away * (home ? 0.08 : 0.1) * ease(t, start, at))
  if (home && touched) hand.lerp(point(neck, heading, 0.3 * mirror, 0.3, 0), ease(t, at + 0.03, at + 0.3))
  hand.z = floor + Math.min(0.4, 1.5 * Math.max(0, at - t)) + palm
  const shoulder = point(neck, heading, mirror * 0.203 * build, 0, 0).setZ(0.33 * stature)
  const arm = hand.clone().sub(shoulder)
  if (arm.length() > ARM * stature) {
    const flat = Math.sqrt(Math.max(0.01, (ARM * stature) ** 2 - arm.z ** 2))
    const { z } = hand
    hand.copy(shoulder).addScaledVector(arm.setZ(0).normalize(), flat).setZ(z)
  }
  prone(pose, { heading, hand, neck, reach, phase, gather, stand, bag: !home && touched && spot, mirror }, style)
}
