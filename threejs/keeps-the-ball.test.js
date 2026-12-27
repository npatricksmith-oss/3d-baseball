import assert from 'node:assert/strict'
import test from 'node:test'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// The recording leaves the last ball of a play where it was caught. A man who
// catches it on the run takes it with him: he does not stretch back to that spot.
test('a man who keeps the ball brings it in and stays upright as he slows down', async () => {
  let catches = 0
  for (const { plays, park } of await wholeGames([1, 2, 3, 4]))
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      for (const e of info.events) {
        if (!e.caughtInAir || e.throwAt != null || e.diving || e.bag || e.riseAt || e.height < 0.9) continue
        const place = (t) => poseAt(e.actor.track, t).position
        const end = Math.min(e.at + 1.4, play.duration - 0.05)
        if (place(end).distanceTo(place(e.at)) < 1) continue
        catches++
        const label = `play ${recorded.index} fielder ${e.actor.id}`
        for (let t = e.at + 0.4; t < end; t += 0.1) {
          const { ball, poseOf } = momentAt(play, t, info, park)
          const { pelvis, neck, legs } = poseOf(e.actor)
          const spine = neck.clone().sub(pelvis)
          assert.ok(spine.z / spine.length() > Math.cos(0.8), `${label}: bent over ${(t - e.at).toFixed(1)} s after the catch`)
          assert.ok(pelvis.clone().sub(place(t)).setZ(0).length() < 0.6, `${label}: his body is away from his place`)
          assert.ok(Math.min(...legs.map((l) => l.ankle.z)) < 0.3, `${label}: both feet in the air`)
          assert.ok(ball.distanceTo(neck) < 0.85, `${label}: the ball is away from him`)
        }
      }
    }
  assert.ok(catches > 3, `only ${catches} catches on the run`)
})
