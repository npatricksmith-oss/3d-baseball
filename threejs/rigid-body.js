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

const gauss = (x, mu, sigma) => Math.exp(-0.5 * ((x - mu) / sigma) ** 2)
const smoothstep = (x, lo, hi) => {
  const t = clamp((x - lo) / (hi - lo), 0, 1)
  return t * t * (3 - 2 * t)
}

// Sculpt the base MakeHuman mesh once at bind time toward Dr. Paul Richer's athletic male
// proportions (Pl. 108 / 74 / 75 / 76) and the target athletic base mesh:
// - Deeper thoracic ribcage, forward sternum/pecs, and slight S-curve
// - Fuller posterior glutes and lower gluteal shelf
// - Squarer, fuller lateral deltoids & lifted shoulder caps (less droopy slope)
// - Tapered waist with subtle iliac/oblique flare
// - Higher, fuller upper gastrocnemius calf with crisp Achilles taper
// - Slight hamstring curvature, popliteal hollow behind knee, fuller biceps/brachioradialis
// - Subtle +4.5% head scale toward Richer's 7.5 head-height canon
// Pure bind-time shaping: bones remain strictly rigid (1.00x, zero shear) during play.
function sculptCanonicalBody(pos, headPivot) {
  const v = new Vector3()
  for (let i = 0; i < pos.count; i++) {
    v.fromBufferAttribute(pos, i)
    let x = v.x
    let y = v.y
    let z = v.z
    const ax = Math.abs(x)

    // 1. Head: scale +8% around neck-head junction (hits Richer 7.5H canon).
    const headW = smoothstep(y, 1.505, 1.56)
    if (headW > 0) {
      const s = 1 + 0.08 * headW
      x = headPivot.x + (x - headPivot.x) * s
      y = headPivot.y + (y - headPivot.y) * s
      z = headPivot.z + (z - headPivot.z) * s
    }

    // 2. Neck base & trapezius: fuller athletic neck column flowing smoothly into shoulders.
    const neckW = gauss(y, 1.495, 0.030) * (1 - smoothstep(ax, 0.06, 0.11))
    if (neckW > 0) {
      x *= 1 + 0.07 * neckW
      z += 0.004 * neckW * (z >= 0 ? 1 : -1)
    }

    // 3. Shoulders & lateral deltoids: natural rounded deltoid caps wrapping onto upper arm.
    const deltZone = gauss(y, 1.385, 0.062) * smoothstep(ax, 0.13, 0.21) * (1 - smoothstep(ax, 0.30, 0.38))
    const trapLift = gauss(y, 1.445, 0.045) * smoothstep(ax, 0.08, 0.15) * (1 - smoothstep(ax, 0.23, 0.32))
    y += 0.003 * trapLift + 0.003 * deltZone
    x += Math.sign(x) * 0.017 * deltZone

    // 4. Chest / ribcage depth: broad, flat squared pectoral plane with crisp lower border.
    const chestBand = gauss(y, 1.30, 0.095) * (1 - smoothstep(ax, 0.19, 0.27))
    if (chestBand > 0) {
      const front = smoothstep(z, 0.01, 0.08)
      const back = smoothstep(-z, 0.00, 0.08)
      const pec = gauss(y, 1.268, 0.048) * smoothstep(ax, 0.015, 0.085) * (1 - smoothstep(ax, 0.165, 0.22))
      const flat = Math.min(1, Math.max(0, 1 - Math.abs(x) / 0.16))
      const underCut = smoothstep(y, 1.21, 1.255)
      z += (0.016 * front + 0.016 * pec * front * underCut * (0.7 + 0.3 * flat)) * chestBand
      z -= 0.014 * back * chestBand
      x *= 1 + 0.055 * chestBand
    }

    // 5. Waist V-taper: subtle straight athletic male oblique line (no hourglass pinch).
    const waistBand = gauss(y, 1.095, 0.068) * (1 - smoothstep(ax, 0.16, 0.23))
    if (waistBand > 0) {
      x *= 1 - 0.035 * waistBand
    }

    // 6. Subtle iliac crest + fuller, wider athletic glutes extending into hamstrings.
    const hipSide = gauss(y, 0.96, 0.055) * smoothstep(ax, 0.10, 0.16) * (1 - smoothstep(ax, 0.21, 0.26))
    x += Math.sign(x) * 0.004 * hipSide

    const gluteBand = gauss(y, 0.885, 0.095) * (1 - smoothstep(ax, 0.17, 0.24))
    if (gluteBand > 0) {
      const back = smoothstep(-z, -0.01, 0.08)
      z -= 0.027 * back * gluteBand
      x *= 1 + 0.082 * back * gluteBand
      y -= 0.007 * back * gauss(y, 0.832, 0.038)
    }

    // 7. Hamstrings, subtle vastus medialis & popliteal hollow behind knee.
    const thighBack = gauss(y, 0.67, 0.11) * (1 - smoothstep(ax, 0.20, 0.28)) * smoothstep(-z, 0.01, 0.07)
    z -= 0.015 * thighBack
    const quadFront = gauss(y, 0.64, 0.11) * (1 - smoothstep(ax, 0.20, 0.28)) * smoothstep(z, 0.02, 0.08)
    z += 0.009 * quadFront
    const kneeBack = gauss(y, 0.48, 0.042) * (1 - smoothstep(ax, 0.20, 0.28)) * smoothstep(-z, 0.01, 0.06)
    z += 0.012 * kneeBack
    // Subtle condyle/patellar definition at knee front.
    const kneeFront = gauss(y, 0.48, 0.032) * (1 - smoothstep(ax, 0.20, 0.28)) * smoothstep(z, 0.02, 0.07)
    z += 0.006 * kneeFront

    // 8. Calves (higher, fuller posterior gastrocnemius bulge + crisp Achilles taper).
    const calfHigh = gauss(y, 0.375, 0.082) * (1 - smoothstep(ax, 0.20, 0.28))
    if (calfHigh > 0) {
      const back = smoothstep(-z, 0.00, 0.05)
      z -= 0.024 * back * calfHigh
      x *= 1 + 0.055 * calfHigh
    }
    const ankleTaper = gauss(y, 0.155, 0.048) * (1 - smoothstep(ax, 0.20, 0.28))
    if (ankleTaper > 0) {
      const legCenterX = Math.sign(x) * 0.12
      x = legCenterX + (x - legCenterX) * (1 - 0.07 * ankleTaper)
    }

    // 9. Upper arm (biceps/triceps) & upper forearm (brachioradialis) fullness in A-pose.
    const armOut = smoothstep(ax, 0.22, 0.28)
    if (armOut > 0) {
      const bicep = gauss(y, 1.29, 0.068)
      const forearm = gauss(y, 1.13, 0.058)
      const armScale = 1 + 0.13 * bicep + 0.135 * forearm
      z *= armScale
    }

    pos.setXYZ(i, x, y, z)
  }
}

  pos.needsUpdate = true
  sculptCanonicalBody(pos, origWorld[nameToIndex.get('head')] ?? new Vector3(0, 1.54, 0.04))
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
