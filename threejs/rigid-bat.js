import { Group, Quaternion, Vector3 } from 'three'
import { BAT_COM, REST_PITCH, lowestBatPoint } from './bat-drop.js'
import { batAt } from './tracks.js'
import { playerRig } from './rig.js'

const shaft = rotation => new Vector3(1, 0, 0).applyQuaternion(rotation)
const centre = bat => bat.position.clone().addScaledVector(shaft(bat.rotation), BAT_COM)
const gravity = 9.81

// Short highlight reels omit pitch metadata. A bat already held across
// the plate before contact and still square afterwards needs a bunt grip.
// A full swing rolls the wrists through that interval and can invert them
// if applied to the almost stationary barrel of a bunt.
export function bareBatting(play, info) {
  const timing = info.batting
  if (play.pitch || !timing || timing.bunt || !play.bat?.length) return info
  const { contact, finish } = timing
  const launch = play.bat[0][0]
  if (launch >= 0 || finish < contact + 0.06) return info
  for (const t of [contact - 0.06, contact, contact + 0.06]) {
    const bat = batAt(play.bat, t)
    if (!bat || Math.abs(shaft(bat.rotation).x) < 0.85 || bat.position.y < 0.15) return info
  }
  const bunt = { turns: launch, contact, home: [finish, finish] }
  return { ...info, batting: { ...timing, launch, bunt, stopped: true, checked: false } }
}

// Sample the same rigid batter even on a seek straight past release.
// The temporary rig never enters the scene or overwrites the live pose.
export function releaseFromGrip(athlete, actor, poseAt, at) {
  const dt = 1 / 240
  const pose = poseAt(at)
  const move = playerRig(new Group(), athlete, actor, pose.mirror, pose.gloveArm)
  try {
    const before = move(poseAt(at - dt), at - dt).heldBat
    const last = move(pose, at).heldBat
    if (!before || !last) return null
    return freeBat(before, last, dt)
  } finally {
    move.dispose()
  }
}

// Initial linear and angular velocity come from the last two grip poses.
// Integrate about the centre of mass until the actual bat profile hits dirt.
export function freeBat(before, last, dt) {
  const start = centre(last)
  const velocity = start.clone().sub(centre(before)).divideScalar(dt)
  const axis = shaft(last.rotation)
  const spin = shaft(before.rotation).cross(axis).normalize()
  const speed = shaft(before.rotation).angleTo(axis) / dt
  function flight(t) {
    const position = start.clone().addScaledVector(velocity, t)
    position.z -= gravity * t * t / 2
    const rotation = new Quaternion().setFromAxisAngle(spin, speed * t).multiply(last.rotation)
    return { position, rotation, clearance: lowestBatPoint(position, rotation) }
  }
  // Bracket first impact, including barrel-first contact while tumbling.
  const step = Math.min(1 / 120, 0.05 / Math.max(speed, 1))
  let low = 0, high = 0
  while (flight(high).clearance > 0) {
    low = high
    high += step
  }
  for (let i = 0; i < 20; i++) {
    const mid = (low + high) / 2
    if (flight(mid).clearance > 0) low = mid
    else high = mid
  }
  const impact = flight(high)
  const landed = shaft(impact.rotation)
  const yaw = Math.atan2(landed.y, landed.x)
  const flat = new Vector3(Math.cos(yaw) * Math.cos(REST_PITCH), Math.sin(yaw) * Math.cos(REST_PITCH), Math.sin(REST_PITCH))
  const rest = new Quaternion().setFromUnitVectors(landed, flat).multiply(impact.rotation)
  // Approximate the short skid and settling rotation after the impact.
  const skid = velocity.clone().setZ(0).multiplyScalar(0.3)
  const stop = skid.length() / (0.6 * gravity)
  return t => {
    const { position, rotation } = flight(Math.min(t, high))
    if (t >= high) {
      const elapsed = t - high
      const slide = Math.min(stop, elapsed)
      if (stop) position.addScaledVector(skid, slide * (1 - slide / (2 * stop)))
      rotation.slerp(rest, Math.min(1, elapsed / 0.18))
      position.z -= lowestBatPoint(position, rotation)
    }
    return { position: position.addScaledVector(shaft(rotation), -BAT_COM), rotation }
  }
}
