// Stands in for threejs/rig.js in the comparison server (serve.mjs). Every player is the
// viewer's own. The pitcher can also be drawn as BASE 05, on the same joints, in the same
// mitt and at the same moment. `base05.on` in the browser's console switches between them.
import { Group, Matrix4, MeshStandardMaterial, Quaternion, Skeleton, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { playerRig as viewerRig } from '../../../threejs/rig.js'
import { profile } from '../../../threejs/profiles.js'
import { bindPoints, fromModel, GRIP, mirrored, palmsOf, poseFrom, retarget, setBones, toModel } from './base-rig.js'

export const LEVELS = [100, 25, 8, 2]
// Drawn pixels for a metre at which each level gives way to the next.
const FINER = [400, 200, 80]
// Hip to ankle: 0.888 m on the viewer's player of ordinary size, 90.1 cm on BASE 05.
const SIZE = 0.985

const control = (window.base05 = { on: true, level: 'auto', log: {}, meshes: {}, ...window.base05 })
const { guides } = await (await fetch('/base05/guides.json')).json()
const palms = palmsOf(guides)
const loader = new GLTFLoader()
for (const level of LEVELS) {
  const from = performance.now()
  const bytes = await (await fetch(`/base05/base05-${level}.glb`)).arrayBuffer()
  const read = performance.now()
  const { scene } = await loader.parseAsync(bytes, '')
  scene.updateMatrixWorld(true)
  control.meshes[level] = scene.getObjectByName('BASE05')
  control.log[level] = { bytes: bytes.byteLength, fetchMs: read - from, parseMs: performance.now() - read }
}

function basePitcher(holder, style) {
  const group = new Group()
  group.name = 'base05'
  const [first] = Object.values(control.meshes)
  const bones = first.skeleton.bones.map((bone) => bone.clone(false))
  first.skeleton.bones.forEach((bone, i) => {
    const up = first.skeleton.bones.indexOf(bone.parent)
    ;(up < 0 ? group : bones[up]).add(bones[i])
  })
  const skeleton = new Skeleton(bones, first.skeleton.boneInverses)
  const meshes = {}
  for (const [level, original] of Object.entries(control.meshes)) {
    const mesh = original.clone()
    mesh.skeleton = skeleton
    mesh.bindMatrix.identity()
    mesh.bindMatrixInverse.identity()
    mesh.frustumCulled = false
    mesh.castShadow = mesh.receiveShadow = true
    mesh.material = new MeshStandardMaterial({ map: original.material.map, roughness: 0.81, side: original.material.side })
    meshes[level] = mesh
    group.add(mesh)
  }
  const bind = bindPoints(skeleton)
  holder.add(group)
  // The viewer's world has Z up and looks down -Y. The model has Y up and looks down +Z.
  const stand = new Matrix4().makeRotationX(Math.PI / 2)
  group.matrixAutoUpdate = false
  return {
    group,
    draw(rig, viewer, p, density) {
      const scale = control.scale ?? style.stature * SIZE
      control.size = scale
      rig.updateWorldMatrix(true, true)
      const inside = rig.matrixWorld.clone().multiply(stand).invert()
      const grips = p.arms.map((arm) => arm.ballGrip ?? 0)
      const throwing = p.arms.findIndex((arm) => arm.ballGrip !== undefined)
      grips.forEach((grip, i) => (grips[i] = Math.max(grip, i === throwing ? 0.19 : 0.65)))
      const pose = poseFrom(viewer, inside, scale, palms, grips)
      if (throwing >= 0 && p.heldBall) {
        // Bring the hand to the ball, so that the ball lies where BASE 05 was made to hold it.
        const ball = fromModel(p.heldBall.clone().applyMatrix4(stand.clone().invert())).divideScalar(scale)
        const held = GRIP[throwing].clone().applyQuaternion(pose.hand[throwing])
        const wrist = ball.sub(held)
        control.reach = wrist.distanceTo(pose.wrist[throwing]) * scale
        pose.wrist[throwing] = wrist
      }
      let joints = retarget(bind, pose)
      control.grip = pose.grip
      if (rig.scale.x < 0) joints = mirrored(joints)
      setBones(skeleton, joints.map(toModel))
      group.matrix.copy(stand).scale({ x: scale, y: scale, z: scale })
      group.matrix.elements[14] = rig.position.z
      group.matrixWorldNeedsUpdate = true
      const step = FINER.findIndex((least) => density >= least)
      const level = control.level === 'auto' ? LEVELS[step < 0 ? 3 : step] : control.level
      control.drawn = level
      for (const [name, mesh] of Object.entries(meshes)) mesh.visible = +name === +level
    },
  }
}

export function playerRig(world, athlete, actor, mirror, gloveArm, far, uniforms) {
  if (!actor.fielding || (actor.id & 127) !== 1)
    return viewerRig(world, athlete, actor, mirror, gloveArm, far, uniforms)
  const holder = new Group()
  world.add(holder)
  const move = viewerRig(holder, athlete, actor, mirror, gloveArm, far, uniforms)
  const [rig] = holder.children
  let viewer
  rig.traverse((part) => (viewer ??= part.skeleton))
  // The viewer's figure is one group. The mitt is another, or the one other part far away.
  const others = rig.children.filter((part, i) => part.name !== 'mitt' && (!far || i === 0))
  const base = basePitcher(holder, profile(actor))
  const both = (p, t, density = Infinity) => {
    move(p, t, density)
    holder.visible = Boolean(p)
    if (!p) return
    Object.assign(control, { pose: p, rig, viewer, group: base.group, density })
    base.group.visible = control.on
    for (const part of others) part.visible = !control.on
    if (control.on) base.draw(rig, viewer, p, density)
  }
  both.dispose = () => {
    move.dispose()
    holder.removeFromParent()
  }
  return both
}

// Measurements for compare.mjs, on the pose that is drawn now.
const DIGITS = ['thumb', 'index', 'middle', 'ring', 'pinky']
const BALL = 0.0367
const drawnSkin = () => {
  const parts = control.on ? control.group : control.rig
  const found = []
  parts.traverse((part) => {
    if (part.isSkinnedMesh && part.visible && (control.on || /^Hand_/.test(part.name))) found.push(part)
  })
  return found
}
// The nearest skin of each finger to the ball's own surface, in mm. Minus is inside the ball.
control.fingers = () => {
  const { pose, rig } = control
  const side = pose.arms.findIndex((arm) => arm.ballGrip !== undefined)
  // BASE 05 is not drawn through the viewer's mirror, so its throwing hand is the real one.
  const hand = rig.scale.x < 0 && control.on ? 1 - side : side
  const s = hand ? '_r' : '_l'
  const ball = pose.heldBall.clone().applyMatrix4(rig.matrixWorld)
  const gap = Object.fromEntries(DIGITS.map((name) => [name, Infinity]))
  const point = new Vector3()
  const lines = DIGITS.map((name) => ['_02', '_03', '_tip'].map((part) => {
    const [x, y, z] = guides[name + part + s] ?? guides[name + '_03' + s]
    return new Vector3(x, z, -y).multiplyScalar(0.001)
  }))
  for (const mesh of drawnSkin()) {
    const { position, skinIndex, skinWeight } = mesh.geometry.attributes
    const names = mesh.skeleton.bones.map((bone) => bone.name)
    for (let i = 0; i < position.count; i++) {
      let best = 0
      for (let k = 1; k < 4; k++) if (skinWeight.getComponent(i, k) > skinWeight.getComponent(i, best)) best = k
      const bone = names[skinIndex.getComponent(i, best)]
      let digit
      if (!control.on) digit = DIGITS.find((name) => new RegExp(`^${name}_0[23]${s}$`).test(bone))
      else if (bone === 'thumb' + s) digit = 'thumb'
      else if (bone === 'curl' + s) {
        point.fromBufferAttribute(position, i)
        const near = lines.map((line) => Math.min(...line.map((at) => at.distanceTo(point))))
        digit = DIGITS[near.indexOf(Math.min(...near.slice(1)))]
      }
      if (!digit) continue
      mesh.getVertexPosition(i, point).applyMatrix4(mesh.matrixWorld)
      gap[digit] = Math.min(gap[digit], point.distanceTo(ball) - BALL)
    }
  }
  return Object.fromEntries(Object.entries(gap).map(([name, value]) => [name, +(1000 * value).toFixed(1)]))
}
// How far the limbs are stretched from BASE 05's own lengths, as ratios.
control.stretch = () => {
  const { bones, boneInverses } = control.group.children.find((part) => part.isSkinnedMesh).skeleton
  const rest = boneInverses.map((m) => new Vector3().setFromMatrixPosition(m).negate())
  const now = bones.map((bone) => new Vector3().setFromMatrixPosition(bone.matrixWorld))
  const size = new Vector3().setFromMatrixScale(control.group.matrixWorld).x
  const length = (a, b) => now[a].distanceTo(now[b]) / size / rest[a].distanceTo(rest[b])
  return Object.fromEntries([['upperArm', 11], ['forearm', 12], ['thigh', 14], ['shin', 15]].flatMap(([name, i]) =>
    [[name + 'L', length(i, i + 1)], [name + 'R', length(i + 12, i + 13)]]))
}
// The converted skin against points worked out from the source (gltf.py), worst in mm.
control.skin = ({ bones, vertices, points }) => {
  const mesh = control.group.children.find((part) => part.geometry === control.meshes[100].geometry)
  setBones(mesh.skeleton, bones.map(([x, y, z, ...q]) => toModel({ p: new Vector3(x, y, z), q: new Quaternion(...q) })))
  control.group.updateMatrixWorld(true)
  const home = control.group.matrixWorld.clone().invert()
  return Math.max(...vertices.map((v, i) => {
    const got = mesh.getVertexPosition(v, new Vector3()).applyMatrix4(mesh.matrixWorld).applyMatrix4(home)
    return 1000 * got.distanceTo(toModel({ p: new Vector3(...points[i]), q: new Quaternion() }).p)
  }))
}
