import assert from 'node:assert/strict'
import test from 'node:test'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'

// A man who takes a throw at a base and throws it on turns over his foot. He does
// not go round the ball in a circle to keep it in front of his chest, which took
// his neck to 18 m/s on a hurried double play. Nobody runs faster than about 10.
test('a man who throws it on from a base turns without a leap of his body', async () => {
  let turns = 0
  for (const { plays, park } of await wholeGames([1, 2, 3, 4, 6, 15, 16]))
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      for (const e of info.events) {
        if (!e.bag || !e.receive || e.throwAt == null || e.throwAt - e.at > 0.7 || (e.actor.id & 127) < 3) continue
        turns++
        let last = null
        for (let t = e.at - 0.1; t < e.throwAt + 0.1; t += 1 / 60) {
          const { neck } = momentAt(play, t, info, park).poseOf(e.actor)
          const speed = last ? neck.distanceTo(last) * 60 : 0
          assert.ok(speed < 9, `play ${recorded.index} fielder ${e.actor.id}, t=${t.toFixed(2)}: his neck moves at ${speed.toFixed(1)} m/s`)
          last = neck.clone()
        }
      }
    }
  assert.ok(turns > 2, `only ${turns} turns at a base`)
})
