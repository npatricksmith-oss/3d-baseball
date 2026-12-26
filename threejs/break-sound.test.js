import assert from 'node:assert/strict'
import test from 'node:test'
import { batterIntro } from './batter-pa.js'
import { breakSound } from './break-sound.js'
import { musicCues } from './music.js'

function pitch(top, batter, call, playerId = batter) {
  const before = { inning: 2, top, outs: 0, score: [0, 0], bases: [null, null, null] }
  return { batter, duration: 1, actors: [{ id: batter, playerId }],
    pitch: { before, after: before, call } }
}
const change = { walkUpAt: 19, duration: 29 }
const out = pitch(true, 9, 'InPlay')
const first = pitch(false, 1, 'Ball')
const sounds = (plan) => musicCues(out, first, plan, 1).map(c => c.kind)

test('skipping an entire turn leaves the intermission without the name or song', () => {
  const plays = [out, first, pitch(false, 2, 'InPlay')]
  const brief = breakSound(plays, 0, change, false)
  assert.deepEqual(sounds(brief), ['change'])
  assert.equal(batterIntro(out, first, brief, 1), null)
  assert.equal(brief.duration, change.duration)
  const full = breakSound(plays, 0, change, true)
  assert.equal(full, change)
  assert.deepEqual(sounds(full), ['change', 'walkUp'])
  assert.ok(batterIntro(out, first, full, 1))
})

test('keep the introduction when only the first pitches of a turn go by', () => {
  const plays = [out, first, pitch(false, 1, 'CalledStrike'), pitch(false, 1, 'InPlay')]
  assert.equal(breakSound(plays, 0, change, false), change)
  assert.equal(breakSound(plays, 0, null, false), null)
})

test('a replacement in the same slot does not get his predecessor’s introduction', () => {
  const plays = [out, first, pitch(false, 1, 'InPlay', 300)]
  const relief = { duration: 19, walkUp: { depart: 8 }, pitchers: { relief: { depart: 2 } } }
  const brief = breakSound(plays, 0, relief, false)
  assert.equal(brief.pitchers, relief.pitchers)
  assert.equal(batterIntro(out, first, brief, 1), null)
  assert.ok(batterIntro(out, first, breakSound(plays, 0, relief, true), 1))
  assert.equal(breakSound(plays, 0, { duration: 10, walkUp: { depart: 1 } }, false), null)
})

test('a condensed live game does not promise a batter before any of his pitches qualify', () => {
  const plays = [out, first]
  assert.equal(batterIntro(out, first, breakSound(plays, 0, change, false), 1), null)
  plays.push(pitch(false, 1, 'InPlay'))
  assert.ok(batterIntro(out, first, breakSound(plays, 0, change, false), 1))
})
