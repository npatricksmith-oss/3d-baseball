import test from 'node:test'
import assert from 'node:assert/strict'
import { anyPaper, pieces, SHELVES, shelfOf } from './chronicle.js'

test('text comes apart into words and links, and nothing is lost', () => {
  assert.deepEqual(pieces('[[p3|Abe “Dutch” Doe]] beat [[c1|the Gales]].'), [
    { text: 'Abe “Dutch” Doe', page: 'p3' }, { text: ' beat ' }, { text: 'the Gales', page: 'c1' }, { text: '.' },
  ])
  assert.deepEqual(pieces('No links. Just <b>text</b> [once].'), [{ text: 'No links. Just <b>text</b> [once].' }])
  assert.deepEqual(pieces(''), [])
})

test('every shelf holds its own page, and the pages that open from it', () => {
  for (const [label, page] of SHELVES) assert.equal(shelfOf(page), label)
  const inside = {
    Newspapers: ['papers1950', 'papere12', 'papere12x'], Interviews: ['talk7'], People: ['p0', 'find:smith', 'find:papers'],
    Seasons: ['y1980'], Clubs: ['c29'], 'Tall tales': ['a4', 'r2'],
  }
  for (const [label, pages] of Object.entries(inside)) for (const page of pages) assert.equal(shelfOf(page), label, page)
})

test('a surprise is one of the front pages of the year', () => {
  const page = { blocks: [{ t: 'text', text: 'x' }, { t: 'list', items: [{ open: 'papere1' }, { open: 'p5' }, {}, { open: 'papere9x' }] }] }
  assert.deepEqual([0, 0.49, 0.5, 0.999].map((r) => anyPaper(page, () => r)), ['papere1', 'papere1', 'papere9x', 'papere9x'])
  assert.equal(anyPaper({ blocks: [] }), undefined)
})
