import test from 'node:test'
import assert from 'node:assert/strict'
import { baseOccupancy, runnerDots, scoreboard, worldToDiamond } from './scoreboard.js'

test('baseOccupancy reports occupied bases and label in 1st-2nd-3rd order', () => {
  assert.deepEqual(baseOccupancy([]), {
    occupied: [false, false, false],
    names: [],
    label: 'Bases empty',
  })
  assert.deepEqual(baseOccupancy([null, null, null]), {
    occupied: [false, false, false],
    names: [],
    label: 'Bases empty',
  })
  assert.deepEqual(baseOccupancy([12, null, 7]), {
    occupied: [true, false, true],
    names: ['1st', '3rd'],
    label: '1st, 3rd',
  })
  assert.deepEqual(baseOccupancy([1, 2, 3]), {
    occupied: [true, true, true],
    names: ['1st', '2nd', '3rd'],
    label: '1st, 2nd, 3rd',
  })
})

function mockBaseRect(index) {
  const classes = new Set()
  return {
    dataset: { base: String(index) },
    classList: {
      toggle(name, on) {
        if (on) classes.add(name)
        else classes.delete(name)
      },
      contains(name) {
        return classes.has(name)
      },
    },
  }
}

test('scoreboard updates the bases diamond classes and aria-label without overwriting the SVG', () => {
  const rects = [mockBaseRect(1), mockBaseRect(0), mockBaseRect(2)]
  const attrs = {}
  const diamond = {
    querySelectorAll: () => rects,
    setAttribute: (k, v) => { attrs[k] = v },
  }
  const countText = {}
  const countContainer = {
    querySelector: (sel) => (sel === '.score-count' ? countText : null),
  }
  const board = {
    children: [{}, countContainer, {}, {}],
    querySelector: (sel) => (sel === '.bases-diamond' ? diamond : null),
  }
  const before = { top: true, inning: 1, outs: 1, balls: 1, strikes: 2, bases: [42, null, 19], score: [0, 0] }
  const after = { ...before, outs: 2, bases: [null, null, null] }
  const play = { pitch: { before, after, batter: 'Batter', pitcher: 'Pitcher' }, summary: 'Fly out' }

  const show = scoreboard([play], board)
  show(0, false)
  assert.equal(rects[0].classList.contains('occupied'), false) // 2nd
  assert.equal(rects[1].classList.contains('occupied'), true)  // 1st
  assert.equal(rects[2].classList.contains('occupied'), true)  // 3rd
  assert.equal(attrs['aria-label'], 'Runners on 1st, 3rd')
  assert.equal(countText.textContent, '1–2   ·   1 out   ·   1st, 3rd')
  assert.equal(countContainer.textContent, undefined)

  show(0, true)
  assert.equal(rects.some((r) => r.classList.contains('occupied')), false)
  assert.equal(attrs['aria-label'], 'Bases empty')
  assert.equal(countText.textContent, '1–2   ·   2 out   ·   Bases empty')
})

test('worldToDiamond maps home and all three bases cleanly', () => {
  const base = 27.432
  const d = base / Math.SQRT2
  assert.deepEqual(worldToDiamond(0, 0, base), { x: 19, y: 25 })
  assert.deepEqual(worldToDiamond(d, d, base), { x: 28, y: 16 })
  assert.deepEqual(worldToDiamond(0, 2 * d, base), { x: 19, y: 7 })
  assert.deepEqual(worldToDiamond(-d, d, base), { x: 10, y: 16 })
})

test('runnerDots tracks leads, turns, fouls, outs, scores, and clears on the third out', () => {
  const base = 27.432
  const d = base / Math.SQRT2

  // Runner on 1st advances and scores while batter leaves the box and stops at 1st.
  const scorePlay = {
    pitch: {
      call: 'InPlay',
      before: { outs: 1, bases: [10, null, null] },
      after: { outs: 1, bases: [20, null, null] },
    },
    actors: [
      { id: 10, fielding: false, track: [[0, [d, d, 0], 0], [1, [0, 2 * d, 0], 0], [2, [-d, d, 0], 0], [3, [0, 0, 0], 0]] },
      { id: 20, fielding: false, track: [[0, [0.5, 0.5, 0], 0], [1, [d * 0.5, d * 0.5, 0], 0], [3, [d, d, 0], 0]] },
      { id: 0x80, fielding: true, track: [[0, [d, d, 0], 0]] },
    ],
  }
  const atStart = runnerDots(scorePlay, 0, false, base)
  assert.equal(atStart.length, 1) // batter hidden at home
  assert.equal(atStart[0].id, 10)
  assert.equal(atStart[0].status, 'active')

  const mid = runnerDots(scorePlay, 1, false, base)
  assert.equal(mid.length, 2) // both runner and batter visible
  const scored = runnerDots(scorePlay, 3, false, base).find((dot) => dot.id === 10)
  assert.equal(scored.status, 'scored')

  // Uncaught foul never marks runners out or scored and restores starting bases when done.
  const foulPlay = {
    pitch: {
      call: 'Foul',
      before: { outs: 1, bases: [10, null, null] },
      after: { outs: 1, bases: [10, null, null] },
    },
    actors: [
      { id: 10, fielding: false, track: [[0, [d, d, 0], 0], [1, [d * 0.6, d * 1.4, 0], 0]] },
    ],
  }
  assert.equal(runnerDots(foulPlay, 1, false, base)[0].status, 'active')
  assert.deepEqual(runnerDots(foulPlay, 2, true, base), [{ id: 10, x: 28, y: 16, status: 'active' }])

  // Runner thrown out gets status 'out' near the end, and third out clears the diamond when done.
  const outPlay = {
    pitch: {
      call: 'InPlay',
      before: { outs: 2, bases: [10, null, null] },
      after: { outs: 0, bases: [null, null, null] },
    },
    actors: [
      { id: 10, fielding: false, track: [[0, [d, d, 0], 0], [1, [d * 0.2, d * 1.8, 0], 0]] },
    ],
  }
  assert.equal(runnerDots(outPlay, 1, false, base)[0].status, 'out')
  assert.deepEqual(runnerDots(outPlay, 1, true, base), [])
})
