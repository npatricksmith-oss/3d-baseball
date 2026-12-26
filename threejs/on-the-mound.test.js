import assert from 'node:assert/strict'
import test from 'node:test'
import { momentAt, stagedPlay } from './moment.js'
import { fitMound, moundHeight } from './mound.js'
import { fromTheMound } from './on-the-mound.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'

// Every ball a pitcher picks up or catches while the mound is under him.
const catches = (await wholeGames([1, 2, 3, 4, 5, 6])).flatMap(({ plays, park }) => plays.flatMap((recorded) => {
  if (!recorded.catches?.some((c) => (c.id & 127) === 1)) return []
  const play = stagedPlay(recorded, park)
  const info = review(play)
  const at = (t) => {
    const moment = momentAt(play, t, info, park)
    return { ball: moment.ball.clone(), body: moment.poseOf(play.actors.find((a) => a.fielding && (a.id & 127) === 1)), time: moment.playTime }
  }
  return info.events
    .filter((e) => (e.actor.id & 127) === 1 && e.at > 0 && moundHeight(e.point.x, e.point.y, park) > 0.05)
    .map((event) => ({ event, seen: fromTheMound(play, info.events, info.timing?.contact, park), at, park, label: `play ${recorded.index} at ${event.at.toFixed(2)}` }))
}))

test('a pitcher on the mound has the ball in his glove or his hand, as it is drawn', () => {
  assert.ok(catches.length, 'no pitcher takes a ball on the mound')
  for (const { event, at, park, label } of catches)
    for (let t = event.at; t < Math.min(event.at + 1.2, event.throwAt ?? Infinity) - 0.001; t += 0.05) {
      const { ball, body, time } = at(t)
      fitMound(body, park, time)
      const gap = Math.min(...body.arms.map(({ hand }) => hand.clone().setZ(hand.z + body.moundLift).distanceTo(ball)))
      assert.ok(gap < 0.1, `${label}: the ball is ${gap.toFixed(2)} m from his hands ${(t - event.at).toFixed(2)} s after he has it`)
    }
})

test('he goes from the pitch to the ball without a jump', () => {
  for (const { event, at, label } of catches) {
    let [last, before] = [null, null]
    for (let t = 0.3; t < event.at + 0.5; t += 1 / 60) {
      const { body } = at(t)
      const now = [body.pelvis, body.neck, ...body.legs.map((l) => l.ankle)].map((v) => v.clone())
      if (before) now.forEach((v, i) => {
        const jerk = v.clone().add(before[i]).addScaledVector(last[i], -2).length()
        // A shoe stops dead where it lands, and a quick step after a hard ball starts as suddenly.
        assert.ok(jerk < (i < 2 ? 0.07 : 0.14), `${label}: ${['hips', 'neck', 'left foot', 'right foot'][i]} jump ${(100 * jerk).toFixed(0)} cm at ${t.toFixed(2)}`)
      })
      ;[before, last] = [last, now]
    }
  }
})

// Seen from the dirt he stands on, the play must stay the same play. The slope once made
// the ball in his glove look like one that comes up with a man who was down, and he caught
// a chop at the height of his head in a split.
test('the slope of the mound does not put him on the ground', () => {
  let looked = 0
  for (const { event, seen, label } of catches) {
    const same = seen?.events.find((e) => e.actor === event.actor && e.at === event.at)
    if (!same) continue
    looked++
    for (const key of ['riseAt', 'throwAt', 'diving'])
      assert.equal(same[key], event[key], `${label}: ${key} is not the same from the mound`)
  }
  assert.ok(looked, 'no play is seen from the mound')
})
