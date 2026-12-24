import assert from 'node:assert/strict'
import test from 'node:test'
import { ratingsToggles } from './keys.js'
import { profile } from './profiles.js'
import { bodyLine, menOf, ratingGroups } from './ratings.js'
import { wholeGame } from './replay-fixtures.js'

test('every pitch of an exhibition finds the ratings of its pitcher, batter and close-up fielder', () => {
  const { players, plays } = wholeGame(1)
  const byId = new Map(players.map((p) => [p.id, p]))
  let pitches = 0
  for (const play of plays) {
    const men = menOf(play, byId, 'fielder-6')
    if (play.pitch.call === 'Pickoff') continue
    pitches++
    assert.deepEqual(men.map((m) => m.job), ['In the field', 'Pitching', 'At bat'])
    const [shortstop, pitcher, batter] = men.map((m) => m.player)
    assert.equal(pitcher.name, play.pitch.pitcher)
    assert.equal(batter.name, play.pitch.batter)
    assert.equal(shortstop.side, pitcher.side)
    assert.notEqual(batter.side, pitcher.side)
    // "Follow the play" and the pitcher's own close-up add no third man.
    for (const view of [null, 'fielder', 'fielder-1']) assert.equal(menOf(play, byId, view).length, 2)
  }
  assert.ok(pitches > 0)
})

test('every rating the simulator sends has a plain name and a grade from 20 to 80', () => {
  const { players } = wholeGame(1)
  for (const player of players) {
    const groups = ratingGroups(player)
    assert.equal(groups.length, 3)
    const sent = ['pitching', 'batting', 'running', 'fielding'].flatMap((g) => Object.keys(player[g] ?? {}))
    const rows = groups.flatMap((g) => g.rows)
    assert.equal(rows.length, sent.length, player.name)
    for (const { label, grade } of rows) assert.ok(label && grade >= 20 && grade <= 80)
    assert.match(bodyLine(player), /^[5-6]'\d{1,2}" \d{3} lb$/)
  }
})

test('players are drawn with their own bodies wherever they appear', () => {
  const { players, plays } = wholeGame(1)
  const byId = new Map(players.map((p) => [p.id, p]))
  const drawn = new Map()
  for (const { actors } of plays) for (const actor of actors) {
    if (actor.playerId == null) continue
    const { stature, build } = profile(actor)
    const first = drawn.get(actor.playerId) ?? { stature, build }
    assert.deepEqual({ stature, build }, first)
    drawn.set(actor.playerId, first)
  }
  const men = [...drawn].map(([id, look]) => ({ ...byId.get(id), ...look }))
  assert.ok(men.length >= 20)
  for (const a of men) for (const b of men)
    if (a.heightM > b.heightM) assert.ok(a.stature >= b.stature, `${a.name} and ${b.name}`)
})

test('recordings without ratings show nobody, and R is ignored while typing', () => {
  assert.deepEqual(menOf({ batter: 1, actors: [{ id: 1 }, { id: 385, fielding: true }] }, new Map()), [])
  const key = { code: 'KeyR', altKey: false, metaKey: false, ctrlKey: false, shiftKey: false }
  assert.equal(ratingsToggles({ ...key, target: { tagName: 'BODY' } }), true)
  assert.equal(ratingsToggles({ ...key, target: { tagName: 'TEXTAREA' } }), false)
  assert.equal(ratingsToggles({ ...key, ctrlKey: true, target: null }), false)
})
