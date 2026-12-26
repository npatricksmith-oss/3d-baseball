import assert from 'node:assert/strict'
import test from 'node:test'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'

// A joint that changes its speed by this much between two pictures (m/s, at 60 a
// second) is seen as a jerk, unless the ball or the ground stops it.
const JERK = { pelvis: 0.9, neck: 1.2, elbow: 2.6, hand: 4.5 }
// Jerks in a thousand pictures, over every ball in play. Before the motion was drawn
// as whole curves (PR #896) these were 16, 14, 22 and 28. Now they are 1.5, 2, 2 and 3.
const MOST = { pelvis: 4, neck: 4, elbow: 5, hand: 7 }
const STEP = 1 / 60

test('hips, trunk and arms move without jerks from one picture to the next', async (ctx) => {
  const jerks = { pelvis: 0, neck: 0, elbow: 0, hand: 0 }
  let frames = 0
  for (const { park, plays } of await wholeGames([5, 6])) {
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay').slice(0, 12)) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      const { contact } = info.timing
      const throwTimes = (actor) => info.events.filter((e) => e.actor === actor && e.throwAt != null).map((e) => e.throwAt)
      // The pitcher and the catcher only when the ball comes to them, and the hitter after his swing.
      const men = play.actors.filter((a) => !a.fielding || (a.id & 127) > 2 || info.events.some((e) => e.actor === a))
      for (const actor of men) {
        const throws = throwTimes(actor)
        let last = null
        let speed = null
        const from = actor.fielding ? 0 : contact + 0.4
        for (let t = from; t < play.duration; t += STEP) {
          const pose = momentAt(play, t, info, park).poseOf(actor)
          const now = { pelvis: [pose.pelvis], neck: [pose.neck], elbow: pose.arms.map((a) => a.elbow), hand: pose.arms.map((a) => a.hand) }
          const moved = last && Object.fromEntries(Object.entries(now).map(([k, v]) => [k, v.map((p, i) => p.clone().sub(last[k][i]).divideScalar(STEP))]))
          // The arm of a throw is the fastest thing on the field.
          const throwing = throws.some((at) => Math.abs(t - at) < 0.18)
          if (speed) {
            frames++
            for (const [k, v] of Object.entries(moved)) {
              if (throwing && (k === 'elbow' || k === 'hand')) continue
              jerks[k] += v.filter((p, i) => p.distanceTo(speed[k][i]) > JERK[k]).length
            }
          }
          speed = moved
          last = now
        }
      }
    }
  }
  assert.ok(frames > 20000, `only ${frames} pictures`)
  for (const [k, n] of Object.entries(jerks)) {
    const rate = (1000 * n) / frames
    ctx.diagnostic(`${k}: ${rate.toFixed(1)} jerks in a thousand pictures`)
    assert.ok(rate < MOST[k], `${k}: ${rate.toFixed(1)} jerks in a thousand pictures, at most ${MOST[k]}`)
  }
})
