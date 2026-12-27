import assert from 'node:assert/strict'
import test from 'node:test'
import { targetPlan } from './throw-target.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'

const DEG = 180 / Math.PI
// The furthest back that he leans from the ball as he catches it, in degrees.
const MOST_BACK = 20
// A ball farther to the side of the bag than this, in metres, he reaches for across his
// body with one foot on the bag. Then he may bend more.
const BESIDE = 0.6

test('a man who waits for a throw shows his glove and does not lean back from a ball close to him', async () => {
  let waits = 0
  let catches = 0
  for (const { plays, park } of await wholeGames([21, 24, 25])) {
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      const pose = (actor, t) => momentAt(play, t, info, park).poseOf(actor)
      const name = (e, t) => `${recorded.summary}: fielder ${e.actor.id & 127} at ${t.toFixed(2)}`
      for (const event of info.events) {
        if (!event.actor.fielding || event.diving || !event.incoming?.lengthSq()) continue
        const plan = targetPlan(event.actor, info.events)
        if (plan?.event === event) {
          waits++
          // From when his hands are up until the glove goes to the ball, it stays in front of his chest.
          for (let t = plan.up; t < event.at - 0.4; t += 0.05) {
            const now = pose(event.actor, t)
            const glove = now.arms[now.gloveArm].hand
            const height = (glove.z - now.pelvis.z) / (now.neck.z - now.pelvis.z)
            assert.ok(height > 0.2, `${name(event, t)}: his glove hangs down (${height.toFixed(2)} of the way up his trunk)`)
          }
        }
        if (!event.bag) continue
        const toward = event.incoming.clone().setZ(0).normalize()
        const wide = event.point.clone().sub(event.bag).setZ(0)
        if (wide.addScaledVector(toward, -wide.dot(toward)).length() > BESIDE) continue
        const { neck, pelvis } = pose(event.actor, event.at)
        const spine = neck.clone().sub(pelvis)
        const back = -Math.atan2(spine.dot(toward), spine.z) * DEG
        catches++
        assert.ok(back < MOST_BACK, `${name(event, event.at)}: leans back ${back.toFixed(0)} degrees`)
      }
    }
  }
  assert.ok(catches > 20, `only ${catches} catches at a base`)
  assert.ok(waits > 15, `only ${waits} throws`)
})
