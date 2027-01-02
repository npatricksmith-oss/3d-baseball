// The measured players replace the two procedural rigs in the same park.
// No LOD changes, base fitting, posing from catches or aim correction.
import {
  CylinderGeometry, DoubleSide, Group, Mesh, MeshStandardMaterial, SphereGeometry, Vector3,
} from 'three'
import { clamp } from './axes.js'
import { createPhysicalPlayer } from './physical-athlete.js'
import { placeCleat } from './physical-geometry.js'
import { sides } from './physical-play.js'

const y = new Vector3(0, 1, 0), z = new Vector3(0, 0, 1)
const point = p => new Vector3(...p)
const CLOSURE_S = 0.025

// Rust's impact::bones order. The last two endpoints are the hip and
// shoulder midpoints. Radii come from this player's collision model.
const links = [[13,12],[6,9],[14,15],[2,5],[2,1],[5,4],[1,0],[4,3],[6,7],[9,10],[7,8],[10,11],[12,15]]
function body(parent, shapes, profile, color) {
  const { height, armScale, capsules } = profile
  const shoe = shapes.body(height, armScale).cleat()
  const feet = {}
  for (const side of sides) feet[side] = parent(shoe, color)
  const limbs = links.map(([from, to], i) => {
    const [name, radius] = capsules[i]
    const fabric = ['Thigh', 'Hip'].includes(name) ? 0xeae6db :
      ['Head', 'Neck', 'Forearm'].includes(name) ? 0xb57550 : color
    const axis = parent(new CylinderGeometry(radius, radius, 1, 48, 1, true), fabric)
    const cap = new SphereGeometry(radius, 48, 24)
    return { from, to, axis, a: parent(cap, fabric), b: parent(cap, fabric) }
  })
  function move(p) {
    const j = p.joints.map(point)
    j.push(j[2].clone().lerp(j[5], 0.5), j[6].clone().lerp(j[9], 0.5))
    for (const { from, to, axis, a, b } of limbs) {
      a.position.copy(j[from])
      b.position.copy(j[to])
      align(axis, j[from], j[to])
    }
    for (const side of sides) placeCleat(feet[side], p[side].sole, p[side].forward)
  }
  return { move, limbs, feet }
}

function align(axis, a, b) {
  axis.position.copy(a).lerp(b, 0.5)
  axis.scale.y = a.distanceTo(b)
  axis.quaternion.setFromUnitVectors(y, b.clone().sub(a).normalize())
}

// Diagnostic measured view: Rust's exact collision capsules, cleat prisms,
// bag solid, and pocket/rim/closed glove surfaces.
export function physicalModel({ r, shapes }) {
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
  const bag = add(shapes.bag(), 0xfff9ea)
  const receiver = body(add, shapes, r.receiver, 0x106864)
  const runner = body(add, shapes, r.runner, 0xb23824)
  const strap = add(new CylinderGeometry(0.022, 0.032, 1, 16), 0x774321)
  const rim = add(shapes.rim(), 0x99501c)
  const pocket = add(shapes.pocket(), 0xf8ac37)
  const closed = add(new SphereGeometry(r.geometry.glove.rimRadius, 64, 32), 0xbb6c24)
  for (const mesh of [rim, pocket, closed]) {
    mesh.material.transparent = true
    mesh.material.opacity = mesh === closed ? 0.38 : 0.72
    mesh.material.depthWrite = false
  }
  const sphere = shapes.ball()
  function move(f, wire) {
    receiver.move(f.receiver)
    runner.move(f.runner)
    const center = point(f.pocket)
    align(strap, point(f.receiver.joints[11]), center)
    closed.visible = f.held && f.inPocket
    for (const mesh of [rim, pocket, closed]) {
      mesh.position.copy(center)
      mesh.quaternion.setFromUnitVectors(z, point(f.normal).normalize())
    }
    rim.visible = pocket.visible = !closed.visible
    for (const m of materials.values()) m.wireframe = wire
  }
  function dispose() {
    group.removeFromParent()
    for (const m of materials.values()) m.dispose()
    for (const geometry of new Set(group.children.map(m => m.geometry))) geometry.dispose()
    sphere.dispose()
  }
  return { mode: 'measured', group, sphere, receiver, runner, rim, pocket, closed, bag, move, dispose }
}

// Causal mitt closure progress using only current frame flags and past pocket
// entry time (never future control time or ruling).
function mittClosure(r, frame) {
  if (frame.held && frame.inPocket) return 1
  if (!frame.inPocket) return 0
  if (r.hit?.kind === 'Pocket' && Number.isFinite(r.hit.t) && frame.t >= r.hit.t) {
    return clamp((frame.t - r.hit.t) / CLOSURE_S, 0, 1)
  }
  return 0.5
}

// Full Model 2 uniformed view for physical first-base plays: both players are
// driven strictly by Rust's proportions, joints, shoes, and mitt pose.
export function physicalUniformModel({ r, shapes }, athlete, actors = [], uniforms) {
  const group = new Group()
  group.position.fromArray(r.origin)
  const bagMat = new MeshStandardMaterial({ color: 0xfff9ea, side: DoubleSide })
  const bagGeo = shapes.bag()
  const bag = new Mesh(bagGeo, bagMat)
  bag.name = 'physical-first-bag'
  bag.castShadow = bag.receiveShadow = true
  group.add(bag)

  const findActor = (p) => actors.find((a) => a.id === p.id &&
    (a.playerId == null || p.playerId == null || a.playerId === p.playerId)) ?? null
  const receiver = createPhysicalPlayer(group, athlete, findActor(r.receiver), r.receiver, r.geometry, {
    uniforms,
    mittCut: 'first',
    headgear: 'cap',
  })
  const runner = createPhysicalPlayer(group, athlete, findActor(r.runner), r.runner, r.geometry, {
    uniforms,
    mittCut: null,
    headgear: 'helmet',
  })
  const sphere = shapes.ball()

  function move(frame, wire = false, t = frame.t, pixelsPerMetre = 240) {
    const gloveState = {
      pocket: frame.pocket,
      normal: frame.normal,
      held: frame.held,
      inPocket: frame.inPocket,
      close: mittClosure(r, frame),
    }
    receiver.move(frame.receiver, gloveState, t, pixelsPerMetre, { lookAt: frame.ball, wire })
    runner.move(frame.runner, null, t, pixelsPerMetre, { wire })
    bagMat.wireframe = Boolean(wire)
  }

  function dispose() {
    receiver.dispose()
    runner.dispose()
    group.removeFromParent()
    bagGeo.dispose()
    bagMat.dispose()
    sphere.dispose()
  }

  return { mode: 'model2', group, sphere, receiver, runner, bag, move, dispose }
}

// There is only one game ball. Swap its geometry and hide the rounded
// first base only during the evidence interval. Restore both on any seek.
export function physicalLayer(world, ball, athlete = null) {
  const original = ball.geometry
  const base = world.getObjectByName('first-base')
  let current, currentMeasured, currentUniforms, model
  return (physical, options = false) => {
    const opts = typeof options === 'boolean' ? { wire: options } : (options ?? {})
    const wire = Boolean(opts.wire)
    const measured = Boolean(opts.measured || !athlete)
    const uniforms = opts.uniforms
    if (current !== physical?.r || (physical && (currentMeasured !== measured || currentUniforms !== uniforms))) {
      model?.dispose()
      current = physical?.r
      currentMeasured = measured
      currentUniforms = uniforms
      model = current
        ? (measured
          ? physicalModel(physical)
          : physicalUniformModel(physical, athlete, opts.actors, uniforms))
        : null
      if (model) world.add(model.group)
      ball.geometry = model?.sphere ?? original
      if (base) base.visible = !model
    }
    if (model) {
      if (model.mode === 'model2') {
        model.move(physical.frame, wire, opts.t ?? physical.frame.t, opts.pixelsPerMetre ?? 240)
      } else {
        model.move(physical.frame, wire)
      }
    }
    return model
  }
}
