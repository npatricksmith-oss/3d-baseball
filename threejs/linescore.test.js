import assert from 'node:assert/strict'
import test from 'node:test'
import { CARD_SECONDS, cardFor, cardRows, cardTitle, holdLeft, lineScoreCard, nextAfterCard } from './linescore.js'

// A card as the sim exports it on the play that ends a half.
function play({ inning, top, runs, final = false, hits = [0, 0], errors = [0, 0] }) {
  const total = runs.map((r) => r.reduce((a, b) => a + b, 0))
  return { pitch: { before: { inning, top }, lineScore: { runs, total, hits, errors, final } } }
}
const zeros = (n) => Array(n).fill(0)

test('a regular break names the half, fills played innings and leaves the rest empty up to nine', () => {
  const p = play({ inning: 3, top: true, runs: [[0, 1, 0], [2, 0]], hits: [3, 4], errors: [1, 0] })
  assert.equal(cardTitle(p), 'Middle of the 3rd')
  const { columns, rows } = cardRows(p, ['BOS', 'NYL'])
  assert.equal(columns, 9)
  assert.deepEqual(rows[0].cells, ['0', '1', '0', '', '', '', '', '', ''])
  assert.deepEqual(rows[1].cells, ['2', '0', '', '', '', '', '', '', ''])
  assert.deepEqual([rows[0].code, rows[0].r, rows[0].h, rows[0].e], ['BOS', '1', '3', '1'])
  assert.deepEqual([rows[1].code, rows[1].r, rows[1].h, rows[1].e], ['NYL', '2', '4', '0'])
  assert.equal(cardTitle(play({ inning: 1, top: false, runs: [[0], [0]] })), 'End of the 1st')
  assert.equal(cardTitle(play({ inning: 12, top: false, runs: [zeros(12), zeros(12)] })), 'End of the 12th')
  assert.equal(cardTitle(play({ inning: 22, top: true, runs: [zeros(22), zeros(21)] })), 'Middle of the 22nd')
})

test('extra innings add columns for both clubs', () => {
  const p = play({ inning: 11, top: false, runs: [zeros(11), [...zeros(10), 1]], final: true })
  const { columns, rows } = cardRows(p)
  assert.equal(columns, 11)
  assert.equal(rows[0].cells.length, 11)
  assert.equal(rows[1].cells[10], '1')
  assert.equal(cardTitle(p), 'Final · 11 innings')
})

test('a game that ends without the last home half shows X there and nothing after it', () => {
  const p = play({ inning: 9, top: true, runs: [zeros(9), [3, ...zeros(7)]], final: true })
  const { rows } = cardRows(p)
  assert.deepEqual(rows[1].cells, ['3', '0', '0', '0', '0', '0', '0', '0', 'X'])
  assert.equal(cardTitle(p), 'Final')
  // Not final: the same shape is only a half-inning break, so no X.
  assert.equal(cardRows(play({ inning: 9, top: true, runs: [zeros(9), [3, ...zeros(7)]] })).rows[1].cells[8], '')
  // A walk-off home half has its own entry and no X.
  const walkOff = play({ inning: 9, top: false, runs: [zeros(9), [...zeros(8), 1]], final: true })
  assert.equal(cardRows(walkOff).rows[1].cells[8], '1')
})

test('only plays that end a half carry a card', () => {
  const plays = [{ pitch: {} }, play({ inning: 1, top: true, runs: [[0], []] })]
  assert.equal(cardFor(plays, 0), null)
  assert.ok(cardFor(plays, 1))
  assert.equal(cardFor(plays, 2), null)
})

test('five real seconds, held by pause and unaffected by playback speed', () => {
  assert.equal(CARD_SECONDS, 5)
  let left = CARD_SECONDS
  for (let i = 0; i < 49; i++) left = holdLeft(left, 100, true)
  assert.ok(left > 0)
  left = holdLeft(left, 100, true)
  assert.ok(Math.abs(left) < 1e-9)
  // Paused: the clock stands still however long the frame.
  assert.equal(holdLeft(3.2, 60000, false), 3.2)
  // Never below zero.
  assert.equal(holdLeft(0.05, 5000, true), 0)
})

test('Enter on a card goes on to the next half, and on the final card only closes it', () => {
  const half = (inning, top, final = false) => play({ inning, top, runs: [[0], [0]], final })
  const plays = [{ pitch: {} }, half(1, true), { pitch: {} }, { pitch: {} }, half(1, false), half(9, false, true)]
  // The card after play 1 continues with the very next play, started playing even if paused.
  assert.equal(nextAfterCard(plays, 1), 2)
  assert.equal(nextAfterCard(plays, 4), 5)
  // The final card has nothing to go on to.
  assert.equal(nextAfterCard(plays, 5), null)
  // No card, no next play.
  assert.equal(nextAfterCard(plays, 0), null)
})

test('lineScoreCard honors custom holdSeconds while defaulting to CARD_SECONDS', () => {
  const prev = globalThis.document
  const el = (tag) => ({
    tagName: tag.toUpperCase(),
    textContent: '',
    className: '',
    hidden: false,
    children: [],
    append(...items) { this.children.push(...items) },
    replaceChildren(...items) { this.children = items },
    createTHead() { return { insertRow: () => el('tr') } },
    createTBody() { return { insertRow: () => el('tr') } },
  })
  globalThis.document = { createElement: el }
  try {
    const root = el('aside')
    const card = lineScoreCard(root)
    const sample = play({ inning: 2, top: true, runs: [[0, 1], [0]] })
    card.show(sample, ['AWY', 'HOM'], true, 2)
    assert.equal(card.tick(1500, true), false)
    assert.equal(card.tick(500, true), true)

    card.show(sample, ['AWY', 'HOM'], true, 0)
    assert.equal(card.tick(0, true), true)
  } finally {
    globalThis.document = prev
  }
})
