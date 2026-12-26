import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { paSystem } from './pa-system.js'
import { calls } from './batter-bank.js'
import { batterIntro, batterChanged, entersToHit, firstTrip, openingIntro, stadiumIntroductions } from './batter-pa.js'
import { musicCues } from './music.js'

const names = Object.keys(calls).filter(k => k.includes(' '))
function make(id, slot, number, name, top = false) {
  return {
    duration: 3, index: 10, batter: slot,
    actors: [{ id: slot, fielding: true, playerId: 88 }, { id: slot, fielding: false, playerId: id, number }],
    pitch: { batter: name, before: { top, inning: 4, outs: 1, score: [0, 0], bases: [] } },
  }
}
const old = make(50, 1, 80, names[0])
const next = make(51, 2, 7, names[1])
const walk = { duration: 12, walkUp: { depart: .5 } }
const keys = intro => intro.parts.map(part => part.key)

test('a substitute gets a new call in the same lineup spot, another pitch or relief alone does not', () => {
  const sub = make(52, 1, 0, names[2])
  const relief = { ...walk, pitchers: {} }
  assert.equal(batterChanged(old, old), false)
  assert.equal(batterChanged(old, sub), true)
  assert.equal(batterChanged(old, { ...sub, pitch: old.pitch }), true)
  assert.equal(batterIntro(old, old, walk, 3), null)
  assert.equal(batterIntro(old, old, relief, 3), null)
  assert.deepEqual(keys(batterIntro(old, sub, walk, 3)), ['pinch', sub.pitch.batter])
  assert.deepEqual(keys(batterIntro(old, next, walk, 3, 1, true)), ['pinch', next.pitch.batter])
  assert.deepEqual(keys(openingIntro(sub, { at: -6.5, substitute: true }, 1)), ['pinch', sub.pitch.batter])
  assert.equal(openingIntro(sub, null, 1), null)
})

test('use the order even without player numbers and never speak a jersey as a fallback', () => {
  const visitor = make(undefined, 1, undefined, names[3], true)
  const legacy = make(undefined, 1, undefined, names[4], true)
  assert.equal(batterChanged(legacy, visitor), true)
  const call = batterIntro(legacy, visitor, walk, 6)
  assert.deepEqual(keys(call), ['pinch', visitor.pitch.batter])
  assert.equal(call.support, 0)
  const unknown = make(80, 4, 99, 'New prospect')
  assert.deepEqual(keys(batterIntro(old, unknown, walk, 2)), ['order4'])
  assert.equal(batterIntro(old, { ...unknown, batter: 0 }, walk, 2), null)
  assert.ok(!Object.keys(calls).some(key => /^\d+$/.test(key)))
})

test('the first trip through each lineup uses first to ninth, including after the inning changes', () => {
  const plays = []
  for (const side of [0, 256]) {
    for (let slot = 1; slot <= 9; slot++) {
      const p = make(side + slot, side + slot, 99 - slot, names[slot], side === 0)
      if (slot > 3) p.pitch.before.inning++
      const index = plays.push(p) - 1
      assert.equal(firstTrip(plays, index), true)
      const call = openingIntro(p, { at: -4.95, first: firstTrip(plays, index) }, 1)
      assert.deepEqual(keys(call), ['order' + slot, p.pitch.batter])
      assert.ok(call.end <= -.65)
    }
  }
  const later = new Set()
  for (let index = 0; index < 18; index++) {
    const repeat = { ...plays[index], index }
    plays.push(repeat)
    assert.equal(firstTrip(plays, plays.length - 1), false)
    const call = openingIntro(repeat, { at: -5 }, 1)
    const tag = keys(call)[0]
    if (tag.startsWith('order')) assert.equal(tag, 'order' + (repeat.batter & 127))
    else later.add(tag)
    assert.deepEqual(openingIntro(repeat, { at: -5 }, 1), call)
  }
  assert.deepEqual(later, new Set(['now1', 'now2', 'now3']))
})

test('all names and the lineup calls fit before play resumes at their natural speed', () => {
  assert.ok(readFileSync(new URL('./audio/introductions.mp3', import.meta.url)).length > 100000)
  let position = 0
  for (const [offset, length] of Object.values(calls).sort(([a], [b]) => a - b)) {
    assert.equal(offset, position)
    assert.ok(length > 0)
    position += length + 80
  }
  assert.ok(names.length > 0)
  let heard = 0
  for (const [n, name] of names.entries()) {
    const player = make(51, 256 + n % 9 + 1, n, name)
    for (const rate of [1, 2]) {
      const intro = batterIntro(old, player, walk, 29, rate, false, true)
      if (rate === 1 || intro.parts.length > 1) assert.equal(keys(intro)[0], 'order' + (n % 9 + 1))
      assert.equal(keys(intro).at(-1), player.pitch.batter)
      assert.ok(intro.end <= old.duration + walk.duration - rate * .55)
      for (const part of intro.parts) {
        assert.ok(Math.abs((part.end - part.at) / rate - calls[part.key][1] / 1000) < 1e-6)
        heard++
      }
    }
  }
  assert.ok(heard >= names.length * 3)
  assert.equal(batterIntro(old, next, { ...walk, duration: 1 }, 29), null)
  assert.equal(batterIntro(old, next, walk, 29, 4), null)
})

test('a close game lifts the home introduction, with the song under the call and a cheer after the name', async t => {
  const hot = structuredClone(next)
  Object.assign(hot.pitch.before, { inning: 9, bases: [null, 2, 3] })
  const plan = batterIntro(old, hot, walk, 4)
  assert.ok(plan.support > batterIntro(old, next, walk, 4).support)
  const song = musicCues(old, hot, walk, 4).find(c => c.kind === 'walkUp')
  assert.equal(plan.entrance, song.at)
  assert.ok(plan.at > song.at)
  const saved = globalThis.window
  t.after(() => { globalThis.window = saved })
  globalThis.window = { OfflineAudioContext: class { decodeAudioData() { return {} } } }
  t.mock.method(globalThis, 'fetch', async () => ({ ok: true, arrayBuffer: async () => new ArrayBuffer(4) }))
  const starts = []
  let stopped = 0
  const node = () => ({ gain: { setTargetAtTime() {} }, connect(to) { return to } })
  const ctx = { currentTime: 1, createGain: node,
    createBufferSource: () => ({ ...node(), start(...args) { starts.push(args) }, stop() { stopped++ } }) }
  const pa = stadiumIntroductions()
  await pa.ready
  pa.select(old, hot, walk, 4)
  const levels = { cheer: 0, applause: 0 }
  const update = (at, skip = false) => pa.update(ctx, {}, skip, at, 1, levels, .9)
  assert.ok(update(plan.at + .2) < .6)
  assert.ok(levels.applause > 0)
  assert.equal(starts.length, 1)
  update(plan.at + .3)
  assert.equal(starts.length, 1)
  update(plan.at + .4, true)
  assert.equal(stopped, 1)
  update(plan.at + .4)
  assert.ok(Math.abs(starts.at(-1)[1] - plan.parts[0].offset - .4) < 1e-7)
  assert.equal(update(plan.end + 1), 1)
  assert.ok(levels.cheer > .3)
  pa.select(old, next, walk, 4)
  assert.equal(stopped, 2)
})

test('a new pinch hitter enters from the bench, a player already in the field gets his regular call', () => {
  const sub = make(52, 1, 29, names[5])
  const hit = [old, next, sub]
  assert.ok(entersToHit(hit, hit.length - 1))
  const field = structuredClone(hit)
  field[1].actors.push({ playerId: 52, fielding: true, id: 3 })
  assert.equal(entersToHit(field, field.length - 1), false)
  assert.equal(entersToHit([old, next, old], 2), false)
  assert.equal(entersToHit([old, old], 1), false)
})

test('a late defensive organ reply still leaves a visiting announcement before the next pitch', () => {
  const visitor = make(10, 2, 49, names[6], true)
  const before = make(11, 1, 48, names[7], true)
  before.pitch.before.inning = visitor.pitch.before.inning = 9
  visitor.pitch.before.outs++
  const brief = { ...walk, duration: 8 }
  const organ = musicCues(before, visitor, brief, 0).find(c => c.kind === 'organ')
  assert.ok(organ)
  const intro = batterIntro(before, visitor, brief, 0)
  assert.ok(intro.at >= organ.at)
  assert.equal(keys(intro).at(-1), visitor.pitch.batter)
  assert.ok(intro.end < before.duration + brief.duration - .5)
})

test('PA has a centered horn and distinct stadium returns on either side at phone sample rates', () => {
  for (const sampleRate of [44100, 48000]) {
    const filters = []
    const convolver = { connect() {} }
    const channels = []
    const context = {
      sampleRate,
      createBiquadFilter() {
        const filter = { frequency: {}, gain: {}, Q: {}, connect(to) { return to } }
        filters.push(filter)
        return filter
      },
      createBuffer(n, size) {
        for (let i = 0; i < n; i++) channels.push(new Float32Array(size))
        return { getChannelData: i => channels[i] }
      },
      createConvolver: () => convolver,
    }
    const horn = paSystem(context, {})
    assert.equal(horn.type, 'bandpass')
    assert.ok(filters.some(f => f.type === 'lowpass'))
    assert.equal(convolver.normalize, false)
    assert.equal(channels.length, 2)
    assert.notDeepEqual(channels[0], channels[1])
    for (const data of channels) {
      assert.ok(data.subarray(0, sampleRate * .02).every(x => x === 0))
      assert.ok(data.subarray(sampleRate * .09, sampleRate * .13).some(x => x > .3))
      assert.ok(data.subarray(sampleRate * .7).every(x => Math.abs(x) < .001))
    }
  }
})
