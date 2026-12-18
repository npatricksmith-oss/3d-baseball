import { ballAt, poseAt } from './tracks.js'
import { Vector3 as V } from 'three'
import { legTarget } from './legs.js'
import { across, angle, ease, joint, lerp, point, turn } from './motion.js'

// The replay switches straight from the intercept to a low carry at
// the fielder’s feet, sometimes two metres back. Keep the glove in front
// of the chest while the free hand braces and the elbows come under it.
export function divingStop(event, t, root, heading, side, stature, ball) {
  if (!event?.diving) return null
  const dt = t - event.at
  const weight =
    ease(dt, -0.483, -0.021) *
    (event.riseAt ? 1 - ease(t, event.riseAt - 0.31, event.riseAt + 0.02) : 1)
  if (!weight) return null
  const long = ease(event.offset, 1.65, 2.25)
  const short = 1 - ease(event.offset, 0.69, 1.43)
  const gather = event.terminal ? 0 : ease(dt, 0.011, 0.299 + 0.216 * long)
  const plant = event.terminal ? 0 : ease(dt, 0.003, 0.242 + 0.194 * long)
  const launch = 1 - ease(dt, -0.3, 0.015)
  const settle = event.terminal ? ease(dt, 0, 0.46) : 0
  const web = event.point.clone()
  if (dt < 0) web.add(root).sub(poseAt(event.actor.track, event.at).position)
  web.z = Math.max(web.z, 0.131)
  if (gather) {
    const held = ballAt(ball, event.heldAt)
    web.lerp(point(root, heading, -side * 0.014, 0, held.z - 0.014), gather)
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
// throwing-side knee. Bring the lead cleat under the body before rising.
export function diveStep(event, t, glove, side, hip, pelvis, heading, style) {
  const dt = t - event.at
  const riseAt = event.riseAt
  const up = riseAt ? t - riseAt : -10
  const weight =
    ease(dt, -0.51, -0.177) * (1 - (glove ? ease(up, 0.175, 0.361) : ease(up, 0.084, 0.274)))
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
  return { ankle: landing, weight, toe, heel }
}

// A pickoff records the path of the reaching hand separately from the
// running track. Lay the body out behind it, then push back up over the bag.
export function diveBack(pose, play, t, style) {
  const dive = play.dive
  const { leave, end, up, touch } = dive
  if (t <= leave || t > up) return
  const from = new V(...dive.from)
  const to = new V(...dive.to)
  const heading = angle(to.clone().sub(from))
  const glide = t < end ? (t - leave) / (end - leave) : 1
  const tag = play.catches[0]?.tags[0]?.at
  const rise = ease(t, Math.max(end + 0.32, tag ?? end), up)
  const weight = ease(glide, 0, 1) * (1 - rise)
  const hand = from.lerp(to, glide)
  // The open fingers extend 47 mm below the hand target. Descend at
  // 1.5 m/s onto the 9 cm bag, stopping short if the tag ends the glide.
  const descent = Math.min(0.4, 1.5 * (touch - Math.min(t, end)))
  hand.z = 0.137 + descent
  const span = style.stature
  const neck = point(hand, heading, -0.16, -0.55 * span, 0).setZ(0.33 * span)
  const pelvis = point(neck, heading, 0, -0.5 * span, -0.14 * span)
  const spine = pose.neck.clone().sub(pose.pelvis)
  spine.lerp(neck.clone().sub(pelvis), weight).setLength(0.52 * span)
  pose.pelvis.lerp(pelvis, weight)
  pose.neck.copy(pose.pelvis).add(spine)
  for (const key of ['hips', 'chest', 'head']) pose[key] = turn(pose[key], heading, weight)
  pose.look = lerp(pose.look, -0.42, weight)

  for (const [i, side] of [-1, 1].entries()) {
    const arm = pose.arms[i]
    const target = i ? hand : point(neck, heading, -0.36, 0.22, 0).setZ(0.055)
    arm.shoulder.lerp(point(neck, heading, side * 0.203 * style.build, 0, 0), weight)
    arm.hand.lerp(target, weight)
    const pole = point(new V(), heading, side, -0.38, -0.24)
    arm.elbow.lerp(joint(arm.shoulder, arm.hand, pole, 0.343 * span), weight)
    arm.open = lerp(arm.open, 0.94, weight)
    arm.roll = (i ? 0.25 : 0.45) * weight
    arm.hinge = (i ? 0.4 : 0.8) * weight

    const leg = pose.legs[i]
    const hip = leg.hip.lerp(point(pelvis, heading, side * 0.11 * style.build, 0, 0), weight)
    const trail = point(pelvis, heading, side * 0.23, -0.86 * span, 0).setZ(0.21)
    const ankle = leg.print.clone().lerp(trail, weight)
    // Kick the heels up as the knees come down. Swing the lead foot
    // outside the hip to get back onto the bag after a completed glide.
    if (!i && touch === end)
      ankle.lerp(point(to, heading, -0.16, -0.025, 0.092), ease(rise, 0.45, 1))
    const lift = Math.sin(Math.PI * weight)
    ankle.z += 0.26 * lift
    if (rise) ankle.addScaledVector(across(heading), side * 0.22 * lift)
    const toe = turn(leg.toe, heading + side * 0.08, weight)
    pose.legs[i] = legTarget(
      hip, ankle, toe, lerp(leg.heel, 1.41, weight), pose.hips, leg.length, leg.opening,
    )
    pose.legs[i].runner = true
  }
}
