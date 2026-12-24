import test from 'node:test'
import assert from 'node:assert/strict'
import { stopOnBases } from './base-stop.js'
import { playerPose } from './defense.js'
import { divesBack, stealSlide } from './field-slide.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

const games = await wholeGames([1, 2, 3, 4, 5, 6, 7, 8])
const all = games.flatMap(({ park, plays }) => plays.map((play) => ({ play, base: park.base })))
const distance = ([a, b], [c, d]) => Math.hypot(a - c, b - d)

function bagsOf(base) {
  const d = base / Math.SQRT2
  return [[d, d], [0, 2 * d], [-d, d]]
}

// When a man at a run is at rest on a bag one stride later. One who slides
// or dives, or who has to beat the ball to the base, may stop that quickly.
function deadStop(play, actor, base) {
  const { track, id } = actor
  if (actor.fielding || stealSlide(play, actor) || play.pivotSlide?.runner === id) return null
  if (divesBack(play).some((e) => e.runner === id) || play.slides?.some((e) => e.runner === id)) return null
  for (let i = 1; i < track.length - 1; i++) {
    const [at, spot] = track[i]
    const bag = bagsOf(base).findIndex((b) => distance(spot, b) < 0.05) + 1
    if (!bag || distance(spot, track[i + 1][1]) > 0.01) continue
    const where = (t) => poseAt(track, t).position.toArray()
    if (distance(where(at - 0.25), where(at - 0.1)) / 0.15 < 5) continue
    const ball = play.catches.some((c) => c.tags?.some((e) => e.runner === id) ||
      [c, ...(c.touches ?? [])].some((e) => e.base === bag && Math.abs(e.at - at) < 1.5))
    if (!ball) return at
  }
  return null
}

test('a runner slows down onto a base where he stops', () => {
  let found = 0
  for (const { play, base } of all) {
    const shown = stopOnBases(play, base)
    for (const [i, actor] of play.actors.entries()) {
      const label = `play ${play.index} (${play.summary}) runner ${actor.id}`
      const { track } = shown.actors[i]
      if (deadStop(play, actor, base) != null) {
        found++
        assert.equal(deadStop(shown, shown.actors[i], base), null, label + ' stops dead on the bag')
      }
      if (track === actor.track) continue
      // Only his clock changes: he keeps to his way, never gets ahead of the
      // recording, and is back on it before he goes again.
      const last = track.findIndex((knot, k) => k && knot === actor.track.at(k - track.length) &&
        track.slice(k).every((later) => actor.track.includes(later)))
      assert.ok(last > 0, label + ' never comes back to the recording')
      for (let k = 1; k < track.length; k++) {
        assert.ok(track[k][0] > track[k - 1][0], label + ' goes back in time')
        const near = Math.min(...actor.track.slice(1).map(([, b], n) => {
          const a = actor.track[n][1]
          const long = distance(a, b) ** 2
          const u = long ? Math.max(0, Math.min(1,
            ((track[k][1][0] - a[0]) * (b[0] - a[0]) + (track[k][1][1] - a[1]) * (b[1] - a[1])) / long)) : 0
          return distance(track[k][1], [a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])])
        }))
        assert.ok(near < 0.01, label + ' leaves his way')
      }
    }
  }
  assert.ok(found >= 3, 'need runners the recording stops dead on a base: ' + found)
})

test('a runner who dives back on a ball in play is laid out, with his hand on the bag', () => {
  let found = 0
  for (const { play, base } of all) {
    for (const dive of divesBack(play)) {
      if (dive === play.dive) continue
      found++
      const label = `play ${play.index} (${play.summary}) runner ${dive.runner}`
      const actor = play.actors.find((a) => a.id === dive.runner)
      const { timing, events } = review(play)
      const at = (t) => playerPose(play, actor, t, timing.contact, events, base)
      const down = at(dive.end)
      assert.ok(down.pelvis.z < 0.45, label + ' is on his feet as he gets to the bag')
      assert.ok(down.neck.z < 0.6, label + ' has his chest up as he gets to the bag')
      const reach = Math.min(...down.arms.map(({ hand }) => distance(hand.toArray(), dive.to)))
      assert.ok(reach < 0.12, label + ' has no hand at the bag: ' + reach.toFixed(2))
      let before = at(dive.leave - 0.1)
      const step = 1 / 120
      for (let t = dive.leave - 0.1 + step; t < Math.min(dive.up + 0.2, play.duration); t += step) {
        const pose = at(t)
        for (const key of ['pelvis', 'neck'])
          assert.ok(pose[key].distanceTo(before[key]) < 14 * step,
            `${label} ${key} jumps ${(t - dive.leave).toFixed(2)} s after he leaves his feet`)
        before = pose
      }
      // The foot he sets on the bag stays there as he comes up over it.
      if (dive.up + 0.01 < play.duration) {
        const [set, stood] = [at(dive.up - 0.001), at(dive.up + 0.001)].map((pose) => pose.legs[0].ankle)
        assert.ok(Math.hypot(set.x - stood.x, set.y - stood.y) < 0.002, label + ' snaps his foot as he gets up')
      }
      if (dive.up + 0.3 > play.duration) continue
      assert.ok(at(dive.up + 0.25).pelvis.z > 0.7, label + ' never gets up')
    }
  }
  assert.ok(found >= 5, 'need dives back on balls in play: ' + found)
})
