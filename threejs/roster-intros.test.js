import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { calls } from './batter-bank.js'
import { givenNames, familyNames } from './roster-bank.js'
import { openingIntro, batterIntro, stadiumIntroductions } from './batter-pa.js'

// Both the league and exhibitions draw from these lists. Check actual
// combinations so adding a player name to the game exposes any missing take.
const roster = readFileSync(new URL('../sim/crates/bb_game/src/roster.rs', import.meta.url), 'utf8')
const words = list => Array.from(list.matchAll(/"([^"]+)"/g), m => m[1])
const pools = Array.from(roster.matchAll(/given: &\[([^\]]*)\],\s*family: &\[([^\]]*)\]/g),
  ([, given, family]) => [words(given), words(family)])

function hitter(name, top, slot) {
  return {
    index: slot, duration: 3, batter: (top ? 0 : 256) + slot,
    pitch: { batter: name, before: { top, inning: 1, score: [0, 0], outs: 0, bases: [] } },
  }
}

test('every generated hitter gets his batting spot and full name in both halves at normal speed', t => {
  let total = 0, whole = 0
  for (const [first, last] of pools) {
    for (const given of first) for (const family of last) {
      const name = given + ' ' + family
      const slot = total++ % 9 + 1
      if (Object.hasOwn(calls, name)) whole++
      for (const top of [true, false]) {
        const p = hitter(name, top, slot)
        const previous = hitter('', top, slot === 1 ? 9 : slot - 1)
        const call = openingIntro(p, { at: -4.95, first: true }, 1)
        const change = { walkUp: { depart: .5 }, duration: 12 }
        const walk = batterIntro(previous, p, change, 0, 1, false, true)
        for (const intro of [call, walk]) {
          assert.deepEqual(intro.parts.map(part => part.key), ['order' + slot, name], name)
          assert.equal(intro.support > 0, !top)
          assert.equal(intro.visiting, top)
          const part = intro.parts.at(-1)
          if (Object.hasOwn(calls, name)) {
            assert.equal(part.offset, calls[name][0] / 1000)
            assert.ok(!part.pair)
          } else {
            assert.deepEqual(part.pair, [givenNames[given], familyNames[family]])
          }
        }
        assert.ok(call.end <= -.65 && walk.end <= previous.duration + change.duration - .59)
      }
    }
  }
  assert.ok(total > whole && whole > 0)
  t.diagnostic(JSON.stringify({ total, whole, joined: total - whole }))
})

test('the component bank has a quiet gap between every take and never guesses a partial name', () => {
  const file = new URL('./audio/roster-names.mp3', import.meta.url)
  assert.ok(readFileSync(file).length > 0)
  for (const name of ['introductions', 'roster-names']) {
    const standard = readFileSync(new URL(`./audio/${name}.mp3`, import.meta.url))
    const visitor = readFileSync(new URL(`./audio/visiting-${name}.mp3`, import.meta.url))
    assert.ok(visitor.length > 100000)
    assert.ok(!visitor.equals(standard))
  }
  const entries = [...Object.values(givenNames), ...Object.values(familyNames)]
  let next = 0
  for (const [start, length] of entries.sort(([a], [b]) => a - b)) {
    assert.equal(start, next)
    assert.ok(length > 0)
    next += length + 80
  }
  for (const name of [undefined, 'unavailable', 'Unknown ' + Object.keys(familyNames)[0],
    Object.keys(givenNames)[0] + ' Missing', 'constructor toString']) {
    const call = openingIntro(hitter(name, true, 1), { at: -4.95, first: true }, 1)
    assert.deepEqual(call.parts.map(p => p.key), ['order1'])
  }
})

test('one source joins both names, respects a seek into the surname and stops on pause', async t => {
  const [first, last] = pools[0]
  const name = first.flatMap(a => last.map(b => a + ' ' + b)).find(key => !Object.hasOwn(calls, key))
  const play = hitter(name, true, 1)
  const opening = { at: -4.95, first: true }
  const call = openingIntro(play, opening, 1)
  const part = call.parts.at(-1)
  const [[a, firstMs], [b, lastMs]] = part.pair
  const bank = new Float32Array((b + lastMs) * 16)
  bank.fill(.25, a * 16, (a + firstMs) * 16)
  bank.fill(.5, b * 16)
  const previous = globalThis.window
  t.after(() => { globalThis.window = previous })
  globalThis.window = { OfflineAudioContext: class {
    decodeAudioData(data) { return data }
  } }
  const original = {}
  const names = { sampleRate: 16000, getChannelData: () => bank }
  t.mock.method(globalThis, 'fetch', async url => ({
    ok: true, arrayBuffer: async () => url.pathname.endsWith('roster-names.mp3') ? names : original,
  }))
  const starts = []
  const context = {
    currentTime: 0,
    createBuffer(channels, length, rate) {
      assert.equal(channels, 1)
      assert.equal(rate, 16000)
      const samples = new Float32Array(length)
      return { getChannelData: () => samples }
    },
    createGain: () => ({ gain: { setTargetAtTime() {} } }),
    createBufferSource: () => ({
      connect() { return this },
      start(_, offset, duration) { starts.push({ source: this, offset, duration }) },
      stop() { this.stopped = true },
    }),
  }
  const pa = stadiumIntroductions()
  await pa.ready
  pa.select(play, null, null, 0, { opening })
  const update = (at, skip = false) => pa.update(context, {}, skip, at, 1, {}, .9)
  update(call.at)
  update(part.at)
  update(part.at + firstMs / 1000)
  assert.equal(starts.length, 2)
  assert.equal(starts[0].source.buffer, original)
  const data = starts[1].source.buffer.getChannelData(0)
  assert.equal(data.length, (firstMs + lastMs) * 16)
  assert.ok(data.subarray(0, firstMs * 16).every(x => x === .25))
  assert.ok(data.subarray(firstMs * 16).every(x => x === .5))
  const seek = part.at + firstMs / 1000 + .1
  update(seek, true)
  assert.ok(starts[1].source.stopped)
  update(seek)
  assert.equal(starts.length, 3)
  assert.ok(Math.abs(starts[2].offset - (firstMs / 1000 + .1)) < 1e-6)
  assert.ok(Math.abs(starts[2].duration - (lastMs / 1000 - .1)) < 1e-6)
})

test('a short pitching change can fit the full name on its own while keeping both quiet margins', () => {
  const [first, last] = pools[0]
  const name = first.flatMap(a => last.map(b => a + ' ' + b)).find(key => !Object.hasOwn(calls, key))
  const next = hitter(name, true, 2)
  const old = hitter('', true, 1)
  const part = openingIntro(next, { at: -4.95, first: true }, 1).parts.at(-1)
  const duration = .95 + (part.end - part.at) + .60
  const change = { duration, walkUp: { depart: -.2 }, pitchers: {} }
  const intro = batterIntro(old, next, change, 0)
  assert.deepEqual(intro?.parts.map(p => p.key), [name])
  assert.ok(intro.at >= old.duration + .90)
  assert.ok(intro.end <= old.duration + duration - .59)
  assert.equal(batterIntro(old, next, { ...change, duration: duration - .10 }, 0), null)
})

test('the incoming lineup chooses the whole delivery, even after a seek or change of sides', async t => {
  const previous = globalThis.window
  t.after(() => { globalThis.window = previous })
  globalThis.window = { OfflineAudioContext: class { decodeAudioData(data) { return data } } }
  const [first, last] = pools[0]
  const joined = first.flatMap(a => last.map(b => a + ' ' + b)).find(key => !Object.hasOwn(calls, key))
  const whole = Object.keys(calls).find(key => key.includes(' '))
  assert.ok(joined && whole)
  const slots = [...Object.values(givenNames), ...Object.values(familyNames)]
  const size = Math.max(...slots.map(([start, length]) => start + length)) * 16
  let missing
  t.mock.method(globalThis, 'fetch', async url => {
    const file = url.pathname.split('/').at(-1)
    const visiting = file.startsWith('visiting-')
    const bank = { file, sampleRate: 16000 }
    if (file.endsWith('roster-names.mp3')) {
      const samples = new Float32Array(size).fill(visiting ? .25 : .5)
      bank.getChannelData = () => samples
    }
    return { ok: file !== missing, arrayBuffer: async () => bank }
  })
  const starts = []
  const ctx = {
    currentTime: 0,
    createBuffer(_, length) {
      const samples = new Float32Array(length)
      return { getChannelData: () => samples }
    },
    createGain: () => ({ gain: { setTargetAtTime() {} } }),
    createBufferSource: () => ({
      connect() { return this }, stop() {},
      start(_, offset, duration) { starts.push({ buffer: this.buffer, offset, duration }) },
    }),
  }
  for (missing of [null, 'visiting-introductions.mp3', 'visiting-roster-names.mp3']) {
    const pa = stadiumIntroductions()
    await pa.ready
    for (const top of [true, false]) for (const name of [whole, joined]) {
      const expected = top && !missing
      const file = expected ? 'visiting-introductions.mp3' : 'introductions.mp3'
      const play = hitter(name, top, 1)
      const prev = hitter(name, !top, 9)
      const change = { duration: 32, walkUpAt: 12 }
      for (const rate of [1, 2]) for (const opening of [null, { at: -10, substitute: true }]) {
        const intro = opening ? openingIntro(play, opening, rate) : batterIntro(prev, play, change, 1, rate, false, true)
        if (opening) pa.select(play, null, null, 1, { opening })
        else pa.select(prev, play, change, 1, { first: true })
        assert.deepEqual(intro.parts.map(p => p.key), [opening ? 'pinch' : 'order1', name])
        for (const part of intro.parts) {
          const at = part.at + .1 * rate
          const count = starts.length
          pa.update(ctx, {}, true, at, rate)
          assert.equal(pa.update(ctx, {}, false, at, rate), .32)
          assert.equal(starts.length, count + intro.parts.filter(p => p.end > at).length)
          const { buffer, offset, duration } = starts[count]
          if (part.pair) assert.ok(buffer.getChannelData(0).every(x => x === (expected ? .25 : .5)))
          else assert.equal(buffer.file, file)
          assert.ok(Math.abs(offset - part.offset - .1) < 1e-6)
          assert.ok(Math.abs(duration - (part.end - at) / rate) < 1e-6)
        }
      }
    }
  }
})
