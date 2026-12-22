import * as T from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { STRIKE_ZONE } from './strike-zone.js'

const STRIKE = '#e5202b'
const BALL = '#2f7bff'
// The next pitch's clock when the pitcher starts his motion (delivery.js).
const MOTION_START = -1.22

// Where a pitch crosses the plane of the strike-zone box, and the call on it.
// A ball hit or stopped in front of that plane keeps its line through it.
// Swings, fouls and balls in play are strikes, whatever their location.
const found = new WeakMap()
export function pitchLocation(play) {
  if (!found.has(play)) found.set(play, locate(play))
  return found.get(play)
}

function locate({ pitch, ball }) {
  if (!pitch || pitch.call === 'Pickoff' || !ball?.length) return null
  const plane = STRIKE_ZONE.plateY
  const strike = pitch.call !== 'Ball' && pitch.call !== 'HitByPitch'
  const end = pitch.contact ?? Infinity
  let last = null
  for (const knot of ball) {
    const [t, p, v] = knot
    // Contact has two knots, the ball coming in and then going out.
    if (t > end || last?.[0] >= end || !(v[1] < 0)) break
    if (last && last[1][1] > plane && p[1] <= plane) {
      const u = (last[1][1] - plane) / (last[1][1] - p[1])
      const mix = (i) => last[1][i] + u * (p[i] - last[1][i])
      return { at: last[0] + u * (t - last[0]), x: mix(0), z: mix(2), strike }
    }
    last = knot
  }
  if (!last || last[1][1] <= plane) return null
  const [t, p, v] = last
  const dt = (plane - p[1]) / v[1]
  return { at: t, x: p[0] + v[0] * dt, z: Math.max(BALL_RADIUS, p[2] + v[2] * dt), strike }
}

// This pitch's mark from the moment it crosses the plate. Before the pitcher
// starts his motion, the same hitter's last pitch is still up.
export function markAt(play, t, previous = null) {
  const mark = pitchLocation(play)
  if (mark && t >= mark.at) return mark
  return previous && previous.batter === play.batter && t < MOTION_START ? pitchLocation(previous) : null
}

// A flat baseball the true size of the ball, facing center field.
export function createPitchMarker(world) {
  const group = new T.Group()
  group.name = 'pitch-marker'
  const paint = (color) => new T.MeshBasicMaterial({
    color, side: T.DoubleSide, transparent: true, depthTest: false, depthWrite: false, fog: false,
  })
  const fill = paint(STRIKE), white = paint('#ffffff')
  const r = BALL_RADIUS
  const add = (geometry, material, order, x = 0) => {
    const mesh = new T.Mesh(geometry, material)
    mesh.rotation.x = Math.PI / 2
    mesh.position.x = x
    mesh.renderOrder = order
    group.add(mesh)
  }
  add(new T.CircleGeometry(r, 32), fill, 11)
  add(new T.RingGeometry(r, r * 1.22, 32), white, 12)
  // Two seams curving away from each other.
  for (const side of [0, Math.PI])
    add(new T.RingGeometry(r * 0.8, r * 0.94, 16, 1, side - 0.75, 1.5), white, 12, -1.25 * r * Math.cos(side))
  group.position.y = STRIKE_ZONE.plateY
  group.visible = false
  world.add(group)
  return (mark) => {
    group.visible = Boolean(mark)
    if (!mark) return
    group.position.x = mark.x
    group.position.z = mark.z
    fill.color.set(mark.strike ? STRIKE : BALL)
  }
}
