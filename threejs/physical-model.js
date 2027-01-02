// The measured players replace the two procedural rigs in the same park.
// No LOD changes, base fitting, posing from catches or aim correction.
import {
  CylinderGeometry, DoubleSide, Group, Mesh, MeshStandardMaterial, SphereGeometry, Vector3,
} from 'three'
import { placeCleat } from './physical-geometry.js'
import { sides } from './physical-play.js'

const y = new Vector3(0, 1, 0), z = new Vector3(0, 0, 1)
const point = p => new Vector3(...p)

// Rust's impact::bones order. The last two endpoints are the hip and
// shoulder midpoints. Radii come from this player's collision model.
const links = [[13,12],[6,9],[14,15],[2,5],[2,1],[5,4],[1,0],[4,3],[6,7],[9,10],[7,8],[10,11],[12,15]]
export function body(parent, shapes, profile, color) {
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

export function align(axis, a, b) {
  axis.position.copy(a).lerp(b, 0.5)
  axis.scale.y = a.distanceTo(b)
  axis.quaternion.setFromUnitVectors(y, b.clone().sub(a).normalize())
}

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
  return { group, sphere, receiver, runner, rim, pocket, closed, bag, move, dispose }
}

// There is only one game ball. Swap its geometry and hide the rounded
// first base only during the evidence interval. Restore both on any seek.
export function physicalLayer(world, ball) {
  const original = ball.geometry
  const base = world.getObjectByName('first-base')
  let current, model
  return (physical, wire = false) => {
    if (current !== physical?.r) {
      model?.dispose()
      current = physical?.r
      model = current && physicalModel(physical)
      if (model) world.add(model.group)
      ball.geometry = model?.sphere ?? original
      base.visible = !model
    }
    model?.move(physical.frame, wire)
    return model
  }
}
