import test from 'node:test'
import assert from 'node:assert/strict'
import { baseOccupancy, scoreboard } from './scoreboard.js'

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
