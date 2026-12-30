import { Matrix4, Vector3 } from 'three'
import { physique, share } from './profiles.js'

const clamp = (x, lo, hi) => Math.max(lo, Math.min(hi, x))

// Deterministic per-player immutable body ratios derived from actor.physique (height, weight, build)
// plus natural human skeletal proportion variation (wingspan, leg/trunk ratio, shoulder/hip breadth).
// Baked ONCE at rig creation — never changed during play (D28).
export function bodyProportions(style, actor = {}) {
  const raw = physique(actor)
  const id = actor.playerId ?? actor.id ?? 0
  const stature = style.stature || 1
  const build = style.build || 1
  // Subtle natural skeletal proportion variation (around ±3-4%, independent of stature).
  const vary = (salt, spread) => 1 + (share(id, salt) * 2 - 1) * spread
  return {
    stature,
    build,
    // Cross-sectional weight/muscle ratios (applied to mesh vertices once at bind time).
    neck: clamp(raw.neck * Math.sqrt(build), 0.86, 1.24),
    chest: clamp(raw.chest * build, 0.88, 1.24),
    depth: clamp(raw.depth * build, 0.86, 1.26),
    waist: clamp(raw.waist * build, 0.86, 1.28),
    hips: clamp(raw.hips * build, 0.88, 1.22),
    arm: clamp(raw.arm * Math.sqrt(build), 0.86, 1.22),
    thigh: clamp(raw.thigh * build, 0.86, 1.26),
    calf: clamp(raw.calf * Math.sqrt(build), 0.86, 1.22),
    // Fixed per-player skeletal length/width ratios (applied once to local bind offsets & bind mesh).
    shoulderSpan: clamp(vary(0x3a71, 0.04) * (0.94 + 0.06 * build), 0.92, 1.09),
    hipSpan: clamp(vary(0x5c19, 0.035) * (0.95 + 0.05 * raw.hips), 0.93, 1.08),
    armLen: clamp(vary(0x9b43, 0.035), 0.95, 1.05),
    legLen: clamp(vary(0x2f8d, 0.03), 0.96, 1.04),
    trunkLen: clamp(vary(0x7e25, 0.025), 0.96, 1.04),
  }
}

// Return the skeletal length/width scale factor for a given bone's local offset from its parent.
function offsetScale(name, p) {
  if (name === 'pelvis') return [1, p.legLen, 1]
  if (name.startsWith('spine_')) return [1, p.trunkLen, 1]
  if (name === 'neck_01') return [1, p.trunkLen, 1]
  if (name === 'clavicle_l' || name === 'clavicle_r') return [p.shoulderSpan, p.trunkLen, 1]
  if (name === 'upperarm_l' || name === 'upperarm_r') return [p.shoulderSpan, 1, 1]
  if (name === 'lowerarm_l' || name === 'lowerarm_r') return [p.armLen, p.armLen, p.armLen]
  if (name === 'hand_l' || name === 'hand_r') return [p.armLen, p.armLen, p.armLen]
  if (name === 'thigh_l' || name === 'thigh_r') return [p.hipSpan, 1, 1]
  if (name === 'calf_l' || name === 'calf_r') return [p.legLen, p.legLen, p.legLen]
  if (name === 'foot_l' || name === 'foot_r') return [p.legLen, p.legLen, p.legLen]
  return [1, 1, 1]
}

// Cross-sectional (perpendicular-to-bone) girth ratio for each bone group.
// Head and facial bones remain at 1.0 so faces stay natural across builds.
function girthForBone(name, p) {
  if (name === 'neck_01') return [p.neck, p.neck]
  if (name === 'spine_03' || name === 'clavicle_l' || name === 'clavicle_r') return [p.chest, p.depth]
  if (name === 'spine_02') return [(p.chest + p.waist) * 0.5, (p.depth + p.waist) * 0.5]
  if (name === 'spine_01') return [p.waist, p.waist]
  if (name === 'pelvis') return [p.hips, p.hips]
  if (name.startsWith('upperarm_')) return [p.arm, p.arm]
  if (name.startsWith('lowerarm_')) return [Math.sqrt(p.arm), Math.sqrt(p.arm)]
  if (name.startsWith('thigh_')) return [p.thigh, p.thigh]
  if (name.startsWith('calf_')) return [p.calf, p.calf]
  return null
}

// Bake an individualized rigid skeleton (immutable bind offsets + matching boneInverses)
// and a matching individualized bind-pose geometry (skeletal shift + weight/build cross-section)
// ONCE at rig creation. During playback, bones strictly rotate with zero scaling or offset drift.
export function buildIndividualBody(sourceGeometry, bindSkeleton, clonedSkeleton, props) {
  const boneCount = bindSkeleton.bones.length
  const origWorld = new Array(boneCount)
  const newWorld = new Array(boneCount)
  const nameToIndex = new Map()
  const parentIndex = new Array(boneCount).fill(-1)

  for (let i = 0; i < boneCount; i++) {
    const bone = bindSkeleton.bones[i]
    nameToIndex.set(bone.name, i)
    origWorld[i] = new Vector3().setFromMatrixPosition(bindSkeleton.boneInverses[i]).negate()
  }
  for (let i = 0; i < boneCount; i++) {
    const parent = bindSkeleton.bones[i].parent
    if (parent && nameToIndex.has(parent.name)) parentIndex[i] = nameToIndex.get(parent.name)
  }

  // Compute individualized local offsets & world positions in strict parent-before-child order.
  const computed = new Array(boneCount).fill(false)
  const localOffsets = new Array(boneCount)
  function computeBone(i) {
    if (computed[i]) return
    const pi = parentIndex[i]
    if (pi >= 0) computeBone(pi)
    const name = bindSkeleton.bones[i].name
    if (pi < 0) {
      localOffsets[i] = origWorld[i].clone()
      newWorld[i] = origWorld[i].clone()
    } else {
      const baseLocal = origWorld[i].clone().sub(origWorld[pi])
      const [sx, sy, sz] = offsetScale(name, props)
      localOffsets[i] = new Vector3(baseLocal.x * sx, baseLocal.y * sy, baseLocal.z * sz)
      newWorld[i] = newWorld[pi].clone().add(localOffsets[i])
    }
    computed[i] = true
  }
  for (let i = 0; i < boneCount; i++) computeBone(i)

  // Write immutable local offsets onto cloned skeleton and rebuild translation-only boneInverses.
  const inverses = new Array(boneCount)
  for (let i = 0; i < boneCount; i++) {
    const bone = clonedSkeleton.bones[i]
    bone.position.copy(localOffsets[i])
    bone.quaternion.identity()
    bone.scale.set(1, 1, 1)
    bone.matrixAutoUpdate = true
    inverses[i] = new Matrix4().makeTranslation(-newWorld[i].x, -newWorld[i].y, -newWorld[i].z)
  }
  clonedSkeleton.boneInverses = inverses

  // Determine bone shift vectors (for skeletal proportion changes) and radial axes (for girth shaping).
  const shifts = origWorld.map((orig, i) => newWorld[i].clone().sub(orig))
  const girth = new Array(boneCount)
  const axisDir = new Array(boneCount)
  for (let i = 0; i < boneCount; i++) {
    const name = bindSkeleton.bones[i].name
    const g = girthForBone(name, props)
    girth[i] = g
    if (!g) continue
    // Find a representative child direction for cylindrical limb girth; torso/pelvis use world Y.
    const isTorso = name === 'pelvis' || name === 'neck_01' || name.startsWith('spine_')
    if (isTorso) {
      axisDir[i] = new Vector3(0, 1, 0)
    } else {
      let childIdx = -1
      for (let c = 0; c < boneCount; c++) {
        if (parentIndex[c] === i) {
          childIdx = c
          break
        }
      }
      if (childIdx >= 0) {
        axisDir[i] = origWorld[childIdx].clone().sub(origWorld[i]).normalize()
      } else {
        axisDir[i] = new Vector3(0, 1, 0)
      }
    }
  }

  // Clone geometry positions/normals so each player has a unique bind mesh (sharing index/weights).
  const geometry = sourceGeometry.clone()
  const pos = geometry.attributes.position
  sculptCanonicalBody(pos, name => origWorld[nameToIndex.get(name)])
  const si = geometry.attributes.skinIndex
  const sw = geometry.attributes.skinWeight

  const v = new Vector3()
  const totalShift = new Vector3()
  const totalRadial = new Vector3()
  const rel = new Vector3()
  const along = new Vector3()
  const perp = new Vector3()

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

      const g = girth[bi]
      if (!g) continue
      const [gx, gz] = g
      if (Math.abs(gx - 1) < 1e-4 && Math.abs(gz - 1) < 1e-4) continue
      const axis = axisDir[bi]
      rel.copy(v).sub(origWorld[bi])
      const proj = rel.dot(axis)
      along.copy(axis).multiplyScalar(proj)
      perp.copy(rel).sub(along)
      // Torso/pelvis scale X (width) and Z (depth) independently; limbs scale radially.
      const dx = perp.x * (gx - 1)
      const dy = perp.y * ((gx + gz) * 0.5 - 1)
      const dz = perp.z * (gz - 1)
      totalRadial.x += dx * w
      totalRadial.y += dy * w
      totalRadial.z += dz * w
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
  geometry.computeVertexNormals()
  // baseBody merges separate split meshes (Face, Shirt, Arm_*, Leggings); average normals
  // across coincident seam vertices so neck and shoulder transitions shade smoothly.
  const norm = geometry.attributes.normal
  const groups = new Map()
  for (let i = 0; i < pos.count; i++) {
    const key = `${Math.round(pos.getX(i) * 1e4)},${Math.round(pos.getY(i) * 1e4)},${Math.round(pos.getZ(i) * 1e4)}`
    let list = groups.get(key)
    if (!list) {
      list = []
      groups.set(key, list)
    }
    list.push(i)
  }
  const avg = new Vector3()
  for (const list of groups.values()) {
    if (list.length < 2) continue
    avg.set(0, 0, 0)
    for (const i of list) avg.set(avg.x + norm.getX(i), avg.y + norm.getY(i), avg.z + norm.getZ(i))
    if (avg.lengthSq() < 1e-10) continue
    avg.normalize()
    for (const i of list) norm.setXYZ(i, avg.x, avg.y, avg.z)
  }
  norm.needsUpdate = true
  return { geometry, localOffsets, restWorld: newWorld }
}

const gauss = (x, mu, sigma) => Math.exp(-0.5 * ((x - mu) / sigma) ** 2)
const smoothstep = (x, lo, hi) => {
  const t = clamp((x - lo) / (hi - lo), 0, 1)
  return t * t * (3 - 2 * t)
}

// Richer plates 74–76 and 108, in the original model's Y-up bind coordinates.
// Shape the common surface before applying individual proportions so a taller
// player's muscle contours travel with the joints. Never change bone transforms.
function sculptCanonicalBody(pos, joint) {
  const head = joint('head')
  const shoulder = joint('upperarm_l')
  const elbow = joint('lowerarm_l')
  const wrist = joint('hand_l')
  const hip = joint('thigh_l')
  const knee = joint('calf_l')
  const ankle = joint('foot_l')
  const v = new Vector3()
  const axis = new Vector3()
  const radial = new Vector3()

  // Shape a cross section perpendicular to a limb. The window closes before
  // either adjacent joint, leaving hands, fingers and shoe openings intact.
  function contour(a, b, peak, spread, amount) {
    axis.subVectors(b, a)
    radial.subVectors(v, a)
    const t = radial.dot(axis) / axis.lengthSq()
    if (t <= 0 || t >= 1) return
    radial.addScaledVector(axis, -t)
    const local = 1 - smoothstep(radial.length(), 0.12, 0.16)
    const weight = local * smoothstep(t, 0, 0.18) * (1 - smoothstep(t, 0.78, 1))
    v.addScaledVector(radial, amount * weight * gauss(t, peak, spread))
  }

  for (let i = 0; i < pos.count; i++) {
    v.fromBufferAttribute(pos, i)
    const side = Math.sign(v.x)
    const x = Math.abs(v.x)
    v.x = x
    const { y, z } = v

    if (y > 1.38) {
      // Keep the jaw clear of the neck and let the nape turn into the traps.
      const skull = smoothstep(y, 1.505, 1.56)
      v.sub(head).multiplyScalar(1 + 0.045 * skull).add(head)
      const neck = smoothstep(y, 1.38, 1.47) * gauss(y, 1.499, 0.046) * (1 - smoothstep(x, 0.05, 0.11))
      v.x *= 1 - 0.11 * neck
      v.z -= (z - 0.022) * 0.13 * neck * (1 - smoothstep(z, 0.084, 0.125))
    }
    if (y > 0.65 && x < 0.36) {
      const front = smoothstep(z, 0.035, 0.11)
      const back = smoothstep(-z, 0, 0.07)
      const trunk = 1 - smoothstep(x, 0.145, 0.206)
      // Broad upper rib cage. Keep the lower edge shallow across the sternum.
      const chest = gauss(y, 1.35, 0.069)
      const sternum = gauss(x, 0, 0.018)
      v.z += front * trunk * (0.01 * chest - 0.006 * gauss(y, 1.274, 0.062)
        - 0.004 * sternum * gauss(y, 1.31, 0.075))
      // Blend the two prominent lower arcs into one continuous rib surface.
      const ribs = 0.145 + 0.008 * chest - 1.25 * x * x
      v.z += (ribs - v.z) * smoothstep(z, 0.065, 0.125) * trunk * gauss(y, 1.255, 0.052) * 0.78
      const collar = gauss(y, 1.416 + 0.11 * x, 0.016) * smoothstep(x, 0.02, 0.065)
      v.z += 0.007 * collar * trunk * smoothstep(z, 0.01, 0.075)
      v.y -= 0.012 * gauss(y, 1.475, 0.042) * gauss(x, 0.102, 0.042)
      // Taper the outside of the deltoid into the arm. The shoulder joint
      // stays in place, as do the player's individual clavicle lengths.
      v.x -= 0.012 * gauss(x, 0.265, 0.042) * gauss(y, 1.398, 0.068)
      // Scapular planes flank the spinal groove and narrow toward the belt.
      v.z -= back * (0.012 * gauss(x, 0.092, 0.052) * gauss(y, 1.34, 0.092)
        - 0.005 * sternum * gauss(y, 1.26, 0.16))
      v.x += 0.006 * gauss(x, 0.16, 0.042) * gauss(y, 1.263, 0.077)
      // Obliques and the central line of the abdomen.
      const abdomen = gauss(y, 1.13, 0.087)
      v.z += front * abdomen * (0.004 * gauss(x, 0.05, 0.03) - 0.004 * sternum)
      v.x -= 0.006 * gauss(x, 0.16, 0.06) * gauss(y, 0.987, 0.085)
      v.z -= 0.003 * back * gauss(y, 0.905, 0.067) * gauss(x, 0.088, 0.074)
    }
    if (y > 0.94 && x > 0.14) {
      contour(shoulder, elbow, 0.48, 0.2, 0.065)
      contour(elbow, wrist, 0.27, 0.19, 0.08)
      contour(elbow, wrist, 0.8, 0.16, -0.07)
    } else if (y < 0.94) {
      contour(hip, knee, 0.54, 0.32, -0.15)
      contour(knee, ankle, 0.4, 0.26, -0.025)
      contour(knee, ankle, 0.79, 0.17, -0.08)
      v.z -= 0.008 * gauss(y, 0.686, 0.105) * smoothstep(-z, 0, 0.045)
      v.z += 0.007 * gauss(y, 0.509, 0.035)
      v.z -= 0.012 * gauss(y, 0.373, 0.072) * smoothstep(-z, 0, 0.048)
    }
    pos.setXYZ(i, side * v.x, v.y, v.z)
  }
}
