import test from 'node:test'
import assert from 'node:assert/strict'
import { scoreHistory, scoreFrame, twoRows } from './park-board.js'
import { scoreboard } from './scoreboard.js'

const before = { top: true, inning: 1, outs: 0, balls: 0, strikes: 1, score: [0, 0], bases: [] }
const after = { ...before, score: [1, 0], outs: 2 }

test('each out appears at its signal and the result waits for the final call', () => {
  const play = { pitch: { before, after }, summary: 'Single, two runners out' }
  const signals = [{ at: 1, kind: 'out' }, { at: 2, kind: 'safe' }, { at: 3, kind: 'out' }]
  assert.equal(scoreFrame(play, false, .99, signals), before)
  assert.equal(scoreFrame(play, false, 1, signals).outs, 1)
  assert.equal(scoreFrame(play, true, 2, signals).score[0], 0)
  assert.equal(scoreFrame(play, true, 3, signals), after)
  const show = scoreboard([play], { children: [{}, {}, {}, {}] })
  for (let repeat = 0; repeat < 3; repeat++) {
    const live = show(0, false, 1.5, null, signals)
    assert.deepEqual(live.hits, [0,0])
    assert.equal(live.result, '—')
    const complete = show(0, true, 4, null, signals)
    assert.deepEqual(complete.hits, [1,0])
    assert.deepEqual(complete.runs, [[1], []])
    assert.equal(complete.result, play.summary)
  }
})

test('double plays are not hits, and official totals replace provisional counts', () => {
  const history = scoreHistory([
    { pitch: { before, after }, summary: 'Double play: ground out' },
    { pitch: { before, after, lineScore: { hits: [2, 0], runs: [[3], []] } }, summary: 'Double' },
  ])
  assert.deepEqual(history[1].hits, [0, 0])
  assert.deepEqual(history[2], { hits: [2, 0], runs: [[3], []] })
})

test('a long result takes two rows of nearly the same length on the outfield board', () => {
  assert.deepEqual(twoRows('Single to left'), ['Single to left'])
  const long = 'Force out at second on a ball hit to short, Baker out, Diaz to Ellis, batter safe at first'
  const rows = twoRows(long)
  assert.equal(rows.length, 2)
  assert.equal(rows.join(' '), long)
  assert.ok(Math.abs(rows[0].length - rows[1].length) < 12, rows.join(' | '))
})
