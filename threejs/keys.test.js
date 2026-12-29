import test from 'node:test'
import assert from 'node:assert/strict'
import { closeupToggles, settingsOpens, spaceToggles, statsOpens, trackingToggles, typesText, zoneToggles } from './keys.js'

const space = (target, mods = {}) => ({ code: 'Space', key: ' ', target, ...mods })
const zKey = (target, mods = {}) => ({ code: 'KeyZ', key: 'z', target, ...mods })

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

test('Z toggles the strike zone outside text inputs and ignores modifiers (#280)', () => {
  for (const target of controls) {
    assert.equal(zoneToggles(zKey(target)), true, `${target.tagName} ${target.type ?? ''}`)
  }
  assert.equal(zoneToggles(zKey(null)), true)
  for (const target of textBoxes) {
    assert.equal(zoneToggles(zKey(target)), false, target.tagName)
  }
  const body = { tagName: 'BODY' }
  for (const mod of ['ctrlKey', 'altKey', 'metaKey', 'shiftKey'])
    assert.equal(zoneToggles(zKey(body, { [mod]: true })), false, mod)
})


test('C toggles the fielder close-up outside text inputs and ignores modifiers', () => {
  const cKey = (target, mods = {}) => ({ code: 'KeyC', key: 'c', target, ...mods })
  const body = { tagName: 'BODY' }
  assert.equal(closeupToggles(cKey(body)), true)
  assert.equal(closeupToggles(zKey(body)), false)
  for (const target of textBoxes) assert.equal(closeupToggles(cKey(target)), false, target.tagName)
  assert.equal(trackingToggles({ code: 'KeyS', target: body }), true)
  assert.equal(trackingToggles(cKey(body)), false)
  for (const target of textBoxes) assert.equal(trackingToggles({ code: 'KeyS', target }), false, target.tagName)
  for (const mod of ['ctrlKey', 'altKey', 'metaKey', 'shiftKey'])
    assert.equal(closeupToggles(cKey(body, { [mod]: true })), false, mod)
})

test('B opens the statistics, but not while typing or with another key held', () => {
  const key = (more = {}) => ({ code: 'KeyB', target: { tagName: 'BUTTON' }, ...more })
  assert.equal(statsOpens(key()), true)
  assert.equal(statsOpens(key({ target: { tagName: 'TEXTAREA' } })), false)
  assert.equal(statsOpens(key({ ctrlKey: true })), false)
  assert.equal(statsOpens(key({ code: 'KeyV' })), false)
})

test('Comma opens game settings outside text inputs and ignores modifiers', () => {
  const key = (more = {}) => ({ code: 'Comma', key: ',', target: { tagName: 'BODY' }, ...more })
  assert.equal(settingsOpens(key()), true)
  for (const target of textBoxes) assert.equal(settingsOpens(key({ target })), false, target.tagName)
  for (const mod of ['ctrlKey', 'altKey', 'metaKey', 'shiftKey'])
    assert.equal(settingsOpens(key({ [mod]: true })), false, mod)
})
