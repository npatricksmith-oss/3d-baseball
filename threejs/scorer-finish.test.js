import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { wholeGame } from './replay-fixtures.js'
import { finishRunners } from './runner-finish.js'
import { finishScorers, scorers, scorersDone, SCORER_WALK_MPS } from './scorer-finish.js'
import { playerPose } from './defense.js'
import { swingPose } from './swing.js'
import { dugoutSpecs } from './dugouts.js'
import { review } from './review.js'
import { runnerDots } from './scoreboard.js'
import { groundDistance, poseAt } from './tracks.js'
import { umpireSignals, umpireSpot } from './umpires.js'

const games = [1, 2, 3, 4].map(wholeGame)
const shown = games.flatMap(({ plays, park }) => plays.flatMap((raw, i) => {
  const before = finishRunners(raw, park.base)
  const play = finishScorers(before, park, plays[i + 1])
  return play.actors.filter((a) => a.scoredAt != null)
    .map((actor) => ({ raw, before, play, park, actor, label: `${raw.summary} (${raw.index}, ${actor.id})` }))
}))
const at = (track, t) => poseAt(track, t).position

test('every man who scores is found and nobody else moves', () => {
  let runs = 0
  for (const { plays, park } of games) for (const [i, raw] of plays.entries()) {
    const { before, after } = raw.pitch
    const side = before.top ? 0 : 1
    const scored = after.score[side] - before.score[side]
    const play = finishScorers(raw, park, plays[i + 1])
    const moved = play.actors.filter((a) => a.scoredAt != null)
    assert.equal(moved.length, scorers(raw).length)
    assert.ok(moved.length >= scored, raw.summary)
    for (const [j, actor] of play.actors.entries())
      if (actor.scoredAt == null) assert.equal(actor, raw.actors[j])
      else assert.equal(actor.recorded, raw.actors[j].track)
    runs += scored
  }
  assert.ok(runs)
})

test('he goes through the plate, slows to a walk and heads for his own dugout', () => {
  const seen = new Set()
  for (const { raw, park, play, actor, label } of shown) {
    const { track, recorded, scoredAt } = actor
    const end = track.at(-1)[0]
    for (const k of recorded.filter(([t]) => t <= scoredAt)) assert.deepEqual(at(track, k[0]), new V(...k[1]), label)
    // One who slides across the plate has crossed it before he is up again.
    const slide = raw.slides?.find((s) => s.runner === actor.id && s.base === 4)
    const crossing = slide?.start ?? scoredAt - 0.01
    const plate = Math.min(...track.filter(([t]) => t >= crossing).flatMap(([t]) =>
      [0, 0.01, 0.02, 0.03, 0.04].map((dt) => at(track, t + dt).length())))
    assert.ok(plate < 0.1, `${label} misses the plate by ${plate}`)
    // He never stops short, speeds up or jumps.
    let fastest = Infinity
    const speed = (t) => (groundDistance(track, t + 0.1) - groundDistance(track, t)) / 0.1
    const dugout = dugoutSpecs(park)[(actor.id >> 8) & 1]
    // One who slid gets up first, and needs a second to reach a walk.
    const walking = scoredAt + (slide ? 1.1 : 0.1)
    for (let t = walking; t < end - 0.1; t += 0.1) {
      const v = speed(t)
      const left = at(track, t).distanceTo(dugout.threshold)
      assert.ok(v < fastest + 0.1, `${label} speeds up to ${v}`)
      fastest = Math.min(fastest, Math.max(v, SCORER_WALK_MPS))
      if (left > 1.5) assert.ok(v > 1.5, `${label} slows to ${v}`)
    }
    const far = at(track, end)
    const home = !raw.pitch.before.top
    seen.add(home)
    // With enough time he is on his own side, and he gets there past the plate.
    if (end - scoredAt > 8) assert.ok(home ? far.x > 5 : far.x < 0, `${label} ends at ${far.x}`)
    if (home) assert.ok(track.every(([t, [x]]) => t <= scoredAt || x > -1), label)
    assert.ok(end >= play.duration || far.distanceTo(dugout.threshold) < 0.1, label)
    assert.ok(scorersDone(play) >= end)
  }
  assert.equal(seen.size, 2, 'need runs by both clubs')
})

test('visitors go behind the plate umpire and all keep clear of the others', () => {
  let around = 0
  let close = 0
  for (const { raw, park, play, actor, label } of shown) {
    const steps = dugoutSpecs(park)[(actor.id >> 8) & 1].threshold
    let room = Infinity
    const { events } = review(play)
    const signals = umpireSignals(play, events, park.base)
    let past = false
    for (let t = actor.scoredAt; t <= actor.track.at(-1)[0]; t += 0.05) {
      const p = at(actor.track, t)
      if (p.length() < 1) { past = true; continue }
      const umpire = umpireSpot(0, play, t, events, signals, park.base).position
      assert.ok(p.distanceTo(umpire) > 0.7, `${label} meets the umpire at ${t}`)
      // Coming down the line he may still be level with the umpire behind the plate.
      if (past && raw.pitch.before.top && Math.abs(p.x - umpire.x) < 0.1) {
        around++
        assert.ok(p.y < umpire.y - 1, `${label} passes in front of the umpire`)
      }
      // Men who scored together go down the same dugout steps.
      if (p.distanceTo(steps) < 1.5) continue
      for (const other of play.actors) if (other.id !== actor.id) {
        const gap = p.distanceTo(at(other.track, t))
        assert.ok(gap > 0.3, `${label} meets ${other.id} at ${t}`)
        room = Math.min(room, gap)
      }
    }
    if (room < 0.7) close++
  }
  // Now and then a pitcher runs to back up home at the scorer's shoulder,
  // and no way past keeps them farther apart. That must stay the exception.
  assert.ok(close < shown.length / 6, `${close} of ${shown.length} come within 0.7 m of another man`)
  assert.ok(around, 'nobody passed behind the umpire')
})

test('the calls and the score box do not change', () => {
  for (const { before, play, park, label } of shown) {
    const calls = (p) => umpireSignals(p, review(p).events, park.base)
    assert.deepEqual(calls(play), calls(before), label)
    for (let t = 0; t < play.duration; t += 0.25)
      assert.deepEqual(runnerDots(play, t, false, park.base), runnerDots(before, t, false, park.base), label)
  }
})

test('his body follows him and a planted shoe stays put', () => {
  let planted = 0
  for (const { play, park, actor, label } of shown) {
    const { batting, timing, events } = review(play)
    const batter = actor.id === play.batter
    const contact = timing?.contact ?? events[0]?.at ?? play.ball.at(-1)[0]
    const pose = (t) => batter ? swingPose(play, actor, t, batting, park.base)
      : playerPose(play, actor, t, contact, events, park.base)
    const mirror = (s) => batter ? s.mirror : 1
    let last
    const end = Math.min(actor.track.at(-1)[0], actor.scoredAt + 6)
    for (let t = actor.scoredAt; t < end; t += 1 / 60) {
      const now = pose(t)
      const hips = now.pelvis.clone()
      hips.x *= mirror(now)
      assert.ok(hips.setZ(0).distanceTo(at(actor.track, t)) < 0.6, `${label} leaves his route at ${t}`)
      for (const [i, leg] of now.legs.entries()) {
        const was = last?.legs[i]
        if (was && Math.max(leg.ankle.z, was.ankle.z) < 0.1) {
          planted++
          assert.ok(leg.ankle.distanceTo(was.ankle) < 0.06, `${label} skates ${leg.ankle.distanceTo(was.ankle)} at ${t}`)
        }
      }
      last = now
    }
  }
  assert.ok(planted > 100)
})
