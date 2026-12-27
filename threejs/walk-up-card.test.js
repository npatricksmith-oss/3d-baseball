import assert from 'node:assert/strict'
import test from 'node:test'
import { betweenHitters, walkUpFor, walkUpIndex } from './walk-up-card.js'
import { breakSound } from './break-sound.js'
import { wholeGame } from './replay-fixtures.js'

function batter(id, top = true, slot = 1) {
  const batter = (top ? 0 : 256) + slot
  const before = { inning: 1, score: [0, 0], outs: 0, balls: 0, strikes: 0, bases: [], top }
  return {
    duration: 4, batter,
    actors: [{ id: batter, playerId: 999, fielding: true }, { id: batter, playerId: id, number: 0, country: 'DO' }],
    pitch: { before, after: { ...before }, batter: 'Hitter ' + id, batterPosition: 'CF', call: 'InPlay' },
  }
}
const box = row => ({ teams: [{ batters: [row] }, { batters: [] }] })

test('opening, ordinary and leadoff cards follow the walk and clear before the delivery', () => {
  const visitor = batter(11)
  const opener = { at: -5 }
  const ordinary = { walkUp: { depart: 1.5 }, duration: 12 }
  const sides = { walkUpAt: 9, duration: 30 }
  const plays = [visitor, batter(12, true, 2)]
  const at = (t, change, rate = 1) => walkUpIndex(plays, 0, t, visitor.duration, opener, change, rate)
  assert.equal(at(-4), 0)
  assert.equal(at(0), null)
  assert.equal(at(5, ordinary), null)
  assert.equal(at(6, ordinary), 1)
  assert.equal(at(16, ordinary), null)
  // The announcement can start immediately when a new hitter walks
  // during a pitching change, even at half speed.
  const relief = { walkUp: { depart: 17 }, duration: 27, pitchers: {} }
  assert.equal(at(20, relief, .5), null)
  assert.equal(at(21.25, relief, .5), 1)
  plays[1] = batter(21, false)
  assert.equal(at(15, sides), null)
  assert.equal(at(28, sides), 1)
  assert.equal(at(22, sides, 2), 1)
  assert.equal(at(34, sides), null)
  plays[1].pitch.call = 'Ball'
  plays.push(batter(22, false, 2))
  assert.equal(at(28, breakSound(plays, 0, sides, false)), null)
  plays[1] = visitor
  assert.equal(at(6, ordinary), null)
})

test('clear the previous hitter only after his turn and restore him on rewind', () => {
  const previous = batter(12)
  for (const arriving of [batter(14, true, 2), batter(17), batter(21, false)]) {
    assert.ok(betweenHitters(previous, arriving, previous.duration))
    assert.ok(betweenHitters(previous, arriving, previous.duration + 3))
    assert.ok(!betweenHitters(previous, arriving, previous.duration - .1))
  }
  assert.ok(!betweenHitters(previous, batter(12), previous.duration + 2))
  assert.ok(betweenHitters(previous, null, previous.duration))
  previous.pitch.call = 'Pickoff'
  assert.ok(!betweenHitters(previous, null, previous.duration))
  previous.pitch.after.outs = 3
  assert.ok(betweenHitters(previous, null, previous.duration))
  previous.pitch.after.outs = 1
  previous.pitch.call = 'Foul'
  previous.pitch.after.strikes = 2
  assert.ok(!betweenHitters(previous, null, previous.duration))
})

test('use the last completed box, preserve jersey zero and never give a substitute the old line', () => {
  const current = batter(36)
  const previous = batter(32, true, 9)
  previous.pitch.box = box({ id: 36, h: 2, ab: 4, hr: 0, rbi: 1, doubles: 1, bb: 1 })
  current.pitch.box = box({ id: 36, h: 3, ab: 5, hr: 1, rbi: 3, doubles: 1, bb: 1 })
  const game = { plays: [previous, current] }
  const card = walkUpFor(game, 1)
  assert.equal(card.number, 0)
  assert.deepEqual(Object.fromEntries(card.stats), { 'H-AB': '2-4', HR: 0, RBI: 1, BB: 1 })
  assert.match(card.fact, /Doubled/)
  game.plays[1] = batter(42)
  const sub = walkUpFor(game, 1)
  assert.deepEqual(Object.fromEntries(sub.stats), { 'H-AB': '0-0', HR: 0, RBI: 0, BB: 0 })
  assert.match(sub.fact, /the Dominican Republic/)
})

test('only regular-season games update pregame totals and a league fact uses the correct club', () => {
  const previous = batter(70, true, 4)
  previous.pitch.box = box({ id: 51, h: 1, ab: 2, hr: 0, rbi: 2, bb: 0 })
  const game = {
    plays: [previous, batter(51)], batting: { 51: [24, 98, 5, 18] },
    seasonStats: { teams: [{ batters: [{ id: 51, sb: 8 }, { id: 70, sb: 3 }] }] },
  }
  const practice = walkUpFor(game, 1)
  assert.equal(practice.period, 'Season')
  assert.match(practice.fact, /8 steals/)
  assert.deepEqual(Object.fromEntries(practice.stats), { AVG: '.245', HR: 5, RBI: 18 })
  game.inSeason = true
  assert.deepEqual(Object.fromEntries(walkUpFor(game, 1).stats), { AVG: '.250', HR: 5, RBI: 20 })
})

test('partial recordings omit unavailable figures and still identify the batting slot', () => {
  const play = batter(47, false, 4)
  delete play.actors
  const card = walkUpFor({ plays: [play] }, 0)
  assert.equal(card.number, undefined)
  assert.deepEqual(card.stats, [])
  assert.match(card.fact, /fourth/)
})

test('both lineups use the recorded player on every change, including bench hitters', () => {
  const game = wholeGame(1)
  const sides = new Set()
  for (const [i, play] of game.plays.entries()) {
    if (i && !betweenHitters(game.plays[i - 1], play, game.plays[i - 1].duration)) continue
    const hitter = play.actors.find(a => a.id === play.batter && !a.fielding)
    const card = walkUpFor(game, i)
    assert.equal(card.name, play.pitch.batter)
    assert.equal(card.number, hitter.number)
    assert.equal(card.side, play.pitch.before.top ? 0 : 1)
    assert.ok(card.fact && card.stats.length)
    sides.add(card.side)
  }
  assert.equal(sides.size, 2)
})
