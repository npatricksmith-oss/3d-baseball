import { gripShapes } from './grips.js'
import { Euler, Matrix4 as M, Quaternion, Vector3 as V } from 'three'
import { across, forward } from './motion.js'

const up = new V(0, 0, 1)
const delta = (a, b) => new V().subVectors(b, a)

// The model looks down +Z with +Y up. The replay faces -X with +Z up.
// X on the left of the model becomes the negative side in replay space.
function facing(heading) {
  return new M().makeBasis(across(heading).negate(), up, forward(heading))
}

// Keep a second direction to control twist. Using the shortest rotation
// between the two long axes alone can spin a forearm through a half turn.
function basis(along, hint) {
  const x = along.clone().normalize()
  const z = new V().crossVectors(x, hint).normalize()
  return new M().makeBasis(x, new V().crossVectors(z, x), z)
}

function direction(frame, column) {
  return new V().setFromMatrixColumn(frame, column)
}

function limb(rest, key, end, pole) {
  const axis = delta(rest[key], rest[end])
  const bind = basis(axis, pole).transpose()
  return (start, finish, hint, scale) => {
    const reach = delta(start, finish)
    return basis(reach, hint)
      .scale(new V(reach.length() / axis.length(), scale, scale))
      .multiply(bind)
      .setPosition(start)
  }
}

// The grip runs diagonally from the little finger to the index.
const slant = 0.2485
function fingerCurl(chain, name, neutral, side, angles, tilt) {
  const transverse = direction(neutral, 0)
  const index = direction(neutral, 1)
  const palm = direction(neutral, 2).multiplyScalar(-side)
  const grip = index
    .clone()
    .multiplyScalar(Math.cos(tilt))
    .addScaledVector(transverse, Math.sin(tilt))
  transverse.multiplyScalar(Math.cos(tilt)).addScaledVector(index, -Math.sin(tilt))
  let previous = new Quaternion()
  return chain.map((_, i) => {
    const angle = angles[i],
      spread = angles[i + 3]
    const target = transverse
      .clone()
      .multiplyScalar(Math.cos(angle))
      .addScaledVector(palm, Math.sin(angle))
      .addScaledVector(grip, spread)
      .normalize()
    // Joint translations in this asset are in the neutral palm frame.
    const bind = chain[Math.min(i + 1, 2)].position.clone().normalize()
    const absolute =
      name === 'thumb'
        ? new Quaternion().setFromUnitVectors(bind, target)
        : new Quaternion().setFromRotationMatrix(
            basis(target, grip).multiply(basis(bind, index).transpose()),
          )
    const local = previous.invert().multiply(absolute)
    previous = absolute
    return local
  })
}

function looseHand({ elbow, hand, shoulder }) {
  return basis(delta(elbow, hand), delta(elbow, shoulder))
}

function fingers(bones, rest, side, suffix) {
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
      curl: fingerCurl(chain, name, neutral, side, bat, slant),
      pitch: fingerCurl(chain, name, neutral, side, ball, 0),
    }
  })
  const bind = neutral.transpose()
  return (arm, cuff) => {
    const { hand, release = 0, open = 0.35, ballGrip = 0 } = arm
    const start = arm.finishGrip ?? arm
    const { grip } = start
    const hold = grip ? 1 - release : 0
    let frame
    if (hold > 0) {
      // Place the metacarpals behind the recorded cylinder. A small
      // diagonal through the palm lets the short outside finger reach.
      const palm = start.radial.clone().applyAxisAngle(grip, -side * 0.417)
      frame = basis(palm, grip).multiply(new M().makeRotationZ(slant))
      if (arm.finishGrip) {
        // Unwind in forearm space from a single, fixed release frame.
        // Blending world orientations can change the shortest arc mid-step.
        const twist = looseHand(start).transpose().multiply(frame)
        const q = new Quaternion().setFromRotationMatrix(twist)
        frame = looseHand(arm).multiply(
          new M().makeRotationFromQuaternion(new Quaternion().slerp(q, hold)),
        )
      }
    } else {
      frame = looseHand(arm)
      if (arm.roll) frame.multiply(new M().makeRotationX(-side * arm.roll))
      if (arm.hinge) frame.multiply(new M().makeRotationY(-side * arm.hinge))
    }
    const axis = direction(frame, 0)
    const palm = direction(frame, 2).multiplyScalar(-side)
    const wrist =
      cuff ??
      hand
        .clone()
        .addScaledVector(axis, -0.088 - 0.00335 * hold - 0.02303 * ballGrip)
        .addScaledVector(
          palm,
          -(0.03922 * hold + 0.06089 * ballGrip + 0.038 * (1 - open) * (1 - hold - ballGrip)),
        )
        .addScaledVector(direction(frame, 1), -0.01489 * ballGrip)
    const amount = 0.73 - 0.78 * open
    for (const [i, { chain, curl, pitch }] of digits.entries()) {
      if (!i) {
        chain[0].quaternion.setFromAxisAngle(thumbAxis, -0.66 * amount)
        chain[1].quaternion.setFromAxisAngle(thumbAxis, -0.7 * amount)
        chain[2].quaternion.setFromAxisAngle(curlAxis, -side * 0.48 * amount)
      } else {
        chain[0].quaternion.setFromAxisAngle(curlAxis, side * amount * (0.98 + 0.05 * i))
        chain[1].quaternion.setFromAxisAngle(curlAxis, side * amount * 1.31)
        chain[2].quaternion.setFromAxisAngle(curlAxis, side * amount * 0.83)
      }
      if (ballGrip) chain.forEach((joint, j) => joint.quaternion.slerp(pitch[j], ballGrip))
      if (!i && arm.thumbLift)
        chain[0].quaternion.premultiply(
          new Quaternion().setFromAxisAngle(curlAxis, side * arm.thumbLift),
        )
      if (hold) chain.forEach((joint, j) => joint.quaternion.slerp(curl[j], hold))
    }
    return { wrist, matrix: frame.multiply(bind).setPosition(wrist) }
  }
}

function makeSide(bones, rest, pose, bodyWidth, side, far) {
  const s = side === -1 ? '_l' : '_r'
  const j = (name) => rest[name + s]
  const joint = (name, matrix) => (pose[name + s] = matrix)
  const segment = (name, end, hint) => limb(rest, name + s, end + s, hint)
  const left = new V(1, 0, 0)
  const thigh = segment('thigh', 'calf', left)
  const calf = segment('calf', 'foot', left)
  const shoulder = segment('clavicle', 'upperarm', new V(0, 1, 0))
  const plane = delta(j('upperarm'), j('lowerarm')).cross(delta(j('lowerarm'), j('hand')))
  const upper = segment('upperarm', 'lowerarm', plane)
  const lower = segment('lowerarm', 'hand', plane)
  const hand = fingers(bones, rest, side, s)
  return (leg, arm, torso, cap, cuff) => {
    const { hip, knee, ankle, toe, heel, bank } = leg
    const out = across(toe).negate()
    joint('thigh', thigh(hip, knee, out, bodyWidth * 0.86))
    joint('calf', calf(knee, ankle, out, bodyWidth * (far ? 0.98 : 0.54)))
    const shoe = new M().makeRotationFromEuler(new Euler(bank, -heel, -toe, 'ZYX'))
    joint('foot', shoe.multiply(facing(0)).setPosition(ankle))

    const pivot = delta(rest.neck_01, j('clavicle')).applyMatrix4(torso)
    joint('clavicle', shoulder(pivot, cap, direction(torso, 1), bodyWidth))
    const { wrist, matrix } = hand(arm, cuff)
    // Bind the elbow to the bend plane. Rolling the whole forearm with
    // the handle would twist the shared elbow vertices inside out.
    const pole = delta(arm.shoulder, arm.elbow).cross(delta(arm.elbow, arm.hand)).normalize()
    joint('upperarm', upper(cap, arm.elbow, pole, bodyWidth))
    joint('lowerarm', lower(arm.elbow, wrist, pole, bodyWidth * 1.08))
    joint('hand', matrix)
    return wrist
  }
}

export function retarget(skeleton, style, far) {
  const bones = {},
    rest = {},
    pose = {}
  skeleton.bones.forEach((bone, i) => {
    bones[bone.name] = bone
    // In this GLB the neutral joint axes are parallel and bind transforms
    // contain translation only. Capture them before the first seek.
    rest[bone.name] = new V().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
  })
  const sides = [-1, 1].map((side) => makeSide(bones, rest, pose, style.build, side, far))
  const trunk = limb(rest, 'pelvis', 'neck_01', new V(1, 0, 0))
  const neck = limb(rest, 'neck_01', 'head', new V(1, 0, 0))
  return (p, pivot, caps, cuffs) => {
    // Solve absolute frames first. The forearm and shin can change length
    // without passing nonuniform scale on to the hands, feet or equipment.
    pose.Root = facing(p.hips).setPosition(p.pelvis)
    pose.pelvis = facing(p.hips)
      .scale(new V(style.build, 1, style.build))
      .setPosition(p.pelvis)
    const torso = trunk(p.pelvis, p.neck, across(p.chest).negate(), style.build * 0.91)
    for (const key of ['spine_01', 'spine_02', 'spine_03']) {
      const center = delta(rest.pelvis, rest[key]).applyMatrix4(torso)
      pose[key] = torso.clone().setPosition(center)
    }
    torso.setPosition(p.neck)
    pose.neck_01 = neck(p.neck, pivot, across(p.head).negate(), Math.sqrt(style.build))
    pose.head = new M()
      .makeRotationFromEuler(new Euler(0, p.look, -p.head, 'ZYX'))
      .multiply(facing(0))
      .scale(new V(1.04 + (style.jaw - 1) * 0.25, 1.04, 1.04))
      .setPosition(pivot)
    const wrists = sides.map((move, i) => move(p.legs[i], p.arms[i], torso, caps[i], cuffs[i]))
    for (const [name, frame] of Object.entries(pose)) {
      const bone = bones[name]
      const parent = pose[bone.parent.name]
      bone.matrixAutoUpdate = false
      if (parent) bone.matrix.copy(parent).invert().multiply(frame)
      else bone.matrix.copy(frame)
      bone.matrixWorldNeedsUpdate = true
    }
    return wrists
  }
}
