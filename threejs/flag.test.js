import test from 'node:test'
import assert from 'node:assert/strict'
import { flagLink, isFlagSubmitShortcut, parseFlagLink } from './flag.js'

test('a flag link opens the same play, moment and camera', () => {
  const link = flagLink({ play: 40, t: 2.3456, camera: 'game' })
  assert.equal(link, '#play=41&t=2.346&view=game')
  assert.deepEqual(parseFlagLink(link), { play: 40, t: 2.346, camera: 'game' })
  assert.deepEqual(parseFlagLink('#play=3'), { play: 2, t: null, camera: null })
})

test('an address without a play is ignored', () => {
  for (const hash of ['', '#', '#t=2', '#play=0', '#play=abc']) assert.equal(parseFlagLink(hash), null)
})

test('Ctrl+Enter and Cmd+Enter submit the flag dialog', () => {
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true }), true)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', metaKey: true }), true)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter' }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true, shiftKey: true }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true, altKey: true }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true, repeat: true }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'f', ctrlKey: true }), false)
})
