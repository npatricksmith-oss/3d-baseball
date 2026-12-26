import test from 'node:test'
import assert from 'node:assert/strict'
import * as stats from './league-stats.js'

const batter = (id, name, more) => ({ id, name, club: 'AAA', clubs: [1], position: 'C', qualified: true, g: 9, ...more })
const cell = (table, row, label) => row.values[table.headers.indexOf(label)]
const empty = { batting: [], pitching: [], fielding: [] }
const board = (data, title, pick) => stats.leaderBoards({ ...empty, ...data }, pick).find((b) => b.title === title).places

test('every table names one figure for each heading and sorts by a column that it has', () => {
  for (const name of Object.keys(stats.TABLES)) {
    const table = stats.statTable(name, [batter(1, 'A', {})])
    const [row] = table.rows
    for (const list of [table.titles, table.defaultDirs, row.values, row.sortValues, row.exportValues])
      assert.equal(list.length, table.headers.length, name)
    assert.equal(new Set(table.headers).size, table.headers.length, name)
    assert.ok(table.start >= table.leftCols.length, name)
  }
})

test('a table shows baseball figures, sorts by the number and exports it', () => {
  const table = stats.statTable('Batting', [batter(1, 'A', { avg: 0.2839, ops: 1.0244, hr: 12 }), batter(2, 'B', { avg: null })], 1)
  const [a, b] = table.rows
  assert.deepEqual(['AVG', 'OPS', 'HR'].map((label) => cell(table, a, label)), ['.284', '1.024', '12'])
  assert.equal(a.sortValues[table.headers.indexOf('AVG')], 0.2839)
  assert.equal(a.exportValues[table.headers.indexOf('AVG')], 0.284)
  assert.deepEqual([cell(table, b, 'AVG'), b.sortValues.at(-1), b.exportValues.at(-1)], ['—', null, ''])
  assert.equal(table.headers[table.start], 'OPS')
  assert.deepEqual([a.mine, a.playerKey], [true, { id: 1, name: 'A' }])
  const pitching = stats.statTable('Pitching', [batter(3, 'C', { outs: 22, era: 0 })])
  assert.deepEqual([cell(pitching, pitching.rows[0], 'IP'), cell(pitching, pitching.rows[0], 'ERA')], ['7.1', '0.00'])
  assert.equal(pitching.defaultDirs[pitching.start], 'asc')
})

test('a small negative figure is not written as minus zero', () => {
  const table = stats.statTable('Fielding', [batter(1, 'A', { range: -0.04 }), batter(2, 'B', { range: -0.4 })])
  assert.deepEqual(table.rows.map((row) => cell(table, row, 'Range')), ['0.0', '-0.4'])
})

test('a fielder shows his putouts, assists and errors, and a dash where the games do not say', () => {
  const table = stats.statTable('Fielding', [
    batter(1, 'A', { putouts: 20, assists: 0, errors: 1, fieldingPct: 20 / 21 }),
    batter(2, 'B', { putouts: null, assists: null, errors: null, fieldingPct: null }),
  ])
  const shown = table.rows.map((row) => ['PO', 'A', 'E', 'FPCT'].map((label) => cell(table, row, label)))
  assert.deepEqual(shown, [['20', '0', '1', '.952'], ['—', '—', '—', '—']])
})

test('a club shows its runners and its park, and a dash before its park is known', () => {
  const table = stats.statTable('Clubs', [
    batter(1, 'A', { parkRuns: 104.4, parkHr: 92.6, batting: { xbtPct: 41.7, oob: 40 } }),
    batter(2, 'B', { parkRuns: null, parkHr: null, batting: { xbtPct: null, oob: 0 } }),
  ])
  const shown = table.rows.map((row) => ['XBT%', 'OOB', 'Park', 'Park HR'].map((label) => cell(table, row, label)))
  assert.deepEqual(shown, [['42', '40', '104', '93'], ['—', '0', '—', '—']])
})

test('rows are picked by club, position and playing time', () => {
  const rows = [batter(1, 'A', { clubs: [1, 2] }), batter(2, 'B', { position: 'SS' }), batter(3, 'C', { clubs: [2], qualified: false })]
  const ids = (pick) => stats.pickRows(rows, pick).map((r) => r.id)
  assert.deepEqual(ids({ club: 2 }), [1, 3]) // Someone traded counts for both clubs.
  assert.deepEqual(ids({ club: 2, everyone: false }), [1])
  assert.deepEqual(ids({ position: 'SS' }), [2])
  assert.deepEqual(stats.positionsIn(rows), ['C', 'SS'])
})

test('leaders share a place when they show the same figure', () => {
  const batting = [['A', 5], ['B', 9], ['C', 5], ['D', 0], ['E', 4]].map(([name, hr], id) => batter(id, name, { hr, avg: 0.3 }))
  assert.deepEqual(board({ batting }, 'Home runs').map((p) => [p.place, p.row.name, p.value]),
    [[1, 'B', '9'], [2, 'A', '5'], [2, 'C', '5'], [4, 'E', '4']])
})

test('a leader in a rate needs the playing time, and the lowest ERA leads', () => {
  const pitching = [batter(1, 'A', { era: 2.5 }), batter(2, 'B', { era: 0, qualified: false }), batter(3, 'C', { era: 1.5 }), batter(4, 'D', { era: null })]
  assert.deepEqual(board({ pitching }, 'Earned run average').map((p) => p.row.name), ['C', 'A'])
  assert.deepEqual(board({ pitching }, 'Earned run average', { club: 9 }), [])
})

const season = (n, level, more) => ({ season: n, level, club: 'AAA', age: 20 + n, batting: { hr: n, pa: 10 }, pitching: null, fielding: [], ...more })

test('a player card totals each level and leaves out a career of one season', () => {
  const page = {
    seasons: [season(1, 0), season(2, 0), season(1, 2)],
    career: [season(null, 0, { club: '' }), season(null, 2)],
  }
  const tables = stats.seasonTables(page)
  assert.deepEqual(tables.map(([title]) => title), ['Batting by season'])
  const [, { rows, foot }] = tables[0]
  assert.deepEqual(rows.map((r) => r.values.slice(0, 2)), [[1, 'Regular season'], [2, 'Regular season'], [1, 'Farm league']])
  assert.deepEqual(foot.map((r) => r.values.slice(0, 2)), [['Career', 'Regular season']])
})

test('a player card says who has retired and his age now', () => {
  assert.deepEqual(stats.playerFacts({ club: null, retired: 7, age: 44, position: 'SS', bats: 'L', throws: 'R' }),
    ['SS', 'Bats L', 'Throws R', 'Retired after season 7', 'Now 44'])
  assert.deepEqual(stats.playerFacts({ club: 'Alphas', farm: true, age: 20, position: 'C' }), ['Alphas (farm)', 'C', 'Age 20'])
  assert.deepEqual(stats.playerFacts({ club: null, age: 30, position: 'C' }), ['Free agent', 'C', 'Age 30'])
})

test('measurements carry their units and skip what a player does not have', () => {
  assert.deepEqual(stats.measuredFacts({ height: 71.6, weight: 200, sprint: 27.04, fastball: null }),
    ['Height 6′0″', 'Weight 200 lb', 'Sprint speed 27.0 ft/s'])
  assert.deepEqual(stats.measuredFacts(null), [])
})

const game = (day, more) => ({ day, home: day % 2 === 0, against: 'BBB', runs: [day, 3], batting: null, pitching: null, ...more })

test('the game log starts with the latest game and sorts by the day', () => {
  const log = [game(2, { batting: { hr: 1 } }), game(5, { batting: { hr: 0 }, pitching: { w: 1, sv: 0, outs: 3 } })]
  const [[, batting], [, pitching]] = stats.gameLogs({ log }, (day) => 'Day ' + day)
  assert.deepEqual(batting.rows.map((r) => r.values.slice(0, 3)), [['Day 5', 'at BBB', 'W 5–3'], ['Day 2', 'vs BBB', 'L 2–3']])
  assert.equal(batting.rows[0].sortValues[0], 5)
  assert.deepEqual([cell(pitching, pitching.rows[0], 'Decision'), cell(pitching, pitching.rows[0], 'IP')], ['W', '1.0'])
})

test('streaks say how long, from when, and only for what he does', () => {
  const none = { now: 0, best: 0, from: null, to: null }
  const streaks = { hitting: { now: 1, best: 4, from: 2, to: 5 }, onBase: { now: 0, best: 1, from: 3, to: 3 }, scoreless: none }
  assert.deepEqual(stats.streakFacts({ streaks, log: [game(2, { batting: {} })] }, (day) => 'day ' + day),
    ['Hitting streak: 1 game now, longest 4 (day 2 to day 5)', 'On-base streak: 0 games now, longest 1'])
})
