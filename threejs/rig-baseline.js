import { BAT_PROFILE } from './bat-drop.js'
import { BALL_RADIUS } from './ball-trail.js'
import { Matrix4, Quaternion, Vector3 } from 'three'

// Anatomical parent->child links on the 53-bone MakeHuman game_engine skeleton.
// Uses real connected bone pairs only (no synthetic chords like shoulder span or pelvis->neck).
export const CONNECTED_LINKS = [
  ['pelvis', 'spine_01', 'pelvis_spine01'],
  ['spine_01', 'spine_02', 'spine01_02'],
  ['spine_02', 'spine_03', 'spine02_03'],
  ['spine_03', 'neck_01', 'spine03_neck'],
  ['neck_01', 'head', 'neck'],
  ['spine_03', 'clavicle_l', 'spine03_clavicle'],
  ['spine_03', 'clavicle_r', 'spine03_clavicle'],
  ['clavicle_l', 'upperarm_l', 'clavicle'],
  ['clavicle_r', 'upperarm_r', 'clavicle'],
  ['upperarm_l', 'lowerarm_l', 'upperarm'],
  ['upperarm_r', 'lowerarm_r', 'upperarm'],
  ['lowerarm_l', 'hand_l', 'lowerarm'],
  ['lowerarm_r', 'hand_r', 'lowerarm'],
  ['pelvis', 'thigh_l', 'pelvis_thigh'],
  ['pelvis', 'thigh_r', 'pelvis_thigh'],
  ['thigh_l', 'calf_l', 'thigh'],
  ['thigh_r', 'calf_r', 'thigh'],
  ['calf_l', 'foot_l', 'calf'],
  ['calf_r', 'foot_r', 'calf'],
]

// Capture the immutable bind-pose rest profile directly from the GLB skeleton.
export function restProfile(skeleton) {
  const world = new Map()
  const byName = new Map()
  skeleton.bones.forEach((bone, i) => {
    byName.set(bone.name, bone)
    world.set(bone.name, new Vector3().setFromMatrixPosition(skeleton.boneInverses[i]).negate())
  })
  const bones = {}
  for (const [name, bone] of byName) {
    const pos = world.get(name)
    const parentName = bone.parent && byName.has(bone.parent.name) ? bone.parent.name : null
    const localOffset = parentName
      ? pos.clone().sub(world.get(parentName))
      : pos.clone()
    bones[name] = {
      parent: parentName,
      restWorld: pos,
      localOffset,
      restDistance: localOffset.length(),
    }
  }
  const links = CONNECTED_LINKS.map(([parent, child, group]) => ({
    parent,
    child,
    group,
    restLength: world.get(parent).distanceTo(world.get(child)),
  }))
  return { boneCount: skeleton.bones.length, bones, links }
}

const col0 = new Vector3()
const col1 = new Vector3()
const col2 = new Vector3()
const posA = new Vector3()
const posB = new Vector3()
const localPos = new Vector3()
const localScale = new Vector3()
const scratchQuat = new Quaternion()
const localMat = new Matrix4()

function decomposeLocal(bone, targetPos, targetScale) {
  // Retarget currently writes bone.matrix directly with matrixAutoUpdate = false.
  const m = bone.matrixAutoUpdate ? localMat.compose(bone.position, bone.quaternion, bone.scale) : bone.matrix
  m.decompose(targetPos, scratchQuat, targetScale)
}

function basisShear(matrixWorld) {
  col0.setFromMatrixColumn(matrixWorld, 0).normalize()
  col1.setFromMatrixColumn(matrixWorld, 1).normalize()
  col2.setFromMatrixColumn(matrixWorld, 2).normalize()
  return Math.max(
    Math.abs(col0.dot(col1)),
    Math.abs(col0.dot(col2)),
    Math.abs(col1.dot(col2)),
  )
}

// Measure one live posed skeleton frame against the immutable GLB rest profile.
export function measureRigFrame(skeleton, profile, stature = 1) {
  const byName = new Map()
  for (const bone of skeleton.bones) byName.set(bone.name, bone)

  let maxShear = 0
  let maxLocalOffsetDrift = 0
  let maxLocalScaleDev = 0
  let maxNonUnitScale = 0
  let finite = true
  let shearBone = ''
  let offsetBone = ''
  let scaleBone = ''

  for (const bone of skeleton.bones) {
    const rest = profile.bones[bone.name]
    if (!rest) continue
    const mw = bone.matrixWorld
    for (const v of mw.elements) {
      if (!Number.isFinite(v)) finite = false
    }
    const shear = basisShear(mw)
    if (shear > maxShear) {
      maxShear = shear
      shearBone = bone.name
    }
    decomposeLocal(bone, localPos, localScale)
    if (rest.parent) {
      const drift = localPos.distanceTo(rest.localOffset)
      if (drift > maxLocalOffsetDrift) {
        maxLocalOffsetDrift = drift
        offsetBone = bone.name
      }
    }
    for (const axis of [localScale.x, localScale.y, localScale.z]) {
      const dev = Math.abs(axis - 1)
      if (dev > maxLocalScaleDev) {
        maxLocalScaleDev = dev
        scaleBone = bone.name
      }
      const uDev = Math.abs(axis - stature)
      if (uDev > maxNonUnitScale) maxNonUnitScale = uDev
    }
  }

  const links = profile.links.map(({ parent, child, group, restLength }) => {
    posA.setFromMatrixPosition(byName.get(parent).matrixWorld)
    posB.setFromMatrixPosition(byName.get(child).matrixWorld)
    const liveLength = posA.distanceTo(posB)
    const ratio = liveLength / restLength
    return {
      parent,
      child,
      group,
      restLength,
      liveLength,
      ratio,
      normRatio: ratio / stature,
    }
  })

  return {
    finite,
    maxShear,
    shearBone,
    maxLocalOffsetDrift,
    offsetBone,
    maxLocalScaleDev,
    scaleBone,
    maxNonUnitScale,
    links,
  }
}

export function createAccumulator() {
  return {
    groups: new Map(),
    contacts: new Map(),
    maxShear: 0,
    shearCtx: '',
    maxLocalOffsetDrift: 0,
    offsetCtx: '',
    maxLocalScaleDev: 0,
    scaleCtx: '',
    frames: 0,
  }
}

export function recordFrame(acc, sample, ctx) {
  acc.frames++
  if (sample.maxShear > acc.maxShear) {
    acc.maxShear = sample.maxShear
    acc.shearCtx = `${sample.shearBone} @ ${ctx}`
  }
  if (sample.maxLocalOffsetDrift > acc.maxLocalOffsetDrift) {
    acc.maxLocalOffsetDrift = sample.maxLocalOffsetDrift
    acc.offsetCtx = `${sample.offsetBone} @ ${ctx}`
  }
  if (sample.maxLocalScaleDev > acc.maxLocalScaleDev) {
    acc.maxLocalScaleDev = sample.maxLocalScaleDev
    acc.scaleCtx = `${sample.scaleBone} @ ${ctx}`
  }
  for (const link of sample.links) {
    let g = acc.groups.get(link.group)
    if (!g) {
      g = {
        restLength: link.restLength,
        min: Infinity,
        max: -Infinity,
        sum: 0,
        minNorm: Infinity,
        maxNorm: -Infinity,
        sumNorm: 0,
        n: 0,
        minCtx: '',
        maxCtx: '',
      }
      acc.groups.set(link.group, g)
    }
    g.n++
    g.sum += link.ratio
    g.sumNorm += link.normRatio
    if (link.ratio < g.min) {
      g.min = link.ratio
      g.minCtx = `${link.parent}->${link.child} @ ${ctx}`
    }
    if (link.ratio > g.max) {
      g.max = link.ratio
      g.maxCtx = `${link.parent}->${link.child} @ ${ctx}`
    }
    if (link.normRatio < g.minNorm) g.minNorm = link.normRatio
    if (link.normRatio > g.maxNorm) g.maxNorm = link.normRatio
  }
}

export function recordContact(acc, name, errorMetres, ctx) {
  let c = acc.contacts.get(name)
  if (!c) {
    c = { valuesCm: [], maxCm: -Infinity, minCm: Infinity, maxCtx: '' }
    acc.contacts.set(name, c)
  }
  const cm = errorMetres * 100
  c.valuesCm.push(cm)
  if (cm < c.minCm) c.minCm = cm
  if (cm > c.maxCm) {
    c.maxCm = cm
    c.maxCtx = ctx
  }
}

export function summarizeAccumulator(acc) {
  const groups = [...acc.groups.entries()].map(([name, g]) => ({
    name,
    restCm: g.restLength * 100,
    min: g.min,
    avg: g.sum / g.n,
    max: g.max,
    minNorm: g.minNorm,
    avgNorm: g.sumNorm / g.n,
    maxNorm: g.maxNorm,
    maxCtx: g.maxCtx,
    minCtx: g.minCtx,
  }))
  const contacts = [...acc.contacts.entries()].map(([name, c]) => {
    const sorted = [...c.valuesCm].sort((a, b) => a - b)
    const mid = Math.floor(sorted.length / 2)
    const medianCm = sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2
    return {
      name,
      count: sorted.length,
      minCm: c.minCm,
      medianCm,
      maxCm: c.maxCm,
      maxCtx: c.maxCtx,
    }
  })
  return {
    frames: acc.frames,
    maxShear: acc.maxShear,
    shearCtx: acc.shearCtx,
    maxLocalOffsetDriftCm: acc.maxLocalOffsetDrift * 100,
    offsetCtx: acc.offsetCtx,
    maxLocalScaleDev: acc.maxLocalScaleDev,
    scaleCtx: acc.scaleCtx,
    groups,
    contacts,
  }
}

// Strict rigid-skeleton checker (Stages 1–4 will enforce this on every frame).
// Not asserted in Stage 0 because today's rig still stretches bones.
export function rigidViolations(sample, stature = 1, tol = 1e-4) {
  const errors = []
  if (!sample.finite) errors.push('non-finite bone transform')
  if (sample.maxShear > tol) errors.push(`shear ${sample.maxShear.toFixed(6)} on ${sample.shearBone}`)
  if (sample.maxLocalOffsetDrift > tol) {
    errors.push(`local offset drift ${(sample.maxLocalOffsetDrift * 100).toFixed(4)} cm on ${sample.offsetBone}`)
  }
  if (sample.maxLocalScaleDev > tol) {
    errors.push(`local scale dev ${sample.maxLocalScaleDev.toFixed(6)} on ${sample.scaleBone}`)
  }
  for (const link of sample.links) {
    const expected = link.restLength * stature
    if (Math.abs(link.liveLength - expected) > tol) {
      errors.push(`${link.parent}->${link.child} ratio ${link.normRatio.toFixed(4)}x`)
    }
  }
  return errors
}

// Surface gap at one instant, including the knob, taper and flat end caps.
// Rotational symmetry reduces the solid bat to its axial half-section.
export function batGapCm(bat, ball) {
  const local = ball.clone().sub(bat.position).applyQuaternion(bat.rotation.clone().invert())
  const x = local.x, radius = Math.hypot(local.y, local.z)
  let nearest = Infinity
  let [a, r] = BAT_PROFILE[0]
  for (const [b, s] of BAT_PROFILE.slice(1)) {
    const dx = b - a, dr = s - r
    if (x >= a && x <= b && radius <= r + dr * (x - a) / dx) return 0
    const u = Math.max(0, Math.min(1, ((x - a) * dx + (radius - r) * dr) / (dx * dx + dr * dr)))
    nearest = Math.min(nearest, Math.hypot(x - a - dx * u, radius - r - dr * u))
    a = b
    r = s
  }
  for (const [end, rim] of [BAT_PROFILE[0], BAT_PROFILE.at(-1)]) {
    nearest = Math.min(nearest, Math.hypot(x - end, Math.max(0, radius - rim)))
  }
  return 100 * Math.max(0, nearest - BALL_RADIUS)
}
