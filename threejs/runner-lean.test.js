import test, { describe } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Group, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { across, forward } from './motion.js'
import { review } from './review.js'
import { playerRig } from './rig.js'

const deg = 180 / Math.PI

// Steady strides, clear of any bag. Sample both legs over several steps so
// a single high knee or a lucky choice of support foot cannot decide the test.
function steadyRun(speed, turn, position) {
  const track = []
  for (let i = 0; i <= 400; i++) {
    const t = i / 100
    const heading = turn * (t - 2)
    const x = turn ? -speed * Math.sin(heading) / turn : -speed * (t - 2)
    const y = turn ? speed * (1 - Math.cos(heading)) / turn : 0
    track.push([t, [x, 25 + y, 0], heading])
  }
  const actor = { id: position ?? 2, fielding: position != null, track }
  const play = { actors: [actor], duration: 4, ball: [0, 4].map(t => [t, [0, 0, 0], [0, 0, 0]]) }
  return { actor, poseAt: t => playerPose(play, actor, t, 0, [], 27.432) }
}

function strides(speed, turn, position) {
  const { actor, poseAt } = steadyRun(speed, turn, position)
  const samples = []
  for (const [t, , heading] of actor.track) {
    if (t < 1 || t > 3) continue
    const pose = poseAt(t)
    const spine = pose.neck.clone().sub(pose.pelvis)
    const lean = Math.atan2(spine.dot(forward(heading)), spine.z) * 180 / Math.PI
    // The midpoint includes both the push and the recovering foot, even
    // when neither is down. A deeper bend at the waist cannot change it.
    const feet = pose.legs[0].ankle.clone().lerp(pose.legs[1].ankle, 0.5)
    const lower = pose.pelvis.clone().sub(feet)
    const lowerLean = Math.atan2(lower.dot(forward(heading)), lower.z) * 180 / Math.PI
    // From his right hip to his left one, which is the high one in a right turn.
    const belt = pose.legs[0].hip.clone().sub(pose.legs[1].hip)
    for (const { ankle, hip, knee, heel } of pose.legs) {
      const foot = ankle.clone().sub(pose.pelvis)
      samples.push({
        lean,
        lowerLean,
        planted: ankle.z <= soleHeight(heel) + 0.001,
        ahead: foot.dot(forward(heading)),
        inside: foot.dot(across(heading)) * Math.sign(turn),
        drop: hip.z - knee.z,
        // How far the belt, the trunk and the line from the shoes to the
        // hips tip toward the inside of the turn.
        belt: Math.asin(belt.z / belt.length()) * deg * Math.sign(turn),
        trunk: Math.atan2(spine.dot(across(heading)), spine.z) * deg * Math.sign(turn),
        body: Math.atan2(lower.dot(across(heading)), lower.z) * deg * Math.sign(turn),
      })
    }
  }
  return samples
}

const mean = values => values.reduce((sum, value) => sum + value, 0) / values.length

function checkRun(position) {
  const stepsAt = (speed, turn = 0) => strides(speed, turn, position)

  test('the hips stay ahead of the feet and the knees stay lower on a trot', () => {
    for (const speed of [4.8, 8]) {
      const steps = stepsAt(speed)
      const ahead = mean(steps.map(s => s.ahead))
      const drop = Math.min(...steps.map(s => s.drop))
      assert.ok(ahead < -0.055, `feet only ${-ahead} m behind hips at ${speed} m/s`)
      // A trot should leave more vertical room between the thigh and belt.
      assert.ok(drop > (speed < 6 ? 0.21 : 0.11), `knee only ${drop} m below hip at ${speed} m/s`)
    }
  })

  test('the lower body leans forward through ground contact and flight on a steady trot', () => {
    for (const speed of [4.5, 4.8, 5]) {
      const steps = stepsAt(speed)
      const planted = steps.filter(s => s.planted)
      assert.ok(planted.length > 0, `no contact at ${speed} m/s`)
      const lead = -mean(planted.map(s => s.ahead))
      // Joggers on film land a little ahead of the hips on a leg that is
      // almost straight, and push until it is straight behind them
      // (MOTION-REFERENCES.md, "Runners beside real players"). So the lean is
      // that of the whole step: small at the landing, large after toe-off,
      // when the free foot stays up behind him.
      assert.ok(lead > 0.1, `hips only ${lead} m ahead of the planted ankle at ${speed} m/s`)
      for (const { lowerLean } of steps) {
        assert.ok(lowerLean > 5 && lowerLean < 26, `lower body lean of ${lowerLean}° at ${speed} m/s`)
      }
      const overall = mean(steps.map(s => s.lowerLean))
      assert.ok(overall > 12, `lower body leans only ${overall}° through a step at ${speed} m/s`)
    }
  })

  test('a steady trot keeps the chest closer to the hips than a sprint does', () => {
    const trot = stepsAt(4.8).map(s => s.lean)
    const sprint = stepsAt(8).map(s => s.lean)
    assert.ok(trot.every(angle => angle > 12 && angle < 17), 'keep a slight lean without folding at the waist')
    assert.ok(mean(sprint) > 18 && mean(sprint) < 23, 'keep the sprint distinct from a hard start')
  })

  test('the back of the belt rises with the pelvis and sits above the seat through both steps', async () => {
    const { scene } = await new GLTFLoader().parseAsync(
      Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer, '',
    )
    const { actor, poseAt } = steadyRun(4.8, 0, position)
    const world = new Group()
    const move = playerRig(world, { scene, maps: {} }, actor, 1, poseAt(1).gloveArm)
    const waist = world.getObjectByName('waist')
    const hips = world.getObjectByName('pelvis')
    for (let frame = 0; frame < 60; frame++) {
      const t = 1 + frame / 60
      const pose = poseAt(t)
      move(pose, t)
      world.updateMatrixWorld()
      // Compare the front and back of the belt at its centre seam.
      const front = new Vector3(-0.153, 0, 0.066).applyMatrix4(waist.matrixWorld)
      const back = new Vector3(0.153, 0, 0.066).applyMatrix4(waist.matrixWorld)
      assert.ok(back.z > pose.pelvis.z + 0.105 && front.z > pose.pelvis.z + 0.055, 'belt below the waist')
      assert.ok(back.z - front.z > 0.03 && back.z - front.z < 0.06, 'belt pitch outside the running range')
      const up = new Vector3(0, 1, 0).transformDirection(hips.matrixWorld)
      assert.ok(up.dot(waist.getWorldDirection(new Vector3())) > 0.9999, 'waistband separated from pelvis')
    }
    move.dispose()
  })

  test('both legs bank with the runner on a bend in either direction', () => {
    for (const turn of [-0.65, 0.65]) {
      const steps = stepsAt(8, turn)
      const inside = mean(steps.map(s => s.inside))
      assert.ok(inside < -0.10, `feet only ${-inside} m outside hips on turn ${turn}`)
    }
  })

  // Sprinters on a bend: MOTION-REFERENCES.md, "Leaning into a turn".
  test('the belt tips into a turn with the legs and the chest', () => {
    for (const speed of [5.5, 8]) for (const turn of [-0.5, 0.5]) {
      const steps = stepsAt(speed, turn)
      const [belt, trunk, body] = ['belt', 'trunk', 'body'].map((part) => mean(steps.map((s) => s[part])))
      const where = `at ${speed} m/s, turn ${turn}: belt ${belt.toFixed(1)}, chest ${trunk.toFixed(1)}, legs ${body.toFixed(1)}`
      assert.ok(trunk > 8, 'he leans ' + where)
      assert.ok(belt > 0.5 * trunk && belt < 0.9 * trunk, 'the belt goes with him ' + where)
      // One line from the shoes to the neck, without a hinge at the waist.
      assert.ok(Math.abs(body - trunk) < 6, 'legs and chest in one line ' + where)
    }
    const level = mean(stepsAt(8, 0).map((s) => s.trunk))
    assert.ok(Math.abs(level) < 1.5, `leans ${level} on a straight run`)
  })
}

describe('baserunner', () => checkRun())
describe('shortstop chasing the ball', () => checkRun(6))
describe('center fielder chasing the ball', () => checkRun(8))

test('a fielder settles out of the running pose to take the ball and throw', () => {
  const { plays, park } = JSON.parse(readFileSync('public/replay.json'))
  let chases = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    for (const event of events) {
      const pose = t => playerPose(play, event.actor, t, timing.contact, events, park.base)
      const ran = event.actor.track.some(([t]) =>
        t > timing.contact && t < event.at && pose(t).stride > 0.9,
      )
      if (ran) chases++
      assert.equal(pose(event.at).stride, 0, 'still in a running pose at the catch')
      if (event.throwAt != null) assert.equal(pose(event.throwAt).stride, 0, 'still running at release')
    }
  }
  assert.ok(chases > 0, 'no fielder ran to a catch')
})
