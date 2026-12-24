import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { FASTEST, SLOWEST, speedForKey, speedText } from './playback-speed.js'

const page = readFileSync(new URL('./index.html', import.meta.url), 'utf8')
const menu = [...page.match(/<select id="speed"[^]*?<\/select>/)[0].matchAll(/value="([^"]+)"/g)].map((m) => Number(m[1]))
const press = (key, rate, more = {}) => speedForKey({ key, target: { tagName: 'BODY' }, ...more }, rate)

test('1 to 5 jump to 1×, 2×, 4×, 6× and 10× from any speed, and each is on the menu', () => {
  for (const rate of [...menu, 1.75]) {
    const speeds = ['1', '2', '3', '4', '5'].map((key) => press(key, rate))
    assert.deepEqual(speeds, [1, 2, 4, 6, 10])
    for (const speed of speeds) assert.ok(menu.includes(speed), `${speed}`)
  }
})

test('minus and equals go through every quarter and stop at the slowest and the fastest', () => {
  for (let rate = SLOWEST; rate < FASTEST; rate += 0.25) {
    assert.equal(press('=', rate), rate + 0.25)
    assert.equal(press('+', rate, { shiftKey: true }), rate + 0.25)
    assert.equal(press('-', rate + 0.25), rate)
  }
  assert.equal(press('-', SLOWEST), SLOWEST)
  assert.equal(press('=', FASTEST), FASTEST)
})

test('from the 1/16× spin view, equals goes to ¼× and minus does nothing', () => {
  assert.equal(press('=', 1 / 16), 0.25)
  assert.equal(press('-', 1 / 16), 1 / 16)
})

test('speed keys leave text boxes, browser shortcuts and other keys alone', () => {
  for (const key of ['1', '5', '-', '=']) {
    assert.equal(press(key, 1, { target: { tagName: 'TEXTAREA' } }), null)
    for (const mod of ['ctrlKey', 'altKey', 'metaKey']) assert.equal(press(key, 1, { [mod]: true }), null, mod)
    assert.notEqual(press(key, 1, { target: { tagName: 'SELECT' } }), null)
  }
  for (const key of ['0', '6', ' ', 'ArrowLeft', 'constructor']) assert.equal(press(key, 1), null, key)
})

test('speeds between the menu ones read like the menu', () => {
  assert.deepEqual([0.75, 1.25, 2.5, 3, 9.75].map(speedText), ['¾×', '1¼×', '2½×', '3×', '9¾×'])
})
