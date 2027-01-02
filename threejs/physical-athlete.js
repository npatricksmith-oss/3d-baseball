// Full Model 2 uniformed player driven strictly by Rust physical measurements
// (D28, PLAN.md principles 1, 5, 6). Designed for reuse across physical roles
// (first base #1125/#1133, outfield fly #1136, and future base plays).
//
// Invariants:
// - Bone lengths, hip/shoulder spans, and cleat dimensions come once from Rust's
//   geometry snapshot and player profile (height, armScale, throws, mass).
// - Every skeleton bone uses pure SO(3) rotation with unit scale (1, 1, 1) and
//   immutable non-root offsets. Only Root translates.
// - Cleats are placed directly by placeCleat(sole, forward) with zero sliding.
// - The mitt is placed directly at Rust's pocket and oriented by Rust's normal.
// - Rulings, calls, scores, and future ball flight are never inputs.
import {
  Group,
  Matrix4,
  Mesh,
  Quaternion,
  Vector3 as V,
} from 'three'
import { dressAthlete } from './athlete.js'
import { angle, basis, clamp } from './axes.js'
import { drawCleat } from './cleat.js'
import { mitt } from './hands.js'
import { headCentre, headgear } from './head.js'
import { pinstripes } from './lettering.js'
import { restMotion } from './locomotion.js'
import { physicalGeometry, placeCleat } from './physical-geometry.js'
import { fittedBody, profile as lookProfile, sleeveScale } from './profiles.js'
import { NECK_BASE } from './retarget.js'
import { seatWeb } from './seat.js'
import { geometry as buildPartGeometry, part } from './shapes.js'
import { HEM, shoulderCloth, SLEEVE, SLEEVE_TOP, sleeveCrease } from './shoulder.js'
import { backCurve, chestTop, pelvisPitch } from './spine.js'
import { equipment as equipmentMaterial } from './surfaces.js'
import { BELT, cloth, kits, pinColor, SHIRT, trousers, undershirtColor, uniform } from './uniform.js'

const UP = new V(0, 0, 1)
const REACH_EPS = 1e-4
const IVORY = '#f8f7ed'
const CAP_DOWN = 0.013
const ARM_OUT = 0.6
const ARM_FORWARD = 0.5
const ARM_DOWN = 0.6
const CANONICAL_HEIGHT = 1.764
const NECK_YAW_LIMIT = (65 * Math.PI) / 180
const NECK_PITCH_LIMIT = (32 * Math.PI) / 180

const MITT_POSITION = {
  pitcher: 1,
  catcher: 2,
  first: 3,
  infield: 6,
  outfield: 8,
}

const delta = (a, b) => new V().subVectors(b, a)
const qFromM = (m) => new Quaternion().setFromRotationMatrix(m)
const vec3 = (arr) => new V(arr[0], arr[1], arr[2])

// Axes.js convention: forward(a) = (-cos a, sin a, 0), across(a) = (sin a, cos a, 0).
// Computing yaw from the right vector avoids gimbal lock during deep forward leans.
function torsoYaw(right, fwd) {
  return Math.hypot(right.x, right.y) > 1e-4 ? Math.atan2(right.x, right.y) : angle(fwd)
}

// Unpack Rust's 14-joint array (throwing side first, receiving side second)
// into anatomical left/right Vector3 joints plus anatomical left/right feet.
export function unpackPhysicalJoints(sample, throwsHand = 'Right') {
  const j = sample.joints.map(vec3)
  const throwsLeft = throwsHand === 'Left'
  const t = {
    ankle: j[0], knee: j[1], hip: j[2],
    shoulder: j[6], elbow: j[7], wrist: j[8],
  }
  const r = {
    ankle: j[3], knee: j[4], hip: j[5],
    shoulder: j[9], elbow: j[10], wrist: j[11],
  }
  const leftSide = throwsLeft ? t : r
  const rightSide = throwsLeft ? r : t
  const hipMid = leftSide.hip.clone().lerp(rightSide.hip, 0.5)
  const shoMid = leftSide.shoulder.clone().lerp(rightSide.shoulder, 0.5)
  return {
    leftSide,
    rightSide,
    sides: [leftSide, rightSide],
    neck: j[12],
    head: j[13],
    hipMid,
    shoMid,
    feet: { left: sample.left, right: sample.right },
    gloveArm: throwsLeft ? 1 : 0,
  }
}

// Compute the exact half-width fraction |v| of Rust's symmetric convex cleat
// outline polygon at longitudinal fraction u in [-0.5, 0.5].
function outlineHalfWidth(u, outline) {
  let maxV = 0
  for (let i = 0; i < outline.length; i++) {
    const [u0, v0] = outline[i]
    const [u1, v1] = outline[(i + 1) % outline.length]
    const lo = Math.min(u0, u1)
    const hi = Math.max(u0, u1)
    if (u < lo - 1e-9 || u > hi + 1e-9) continue
    if (Math.abs(u1 - u0) < 1e-12) {
      maxV = Math.max(maxV, Math.abs(v0), Math.abs(v1))
    } else {
      const f = clamp((u - u0) / (u1 - u0), 0, 1)
      maxV = Math.max(maxV, Math.abs(v0 + (v1 - v0) * f))
    }
  }
  return maxV
}

// Sculpted Model 2 baseball cleat conformed strictly inside Rust's CLEAT prism
// (origin at sole center, toe along +X, width along Y, z in [0, cleat.height]).
export function buildPhysicalCleatGeometry(kit, soleLength, cleatSpec) {
  const raw = buildPartGeometry((draw) => drawCleat(draw, kit))
  const pos = raw.attributes.position
  let minX = Infinity, maxX = -Infinity
  let minZ = Infinity, maxZ = -Infinity
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i), z = pos.getZ(i)
    if (x < minX) minX = x
    if (x > maxX) maxX = x
    if (z < minZ) minZ = z
    if (z > maxZ) maxZ = z
  }
  const spanX = maxX - minX || 1
  const spanZ = maxZ - minZ || 1

  // First pass: map X -> u (toe at +0.5, heel at -0.5) with a gentle collar shift
  // toward u = 0, and measure each longitudinal bin's actual half-width in raw.
  const BINS = 48
  const binMaxY = new Float32Array(BINS)
  const us = new Float32Array(pos.count)
  for (let i = 0; i < pos.count; i++) {
    const u0 = clamp(0.5 - (pos.getX(i) - minX) / spanX, -0.5, 0.5)
    const u = clamp(u0 + 0.09 * (1 - 4 * u0 * u0), -0.5, 0.5)
    us[i] = u
    const b = Math.min(BINS - 1, Math.max(0, Math.floor((u + 0.5) * BINS)))
    const ay = Math.abs(pos.getY(i))
    if (ay > binMaxY[b]) binMaxY[b] = ay
  }
  // Fill any sparse end bins from neighbors so scaling stays smooth at toe/heel caps.
  for (let b = 1; b < BINS; b++) if (binMaxY[b] < 1e-4) binMaxY[b] = binMaxY[b - 1]
  for (let b = BINS - 2; b >= 0; b--) if (binMaxY[b] < 1e-4) binMaxY[b] = binMaxY[b + 1]

  for (let i = 0; i < pos.count; i++) {
    const u = us[i]
    const rx = u * soleLength
    const b = Math.min(BINS - 1, Math.max(0, Math.floor((u + 0.5) * BINS)))
    const limitY = outlineHalfWidth(u, cleatSpec.outline) * cleatSpec.width
    const rawW = Math.max(binMaxY[b], 0.012)
    // Fit the shoe's actual cross-section cleanly to Rust's CLEAT outline width
    // (capped at 1.45x so the tapered toe/heel tips stay rounded like a real shoe).
    const yScale = Math.min(limitY / rawW, 1.45)
    const ry = clamp(pos.getY(i) * yScale, -limitY, limitY)
    const rz = clamp(((pos.getZ(i) - minZ) / spanZ) * cleatSpec.height, 0, cleatSpec.height)
    pos.setXYZ(i, rx, ry, rz)
  }
  // Flipping X reverses handedness; flip triangle winding to keep outward normals.
  if (raw.index) {
    const idx = raw.index.array
    for (let i = 0; i < idx.length; i += 3) {
      const tmp = idx[i + 1]
      idx[i + 1] = idx[i + 2]
      idx[i + 2] = tmp
    }
    raw.index.needsUpdate = true
  }
  pos.needsUpdate = true
  raw.computeVertexNormals()
  return raw
}

// Pure SO(3) rigid two-bone IK (law of cosines). Always preserves exact L1 & L2.
function solveTwoBone(origin, target, poleHint, L1, L2) {
  const toTarget = delta(origin, target)
  const rawDist = toTarget.length()
  const dir = rawDist > 1e-8 ? toTarget.divideScalar(rawDist) : new V(0, 0, -1)
  const maxReach = L1 + L2 - REACH_EPS
  const minReach = Math.abs(L1 - L2) + REACH_EPS
  const d = clamp(rawDist, minReach, maxReach)

  const bendDir = poleHint.clone().addScaledVector(dir, -poleHint.dot(dir))
  if (bendDir.lengthSq() < 1e-10) {
    bendDir.set(0, 1, 0).addScaledVector(dir, -dir.y)
    if (bendDir.lengthSq() < 1e-10) bendDir.set(1, 0, 0).addScaledVector(dir, -dir.x)
  }
  bendDir.normalize()

  const cosAngle = clamp((L1 * L1 + d * d - L2 * L2) / (2 * L1 * d), -1, 1)
  const along = L1 * cosAngle
  const out = L1 * Math.sqrt(Math.max(0, 1 - cosAngle * cosAngle))

  const mid = origin.clone().addScaledVector(dir, along).addScaledVector(bendDir, out)
  const end = origin.clone().addScaledVector(dir, d)
  return { mid, end, dir, pole: bendDir }
}

function swingPole(reference, axis, pole, direction, guide) {
  const swing = new Quaternion().setFromUnitVectors(
    axis.clone().applyQuaternion(reference),
    direction.clone().normalize(),
  )
  const neutral = pole.clone().applyQuaternion(reference).applyQuaternion(swing)
  return neutral.addScaledVector(guide, 0.6)
}

// Girth scaling for exposed skin/arm/neck vertices (matching profiles.js body ratios).
function skinGirthForBone(name, body, build) {
  if (name === 'neck_01' || name === NECK_BASE) {
    const g = clamp(Math.sqrt(build) * body.neck, 0.88, 1.18)
    return [g, g]
  }
  if (name.startsWith('upperarm_')) {
    const g = clamp(build * body.arm, 0.88, 1.18)
    return [g, g]
  }
  if (name.startsWith('lowerarm_')) {
    const g = clamp(build * Math.sqrt(body.arm), 0.9, 1.16)
    return [g, g]
  }
  return null
}

// Bake the cloned Model 2 skeleton and all dressed SkinnedMesh geometries ONCE
// to Rust's exact player segment lengths (bodySpec) in Y-up metres.
function bakeRustModel2Skeleton(skeleton, bodySpec, height, style, skinnedMeshes) {
  const boneCount = skeleton.bones.length
  const origWorld = new Array(boneCount)
  const nameToIndex = new Map()
  const parentIndex = new Array(boneCount).fill(-1)

  for (let i = 0; i < boneCount; i++) {
    const bone = skeleton.bones[i]
    nameToIndex.set(bone.name, i)
    origWorld[i] = new V().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
  }
  for (let i = 0; i < boneCount; i++) {
    const parent = skeleton.bones[i].parent
    if (parent && nameToIndex.has(parent.name)) parentIndex[i] = nameToIndex.get(parent.name)
  }

  const orig = (name) => origWorld[nameToIndex.get(name)]
  const unitScale = height / CANONICAL_HEIGHT
  const hipY = bodySpec.ankleHeight + bodySpec.shin + bodySpec.thigh
  const neckY = hipY + bodySpec.spine
  const shoulderY = neckY - bodySpec.shoulderDrop

  // Spine u-fractions preserved from canonical GLB, distributed cleanly along +Y
  // so pelvis -> spine_01 -> spine_02 -> spine_03 -> neck_01 sums to exact bodySpec.spine.
  const origPelvisY = orig('pelvis').y
  const origTrunkY = orig('neck_01').y - origPelvisY
  const spineU = (name) => clamp((orig(name).y - origPelvisY) / origTrunkY, 0, 1)

  // Head pivot stays at its natural anatomical offset above neck_01 so the skull
  // center lands on Rust's head joint without stretching the neck.
  const origHeadDelta = delta(orig('neck_01'), orig('head'))
  const headPivotScale = 1 + 0.5 * (unitScale - 1)
  const headWorld = new V(
    0,
    neckY + origHeadDelta.y * headPivotScale,
    origHeadDelta.z * headPivotScale,
  )

  const newWorld = new Array(boneCount)
  const placed = new Array(boneCount).fill(false)

  function setWorld(name, pos) {
    const idx = nameToIndex.get(name)
    if (idx === undefined) return
    newWorld[idx] = pos.clone()
    placed[idx] = true
  }

  setWorld('Root', new V(0, 0, 0))
  setWorld('pelvis', new V(0, hipY, 0))
  // Lumbar hinge coincides with pelvis center so pelvic lateral tilt and spine
  // lean compose with pure rotations and zero translation drift at neck/shoulders.
  setWorld('spine_01', new V(0, hipY, 0))
  for (const s of ['spine_02', 'spine_03']) {
    setWorld(s, new V(0, hipY + spineU(s) * bodySpec.spine, 0))
  }
  setWorld('neck_01', new V(0, neckY, 0))
  if (nameToIndex.has(NECK_BASE)) setWorld(NECK_BASE, new V(0, neckY, 0))
  setWorld('head', headWorld)

  for (const side of [-1, 1]) {
    // In athlete.glb bind pose, +X is anatomical LEFT, -X is anatomical RIGHT.
    const s = side === -1 ? '_l' : '_r'
    const signX = -side // +1 for _l, -1 for _r
    const hip = new V(signX * bodySpec.hipHalf, hipY, 0)
    const thighDir = delta(orig('thigh' + s), orig('calf' + s)).normalize()
    const knee = hip.clone().addScaledVector(thighDir, bodySpec.thigh)
    const shinDir = delta(orig('calf' + s), orig('foot' + s)).normalize()
    const ankle = knee.clone().addScaledVector(shinDir, bodySpec.shin)
    const footScale = bodySpec.soleLength / 0.2581
    const ball = ankle.clone().addScaledVector(delta(orig('foot' + s), orig('ball' + s)), footScale)

    setWorld('thigh' + s, hip)
    setWorld('calf' + s, knee)
    setWorld('foot' + s, ankle)
    setWorld('ball' + s, ball)

    const clav = new V(signX * Math.min(0.023 * unitScale, bodySpec.shoulderHalf * 0.2), shoulderY, 0)
    const shoulder = new V(signX * bodySpec.shoulderHalf, shoulderY, 0)
    const upperDir = delta(orig('upperarm' + s), orig('lowerarm' + s)).normalize()
    const elbow = shoulder.clone().addScaledVector(upperDir, bodySpec.upperArm)
    const lowerDir = delta(orig('lowerarm' + s), orig('hand' + s)).normalize()
    const wrist = elbow.clone().addScaledVector(lowerDir, bodySpec.forearm)

    setWorld('clavicle' + s, clav)
    setWorld('upperarm' + s, shoulder)
    setWorld('lowerarm' + s, elbow)
    setWorld('hand' + s, wrist)
  }

  // Remaining descendants (fingers, etc.) inherit parent shift + uniform player height scale.
  const handScale = clamp(unitScale, 0.9, 1.15)
  function resolveRemaining(i) {
    if (placed[i]) return
    const pi = parentIndex[i]
    if (pi >= 0) resolveRemaining(pi)
    const local = pi >= 0 ? delta(origWorld[pi], origWorld[i]) : origWorld[i].clone()
    newWorld[i] = pi >= 0 ? newWorld[pi].clone().addScaledVector(local, handScale) : local
    placed[i] = true
  }
  for (let i = 0; i < boneCount; i++) resolveRemaining(i)

  // Write immutable local offsets & translation-only boneInverses.
  const localOffsets = new Array(boneCount)
  const inverses = new Array(boneCount)
  for (let i = 0; i < boneCount; i++) {
    const pi = parentIndex[i]
    const local = pi >= 0 ? delta(newWorld[pi], newWorld[i]) : newWorld[i].clone()
    localOffsets[i] = local
    const bone = skeleton.bones[i]
    bone.position.copy(local)
    bone.quaternion.identity()
    bone.scale.set(1, 1, 1)
    bone.matrixAutoUpdate = true
    inverses[i] = new Matrix4().makeTranslation(-newWorld[i].x, -newWorld[i].y, -newWorld[i].z)
  }
  skeleton.boneInverses = inverses

  // Compute bone shifts, girth factors, and limb axes for bind-pose mesh fitting.
  const shifts = origWorld.map((o, i) => delta(o, newWorld[i]))
  const headScale = 1 + 0.35 * (unitScale - 1)
  const girth = new Array(boneCount)
  const axisDir = new Array(boneCount)
  for (let i = 0; i < boneCount; i++) {
    const name = skeleton.bones[i].name
    girth[i] = skinGirthForBone(name, style.body, style.build)
    if (!girth[i]) continue
    if (name === 'neck_01' || name === NECK_BASE) {
      axisDir[i] = new V(0, 1, 0)
    } else {
      const child = parentIndex.indexOf(i)
      axisDir[i] = child >= 0 ? delta(origWorld[i], origWorld[child]).normalize() : new V(0, 1, 0)
    }
  }

  const headIdx = nameToIndex.get('head')
  const handLIdx = nameToIndex.get('hand_l')
  const handRIdx = nameToIndex.get('hand_r')
  const v = new V()
  const totalShift = new V()
  const totalRadial = new V()
  const rel = new V()
  const along = new V()
  const perp = new V()

  // Clone each dressed SkinnedMesh geometry so we never mutate shared GLB buffers.
  const clonedGeometries = []
  for (const mesh of skinnedMeshes) {
    if (!mesh.geometry.index?.count) continue
    const geo = mesh.geometry.clone()
    mesh.geometry = geo
    clonedGeometries.push(geo)
    const pos = geo.attributes.position
    const si = geo.attributes.skinIndex
    const sw = geo.attributes.skinWeight
    if (!pos || !si || !sw) continue
    const isHeadPiece = ['Face', 'FaceLow', 'Eyes', 'Brows', 'Hair'].includes(mesh.name)
    const isHandPiece = mesh.name.startsWith('Hand_')
    for (let i = 0; i < pos.count; i++) {
      v.fromBufferAttribute(pos, i)
      totalShift.set(0, 0, 0)
      totalRadial.set(0, 0, 0)
      let wSum = 0
      for (let k = 0; k < 4; k++) {
        const w = sw.getComponent(i, k)
        if (w <= 1e-6) continue
        const bi = si.getComponent(i, k)
        wSum += w
        totalShift.addScaledVector(shifts[bi], w)

        if (isHeadPiece && bi === headIdx) {
          rel.copy(v).sub(origWorld[headIdx])
          totalRadial.addScaledVector(rel, (headScale - 1) * w)
        } else if (isHandPiece && (bi === handLIdx || bi === handRIdx)) {
          rel.copy(v).sub(origWorld[bi])
          totalRadial.addScaledVector(rel, (handScale - 1) * w)
        } else {
          const g = girth[bi]
          if (!g) continue
          const [gx, gz] = g
          if (Math.abs(gx - 1) < 1e-4 && Math.abs(gz - 1) < 1e-4) continue
          const axis = axisDir[bi]
          rel.copy(v).sub(origWorld[bi])
          along.copy(axis).multiplyScalar(rel.dot(axis))
          perp.copy(rel).sub(along)
          totalRadial.x += perp.x * (gx - 1) * w
          totalRadial.y += perp.y * ((gx + gz) * 0.5 - 1) * w
          totalRadial.z += perp.z * (gz - 1) * w
        }
      }
      if (wSum > 1e-6) {
        totalShift.divideScalar(wSum)
        totalRadial.divideScalar(wSum)
      }
      pos.setXYZ(
        i,
        v.x + totalShift.x + totalRadial.x,
        v.y + totalShift.y + totalRadial.y,
        v.z + totalShift.z + totalRadial.z,
      )
    }
    pos.needsUpdate = true
    geo.computeVertexNormals()
  }

  return { localOffsets, restWorld: newWorld, clonedGeometries }
}

// Rigid align for uniform limb cloth (trousers/socks/forearms). Since Rust limb
// lengths are fixed per player, scale.z stays constant throughout playback.
function alignCloth(mesh, from, to, sideRight, nominalLength, width) {
  const z = delta(from, to)
  const len = z.length()
  mesh.scale.set(width, width, len / nominalLength)
  if (len > 1e-8) z.divideScalar(len)
  else z.set(0, 0, 1)
  const x = sideRight.clone().cross(z)
  if (x.lengthSq() < 1e-10) x.set(1, 0, 0).cross(z)
  x.normalize()
  const y = z.clone().cross(x)
  mesh.position.copy(from)
  mesh.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(x, y, z))
}

const sleeveTurn = new Quaternion()
const sleeveFirst = new Quaternion()
function hangSleeve(mesh, from, to, right, up, side, nominalLength, width) {
  const z = delta(from, to)
  const len = z.length()
  mesh.scale.set(width, width, len / nominalLength)
  if (len > 1e-8) z.divideScalar(len)
  else z.set(0, 0, 1)
  const back = right.clone().cross(up).normalize()
  const middle = right.clone().multiplyScalar(-side * ARM_OUT)
    .addScaledVector(back, ARM_FORWARD)
    .addScaledVector(up, ARM_DOWN)
    .normalize()
  sleeveFirst.setFromUnitVectors(up, middle)
  sleeveTurn.setFromUnitVectors(middle, z).multiply(sleeveFirst)
  const x = back.applyQuaternion(sleeveTurn)
  mesh.position.copy(from)
  mesh.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(x, z.clone().cross(x), z))
}

function buildUniformLeg(rig, style, kit, side, hitter, shinLen, ankleHeight) {
  const leg = trousers(rig, style, kit, side, hitter)
  const [calf, bend, thigh, belt] = leg
  // Keep long trouser cuffs resting on the cleat collar rather than dropping
  // past the sole into the dirt or bag when the shin leans sharply forward.
  const trouserMesh = thigh.parent
  if (trouserMesh?.geometry?.attributes?.position) {
    const pos = trouserMesh.geometry.attributes.position
    const scaleZ = shinLen / 0.45
    // Leave margin for the trouser cuff radius swinging down during a 45-deg shin lean.
    const minLocalZ = -0.45 + Math.max(0.012, 0.085 - ankleHeight) / scaleZ
    let changed = false
    for (let i = 0; i < pos.count; i++) {
      const z = pos.getZ(i)
      if (z < minLocalZ) {
        pos.setZ(i, minLocalZ)
        changed = true
      }
    }
    if (changed) {
      pos.needsUpdate = true
      trouserMesh.geometry.computeVertexNormals()
    }
  }
  const gear = kit.gear ?? kit.dark
  const shin = part(rig, ({ loft }) => {
    const top = style.socks ? 0.306 : 0.115
    const calfW = style.socks ? 0.069 * style.body.calf : 0.052
    loft(gear, [
      [-0.035, 0.038, 0.038],
      [-0.01, 0.043, 0.042],
      [0.048, 0.047, 0.041],
      ...(style.socks ? [
        [0.083, 0.045, 0.039, 0.002],
        [0.121, 0.051, 0.044, 0.005],
        [0.157, 0.84 * calfW, 0.73 * calfW, 0.009],
        [0.199, 0.98 * calfW, 0.86 * calfW, 0.013],
        [0.234, 1.04 * calfW, 0.94 * calfW, 0.012],
        [0.272, 1.02 * calfW, 0.95 * calfW, 0.005],
      ] : [[0.087, calfW * 0.97, calfW * 0.86, 0.006]]),
      [top - 0.008, calfW, calfW * 0.92],
    ])
    if (style.socks) {
      loft(kit.primary, [
        [top - 0.074, calfW * 1.05, calfW * 0.96, 0.012],
        [top - 0.032, calfW * 1.04, calfW * 0.97, 0.005],
      ])
      loft(IVORY, [
        [top - 0.056, calfW * 1.06, calfW * 0.98, 0.009],
        [top - 0.048, calfW * 1.06, calfW * 0.98, 0.008],
      ])
    }
  })
  const width = style.build * 0.96
  const move = (hip, knee, ankle, hingeRight, waist) => {
    alignCloth(thigh, knee, hip, hingeRight, 0.45, width)
    alignCloth(shin, ankle, knee, hingeRight, 0.45, width)
    calf.position.copy(knee)
    calf.quaternion.copy(shin.quaternion)
    calf.scale.copy(shin.scale)
    bend.position.copy(knee)
    bend.quaternion.copy(calf.quaternion).slerp(thigh.quaternion, 0.5)
    bend.scale.copy(calf.scale).lerp(thigh.scale, 0.5)
    belt.position.set(0, side * 0.102 * style.build * style.body.waist, -0.45)
    belt.position.applyQuaternion(waist.quaternion).add(waist.position)
    belt.quaternion.copy(waist.quaternion)
    belt.scale.copy(waist.scale)
  }
  move.cloth = { thigh, belt, ...leg.cloth }
  move.meshes = [shin, thigh.parent]
  return move
}

function buildUniformArm(rig, style, kit, side, hitter, underGlove, shirt) {
  const sleeve = (style.sleeves & (side === 1 ? 2 : 1)) !== 0
  const fabric = kit.sleeve ?? kit.primary
  const upper = part(rig, ({ add, loft }) => {
    const rows = SLEEVE.filter((row) => row[0] <= SLEEVE_TOP)
    const crease = sleeveCrease(side)
    loft(cloth(fabric, HEM - 0.015, 0.22), rows, 24, crease)
    if (kit.cut === 'pins') pinstripes(add, rows.slice(4), crease, pinColor(kit), 16, 0.112, 0.362)
    loft(fabric === kit.trim ? kit.primary : kit.trim, [
      [HEM + 0.007, 0.0733, 0.0722, -0.004],
      [HEM + 0.016, 0.0743, 0.0729, -0.003],
    ], 24, crease)
    loft(IVORY, [
      [HEM + 0.026, 0.0755, 0.0738, -0.002],
      [HEM + 0.034, 0.0764, 0.0746, -0.001],
    ], 24, crease)
  }, false, true)
  upper.name = side === 1 ? 'sleeve_r' : 'sleeve_l'
  const undershirt = style.pitcher ? undershirtColor(kit, true) : kit.dark
  const fore = hitter || sleeve
    ? part(rig, ({ loft }) => {
        loft(hitter ? IVORY : style.pitcher ? undershirt : kit.primary, hitter ? [
          [-0.004, 0.031, 0.029],
          [0, 0.037, 0.035],
          [0.05, 0.042, 0.0405],
          [0.055, 0.039, 0.0375],
        ] : underGlove ? [
          [0.008, 0.027, 0.025],
          [0.027, 0.035, 0.032],
          [0.052, 0.042, 0.041],
          [0.062, 0.04, 0.038],
        ] : [
          [-0.021, 0.037, 0.034],
          [-0.006, 0.041, 0.038],
          [0.052, 0.042, 0.041],
          [0.062, 0.04, 0.038],
        ])
        if (!hitter) loft(undershirt, underGlove ? [
          [0.021, 0.034, 0.032],
          [0.043, 0.043, 0.042],
        ] : [
          [0.002, 0.042, 0.039],
          [0.043, 0.043, 0.042],
        ])
      })
    : null
  if (fore) fore.name = side === 1 ? 'forearm_r' : 'forearm_l'
  const sleeveWidth = sleeveScale(style.build, style.body)
  const join = shoulderCloth(
    rig, shirt, side, sleeveWidth / style.build,
    cloth(fabric, 0.043, 0.22), fabric !== kit.primary,
    kit.cut === 'pins' ? pinColor(kit) : null,
  )
  const move = (shoulder, elbow, wrist, chestRight, spineUp) => {
    hangSleeve(upper, elbow, shoulder, chestRight, spineUp, side, 0.34, sleeveWidth)
    join(upper)
    if (fore) alignCloth(fore, wrist, elbow, chestRight, 0.31, sleeveWidth)
  }
  move.meshes = [upper, ...(fore ? [fore] : [])]
  return move
}

// Compute a smooth, anatomical head orientation from Rust's neck->head axis,
// chest frame, and optional current-time look point (never future flight or call).
function headFrame(chestLeft, chestUp, chestForward, neck, head, lookPoint = null, sampleHeadForward = null) {
  const headUp = delta(neck, head)
  if (headUp.lengthSq() < 1e-10) headUp.copy(chestUp)
  else headUp.normalize()

  let desiredForward
  if (sampleHeadForward) {
    desiredForward = vec3(sampleHeadForward).normalize()
  } else if (lookPoint) {
    const toTarget = delta(head, lookPoint)
    if (toTarget.lengthSq() > 1e-6) {
      toTarget.normalize()
      // Clamp look direction to anatomical neck yaw/pitch limits in chest frame.
      const f = toTarget.dot(chestForward)
      const l = toTarget.dot(chestLeft)
      const u = toTarget.dot(chestUp)
      const yaw = clamp(Math.atan2(l, f), -NECK_YAW_LIMIT, NECK_YAW_LIMIT)
      const horiz = Math.hypot(f, l)
      const pitch = clamp(Math.atan2(u, horiz), -NECK_PITCH_LIMIT, NECK_PITCH_LIMIT)
      const cp = Math.cos(pitch)
      desiredForward = chestForward.clone().multiplyScalar(Math.cos(yaw) * cp)
        .addScaledVector(chestLeft, Math.sin(yaw) * cp)
        .addScaledVector(chestUp, Math.sin(pitch))
        .normalize()
    }
  }
  if (!desiredForward) desiredForward = chestForward.clone()

  // Orthogonalize against Rust's headUp axis.
  let headLeft = headUp.clone().cross(desiredForward)
  if (headLeft.lengthSq() < 1e-8) headLeft.copy(chestLeft)
  headLeft.normalize()
  const headForward = headLeft.clone().cross(headUp).normalize()
  return { left: headLeft, up: headUp, forward: headForward }
}

// Compute a mitt orientation matrix in physical space where:
//   local -X = glove front normal (facing incoming ball)
//   local +Z = forearm axis (wrist -> pocket) orthogonalized to normal
//   local +Y = zAxis x xAxis (maps to thumb side via scale.y = gloveArm ? -1 : 1)
function mittBasis(pocket, normal, wrist, elbow, shoulder) {
  const n = normal.clone().normalize()
  const xAxis = n.clone().negate()
  const forearm = delta(wrist, pocket)
  const zAxis = forearm.clone().addScaledVector(xAxis, -forearm.dot(xAxis))
  if (zAxis.lengthSq() < 1e-8) {
    const fallback = delta(elbow, shoulder)
    zAxis.copy(fallback).addScaledVector(xAxis, -fallback.dot(xAxis))
    if (zAxis.lengthSq() < 1e-8) {
      zAxis.copy(UP).addScaledVector(xAxis, -UP.dot(xAxis))
      if (zAxis.lengthSq() < 1e-8) zAxis.set(1, 0, 0).addScaledVector(xAxis, -xAxis.x)
    }
  }
  zAxis.normalize()
  const yAxis = zAxis.clone().cross(xAxis).normalize()
  return new Matrix4().makeBasis(xAxis, yAxis, zAxis)
}

// Create a full dressed Model 2 player driven strictly by Rust physical frames.
// Reusable by first-base plays (#1125/#1133) and outfield fly plays (#1136).
export function createPhysicalPlayer(parent, athlete, actorInput, profile, geometrySpec, options = {}) {
  const shapes = physicalGeometry(geometrySpec)
  const bodySpec = shapes.body(profile.height, profile.armScale)
  const throwsHand = profile.throws === 'Left' ? 'Left' : 'Right'
  const gloveArm = throwsHand === 'Left' ? 1 : 0

  const actor = actorInput ?? {
    id: profile.id,
    playerId: profile.playerId,
    fielding: options.mittCut != null,
  }
  const style = lookProfile(actor)
  style.baseBody = false
  style.body = fittedBody(actor)
  // Derive stature from Rust's exact player height rather than fallback heuristics.
  style.stature = profile.height / CANONICAL_HEIGHT
  // If an older actor record omitted physique.build, estimate build from Rust mass/height.
  if (!Number.isFinite(actor.physique?.build) && Number.isFinite(profile.mass)) {
    const girth = Math.sqrt(profile.mass / profile.height / (27.0 * 1.87))
    const broad = clamp((girth - 1.0) / 0.08, -1, 1)
    style.build = clamp(1.02 + 0.10 * broad, 0.92, 1.13)
  }

  const kit = (options.uniforms ?? kits)[style.team]
  const isFielder = options.headgear ? options.headgear === 'cap' : Boolean(actor.fielding)
  const hitter = !isFielder
  const pos = actor.id & 127
  const defaultMitt = isFielder
    ? (pos === 1 ? 'pitcher' : pos === 2 ? 'catcher' : pos === 3 ? 'first'
      : pos >= 7 && pos <= 9 ? 'outfield' : 'infield')
    : null
  const mittCut = options.mittCut !== undefined ? options.mittCut : defaultMitt
  const activeGloveArm = mittCut ? gloveArm : -1

  // Batter helmet ear flap: +1 = right ear (left-handed batter), -1 = left ear (right-handed).
  const flapSide = options.flapSide ?? (actor.track?.[0]?.[1]?.[0] < 0 ? -1 : 1)

  const rig = new Group()
  rig.name = 'physical-model2-' + (profile.playerId ?? profile.id)
  parent.add(rig)

  const { skeleton, detail } = dressAthlete(
    rig,
    athlete,
    style,
    kit,
    hitter,
    activeGloveArm,
    false,
  )

  const skinnedMeshes = []
  rig.traverse((obj) => {
    if (obj.isSkinnedMesh && obj.skeleton === skeleton) skinnedMeshes.push(obj)
  })
  const { localOffsets, restWorld, clonedGeometries } = bakeRustModel2Skeleton(
    skeleton, bodySpec, profile.height, style, skinnedMeshes,
  )

  // Uniform garments & headgear (unmirrored Z-up metres).
  const { hem, back, body: chestBone, shoulders, waist, folds, shirt } = uniform(
    rig, style, kit, false, 1, false,
  )
  waist.name = 'waist'
  const headMeshGroup = headgear(rig, style, kit, hitter, false, 1, false, flapSide)
  const legModels = [-1, 1].map((s) => buildUniformLeg(rig, style, kit, s, hitter, bodySpec.shin, bodySpec.ankleHeight))
  const seat = seatWeb(rig, legModels[0].cloth, legModels[1].cloth, legModels[0].cloth.tint)
  const armModels = [-1, 1].map((s, i) => buildUniformArm(rig, style, kit, s, hitter, i === activeGloveArm, shirt))

  // Sculpted cleats conformed strictly to Rust's CLEAT prism.
  const cleatGeo = buildPhysicalCleatGeometry(kit, bodySpec.soleLength, geometrySpec.cleat)
  const feet = {}
  for (const side of ['left', 'right']) {
    const shoe = new Mesh(cleatGeo, equipmentMaterial)
    shoe.name = 'physical-cleat-' + side
    shoe.castShadow = shoe.receiveShadow = true
    rig.add(shoe)
    feet[side] = shoe
  }

  // Sculpted fielding mitt for fielders (1B mitt, outfield glove, etc.).
  let mittObj = null
  if (mittCut) {
    const mittPos = MITT_POSITION[mittCut] ?? 3
    mitt(rig, mittPos, style.team, false)
    const gloveGroup = rig.getObjectByName('mitt')
    const gloveMesh = gloveGroup?.children[0]
    mittObj = { group: gloveGroup, mesh: gloveMesh, basis: new Matrix4() }
  }

  // Precompute per-bone lookup and bind frames for strict rotation-only FK.
  const bones = {}
  const rest = {}
  const localRest = {}
  skeleton.bones.forEach((bone, i) => {
    bones[bone.name] = bone
    rest[bone.name] = restWorld[i]
    localRest[bone.name] = localOffsets[i]
    bone.matrixAutoUpdate = true
    bone.scale.set(1, 1, 1)
  })

  const pelvisOffset = localRest.pelvis.clone()
  const sideSetup = [-1, 1].map((side) => {
    const s = side === -1 ? '_l' : '_r'
    const j = (name) => rest[name + s]
    const armPlane = delta(j('upperarm'), j('lowerarm')).cross(delta(j('lowerarm'), j('hand')))
    const handAlong = delta(j('hand'), j('middle_01'))
    const handAcross = delta(j('pinky_01'), j('index_01'))
    const handNeutral = basis(handAlong, handAcross)
    const curlAxis = new V().setFromMatrixColumn(handNeutral, 1)
    const thumbAxis = new V().setFromMatrixColumn(handNeutral, 2)
    const fingerChains = ['thumb', 'index', 'middle', 'ring', 'pinky'].map((name) =>
      [1, 2, 3].map((k) => bones[name + '_0' + k + s]),
    )
    return {
      s,
      side,
      thighLen: localRest['calf' + s].length(),
      calfLen: localRest['foot' + s].length(),
      upperLen: localRest['lowerarm' + s].length(),
      lowerLen: localRest['hand' + s].length(),
      thighBind: basis(delta(j('thigh'), j('calf')), new V(1, 0, 0)).transpose(),
      calfBind: basis(delta(j('calf'), j('foot')), new V(1, 0, 0)).transpose(),
      upperAxis: localRest['lowerarm' + s].clone().normalize(),
      lowerAxis: localRest['hand' + s].clone().normalize(),
      pole: armPlane.clone().normalize(),
      upperBind: basis(delta(j('upperarm'), j('lowerarm')), armPlane).transpose(),
      lowerBind: basis(delta(j('lowerarm'), j('hand')), armPlane).transpose(),
      handBind: handNeutral.clone().transpose(),
      curlAxis,
      thumbAxis,
      fingerChains,
    }
  })

  const wPos = {}
  const wQuat = {}
  const identityQ = new Quaternion()

  function setRoot(pelvisWorld, worldQuat) {
    const root = bones.Root
    const rotatedPelvis = pelvisOffset.clone().applyQuaternion(worldQuat)
    root.quaternion.copy(worldQuat).normalize()
    root.position.copy(pelvisWorld).sub(rotatedPelvis)
    root.scale.set(1, 1, 1)
    wPos.Root = root.position.clone()
    wQuat.Root = root.quaternion.clone()
  }

  function setBone(name, worldQuat) {
    const bone = bones[name]
    const parentName = bone.parent.name
    const pq = wQuat[parentName]
    const q = worldQuat.clone().normalize()
    bone.quaternion.copy(pq).invert().multiply(q).normalize()
    bone.position.copy(localRest[name])
    bone.scale.set(1, 1, 1)
    wQuat[name] = pq.clone().multiply(bone.quaternion).normalize()
    wPos[name] = wPos[parentName].clone().add(localRest[name].clone().applyQuaternion(pq))
  }

  function setLocalIdentity(name) {
    const bone = bones[name]
    const parentName = bone.parent.name
    const pq = wQuat[parentName]
    bone.quaternion.copy(identityQ)
    bone.position.copy(localRest[name])
    bone.scale.set(1, 1, 1)
    wQuat[name] = pq.clone()
    wPos[name] = wPos[parentName].clone().add(localRest[name].clone().applyQuaternion(pq))
  }

  function childOrigin(parentName, childName) {
    return wPos[parentName].clone().add(localRest[childName].clone().applyQuaternion(wQuat[parentName]))
  }

  // Relaxed athletic hand curl (pure finger rotations, unit scale).
  function poseFingers(limb, curl) {
    const { fingerChains, curlAxis, thumbAxis, side } = limb
    for (let i = 0; i < fingerChains.length; i++) {
      const chain = fingerChains[i]
      if (i === 0) {
        chain[0].quaternion.setFromAxisAngle(thumbAxis, -0.58 * curl)
        chain[1].quaternion.setFromAxisAngle(thumbAxis, -0.62 * curl)
        chain[2].quaternion.setFromAxisAngle(curlAxis, -side * 0.42 * curl)
      } else {
        chain[0].quaternion.setFromAxisAngle(curlAxis, side * curl * (0.92 + 0.05 * i))
        chain[1].quaternion.setFromAxisAngle(curlAxis, side * curl * 1.24)
        chain[2].quaternion.setFromAxisAngle(curlAxis, side * curl * 0.78)
      }
      for (const bone of chain) bone.scale.set(1, 1, 1)
    }
  }

  // Collect all unique materials on this player for diagnostic wireframe toggles.
  const ownMaterials = new Set()
  rig.traverse((obj) => {
    if (!obj.isMesh) return
    for (const m of [obj.material].flat()) if (m) ownMaterials.add(m)
  })

  function move(sample, gloveState = null, t = 0, pixelsPerMetre = 240, opts = null) {
    const u = unpackPhysicalJoints(sample, throwsHand)
    const { leftSide, rightSide, sides, neck, head, hipMid } = u

    // 1. Exact Rust torso frames (hip line + spine axis + shoulder line).
    const spineUp = delta(hipMid, neck)
    if (spineUp.lengthSq() < 1e-10) spineUp.copy(UP)
    else spineUp.normalize()

    const hipLeft = delta(rightSide.hip, leftSide.hip)
    if (hipLeft.lengthSq() < 1e-10) hipLeft.set(0, -1, 0)
    else hipLeft.normalize()
    const pelvisUp = spineUp.clone().addScaledVector(hipLeft, -spineUp.dot(hipLeft)).normalize()
    const pelvisForward = hipLeft.clone().cross(pelvisUp).normalize()
    const pelvisRight = hipLeft.clone().negate()
    const pelvisBack = pelvisForward.clone().negate()
    const pelvisQ = qFromM(new Matrix4().makeBasis(hipLeft, pelvisUp, pelvisForward))

    const chestLeftRaw = delta(rightSide.shoulder, leftSide.shoulder)
    const chestLeftProj = chestLeftRaw.clone().addScaledVector(spineUp, -chestLeftRaw.dot(spineUp))
    const chestLeft = chestLeftProj.lengthSq() > 1e-10 ? chestLeftProj.normalize() : hipLeft.clone()
    const chestForward = chestLeft.clone().cross(spineUp).normalize()
    const chestRight = chestLeft.clone().negate()
    const chestQ = qFromM(new Matrix4().makeBasis(chestLeft, spineUp, chestForward))

    // 2. Root, pelvis, and spine: pure rotations around spineUp so neck_01 and
    //    upperarm_l/r land on Rust's exact neck and shoulder joints.
    setRoot(hipMid, pelvisQ)
    setBone('pelvis', pelvisQ)
    // Smooth twist from pelvis around spineUp to chest, keeping +Y strictly on spineUp.
    const hipLeftOrthoRaw = hipLeft.clone().addScaledVector(spineUp, -hipLeft.dot(spineUp))
    const hipLeftOrtho = hipLeftOrthoRaw.lengthSq() > 1e-10 ? hipLeftOrthoRaw.normalize() : chestLeft.clone()
    const twistAngle = Math.atan2(
      hipLeftOrtho.clone().cross(chestLeft).dot(spineUp),
      clamp(hipLeftOrtho.dot(chestLeft), -1, 1),
    )
    const spineQs = [0.25, 0.6, 1.0].map((f) => {
      const qTwist = new Quaternion().setFromAxisAngle(spineUp, twistAngle * f)
      const sLeft = hipLeftOrtho.clone().applyQuaternion(qTwist).normalize()
      const sForward = sLeft.clone().cross(spineUp).normalize()
      return qFromM(new Matrix4().makeBasis(sLeft, spineUp, sForward))
    })
    setBone('spine_01', spineQs[0])
    setBone('spine_02', spineQs[1])
    setBone('spine_03', spineQs[2])

    // Clavicles sit rigidly in chestQ so upperarm_l/r land on Rust's exact shoulders.
    setLocalIdentity('clavicle_l')
    setLocalIdentity('clavicle_r')

    // 3. Neck & Head (collar stays on chestQ via NECK_BASE; head follows Rust neck->head).
    if (bones[NECK_BASE]) setBone(NECK_BASE, chestQ)
    const lookPoint = opts?.lookAt ? vec3(opts.lookAt) : null
    const hf = headFrame(chestLeft, spineUp, chestForward, neck, head, lookPoint, sample.headForward)
    const headQ = qFromM(new Matrix4().makeBasis(hf.left, hf.up, hf.forward))
    setBone('neck_01', chestQ.clone().slerp(headQ, 0.35))
    setBone('head', headQ)

    // 4. Both legs & both arms via strict rigid 2-bone rotation-only FK.
    const fkHips = []
    const fkKnees = []
    const fkAnkles = []
    const fkShoulders = []
    const fkElbows = []
    const fkWrists = []
    const legHinges = []

    for (let i = 0; i < 2; i++) {
      const limb = sideSetup[i]
      const { s } = limb
      const targetSide = sides[i]
      const footSample = i === 0 ? sample.left : sample.right
      const footFwd = new V(footSample.forward[0], footSample.forward[1], 0)
      if (footFwd.lengthSq() < 1e-10) footFwd.copy(pelvisForward).setZ(0)
      footFwd.normalize()
      const footRight = footFwd.clone().cross(UP).normalize()
      const footLeft = footRight.clone().negate()

      // Leg: rigid 2-bone IK from exact FK hip to Rust ankle using Rust knee as pole.
      const hipPos = childOrigin('pelvis', 'thigh' + s)
      const kneeHint = delta(hipPos, targetSide.knee)
      const legIK = solveTwoBone(hipPos, targetSide.ankle, kneeHint, limb.thighLen, limb.calfLen)

      // Knee hinge axis points anatomical RIGHT (so thigh/calf +X stays anatomical LEFT).
      const bendCross = delta(legIK.mid, legIK.end).cross(delta(hipPos, legIK.mid))
      const kneeRight = bendCross.lengthSq() > 1e-6 && bendCross.dot(footRight) > 0
        ? bendCross.normalize()
        : footRight.clone()
      const kneeLeft = kneeRight.clone().negate()

      const thighDir = delta(hipPos, legIK.mid)
      setBone('thigh' + s, qFromM(basis(thighDir, kneeLeft).multiply(limb.thighBind)))

      const kneePos = childOrigin('thigh' + s, 'calf' + s)
      const shinDir = delta(kneePos, legIK.end)
      setBone('calf' + s, qFromM(basis(shinDir, kneeLeft).multiply(limb.calfBind)))

      // Foot bone follows Rust's recorded foot forward heading.
      const footQ = qFromM(new Matrix4().makeBasis(footLeft, UP, footFwd))
      setBone('foot' + s, footQ)
      setLocalIdentity('ball' + s)

      fkHips.push(hipPos)
      fkKnees.push(kneePos)
      fkAnkles.push(wPos['foot' + s].clone())
      legHinges.push(kneeRight)

      // Place sculpted cleat directly at Rust's sole and forward (zero slide!).
      placeCleat(feet[i === 0 ? 'left' : 'right'], footSample.sole, footSample.forward)

      // Arm: rigid 2-bone IK from exact FK shoulder to Rust wrist using Rust elbow as pole.
      const shoPos = childOrigin('clavicle' + s, 'upperarm' + s)
      const elbowHint = delta(shoPos, targetSide.elbow)
      const armIK = solveTwoBone(shoPos, targetSide.wrist, elbowHint, limb.upperLen, limb.lowerLen)

      const bendNormal = delta(shoPos, armIK.mid).cross(delta(armIK.mid, armIK.end))
      if (bendNormal.lengthSq() < 1e-10) bendNormal.copy(chestRight)
      else bendNormal.normalize()

      const foreDir = delta(armIK.mid, armIK.end).normalize()
      // Hand orientation: align hand +X along forearm, palm facing inward (or mitt normal).
      let palmNormal
      if (i === activeGloveArm && gloveState) {
        palmNormal = vec3(gloveState.normal).normalize()
      } else {
        // Anatomical neutral: palm faces inward toward torso midline (left palm -> right, right palm -> left).
        const inward = i === 0 ? chestRight : chestLeft
        palmNormal = inward.clone().addScaledVector(foreDir, -inward.dot(foreDir))
        if (palmNormal.lengthSq() < 1e-6) palmNormal.copy(bendNormal)
        else palmNormal.normalize()
      }
      // handNeutral columns: [0]=along fingers, [1]=toward index/thumb, [2]=out of back of hand (* -side = palm).
      const handBack = palmNormal.clone().multiplyScalar(limb.side)
      const handIndex = handBack.clone().cross(foreDir)
      if (handIndex.lengthSq() < 1e-8) handIndex.copy(spineUp).cross(foreDir)
      handIndex.normalize()
      const handM = basis(foreDir, handIndex)
      const handQ = qFromM(handM.multiply(limb.handBind))

      const upperDir = delta(shoPos, armIK.mid)
      const lowerPole = swingPole(handQ, limb.lowerAxis, limb.pole, foreDir, bendNormal)
      const upperPole = swingPole(wQuat['clavicle' + s], limb.upperAxis, limb.pole, upperDir, lowerPole)

      setBone('upperarm' + s, qFromM(basis(upperDir, upperPole).multiply(limb.upperBind)))
      const elbPos = childOrigin('upperarm' + s, 'lowerarm' + s)
      const lowerDir = delta(elbPos, armIK.end)
      setBone('lowerarm' + s, qFromM(basis(lowerDir, lowerPole).multiply(limb.lowerBind)))
      setBone('hand' + s, handQ)
      poseFingers(limb, hitter ? 0.55 : 0.38)

      fkShoulders.push(shoPos)
      fkElbows.push(elbPos)
      fkWrists.push(wPos['hand' + s].clone())
    }

    // 5. Update dressed uniform pieces directly from the solved FK skeleton joints.
    const waistUniformQ = qFromM(new Matrix4().makeBasis(pelvisBack, pelvisRight, pelvisUp))
    const hipsYaw = torsoYaw(pelvisRight, pelvisForward)
    const chestYaw = torsoYaw(chestRight, chestForward)
    const headBack = hf.forward.clone().negate()
    const headRight = hf.left.clone().negate()
    const headGearQ = qFromM(new Matrix4().makeBasis(headBack, headRight, hf.up))

    // Synthetic pose view for uniform.js / spine.js helpers (strictly derived from Rust joints).
    const spinePose = {
      pelvis: hipMid,
      neck: wPos.neck_01.clone(),
      hips: hipsYaw,
      chest: chestYaw,
      legs: [{ hip: fkHips[0] }, { hip: fkHips[1] }],
      head: angle(hf.forward),
      look: -Math.asin(clamp(hf.forward.z, -1, 1)),
      tip: 0,
    }

    // Headgear placed directly on Model 2's head bone.
    const headObj = rig.children.find((c) => c.scale && Math.abs(c.scale.x - 0.87) < 1e-4)
    if (headObj) {
      headObj.quaternion.copy(headGearQ)
      headObj.position.copy(headCentre(wPos.head, headGearQ))
      if (!hitter) headObj.position.addScaledVector(hf.up, -CAP_DOWN)
    } else {
      headMeshGroup(spinePose, wPos.head)
    }

    // Jersey belt, hem, spine curve, chest, breathing, and shoulder panels.
    waist.position.copy(hipMid)
    const rise = 0.035 * clamp(pelvisPitch(spinePose) / 0.15, -0.6, 1.4) * style.stature
    waist.position.z += rise
    waist.quaternion.copy(waistUniformQ)
    const girth = style.build * style.body.waist
    waist.scale.set(girth * BELT.deep, girth * BELT.wide, 1)
    hem.position.copy(waist.position)
    hem.quaternion.copy(waist.quaternion)
    hem.scale.copy(waist.scale)

    const curve = backCurve(spinePose, hipMid, waistUniformQ)
    for (const [bone, z] of back) {
      const place = curve(z / SHIRT)
      bone.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(place.back, place.right, place.up))
      bone.scale.set(style.build, style.build, place.stretch / SHIRT)
      bone.position.copy(place.point).addScaledVector(place.up, rise * Math.max(0, 1 - z / 0.33) - z * bone.scale.z)
    }
    {
      const place = chestTop(curve, fkShoulders)
      chestBone.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(place.back, place.right, place.up))
      chestBone.position.copy(place.point).addScaledVector(place.up, -place.stretch)
    }
    const { breath } = restMotion(style.number ?? style.face, t)
    chestBone.scale.x *= 1 + 0.024 * breath
    chestBone.scale.y *= 1 + 0.011 * breath
    if (folds) {
      const bend = (fkShoulders[0].z - fkShoulders[1].z) / style.stature
      const twist = Math.sin(chestYaw - hipsYaw)
      const compression = 0.21 + 0.48 * Math.abs(twist)
      const bias = 1.8 * bend + 0.37 * twist
      folds[0] = clamp(compression - bias, 0, 1)
      folds[1] = clamp(compression + bias, 0, 1)
    }

    // Trousers, socks, and seat web.
    for (let i = 0; i < 2; i++) {
      legModels[i](fkHips[i], fkKnees[i], fkAnkles[i], legHinges[i], waist)
    }
    seat()

    // Jersey shoulder panels & sleeves. uniform.js bakes STANDS = -0.077 expecting
    // a 0.112*scaleZ shoulder drop; match Rust's shoulderDrop so panels sit flush with the collar.
    for (let i = 0; i < 2; i++) {
      const panel = shoulders[i]
      panel.quaternion.copy(chestBone.quaternion)
      panel.scale.copy(chestBone.scale)
      const anchorZ = clamp(SHIRT + 0.077 - bodySpec.shoulderDrop / Math.max(0.5, panel.scale.z), 0.475, 0.545)
      const anchor = new V(0, i ? 0.19 : -0.19, anchorZ)
      anchor.multiply(panel.scale).applyQuaternion(panel.quaternion)
      panel.position.copy(fkShoulders[i]).sub(anchor)
    }
    for (let i = 0; i < 2; i++) {
      armModels[i](fkShoulders[i], fkElbows[i], fkWrists[i], chestRight, spineUp)
    }

    // Facial detail & blinking LOD.
    detail?.(t, pixelsPerMetre, false)

    // 6. Sculpted fielding mitt driven strictly by Rust pocket & normal.
    if (mittObj && gloveState) {
      const pocket = vec3(gloveState.pocket)
      const normal = vec3(gloveState.normal)
      const gIdx = activeGloveArm
      const mBasis = mittBasis(pocket, normal, fkWrists[gIdx], fkElbows[gIdx], fkShoulders[gIdx])
      mittObj.basis.copy(mBasis)
      mittObj.group.position.copy(pocket)
      mittObj.group.quaternion.setFromRotationMatrix(mBasis)
      mittObj.group.scale.set(1, activeGloveArm ? -1 : 1, 1)
      const close = Number.isFinite(gloveState.close)
        ? clamp(gloveState.close, 0, 1)
        : gloveState.held && gloveState.inPocket ? 1 : gloveState.inPocket ? 0.5 : 0
      mittObj.mesh.morphTargetInfluences[0] = close
      mittObj.mesh.morphTargetInfluences[1] = 0
    }

    if (opts?.wire != null) {
      for (const m of ownMaterials) m.wireframe = Boolean(opts.wire)
    }
  }

  // Diagnostic check: verify zero scale drift, zero non-root local offset drift,
  // and pure SO(3) bone matrices across the entire Model 2 skeleton.
  function rigidViolations() {
    const violations = []
    skeleton.bones.forEach((bone, i) => {
      if (Math.abs(bone.scale.x - 1) > 1e-6 || Math.abs(bone.scale.y - 1) > 1e-6 || Math.abs(bone.scale.z - 1) > 1e-6) {
        violations.push({ bone: bone.name, kind: 'scale', value: bone.scale.toArray() })
      }
      if (bone.name !== 'Root') {
        const drift = bone.position.distanceTo(localOffsets[i])
        if (drift > 1e-6) violations.push({ bone: bone.name, kind: 'offset', drift })
      }
    })
    return violations
  }

  // Return current world positions (in parent frame) of the 14 Rust-ordered joints.
  function jointPositions() {
    const side = (s) => [
      wPos['foot' + s].clone(),
      wPos['calf' + s].clone(),
      wPos['thigh' + s].clone(),
      wPos['upperarm' + s].clone(),
      wPos['lowerarm' + s].clone(),
      wPos['hand' + s].clone(),
    ]
    const L = side('_l')
    const R = side('_r')
    const [a, b] = throwsHand === 'Left' ? [L, R] : [R, L]
    return [
      a[0], a[1], a[2], b[0], b[1], b[2],
      a[3], a[4], a[5], b[3], b[4], b[5],
      wPos.neck_01.clone(),
      wPos.head.clone(),
    ]
  }

  function dispose() {
    rig.removeFromParent()
    cleatGeo.dispose()
    for (const geo of clonedGeometries) geo.dispose()
    rig.traverse((obj) => {
      if (!obj.isMesh || obj.parent?.name === 'mitt') return
      obj.skeleton?.dispose()
      if (obj.skeleton === skeleton) {
        obj.material?.dispose?.()
      } else if (obj.geometry !== cleatGeo) {
        obj.geometry?.dispose?.()
      }
    })
  }

  return {
    group: rig,
    skeleton,
    feet,
    mitt: mittObj,
    bodySpec,
    profile,
    move,
    rigidViolations,
    jointPositions,
    dispose,
  }
}
