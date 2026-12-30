import test from 'node:test'
import assert from 'node:assert/strict'
import { playName, sameGame } from './reports.js'

const report = {
  seed: '14054',
  game: 'Whole game',
  play: "Inning 1 · Pitch 7/307 · Logan Marshall (entry 7 in the viewer's play list)",
  link: '#play=7&t=0.780&view=broadcast',
}

test('a report names the play as the play list does', () => {
  assert.equal(playName(report.play), 'Inning 1 · Pitch 7/307 · Logan Marshall')
})

test('only reports from the game on screen offer to go to the moment', () => {
  assert.ok(sameGame(report, { seed: '14054', league: false }))
  assert.ok(!sameGame(report, { seed: '7', league: false }))
  assert.ok(!sameGame(report, { seed: '14054', league: true }))
  assert.ok(!sameGame({ ...report, game: 'League game, day 3, BOS @ NYC' }, { seed: '14054' }))
  assert.ok(!sameGame({ ...report, game: 'Practice game, BOS @ NYC' }, { seed: '14054' }))
  assert.ok(!sameGame({ ...report, link: '' }, { seed: '14054' }))
})

test('This game needs the same clubs in the same order, including a seed-only game', () => {
  const custom = { ...report, away: 0, home: 27 }
  assert.ok(sameGame(custom, { seed: report.seed, away: 0, home: 27 }))
  for (const game of [{}, { away: 1, home: 3 }, { away: 27, home: 0 }])
    assert.ok(!sameGame(custom, { seed: report.seed, ...game }))
  assert.ok(!sameGame(report, custom))
})
