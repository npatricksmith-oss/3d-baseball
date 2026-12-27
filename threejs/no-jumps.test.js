import assert from 'node:assert/strict'
import test from 'node:test'
import { walls } from './ease-down.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

const HZ = 60
// The largest change of speed of his neck from one picture to the next, in m/s.
// A hard throw and a lunge for a tag come to about 8. A body that jumps to
// another place comes to 15 and more.
const MOST_MPS = 10

test('the body of a man with the ball never jumps from one picture to the next', async () => {
  let men = 0
  let most = 0
  for (const { plays, park } of await wholeGames([6, 7, 9, 12]))
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      for (const actor of new Set(info.events.map((e) => e.actor))) {
        men++
        const own = info.events.filter((e) => e.actor === actor)
        const end = Math.min((own.at(-1).throwAt ?? own.at(-1).at) + 1, play.duration - 0.05)
        let last = null
        let before = null
        for (let t = own[0].at - 0.6; t < end; t += 1 / HZ) {
          const { neck } = momentAt(play, t, info, park).poseOf(actor)
          const pace = last && neck.clone().sub(last).multiplyScalar(HZ)
          const change = before ? pace.distanceTo(before) : 0
          most = Math.max(most, change)
          assert.ok(change < MOST_MPS, `play ${recorded.index} (${recorded.summary}) fielder ${actor.id & 127}, t=${t.toFixed(2)}: ${change.toFixed(1)} m/s in one picture`)
          before = pace
          last = neck.clone()
        }
      }
    }
  assert.ok(men > 100, `only ${men} men with the ball`)
  assert.ok(most > 1, 'nobody moved')
})

// The recording can stop as a man runs at the wall. He slows down in front of it.
test('nobody slows down through a wall', async () => {
  let near = 0
  for (const { plays, park } of await wholeGames([1, 2, 3, 6, 7, 9, 12])) {
    const sides = walls(park).filter((w) => w.height > 0)
    for (const recorded of plays.filter((p) => p.pitch?.call === 'InPlay')) {
      const play = stagedPlay(recorded, park)
      for (const { fielding, track, id } of play.actors) {
        const stops = recorded.actors.find((a) => a.id === id && a.fielding === fielding)?.track.at(-1)[0]
        if (!fielding || !(track.at(-1)[0] > stops)) continue
        const from = poseAt(track, stops).position
        for (const { from: [ax, ay], to: [bx, by] } of sides) {
          const long = Math.hypot(bx - ax, by - ay)
          if (!long) continue
          const off = ({ x, y }) => ((x - ax) * (by - ay) - (y - ay) * (bx - ax)) / long
          const along = ({ x, y }) => ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / long
          if (Math.abs(off(from)) > 8 || Math.abs(off(from)) < 0.01) continue
          near++
          for (let t = stops; t <= track.at(-1)[0]; t += 0.05) {
            const spot = poseAt(track, t).position
            const beside = along(spot) > 0 && along(spot) < long
            assert.ok(!beside || off(spot) * off(from) > 0, `play ${recorded.index} fielder ${id & 127} goes through the wall`)
          }
        }
      }
    }
  }
  assert.ok(near > 0, 'nobody slows down near a wall')
})
