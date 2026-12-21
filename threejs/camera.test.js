import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { PerspectiveCamera } from 'three'
import { framing, shotAt } from './camera.js'
import { exportReplay } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const defaultReel = JSON.parse(readFileSync('public/replay.json'))
// Scan exported reels and innings by play shape rather than fixed plays (rule 9).
const sample = [
  defaultReel,
  ...[4, 11, 28, 97].map((seed) => exportReplay(seed)),
  exportReplay(1, 1),
  exportReplay(6, 1),
  exportReplay(18, 1),
]

function pitchDegrees({ position, target }) {
  const dz = target.z - position.z
  const horiz = Math.hypot(target.x - position.x, target.y - position.y)
  return (Math.atan2(dz, horiz) * 180) / Math.PI
}

test('Broadcast cuts to the overhead field camera after contact instead of side or follow', (t) => {
  let batted = 0
  let postContact = 0
  let noCatch = 0
  let longGaps = 0
  for (const { plays } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      batted++
      assert.equal(shotAt('broadcast', timing.contact, timing, events).mode, 'duel')
      const earlyCut = Math.min(timing.finish + 0.63, (events[0]?.at ?? Infinity) - 0.37)
      if (timing.contact + 0.19 < earlyCut) {
        postContact++
        assert.equal(shotAt('broadcast', timing.contact + 0.19, timing, events).mode, 'field')
      }
      if (!events.length) noCatch++
      for (const [i, event] of events.entries()) {
        const from = i ? events[i - 1].throwAt : timing.finish + 0.63
        if (event.at - from > 1.93) {
          longGaps++
          const mid = (from + event.at - 1.25) / 2
          if (mid >= timing.contact + 0.19 && mid < event.at - 1.25)
            assert.equal(shotAt('broadcast', mid, timing, events).mode, 'field')
        }
      }
      for (let time = timing.contact + 0.19; time <= play.duration; time += 1 / 30) {
        const shot = shotAt('broadcast', time, timing, events)
        assert.notEqual(shot.mode, 'side')
        assert.notEqual(shot.mode, 'follow')
        assert.ok(shot.mode === 'field' || shot.mode === 'fielder')
        if (!events.length) assert.equal(shot.mode, 'field')
      }
    }
  }
  assert.ok(batted, 'need batted balls')
  assert.ok(postContact, 'need batted balls with a post-contact window')
  assert.ok(noCatch, 'need batted balls with no recorded catch (fouls or home runs)')
  assert.ok(longGaps, 'need long ball-flight gaps before a catch or throw')
  t.diagnostic(`${batted} batted balls, ${noCatch} with no catch, ${longGaps} long flight gaps`)
})

test('Broadcast overhead shots angle downward toward the field and keep players in view', (t) => {
  const camera = new PerspectiveCamera(39, 16 / 9, 0.1, 500)
  camera.up.set(0, 0, 1)
  let highFlies = 0
  let noCatchHigh = 0
  let framesChecked = 0
  for (const { plays, park } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      const isHigh = play.ball.some(([, point]) => point[2] > 10)
      if (!isHigh) continue
      highFlies++
      if (!events.length) noCatchHigh++
      for (const aspect of [16 / 9, 4 / 3, 390 / 662]) {
        for (let time = timing.contact + 0.19; time <= play.duration; time += 0.2) {
          const shot = shotAt('broadcast', time, timing, events)
          if (shot.mode !== 'field') continue
          const frame = framing(play, time, shot, aspect, events, { base: park.base })
          assert.equal(frame.target.z, 0)
          const pitch = pitchDegrees(frame)
          assert.ok(pitch < -30, `expected downward pitch < -30 deg, got ${pitch.toFixed(1)} deg`)
          camera.aspect = aspect
          camera.fov = frame.fov
          camera.position.copy(frame.position)
          camera.lookAt(frame.target)
          camera.updateProjectionMatrix()
          camera.updateMatrixWorld()
          for (const actor of play.actors) {
            const pos = poseAt(actor.track, time).position
            // Ignore a fielder who has drifted past home plate into foul/dugout space.
            if (pos.y < 0 || aspect < 1) continue
            const projected = pos.clone().project(camera)
            assert.ok(
              Math.abs(projected.x) < 1 && Math.abs(projected.y) < 1 && Math.abs(projected.z) < 1,
              `aspect ${aspect} at ${time.toFixed(2)}s lost actor ${actor.id} at ${pos.toArray()}`,
            )
          }
          framesChecked++
        }
      }
    }
  }
  assert.ok(highFlies, 'need high flies or pop-ups above 10 m')
  assert.ok(noCatchHigh, 'need high balls with no catch (fouls or home runs)')
  t.diagnostic(`${highFlies} high flies (${noCatchHigh} uncaught), ${framesChecked} frames checked`)
})

test('explicit side and follow inspection views remain unchanged', (t) => {
  let tested = 0
  for (const { plays, park } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      const t = timing.contact + 0.3
      assert.deepEqual(shotAt('side', t, timing, events), { mode: 'side', index: 0 })
      assert.deepEqual(shotAt('follow', t, timing, events), { mode: 'follow', index: 0 })
      const ball = ballAt(play.ball, t)
      const frame = framing(play, t, { mode: 'follow' }, 16 / 9, events, { base: park.base, ball })
      assert.deepEqual(frame.target, ball)
      tested++
    }
  }
  assert.ok(tested, 'need batted balls to verify inspection cameras')
  t.diagnostic(`${tested} batted balls checked`)
})
