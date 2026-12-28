// What the Tracking view (#282) draws on the field: the way of the pitch with the last pitch to the
// same hitter beside it, and the ground the barrel swept. The men's routes are in overhead.js.
import * as T from 'three'
import { STRIKE_ZONE } from './strike-zone.js'
import { swingNumbers, swingRibbon, tunnel, pitchPath } from './tracking.js'

// The same two colors as in the panel (style.css).
export const THIS_PITCH = new T.Color('#ffca57')
export const LAST_PITCH = new T.Color('#5fd0ff')
const SWING = new T.Color('#ffffff')
const STEP_S = 0.01
const WIDTH_PX = 3
const RING_PX = 6
// They leave the picture this long after contact, when everyone looks at the hit.
export const CLEAR_S = 1.2

// The points of a pitch from the hand up to `t`, and no farther than the plate or the bat.
export function pitchLine(play, t) {
  const line = pitchPath(play)
  if (!line || t <= 0) return []
  const end = Math.min(t, line.end)
  const points = []
  for (let at = 0; at < end; at += STEP_S) points.push(line.point(at))
  points.push(line.point(end))
  return points
}

// Whether the lines of the pitch and the swing are up at `t`.
export function linesShown(play, t) {
  const contact = play.pitch?.contact
  return !!pitchPath(play) && t > 0 && (contact == null || t < contact + CLEAR_S)
}

export function trackingLines(world) {
  const material = new T.MeshBasicMaterial({
    vertexColors: true, transparent: true, depthWrite: false, side: T.DoubleSide, fog: false,
  })
  const mesh = new T.Mesh(new T.BufferGeometry(), material)
  mesh.name = 'tracking-lines'
  mesh.frustumCulled = false
  mesh.renderOrder = 9
  mesh.visible = false
  world.add(mesh)
  const along = new T.Vector3(), view = new T.Vector3()

  // `pixel` is the height of one pixel at 1 m from `eye`. Without a play nothing is drawn.
  return (play, t, eye, pixel, previous = null) => {
    mesh.visible = !!play && linesShown(play, t)
    if (!mesh.visible) return
    const positions = [], colors = [], index = []
    const add = (p, color, alpha) => {
      positions.push(p.x, p.y, p.z)
      colors.push(color.r, color.g, color.b, alpha)
    }
    // Two edges with the ground between them.
    const band = (edges, color, alphaAt) => edges.forEach(([a, b], i) => {
      const [outer, inner = outer] = [alphaAt(i)].flat()
      add(a, color, outer)
      add(b, color, inner)
      const n = positions.length / 3
      if (i) index.push(n - 4, n - 3, n - 2, n - 3, n - 1, n - 2)
    })
    const size = (p, px) => px * pixel * p.distanceTo(eye)
    const line = (points, color, alpha) => {
      if (points.length < 2) return
      band(points.map((p, i) => {
        along.subVectors(points[Math.min(i + 1, points.length - 1)], points[Math.max(i - 1, 0)])
        const side = along.cross(view.subVectors(p, eye)).setLength(size(p, WIDTH_PX / 2))
        return [p.clone().add(side), p.clone().sub(side)]
      }), color, () => alpha)
    }
    // A ring that faces the camera.
    const ring = (p, color, px) => {
      const out = view.subVectors(eye, p).normalize()
      const right = new T.Vector3(0, 0, 1).cross(out).normalize()
      const up = out.clone().cross(right)
      const spoke = (angle, r) => p.clone()
        .addScaledVector(right, r * Math.cos(angle)).addScaledVector(up, r * Math.sin(angle))
      const outer = size(p, px), inner = size(p, px - 2)
      band(Array.from({ length: 25 }, (_, i) => {
        const angle = (i * Math.PI) / 12
        return [spoke(angle, outer), spoke(angle, inner)]
      }), color, () => 1)
    }

    // Both pitches go side by side: the last one is as far from the hand as it was at this time.
    const before = pitchLine(previous, t)
    line(before, LAST_PITCH, 0.75)
    const points = pitchLine(play, t)
    line(points, THIS_PITCH, 0.95)
    if (before.length) {
      ring(before.at(-1), LAST_PITCH, RING_PX)
      const { alike, split } = tunnel(play, previous)
      if (t >= alike && split.y > STRIKE_ZONE.plateY) ring(split, SWING, RING_PX - 1)
    }

    const swing = swingRibbon(play, t)
    const at = swingNumbers(play)?.at
    band(swing, SWING, (i) => {
      const u = Math.min(1, (i + 1) / swing.length)
      return [(t > at ? 0.6 : 0.75) * u, 0.06 * u]
    })

    mesh.geometry.dispose()
    mesh.geometry = new T.BufferGeometry()
    mesh.geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
    mesh.geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 4))
    mesh.geometry.setIndex(index)
  }
}
