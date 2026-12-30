import { basis, clamp } from './axes.js'
import { ballSeat, gripShapes } from './grips.js'
import { Euler, Matrix4 as M, Quaternion, Vector3 as V } from 'three'
import { across, forward } from './motion.js'
import { batFromHands, gripping, gripPoint, sharedReach } from './rigid-grip.js'
import { backCurve } from './spine.js'

const up = new V(0, 0, 1)
const delta = (a, b) => new V().subVectors(b, a)
const qFromM = (m) => new Quaternion().setFromRotationMatrix(m)

// Maximum clavicle rotation toward a far reach target (radians, bounded protraction/elevation).
const MAX_CLAVICLE_REACH = (18 * Math.PI) / 180
// Minimum bend margin to avoid singular straight-bone flipping.
const REACH_EPS = 1e-4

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

// Carry the bind-plane normal through the shortest swing from the adjacent
// bone. The elbow plane alone can roll almost half a turn near extension.
// Keep the blend unnormalized until basis() projects it onto the bend plane.
// The forearm guide weighs at most 1.6, so even at the shoulder its contribution
// (0.6 * 1.6) cannot cancel or reverse the unit reference.
function swingPole(reference, axis, pole, direction, guide) {
  const swing = new Quaternion().setFromUnitVectors(axis.clone().applyQuaternion(reference), direction.clone().normalize())
  const neutral = pole.clone().applyQuaternion(reference).applyQuaternion(swing)
  return neutral.addScaledVector(guide, 0.6)
}

// Analytical rigid two-bone IK (law of cosines). Always preserves exact L1 and L2.
// If target is out of reach, smoothly extends along the ray without stretching.
function solveTwoBone(origin, target, poleHint, L1, L2) {
  const toTarget = delta(origin, target)
  const rawDist = toTarget.length()
  const dir = rawDist > 1e-8 ? toTarget.divideScalar(rawDist) : new V(0, 0, -1)

  const maxReach = L1 + L2 - REACH_EPS
  const minReach = Math.abs(L1 - L2) + REACH_EPS
  const d = clamp(rawDist, minReach, maxReach)

  // Project pole hint orthogonal to dir so the bend stays in the intended plane.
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
  return {
    mid,
    end,
    dir,
    pole: bendDir,
    unreachableCm: Math.max(0, rawDist - maxReach) * 100,
  }
}

// Rotate a unit vector `from` toward `to` by at most `maxAngle` radians.
function rotateToward(from, to, maxAngle) {
  const a = from.clone().normalize()
  const b = to.clone().normalize()
  const dot = clamp(a.dot(b), -1, 1)
  const angle = Math.acos(dot)
  if (angle <= 1e-6 || maxAngle <= 1e-6) return a
  const frac = Math.min(1, maxAngle / angle)
  const q = new Quaternion().setFromUnitVectors(a, b)
  const limited = new Quaternion().slerp(q, frac)
  return a.applyQuaternion(limited).normalize()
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

// Rigid, rotation-only forward-kinematics + Stage 2 analytical 2-bone contact IK retargeter
// for individualized player model 2 skeletons (53 bones, D28).
// - Reads each player's own immutable local rest offsets & bone lengths from the cloned skeleton.
// - Applies the single fixed uniform player scale (`stature`) once on the parent `model` Group
//   (keeping `rig.scale.x = mirror` separate so nothing is double-scaled).
// - Only `Root` translates (so `pelvis` lands on `pose.pelvis`); every non-root bone keeps its
//   immutable bind local position, unit local scale (1, 1, 1), and zero shear.
// - Stage 2 contact IK uses each player's exact immutable bone lengths (bounded clavicle rotation
//   + 2-bone law-of-cosines arm/leg IK). Unreachable targets extend rigidly and are reported in cm.
// - Returns actual FK hand/foot/palm positions so the body drives cleats, mitt, bat, and held ball.
export function rigidRetarget(skeleton, style) {
  const bones = {}
  const rest = {}
  const localRest = {}
  skeleton.bones.forEach((bone, i) => {
    bones[bone.name] = bone
    rest[bone.name] = new V().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
    localRest[bone.name] = bone.position.clone()
    bone.matrixAutoUpdate = true
    bone.scale.set(1, 1, 1)
  })

  const stature = style.stature || 1
  const invStature = 1 / stature
  const trunkAxis = delta(rest.pelvis, rest.neck_01)
  const trunkLen = trunkAxis.length()
  const trunkBind = basis(trunkAxis, new V(1, 0, 0)).transpose()
  // True spine u-parameters computed directly from this player's own bind skeleton.
  const spineLinks = ['spine_01', 'spine_02', 'spine_03'].map((name) => [
    name,
    clamp(delta(rest.pelvis, rest[name]).dot(trunkAxis) / (trunkLen * trunkLen), 0, 1),
  ])
  const pelvisOffset = localRest.pelvis.clone()

  // Precompute per-side rest axes, bind frames, and immutable segment lengths (model space).
  const sides = [-1, 1].map((side) => {
    const s = side === -1 ? '_l' : '_r'
    const j = (name) => rest[name + s]
    const armPlane = delta(j('upperarm'), j('lowerarm')).cross(delta(j('lowerarm'), j('hand')))
    return {
      s,
      side,
      thighLen: localRest['calf' + s].length(),
      calfLen: localRest['foot' + s].length(),
      clavLen: localRest['upperarm' + s].length(),
      upperLen: localRest['lowerarm' + s].length(),
      lowerLen: localRest['hand' + s].length(),
      thighBind: basis(delta(j('thigh'), j('calf')), new V(1, 0, 0)).transpose(),
      calfBind: basis(delta(j('calf'), j('foot')), new V(1, 0, 0)).transpose(),
      clavBind: basis(delta(j('clavicle'), j('upperarm')), new V(0, 1, 0)).transpose(),
      upperAxis: localRest['lowerarm' + s].clone().normalize(),
      lowerAxis: localRest['hand' + s].clone().normalize(),
      pole: armPlane.normalize(),
      upperBind: basis(delta(j('upperarm'), j('lowerarm')), armPlane).transpose(),
      lowerBind: basis(delta(j('lowerarm'), j('hand')), armPlane).transpose(),
      fingers: makeFingers(bones, rest, side, s),
    }
  })

  // Track FK positions & orientations in unscaled model space (multiply by stature for rig metres).
  const wPos = {}
  const wQuat = {}

  function setRoot(pelvisWorld, worldQuat) {
    const root = bones.Root
    const rotatedPelvis = pelvisOffset.clone().applyQuaternion(worldQuat)
    root.quaternion.copy(worldQuat).normalize()
    root.position.copy(pelvisWorld).multiplyScalar(invStature).sub(rotatedPelvis)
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

  function childOrigin(parentName, childName) {
    return wPos[parentName].clone().add(localRest[childName].clone().applyQuaternion(wQuat[parentName]))
  }

  function toRigSpace(name) {
    return wPos[name].clone().multiplyScalar(stature)
  }

  const scratchDir = new V()
  const scratchPole = new V()

  return (p, _pivot, caps, cuffs, hips, gloveArm = -1) => {
    // 1. Root & pelvis (pure rotation; only Root translates so pelvis meets pose.pelvis).
    const rootQ = qFromM(facing(p.hips))
    setRoot(p.pelvis, rootQ)

    const [behind, right, top] = [0, 1, 2].map((i) => direction(new M().makeRotationFromQuaternion(hips), i))
    const pelvisQ = qFromM(new M().makeBasis(right.negate(), top, behind.negate()))
    setBone('pelvis', pelvisQ)

    // 2. Spine guided by backCurve tangents at this player's true bind u-positions (zero stretch).
    const curve = backCurve(p, p.pelvis, hips)
    for (const [name, u] of spineLinks) {
      const place = curve(u)
      setBone(name, qFromM(basis(place.up, place.right.clone().negate()).multiply(trunkBind)))
    }
    const torsoTop = curve(1)
    const torsoUp = torsoTop.up.clone()

    // Share the head turn with the actual upper spine. The helmet pivot is a
    // point on the skull, so aiming the neck at it can kink the jaw in a lean.
    const headQ = qFromM(new M().makeRotationFromEuler(new Euler(p.tip ?? 0, p.look, -p.head, 'ZYX')).multiply(facing(0)))
    setBone('neck_01', wQuat.spine_03.clone().slerp(headQ, 0.3))
    setBone('head', headQ)

    // 4. Both legs & both arms via strict rigid FK + Stage 2 analytical 2-bone contact IK.
    const wrists = []
    const ankles = []
    const hands = []
    const armUnreachableCm = [0, 0]
    const legUnreachableCm = [0, 0]
    let heldBall = null

    // Establish both shoulder sockets before solving a two-handed grip.
    const targets = sides.map((limb, i) => {
      const { s } = limb
      // Clavicle: aim toward shoulder cap, then rotate boundedly toward wrist when arm nears full reach.
      const clavOrigin = childOrigin('spine_03', 'clavicle' + s)
      const capTarget = caps[i].clone().multiplyScalar(invStature)
      const wristTarget = cuffs[i].clone().multiplyScalar(invStature)
      const baseClavDir = capTarget.clone().sub(clavOrigin)
      if (baseClavDir.lengthSq() < 1e-10) baseClavDir.copy(torsoUp)
      else baseClavDir.normalize()
      const estShoulder = clavOrigin.clone().addScaledVector(baseClavDir, limb.clavLen)
      const needReach = wristTarget.distanceTo(estShoulder) - (limb.upperLen + limb.lowerLen)
      const clavDir = needReach > -0.02
        ? rotateToward(baseClavDir, wristTarget.clone().sub(clavOrigin), MAX_CLAVICLE_REACH * clamp((needReach + 0.02) / 0.10, 0, 1))
        : baseClavDir
      setBone('clavicle' + s, qFromM(basis(clavDir, torsoUp).multiply(limb.clavBind)))

      // Arm: 2-bone rigid IK from actual FK shoulder socket to wrist target using exact immutable lengths.
      const shoulderActual = childOrigin('clavicle' + s, 'upperarm' + s)
      return { shoulderActual, wristTarget }
    })
    if (p.arms.every(gripping)) {
      const shift = sharedReach(
        targets.map(({ shoulderActual, wristTarget }) => delta(wristTarget, shoulderActual)),
        sides.map(limb => limb.upperLen + limb.lowerLen - REACH_EPS),
      )
      for (const target of targets) target.wristTarget.add(shift)
    }

    for (const [i, limb] of sides.entries()) {
      const { s, side } = limb
      const leg = p.legs[i]
      const arm = p.arms[i]
      const out = (leg.side ?? across(leg.toe)).clone().negate()

      // Leg: 2-bone rigid IK from actual FK hip socket to ankle target using exact immutable lengths.
      const hipOrigin = childOrigin('pelvis', 'thigh' + s)
      const ankleTarget = leg.ankle.clone().multiplyScalar(invStature)
      const kneeHint = leg.knee.clone().multiplyScalar(invStature).sub(hipOrigin)
      const legIK = solveTwoBone(hipOrigin, ankleTarget, kneeHint, limb.thighLen, limb.calfLen)

      scratchDir.copy(legIK.mid).sub(hipOrigin)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('thigh' + s, qFromM(basis(scratchDir, out).multiply(limb.thighBind)))

      const kneeActual = childOrigin('thigh' + s, 'calf' + s)
      scratchDir.copy(legIK.end).sub(kneeActual)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('calf' + s, qFromM(basis(scratchDir, out).multiply(limb.calfBind)))

      setBone(
        'foot' + s,
        qFromM(new M().makeRotationFromEuler(new Euler(leg.bank, -leg.heel, -leg.toe, 'ZYX')).multiply(facing(0))),
      )
      ankles.push(toRigSpace('foot' + s))
      legUnreachableCm[i] = ankles[i].distanceTo(leg.ankle) * 100

      const { shoulderActual, wristTarget } = targets[i]
      const elbowHint = arm.elbow.clone().multiplyScalar(invStature).sub(shoulderActual)
      const armIK = solveTwoBone(shoulderActual, wristTarget, elbowHint, limb.upperLen, limb.lowerLen)

      scratchPole.copy(armIK.mid).sub(shoulderActual).cross(armIK.end.clone().sub(armIK.mid))
      if (scratchPole.lengthSq() < 1e-10) scratchPole.copy(torsoTop.right)
      else scratchPole.normalize()

      scratchDir.copy(armIK.mid).sub(shoulderActual)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      // Orient the skin from both ends of the chain. Roll about the solved
      // axes leaves the elbow, wrist and palm contact point unchanged.
      const handQ = limb.fingers(arm)
      const fore = armIK.end.clone().sub(armIK.mid)
      const lowerPole = swingPole(handQ, limb.lowerAxis, limb.pole, fore, scratchPole)
      const upperPole = swingPole(wQuat['clavicle' + s], limb.upperAxis, limb.pole, scratchDir, lowerPole)
      setBone('upperarm' + s, qFromM(basis(scratchDir, upperPole).multiply(limb.upperBind)))

      const elbowActual = childOrigin('upperarm' + s, 'lowerarm' + s)
      scratchDir.copy(armIK.end).sub(elbowActual)
      if (scratchDir.lengthSq() < 1e-10) scratchDir.set(0, 0, -1)
      setBone('lowerarm' + s, qFromM(basis(scratchDir, lowerPole).multiply(limb.lowerBind)))

      // Hand & fingers (pure rotations).
      setBone('hand' + s, handQ)
      const wristPos = toRigSpace('hand' + s)
      wrists.push(wristPos)
      armUnreachableCm[i] = wristPos.distanceTo(cuffs[i]) * 100
      if (gripping(arm)) {
        hands.push(gripPoint(arm, side, wristPos))
        continue
      }

      // Compute the body-driven hand anchor (mitt pocket / palm centre / held-ball seat)
      // directly from the actual FK wrist bone + palm frame so the body drives equipment (D28).
      const offset = gloveArm === i
        ? new V(0.068, 0, -side * 0.076)
        : new V(
            0.088 + ballSeat.forward * (arm.ballGrip ?? 0),
            ballSeat.side * (arm.ballGrip ?? 0),
            -side * (ballSeat.depth * (arm.ballGrip ?? 0) + 0.038 * (1 - (arm.open ?? 0.35)) * (1 - (arm.ballGrip ?? 0))),
          )
      offset.applyMatrix4(arm.palm)
      const handAnchor = wristPos.clone().add(offset)
      hands.push(handAnchor)

      // If this hand holds the ball, the held ball rides directly with the FK hand.
      if (p.heldBall && gloveArm !== i) {
        heldBall = handAnchor.clone()
      }
    }

    return {
      wrists,
      ankles,
      hands,
      heldBall,
      heldBat: batFromHands(p.arms, hands, p.mirror),
      residuals: { armUnreachableCm, legUnreachableCm },
    }
  }
}
