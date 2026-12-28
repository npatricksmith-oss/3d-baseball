import assert from 'node:assert/strict'
import test from 'node:test'
import { across, forward, turn } from './axes.js'
import { restsFrom } from './at-ease.js'
import { moverMotion } from './change-steps.js'
import { soleHeight, studShift } from './legs.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { sideChangePose } from './side-change.js'
import { poseAt } from './tracks.js'

// Undo the heel roll: measure the same point on the turf, not the ankle
// swinging round it. Count low passes separately from actual contact.
function shoe({ ankle, heel, toe }) {
  return {
    ankle,
    gap: ankle.z - soleHeight(heel),
    mark: ankle.clone().addScaledVector(forward(toe), -studShift(heel)).setZ(0),
  }
}

test('outfielders taking a fly on the move lift into their final prints and stay on them', async ctx => {
  let stops = 0, planted = 0, settled = 0
  for (const { plays, park } of await wholeGames([1, 2, 3, 4])) {
    for (const [i, raw] of plays.entries()) {
      if (!raw.catches?.some(c => (c.id & 127) >= 7 && c.throwAt == null)) continue
      const play = stagedPlay(raw, park, plays[i + 1])
      const info = review(play)
      for (const event of info.events) {
        const { actor, at, terminal, caughtInAir, diving, throwAt } = event
        if (!terminal || !caughtInAir || diving || event.riseAt || throwAt != null ||
            (actor.id & 127) < 7 || actor.leavesAt != null) continue
        const track = actor.track
        const stop = track.at(-1)[0]
        const left = seconds => poseAt(track, stop - seconds).position.distanceTo(poseAt(track, stop).position)
        if (stop <= at || left(0.5) < 0.05 || left(0.08) > 0.05) continue
        const end = Math.min(play.duration, restsFrom(play, actor, info.events))
        // Test the approach to a high catch for true contact too.
        // Count low passes only as he brakes, away from full strides.
        const braking = Math.max(stop - 0.5, at - 0.2)
        const start = Math.min(braking, at - 0.15)
        const pose = t => momentAt(play, t, info, park).poseOf(actor)
        const where = play.summary + ' at ' + stop
        const first = pose(start)
        let prev = first.legs.map(shoe), low = 0, height = first.pelvis.z
        for (let frame = 1; start + frame / 120 <= end; frame++) {
          const t = start + frame / 120
          const { legs, pelvis } = pose(t)
          const feet = legs.map(shoe)
          assert.ok(Math.abs(pelvis.z - height) < 0.025, 'hip jump ' + where)
          height = pelvis.z
          for (const [j, foot] of feet.entries()) {
            const before = prev[j]
            const travel = foot.mark.distanceTo(before.mark)
            assert.ok(foot.gap >= -1e-6, 'below ground ' + where)
            if (t >= braking) assert.ok(foot.ankle.distanceTo(before.ankle) < 0.14, 'shoe jump ' + where)
            if (t >= braking && Math.max(foot.gap, before.gap) < 0.01) low += travel
            if (Math.max(foot.gap, before.gap) < 1e-6) {
              assert.ok(travel < 0.001, 'planted stud moved ' + where)
              planted++
            }
            if (t > stop + 0.8) {
              assert.ok(foot.gap < 1e-6 && travel < 0.001, 'still stepping ' + where)
              settled++
            }
          }
          prev = feet
        }
        assert.ok(low < 0.08, 'shoes skimmed ' + low + ' m, ' + where)
        assert.deepEqual(pose(start).legs, first.legs, 'reverse seek ' + where)
        stops++
      }
    }
  }
  assert.ok(stops && planted && settled)
  ctx.diagnostic(`${stops} stops, ${planted} planted pairs, ${settled} settled shoes`)
})

const span = samples => Math.max(...samples) - Math.min(...samples)

test('a walk transfers weight without a large belt swing or dragging the planted shoe', () => {
  for (const speed of [1.05, 1.35, 1.65]) for (const way of [-2.4, 0.6]) for (const stature of [0.93, 1.1]) {
    const actor = { id: 8, fielding: true, physique: { stature } }
    const mover = { actor, from: forward(way).multiplyScalar(0), to: forward(way).multiplyScalar(speed * 5.24),
      speed, depart: 0, arrive: 6, finalFacing: way }
    const shift = [], yaw = [], tilt = []
    let prev = [], plants = 0, swings = 0
    for (let frame = 0; frame <= 720; frame++) {
      const t = frame / 120
      const { pelvis, hips, legs } = sideChangePose(mover, t)
      const feet = legs.map(shoe)
      for (const [j, foot] of feet.entries()) {
        assert.ok(foot.gap >= -1e-6)
        if (foot.gap < 1e-6 && prev[j]?.gap < 1e-6) {
          assert.ok(foot.mark.distanceTo(prev[j].mark) < 0.0005)
          plants++
        }
        if (foot.gap > 0.02 && prev[j]?.gap <= 0.02) swings++
      }
      prev = feet
      if (t < 1 || t > 5) continue
      const belt = legs[1].hip.clone().sub(legs[0].hip)
      tilt.push(Math.atan2(belt.z, Math.hypot(belt.x, belt.y)))
      shift.push(pelvis.clone().sub(moverMotion(mover, t).position).dot(across(way)))
      yaw.push(turn(way, hips, 1) - way)
    }
    assert.ok(plants > 500 && swings >= 6)
    assert.ok(span(shift) > 0.025 && span(shift) < 0.05)
    assert.ok(span(yaw) > 0.09 && span(yaw) < 0.19)
    assert.ok(span(tilt) > 0.1 && span(tilt) < 0.23)
  }
})
