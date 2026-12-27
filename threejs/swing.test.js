import test from 'node:test'
import assert from 'node:assert/strict'
import { reel } from './pool-games.js'
import { Vector3 } from 'three'
import { batAt, poseAt } from './tracks.js'
import { drawnBat } from './bat-look.js'
import { swingTiming, swingPose } from './swing.js'
import { across } from './axes.js'
import { forward } from './motion.js'
import { profile } from './profiles.js'
import { soleHeight, studShift } from './legs.js'
import { BOTTOM_GRIP, TOP_GRIP } from './grips.js'

// The spot on the ground under the ball of the foot, 13 cm ahead of the ankle.
// A shoe turns on it, and rolls over it and on over its tip.
const underBall = ({ ankle, toe, heel }) =>
  ankle.clone().addScaledVector(forward(toe), 0.13 - studShift(heel)).setZ(ankle.z - soleHeight(heel))

const { park, plays } = reel()
// How many hitters ran a ball out and had their first steps checked.
let ranOut = 0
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
      // He picks the foot up before the ball is thrown, by as much as he does.
      let top = 0
      for (let t = -0.45; t < launch; t += 0.01) top = Math.max(top, pose(t).legs[1].ankle.z)
      assert.ok(top > planted.z + 0.04 && top < planted.z + 0.45, 'the front foot comes up to ' + top)
      assert.ok(pose(0).legs[1].ankle.z > planted.z + 0.03, 'the front foot is down as the ball is thrown')
      assert.ok(pose(launch + 0.05).hips > pose(launch + 0.05).chest)
      for (const t of [0, launch, contact, ...play.bat.map(([t]) => t)]) {
        const p = pose(t)
        if (t >= launch && t <= contact + 0.13)
          assert.ok(p.legs[1].ankle.distanceTo(planted) < 1e-6)
        const bat = batAt(drawnBat(play), t)
        p.arms.forEach(({ hand, grip: holds }, i) => {
          // Some take the top hand off once the bat has come round.
          if (!i && !holds) {
            assert.ok(profile(actor).stance.oneHand && t > contact + 0.14, 'the top hand is off the bat at ' + t)
            return
          }
          const grip = new Vector3(i ? BOTTOM_GRIP : TOP_GRIP, 0, 0)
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
    const pivot = (t) => underBall(pose(t).legs[0])
    // From just before contact the hips pull that foot along: it slides on its
    // toe, away from the plate and a little toward the pitcher, and never jumps.
    let toe = pivot(0)
    const stood = toe
    const slides = timing.contact - 0.06
    const front = pose(launch).legs[1].ankle
    for (let t = launch; t < finish - 0.08; t += 0.005) {
      const now = pivot(t)
      assert.ok(now.distanceTo(toe) < (t < slides ? 1e-6 : 0.008), 'the back toe jumps at ' + t)
      if (t >= slides) toe = now
    }
    assert.ok(toe.y > stood.y && toe.distanceTo(stood) > 0.05 && toe.distanceTo(stood) < 0.2, 'the back toe slid ' + toe.distanceTo(stood))
    assert.ok(front.distanceTo(pose(finish).legs[1].ankle) < 1e-6)
    assert.ok(pose(finish).legs[0].ankle.z > 0.2)
  })
  test('play ' + play.index + ' crosses over out of the box while the front foot pushes', () => {
    // Draw him as the viewer does, on the field with its bases.
    const { finish } = timing
    const pose = (t) => swingPose(play, actor, t, timing, park.base)
    // Rolled onto its inside edge, a shoe has its ankle a little to the side.
    const studs = ({ ankle, toe, heel, bank = 0 }) =>
      ankle.clone().addScaledVector(forward(toe), -studShift(heel))
        .addScaledVector(across(toe), 0.092 * Math.sin(bank) - 0.042 * Math.sign(bank) * (Math.cos(bank) - 1))
        .setZ(ankle.z - soleHeight(heel))
    // A foot pushing out to the side rolls onto its inside edge, which
    // raises the ankle a centimetre or two with the studs still down.
    const down = (t, i, slack = 1e-6) => Math.abs(studs(pose(t).legs[i]).z) < slack
    const tick = 1 / 480
    // Find each footfall by what the foot does, not by the clock.
    const next = (from, is, most) => {
      let t = from
      while (!is(t) && t < from + most) t += tick
      return t
    }
    // On film he picks his front foot up as the bat comes round and puts it
    // down again shorter. Both feet are then on the ground, wide apart, and
    // he drives off the back one (MOTION-REFERENCES.md, "Out of the box").
    const up = next(finish, (t) => !down(t, 1, 0.02), 0.2)
    const set = next(up, (t) => down(t, 1), 0.3)
    const go = next(set, (t) => !down(t, 0, 0.02), 0.3)
    const first = next(go + 0.02, (t) => down(t, 0), 0.5)
    const off = next(set + 0.05, (t) => !down(t, 1, 0.02), 0.5)
    const second = next(Math.max(first, off), (t) => down(t, 1), 0.5)
    assert.ok(set < finish + 0.25 && first < finish + 0.6 && second < first + 0.36, JSON.stringify([up, set, go, first, off, second].map((t) => t - finish)))
    if (pose(second).pelvis.distanceTo(pose(finish).pelvis) < 0.5) return
    ranOut++
    const shorter = pose(finish).legs[1].ankle.distanceTo(pose(set).legs[1].ankle)
    assert.ok(shorter > 0.1 && shorter < 0.35, 'the front foot goes down again ' + shorter + ' m away')
    const base = pose(set).legs[0].ankle.distanceTo(pose(set).legs[1].ankle)
    assert.ok(base > 0.5, 'his feet are only ' + base + ' m apart as he starts to push')
    // The back foot comes through and lands toward first as the front foot
    // leaves the ground behind it. The front foot has turned on the ball
    // of the foot and its heel has come up: it is pushing him out of the
    // box. Then it comes through for the second step.
    const toFirst = pose(second).pelvis.clone().sub(pose(finish).pelvis).setZ(0).normalize()
    const landed = pose(first).legs[0]
    assert.ok(Math.abs(landed.ankle.z - 0.092) < 0.002, 'the first step lands flat')
    assert.ok(landed.ankle.clone().sub(pose(first).legs[1].ankle).dot(toFirst) > 0.05)
    assert.ok(Math.abs(off - first) < 0.12, 'the front foot leaves ' + (off - first) + ' s after the first step lands')
    assert.ok(pose(off - tick).legs[1].heel > 0.5)
    assert.ok(second - first > 0.2)
    const pivot = underBall(pose(set).legs[1])
    // Stop a moment before it leaves: it is already rolling off the toe.
    for (let t = set; t < off - 0.03; t += 0.01)
      assert.ok(pivot.distanceTo(underBall(pose(t).legs[1])) < 0.035)
    // Each of the two steps keeps its studs where they landed. A shoe may turn
    // a hair under a leg that goes far out to the side.
    for (const [i, at] of [[0, first], [1, second]]) {
      const planted = studs(pose(at).legs[i])
      for (let dt = 0.01; dt <= 0.08; dt += 0.01)
        assert.ok(planted.distanceTo(studs(pose(at + dt).legs[i])) < 0.003)
    }
    // He does not stand up and then fold. His chest tips toward first
    // steadily, from the end of the swing through the second step.
    const lean = (t) => {
      const spine = pose(t).neck.clone().sub(pose(t).pelvis)
      return Math.atan2(spine.dot(toFirst), spine.z) * (180 / Math.PI)
    }
    // Leaned over most as that first step lands, he is already coming up at the second.
    assert.ok(lean(first) > 36 && lean(first) < 50, 'lean at the first step ' + lean(first))
    assert.ok(lean(second) > 28 && lean(second) < 50, 'lean at the second step ' + lean(second))
    for (let t = finish; t < second; t += 1 / 60)
      assert.ok(lean(t + 1 / 60) - lean(t) < 7.5, 'chest snaps forward at ' + t)
    // He bends as his legs push him toward first, not before. While he
    // has barely left his spot he still has only the lean of his finish, with
    // his hips up. His first steps stay low and drive back at the ground: feet
    // lifted high over ground he is hardly covering look like marching
    // on the spot.
    const spot = poseAt(actor.track, 0).position
    const gone = (t) => poseAt(actor.track, t).position.distanceTo(spot)
    const hips = pose(finish).pelvis.z
    for (let t = finish; gone(t) < 2 && t < finish + 2; t += 1 / 120) {
      const now = pose(t)
      const at = ' after ' + gone(t).toFixed(2) + ' m'
      if (gone(t) < 0.25) {
        assert.ok(lean(t) < 29, 'leaning ' + lean(t) + at)
        assert.ok(hips - now.pelvis.z < 0.03, 'hips down ' + (hips - now.pelvis.z) + at)
      }
      if (gone(t) < 0.5) assert.ok(lean(t) < 39, 'leaning ' + lean(t) + at)
      if (gone(t) > 1)
        for (const leg of now.legs) assert.ok(leg.ankle.z < 0.45, 'foot up ' + leg.ankle.z + at)
    }
    // Through the first ~10 steps out of the box, momentum builds smoothly
    // rather than snapping off frame 1, the pelvis pitches forward with the
    // torso instead of folding over a vertical belt, and the arms pump actively.
    const startSpeed =
      poseAt(actor.track, finish + 0.05).position.distanceTo(poseAt(actor.track, finish - 0.05).position) / 0.1
    assert.ok(startSpeed < 1.3, 'batter starts too fast at swing finish: ' + startSpeed.toFixed(2) + ' m/s')
    let peakPitch = 0, peakLean = 0, minPelvisZ = Infinity, maxArmSwing = 0
    for (let dt = 0.05; dt <= 1.2 && finish + dt < play.duration; dt += 1 / 60) {
      const p = pose(finish + dt)
      peakPitch = Math.max(peakPitch, p.hipPitch ?? 0)
      peakLean = Math.max(peakLean, lean(finish + dt))
      minPelvisZ = Math.min(minPelvisZ, p.pelvis.z)
      maxArmSwing = Math.max(maxArmSwing, Math.abs(p.arms[0].hand.clone().sub(p.arms[1].hand).dot(toFirst)))
    }
    assert.ok(peakPitch > 0.18, 'pelvis stays vertical during box exit: ' + peakPitch.toFixed(3))
    assert.ok(peakLean < 49, 'torso folds too far at waist: ' + peakLean.toFixed(1) + ' deg')
    assert.ok(hips - minPelvisZ < 0.095, 'pelvis drops into a squat: ' + (hips - minPelvisZ).toFixed(3) + ' m')
    assert.ok(maxArmSwing > 0.7, 'arms fail to pump in opposition out of the box: ' + maxArmSwing.toFixed(2) + ' m')
  })
}

test('at least one hitter runs a ball out, so the first steps are checked', () => {
  assert.ok(ranOut > 0, 'no play in the replay has a hitter leaving the box')
})
