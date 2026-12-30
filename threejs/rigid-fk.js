import { basis } from './axes.js'
import { gripShapes } from './grips.js'
import { Euler, Matrix4 as M, Quaternion, Vector3 as V } from 'three'
import { across, forward } from './motion.js'
import { backCurve } from './spine.js'

const up = new V(0, 0, 1)
const delta = (a, b) => new V().subVectors(b, a)
const qFromM = (m) => new Quaternion().setFromRotationMatrix(m)

// The model looks down +Z with +Y up. The replay faces -X with +Z up.
function facing(heading) {
  return new M().makeBasis(across(heading).negate(), up, forward(heading))
}

function direction(frame, column) {
  return new V().setFromMatrixColumn(frame, column)
}

// Compute the pure SO(3) world rotation that maps the bind-pose (restAxis, restPole)
// frame onto (targetAxis, targetPole). No scale, no shear.
function aimQuat(restAxis, restPole, targetAxis, targetPole) {
  const bindT = basis(restAxis, restPole).transpose()
  return qFromM(basis(targetAxis, targetPole).multiply(bindT))
}

function fingerCurl(chain, name, neutral, side, angles) {
  const transverse = direction(neutral, 0)
  const index = direction(neutral, 1)
  const palm = direction(neutral, 2).multiplyScalar(-side)
  let previous = new Quaternion()
  return chain.map((_, i) => {
    const angle = angles[i],
      spread = angles[i + 3]
    const target = transverse
      .clone()
      .multiplyScalar(Math.cos(angle))
      .addScaledVector(palm, Math.sin(angle))
      .addScaledVector(index, spread)
      .normalize()
    const bind = chain[Math.min(i + 1, 2)].position.clone().normalize()
    const absolute =
      name === 'thumb'
        ? new Quaternion().setFromUnitVectors(bind, target)
        : aimQuat(bind, index, target, index)
    const local = previous.invert().multiply(absolute)
    previous = absolute
    return local
  })
}

function handleCurl(chain, name, neutral, side, angles) {
  const [along, index, back] = [0, 1, 2].map((i) => direction(neutral, i))
  const palm = back.multiplyScalar(-side)
  const towards = (lean, rise) =>
    along.clone().multiplyScalar(Math.cos(lean)).addScaledVector(index, Math.sin(lean))
      .multiplyScalar(Math.cos(rise)).addScaledVector(palm, Math.sin(rise))
  const bind = (i) => chain[Math.min(i + 1, 2)].position.clone().normalize()
  let absolute
  if (name === 'thumb') {
    absolute = [0, 1, 2].map((i) => new Quaternion().setFromUnitVectors(bind(i), towards(angles[2 * i], angles[2 * i + 1])))
  } else {
    const [lean, twist, knuckle, middle, last] = angles
    const first = towards(lean, knuckle)
    const flat = towards(lean + Math.PI / 2, 0)
    const hinge = flat.clone().applyAxisAngle(first, -side * twist)
    const bend = (x) => first.clone().applyAxisAngle(hinge, side * x)
    absolute = [[first, flat], [bend(middle), hinge], [bend(middle + last), hinge]].map(([target, pole], i) =>
      aimQuat(bind(i), index, target, pole))
  }
  return absolute.map((q, i) => (i ? absolute[i - 1].clone().invert().multiply(q) : q))
}

function makeFingers(bones, rest, side, suffix) {
  const joint = (name) => rest[name + suffix]
  const along = delta(joint('hand'), joint('middle_01'))
  const acrossPalm = delta(joint('pinky_01'), joint('index_01'))
  const neutral = basis(along, acrossPalm)
  const curlAxis = direction(neutral, 1)
  const thumbAxis = direction(neutral, 2)
  const digits = gripShapes.map(({ name, bat, ball }) => {
    const chain = [1, 2, 3].map((i) => bones[name + '_0' + i + suffix])
    return {
      chain,
      curl: handleCurl(chain, name, neutral, side, bat[0]),
      slid: handleCurl(chain, name, neutral, side, bat[1]),
      pitch: fingerCurl(chain, name, neutral, side, ball),
    }
  })
  const bindT = neutral.transpose()
  return (arm) => {
    const { release = 0, open = 0.35, ballGrip = 0, fingers: digitPose = null } = arm
    const hold = arm.grip || arm.finishGrip ? 1 - (arm.empty ?? release) : 0
    const { fist = 0 } = arm
    const slide = arm.slide ?? arm.finishGrip?.slide ?? 0
    const baseAmount = 0.73 - 0.78 * open + 0.3 * fist
    for (const [i, { chain, curl, slid, pitch }] of digits.entries()) {
      const d = digitPose?.[i]
      const dFist = d ? d.fist : fist
      const amount = d ? 0.73 - 0.78 * d.open + 0.3 * dFist : baseAmount
      if (!i) {
        chain[0].quaternion.setFromAxisAngle(thumbAxis, -0.66 * amount)
        chain[1].quaternion.setFromAxisAngle(thumbAxis, -0.7 * amount)
        chain[2].quaternion.setFromAxisAngle(curlAxis, -side * 0.48 * amount)
        if (dFist) chain[0].quaternion.premultiply(new Quaternion().setFromAxisAngle(curlAxis, -side * 0.75 * dFist))
      } else {
        chain[0].quaternion.setFromAxisAngle(curlAxis, side * amount * (0.98 + 0.05 * i))
        chain[1].quaternion.setFromAxisAngle(curlAxis, side * amount * 1.31)
        chain[2].quaternion.setFromAxisAngle(curlAxis, side * amount * 0.83)
        if (d?.splay)
          chain[0].quaternion.multiply(new Quaternion().setFromAxisAngle(thumbAxis, d.splay))
      }
      if (ballGrip) chain.forEach((joint, j) => joint.quaternion.slerp(pitch[j], ballGrip))
      if (!i && arm.thumbLift)
        chain[0].quaternion.premultiply(
          new Quaternion().setFromAxisAngle(curlAxis, side * arm.thumbLift),
        )
      if (hold) chain.forEach((joint, j) =>
        joint.quaternion.slerp(slide ? curl[j].clone().slerp(slid[j], slide) : curl[j], hold))
      // Rigid skeleton: keep finger joint scale locked at (1, 1, 1).
      chain[0].scale.set(1, 1, 1)
    }
    return qFromM(arm.palm.clone().multiply(bindT))
  }
}

// Rigid, rotation-only forward-kinematics retargeter for model 2's 53-bone skeleton.
// - Reads immutable bind local offsets directly from the cloned GLB bones.
// - Applies the single uniform player scale (`stature`) once on the parent `model` Group
//   (keeping `rig.scale.x = mirror` separate so nothing is double-scaled).
// - Only the Root bone translates (so pelvis meets pose.pelvis); every non-root bone
//   keeps its immutable bind local position, unit local scale (1, 1, 1), and zero shear.
// - Old pose coordinates guide bone orientations only — never written to non-root positions.
export function rigidRetarget(skeleton, style) {
  const bones = {}
  const rest = {}
  const localRest = {}
  skeleton.bones.forEach((bone, i) => {
    bones[bone.name] = bone
    rest[bone.name] = new V().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
    localRest[bone.name] = bone.position.clone()
    // Ensure Three.js composes clean TRS matrices from immutable position, quaternion, unit scale.
    bone.matrixAutoUpdate = true
    bone.scale.set(1, 1, 1)
  })

  const stature = style.stature || 1
  const trunkAxis = delta(rest.pelvis, rest.neck_01)
  const trunkBind = basis(trunkAxis, new V(1, 0, 0)).transpose()
  const spineLinks = [
    ['spine_01', 0.16],
    ['spine_02', 0.28],
    ['spine_03', 0.40],
  ]
  const neckAxis = delta(rest.neck_01, rest.head)
  const neckBind = basis(neckAxis, new V(1, 0, 0)).transpose()
  const pelvisOffset = localRest.pelvis.clone()

  // Precompute rest axes and bind frames for both limbs.
  const sides = [-1, 1].map((side) => {
    const s = side === -1 ? '_l' : '_r'
    const j = (name) => rest[name + s]
    const armPlane = delta(j('upperarm'), j('lowerarm')).cross(delta(j('lowerarm'), j('hand')))
    return {
      s,
      side,
      thighBind: basis(delta(j('thigh'), j('calf')), new V(1, 0, 0)).transpose(),
      calfBind: basis(delta(j('calf'), j('foot')), new V(1, 0, 0)).transpose(),
      clavBind: basis(delta(j('clavicle'), j('upperarm')), new V(0, 1, 0)).transpose(),
      upperBind: basis(delta(j('upperarm'), j('lowerarm')), armPlane).transpose(),
      lowerBind: basis(delta(j('lowerarm'), j('hand')), armPlane).transpose(),
      fingers: makeFingers(bones, rest, side, s),
    }
  })

  // Track FK positions & orientations in unscaled model space (multiply by stature to get rig-local metres).
  const wPos = {}
  const wQuat = {}

  function setRoot(pelvisWorld, worldQuat) {
    const root = bones.Root
    const rotatedPelvis = pelvisOffset.clone().applyQuaternion(worldQuat)
    root.quaternion.copy(worldQuat).normalize()
    root.position.copy(pelvisWorld).divideScalar(stature).sub(rotatedPelvis)
    wPos.Root = root.position.clone()
    wQuat.Root = root.quaternion.clone()
  }

  function setBone(name, worldQuat) {
    const bone = bones[name]
    const parentName = bone.parent.name
    const pq = wQuat[parentName]
    const q = worldQuat.clone().normalize()
    bone.quaternion.copy(pq).invert().multiply(q).normalize()
    // Re-lock immutable bind offset and unit scale (defensive against any external mutation).
    bone.position.copy(localRest[name])
    bone.scale.set(1, 1, 1)
    wQuat[name] = pq.clone().multiply(bone.quaternion).normalize()
    wPos[name] = wPos[parentName].clone().add(localRest[name].clone().applyQuaternion(pq))
  }

  function toRigSpace(name) {
    return wPos[name].clone().multiplyScalar(stature)
  }

  const invStature = 1 / stature
  const scratchDir = new V()

  return (p, pivot, caps, cuffs, hips) => {
    // 1. Root & pelvis (pure rotation, root translates so pelvis hits p.pelvis).
    const rootQ = qFromM(facing(p.hips))
    setRoot(p.pelvis, rootQ)

    const [behind, right, top] = [0, 1, 2].map((i) => direction(new M().makeRotationFromQuaternion(hips), i))
    const pelvisQ = qFromM(new M().makeBasis(right.negate(), top, behind.negate()))
    setBone('pelvis', pelvisQ)

    // 2. Spine guided by backCurve tangents (pure rotations, zero stretch).
    const curve = backCurve(p, p.pelvis, hips)
    for (const [name, u] of spineLinks) {
      const place = curve(u)
      const q = qFromM(basis(place.up, place.right.clone().negate()).multiply(trunkBind))
      setBone(name, q)
    }
    const torsoTop = curve(1)
    const torsoUp = torsoTop.right.clone()

    // 3. Neck & head (pure rotations from actual FK neck_01 position).
    const neckPos = wPos.spine_03.clone().add(localRest.neck_01.clone().applyQuaternion(wQuat.spine_03))
    scratchDir.copy(pivot).multiplyScalar(invStature).sub(neckPos)
    if (scratchDir.lengthSq() < 1e-10) scratchDir.copy(torsoTop.up)
    const neckQ = qFromM(basis(scratchDir, across(p.head).negate()).multiply(neckBind))
    setBone('neck_01', neckQ)

    const headQ = qFromM(
      new M().makeRotationFromEuler(new Euler(p.tip ?? 0, p.look, -p.head, 'ZYX')).multiply(facing(0)),
    )
    setBone('head', headQ)

    // 4. Both legs & both arms via strict FK from actual parent joint positions.
    const wrists = []
    for (const [i, limb] of sides.entries()) {
      const { s } = limb
      const leg = p.legs[i]
      const arm = p.arms[i]
      const out = (leg.side ?? across(leg.toe)).clone().negate()

      // Thigh -> knee
      const thighStart = wPos.pelvis.clone().add(localRest['thigh' + s].clone().applyQuaternion(wQuat.pelvis))
      scratchDir.copy(leg.knee).multiplyScalar(invStature).sub(thighStart)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('thigh' + s, qFromM(basis(scratchDir, out).multiply(limb.thighBind)))

      // Calf -> ankle
      const calfStart = wPos['thigh' + s].clone().add(localRest['calf' + s].clone().applyQuaternion(wQuat['thigh' + s]))
      scratchDir.copy(leg.ankle).multiplyScalar(invStature).sub(calfStart)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('calf' + s, qFromM(basis(scratchDir, out).multiply(limb.calfBind)))

      // Foot orientation
      const footQ = qFromM(new M().makeRotationFromEuler(new Euler(leg.bank, -leg.heel, -leg.toe, 'ZYX')).multiply(facing(0)))
      setBone('foot' + s, footQ)

      // Clavicle -> shoulder cap
      const clavStart = wPos.spine_03.clone().add(localRest['clavicle' + s].clone().applyQuaternion(wQuat.spine_03))
      scratchDir.copy(caps[i]).multiplyScalar(invStature).sub(clavStart)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.copy(torsoUp)
      setBone('clavicle' + s, qFromM(basis(scratchDir, torsoUp).multiply(limb.clavBind)))

      // Upper arm -> elbow
      const upperStart = wPos['clavicle' + s].clone().add(localRest['upperarm' + s].clone().applyQuaternion(wQuat['clavicle' + s]))
      scratchDir.copy(arm.elbow).multiplyScalar(invStature).sub(upperStart)
      const capToElbow = delta(caps[i], arm.elbow)
      const elbowToCuff = delta(arm.elbow, cuffs[i])
      const pole = capToElbow.cross(elbowToCuff)
      if (pole.lengthSq() < 1e-10) pole.copy(torsoTop.right)
      else pole.normalize()
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('upperarm' + s, qFromM(basis(scratchDir, pole).multiply(limb.upperBind)))

      // Lower arm -> cuff
      const lowerStart = wPos['upperarm' + s].clone().add(localRest['lowerarm' + s].clone().applyQuaternion(wQuat['upperarm' + s]))
      scratchDir.copy(cuffs[i]).multiplyScalar(invStature).sub(lowerStart)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('lowerarm' + s, qFromM(basis(scratchDir, pole).multiply(limb.lowerBind)))

      // Hand & fingers (pure rotations)
      const handQ = limb.fingers(arm)
      setBone('hand' + s, handQ)
      wrists.push(toRigSpace('hand' + s))
    }

    return {
      wrists,
      ankles: [toRigSpace('foot_l'), toRigSpace('foot_r')],
      hands: [toRigSpace('hand_l'), toRigSpace('hand_r')],
    }
  }
}
