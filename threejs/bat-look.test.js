// The drawn bat and the bat of the game (bat-look.js).
import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { drawnBat } from './bat-look.js'
import { checkedSwings, exportReplay } from './replay-fixtures.js'
import { review } from './review.js'
import { batAt } from './tracks.js'

const HZ = 100
const point = (track, t, along) => {
  const { position, rotation } = batAt(track, t)
  return position.clone().addScaledVector(new V(1, 0, 0).applyQuaternion(rotation), along)
}
// His hands, and near the end of the barrel (m from the knob).
const HANDS = 0.095
const BARREL = 0.8
// His hands have left the place where he waits this long after the start (s).
const LEFT = 0.06

function quickest(track, times, along) {
  const at = times.map((t) => point(track, t, along))
  return Math.max(...at.slice(1, -1).map((p, i) =>
    at[i + 2].clone().add(at[i]).addScaledVector(p, -2).length() * HZ * HZ))
}

const swings = [...exportReplay(1).plays, ...checkedSwings].filter((play) => {
  const { batting } = review(play)
  return batting && !batting.take && play.bat?.length > 1
})

test('from the start of the swing to well after contact the drawn bat is the bat of the game', () => {
  let seen = 0
  for (const play of swings) {
    const { launch, contact } = review(play).batting
    // One who holds up stops his bat before it is there.
    if (play.bat.at(-1)[0] < contact) continue
    seen++
    for (let dt = launch + LEFT - contact; dt < 0.085; dt += 1 / HZ)
      for (const along of [0, BARREL]) {
        const apart = point(drawnBat(play), contact + dt, along).distanceTo(point(play.bat, contact + dt, along))
        assert.ok(apart < 1e-6, `play ${play.index}: ${(1000 * apart).toFixed(1)} mm apart ${dt.toFixed(3)} s from contact`)
      }
  }
  assert.ok(seen, 'no swing in the reel')
})

test('the drawn hands stay near those of the game and never jerk', () => {
  let held = 0
  for (const play of swings) {
    const { launch, contact } = review(play).batting
    const end = Math.min(contact + 0.3, play.bat.at(-1)[0])
    if (play.bat.at(-1)[0] < contact) held++
    const times = []
    for (let t = launch - 0.1; t < end; t += 1 / HZ) times.push(t)
    const drawn = drawnBat(play)
    for (const t of times) {
      const apart = point(drawn, t, HANDS).distanceTo(point(play.bat, t, HANDS))
      assert.ok(apart < 0.16, `play ${play.index}: hands ${(100 * apart).toFixed(0)} cm from the game's at ${t.toFixed(2)} s`)
    }
    const [game, ours] = [play.bat, drawn].map((track) => quickest(track, times, HANDS))
    assert.ok(ours < 1.25 * game + 30, `play ${play.index}: his hands change speed by ${ours.toFixed(0)} m/s², ${game.toFixed(0)} in the game`)
  }
  assert.ok(held, 'nobody holds up')
})
