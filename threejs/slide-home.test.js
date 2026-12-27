import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { wholeGames } from './replay-fixtures.js'
import { finishRunners } from './runner-finish.js'
import { easeDown } from './ease-down.js'
import { finishScorers, scorers } from './scorer-finish.js'
import { playerPose } from './defense.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Issue #135: a runner slides home on a close play. The recording has him
// touch the plate with his foot, go on over it and stop. Found by what
// happens in them: whole games are played until there are enough slides.
const NEED = 4
const shown = []
let cut = 0
for (let seed = 1; shown.length < NEED && seed < 80; seed += 4) {
  for (const { plays, park } of await wholeGames([seed, seed + 1, seed + 2, seed + 3]))
    for (const [i, raw] of plays.entries())
      for (const slide of raw.slides?.filter((s) => s.base === 4) ?? []) {
        if (slide.at == null) {
          cut++
          continue
        }
        const play = finishScorers(easeDown(finishRunners(raw, park.base), park, plays[i + 1]), park, plays[i + 1])
        shown.push({ raw, play, park, slide, label: `${raw.summary} (${raw.index}, ${slide.runner})` })
      }
}

test('a runner who slides home is one of the men who score', () => {
  assert.ok(shown.length >= NEED, `${shown.length} slides home, ${cut} cut short by an out`)
  for (const { raw, slide, label } of shown)
    assert.ok(scorers(raw).some((a) => a.id === slide.runner), label)
})

test('he is down with his foot, or his hand head first, on the plate at the touch, and slides on over it', () => {
  let drawn = 0
  for (const { play, park, slide, label } of shown) {
    const actor = play.actors.find((a) => a.id === slide.runner)
    const { timing, events } = review(play)
    const pose = (t) => playerPose(play, actor, t, timing?.contact ?? 0.3, events, park.base)
    const at = (t) => poseAt(actor.track, t).position
    const to = new V(...slide.to)
    assert.ok(at(slide.end).distanceTo(to) < 0.02, `${label} stops ${at(slide.end).distanceTo(to)} m from his place`)
    // No step of his way is faster than the one before it, and none is a jump.
    let fastest = Infinity
    for (let t = slide.at; t < slide.end - 0.1; t += 0.1) {
      const v = at(t + 0.1).distanceTo(at(t)) / 0.1
      assert.ok(v < fastest + 0.45 && v < 9, `${label} goes from ${fastest} to ${v} m/s`)
      fastest = v
    }
    // One who chose late has no room to get down (slideIn in field-slide.js).
    if (at(slide.start).length() < 1.5) continue
    drawn++
    const touch = pose(slide.at)
    assert.ok(touch.pelvis.z < 0.35, `${label}: seat ${touch.pelvis.z} m up`)
    const first = slide.headFirst ? touch.arms.map((arm) => arm.hand) : touch.legs.map((leg) => leg.ankle)
    assert.ok(first.some((p) => p.clone().setZ(0).length() < 0.3), `${label}: not on the plate`)
    assert.ok(pose(slide.end).pelvis.z < 0.35, `${label} is up before he stops`)
    assert.ok(pose(slide.up + 0.1).pelvis.z > 0.7, `${label} stays down`)
  }
  assert.ok(drawn, 'no slide had room')
})

test('up again, he walks off to his dugout from where he stopped', () => {
  for (const { play, slide, label } of shown) {
    const actor = play.actors.find((a) => a.id === slide.runner)
    assert.equal(actor.scoredAt, slide.up, label)
    const end = actor.track.at(-1)[0]
    const gone = poseAt(actor.track, end).position.distanceTo(new V(...slide.to))
    if (end > slide.up + 2) assert.ok(gone > 1, `${label} goes ${gone} m`)
  }
})
