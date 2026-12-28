import test from 'node:test'
import assert from 'node:assert/strict'
import * as front from './front-office.js'

const player = (id, more) => ({
  id, name: 'P' + id, club: 1, position: 'SS', pitcher: false, active: true, age: 20 + id, overall: [50, 45, 55], potential: null,
  salary: 100 * id, last: 2, rookie: false, ...more,
})
const cell = (table, row, label, from = 'values') => table.rows[row][from][table.headers.indexOf(label)]
const whole = (table) => {
  for (const list of [table.defaultDirs, ...table.rows.flatMap((r) => [r.values, r.sortValues, r.exportValues])])
    assert.equal(list.length, table.headers.length)
  assert.ok(table.start < table.headers.length)
}

test('money is in millions, with the half step of what a released player leaves', () => {
  assert.deepEqual([0, 50, 1230, 25, -400].map(front.money), ['$0.0M', '$0.5M', '$12.3M', '$0.25M', '−$4.0M'])
})

test('contracts show the last season, and a rookie who has not started his clock has none', () => {
  const table = front.contractTable([player(1), player(2, { last: null, rookie: true, new: true })])
  whole(table)
  assert.equal(cell(table, 0, 'Contract'), 'Through season 2')
  assert.equal(cell(table, 1, 'Contract'), 'Renews until his debut · rookie deal')
  assert.equal(cell(table, 1, 'Salary', 'sortValues'), 200)
  assert.equal(cell(table, 1, 'Salary', 'exportValues'), 2)
  assert.deepEqual(table.rows.map((r) => r.playerKey?.id), [1, undefined])
})

test('every general manager has a style in words, a plan and his cap room', () => {
  const club = { id: 1, style: 'Cheapskate', mode: 'Rebuilder', payroll: [7000, 5000, 0, 0, 0], dead: [100, 50, 0, 0, 0] }
  const market = { season: 4, cap: 10000, clubs: [club, { ...club, id: 2 }] }
  const table = front.clubTable(market, new Map([[1, { name: 'A' }], [2, { name: 'B' }]]), 2)
  whole(table)
  assert.equal(cell(table, 0, 'Cap room'), '$30.0M')
  assert.equal(cell(table, 0, 'Room season 5'), '$50.0M')
  assert.equal(cell(table, 0, 'Plan'), 'Builds for later')
  assert.deepEqual(table.rows.map((r) => r.mine), [false, true])
  assert.ok(!table.headers.includes('Young players'), 'an older league has clubs that teach alike')
  const taught = front.clubTable({ ...market, clubs: [{ ...club, teaching: -2 }, { ...club, id: 2, teaching: 0 }] }, new Map([[1, { name: 'A' }], [2, { name: 'B' }]]), 2)
  whole(taught)
  assert.equal(cell(taught, 0, 'Young players'), 'Improve slowest')
  assert.equal(cell(taught, 1, 'Young players'), 'Average')
  assert.equal(taught.headers[taught.start], 'Cap room')
  assert.equal(table.headers[table.start], 'Cap room')
  assert.deepEqual(front.capRows(4, 10000, club)[1].values, ['Season 5', '$49.5M', '$0.5M', '$50.0M'])
})

test('every manager has a style in words', () => {
  const styles = Object.keys(front.MANAGERS)
  const man = (style, id) => ({ id, style, name: 'Man ' + id, age: 50 + id, since: 1, w: 60 + id, l: 40 })
  const market = { clubs: styles.map((style, id) => ({ id, manager: style, skipper: man(style, id) })) }
  const table = front.managerTable(market, new Map(styles.map((_, id) => [id, { name: 'Club ' + id }])), 1)
  whole(table)
  assert.ok(table.rows.every((_, i) => cell(table, i, 'What he does').length > 10))
  assert.deepEqual(table.rows.filter((r) => r.mine).map((r) => r.values[0]), ['Club 1'])
  assert.equal(cell(table, 2, 'Manager'), 'Man 2')
  assert.equal(cell(table, 2, 'Record'), '62\u201340')
  assert.ok(cell(table, 2, 'Record', 'sortValues') > cell(table, 1, 'Record', 'sortValues'))
  const free = front.freeManagerTable([man('Old school', 3), { ...man('Balanced', 4), w: 0, l: 0 }])
  whole(free)
  assert.deepEqual([cell(free, 1, 'Record'), cell(free, 1, 'Record', 'sortValues')], ['0\u20130', null])
})

test('a pick of the draft shows its turn in the round', () => {
  const pick = { id: '3-0', club: 1, name: '1st-round pick', turn: 12, known: false }
  assert.equal(front.describe(pick), '1st-round pick · about 12th')
  assert.equal(front.describe({ ...pick, known: true }), '1st-round pick · 12th')
  assert.deepEqual(front.tradable([pick], 3), [pick])
  assert.deepEqual(front.toggle([1, '3-0'], '3-0'), [1])
})

test('a side of a trade holds three at most', () => {
  assert.deepEqual(front.toggle([1, 2], 3), [1, 2, 3])
  assert.deepEqual(front.toggle([1, 2, 3], 4), [1, 2, 3])
  assert.deepEqual(front.toggle([1, 2, 3], 2), [1, 3])
})

test('a player whose contract is over cannot be traded after the season', () => {
  const players = [player(1, { last: 2 }), player(2, { last: 3 }), player(3, { last: null })]
  assert.deepEqual(front.tradable(players, 2).map((p) => p.id), [1, 2, 3])
  assert.deepEqual(front.tradable(players, 3).map((p) => p.id), [2, 3])
})

test('a refusal has a reason and says what would change it', () => {
  assert.deepEqual(front.verdict({ answer: 'yes' }, 1), ['Yes. We have a deal.'])
  const no = { answer: 'close', reason: 'We are over the cap.', add: { id: 3, name: 'Al Fox' } }
  assert.deepEqual(front.verdict(no, 1), ['Close. We are over the cap.', 'They would say yes if you add Al Fox.'])
  assert.match(front.verdict({ ...no, answer: 'no', add: null }, 1)[1], /^Nothing more/)
  assert.match(front.verdict({ ...no, add: null }, 3)[1], /three already/)
  const after = { cut: [{ name: 'Al Fox' }], signed: [], payroll: [9000] }
  assert.equal(front.consequences(after, 10000, true).length, 2)
  assert.match(front.consequences(after, 10000, true)[0], /^You release Al Fox/)
})

const winter = { season: 3, room: [1000, 2000, 5000, 5000, 5000], least: 50, most: 3000, places: 5, maxKind: 3, roster: [player(1), player(2)] }
const pick = (id, salary, years, more) => ({ ...player(id), ask: salary, salary, years, ...more })

test('the room that is left counts a contract in each of its seasons', () => {
  assert.deepEqual(front.roomLeft(winter, []), [950, 1950, 4950, 4950, 4950])
  assert.deepEqual(front.roomLeft(winter, [pick(3, 250, 2), pick(4, 50, 1)]), [750, 1750, 4950, 4950, 4950])
})

test('choices that the rules refuse get a plain reason', () => {
  const says = (picks, more) => front.pickProblem({ ...winter, ...more }, picks)
  assert.equal(says([]), '')
  assert.equal(says([pick(3, 1000, 1)]), '')
  assert.match(says([pick(3, 1010, 1)]), /season 3/)
  assert.match(says([pick(3, 900, 1), pick(4, 160, 1, { pitcher: true })]), /cap room/)
  assert.match(says([pick(3, 255, 1)]), /steps/)
  assert.match(says([pick(3, 250, 1, { ask: 300 })]), /asks \$3.0M/)
  assert.match(says([pick(3, 3010, 1)]), /\$30.0M/)
  assert.match(says([pick(3, 50, 1), pick(4, 50, 1)]), /3 hitters/)
  assert.equal(says([pick(3, 50, 1), pick(4, 50, 1, { pitcher: true })]), '')
  assert.match(says([pick(3, 50, 1)], { places: 2 }), /2 contracts/)
  // A club that is over the cap already can still let everybody go.
  assert.equal(says([], { room: [0, 0, 0, 0, 0] }), '')
})

test('the last cuts leave a club that the league allows', () => {
  const club = { places: 4, maxKind: 3, minKind: 1, roster: [1, 2, 3, 4, 5].map((id) => player(id, { pitcher: id > 1 })) }
  const says = (ids, more) => front.cutProblem({ ...club, ...more }, new Map(ids.map((id) => [id, {}])))
  assert.match(says([]), /3 pitchers.*1 more/)
  assert.equal(says([2]), '')
  assert.equal(says([2, 3]), '')
  assert.match(says([1, 2]), /at least 1 hitters/)
  assert.match(says([2], { places: 2 }), /2 contracts.*2 more/)
})

test('each offer shows how it ended', () => {
  const offers = [1, 2, 3, 4].map((id) => ({ round: id === 4 ? 2 : 1, id, name: 'P' + id, salary: 100, years: 2 }))
  const signings = [
    { id: 1, club: 1, clubName: 'A', round: 1, salary: 100, years: 2 }, { id: 2, club: 2, clubName: 'B', round: 1, salary: 300, years: 1 },
    { id: 3, club: 2, clubName: 'B', round: 2, salary: 90, years: 1 },
  ]
  const rows = front.offerRows({ offers, signings }, 1)
  assert.deepEqual(rows.map((r) => [r.values[0], r.values[3]]), [
    [2, 'Nobody signed him'], [1, 'Signed with B in round 2'], [1, 'Signed with B for $3.0M and 1 season'], [1, 'He signed with you'],
  ])
  assert.deepEqual(rows.map((r) => r.mine), [false, false, false, true])
})

test('a saved step says what comes next, past the jobs of the assistant', () => {
  const says = (step, assistant = {}, last = false) => front.stepDone({ step, rounds: 5, assistant }, last)
  assert.match(says(0), /Free agency starts/)
  assert.match(says(0, { signings: true }), /assistant made the offers.*last cuts are next/)
  assert.match(says(0, { signings: true, cuts: true }), /club for next season is ready/)
  assert.equal(says(2), 'Round 2 is over.')
  assert.match(says(2, {}, true), /last cuts are next/)
  assert.match(says(5, { cuts: true }), /over.*club for next season is ready/)
  assert.match(says(6), /ready/)
})
