import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { shoulderCap, solveArm } from './arms.js'

const euler = (side, { roll, hinge, deviation }) =>
  new Matrix4().makeRotationFromEuler(new Euler(-side * roll, -side * hinge, deviation, 'XYZ'))

// glove.frame is the palm with its axes renamed (arms.js).
const renamed = (side) => new Matrix4().makeBasis(new V(0, 0, side), new V(0, -side, 0), new V(1, 0, 0))

// The wrist angles that hold the mitt in a chosen direction, whatever the
// forearm is doing. `frame` has the pocket toward its -X and the fingers up
// its Z. `weight` turns the wrist part of the way from `wrist` to there.
export function wristFor(pose, reach, side, stature, frame, wrist, turn = 0, weight = 1) {
  const cap = shoulderCap(pose, reach)
  // The frame the rig gives the forearm for a given turn of the wrist.
  const forearm = (angles) => {
    const trial = { ...reach, shoulder: reach.shoulder.clone(), hand: reach.hand.clone(), elbow: reach.elbow.clone() }
    solveArm(trial, cap.clone(), side, stature, { ...angles, turn })
    return trial.palm.multiply(euler(side, angles).transpose())
  }
  const palm = frame.clone().multiply(renamed(side).transpose())
  let angles = { roll: wrist.roll, hinge: wrist.hinge, deviation: wrist.deviation ?? 0 }
  const from = new Quaternion().setFromRotationMatrix(forearm(angles).multiply(euler(side, angles)))
  const held = new Matrix4().makeRotationFromQuaternion(
    from.slerp(new Quaternion().setFromRotationMatrix(palm), weight),
  )
  // The hand's offset from the wrist moves the forearm a little as the
  // wrist turns, so settle the two together.
  for (let i = 0; i < 4; i++) {
    const e = new Euler().setFromRotationMatrix(forearm(angles).transpose().multiply(held), 'XYZ')
    angles = { roll: -side * e.x, hinge: -side * e.y, deviation: e.z }
  }
  return angles
}

// Go from one set of wrist angles to another by way of a relaxed hand. The
// short way round between two far-apart holds can change sides mid-turn.
const relaxed = { roll: 0.9, hinge: 0.35, deviation: 0 }
export function easeWrist(from, to, u) {
  const [a, m, b] = [from, relaxed, to].map((w) =>
    new Quaternion().setFromRotationMatrix(euler(1, { ...w, deviation: w.deviation ?? 0 })))
  const q = a.slerp(m, u).slerp(m.slerp(b, u), u)
  const e = new Euler().setFromQuaternion(q, 'XYZ')
  return { roll: -e.x, hinge: -e.y, deviation: e.z }
}
