import * as T from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { surface } from './impacts.js'
import { moundHeight } from './mound.js'
import { ballAt } from './tracks.js'

// Flight boundaries give the contact time even on the coarser live-play
// track. Require a low, descending ball for dirt and a real turn for a
// carom. A glove, the end of the track and a home run are not bounces.
export function bounceMarks(play, contact, events, park) {
  const marks = []
  if (contact == null) return marks
  const stop = Math.min(play.ball.at(-1)[0], events.find(e => !e.reachOnly)?.at ?? Infinity)
  const spin = play.ballSpin ?? []
  for (const [i, [start, at]] of spin.entries()) {
    if (at <= contact || at >= stop - .001) continue
    const point = ballAt(play.ball, at)
    const before = ballAt(play.ball, Math.max(start, at - .045))
    const after = ballAt(play.ball, Math.min(stop, at + .045))
    const incoming = point.clone().sub(before)
    const outgoing = after.clone().sub(point)
    const ground = moundHeight(point.x, point.y, park)
    // At 30 Hz the lowest sample can miss a hard chop by 20 cm.
    const low = point.z < ground + BALL_RADIUS + .22
    if (spin[i+1]?.[0] === at &&
        incoming.x * outgoing.x + incoming.y * outgoing.y < 0) {
      marks.push({ at, wall: true })
      continue
    }
    if (!low || incoming.z >= 0) continue
    const dirt = surface(point.toArray(), park) !== 'grass'
    // Highlight the start of sustained ground travel only. The recording
    // doesn't say exactly when sliding friction gives way to rolling.
    const scuff = spin[i+1]?.[0] !== at && at + .045 < stop &&
      after.z < moundHeight(after.x, after.y, park) + BALL_RADIUS + .01
    if (!dirt && !scuff) continue
    point.z = ground + .015
    marks.push({ at, point, dirt, scuff, outgoing, drop: -incoming.z })
  }
  return marks
}

export function bounceEffects(world, park) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 64
  const ctx = canvas.getContext('2d')
  const g = ctx.createRadialGradient(32, 32, 0, 32, 32, 32)
  g.addColorStop(0, '#fff')
  g.addColorStop(.5, '#ffffff88')
  g.addColorStop(1, '#ffffff00')
  ctx.fillStyle = g
  ctx.fillRect(0, 0, 64, 64)
  const map = new T.CanvasTexture(canvas)
  const dust = new T.Sprite(new T.SpriteMaterial({ map, color: 0xffd19d, depthWrite: false }))
  const scuff = new T.Mesh(new T.PlaneGeometry(), new T.MeshBasicMaterial({
    map, color: 0x44280f, transparent: true, depthWrite: false,
  }))
  world.add(dust, scuff)
  let current, marks
  return (play, contact, events, t, rain) => {
    if (play !== current) {
      current = play
      marks = bounceMarks(play, contact, events, park)
    }
    dust.visible = scuff.visible = false
    const hit = marks.findLast(m => t >= m.at)
    if (!hit || t - hit.at > .38) return
    if (hit.wall) return hit.at
    const { point, outgoing, drop, at } = hit
    const age = (t - at) / .38
    if (hit.dirt && !rain) {
      dust.visible = true
      dust.position.copy(point).addScaledVector(outgoing, .4 * age)
      dust.position.z = point.z + .04 + age * .22
      dust.scale.setScalar(.42 + 1.1 * age + Math.min(.4, drop))
      dust.material.opacity = (.67 + Math.min(.28, drop)) * (1 - age) ** 2
    }
    if (hit.scuff) {
      const end = ballAt(play.ball, Math.min(t, at + .045))
      const dx = end.x - point.x, dy = end.y - point.y
      scuff.visible = true
      scuff.position.set(point.x + dx / 2, point.y + dy / 2, point.z)
      scuff.rotation.z = Math.atan2(dy, dx)
      scuff.scale.set(Math.hypot(dx, dy), .2, 1)
      scuff.material.opacity = .8 * (1 - age)
    }
  }
}
