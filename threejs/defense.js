import { Vector3 as V, MathUtils } from 'three'
import { ballAt, poseAt } from './tracks.js'
import { joint } from './swing.js'

const { smoothstep: ease, lerp, clamp } = MathUtils
const angle = (v) => Math.atan2(v.y, -v.x)
const turn = (a, b, u) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * u

// The exporter has no possession events. Find the first reachable ball
// after it leaves the plate and the subsequent separation from that player.
export function fieldingWindow(play, contact) {
  const defenders = play.actors.filter((a) => a.fielding)
  let event
  for (let i = 0; i / 100 < play.duration; i++) {
    const t = i / 100
    if (t < contact + 0.18) continue
    const ball = ballAt(play.ball, t)
    const distance = (a) =>
      poseAt(a.track, t).position.setZ(ball.z).distanceTo(ball)
    if (!event) {
      if (ball.z > 2.35) continue
      const actor = defenders.find((a) => distance(a) < 1.05)
      if (actor) event = { actor, at: t, height: ball.z }
    } else if (distance(event.actor) > 1.2) {
      event.throwAt = t - 0.05
      event.target = ball.sub(ballAt(play.ball, t - 0.06))
      break
    }
  }
  return event
}

export function playerPose(play, actor, t, contact, event) {
  const position = (at) => poseAt(actor.track, at).position
  const root = position(t)
  const velocity = position(t + 0.05)
    .sub(position(t - 0.05))
    .multiplyScalar(10)
  const speed = velocity.length()
  const pace = clamp(speed / 5, 0, 1)
  const role = actor.fielding ? actor.id & 127 : 0
  const catcher = role === 2 ? 1 - ease(t, contact + 0.06, contact + 0.48) : 0
  const pitch = role === 1 ? 1 - ease(t, 0.33, 0.77) : 0
  const follow = ease(t, 0, 0.32)
  const handSide = Math.sign(-play.ball[0][1][0]) || 1
  // Fielders catch with the left-side arm; a left-handed pitcher is the exception.
  const gloveSide = role === 1 && handSide < 0 ? 1 : -1
  const playBall = event?.actor === actor
  const dt = playBall ? t - event.at : -10
  const reach = ease(dt, -0.36, 0) * (1 - ease(dt, 0.04, 0.32))
  const low = playBall ? reach * (1 - ease(event.height, 0.25, 1.25)) : 0
  const release = playBall && event.throwAt != null ? t - event.throwAt : -10
  const throwing = ease(release, -0.36, -0.08) * (1 - ease(release, 0.14, 0.49))
  const ready = actor.fielding
    ? ease(t, 0, contact) * (1 - ease(t, contact + 0.12, contact + 0.47))
    : 0
  const phase = t * 17 + actor.id * 2
  let heading = turn(
    angle(root.clone().negate()),
    angle(velocity),
    ease(speed, 0.15, 1.7),
  )
  if (role === 2) heading = turn(heading, Math.PI / 2, catcher)
  if (playBall && event.target)
    heading = turn(heading, angle(event.target), ease(release, -0.45, -0.12))
  const front = new V(-Math.cos(heading), Math.sin(heading), 0)
  const across = new V(Math.sin(heading), Math.cos(heading), 0)
  const point = (base, x, y, z) =>
    base
      .clone()
      .addScaledVector(across, x)
      .addScaledVector(front, y)
      .add(new V(0, 0, z))
  const pelvis = point(
    root,
    0,
    0.89 * pitch - 0.13 * catcher - 0.12 * low,
    0.91 -
      0.38 * catcher -
      0.13 * ready -
      0.37 * low -
      0.055 * pitch +
      0.032 * pace * Math.cos(phase * 2),
  )
  const lean =
    0.09 +
    0.11 * pace +
    0.09 * ready +
    0.31 * low +
    pitch * (0.32 + 0.12 * follow)
  const neck = point(
    pelvis,
    0.15 * handSide * pitch * (1 - follow),
    lean,
    0.51 - 0.19 * low - 0.24 * pitch * follow,
  )
  const chest =
    heading +
    0.17 * pace * Math.sin(phase) +
    pitch * handSide * (-0.32 - 0.54 * follow) +
    throwing * (0.8 - 1.4 * ease(release, -0.11, 0.14))
  const arms = [],
    legs = []
  for (const side of [-1, 1]) {
    const stride = side * Math.sin(phase) * pace
    const lift = Math.max(0, side * Math.cos(phase)) * pace
    const hip = point(pelvis, side * 0.115, 0, 0)
    const ankle = point(
      root,
      side * (0.21 + 0.12 * catcher + 0.09 * ready + 0.14 * low - 0.11 * pace),
      0.43 * stride,
      0.092 + 0.31 * lift,
    )
    const back = side === handSide
    if (pitch)
      ankle.lerp(
        point(
          root,
          side * 0.19,
          back ? -0.12 + 0.35 * follow : 1.43,
          0.092 + (back ? 0.18 + 0.65 * follow : 0),
        ),
        pitch,
      )
    const knee = joint(
      hip,
      ankle,
      front.clone().addScaledVector(across, side * (0.17 + catcher)),
      0.45,
    )
    legs.push({
      hip,
      knee,
      ankle,
      toe: heading + side * 0.18 * (1 - pace),
      heel: 0.65 * lift + (back ? pitch * 0.85 : 0),
    })
    const shoulder = neck
      .clone()
      .addScaledVector(new V(Math.sin(chest), Math.cos(chest), 0), side * 0.202)
    if (back) shoulder.z += 0.11 * pitch * (1 - follow)
    const hand = point(
      neck,
      side * 0.29,
      0.21 - 0.39 * stride,
      -0.48 + 0.16 * pace - 0.14 * stride,
    )
    if (catcher)
      hand.lerp(
        point(
          neck,
          side * 0.14,
          side < 0 ? 0.54 : 0.18,
          side < 0 ? -0.06 : -0.37,
        ),
        catcher,
      )
    if (pitch) {
      const start = new V(...play.ball[0][1])
      const end = point(pelvis, -side * 0.28, 0.53, -0.06)
      hand.lerp(
        back ? start.lerp(end, follow) : point(pelvis, side * 0.3, 0.25, 0.18),
        pitch,
      )
    }
    if (reach) {
      const target = ballAt(play.ball, t)
      const offset = target.sub(shoulder).clampLength(0, 0.76)
      hand.lerp(
        shoulder.clone().add(offset),
        side === gloveSide ? reach : reach * 0.65,
      )
    }
    if (throwing) {
      const swing = ease(release, -0.12, 0.12)
      const target =
        side === gloveSide
          ? point(neck, 0.26 * gloveSide, 0.42 - 0.31 * swing, -0.25)
          : point(
              neck,
              -gloveSide * (0.49 - 0.64 * swing),
              -0.45 + 1.08 * swing,
              0.43 - 0.59 * swing + 0.27 * Math.sin(Math.PI * swing),
            )
      hand.lerp(target, throwing)
    }
    const pole = point(new V(), side * 0.55, -0.65, -1)
    arms.push({ shoulder, hand, elbow: joint(shoulder, hand, pole, 0.337) })
  }
  return {
    mirror: 1,
    // Arm index of the glove: the one opposite a pitcher's throwing hand.
    gloveArm: gloveSide < 0 ? 0 : 1,
    pelvis,
    neck,
    hips: heading - 0.1 * pace * Math.sin(phase),
    chest,
    head: heading,
    arms,
    legs,
  }
}
