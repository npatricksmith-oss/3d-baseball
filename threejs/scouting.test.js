import test from 'node:test'
import assert from 'node:assert/strict'
import * as scouting from './scouting.js'

const player = (id, more) => ({
  id, name: 'P' + id, club: 'AAA', clubs: [1], position: 'SS', pitcher: false, level: 'Active', age: 20 + id,
  overall: [50 + id, 45, 60], potential: null, skills: { BatSpeed: [[60 - id], [65, 60, 70]], Hands: [[40, 35, 45], null] }, ...more,
})
const cell = (table, row, label, from = 'values') => table.rows[row][from][table.headers.indexOf(label)]

test('a grade is a range, a measured skill one number, and a skill past its growth a dash', () => {
  assert.equal(scouting.grade([55, 51, 59]), '55 (51–59)')
  assert.equal(scouting.grade([62]), '62')
  assert.equal(scouting.grade([20, 20, 20]), '20')
  assert.equal(scouting.grade(null), '—')
})

test('a report groups the skills under plain names and leaves out the ones it does not have', () => {
  assert.deepEqual(scouting.reportGroups(player(1)), [
    ['Batting', [['Bat speed', '59', '65 (60–70)']]],
    ['Fielding', [['Hands', '40 (35–45)', '—']]],
  ])
})

test('a skill has one name in every list', () => {
  assert.equal(scouting.skillName('BatControl'), 'Contact')
  assert.equal(scouting.skillName('BaserunningIQ'), 'Baserunning IQ')
  assert.equal(scouting.skillChanges([{ skill: 'Command', points: 4 }, { skill: 'Speed', points: -2 }]), 'Control +4, Speed −2')
  assert.deepEqual(scouting.winterRows([{ season: 3, playing: 0.5, changes: [] }])[0].values, ['Before season 3', '50%', 'No change'])
})

test('every table has one cell for each heading and sorts by the best guess', () => {
  const rows = [player(1), player(2, { pitcher: true, clubs: [2] })]
  for (const kind of [null, 'Hitters', 'Pitchers']) {
    for (const table of [scouting.playerTable(kind ?? 'Hitters', rows, 1), scouting.prospectTable(kind, rows, rows, [], () => 'Add')]) {
      for (const list of [table.titles, table.defaultDirs, ...table.rows.flatMap((r) => [r.values, r.sortValues, r.exportValues])])
        assert.equal(list.length, table.headers.length)
      assert.ok(table.start < table.headers.length)
    }
  }
  const table = scouting.playerTable('Hitters', rows, 1)
  assert.equal(table.headers[table.start], 'Overall')
  assert.deepEqual([cell(table, 0, 'Overall'), cell(table, 0, 'Overall', 'sortValues')], ['51 (45–60)', 51])
  assert.deepEqual([cell(table, 0, 'Potential'), cell(table, 0, 'Potential', 'sortValues')], ['—', null])
  assert.deepEqual(table.rows.map((r) => r.mine), [true, false])
})

test('prospects keep the scouts’ rank when the list is shorter, and show their place on the board', () => {
  const all = [player(1), player(2), player(3)]
  const table = scouting.prospectTable(null, [all[2], all[0]], all, [3], (row, place) => place ?? 'Add')
  assert.equal(table.headers[table.start], 'Scouts’ rank')
  assert.deepEqual([0, 1].map((i) => cell(table, i, 'Scouts’ rank')), [3, 1])
  assert.deepEqual([0, 1].map((i) => cell(table, i, 'Your board')), [1, 'Add'])
})

test('players are picked by kind, club, level, position and age', () => {
  const rows = [player(1), player(2, { pitcher: true, position: 'SP' }), player(9, { clubs: [], level: 'Free agent' })]
  const ids = (pick) => scouting.pickPlayers(rows, pick).map((r) => r.id)
  assert.deepEqual(ids({}), [1, 2, 9])
  assert.deepEqual(ids({ kind: 'Pitchers' }), [2])
  assert.deepEqual(ids({ kind: 'Hitters', club: 1 }), [1])
  assert.deepEqual(ids({ level: 'Free agent' }), [9])
  assert.deepEqual(ids({ position: 'SP' }), [2])
  assert.deepEqual(ids({ age: 22 }), [1, 2])
})

test('the draft board adds, moves and drops prospects and holds no more than a save keeps', () => {
  assert.deepEqual(scouting.toggleProspect([1, 2], 3), [1, 2, 3])
  assert.deepEqual(scouting.toggleProspect([1, 2], 1), [2])
  assert.deepEqual(scouting.moveProspect([1, 2, 3], 2, -1), [1, 3, 2])
  const full = Array.from({ length: scouting.BOARD_SIZE }, (_, i) => i)
  assert.deepEqual(scouting.toggleProspect(full, 99), full)
})

test('the place in the draft reads as an ordinal', () => {
  const own = (turn) => [1, 2, 3, 4, 5].map((round) => [round, turn, null])
  for (const [pick, said] of [[1, '1st'], [2, '2nd'], [3, '3rd'], [11, '11th'], [12, '12th'], [22, '22nd'], [30, '30th']])
    assert.equal(scouting.pickLine({ picks: own(pick), rounds: 5 }), 'Your club picks ' + said + ' in each of the 5 rounds.')
  const traded = [[1, 3, 'Boston Lanterns'], ...own(12).slice(1)]
  assert.equal(scouting.pickLine({ picks: traded.slice(0, 2), rounds: 5 }), 'Your picks: round 1, 3rd (from the Boston Lanterns); round 2, 12th.')
  assert.match(scouting.pickLine({ picks: traded, rounds: 5 }), /^Your picks: round 1/)
  assert.equal(scouting.pickLine({ picks: [], rounds: 5 }), 'You traded all your picks.')
})
