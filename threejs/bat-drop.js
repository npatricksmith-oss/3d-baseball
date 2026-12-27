import { Quaternion, Vector3 as V } from 'three'
import { clamp, ease, lerp } from './axes.js'
import { CARRY_S } from './bat-carry.js'
import { batToss } from './bat-toss.js'
import { carriedBat } from './swing.js'
import { drawnBat } from './bat-look.js'
import { batAt, poseAt } from './tracks.js'

// Matches the lofted bat mesh in scene.js: local +X runs from knob (0) to tip (0.8636).
export const BAT_PROFILE = [
  [0, 0.022],
  [0.012, 0.025],
  [0.021, 0.0118],
  [0.3, 0.0118],
  [0.36, 0.0128],
  [0.48, 0.019],
  [0.65, 0.032],
  [0.85, 0.034],
  [0.8636, 0.03],
]
export const BAT_COM = 0.56
// Lying flat on the dirt touching both the knob rim (0.012, r=0.025) and barrel (0.65, r=0.032).
export const REST_PITCH = Math.asin((0.032 - 0.025) / (0.65 - 0.012))
export const REST_COM_Z = 0.025 + (BAT_COM - 0.012) * Math.sin(REST_PITCH)

const GRAVITY = 9.81
// The share of his speed that the bat has as it leaves his hand.
const KEEPS = 0.75
// How far a bat that he tried to stop goes on toward the far batter's box as it
// falls, clear of his legs as he runs (m). Chosen for that; no source gives it.
const TOSS = 0.9
const SKIP_FRACTION = 0.14
const BOUNCE_HORIZONTAL_SCALE = 0.62
const X_AXIS = new V(1, 0, 0)
const Y_AXIS = new V(0, 1, 0)
const Z_AXIS = new V(0, 0, 1)

// When the recording first moves the batter off his spot in the box.
export function leaves(track) {
  if (!track?.length) return null
  const [x, y] = track[0][1]
  const i = track.findIndex(([, at]) => at[0] !== x || at[1] !== y)
  return i > 0 ? track[i - 1][0] : null
}

// A hitter who holds up his swing stands over the stopped bat while the pitch
// goes by (hold) and brings the bat back to his shoulder (back). His feet stay
// where his stride put them while he looks at the ball in the mitt (watch).
// Then he steps back into his stance (step). Seconds, one after the other, from
// MLB clips: MOTION-REFERENCES.md, "A swing he starts and holds up".
export const CHECK = Object.freeze({ hold: 0.2, back: 0.35, watch: 0.25, step: 0.6 })
const STEPS_AT = CHECK.hold + CHECK.back + CHECK.watch
// From the end of the bat's track until he is in his stance again.
export const CHECK_S = STEPS_AT + CHECK.step

// How long after the start of his swing the bat stopped (s): from the first to
// the second the way back gets longer. Chosen so that the barrel comes back at
// 15 m/s at the most; no source gives it.
const LATE_STOP = [0.08, 0.16]
const SLOWER = 0.6

// Where the swing's own clock stands at time `t` of the play. A swing
// runs on with the play. A take is over when the bat's track ends. A
// checked swing stops there too, then runs back to where it started. The
// recording of a bunt takes the bat back itself.
// scene.js (the bat) and swing.js (the hitter) read the same clock.
export function swingClock(timing, t) {
  const { launch, finish, take, checked, goes, bunt } = timing
  if (t <= finish || !(take || checked)) return t
  if (take || bunt) return finish
  const at = t - finish
  // Given first base before he could step back, he goes from where he stands.
  const stays = goes == null || goes >= finish + CHECK_S
  const step = stays ? ease(at, STEPS_AT, CHECK_S) : 0
  // A bat stopped out near the plate has a long way back. It takes the time that
  // he looks into the mitt as well, up to his first step to first base, and is
  // slower where the swing was fast.
  const late = ease(finish - launch, ...LATE_STOP)
  const soonest = CHECK.hold + CHECK.back
  const back = Math.max(soonest, Math.min(soonest + CHECK.watch * late, goes == null ? Infinity : goes - finish))
  const left = (1 - ease(at, CHECK.hold, back)) ** lerp(1, SLOWER, late)
  return lerp(launch, finish, left) * (1 - step)
}

// The hips and shoulders of a hitter who holds up are too heavy to stop as
// short as the bat. They slow down over the last of its way and just after it.
const BRAKE_FROM = 0.04
const BRAKE_S = 0.1
const stopAt = (finish) => finish - BRAKE_FROM + BRAKE_S / 2

// The clock of his body, from the clock of the bat. `t` is the time of the play.
export function bodyClock({ launch, finish, checked, bunt }, clock, t, back) {
  if (!checked || bunt) return clock
  if (back && t >= finish - BRAKE_FROM + BRAKE_S || back && t < finish)
    return clock <= launch ? clock : lerp(launch, stopAt(finish), (clock - launch) / (finish - launch))
  const s = Math.max(0, t - finish + BRAKE_FROM)
  return s ? finish - BRAKE_FROM + s - s * s / (2 * BRAKE_S) : clock
}

// How far the bat of a hitter who held up is back at his shoulder, 0 to 1.
export const broughtBack = ({ launch, finish, checked, bunt }, clock) =>
  checked && !bunt ? clamp((finish - clock) / (finish - launch), 0, 1) : 0

// When the bat leaves his bottom hand, for both scene.js (loose bat) and swing.js
// (opening hands). Returns null when the batter stays in the box.
export function batReleaseTime(play, actor, timing) {
  if (!timing) return null
  const went = leaves(actor.track)
  if (went == null) return null
  // One running out a swing takes his bat a step or two up the line.
  // One who tried to stop has it low in front of him, and lets go there.
  if (timing.stopped && !timing.checked && !timing.bunt) return timing.finish
  return batToss(play, actor, timing)?.at ?? Math.max(timing.finish, went) + CARRY_S
}

// Lowest height (world Z) across every loft station of the bat mesh.
export function lowestBatPoint(center, rotation) {
  const axis = X_AXIS.clone().applyQuaternion(rotation).normalize()
  const perp = Math.sqrt(Math.max(0, 1 - axis.z * axis.z))
  let lowest = Infinity
  for (const [station, radius] of BAT_PROFILE) {
    const z = center.z + (station - BAT_COM) * axis.z - radius * perp
    if (z < lowest) lowest = z
  }
  return lowest
}

function validVector(v) {
  return !!v && Number.isFinite(v.x) && Number.isFinite(v.y) && Number.isFinite(v.z)
}

function validQuat(q) {
  return (
    !!q &&
    Number.isFinite(q.x) &&
    Number.isFinite(q.y) &&
    Number.isFinite(q.z) &&
    Number.isFinite(q.w) &&
    q.lengthSq() > 1e-8
  )
}

function restQuaternion(yaw, pitch = REST_PITCH) {
  const qPitch = new Quaternion().setFromAxisAngle(Y_AXIS, -pitch)
  return new Quaternion().setFromAxisAngle(Z_AXIS, yaw).multiply(qPitch)
}

// Plan a pure, seek-safe bat release for a play. Returns null if the batter
// never leaves the box (or the play has no bat track).
const drops = new WeakMap()
export function batDrop(play, actor, timing, base) {
  if (!play) return null
  const kept = drops.get(play)
  if (kept && kept.actor === actor && kept.timing === timing && kept.base === base) return kept.drop
  const drop = planDrop(play, actor, timing, base)
  drops.set(play, { actor, timing, base, drop })
  return drop
}

function planDrop(play, actor, timing, base) {
  if (!play?.bat?.length || !timing || !actor?.track?.length) return null
  const at = batReleaseTime(play, actor, timing)
  if (at == null) return null

  const toss = batToss(play, actor, timing)
  const kind = toss ? 'walk' : 'swing'
  const sampleAt = swingClock(timing, at)
  const boxSide = Math.sign(actor.track[0][1][0]) || -1
  const raw = at > timing.finish ? carriedBat(play, actor, at, timing, base) : batAt(drawnBat(play), sampleAt)

  let startRot, startCenter
  if (validVector(raw?.position) && validQuat(raw?.rotation)) {
    startRot = raw.rotation.clone().normalize()
    const axis = X_AXIS.clone().applyQuaternion(startRot)
    startCenter = raw.position.clone().addScaledVector(axis, BAT_COM)
  } else {
    // Guard against a corrupted finish pose so playback stays finite and visible.
    startRot = restQuaternion(boxSide < 0 ? Math.PI : 0, 0.35)
    startCenter = new V(boxSide * 0.85, 0, 1.2)
  }

  // Keep a bad below-ground finish pose out of the dirt from the first frame.
  const startLow = lowestBatPoint(startCenter, startRot)
  if (startLow < 0) startCenter.z -= startLow

  if (toss) return { at, sampleAt, kind, ...tossFlight(toss, startCenter, startRot) }

  const startAxis = X_AXIS.clone().applyQuaternion(startRot)
  const startYaw =
    Math.hypot(startAxis.x, startAxis.y) > 1e-4
      ? Math.atan2(startAxis.y, startAxis.x)
      : boxSide < 0
        ? Math.PI
        : 0

  // A hitter running out a swing opens his hand on the way to first. The bat
  // keeps most of his speed, so it falls behind him.
  const slideDuration = 0.18
  const yawDrift = -boxSide * 0.4

  const dropHeight = Math.max(0, startCenter.z - REST_COM_Z)
  const flightDuration = Math.sqrt((2 * dropHeight) / GRAVITY)
  const impactSpeed = GRAVITY * flightDuration
  const skipSpeed = SKIP_FRACTION * impactSpeed
  const skipDuration = (2 * skipSpeed) / GRAVITY
  const restDuration = flightDuration + skipDuration + slideDuration

  // Normalize horizontal ground speed so position and horizontal velocity are
  // continuous across flight, bounce and damped slide.
  const travelSpan =
    flightDuration +
    BOUNCE_HORIZONTAL_SCALE * skipDuration +
    0.5 * BOUNCE_HORIZONTAL_SCALE * slideDuration
  const here = poseAt(actor.track, at).position
  const run = here.sub(poseAt(actor.track, at - 0.1).position).multiplyScalar(KEEPS / 0.1)
  let targetX = startCenter.x + run.x * travelSpan
  let targetY = startCenter.y + run.y * travelSpan
  if (timing.stopped && !timing.bunt) {
    targetX = startCenter.x - boxSide * TOSS
    targetY = startCenter.y
  }
  const vxAir = travelSpan > 1e-6 ? (targetX - startCenter.x) / travelSpan : 0
  const vyAir = travelSpan > 1e-6 ? (targetY - startCenter.y) / travelSpan : 0

  const landRot = restQuaternion(startYaw + yawDrift * 0.85, REST_PITCH)
  const restRot = restQuaternion(startYaw + yawDrift, REST_PITCH)

  return {
    at,
    sampleAt,
    kind,
    startCenter,
    startRot,
    landRot,
    restRot,
    startYaw,
    yawDrift,
    targetX,
    targetY,
    skipSpeed,
    vxAir,
    vyAir,
    flightDuration,
    skipDuration,
    slideDuration,
    restDuration,
  }
}

// A tossed bat flies as it left his hand, turning end over end. One end meets the
// dirt first, the other slaps down, and the bat slides until the dirt stops it.
// How much of its speed is left after it lands, how fast the dirt slows it (m/s2)
// and how high the end that slaps down comes up again (rad): estimates.
const KEEPS_ON_DIRT = 0.55
const DRAG = 5.5
const HOP = 0.09
const HOP_S = 0.16
// How fast a bat with one end on the dirt falls over (rad/s2): a rod on its end.
const TOPPLES = 14.5

function tossFlight(toss, center, rotation) {
  const world = (v) => new V(toss.mirror * v.x, v.y, v.z)
  const away = world(toss.away)
  const speed = world(toss.speed)
  // About this axis the barrel turns up and over, away from him.
  const axis = away.clone().cross(Z_AXIS)
  const pitch = Math.asin(clamp(X_AXIS.clone().applyQuaternion(rotation).z, -1, 1))
  const flight = { toss, startCenter: center, startRot: rotation, speed, axis }
  const height = (t) => {
    const { center, rotation } = inFlight(flight, t)
    return lowestBatPoint(center, rotation)
  }
  let [low, high] = [0.05, 0.05]
  while (height(high) > 0) high += 0.02
  low = high - 0.02
  for (let i = 0; i < 30; i++) {
    const mid = (low + high) / 2
    if (height(mid) > 0) low = mid
    else high = mid
  }
  const flightDuration = low
  // It lands with the barrel this far up, or down, and turning on.
  const landed = pitch + toss.turns * flightDuration
  // Past upright it falls on over, away from him.
  const flat = landed - (landed > Math.PI / 2 ? Math.PI - REST_PITCH : REST_PITCH)
  const way = Math.sign(flat) || 1
  const rate = -way * toss.turns * 0.3
  const fallS = (-rate + Math.sqrt(Math.max(0, rate * rate + 2 * TOPPLES * Math.abs(flat)))) / TOPPLES
  const slides = Math.hypot(speed.x, speed.y) * KEEPS_ON_DIRT
  const slideS = slides / DRAG
  const target = inFlight(flight, flightDuration).center
    .add(speed.clone().setZ(0).setLength((slides * slideS) / 2))
  return {
    ...flight, flightDuration, flat, way, rate, fallS, slides, slideS,
    targetX: target.x, targetY: target.y, restDuration: flightDuration + Math.max(slideS, fallS + HOP_S),
  }
}

function inFlight({ startCenter, startRot, speed, axis, toss }, dt) {
  const center = startCenter.clone().addScaledVector(speed, dt)
  center.z -= 0.5 * GRAVITY * dt * dt
  return { center, rotation: new Quaternion().setFromAxisAngle(axis, toss.turns * dt).multiply(startRot) }
}

function tossedBat(drop, dt) {
  const { flightDuration, flat, way, rate, fallS, slides, slideS, speed, axis } = drop
  const { center, rotation } = inFlight(drop, Math.min(dt, flightDuration))
  const since = dt - flightDuration
  if (since > 0) {
    // What is left between the bat and the dirt, then a small hop of the end that fell.
    const s = Math.min(since, fallS)
    const hop = clamp((since - fallS) / HOP_S, 0, 1)
    const left = since < fallS ? Math.abs(flat) - rate * s - 0.5 * TOPPLES * s * s : HOP * Math.min(1, Math.abs(flat) / 0.4) * 4 * hop * (1 - hop)
    rotation.premultiply(new Quaternion().setFromAxisAngle(axis, way * left - flat))
    const u = Math.min(since, slideS)
    center.add(speed.clone().setZ(0).setLength(slides * u - 0.5 * DRAG * u * u))
    center.z -= lowestBatPoint(center, rotation)
  }
  return { position: center.addScaledVector(X_AXIS.clone().applyQuaternion(rotation), -BAT_COM), rotation }
}

function horizontalOffset(drop, dt) {
  const { flightDuration, skipDuration, slideDuration, vxAir, vyAir } = drop
  if (dt <= flightDuration) return [vxAir * dt, vyAir * dt]
  const afterAir = dt - flightDuration
  if (afterAir <= skipDuration) {
    const k = flightDuration + BOUNCE_HORIZONTAL_SCALE * afterAir
    return [vxAir * k, vyAir * k]
  }
  const afterSkip = Math.min(slideDuration, afterAir - skipDuration)
  const decel = slideDuration > 1e-6 ? afterSkip - (afterSkip * afterSkip) / (2 * slideDuration) : 0
  const k = flightDuration + BOUNCE_HORIZONTAL_SCALE * (skipDuration + decel)
  return [vxAir * k, vyAir * k]
}

// Pose of the released bat ({ position: knob, rotation }) at replay time `t`.
// Returns null before `drop.at`.
export function batPose(drop, t) {
  if (!drop || t < drop.at) return null
  if (drop.toss) return tossedBat(drop, t - drop.at)
  const dt = t - drop.at
  const { flightDuration, skipDuration, slideDuration, restDuration } = drop

  const center = new V()
  const rotation = new Quaternion()

  if (dt >= restDuration) {
    center.set(drop.targetX, drop.targetY, REST_COM_Z)
    rotation.copy(drop.restRot)
  } else {
    const [dx, dy] = horizontalOffset(drop, dt)
    center.x = drop.startCenter.x + dx
    center.y = drop.startCenter.y + dy
    if (dt <= flightDuration) {
      center.z = drop.startCenter.z - 0.5 * GRAVITY * dt * dt
      const u = flightDuration > 1e-6 ? ease(dt / flightDuration, 0, 1) : 1
      rotation.slerpQuaternions(drop.startRot, drop.landRot, u)
    } else if (dt <= flightDuration + skipDuration) {
      const air = dt - flightDuration
      center.z = REST_COM_Z + drop.skipSpeed * air - 0.5 * GRAVITY * air * air
      const u = skipDuration > 1e-6 ? air / skipDuration : 1
      const pitch = REST_PITCH + 0.045 * Math.sin(Math.PI * u)
      const yaw = drop.startYaw + drop.yawDrift * lerp(0.85, 0.96, u)
      rotation.copy(restQuaternion(yaw, pitch))
    } else {
      const slide = dt - flightDuration - skipDuration
      const u = slideDuration > 1e-6 ? ease(slide / slideDuration, 0, 1) : 1
      center.z = REST_COM_Z
      const yaw = drop.startYaw + drop.yawDrift * lerp(0.96, 1, u)
      rotation.copy(restQuaternion(yaw, REST_PITCH))
    }
  }

  // Never let any loft station dip below the dirt surface.
  const low = lowestBatPoint(center, rotation)
  if (low < 0) center.z -= low

  const axis = X_AXIS.clone().applyQuaternion(rotation)
  return {
    position: center.clone().addScaledVector(axis, -BAT_COM),
    rotation,
  }
}
