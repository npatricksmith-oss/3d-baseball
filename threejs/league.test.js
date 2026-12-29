import { profile } from './profiles.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { fakeBoard } from './board-fixture.js'
import { scoreboard } from './scoreboard.js'
import {
  aheadDone,
  clearLeagueResume,
  leagueSections,
  awardRows,
  championRows,
  clubCalendar,
  clubDivision,
  clubGame,
  clubLine,
  developmentRows,
  discoverLeagues,
  divisions,
  filterNews,
  isNew,
  formatSignedRuns,
  formatStatValue,
  formatTradePlayers,
  formatWhen,
  gameLabels,
  hallRows,
  leaderRows,
  leagueDate,
  lineupDraft,
  pitchingDraft,
  pointText,
  swapPitchers,
  setPenRole,
  nextStarter,
  moveProblem,
  pitcherRow,
  hitterRow,
  PITCHER_STATS,
  HITTER_STATS,
  matchesResult,
  moveBatter,
  newsKindLabel,
  newsOptions,
  nextSortState,
  POSITIONS,
  placePlayer,
  playerCardData,
  recordRows,
  seasonCompleteSummary,
  sortRows,
  standingsRows,
  timeLeft,
  toCsv,
  callUpRows,
  contractMoveRows,
  transactionRows,
  savedUniforms,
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

test('a point to go back to says where the league stood', () => {
  assert.equal(pointText({ season: 2, end: false }), 'the start of season 2')
  assert.equal(pointText({ season: 1, end: true }), 'the end of season 1')
})

test('editing a lineup keeps nine players in both orders and changes only what was asked', () => {
  // Player 10 catches, 11 plays first base, and so on to 18, the designated hitter.
  const nine = POSITIONS.map((position, i) => ({ id: 10 + i, position }))
  const lineup = { vsRight: nine, vsLeft: nine.toReversed(), bench: [{ id: 30, position: null }] }
  const draft = lineupDraft(lineup)
  const ids = nine.map((p) => p.id)
  assert.deepEqual(draft, { defense: ids, vsRight: ids, vsLeft: ids.toReversed() })

  const swapped = placePlayer(draft, 0, 18)
  assert.deepEqual(swapped.defense, [18, 11, 12, 13, 14, 15, 16, 17, 10])
  assert.deepEqual([swapped.vsRight, swapped.vsLeft], [draft.vsRight, draft.vsLeft])

  const fresh = placePlayer(draft, 0, 30)
  for (const key of ['defense', 'vsRight', 'vsLeft'])
    assert.deepEqual(fresh[key], draft[key].map((id) => id === 10 ? 30 : id))

  const moved = moveBatter(draft, 'vsLeft', 1, -1)
  assert.deepEqual(moved.vsLeft, [17, 18, 16, 15, 14, 13, 12, 11, 10])
  assert.deepEqual([moved.vsRight, moved.defense], [draft.vsRight, draft.defense])
  assert.deepEqual(moveBatter(moved, 'vsLeft', 0, 1), draft)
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

test('a saved league play keeps its uniforms and an exhibition uses the usual ones', () => {
  const kits = [{ primary: 1, accent: 2, home: 3 }, { primary: 4, accent: 5, home: 6 }]
  assert.deepEqual(savedUniforms(kits), uniformsFor(kits))
  for (const other of [undefined, null, [], [kits[0]], [{ cap: '#112233' }, kits[1]]])
    assert.equal(savedUniforms(other), undefined)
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

test('news is new until it was read', () => {
  assert.equal(isNew({ stamp: 10003 }, { newsRead: 10002 }), true)
  assert.equal(isNew({ stamp: 10003 }, { newsRead: 10003 }), false)
  assert.equal(isNew({ stamp: 10003 }, {}), true)
})

test('history and news row helpers handle empty values, preseason trades, and signed runs', () => {
  assert.equal(formatWhen(1, null), 'Season 1')
  assert.equal(formatWhen(1, 0), 'Season 1 · Preseason')
  assert.equal(formatWhen(2, 14), 'Season 2 · Day 14')
  assert.equal(newsKindLabel('hall'), 'Hall of Fame')
  assert.equal(newsKindLabel('manager'), 'Manager')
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
  const late = { ...view.transactions[0], day: 40, afterSeason: true }
  assert.equal(transactionRows({ ...view, transactions: [late] })[0].values[0], 'Season 2 · After the playoffs')
  const callUps = [{ season: 2, day: 5, club: 1, clubName: 'Philadelphia Bellringers',
    up: { id: 14, name: 'Farm Player' }, down: { id: 15, name: 'Bench Player' } }]
  assert.deepEqual(callUpRows({ ...view, callUps }), [
    { mine: false, values: ['Season 2 · Day 5', 'Philadelphia Bellringers', 'Farm Player', 'Bench Player'] },
  ])
  assert.deepEqual(callUpRows(view), [])
  const [up, down] = [14, 15].map((id) => playerCardData({ ...view, callUps }, id))
  assert.deepEqual([up.name, up.transactions[0].summary], ['Farm Player', 'Called up by Philadelphia Bellringers'])
  assert.deepEqual([down.name, down.transactions[0].summary], ['Bench Player', 'Sent down by Philadelphia Bellringers'])
  const player = { id: 16, name: 'New Man' }
  const deal = (kind, terms) => ({ season: 2, day: 8, club: 0, clubName: 'Boston Lanterns', player, kind, terms })
  const contractMoves = [deal('signed', '$0.5M for one season'), deal('let go', '')]
  assert.deepEqual(contractMoveRows({ ...view, contractMoves }).map((row) => [row.mine, ...row.values.slice(2)]), [
    [true, 'Signed', 'New Man', '$0.5M for one season'], [true, 'Let go', 'New Man', '—'],
  ])
  assert.deepEqual(contractMoveRows(view), [])
  assert.deepEqual(playerCardData({ ...view, contractMoves }, 16).transactions.map((t) => t.summary),
    ['Signed by Boston Lanterns ($0.5M for one season)', 'Let go by Boston Lanterns'])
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

test('sortRows sorts numbers and text immutably, keeps missing values last, and toggles cleanly', () => {
  const rows = [
    { values: ['Beta', '—'], sortValues: ['Beta', null] },
    { values: ['Alpha', '.300'], sortValues: ['Alpha', 0.3] },
    { values: ['Gamma', '.250'], sortValues: ['Gamma', 0.25] },
    { values: ['Delta', '.300'], sortValues: ['Delta', 0.3] },
    { values: ['Zero', ''], sortValues: ['Zero', ''] },
  ]
  const snapshot = rows.map((r) => r.values[0])

  assert.deepEqual(nextSortState(null, 1, 'desc'), { col: 1, dir: 'desc' })
  assert.deepEqual(nextSortState({ col: 1, dir: 'desc' }, 1, 'desc'), { col: 1, dir: 'asc' })
  assert.deepEqual(nextSortState({ col: 1, dir: 'asc' }, 0, 'asc'), { col: 0, dir: 'asc' })

  assert.deepEqual(
    sortRows(rows, 1, 'desc').map((r) => r.values[0]),
    ['Alpha', 'Delta', 'Gamma', 'Beta', 'Zero'],
  )
  assert.deepEqual(
    sortRows(rows, 1, 'asc').map((r) => r.values[0]),
    ['Gamma', 'Alpha', 'Delta', 'Beta', 'Zero'],
  )
  assert.deepEqual(
    sortRows(rows, 0, 'asc').map((r) => r.values[0]),
    ['Alpha', 'Beta', 'Delta', 'Gamma', 'Zero'],
  )
  // Original array order is untouched.
  assert.deepEqual(rows.map((r) => r.values[0]), snapshot)
})

test('toCsv quotes RFC-4180 delimiters, neutralizes formula text, and keeps negative numbers numeric', () => {
  const csv = toCsv(
    ['Club', 'Diff', 'Note'],
    [
      ['Alpha, "A"', -5, '=cmd|calc'],
      ['Beta\nLine', 12, '+SUM(A1)'],
      { values: ['Ignored'], exportValues: ['Gamma', 0, '@mention'] },
      ['Delta', null, '-text'],
    ],
  )
  assert.equal(
    csv,
    [
      'Club,Diff,Note',
      '"Alpha, ""A""",-5,\'=cmd|calc',
      '"Beta\nLine",12,\'+SUM(A1)',
      'Gamma,0,\'@mention',
      'Delta,,\'-text',
    ].join('\r\n'),
  )
})

test('standingsRows computes Win% and run differential cleanly', () => {
  const rows = standingsRows([
    { id: 0, name: 'Boston Lanterns', w: 10, l: 6, rs: 80, ra: 65 },
    { id: 1, name: 'Chicago Smokestacks', w: 0, l: 0, rs: 0, ra: 0 },
    { id: 2, name: 'Dallas Wranglers', w: 5, l: 10, rs: 40, ra: 55 },
  ], 0)
  assert.deepEqual(rows[0], {
    mine: true,
    values: ['Boston Lanterns', 10, 6, '.625', 80, 65, '+15'],
    sortValues: ['Boston Lanterns', 10, 6, 10 / 16, 80, 65, 15],
    exportValues: ['Boston Lanterns', 10, 6, 0.625, 80, 65, 15],
  })
  assert.equal(rows[1].values[3], '—')
  assert.equal(rows[1].sortValues[3], null)
  assert.equal(rows[2].values[6], '-15')
  assert.equal(rows[2].exportValues[6], -15)
})

test('editing a pitching staff trades jobs and never loses a pitcher', () => {
  const man = (id, role) => ({ id, role, rested: true })
  const pitching = {
    turn: 3,
    rotation: [1, 2, 3, 4, 5].map((id) => man(id)),
    bullpen: [man(6, 'Closer'), man(7, 'Setup'), man(8, 'Middle'), man(9, 'Long')],
  }
  const draft = pitchingDraft(pitching)
  assert.deepEqual(draft, { rotation: [1, 2, 3, 4, 5], bullpen: [[6, 'Closer'], [7, 'Setup'], [8, 'Middle'], [9, 'Long']] })
  // A reliever for a starter, two starters, and a new closer.
  assert.deepEqual(swapPitchers(draft, 2, 8), { rotation: [1, 8, 3, 4, 5], bullpen: [[6, 'Closer'], [7, 'Setup'], [2, 'Middle'], [9, 'Long']] })
  assert.deepEqual(swapPitchers(draft, 1, 5), { ...draft, rotation: [5, 2, 3, 4, 1] })
  assert.deepEqual(swapPitchers(draft, 6, 9).bullpen, [[9, 'Closer'], [7, 'Setup'], [8, 'Middle'], [6, 'Long']])
  assert.deepEqual(setPenRole(draft, 8, 'Setup').bullpen[2], [8, 'Setup'])
  assert.deepEqual(draft, pitchingDraft(pitching))

  // The turn goes round, past the men who pitched too recently.
  assert.equal(nextStarter(pitching, draft.rotation), 4)
  pitching.rotation[3].rested = pitching.rotation[4].rested = false
  assert.equal(nextStarter(pitching, draft.rotation), 1)
  assert.equal(nextStarter(pitching, swapPitchers(draft, 4, 9).rotation), 9)
  for (const p of pitching.rotation) p.rested = false
  assert.equal(nextStarter(pitching, draft.rotation), 4)
})

test('a call-up says why it is not allowed', () => {
  const men = (pitchers, hitters) => [
    ...Array.from({ length: pitchers }, (_, i) => ({ name: 'P' + i, pitcher: true, back: null })),
    ...Array.from({ length: hitters }, (_, i) => ({ name: 'H' + i, pitcher: false, back: null })),
  ]
  const at = (active, farm) => ({ active: men(...active), farm: men(...farm) })
  const usual = at([13, 13], [10, 10])
  const [pitcher, hitter] = [usual.farm[0], usual.farm.at(-1)]
  assert.match(moveProblem(usual, undefined, hitter), /Choose a player/)
  assert.match(moveProblem(usual, pitcher, undefined), /Choose a player/)
  assert.equal(moveProblem(usual, pitcher, pitcher), '')
  assert.equal(moveProblem(usual, pitcher, hitter), '')
  assert.match(moveProblem(usual, { ...pitcher, back: 14 }, hitter), /day 14/)
  assert.match(moveProblem(at([15, 11], [8, 12]), pitcher, hitter), /at most 15 active pitchers/)
  assert.match(moveProblem(at([14, 11], [10, 10]), pitcher, hitter), /at least 11 active hitters/)
  assert.match(moveProblem(at([13, 13], [12, 8]), hitter, pitcher), /at least eight hitters/)
  assert.equal(moveProblem(at([15, 11], [8, 12]), hitter, hitter), '')
})

test('season rows show innings and rates, and sort by the numbers behind them', () => {
  const pitcher = pitcherRow(['Ann'], { g: 3, gs: 2, w: 1, l: 0, sv: 1, outs: 20, k: 9, bb: 4, era: 0.5 })
  assert.deepEqual(pitcher.values, ['Ann', 3, 2, 1, 0, 1, '6.2', 9, 4, '0.50'])
  assert.equal(pitcher.sortValues[6], 20 / 3)
  assert.equal(pitcher.values.length, 1 + PITCHER_STATS.length)
  const hitter = hitterRow(['Bo'], { g: 2, ab: 8, h: 3, hr: 1, rbi: 2, avg: 0.375, ops: 1.125 })
  assert.deepEqual(hitter.values, ['Bo', 2, 8, 3, 1, 2, '.375', '1.125'])
  assert.equal(hitter.values.length, 1 + HITTER_STATS.length)
  // A man who has not played has no rates.
  assert.deepEqual([pitcherRow(['Cy'], null).values.at(-1), hitterRow(['Di'], null).values.at(-1)], ['—', '—'])
  assert.deepEqual([pitcherRow(['Cy'], null).exportValues.at(-1), hitterRow(['Di'], null).sortValues.at(-1)], ['', null])
})

test('the winter report names skills plainly and shows the biggest changes first', () => {
  const changes = ['BatSpeed', 'BaserunningIQ', 'Command', 'Speed', 'Vision', 'Hands'].map((skill, i) => ({ skill, points: i === 3 ? -2 : 6 - i }))
  const [row, idle] = developmentRows([
    { id: 7, name: 'Ann Ode', position: 'SS', age: 22, playing: 0.625, changes },
    { id: 8, name: 'Bo Li', position: 'RP', age: 27, playing: 0, changes: [] },
  ])
  assert.deepEqual(row.values, ['Ann Ode', 'SS', 22, '63%', 'Bat speed +6, Baserunning IQ +5, Control +4, Speed −2, Eyesight +2'])
  assert.equal(row.sortValues[4], 16)
  assert.ok(row.exportValues[4].endsWith('Hands +1'))
  assert.deepEqual(idle.values.slice(3), ['0%', 'No change'])
  assert.deepEqual(developmentRows(undefined), [])
})

test('playerCardData merges public batting, awards, records, leaders, Hall of Fame, and trades', () => {
  const view = {
    season: 3,
    myClub: 0,
    clubs: [{ id: 0, name: 'Boston Lanterns' }],
    lineup: {
      vsRight: [{ id: 42, name: 'Star Hitter', position: 'SS', bats: 'R', ab: 10, h: 4, hr: 2, rbi: 5, avg: 0.4 }],
      vsLeft: [],
    },
    transactions: [
      {
        season: 3,
        day: 4,
        clubA: 1,
        clubB: 0,
        clubAName: 'Philadelphia Bellringers',
        clubBName: 'Boston Lanterns',
        aGives: [{ id: 42, name: 'Star Hitter' }],
        bGives: [{ id: 99, name: 'Other' }],
        cut: [],
        signed: [],
      },
    ],
    history: {
      awards: [{ season: 2, league: 'Liberty League', title: 'Most Valuable Player', playerId: 42, player: 'Star Hitter', club: 'Boston Lanterns', score: 6.2 }],
      records: [{ title: 'season home runs', scope: 'season', player: 'Star Hitter', season: 2, value: 45, digits: 0 }],
      leaders: [{ key: 'hr', title: 'home runs', season: 3, playerId: 42, player: 'Star Hitter', team: 'BOS', value: 2, digits: 0 }],
      hallOfFame: [{ playerId: 77, player: 'Legend', position: 'P', inducted: 1, seasons: 14, score: 58.3, lastClub: 'Boston Lanterns' }],
    },
  }

  const card = playerCardData(view, { id: 42, name: 'Star Hitter' })
  assert.deepEqual(Object.keys(card).sort(), [
    'awards', 'bats', 'batting', 'club', 'hallOfFame', 'id', 'leaders', 'name', 'position', 'records', 'transactions',
  ])
  assert.equal(card.club, 'Boston Lanterns')
  assert.equal(card.position, 'SS')
  assert.equal(card.batting.avg, 0.4)
  assert.equal(card.awards.length, 1)
  assert.equal(card.records.length, 1)
  assert.equal(card.leaders.length, 1)
  assert.equal(card.transactions.length, 1)

  const hallCard = playerCardData(view, 77)
  assert.equal(hallCard.name, 'Legend')
  assert.equal(hallCard.hallOfFame.seasons, 14)
  assert.equal(hallCard.batting, null)

  assert.equal(playerCardData(view, 999), null)
  assert.equal(playerCardData(view, null), null)
})

test('the calendar shows every day of one club, by month, with its own runs first', () => {
  const played = { id: 1, day: 30, away: 7, home: 3, runs: [2, 5], playoff: false }
  const next = { id: 2, day: 32, away: 3, home: 9, runs: null, playoff: false }
  const other = { id: 3, day: 33, away: 7, home: 9, runs: null, playoff: false }
  const months = clubCalendar({ schedule: [played, next, other], nextGames: [next] }, 3)
  assert.deepEqual(months.map((m) => [m.month, m.days.length]), [['April', 30], ['May', 3]])
  assert.deepEqual(months.flatMap((m) => m.days).map((d) => d.day), Array.from({ length: 33 }, (_, i) => i + 1))
  assert.deepEqual(months[0].days.at(-1), { day: 30, date: 30, game: played })
  assert.deepEqual(months[1].days.map((d) => d.game), [null, next, null])

  // A playoff game is on the calendar as soon as its round is known.
  const final = { id: 4, day: 40, away: 3, home: 7, runs: null, playoff: true }
  assert.equal(clubCalendar({ schedule: [played], nextGames: [final] }, 3)[1].days.at(-1).game, final)

  const code = (id) => 'C' + id
  assert.deepEqual(clubLine(played, 3, code), { against: 'vs C7', score: 'W 5–2' })
  assert.deepEqual(clubLine(played, 7, code), { against: 'at C3', score: 'L 2–5' })
  assert.deepEqual(clubLine(next, 3, code), { against: 'at C9', score: '' })
})

test('the months of league days are the ones the season splits use', () => {
  // The last day of each month in bb_league::statbook::month_of.
  const ends = { April: 30, May: 61, June: 91, July: 122, August: 153, September: 183 }
  for (const [month, day] of Object.entries(ends)) {
    assert.equal(leagueDate(day).month, month)
    assert.deepEqual(leagueDate(day + 1).date, 1)
  }
  assert.deepEqual(leagueDate(1), { month: 'April', date: 1 })
})

test('playing ahead stops at the day, the playoffs or the end of the season', () => {
  const regular = { complete: false, nextDay: 12, nextGames: [{ playoff: false }] }
  assert.deepEqual([11, 12, 'playoffs', 'season'].map((until) => aheadDone(regular, until)), [true, false, false, false])
  // A day off for the whole league is not the playoffs.
  assert.equal(aheadDone({ ...regular, nextGames: [] }, 'playoffs'), false)
  // The first playoff day comes after a day of rest, so the next day can jump past the goal.
  const playoffs = { complete: false, nextDay: 187, nextGames: [{ playoff: true }] }
  assert.deepEqual([186, 187, 'playoffs', 'season'].map((until) => aheadDone(playoffs, until)), [true, false, true, false])
  const over = { complete: true, nextDay: null, nextGames: [] }
  for (const until of [500, 'playoffs', 'season']) assert.equal(aheadDone(over, until), true)
})

test('the time left follows the games still to play', () => {
  const games = (count, day, runs = null) => Array.from({ length: count }, () => ({ day, runs }))
  const view = { schedule: [...games(15, 1, [1, 0]), ...games(15, 2), ...games(15, 3), ...games(3000, 4)] }
  const minute = 60000
  assert.equal(timeLeft(view, 3, 0, minute), '')
  assert.equal(timeLeft(view, 1, 15, minute), '')
  assert.equal(timeLeft(view, 2, 15, minute), 'about 1 minute left')
  assert.equal(timeLeft(view, 3, 15, minute), 'about 2 minutes left')
  for (const until of ['season', 'playoffs']) assert.equal(timeLeft(view, until, 15, minute), 'about 3 hours left')
})

test('seasonCompleteSummary announces the champion, series, and clinching game before offseason', () => {
  const clincher = { id: 10025, day: 205, away: 5, home: 24, runs: [7, 4], playoff: true }
  const full = seasonCompleteSummary({
    season: 1,
    day: 205,
    complete: true,
    myClub: 0,
    games: [clincher],
    champion: {
      season: 1,
      clubId: 5,
      club: 'Cleveland Ironmen',
      w: 96,
      l: 66,
      games: 2430,
      series: {
        name: 'Championship',
        runnerUpId: 24,
        runnerUp: 'Seattle Rainiers',
        wins: 4,
        losses: 2,
        bestOf: 7,
        game: clincher,
      },
    },
  })
  assert.deepEqual(full, {
    kicker: 'Season 1 complete',
    heading: 'Cleveland Ironmen win the Season 1 championship',
    detail: 'Defeated Seattle Rainiers 4–2 in the Championship. Regular season: 96–66.',
    clincher,
    clincherTitle: 'Championship · Day 205',
  })

  // A 1-league test season uses its series name and falls back to the sole game on the final day.
  const singleLeague = seasonCompleteSummary({
    season: 2,
    day: 19,
    complete: true,
    games: [{ id: 10009, day: 19, away: 1, home: 2, runs: [5, 2], playoff: true }],
    champion: {
      season: 2,
      clubId: 1,
      club: 'Club B',
      w: 5,
      l: 1,
      series: {
        name: 'League Championship Series',
        runnerUpId: 2,
        runnerUp: 'Club C',
        wins: 4,
        losses: 1,
        bestOf: 7,
        game: null,
      },
    },
  })
  assert.equal(singleLeague.heading, 'Club B win the Season 2 championship')
  assert.equal(singleLeague.detail, 'Defeated Club C 4–1 in the League Championship Series. Regular season: 5–1.')
  assert.equal(singleLeague.clincherTitle, 'League Championship Series · Day 19')
  assert.equal(singleLeague.clincher.id, 10009)

  // Missing champion data falls back cleanly to the generic next-season prompt.
  assert.deepEqual(seasonCompleteSummary({ season: 1, complete: true, champion: null }), {
    kicker: 'Season complete',
    heading: 'On to season 2',
    detail: null,
    clincher: null,
    clincherTitle: null,
  })
})

test('League groups all destinations once and only offers a box score when one is available', () => {
  for (const hasBox of [false, true]) {
    const sections = new Map(leagueSections(hasBox))
    const destinations = [...sections.values()].flat()
    assert.equal(destinations.length, new Set(destinations).size)
    assert.equal(destinations.includes('Box score'), hasBox)
    for (const title of ['Hub', 'Standings', 'Schedule', 'News', 'Stats', 'History'])
      assert.ok(sections.get('League').includes(title))
    for (const title of ['My club', 'Roster', 'Lineups', 'Pitching', 'Front office', 'Scouting'])
      assert.ok(sections.get('Team').includes(title))
    assert.ok(sections.get('Saves').includes('Leagues'))
  }
})

test('clearLeagueResume resets Back to Hub button and clears league history state', () => {
  const launch = { textContent: 'Back to Hub' }
  const replaced = []
  const fakeHistory = {
    state: { league: { name: 'My league', game: 12 } },
    replaceState(nextState, title) {
      replaced.push([nextState, title])
      this.state = nextState
    },
  }
  clearLeagueResume(launch, fakeHistory)
  assert.equal(launch.textContent, 'League')
  assert.equal(fakeHistory.state, null)
  assert.deepEqual(replaced, [[null, '']])

  // Does not touch unrelated history state.
  const other = {
    state: { other: 1 },
    replaceState() { throw new Error('unexpected replaceState') },
  }
  clearLeagueResume(launch, other)
  assert.deepEqual(other.state, { other: 1 })
})
