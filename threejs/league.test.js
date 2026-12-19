import test from 'node:test'
import assert from 'node:assert/strict'
import { battingLines, divisions } from './league.js'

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
