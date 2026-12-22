import { profile } from './profiles.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { fakeBoard } from './board-fixture.js'
import { scoreboard } from './scoreboard.js'
import {
  awardRows,
  battingLines,
  championRows,
  clubDivision,
  clubGame,
  discoverLeagues,
  divisions,
  filterNews,
  formatSignedRuns,
  formatStatValue,
  formatTradePlayers,
  formatWhen,
  gameLabels,
  hallRows,
  leaderRows,
  matchesResult,
  newsKindLabel,
  newsOptions,
  recordRows,
  transactionRows,
  uniformsFor,
} from './league.js'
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

test('news filters cleanly by all, league, division, and club without colliding on division names', () => {
  const clubs = [
    { id: 0, name: 'Boston Lanterns', code: 'BOS', league: 'Liberty League', division: 'East' },
    { id: 1, name: 'Philadelphia Bellringers', code: 'PHI', league: 'Frontier League', division: 'East' },
    { id: 2, name: 'Chicago Smokestacks', code: 'CHS', league: 'Liberty League', division: 'Central' },
  ]
  const news = [
    {
      kind: 'trade',
      text: 'Interleague trade',
      clubIds: [0, 1],
      divisions: ['Liberty League · East', 'Frontier League · East'],
      leagues: ['Liberty League', 'Frontier League'],
    },
    {
      kind: 'award',
      text: 'Central MVP',
      clubIds: [2],
      divisions: ['Liberty League · Central'],
      leagues: ['Liberty League'],
    },
    {
      kind: 'hall',
      text: 'League-wide Hall induction',
      clubIds: [],
      divisions: [],
      leagues: [],
    },
  ]
  const withClub = { clubs, myClub: 0 }
  const noClub = { clubs, myClub: null }

  assert.equal(clubDivision(clubs[0]), 'Liberty League · East')
  assert.deepEqual(newsOptions(noClub), {
    leagues: ['Frontier League', 'Liberty League'],
    divisions: ['Frontier League · East', 'Liberty League · Central', 'Liberty League · East'],
    clubs: [
      { id: 0, name: 'Boston Lanterns', league: 'Liberty League', division: 'Liberty League · East' },
      { id: 2, name: 'Chicago Smokestacks', league: 'Liberty League', division: 'Liberty League · Central' },
      { id: 1, name: 'Philadelphia Bellringers', league: 'Frontier League', division: 'Frontier League · East' },
    ],
  })

  assert.deepEqual(filterNews(news, { scope: 'all' }, noClub), news)
  assert.deepEqual(filterNews(news, { scope: 'club' }, withClub), [news[0]])
  assert.deepEqual(filterNews(news, { scope: 'club', clubId: 2 }, noClub), [news[1]])
  assert.deepEqual(filterNews(news, { scope: 'club' }, noClub), [])

  assert.deepEqual(filterNews(news, { scope: 'division' }, withClub), [news[0]])
  assert.deepEqual(filterNews(news, { scope: 'division', division: 'Frontier League · East' }, noClub), [news[0]])
  assert.deepEqual(filterNews(news, { scope: 'division' }, noClub), [])

  assert.deepEqual(filterNews(news, { scope: 'league' }, withClub), [news[0], news[1]])
  assert.deepEqual(filterNews(news, { scope: 'league', league: 'Frontier League' }, noClub), [news[0]])
  assert.deepEqual(filterNews(news, { scope: 'league' }, noClub), [])
  assert.deepEqual(filterNews(undefined, { scope: 'all' }, noClub), [])
})

test('history and news row helpers handle empty values, preseason trades, and signed runs', () => {
  assert.equal(formatWhen(1, null), 'Season 1')
  assert.equal(formatWhen(1, 0), 'Season 1 · Preseason')
  assert.equal(formatWhen(2, 14), 'Season 2 · Day 14')
  assert.equal(newsKindLabel('hall'), 'Hall of Fame')
  assert.equal(formatStatValue(0.3124, 3), '.312')
  assert.equal(formatStatValue(1, 3), '1.000')
  assert.equal(formatStatValue(2.749, 2), '2.75')
  assert.equal(formatStatValue(null, 0), '—')
  assert.equal(formatSignedRuns(12.34), '+12.3')
  assert.equal(formatSignedRuns(-0.04), '0.0')
  assert.equal(formatSignedRuns(-4.2), '-4.2')
  assert.equal(formatSignedRuns(NaN), '—')
  assert.equal(formatTradePlayers([{ name: 'A' }, { name: 'B' }]), 'A, B')
  assert.equal(formatTradePlayers([]), '—')

  const view = {
    myClub: 0,
    clubs: [
      { id: 0, code: 'BOS', name: 'Boston Lanterns' },
      { id: 1, code: 'PHI', name: 'Philadelphia Bellringers' },
    ],
    transactions: [
      {
        season: 2,
        day: 0,
        clubA: 0,
        clubB: 1,
        clubAName: 'Boston Lanterns',
        clubBName: 'Philadelphia Bellringers',
        aGives: [{ id: 10, name: 'Player One' }],
        bGives: [{ id: 11, name: 'Player Two' }],
        cut: [{ club: 0, clubName: 'Boston Lanterns', id: 12, name: 'Player Cut' }],
        signed: [{ club: 1, clubName: 'Philadelphia Bellringers', id: 13, name: 'Player Signed' }],
      },
    ],
  }
  assert.deepEqual(transactionRows(view), [
    {
      mine: true,
      values: [
        'Season 2 · Preseason',
        'Boston Lanterns ↔ Philadelphia Bellringers',
        'BOS sends Player One for Player Two',
        'Cut: Player Cut (BOS); Signed: Player Signed (PHI)',
      ],
    },
  ])
  assert.deepEqual(championRows([{ season: 1, clubId: 0, club: 'Boston Lanterns', w: 95, l: 67, games: 162 }], 0), [
    { mine: true, values: ['Season 1', 'Boston Lanterns', '95–67', 162] },
  ])
  assert.deepEqual(championRows([{ season: 1, clubId: null, club: null, w: null, l: null, games: 0 }], 0), [
    { mine: false, values: ['Season 1', 'None', '—', 0] },
  ])
  assert.deepEqual(awardRows([{ season: 1, league: 'Liberty League', title: 'Most Valuable Player', player: 'P', clubId: 1, club: 'PHI', score: 4.5 }], 0), [
    { mine: false, values: [1, 'Liberty League', 'Most Valuable Player', 'P', 'PHI', '+4.5'] },
  ])
  assert.deepEqual(recordRows([{ title: 'career home runs', scope: 'career', player: 'Slugger', season: null, value: 42, digits: 0 }]), [
    { values: ['career home runs', 'Career', 'Slugger', '—', '42'] },
  ])
  assert.deepEqual(leaderRows([{ title: 'batting average', player: 'Hitter', team: 'BOS', value: 0.345, digits: 3 }]), [
    { values: ['batting average', 'Hitter', 'BOS', '.345'] },
  ])
  assert.deepEqual(hallRows([{ player: 'Legend', position: 'SS', inducted: 9, seasons: 12, lastClubId: 0, lastClub: 'Boston Lanterns', score: 51.2 }], 0), [
    { mine: true, values: ['Legend', 'SS', 9, 12, 'Boston Lanterns', '+51.2'] },
  ])
})
