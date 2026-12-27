import assert from 'node:assert/strict'
import test from 'node:test'
import { isFlip } from './defense.js'
import { momentAt, stagedPlay } from './moment.js'
import { angle, forward } from './motion.js'
import { gamesUntil } from './movement-fixtures.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Pitchers who go toward first with a ball hit back to them, and then throw it there (#258).
const cache = new WeakMap()
function comebackers(game) {
  if (cache.has(game)) return cache.get(game)
  const found = []
  for (const recorded of game.plays) {
    if (!recorded.catches?.some((c) => (c.id & 127) === 1)) continue
    const play = stagedPlay(recorded, game.park)
    const info = review(play)
    const { timing, events } = info
    const e = timing && events[0]
    if (!e || (e.actor.id & 127) !== 1 || e.throwAt == null || !e.target || e.diving || e.throwAt - e.at < 1.4) continue
    const at = (t) => poseAt(e.actor.track, t).position
    const toward = forward(angle(e.target))
    if (at(e.throwAt).sub(at(e.at)).dot(toward) < 4) continue
    // At a run, not with a slow shuffle into the throw.
    if (at(e.throwAt - 0.2).sub(at(e.throwAt - 0.7)).dot(toward) / 0.5 < 3.4) continue
    found.push({
      e, toward,
      // A hard throw from as low down is a sidearm one.
      toss: isFlip(play, e),
      // As it is drawn: he can still be on the mound when he takes the ball.
      pose: (t) => momentAt(play, t, info, game.park).poseOf(e.actor),
      label: `play ${recorded.index}`,
    })
  }
  cache.set(game, found)
  return found
}
const games = await gamesUntil([1, 2, 3, 4], [
  (game) => comebackers(game).some(({ toss }) => toss),
  (game) => comebackers(game).some(({ toss }) => !toss),
], 100, wholeGames)
const all = games.flatMap(comebackers)

test('a pitcher with time in hand turns and runs at first with the ball', () => {
  assert.ok(all.some(({ toss }) => toss), 'no pitcher runs at first and tosses it')
  assert.ok(all.some(({ toss }) => !toss), 'no pitcher runs at first and throws it overhand')
  for (const { e, toward, toss, pose, label } of all) {
    // An overhand throw starts side-on, so there he is done running sooner.
    for (let t = e.at + 0.7; t < e.throwAt - (toss ? 0.2 : 0.55); t += 0.05) {
      const { legs, arms } = pose(t)
      const hips = legs[1].hip.clone().sub(legs[0].hip).setZ(0).normalize()
      const chest = arms[1].shoulder.clone().sub(arms[0].shoulder).setZ(0).normalize()
      // Square to his way, his hips and shoulders lie across it.
      for (const [name, line] of Object.entries({ hips, chest }))
        assert.ok(Math.abs(line.dot(toward)) < 0.6, `${label}: his ${name} are side-on at ${(t - e.at).toFixed(2)} s`)
    }
  }
})
