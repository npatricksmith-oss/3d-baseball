import assert from 'node:assert/strict'
import test from 'node:test'
import { BATTING, PITCHING, recordLine, seasonTable } from './stats.js'

const line = (columns, more) => ({ ...Object.fromEntries(columns.map(([, { key }]) => [key, 0])), ...more })

test('season tables put the regulars first and keep the club total apart', () => {
  const men = [
    line(BATTING, { name: 'Bench', pa: 4, avg: 0 }),
    line(BATTING, { name: 'Regular', pa: 80, avg: 0.2836, ops: 1.0241, opsPlus: 131.6, war: 0.44 }),
  ]
  const { rows, total } = seasonTable(BATTING, men, line(BATTING, { pa: 84, war: null }))
  assert.deepEqual(rows.map((r) => r.values[0]), ['Regular', 'Bench'])
  const shown = Object.fromEntries(BATTING.map(([title], i) => [title, rows[0].values[i + 1]]))
  assert.equal(shown.AVG, '.284')
  assert.equal(shown.OPS, '1.024')
  assert.equal(shown['OPS+'], '132')
  assert.equal(shown.WAR, '0.4')
  const [, fixedWar] = BATTING.at(-1)
  assert.deepEqual([-0.04, -0.4].map(fixedWar.show), ['0.0', '-0.4'])
  assert.equal(total[0], 'Club')
  assert.equal(total.at(-1), '—')
  assert.deepEqual(men.map((m) => m.name), ['Bench', 'Regular'])
})

test('pitchers show innings and thirds, and a dash for a rate that has no value yet', () => {
  const men = [line(PITCHING, { name: 'Arm', outs: 20, era: 2.7, eraPlus: null })]
  const [{ values }] = seasonTable(PITCHING, men, line(PITCHING, {})).rows
  const shown = Object.fromEntries(PITCHING.map(([title], i) => [title, values[i + 1]]))
  assert.equal(shown.IP, '6.2')
  assert.equal(shown.ERA, '2.70')
  assert.equal(shown['ERA+'], '—')
})

test('a club line gives its record and runs', () => {
  assert.equal(recordLine({ w: 3, l: 1, rs: 20, ra: 9 }), '3–1 · 20 runs scored, 9 allowed')
})
