import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Vector3 } from 'three'
import { batAt } from './tracks.js'
import { swingTiming, swingPose } from './swing.js'
import { forward } from './motion.js'
import { soleHeight, studShift } from './legs.js'

const { plays } = JSON.parse(readFileSync('public/replay.json'))
for (const play of plays) {
  const timing = swingTiming(play)
  const actor = play.actors.find((a) => a.id === play.batter)
  const pose = (t) => swingPose(play, actor, t, timing)
  test(
    'play ' +
      play.index +
      ' keeps both gloves on the replay bat and the stride foot planted',
    () => {
      const { launch, contact, finish } = timing
      assert.ok(launch > 0 && launch < contact && contact < finish)
      assert.equal(play.ball.filter(([t]) => t === contact).length, 2)
      const planted = pose(launch).legs[1].ankle
      assert.ok(pose(launch - 0.11).legs[1].ankle.z > planted.z + 0.14)
      assert.ok(pose(launch + 0.05).hips > pose(launch + 0.05).chest)
      for (const t of [0, launch, contact, ...play.bat.map(([t]) => t)]) {
        const p = pose(t)
        if (t >= launch && t <= contact + 0.13)
          assert.ok(p.legs[1].ankle.distanceTo(planted) < 1e-6)
        const bat = batAt(play.bat, t)
        p.arms.forEach(({ hand }, i) => {
          const grip = new Vector3(i ? 0.077 : 0.177, 0, 0)
            .applyQuaternion(bat.rotation)
            .add(bat.position)
          grip.x *= p.mirror
          assert.ok(hand.distanceTo(grip) < 1e-6)
        })
      }
    },
  )
  test(
    'play ' +
      play.index +
      ' elbows stay continuous through release and seeking is repeatable',
    () => {
      const atContact = pose(timing.contact)
      let prior = pose(0)
      for (let i = 1; i < 1000 * (timing.finish + 0.3); i++) {
        const current = pose(i / 1000)
        current.arms.forEach(({ elbow }, j) =>
          assert.ok(
            elbow.distanceTo(prior.arms[j].elbow) < 0.04,
            'elbow jumped at ' + i + ' ms',
          ),
        )
        prior = current
      }
      assert.deepEqual(pose(timing.contact), atContact)
    },
  )
  test('play ' + play.index + ' pivots on the back toe and steps off the front foot', () => {
    const { launch, finish } = timing
    const pivot = (t) => {
      const { ankle, heel, toe } = pose(t).legs[0]
      const sole = new Vector3(-0.13, 0, -0.092)
      sole.applyAxisAngle(new Vector3(0, 1, 0), -heel)
      sole.applyAxisAngle(new Vector3(0, 0, 1), -toe)
      return sole.add(ankle)
    }
    const toe = pivot(0)
    const front = pose(launch).legs[1].ankle
    for (let t = launch; t < finish - 0.08; t += 0.005) {
      assert.ok(pivot(t).distanceTo(toe) < 1e-6)
    }
    assert.ok(front.distanceTo(pose(finish).legs[1].ankle) < 1e-6)
    assert.ok(pose(finish).legs[0].ankle.z > 0.2)
    // The first step out of the box lands flat. The second is already a
    // push: it lands on the studs under the forefoot with the heel up.
    // Either way the studs stay where they landed.
    const studs = ({ ankle, toe, heel }) =>
      ankle.clone().addScaledVector(forward(toe), -studShift(heel)).setZ(ankle.z - soleHeight(heel))
    for (const [i, at] of [[0, finish + 0.13], [1, finish + 0.13 + Math.PI / 18]]) {
      const landed = pose(at).legs[i]
      const planted = studs(landed)
      assert.ok(Math.abs(planted.z) < 1e-6)
      if (i === 0) assert.ok(Math.abs(landed.ankle.z - 0.092) < 1e-6)
      for (let dt = 0.01; dt <= 0.08; dt += 0.01)
        assert.ok(planted.distanceTo(studs(pose(at + dt).legs[i])) < 1e-6)
    }
  })
}
