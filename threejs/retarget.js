import { basis } from './axes.js'
import { GLOVED, gripShapes } from './grips.js'
import { Euler, Matrix4 as M, Quaternion, Vector3 as V } from 'three'
import { across, forward } from './motion.js'
import { backCurve, chestTop } from './spine.js'

const up = new V(0, 0, 1)
const delta = (a, b) => new V().subVectors(b, a)

// The model looks down +Z with +Y up. The replay faces -X with +Z up.
// X on the left of the model becomes the negative side in replay space.
function facing(heading) {
  return new M().makeBasis(across(heading).negate(), up, forward(heading))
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

// The fingers round a ball.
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
    // Joint translations in this asset are in the neutral palm frame.
    const bind = chain[Math.min(i + 1, 2)].position.clone().normalize()
    const absolute =
      name === 'thumb'
        ? new Quaternion().setFromUnitVectors(bind, target)
        : new Quaternion().setFromRotationMatrix(
            basis(target, index).multiply(basis(bind, index).transpose()),
          )
    const local = previous.invert().multiply(absolute)
    previous = absolute
    return local
  })
}

// The same for a hand round the bat, from the bends of the joints. A finger
// leans and turns a little at its knuckle; its other joints are hinges.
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
    // Bending turns the finger about its hinge, towards the palm.
    const bend = (x) => first.clone().applyAxisAngle(hinge, side * x)
    absolute = [[first, flat], [bend(middle), hinge], [bend(middle + last), hinge]].map(([target, pole], i) =>
      new Quaternion().setFromRotationMatrix(basis(target, pole).multiply(basis(bind(i), index).transpose())))
  }
  return absolute.map((q, i) => (i ? absolute[i - 1].clone().invert().multiply(q) : q))
}

function fingers(bones, rest, side, suffix, bare) {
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
  const bind = neutral.transpose()
  return (arm, cuff) => {
    const { release = 0, open = 0.35, ballGrip = 0, fingers: digitPose = null } = arm
    const hold = arm.grip || arm.finishGrip ? 1 - (arm.empty ?? release) : 0
    // A fist closes further than a relaxed hand and folds the thumb under.
    const { fist = 0 } = arm
    // Fingers that let go open from where they were on the handle.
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
      chain[0].scale.setScalar(bare ? 1 : 1 + (GLOVED[i ? 1 : 0] - 1) * hold)
    }
    return arm.palm.clone().multiply(bind).setPosition(cuff)
  }
}

// How thick the neck is drawn, for each 1 of the base model. The base of the usual man's neck
// is then 44 cm round, as in ANSUR II. It was 40, the girth of a neck at its thinnest place,
// and the neck stood as a post in the collar.
const NECK = 1.15

// How thick the upper arm is drawn, for each 1 of the base model. The usual man then has an
// arm of 34 cm round at the middle (ANSUR II: 37 with the muscle tight). The sleeve is 45.
const UPPER_ARM = 1.1
// The same for the forearm at the elbow. It was 1.08.
const FOREARM = 1.14
// A big man's arms and neck are thicker than the usual man's by half as much as his frame is.
// With the whole of it his shoulders and arms were balloons and his head looked small.
const bigMan = (scale, usual) => scale <= usual ? scale : usual + 0.5 * (scale - usual)

// The review body keeps the original mesh widths. Only segment lengths
// follow the recorded player's joints, so hands and feet still meet the play.
function widths(style, far) {
  if (style.baseBody) return {
    thigh: 1, calf: 1, shoulder: 1, upper: 1, lower: 1, seat: 1, trunk: 1,
    waist: 1, chest: 1, depth: 1, neck: 1, head: new V(1, 1, 1),
  }
  const { build, body } = style
  // The close uniform hides a thinner lining. The distant mesh is the uniform.
  const lining = far ? (style.umpire ? 0.86 : 0.93) : 0.52
  return {
    thigh: build * lining * body.thigh,
    calf: build * (far ? 0.98 * body.calf : 0.54),
    shoulder: build * 0.77,
    upper: bigMan(build * body.arm * UPPER_ARM, 1.08),
    lower: bigMan(build * FOREARM * Math.sqrt(body.arm), 1.15),
    seat: build * body.hips * (far ? 1 : 0.5),
    trunk: build * 0.91,
    waist: body.waist, chest: body.chest, depth: body.depth,
    neck: bigMan(NECK * Math.sqrt(build) * body.neck, 1.12),
    head: new V(1.04 + (style.jaw - 1) * 0.25, 1.04, 1.04),
  }
}

function makeSide(bones, rest, pose, size, side, bare) {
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
  const hand = fingers(bones, rest, side, s, bare)
  return (leg, arm, torso, cap, cuff) => {
    const { hip, knee, ankle, toe, heel, bank } = leg
    const out = (leg.side ?? across(toe)).clone().negate()
    joint('thigh', thigh(hip, knee, out, size.thigh))
    joint('calf', calf(knee, ankle, out, size.calf))
    const shoe = new M().makeRotationFromEuler(new Euler(bank, -heel, -toe, 'ZYX'))
    joint('foot', shoe.multiply(facing(0)).setPosition(ankle))

    const pivot = delta(rest.neck_01, j('clavicle')).applyMatrix4(torso)
    // Keep the shirt lining inside the fitted sleeve when the arm lifts.
    joint('clavicle', shoulder(pivot, cap, direction(torso, 1), size.shoulder))
    const matrix = hand(arm, cuff)
    // Bind the elbow to the bend plane. Rolling the whole forearm with
    // the handle would twist the shared elbow vertices inside out.
    const pole = delta(cap, arm.elbow).cross(delta(arm.elbow, cuff)).normalize()
    // Leave room for the turn of the biceps under the cuff. At
    // distance the upper arm is itself the visible sleeve.
    joint('upperarm', upper(cap, arm.elbow, pole, size.upper))
    joint('lowerarm', lower(arm.elbow, cuff, pole, size.lower))
    joint('hand', matrix)
    return cuff
  }
}

// A second neck bone, which athlete.js adds to the near body. It has the neck bone's place,
// but the line of the neck of a man who stands and looks ahead, measured in the frame of the
// top of his back (along it, and across it to the front). The skin of the neck below the top
// of the collar goes with this bone. With one bone from the collar to the head, a man who
// leaned forward and looked up turned his whole neck about its base, and the back of the neck
// came out through the back of his collar (MOTION-REFERENCES.md, "Neck in the collar").
export const NECK_BASE = 'neck_00'
const NECK_LINE = [0.962, -0.2728]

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
  const size = widths(style, far)
  const sides = [-1, 1].map((side) => makeSide(bones, rest, pose, size, side, style.baseBody))
  const { seat, waist, chest, depth } = size
  const trunk = delta(rest.pelvis, rest.neck_01)
  const long = trunk.length()
  const spine = [
    ['spine_01', new V(waist, 1, waist)],
    ['spine_02', new V((waist + chest) / 2, 1, (waist + depth) / 2)],
    ['spine_03', new V(chest, 1, depth)],
  ].map(([key, shape]) => {
    // Where the joint is on the line of the back, and how far beside it.
    const offset = delta(rest.pelvis, rest[key])
    const up = offset.dot(trunk) / long
    return [key, up / long, offset.addScaledVector(trunk, -up / long), shape]
  })
  // The model's own line of the back leans a little; its joints do not.
  const upright = basis(trunk, new V(1, 0, 0)).transpose()
  const width = size.trunk
  // The model's frame at a place on the back, without the shape of the joint.
  function frameOf({ up, right, stretch }) {
    return basis(up, right.clone().negate())
      .scale(new V(stretch / long, width, width))
      .multiply(upright)
  }
  const neck = limb(rest, 'neck_01', 'head', new V(1, 0, 0))
  return (p, pivot, caps, cuffs, hips) => {
    // Solve absolute frames first. The forearm and shin can change length
    // without passing nonuniform scale on to the hands, feet or equipment.
    pose.Root = facing(p.hips).setPosition(p.pelvis)
    // The pelvis's own frame has X at his back and Z up.
    const [behind, right, top] = [0, 1, 2].map((i) => direction(new M().makeRotationFromQuaternion(hips), i))
    pose.pelvis = new M().makeBasis(right.negate(), top, behind.negate())
      .scale(new V(seat, 1, seat))
      .setPosition(p.pelvis)
    const curve = backCurve(p, p.pelvis, hips)
    for (const [key, u, beside, shape] of spine) {
      const place = curve(u)
      const frame = frameOf(place)
      const centre = beside.clone().applyMatrix4(frame).add(place.point)
      // Scale the silhouette at each spine joint without translating
      // the joint itself or carrying its scale on to the next joint.
      pose[key] = frame.setPosition(centre).scale(shape)
    }
    const torso = frameOf(curve(1))
    torso.setPosition(p.neck)
    pose.neck_01 = neck(p.neck, pivot, across(p.head).negate(), size.neck)
    if (bones[NECK_BASE]) {
      // The base of the neck stays with the trunk, in the collar, and the neck bends above it.
      const place = chestTop(curve, caps)
      const line = place.up.clone().multiplyScalar(NECK_LINE[0])
        .addScaledVector(place.up.clone().cross(place.right), NECK_LINE[1])
      // A neck turns at its top. The base turned with the head, and it is wider than it is
      // deep: when he looked to the side, as each batter and each pitcher does, it came out
      // through the back of the collar.
      pose[NECK_BASE] = neck(p.neck, p.neck.clone().addScaledVector(line, p.neck.distanceTo(pivot)), place.right.clone().negate(), size.neck)
    }
    pose.head = new M()
      .makeRotationFromEuler(new Euler(p.tip ?? 0, p.look, -p.head, 'ZYX'))
      .multiply(facing(0))
      .scale(size.head)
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
