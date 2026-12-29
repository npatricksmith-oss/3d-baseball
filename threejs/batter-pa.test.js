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

test('a pinch hitter without a recording gets the batting spot or silence, never a dangling lead-in', () => {
  for (let slot = 1; slot <= 9; slot++) {
    const sub = make(52, slot, 0, undefined)
    const opening = { at: -5, substitute: true }
    assert.deepEqual(keys(openingIntro(sub, opening, 1)), ['order' + slot])
    assert.deepEqual(keys(batterIntro(old, sub, walk, 1, 1, true)), ['order' + slot])
    assert.equal(openingIntro(sub, { ...opening, at: -1 }, 1), null)
  }
  assert.equal(batterIntro(old, make(52, 0, 0, undefined), walk, 1, 1, true), null)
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

async function announcer(t) {
  const saved = globalThis.window
  t.after(() => { globalThis.window = saved })
  globalThis.window = { OfflineAudioContext: class { decodeAudioData() { return {} } } }
  t.mock.method(globalThis, 'fetch', async () => ({ ok: true, arrayBuffer: async () => new ArrayBuffer(4) }))
  const starts = []
  const stops = []
  const node = () => ({ gain: { setTargetAtTime() {} }, connect(to) { return to } })
  const ctx = { currentTime: 1, createGain: node,
    createBufferSource: () => ({ ...node(), start(...args) { starts.push(args) }, stop(at) { stops.push(at) } }) }
  const pa = stadiumIntroductions()
  await pa.ready
  return { pa, starts, ctx, stops }
}

test('both lineups start whole phrases and names on the audio clock across uneven draws', async t => {
  const { pa, starts, ctx } = await announcer(t)
  const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-6, a + ' vs ' + b)
  for (const top of [true, false]) for (let slot = 1; slot <= 9; slot++) {
    const batter = make(100 + slot, slot, 0, names[slot], top)
    const opening = { at: -4.95, first: true }
    for (const first of [true, false]) for (const frames of [[.016], [.253, .041, .699], [2.5, .12, 1.7]]) {
      const call = first ? openingIntro(batter, opening, 1) : batterIntro(old, batter, walk, 1, 1, false, true)
      if (first) pa.select(batter, null, null, 1, { opening })
      else pa.select(old, batter, walk, 1, { first: true })
      const count = starts.length
      const base = ctx.currentTime
      const begin = first ? opening.at : old.duration
      const changes = []
      const gain = {
        cancelScheduledValues() {},
        setValueAtTime(value, at) { changes.push([value, at]) },
        linearRampToValueAtTime(value, at) { changes.push([value, at]) },
      }
      let elapsed = begin
      for (let i = 0; elapsed <= call.end + 1; i++) {
        pa.update(ctx, {}, false, elapsed, 1, null, 0, gain)
        const step = frames[i % frames.length]
        ctx.currentTime += step
        elapsed += step
      }
      assert.equal(starts.length - count, 2)
      for (const [i, part] of call.parts.entries()) {
        const [when, offset, length] = starts[count + i]
        near(when, base + part.at - begin)
        near(offset, part.offset)
        near(length, part.end - part.at)
      }
      assert.deepEqual(changes.slice(-3).map(c => c[0]), [.32, .32, 1])
      near(changes.at(-3)[1], base + call.at - begin)
      near(changes.at(-1)[1], base + call.end + .45 - begin)
    }
  }
})

test('a change of batter, pause or speed cancels unspoken words before their start', async t => {
  const { pa, starts, ctx, stops } = await announcer(t)
  pa.select(old, next, walk, 4)
  pa.update(ctx, {}, false, old.duration, 1)
  assert.equal(starts.length, 2)
  const sub = make(52, 1, 0, names[2])
  pa.select(old, sub, walk, 4)
  pa.update(ctx, {}, false, old.duration, 1)
  assert.equal(starts[2][1], calls.pinch[0] / 1000)
  pa.update(ctx, {}, false, old.duration, 2)
  assert.equal(starts.length, 6)
  pa.update(ctx, {}, true, old.duration, 2)
  assert.equal(stops.length, starts.length)
  assert.ok(stops.every((stop, i) => stop < starts[i][0]))
})

test('a close game lifts the home introduction, with the song under the call and a cheer after the name', async t => {
  const hot = structuredClone(next)
  Object.assign(hot.pitch.before, { inning: 9, bases: [null, 2, 3] })
  const plan = batterIntro(old, hot, walk, 4)
  assert.ok(plan.support > batterIntro(old, next, walk, 4).support)
  const song = musicCues(old, hot, walk, 4).find(c => c.kind === 'walkUp')
  assert.equal(plan.entrance, song.at)
  assert.ok(plan.at > song.at)
  const { pa, starts, ctx, stops } = await announcer(t)
  pa.select(old, hot, walk, 4)
  const levels = { cheer: 0, applause: 0 }
  const update = (at, skip = false) => pa.update(ctx, {}, skip, at, 1, levels, .9)
  assert.equal(update(plan.at + .2), .32)
  assert.ok(levels.applause > 0)
  assert.equal(starts.length, 2)
  update(plan.at + .3)
  assert.equal(starts.length, 2)
  update(plan.at + .4, true)
  assert.equal(stops.length, 2)
  update(plan.at + .4)
  assert.ok(Math.abs(starts.at(-2)[1] - plan.parts[0].offset - .4) < 1e-7)
  assert.equal(update(plan.end + 1), 1)
  assert.ok(levels.cheer > .3)
  pa.select(old, next, walk, 4)
  assert.equal(stops.length, 4)
})

test('intermission music can continue softly under a visiting name without a personal walk-up', async t => {
  const { pa, starts, ctx } = await announcer(t)
  const home = make(41, 3, 22, names[2])
  home.pitch.before.inning = 1
  const visitor = make(42, 4, 23, names[3], true)
  visitor.pitch.before.inning = 2
  const change = { duration: 29, walkUpAt: 14 }
  let overlaps = 0
  for (let seed = 0; seed < 10; seed++) {
    const music = musicCues(home, visitor, change, seed)
    assert.deepEqual(music.map(c => c.kind), ['change'])
    const intro = batterIntro(home, visitor, change, seed)
    const at = intro.parts.at(-1).at + .1
    if (music[0].at + music[0].length <= at) continue
    pa.select(home, visitor, change, seed)
    assert.equal(pa.update(ctx, {}, false, at, 1), .32)
    assert.equal(pa.update(ctx, {}, false, intro.end + .5, 1), 1)
    overlaps++
  }
  assert.ok(overlaps > 0)
  assert.equal(starts.length, overlaps)
})

test('a speed change cannot replay the current word or a completed introduction', async t => {
  const { pa, starts, ctx, stops } = await announcer(t)
  const visitor = make(54, 1, 4, names[0], true)
  const sides = { duration: 32, walkUpAt: 14 }
  const fast = batterIntro(visitor, next, sides, 1, 2)
  const normal = batterIntro(visitor, next, sides, 1, 1)
  const update = (at, rate, skip = false) => pa.update(ctx, {}, skip, at, rate)
  pa.select(visitor, next, sides, 1)
  for (const part of fast.parts) update(part.at, 2)
  const after = Math.max(fast.end, normal.at) + .15
  assert.ok(after > normal.at && after < normal.end)
  update(after, 2)
  update(after, 1)
  update(normal.parts.at(-1).at + .2, 1)
  assert.equal(starts.length, fast.parts.length)
  update(fast.at, 2, true)
  update(fast.at, 2)
  const count = stops.length
  update(fast.at + .4, 2)
  update(fast.at + .4, 1)
  assert.equal(stops.length, count)
  assert.equal(starts.length, 2 * fast.parts.length)
  const name = fast.parts.at(-1)
  update(fast.at + .4 + (name.at - fast.at - .4) / 2 + .1, 1)
  assert.equal(starts.length, 2 * fast.parts.length)
  assert.equal(starts.at(-1)[1], name.offset)
})

test('an opening name cannot spill into the pitch after speeding up', async t => {
  const { pa, starts, ctx, stops } = await announcer(t)
  const opening = { at: -4.95, first: true }
  const name = openingIntro(next, opening, 1).parts.at(-1)
  pa.select(next, null, null, 1, { opening })
  pa.update(ctx, {}, false, name.at, 1)
  pa.update(ctx, {}, false, name.at, 2)
  assert.equal(starts.length, 1)
  assert.ok(Math.abs(stops[0] - (ctx.currentTime - name.at / 2 - .65)) < 1e-6)
  pa.update(ctx, {}, false, -1, 2)
  pa.update(ctx, {}, false, -1, 1)
  assert.equal(starts.length, 1)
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
