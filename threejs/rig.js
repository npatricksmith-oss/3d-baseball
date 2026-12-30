import { restMotion } from './locomotion.js'
import { fitKneePads, legGuard } from './catcher-gear.js'
import { drawCleat } from './cleat.js'
import { swingArm } from './bat-arm.js'
import { shoulderCap, solveArm, settleArm, shoulderSettle } from './arms.js'
import { dressAthlete } from './athlete.js'
import { retarget } from './retarget.js'
import { bodyProportions } from './rigid-body.js'
import { rigidRetarget } from './rigid-fk.js'
import { Group, Matrix4, Quaternion, Vector3 as V } from 'three'
import { across, ease, sideOf } from './axes.js'
import { forward } from './motion.js'
import { fittedBody, profile, sleeveScale } from './profiles.js'
import { BELT, cloth, kits, pinColor, SHIRT, trousers, umpireKit, undershirtColor, uniform } from './uniform.js'
import { backCurve, chestTop, pelvisPitch, pelvisTurn } from './spine.js'
import { part } from './shapes.js'
import { HEM, shoulderCloth, SLEEVE, SLEEVE_TOP, sleeveCrease } from './shoulder.js'
import { seatWeb } from './seat.js'
import { pinstripes } from './lettering.js'
import { headgear, helmetPivot } from './head.js'
import { mitt, supportHand } from './hands.js'

const ivory = '#f8f7ed'

// Keep stripes and pads facing the same way as the joint. The local Z
// axis runs along the bone. Width is independent of the solved length.
function align(mesh, from, to, side, length, width = 1) {
  const z = to.clone().sub(from)
  mesh.scale.set(width, width, z.length() / length)
  z.normalize()
  const x = side.clone().cross(z).normalize()
  const y = z.clone().cross(x)
  mesh.position.copy(from)
  mesh.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(x, y, z))
}

// A sleeve on the upper arm, from the elbow `from` to the shoulder `to`. A sleeve hangs from
// the shoulder seam and does not turn round the arm. `align` turns it by the direction to his
// right, which has no answer when the arm points to his side: there the sleeve turned over, and
// the cloth from it to the shirt (shoulder.js) was wrung to a thin neck in a throw. Here the
// sleeve turns from one arm direction to the next by the shortest way, from an arm that points
// down, out and forward. The one direction without an answer is then up and back behind his
// own neck, where an arm does not go. With the arm down it is as `align` has it.
const ARM_OUT = 0.6, ARM_FORWARD = 0.5, ARM_DOWN = 0.6
const turn = new Quaternion(), first = new Quaternion()
function hang(mesh, from, to, right, up, side, length, width) {
  const z = to.clone().sub(from)
  mesh.scale.set(width, width, z.length() / length)
  z.normalize()
  const back = right.clone().cross(up).normalize()
  const middle = right.clone().multiplyScalar(-side * ARM_OUT).addScaledVector(back, ARM_FORWARD).addScaledVector(up, ARM_DOWN).normalize()
  first.setFromUnitVectors(up, middle)
  turn.setFromUnitVectors(middle, z).multiply(first)
  const x = back.applyQuaternion(turn)
  mesh.position.copy(from)
  mesh.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(x, z.clone().cross(x), z))
}

// The guard on a hitter's leg nearest the pitcher, from below the knee to the
// top of the shoe, with two straps round the calf. He is on the bases without it.
function shinGuard(rig, style, kit) {
  const mesh = part(rig, ({ loft, oval }) => {
    const size = Math.max(1, style.body.calf / 0.91)
    const plate = (grow, rows) => rows.map(([z, r]) => [z, (r + grow) * size, (r + grow) * 0.96 * size, -0.001])
    // Only the front half shows. The rest turns in behind the plate.
    const front = (from) => (v, a) => {
      if (Math.cos(a) <= from) return
      v.x = 0.02
      v.y *= 0.8
    }
    const shape = [[0.058, 0.05], [0.066, 0.058], [0.1, 0.061], [0.16, 0.07], [0.23, 0.079], [0.29, 0.08], [0.322, 0.077], [0.33, 0.068]]
    loft(kit.gear ?? kit.dark, plate(0.004, shape), 28, front(-0.1))
    loft(kit.trim, plate(0.009, [[0.1, 0.057], [0.106, 0.061], [0.16, 0.07], [0.23, 0.079], [0.284, 0.08], [0.29, 0.074]]), 28, front(-0.72))
    for (const [z, r] of [[0.13, 0.067], [0.262, 0.081]])
      loft('#20242b', plate(0.0045, [[z, r], [z + 0.022, r + 0.001]]), 24)
    // A flap over the ankle bone.
    oval(kit.gear ?? kit.dark, -0.034, 0, 0.052, 0.024, 0.043, 0.03)
  }, true)
  mesh.name = 'shin-guard'
  return mesh
}

function cleat(rig, kit) {
  const shoe = part(rig, (draw) => drawCleat(draw, kit))
  shoe.name = 'cleat'
  return ({ ankle, toe, heel, bank }) => {
    shoe.position.copy(ankle)
    shoe.rotation.set(bank, -heel, -toe, 'ZYX')
  }
}

function legModel(rig, style, kit, side, catcher, hitter, far) {
  const shield = catcher ? part(rig, (draw) => legGuard(draw, kit, far), true) : null
  if (shield) shield.name = side < 0 ? 'catcher-left' : 'catcher-right'
  if (far) return ({ ankle, knee, toe, side = across(toe) }) =>
    align(shield, ankle, knee, side, 0.45, style.build * 0.96)
  const leg = trousers(rig, style, kit, side, hitter)
  const [calf, bend, thigh, belt] = leg
  const gear = kit.gear ?? kit.dark
  const shin = part(rig, ({ loft }) => {
    const top = style.socks ? 0.306 : 0.115
    const calf = style.socks ? 0.069 * style.body.calf : 0.052
    loft(gear, [
      [-0.035, 0.043, 0.043],
      [0.048, 0.047, 0.041],
      // The Achilles narrows above the shoe. The calf fills toward
      // the back of the shin and tapers below the trouser cuff.
      ...(style.socks ? [
        [0.083, 0.045, 0.039, 0.002],
        [0.121, 0.051, 0.044, 0.005],
        [0.157, 0.84 * calf, 0.73 * calf, 0.009],
        [0.199, 0.98 * calf, 0.86 * calf, 0.013],
        [0.234, 1.04 * calf, 0.94 * calf, 0.012],
        [0.272, 1.02 * calf, 0.95 * calf, 0.005],
      ] : [[0.087, calf * 0.97, calf * 0.86, 0.006]]),
      [top - 0.008, calf, calf * 0.92],
    ])
    if (style.socks) {
      loft(kit.primary, [
        [top - 0.074, calf * 1.05, calf * 0.96, 0.012],
        [top - 0.032, calf * 1.04, calf * 0.97, 0.005],
      ])
      loft(ivory, [
        [top - 0.056, calf * 1.06, calf * 0.98, 0.009],
        [top - 0.048, calf * 1.06, calf * 0.98, 0.008],
      ])
    }
  })
  const guard = shield ?? (side === 1 && hitter ? shinGuard(rig, style, kit) : null)
  const shoe = cleat(rig, kit)
  const move = (pose, waist, batting) => {
    const { hip, knee, ankle, toe, side: hinge = across(toe) } = pose
    align(thigh, knee, hip, hinge, 0.45, style.build * 0.96)
    align(shin, ankle, knee, hinge, 0.45, style.build * 0.96)
    // Both trouser panels pivot on the same centre. An intermediate
    // frame preserves the volume of the knee when the heel folds up.
    calf.position.copy(knee)
    calf.quaternion.copy(shin.quaternion)
    calf.scale.copy(shin.scale)
    bend.position.copy(knee)
    bend.quaternion.copy(calf.quaternion).slerp(thigh.quaternion, 0.5)
    bend.scale.copy(calf.scale).lerp(thigh.scale, 0.5)
    // Bring the top of the seam around with the belt during a hip turn.
    belt.position.set(0, side * 0.102 * style.build * style.body.waist, -0.45)
    belt.position.applyQuaternion(waist.quaternion).add(waist.position)
    belt.quaternion.copy(waist.quaternion)
    belt.scale.copy(waist.scale)
    if (guard) {
      guard.visible = catcher || !!batting
      guard.position.copy(shin.position)
      guard.quaternion.copy(shin.quaternion)
      guard.scale.copy(shin.scale)
    }
    shoe(pose)
  }
  move.cloth = { thigh, belt, ...leg.cloth }
  return move
}

// The poses were made for a back that is too short: the base of the neck is 0.83 of the way up
// a man, and it is 0.85 on real men (MOTION-REFERENCES.md, "Real proportions"). The neck and
// the collar are drawn this share of the back higher, which is 3 cm of the 4 cm that are
// missing. The head, the shoulder joints and the arms stay where the pose has them, so no
// move changes. The cloth on the shoulders goes up by YOKE_SHARE of that, as over the muscle
// that goes from the neck to the shoulder.
// How far a head in a cap is carried in front of the neck, m: 1 cm behind it, which puts the
// ear above the shoulder joint. At 2.2 cm in front, with the forward lean of a man who
// stands, the head was in front of his chest (MOTION-REFERENCES.md, "Trunk, neck, hair, cap
// and sleeves").
const HEAD_AHEAD = -0.01

export const BACK_RISE = 0.055
const YOKE_SHARE = 0.5

function armModel(rig, style, kit, side, hitter, keypad, underGlove, shirt) {
  const sleeve = (style.sleeves & (side === 1 ? 2 : 1)) !== 0
  const fabric = kit.sleeve ?? kit.primary
  const upper = part(rig, ({ add, loft }) => {
    if (hitter && side === 1 && style.guard) {
      // Elastic above the joint and a separate cuff below it let the
      // leading elbow fold completely on a high finish.
      loft(kit.primary, [
        [0.024, 0.068, 0.064],
        [0.075, 0.076, 0.07],
      ])
      loft(kit.trim, [
        [0.036, 0.071, 0.068],
        [0.059, 0.075, 0.07],
      ])
    }
    // The rows of the sleeve and its folds are in shoulder.js, with the cloth that joins it
    // to the shirt.
    const rows = SLEEVE.filter((row) => row[0] <= SLEEVE_TOP)
    const crease = sleeveCrease(side)
    loft(cloth(fabric, HEM - 0.015, 0.22), rows, 24, crease)
    if (kit.cut === 'pins') pinstripes(add, rows.slice(4), crease, pinColor(kit), 16, 0.112, 0.362)
    // A sleeve in the accent color takes its stripe from the shirt.
    loft(fabric === kit.trim ? kit.primary : kit.trim, [
      [HEM + 0.007, 0.0733, 0.0722, -0.004],
      [HEM + 0.016, 0.0743, 0.0729, -0.003],
    ], 24, crease)
    if (!kit.umpire) {
      loft(ivory, [
        [HEM + 0.026, 0.0755, 0.0738, -0.002],
        [HEM + 0.034, 0.0764, 0.0746, -0.001],
      ], 24, crease)
    }
  }, false, true)
  upper.name = side === 1 ? 'sleeve_r' : 'sleeve_l'
  const undershirt = style.pitcher ? undershirtColor(kit, true) : kit.dark
  const fore =
    hitter || sleeve || keypad
      ? part(rig, ({ loft }) => {
          if (keypad) {
            // The band a catcher calls pitches on, with its keypad outside.
            loft('#14171c', [
              [0.045, 0.046, 0.044],
              [0.055, 0.05, 0.048],
              [0.135, 0.052, 0.05],
              [0.145, 0.048, 0.046],
            ])
          }
          if (!hitter && !sleeve) return
          // The cuff sits over the seam of the skinned palm. A hitter has a
          // sweatband there, above the strap of his batting glove.
          loft(hitter ? ivory : style.pitcher ? undershirt : kit.primary, hitter ? [
            [-0.004, 0.031, 0.029],
            [0, 0.037, 0.035],
            [0.05, 0.042, 0.0405],
            [0.055, 0.039, 0.0375],
          ] : underGlove ? [
            // The sleeve tucks under the wrist strap. A full sweatband
            // here would poke through the binding as the glove turns.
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
          if (hitter && side === 1 && style.guard) {
            loft(kit.dark, [
              [0.19, 0.056, 0.058],
              [0.225, 0.065, 0.065],
              [0.321, 0.067, 0.067],
              [0.35, 0.061, 0.062],
            ])
            loft(style.team ? ivory : kit.primary, [
              [0.2, 0.061, 0.062],
              [0.216, 0.068, 0.068],
              [0.295, 0.071, 0.069],
              [0.322, 0.068, 0.068],
            ])
            loft(kit.trim, [
              [0.225, 0.069, 0.069],
              [0.234, 0.07, 0.069],
            ])
          }
        })
      : null
  if (fore) fore.name = side === 1 ? 'forearm_r' : 'forearm_l'
  // The strap of the batting glove, round the heel of the hand. It turns with
  // the hand, as the glove does.
  const strap = hitter ? part(rig, ({ loft }) => {
    loft(kit.primary, [
      [-0.034, 0.033, 0.02],
      [-0.031, 0.0375, 0.0255],
      [0.002, 0.036, 0.0315],
      [0.012, 0.031, 0.0285],
    ])
  }) : null
  const sleeveWidth = sleeveScale(style.build, style.body)
  const join = shoulderCloth(rig, shirt, side, sleeveWidth / style.build, cloth(fabric, 0.043, 0.22), fabric !== kit.primary, kit.cut === 'pins' ? pinColor(kit) : null)
  return (p, arm, cap, wrist) => {
    if (strap) {
      const [hand, across] = [0, 1].map((i) => new V().setFromMatrixColumn(arm.palm, i))
      const z = hand.negate()
      const y = z.clone().cross(across).normalize()
      strap.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(y.clone().cross(z), y, z))
      strap.position.copy(wrist)
    }
    hang(upper, arm.elbow, cap, sideOf(p, p.chest), p.neck.clone().sub(p.pelvis).normalize(), side, 0.34, sleeveWidth)
    join(upper)
    if (fore) align(fore, wrist, arm.elbow, sideOf(p, p.chest), 0.31, sleeveWidth)
  }
}

export function playerRig(world, athlete, actor, mirror, gloveArm, far = false, uniforms) {
  const style = profile(actor)
  const base = !!athlete.baseBody && !actor.umpire && !actor.coach && !actor.manager
  style.baseBody = base
  if (base) style.bodyProps = bodyProportions(style, actor)
  else style.body = fittedBody(actor)
  const kit = actor.umpire ? umpireKit : (uniforms ?? kits)[style.team]
  const { catcher } = style
  const hitter = !actor.fielding && !actor.umpire && !actor.bench && !actor.manager
  const rig = new Group()
  world.add(rig)
  rig.scale.x = mirror
  const { skeleton, detail } = dressAthlete(
    rig,
    athlete,
    style,
    kit,
    hitter,
    gloveArm,
    far,
  )
  const applyPose = base ? rigidRetarget(skeleton, style) : retarget(skeleton, style, far)
  const glove = actor.fielding ? mitt(rig, actor.id & 127, style.team, far) : null
  const shoes = base ? [cleat(rig, kit), cleat(rig, kit)] : null
  const wear = base || (far && !catcher) ? null : equipment(rig, style, kit, hitter, catcher, mirror, gloveArm, far)
  if (actor.bench || actor.manager) {
    // Nobody under a dugout roof casts a shadow (player-visuals.md §12).
    rig.traverse((obj) => {
      if (obj.isMesh) obj.castShadow = false
    })
  }
  function move(p, t, pixelsPerMetre = Infinity) {
    if (!p) return rig.removeFromParent()
    if (!rig.parent) world.add(rig)
    rig.position.z = p.moundLift ?? 0
    const helmet = hitter || catcher || style.plateUmpire
    const pivot = helmetPivot(p)
    // Carry the skull slightly ahead of the cervical spine. Keep the
    // chin close to the collar, especially as the shoulders roll.
    if (!helmet) {
      pivot.z -= 0.022
      pivot.addScaledVector(forward(p.head), HEAD_AHEAD)
      // Carry the skull above the collar along the spine as the
      // fielder bends. Leave the helmet, mask and bat clearances alone.
      if (actor.fielding) pivot.addScaledVector(p.neck.clone().sub(p.pelvis), 0.047)
    }
    // The deltoid lies just below the neck. The seam moves with the cap
    // of the shoulder even when the throwing elbow rises above it.
    const caps = p.arms.map((arm) => shoulderCap(p, arm))
    const settle = shoulderSettle(p)
    const cuffs = p.arms.map((arm, i) => {
      if (arm.grip || arm.finishGrip) swingArm(p, arm, caps[i], i ? 1 : -1, style.stature)
      else solveArm(arm, caps[i], i ? 1 : -1, style.stature, gloveArm === i ? p.glove : null)
      // The shoulders of a man in a play are drawn where a man's shoulders are. His hands stay.
      settleArm(arm, caps[i], settle[i], p.legs)
      return arm.wrist
    })
    if (glove && !base) glove(p, p.arms[gloveArm])
    // Both levels of detail and the tucked uniform follow the same back.
    if (catcher && !base) p = fitKneePads(p, style.build * 0.96)
    // The base of the neck is drawn higher than the pose has it, with the collar (BACK_RISE).
    const rise = p.neck.clone().sub(p.pelvis).multiplyScalar(BACK_RISE)
    p = { ...p, neck: p.neck.clone().add(rise) }
    const hips = pelvisTurn(p)
    const posed = glove ? supportHand(p) : p
    const result = base ? applyPose(posed, pivot, caps, cuffs, hips, gloveArm) : applyPose(posed, pivot, caps, cuffs, hips)
    const wrists = base ? result.wrists : result
    if (glove && base) glove(p, { ...p.arms[gloveArm], hand: result.hands[gloveArm] })
    if (shoes) shoes.forEach((shoe, i) => shoe({ ...p.legs[i], ankle: result.ankles[i] }))
    if (wear) {
      detail?.(t, pixelsPerMetre, p.arms.some((a) => a.fingers))
      wear(p, pivot, caps, wrists, hips, t, rise.multiplyScalar(YOKE_SHARE), caps.map((cap, i) => cap.clone().add(settle[i].cloth)))
    }
    return base ? result : undefined
  }
  // Release per-player geometry and materials between games. The GLB's
  // detailed geometry, glove patterns, textures and gear materials are shared.
  move.dispose = () => {
    rig.removeFromParent()
    rig.traverse((part) => {
      if (!part.isMesh || part.parent.name === 'mitt') return
      part.skeleton?.dispose()
      if ((base || !far) && part.skeleton === skeleton) {
        part.material.dispose()
        if (base) part.geometry.dispose()
      } else part.geometry.dispose()
    })
  }
  return move
}

function equipment(rig, style, kit, hitter, catcher, mirror, gloveArm, far) {
  const { hem, back, body, shoulders, waist, folds, shirt } = uniform(rig, style, kit, catcher, mirror, far)
  const head = headgear(rig, style, kit, hitter, catcher, mirror, far)
  const legs = [-1, 1].map((s) => legModel(rig, style, kit, s, catcher, hitter, far))
  const seat = far || kit.umpire ? null : seatWeb(rig, legs[0].cloth, legs[1].cloth, legs[0].cloth.tint)
  const arms = far ? [] : [-1, 1].map((s, i) => armModel(rig, style, kit, s, hitter, catcher && i === gloveArm, i === gloveArm, shirt))
  waist.name = 'waist'
  // `panels` is where the shoulders of the shirt are: at the arms' joints, or below them when
  // an arm is up to level (arms.js, `shoulderSettle`).
  return (p, pivot, caps, wrists, hips, t, yoke, panels = caps) => {
    head(p, pivot)
    // The belt sits above the hip joints. Let the rear rise with the
    // lower back so the jersey and both trouser panels stay together.
    waist.position.copy(p.pelvis)
    const rise = 0.035 * Math.max(-0.6, Math.min(1.4, pelvisPitch(p) / 0.15)) * style.stature
    waist.position.z += rise
    waist.quaternion.copy(hips)
    const girth = style.build * style.body.waist
    waist.scale.set(girth * BELT.deep, girth * BELT.wide, 1)
    hem.position.copy(waist.position)
    hem.quaternion.copy(waist.quaternion)
    hem.scale.copy(waist.scale)
    const curve = backCurve(p, p.pelvis, hips)
    for (const [bone, z] of back) {
      const { point, up, right, back, stretch } = curve(z / SHIRT)
      bone.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(back, right, up))
      bone.scale.set(style.build, style.build, stretch / SHIRT)
      // The cloth goes up with the belt, less and less toward the ribs.
      bone.position.copy(point).addScaledVector(up, rise * Math.max(0, 1 - z / 0.33) - z * bone.scale.z)
    }
    // The chest and the collar lean to the side with the line of the shoulders.
    {
      const { point, up, right, back, stretch } = chestTop(curve, caps)
      body.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(back, right, up))
      body.position.copy(point).addScaledVector(up, -stretch)
    }
    // Inhale through the ribs without pulling on the belt or changing
    // the grip. The panels still meet the solved shoulder caps below.
    const { breath } = restMotion(style.number ?? style.face, t)
    body.scale.x *= 1 + 0.024 * breath
    body.scale.y *= 1 + 0.011 * breath
    if (folds) {
      // A dropped shoulder shortens that flank. The opposite side
      // opens as the belt and rib cage turn past one another.
      const bend = (caps[0].z - caps[1].z) / style.stature
      const twist = Math.sin(p.chest - p.hips)
      const compression = 0.21 + 0.48 * Math.abs(twist)
      const bias = 1.8 * bend + 0.37 * twist
      folds[0] = Math.max(0, Math.min(1, compression - bias))
      folds[1] = Math.max(0, Math.min(1, compression + bias))
    }
    legs.forEach((move, i) => move(p.legs[i], waist, p.batting))
    seat?.()
    panels.forEach((cap, i) => {
      const panel = shoulders[i]
      panel.quaternion.copy(body.quaternion)
      panel.scale.copy(body.scale)
      const anchor = new V(0, i ? 0.19 : -0.19, 0.475)
      anchor.multiply(panel.scale).applyQuaternion(panel.quaternion)
      panel.position.copy(cap).sub(anchor).add(yoke)
    })
    arms.forEach((move, i) => move(p, p.arms[i], caps[i], wrists[i]))
  }
}
