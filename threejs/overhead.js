// The view straight down on the field, and the lines that show where each man has run (#221).
import * as T from 'three'
import { ease, lerp } from './motion.js'
import { moundHeight } from './mound.js'
import { approachTrack, ballAt, poseAt } from './tracks.js'

const V = T.Vector3
// A very long lens from far away: a man or a ball in the air stands almost over his true spot.
const FOV = 10
// Start and stop drawing this far above and below the grass, higher than any pop-up or light tower.
const ROOM_UP = 110
const ROOM_DOWN = 40
const MARGIN = 0.06 // of the picture, free on each side
// The score box covers the top left corner. In a wide window the field stands this much of the free
// room to the right.
const RIGHT = 0.55
const OPEN_S = 1.1 // from the infield to the whole play

const recordedEnd = (play) => Math.min(play.recordedEnd ?? play.duration, play.duration)
const route = (play, actor, base) =>
  actor.fielding ? actor.track : approachTrack({ id: actor.id, track: actor.recorded ?? actor.track }, base, play.pitch)
const grow = (box, x, y, room = 0) => {
  box.left = Math.min(box.left, x - room)
  box.right = Math.max(box.right, x + room)
  box.near = Math.min(box.near, y - room)
  box.far = Math.max(box.far, y + room)
}

// Home plate to the grass behind second base, and past first and third to the coaches.
function infield(base) {
  const d = base / Math.SQRT2
  return { left: -d - 9, right: d + 9, near: -7, far: 2 * d + 8 }
}

// The infield with the ball, the runners and every man who gets the ball. The men who back up a play
// elsewhere can be outside. A home run is followed to the fence only.
const boxes = new WeakMap()
function playBox(play, events, contact, { base, park }) {
  const known = boxes.get(play)
  if (known?.contact === contact && known.base === base) return known.box
  const box = infield(base)
  const fence = park?.fence ?? [[-71, 71], [0, 122], [71, 71]]
  const wide = Math.max(...fence.map(([x]) => Math.abs(x))) + 4
  const deep = Math.max(...fence.map(([, y]) => y)) + 4
  const end = recordedEnd(play)
  const step = 0.1
  for (let t = contact; t <= end; t += step) {
    const { x, y } = ballAt(play.ball, t)
    grow(box, T.MathUtils.clamp(x, -wide, wide), T.MathUtils.clamp(y, -25, deep), 2)
  }
  for (const actor of play.actors) {
    if (actor.fielding && !events.some((e) => e.actor.id === actor.id)) continue
    const track = route(play, actor, base)
    for (let t = contact; t <= end; t += step) {
      const { x, y } = poseAt(track, t).position
      grow(box, x, y, 3)
    }
  }
  boxes.set(play, { contact, base, box })
  return box
}

// The camera looks straight down, with center field at the top. It never turns or follows. It shows
// the infield for the pitch and opens once after contact, so a route is a line on a still picture.
export function overheadFrame(play, t, events, contact, aspect, { base = 27.432, park } = {}) {
  let box = infield(base)
  if (contact != null) {
    const all = playBox(play, events, contact, { base, park })
    const u = ease(t, contact, contact + OPEN_S)
    box = Object.fromEntries(Object.keys(box).map((side) => [side, lerp(box[side], all[side], u)]))
  }
  const width = box.right - box.left
  const height = Math.max(box.far - box.near, width / aspect) / (1 - 2 * MARGIN)
  const distance = height / (2 * Math.tan((FOV * Math.PI) / 360))
  const free = Math.max(0, height * aspect - width / (1 - 2 * MARGIN)) / 2
  const target = new V((box.left + box.right) / 2 - RIGHT * free, (box.near + box.far) / 2, 0)
  return {
    position: target.clone().setZ(distance), target, fov: FOV, up: new V(0, 1, 0),
    near: distance - ROOM_UP, far: distance + ROOM_DOWN, height,
  }
}

// Where the ball and each man have been since the release, up to the moment on screen. Nothing of
// what comes next is drawn.
const STEP = 0.08
const SPACING = 0.12 // m: a man who stands still adds nothing to his line
const plans = new WeakMap()
function planRoutes(play, base) {
  if (plans.get(play)?.base === base) return plans.get(play).list
  const end = recordedEnd(play)
  const line = (kind, from, at) => {
    const points = []
    for (let t = from; t <= end; t += STEP) {
      const { x, y } = at(t)
      const last = points.at(-1)
      if (!last || Math.hypot(x - last.x, y - last.y) >= SPACING) points.push({ t, x, y })
    }
    return { kind, points, at, from, end }
  }
  const contact = play.pitch?.contact ?? Infinity
  const list = play.actors.map((actor) => {
    const track = route(play, actor, base)
    return line(actor.fielding ? 'fielder' : 'runner', 0, (t) => poseAt(track, t).position)
  })
  // The pitch has its own marks. The ball's line is for a batted or thrown ball.
  const thrown = play.catches?.find((c) => c.throwAt != null)?.throwAt ?? Infinity
  const from = Math.min(contact, thrown)
  if (from < end) list.push(line('ball', from, (t) => ballAt(play.ball, t)))
  plans.set(play, { base, list })
  return list
}

export function routesAt(play, t, base) {
  return planRoutes(play, base).map(({ kind, points, at, from, end }) => {
    const { x, y } = at(Math.min(t, end))
    const now = { t: Math.min(t, end), x, y }
    return { kind, now, points: now.t <= from ? [] : [...points.filter((p) => p.t < now.t), now] }
  })
}

const COLORS = { fielder: new T.Color('#ffd65c'), runner: new T.Color('#5fd0ff'), ball: new T.Color('#ffffff') }
const WIDTH_PX = { fielder: 3, runner: 3, ball: 1.5 }
const LIFT_M = 0.05
// A ring round each man, so he is easy to find from this far up.
const RING = { metres: 0.85, px: 5, sides: 24 }

// One flat mesh on the grass holds all the lines.
export function routeLines(world) {
  const material = new T.MeshBasicMaterial({
    vertexColors: true, transparent: true, opacity: 0.85, depthWrite: false, side: T.DoubleSide, fog: false,
  })
  const mesh = new T.Mesh(new T.BufferGeometry(), material)
  mesh.frustumCulled = false
  mesh.visible = false
  world.add(mesh)
  // `metres` is the height of one pixel on the grass. Without a play the lines are hidden.
  return (play, t, park, metres) => {
    mesh.visible = !!play
    if (!play) return
    const positions = [], colors = [], index = []
    const draw = (kind, points, closed) => {
      if (points.length < 2) return
      const half = Math.max(0.04, (WIDTH_PX[kind] * metres) / 2)
      const { r, g, b } = COLORS[kind]
      const near = (i) => points[closed ? (i + points.length - 1) % (points.length - 1) : T.MathUtils.clamp(i, 0, points.length - 1)]
      points.forEach((p, i) => {
        const a = near(i - 1), c = near(i + 1)
        const length = Math.hypot(c.x - a.x, c.y - a.y) || 1
        const [nx, ny] = [(-(c.y - a.y) / length) * half, ((c.x - a.x) / length) * half]
        const z = LIFT_M + moundHeight(p.x, p.y, park)
        const at = positions.length / 3
        positions.push(p.x + nx, p.y + ny, z, p.x - nx, p.y - ny, z)
        colors.push(r, g, b, r, g, b)
        if (i) index.push(at - 2, at - 1, at, at - 1, at + 1, at)
      })
    }
    for (const { kind, points, now } of routesAt(play, t, park.base)) {
      draw(kind, points)
      if (kind === 'ball') continue
      const radius = Math.max(RING.metres, RING.px * metres)
      draw(kind, Array.from({ length: RING.sides + 1 }, (_, i) => {
        const angle = (2 * Math.PI * i) / RING.sides
        return { x: now.x + radius * Math.cos(angle), y: now.y + radius * Math.sin(angle) }
      }), true)
    }
    mesh.geometry.dispose()
    mesh.geometry = new T.BufferGeometry()
    mesh.geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
    mesh.geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
    mesh.geometry.setIndex(index)
  }
}
