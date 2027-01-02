// An outfielder under an open fly, as live Rust measured him (#857).
// Optional evidence: a play without it, or with a recording that fails
// these checks, is drawn in the ordinary way. No catch marker, score or
// call is an input here.
import {
  CylinderGeometry, DoubleSide, Group, Mesh, MeshStandardMaterial, Vector3,
} from 'three'
import { interval } from './tracks.js'
import { physicalGeometry } from './physical-geometry.js'
import { blend, mix, sides } from './physical-play.js'
import { align, body } from './physical-model.js'

const cache = new WeakMap()
const vec = v => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite)
const direction = v => vec(v) && Math.hypot(...v) > 0
const posed = f => f?.joints?.length === 14 && f.joints.every(vec) &&
  sides.every(s => vec(f[s]?.sole) && direction(f[s].forward) && Math.hypot(...f[s].forward.slice(0, 2)) > 0)
const gloved = g => g == null || vec(g.pocket) && direction(g.normal)
// A live tick for which Rust solved no pose. It is in the file so that
// nothing is drawn across it.
const missing = f => f?.missing === true
const whole = f => missing(f) ? f.joints === undefined && f.glove === undefined : posed(f) && gloved(f.glove)
const instant = t => t == null || Number.isFinite(t)

function prepare(r) {
  if (r.version !== 1 || !vec(r.origin) || !r.men?.length || !(r.tick > 0) || !Number.isFinite(r.tick)) return null
  const shapes = physicalGeometry(r.geometry)
  const men = []
  // Where Rust had the ball at each of its ticks, and at the exact instants
  // a glove met it and had control of it.
  const balls = new Map()
  for (const man of r.men) {
    if (!Number.isInteger(man.id) || man.capsules?.length !== 13 ||
        !man.capsules.every(([, radius]) => Number.isFinite(radius) && radius > 0) ||
        !man.frames?.length || !instant(man.control) || !instant(man.until) ||
        man.hit != null && !(Number.isFinite(man.hit.t) && vec(man.hit.point))) return null
    shapes.body(man.height, man.armScale)
    if (man.frames.some((f, i) => !Number.isFinite(f.t) || i && f.t <= man.frames[i - 1].t ||
        !whole(f) || !vec(f.ball) || typeof f.inPocket !== 'boolean')) return null
    const samples = man.frames.map(f => [f.t, f])
    for (const f of man.frames) balls.set(f.t, f.ball)
    if (man.hit) balls.set(man.hit.t, man.hit.point)
    if (man.control != null) {
      // Control is at the pocket, between the two ticks around it.
      const [[, a], [, b], u] = interval(samples, man.control)
      if (a.glove && b.glove && joined(a, b, r.tick)) balls.set(man.control, mix(a.glove.pocket, b.glove.pocket, u))
    }
    // His own glove's catch ends his measured figure at the instant of
    // control: the ordinary player has the ball from then.
    men.push({ man, samples, until: Math.min(man.until ?? Infinity, man.control ?? Infinity, samples.at(-1)[0]) })
  }
  if (new Set(men.map(m => m.man.id)).size !== men.length) return null
  return { shapes, men, balls: [...balls].sort((a, b) => a[0] - b[0]) }
}

// Two samples are joined only when they are neighbouring live ticks (or
// a tick and an exact instant inside it) and Rust measured both.
const joined = (a, b, tick) => !missing(a) && !missing(b) && b.t - a.t <= 1.5 * tick

export function outfieldEvidence(play) {
  const r = play?.physicalOutfield
  if (!r || typeof r !== 'object') return null
  if (!cache.has(r)) {
    try { cache.set(r, prepare(r)) } catch { cache.set(r, null) }
  }
  const ready = cache.get(r)
  return ready && ready.men.every(({ man }) => play.actors.some(a => a.id === man.id)) ? r : null
}

// The men whose measured frames cover `t`, each between two live ticks.
// A glove appears only when both ticks measured one: a face is never
// invented for the tick before it went up. A man at a tick with no
// measured pose, or between two ticks that are not neighbours, is named in
// `gaps` and is not drawn from this evidence. `ball` is where Rust had the
// ball, so that the ball and the glove on the screen are the pair Rust
// measured. It is null where Rust's ticks do not cover `t`.
export function outfieldAt(play, t) {
  const r = outfieldEvidence(play)
  if (!r) return null
  const { shapes, men, balls } = cache.get(r)
  const shown = [], gaps = []
  for (const { man, samples, until } of men) {
    if (t < samples[0][0] || t > until) continue
    const [[, a], [, next], u] = interval(samples, t)
    // Exactly at a tick he is that tick: the next one has no say.
    const b = u === 0 ? a : next
    if (u === 0 ? missing(a) : !joined(a, b, r.tick)) {
      gaps.push(man.id)
      continue
    }
    const glove = a.glove && b.glove ? {
      pocket: mix(a.glove.pocket, b.glove.pocket, u), normal: mix(a.glove.normal, b.glove.normal, u),
    } : null
    shown.push({ man, frame: { ...blend(a, b, u), t, glove, inPocket: a.inPocket, engaged: a.engaged } })
  }
  if (!shown.length && !gaps.length) return null
  let ball = null
  if (shown.length) {
    const [[at, p], [bt, q], u] = interval(balls, t)
    if (t >= at && t <= bt && bt - at <= 1.5 * r.tick) ball = new Vector3(...mix(p, q, u)).add(new Vector3(...r.origin))
  }
  return { r, shapes, men: shown, gaps, ball }
}

export const outfieldIds = outfield => new Set(outfield?.men.map(m => m.man.id))

function model(world, { r, shapes }, man) {
  const group = new Group()
  group.position.fromArray(r.origin)
  const materials = new Map()
  function add(geometry, color) {
    if (!materials.has(color)) materials.set(color, new MeshStandardMaterial({ color, side: DoubleSide }))
    const mesh = new Mesh(geometry, materials.get(color))
    mesh.castShadow = mesh.receiveShadow = true
    group.add(mesh)
    return mesh
  }
  const figure = body(add, shapes, man, 0x106864)
  const strap = add(new CylinderGeometry(0.022, 0.032, 1, 16), 0x774321)
  const rim = add(shapes.rim(), 0x99501c)
  const pocket = add(shapes.pocket(), 0xf8ac37)
  for (const mesh of [rim, pocket]) {
    mesh.material.transparent = true
    mesh.material.opacity = 0.72
    mesh.material.depthWrite = false
  }
  world.add(group)
  const z = new Vector3(0, 0, 1)
  function move(frame, wire) {
    figure.move(frame)
    strap.visible = rim.visible = pocket.visible = !!frame.glove
    if (frame.glove) {
      const center = new Vector3(...frame.glove.pocket)
      align(strap, new Vector3(...frame.joints[11]), center)
      for (const mesh of [rim, pocket]) {
        mesh.position.copy(center)
        mesh.quaternion.setFromUnitVectors(z, new Vector3(...frame.glove.normal).normalize())
      }
    }
    for (const m of materials.values()) m.wireframe = wire
  }
  function dispose() {
    group.removeFromParent()
    for (const m of materials.values()) m.dispose()
    for (const geometry of new Set(group.children.map(m => m.geometry))) geometry.dispose()
  }
  return { group, figure, rim, pocket, move, dispose }
}

// One measured figure per man, made when his frames begin and removed
// when they end or on any seek outside them.
export function outfieldLayer(world) {
  const models = new Map()
  const flagged = new WeakSet()
  let current
  return (outfield, wire = false) => {
    if (current !== outfield?.r) {
      for (const m of models.values()) m.dispose()
      models.clear()
      current = outfield?.r
    }
    // Missing evidence is reported once for each recording, never filled in.
    if (outfield?.gaps.length && !flagged.has(outfield.r)) {
      flagged.add(outfield.r)
      console.warn(`Physical outfield, pitch ${outfield.r.pitch}: no measured pose for fielder ${outfield.gaps.join(', ')} at this time. His ordinary figure is shown.`)
    }
    const ids = outfieldIds(outfield)
    for (const [id, m] of models) {
      if (!ids.has(id)) {
        m.dispose()
        models.delete(id)
      }
    }
    for (const { man, frame } of outfield?.men ?? []) {
      if (!models.has(man.id)) models.set(man.id, model(world, outfield, man))
      models.get(man.id).move(frame, wire)
    }
    return models
  }
}
