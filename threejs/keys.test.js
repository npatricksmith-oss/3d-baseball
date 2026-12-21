import test from 'node:test'
import assert from 'node:assert/strict'
import { spaceToggles, typesText } from './keys.js'

const space = (target, mods = {}) => ({ code: 'Space', key: ' ', target, ...mods })

// Every control in the viewer's header and play bar that is not a text box.
const controls = [
  { tagName: 'BUTTON' },
  { tagName: 'SELECT' },
  { tagName: 'INPUT', type: 'range' },
  { tagName: 'INPUT', type: 'checkbox' },
  { tagName: 'CANVAS' },
  { tagName: 'BODY' },
]
const textBoxes = [
  { tagName: 'TEXTAREA' },
  { tagName: 'INPUT', type: 'text' },
  { tagName: 'INPUT' },
  { tagName: 'INPUT', type: 'Search' },
  { tagName: 'DIV', isContentEditable: true },
]

test('Space plays and pauses whatever control has focus (#432)', () => {
  for (const target of controls) {
    assert.equal(typesText(target), false, target.tagName)
    assert.equal(spaceToggles(space(target)), true, `${target.tagName} ${target.type ?? ''}`)
  }
  assert.equal(spaceToggles(space(null)), true)
})

test('Space types a space in a text box', () => {
  for (const target of textBoxes) {
    assert.equal(typesText(target), true, target.tagName)
    assert.equal(spaceToggles(space(target)), false)
  }
})

test('Space with Ctrl, Alt or Cmd and other keys leave the replay alone', () => {
  const body = { tagName: 'BODY' }
  for (const mod of ['ctrlKey', 'altKey', 'metaKey'])
    assert.equal(spaceToggles(space(body, { [mod]: true })), false, mod)
  assert.equal(spaceToggles({ code: 'Enter', key: 'Enter', target: body }), false)
  assert.equal(spaceToggles({ code: 'KeyK', key: 'k', target: body }), false)
})
