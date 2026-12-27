import assert from 'node:assert/strict'
import test from 'node:test'
import { receivingStance } from './footwork.js'
import { fieldsFreely } from './fielding-body.js'
import { momentAt, stagedPlay } from './moment.js'
import { fitToBase } from './motion.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { onTheRun } from './run-throw.js'
import { ballAt } from './tracks.js'

const DEG = 180 / Math.PI

// The same throw, with the ball leaving his hand at another height.
function letGoAt(play, at, height) {
  const copy = { ...play, ball: structuredClone(play.ball) }
  const change = height - ballAt(play.ball, at).z
  for (const [t, position] of copy.ball)
    if (t >= at - 1e-4 && t < at + 0.6) position[2] += change * (1 - (t - at) / 0.6)
  return copy
}

// On film he is bent over his back leg as the arm goes back, and stands up as he unwinds: see
// MOTION-REFERENCES.md.
test('an infielder is bent as he loads a low arm and stands up as he lets the ball go', async () => {
  let throws = 0
  for (const { plays, park } of await wholeGames([21, 24])) {
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      for (const event of review(play).events) {
        if (!event.actor.fielding || (event.actor.id & 127) > 6 || !fieldsFreely(event) || !event.target || event.throwAt == null) continue
        const pace = ballAt(play.ball, event.throwAt + 0.05).distanceTo(ballAt(play.ball, event.throwAt)) / 0.05
        // One who holds the ball for a while throws from a stand.
        if (pace < 25 || event.throwAt - event.at > 2) continue
        throws++
        const seen = [1.8, 1.15].map((height) => {
          const changed = letGoAt(play, event.throwAt, height)
          const info = review(changed)
          const at = (t) => momentAt(changed, t, info, park).poseOf(event.actor)
          const pose = at(event.throwAt)
          const spine = pose.neck.clone().sub(pose.pelvis)
          const arm = pose.arms[1 - pose.gloveArm]
          return {
            bend: Math.acos(spine.z / spine.length()) * DEG,
            before: (() => {
              const loading = at(event.throwAt - 0.2)
              const back = loading.neck.clone().sub(loading.pelvis)
              return Math.acos(back.z / back.length()) * DEG
            })(),
            ball: arm.hand.distanceTo(ballAt(changed.ball, event.throwAt)),
            raised: (() => {
              const loaded = at(event.throwAt - 0.1)
              return loaded.arms[1 - loaded.gloveArm].hand.z - loaded.pelvis.z
            })(),
          }
        })
        const name = `${recorded.summary}: fielder ${event.actor.id & 127}`
        // A catcher comes up out of his crouch in his own way.
        if ((event.actor.id & 127) !== 2 && !onTheRun(event)) {
          assert.ok(seen[1].bend < 15, `${name}: bent ${seen[1].bend.toFixed(0)} degrees as he lets it go`)
          // The film is of infielders. A pitcher who starts a double play bends a little less (22 degrees in one play).
          assert.ok(seen[1].before > ((event.actor.id & 127) === 1 ? 20 : 25), `${name}: bent only ${seen[1].before.toFixed(0)} degrees before it`)
        }
        assert.ok(seen[1].raised > 0.2, `${name}: tosses a hard throw underhand`)
        assert.ok(seen[1].ball < seen[0].ball + 0.05, `${name}: his hand is ${seen[1].ball.toFixed(2)} m from the ball`)
      }
    }
  }
  assert.ok(throws > 15, `only ${throws} throws`)
})

test('on a long stretch the leg to the bag is almost straight and the hips are out toward the throw', async () => {
  let stretches = 0
  for (const { plays, park } of await wholeGames([21, 24])) {
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      for (const event of info.events) {
        if (!(event.stretchDistance > 1.5) || !receivingStance(event)?.stepThrough || receivingStance(event).early < 0.9) continue
        stretches++
        const pose = momentAt(play, event.at, info, park).poseOf(event.actor)
        // As it is drawn, with that shoe up on the bag.
        for (const leg of pose.legs) fitToBase(leg, park.base)
        const [rear] = [...pose.legs].sort((a, b) => a.ankle.distanceTo(event.bag) - b.ankle.distanceTo(event.bag))
        const [thigh, shin] = [rear.knee.clone().sub(rear.hip), rear.ankle.clone().sub(rear.knee)]
        const knee = thigh.angleTo(shin) * DEG
        const out = Math.hypot(pose.pelvis.x - event.bag.x, pose.pelvis.y - event.bag.y)
        const name = `${recorded.summary}: fielder ${event.actor.id & 127}`
        // For a ball at his shins he sits a little.
        assert.ok(knee < (event.height < 0.6 ? 30 : 25), `${name}: his knee is bent ${knee.toFixed(0)} degrees`)
        assert.ok(out > 0.6, `${name}: his hips are ${out.toFixed(2)} m from the bag`)
      }
    }
  }
  assert.ok(stretches > 5, `only ${stretches} long stretches`)
})
