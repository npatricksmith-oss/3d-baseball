import test from 'node:test'
import assert from 'node:assert/strict'
import { flagLink, parseFlagLink } from './flag.js'

test('a flag link opens the same play, moment and camera', () => {
  const link = flagLink({ play: 40, t: 2.3456, camera: 'game' })
  assert.equal(link, '#play=41&t=2.346&view=game')
  assert.deepEqual(parseFlagLink(link), { play: 40, t: 2.346, camera: 'game' })
  assert.deepEqual(parseFlagLink('#play=3'), { play: 2, t: null, camera: null })
})

test('an address without a play is ignored', () => {
  for (const hash of ['', '#', '#t=2', '#play=0', '#play=abc']) assert.equal(parseFlagLink(hash), null)
})
