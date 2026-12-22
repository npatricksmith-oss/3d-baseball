import { profile } from './profiles.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { fakeBoard } from './board-fixture.js'
import { scoreboard } from './scoreboard.js'
import { battingLines, clubGame, discoverLeagues, divisions, gameLabels, matchesResult, uniformsFor } from './league.js'
import { cardRows } from './linescore.js'
import { clubText } from './scoreboard.js'

test('each division keeps the league tiebreak order, even for the same division name', () => {
  const clubs = [
    { id: 0, league: 'A', division: 'East' },
    { id: 1, league: 'B', division: 'East' },
    { id: 2, league: 'A', division: 'East' },
  ]
  const groups = divisions({ clubs, standings: [2, 1, 0] })
  assert.deepEqual(groups, [
    ['A · East', [clubs[2], clubs[0]]],
    ['B · East', [clubs[1]]],
  ])
})

test('both orders contribute to batting lines without counting a player twice', () => {
  const starter = { id: 0, name: 'A', ab: 3, h: 1, hr: 0, rbi: 0, avg: 1 / 3 }
  const other = { id: 1, name: 'B', ab: 0, h: 0, hr: 0, rbi: 0, avg: null }
  const pinch = { id: 2, name: 'B', ab: 2, h: 2, hr: 1, rbi: 2, avg: 1 }
  const lines = battingLines({ vsRight: [starter, other], vsLeft: [pinch, starter] })
  assert.deepEqual(lines.map((line) => line.values), [
    ['A', 3, 1, 0, 0, '.333'],
    ['B', 0, 0, 0, 0, '—'],
    ['B', 2, 2, 1, 2, '1.000'],
  ])
})

test('discovery retries only busy list requests, with a bounded delay', async (t) => {
  const waits = []
  let attempts = 0
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    assert.equal(url, '/league')
    assert.deepEqual(JSON.parse(options.body), { action: 'list' })
    return ++attempts < 8
      ? Response.json({ error: 'Busy' }, { status: 409 })
      : Response.json({ saves: ['Season'] })
  })
  const available = await discoverLeagues((ms) => waits.push(ms))
  assert.deepEqual(available.saves, ['Season'])
  assert.deepEqual(waits, [500, 1000, 2000, 4000, 5000, 5000, 5000])
})

test('the first upgrade recognizes the old launcher’s HTML 501 and offers no saves', async (t) => {
  const fetch = t.mock.method(globalThis, 'fetch', async () =>
    new Response('<html>Unsupported method POST</html>', { status: 501, headers: { 'Content-Type': 'text/html' } }))
  assert.deepEqual(await discoverLeagues(() => assert.fail('retried an old server')), { relaunch: true })
  assert.equal(fetch.mock.callCount(), 1)
})

test('static and archived viewers stop discovery', async (t) => {
  const fetch = t.mock.method(globalThis, 'fetch', async () => new Response('Not found', { status: 404 }))
  assert.equal(await discoverLeagues(() => assert.fail('unsupported endpoint retried')), null)
  assert.equal(fetch.mock.callCount(), 1)
})

test('only offer My club its game, and never substitute another result', () => {
  const game = { day: 2, id: 5, away: 0, home: 1, runs: [1, 2] }
  const other = { ...game, id: 6, away: 2, home: 3 }
  for (const club of [game.away, game.home]) assert.equal(clubGame([other, game], club), game)
  for (const club of [null, 4]) assert.equal(clubGame([other, game], club), undefined)
  const recording = { ...game, game: game.id, plays: [{ pitch: { after: { score: game.runs } } }] }
  assert.ok(matchesResult(recording, game))
  for (const change of [{ day: 1 }, { id: 7 }, { home: 4 }, { away: 4 }, { runs: [2, 1] }])
    assert.ok(!matchesResult(recording, { ...game, ...change }))
  assert.ok(!matchesResult({ ...recording, plays: [] }, game))
})

test('scoreboard labels league scores in away-home order and keeps the exhibition labels', () => {
  const before = { top: false, inning: 9, outs: 1, balls: 2, strikes: 2, bases: [], score: [1, 1] }
  const play = { pitch: { before, after: { ...before, score: [1, 2] } } }
  const { board, text } = fakeBoard()
  const display = scoreboard([play], board, ['VIS', 'LOC'])
  display(0, false)
  assert.match(text('.bug-sr-score'), /▼ 9 +VIS 1 +LOC 1/)
  display(0, true)
  assert.match(text('.bug-sr-score'), /Final +VIS 1 +LOC 2/)
  scoreboard([play], board)(0, true)
  assert.match(text('.bug-sr-score'), /Away 1 +Home 2/)
})

test('league players keep their numbers and appearance across fielding and batting slots', () => {
  const identity = { playerId: 125, number: 93 }
  const batter = profile({ ...identity, id: 3, fielding: false })
  const defender = profile({ ...identity, id: 0x88, fielding: true })
  assert.equal(batter.number, identity.number)
  assert.deepEqual(batter, defender)
  const replacement = profile({ ...identity, id: 3, playerId: 95, number: 15 })
  assert.equal(replacement.number, 15)
  const visitor = { primary: 0x123456, accent: 0xff7700, home: 0xeeeeee }
  const host = { primary: 0x512345, accent: 0xdd9922, home: 0xececee }
  const [away, home] = uniformsFor([visitor, host])
  const css = (color) => '#' + color.toString(16).padStart(6, '0')
  assert.equal(away.primary, css(visitor.primary))
  assert.equal(home.primary, css(host.home))
  assert.equal(home.numeral, css(host.primary))
  // The score box needs CSS colors, also for a color that starts with a zero.
  for (const color of [away.primary, home.numeral]) assert.match(clubText(color), /^#(111111|ffffff)$/)
  assert.equal(uniformsFor([{ primary: 0x007570, accent: 1, home: 2 }, host])[0].primary, '#007570')
})

test('a league game labels its line score with the nicknames the league sends', () => {
  const teams = new Map([
    [3, { id: 3, code: 'AAA', city: 'Alpha', nickname: 'Anchors' }],
    [9, { id: 9, code: 'BBB', city: 'Beta', nickname: 'Bells' }],
  ])
  const labels = gameLabels(teams, { away: 3, home: 9 })
  assert.deepEqual(labels, { codes: ['AAA', 'BBB'], names: ['Anchors', 'Bells'] })
  const lineScore = { runs: [[1], []], total: [1, 0], hits: [2, 0], errors: [0, 0], final: false }
  const { rows } = cardRows({ pitch: { lineScore } }, labels.names)
  assert.deepEqual(rows.map((row) => row.code), ['Anchors', 'Bells'])
})
