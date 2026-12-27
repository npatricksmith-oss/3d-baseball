import test from 'node:test'
import assert from 'node:assert/strict'
import { dugoutSpecs } from './dugouts.js'
import { flyOut } from './fly-out-walk.js'
import { stagedPlay } from './moment.js'
import { wholeGame } from './replay-fixtures.js'
import { SCORER_ROOM_M } from './scorer-finish.js'
import { poseAt } from './tracks.js'

// Nathan, 96951/23: a batter whose fly was caught stood past first base, and the
// runner who went back to first ran through him.
const outs = [1, 2, 3, 4, 5, 6].map(wholeGame).flatMap(({ plays, park }) => plays.flatMap((raw, i) => {
  if (!flyOut(raw)) return []
  const play = stagedPlay(raw, park, plays[i + 1])
  const batter = play.actors.find((a) => a.id === play.batter)
  return batter.leavesAt == null ? [] : [{ play, park, batter, label: `${raw.summary} (${raw.index})` }]
}))
const at = (actor, t) => poseAt(actor.track, t).position.setZ(0)

test('after the catch the batter goes on to his own dugout', () => {
  assert.ok(outs.length > 20, `${outs.length} fly outs`)
  for (const { play, park, batter, label } of outs) {
    const { leavesAt, track } = batter
    const door = dugoutSpecs(park)[(batter.id >> 8) & 1].threshold
    const end = track.at(-1)[0]
    assert.ok(end > play.duration - 1 || at(batter, end).distanceTo(door) < 0.5, `${label}: he stops on his way`)
    if (end > leavesAt + 5)
      assert.ok(at(batter, end).distanceTo(door) < at(batter, leavesAt + 2).distanceTo(door), `${label}: he comes no nearer to it`)
    // He slows down from his run in steps that legs can make.
    for (let t = leavesAt; t < end - 0.2; t += 0.1) {
      const speed = (when) => at(batter, when + 0.1).distanceTo(at(batter, when)) / 0.1
      assert.ok(Math.abs(speed(t + 0.1) - speed(t)) < 1.5, `${label}: a jerk at ${t.toFixed(1)} s`)
    }
  }
})

test('he keeps clear of the runners who go back', () => {
  let met = 0
  for (const { play, batter, label } of outs)
    for (const other of play.actors.filter((a) => !a.fielding && a !== batter)) {
      met++
      for (let t = batter.leavesAt; t < batter.track.at(-1)[0]; t += 0.05) {
        const room = at(other, t).distanceTo(at(batter, t))
        assert.ok(room > SCORER_ROOM_M, `${label}: ${room.toFixed(2)} m from runner ${other.id} at ${t.toFixed(2)} s`)
      }
    }
  assert.ok(met > 10, `${met} runners`)
})
