import test from 'node:test'
import assert from 'node:assert/strict'
import { crowdLead } from './fan-reactions.js'
import { stadiumSound } from './sound.js'
import { calls } from './batter-bank.js'
import { openingIntro } from './batter-pa.js'

// The flag dialog pauses at the current moment. The browser can interrupt
// audio while the note is open, even though the replay clock is stopped.
function mixer(t, musicVolume) {
  const contexts = []
  class AudioContext {
    sampleRate = 8000
    currentTime = 0
    decodeAudioData(data) { return data }
    state = 'running'
    nodes = []
    constructor() { contexts.push(this) }
    async resume() { this.state = 'running' }
    createGain() {
      const gain = {
        setTargetAtTime(value) { this.value = value },
        cancelScheduledValues() {}, setValueAtTime() {}, linearRampToValueAtTime() {},
      }
      this.master ??= gain
      return { gain, connect() {} }
    }
    createBuffer(_, n) { return { getChannelData: () => new Float32Array(n) } }
    createBufferSource() {
      const nodes = this.nodes
      return {
        playbackRate: {},
        connect(gain) { return gain },
        start(at, offset, length) { Object.assign(this, { at, offset, length }); nodes.push(this) },
        stop() { this.stopped = true },
      }
    }
  }
  globalThis.window = { AudioContext }
  if (musicVolume) {
    globalThis.window.OfflineAudioContext = AudioContext
    t.mock.method(globalThis, 'fetch', async url => ({ ok: true, arrayBuffer: async () => url.pathname }))
  }
  t.after(() => { delete globalThis.window })
  const mute = { setAttribute() {} }
  const files = {}
  const sound = stadiumSound(mute, { value: '.37' }, {}, files, musicVolume)
  const wallContacts = [{ at: .1, speed: 12 }, { at: .3, speed: 8 }]
  sound.select({ ball: [], wallContacts }, { events: [] }, {})
  sound.enable()
  sound.update(true, 0, .7, 0)
  sound.update(true, 0, .7, .15)
  sound.update(false, 0, .7, .15)
  return { sound, mute, contexts, files }
}

for (const state of ['running', 'suspended', 'interrupted', 'closed']) {
  test('Play after a flag pause restores the crowd and only the next effect when audio was ' + state, t => {
    const { sound, contexts } = mixer(t)
    const original = contexts.at(-1)
    assert.equal(original.master.value, 0)
    assert.ok(original.nodes.some(n => !n.loop && n.stopped))
    original.state = state
    sound.enable()
    sound.update(true, 0, .7, .2)
    const current = contexts.at(-1)
    assert.equal(current.state, 'running')
    assert.equal(contexts.length, state === 'closed' ? 2 : 1)
    assert.equal(current.master.value, .37)
    const active = () => current.nodes.filter(n => !n.stopped)
    assert.deepEqual(active().map(n => !!n.loop), [true])
    sound.update(true, 0, .7, .35)
    assert.deepEqual(active().map(n => !!n.loop), [true, false])
  })
}

test('a slow frame keeps recent field sounds while jumps and old events stay silent', t => {
  const { sound, contexts } = mixer(t)
  const ctx = contexts.at(-1)
  const count = () => ctx.nodes.filter(node => !node.loop).length
  const before = count()
  // The mixer fixture has one remaining wall impact at .3 seconds.
  sound.update(true, 0, .7, .85, 1, 700)
  assert.equal(count(), before + 1)
  const impact = ctx.nodes.at(-1)
  sound.update(true, 0, .7, 1.55, 1, 700)
  assert.ok(!impact.stopped)
  sound.update(true, 0, .7, 2.25, 1, 16)
  assert.ok(impact.stopped, 'a jump with no matching elapsed frame stops the source')
  sound.update(false, 0, .7, .15)
  sound.update(true, 0, .7, 4.15, 1, 4000)
  assert.equal(count(), before + 1, 'no stale impacts after a long stall')
  sound.update(false, 0, .7, .15)
  sound.update(true, 0, .7, 1.15, 2, 500)
  assert.equal(count(), before + 2, 'compare the frame and clock at the selected speed')
})

test('decoding between frames books both opening takes and a real jump cancels them', async t => {
  const { sound, contexts } = mixer(t, { value: '.5' })
  const ctx = contexts.at(-1)
  const name = Object.keys(calls).find(key => key.includes(' '))
  for (const top of [true, false]) {
    const before = { top, inning: 1, outs: 0, bases: [], score: [0, 0] }
    const play = { batter: 1, pitch: { before, after: before, batter: name }, ball: [], duration: 4 }
    const opening = { at: -4.95, first: true }
    const plan = openingIntro(play, opening, 1)
    sound.select(play, { events: [] }, {}, null, 1, null, { opening })
    const start = ctx.currentTime
    sound.update(true, 0, .8, opening.at)
    ctx.currentTime += .05
    await sound.ready
    const file = top ? '/visiting-introductions.mp3' : '/introductions.mp3'
    const sources = ctx.nodes.filter(n => typeof n.buffer === 'string' && n.buffer.endsWith(file))
    assert.equal(sources.length, 2)
    for (const [i, part] of plan.parts.entries()) {
      const source = sources[i]
      assert.ok(Math.abs(source.at - start - (part.at - opening.at)) < 1e-6)
      assert.equal(source.offset, part.offset)
    }
    ctx.currentTime = start + 2.5
    sound.update(true, 0, .8, opening.at + 2.5, 1, 2500)
    assert.ok(sources.every(n => !n.stopped))
    sound.update(true, 0, .8, opening.at + 3.2, 1, 16)
    assert.ok(sources.every(n => n.stopped))
  }
})

test('recovering audio leaves a muted game silent until Unmute', t => {
  const { sound, mute, contexts } = mixer(t)
  mute.onclick()
  contexts.at(-1).state = 'closed'
  sound.enable()
  sound.update(true, 0, .7, .35)
  assert.equal(contexts.at(-1).master.value, 0)
  mute.onclick()
  sound.update(true, 0, .7, .4)
  assert.equal(contexts.at(-1).master.value, .37)
  assert.ok(contexts.at(-1).nodes.every(n => n.loop || n.stopped))
})

for (const state of ['suspended', 'interrupted', 'closed']) {
  test('an audio interruption arriving after Play recovers during playback: ' + state, t => {
    const { sound, contexts } = mixer(t)
    sound.enable()
    sound.update(true, 0, .7, .2)
    contexts.at(-1).state = state
    sound.update(true, 0, .7, .25)
    const current = contexts.at(-1)
    assert.equal(current.state, 'running')
    assert.equal(current.master.value, .37)
    sound.update(true, 0, .7, .35)
    assert.equal(current.nodes.filter(n => !n.loop && !n.stopped).length, 1)
  })
}

test('a pending recovery skips missed effects and makes only one request', async t => {
  const { sound, contexts } = mixer(t)
  const current = contexts.at(-1)
  let resume, requests = 0
  let now = 0
  t.mock.method(performance, 'now', () => now)
  current.resume = () => {
    requests++
    return new Promise(resolve => { resume = resolve })
  }
  sound.enable()
  current.state = 'interrupted'
  sound.update(true, 0, .7, .2)
  now = 2000
  sound.update(true, 0, .7, .35)
  assert.equal(requests, 1)
  current.state = 'running'
  resume()
  await Promise.resolve()
  sound.update(true, 0, .7, .4)
  assert.ok(current.nodes.every(n => n.loop || n.stopped))
  assert.equal(current.master.value, .37)
})

test('the playback loop leaves interrupted audio alone during a pause or mute', t => {
  const { sound, mute, contexts } = mixer(t)
  const current = contexts.at(-1)
  current.state = 'suspended'
  sound.update(false, 0, .7, .15)
  assert.equal(current.state, 'suspended')
  mute.onclick()
  sound.update(true, 0, .7, .35)
  assert.equal(current.state, 'suspended')
  assert.equal(current.master.value, 0)
})

test('a failed resume retries during playback without trying every frame', async t => {
  const { sound, contexts } = mixer(t)
  const current = contexts.at(-1)
  let now = 0, requests = 0
  t.mock.method(performance, 'now', () => now)
  current.state = 'interrupted'
  current.resume = async () => {
    if (++requests === 1) throw new Error('Still interrupted')
    current.state = 'running'
  }
  sound.enable()
  await new Promise(resolve => setImmediate(resolve))
  now = 500
  sound.update(true, 0, .7, .2)
  assert.equal(requests, 1)
  now = 1000
  sound.update(true, 0, .7, .25)
  assert.equal(requests, 2)
  assert.equal(current.state, 'running')
})

async function load(files, ...paths) {
  files.files = paths.map(path => ({
    name: path.split('/').at(-1), webkitRelativePath: path, arrayBuffer: () => path,
  }))
  await files.onchange()
}

test('a vendor waits through action and small crowds, sounds once during a lull and stops on mute', async t => {
  const { contexts, mute, sound, files } = mixer(t)
  const ctx = contexts.at(-1)
  const vendor = 'kit/sfx/vendor/vendor.wav'
  await load(files, vendor)
  sound.select({ ball: [], duration: 5 }, { events: [] }, {})
  const calls = () => ctx.nodes.filter(n => n.buffer === vendor)
  function ticks(strength, attendance) {
    for (let i = 0; i < 200; i++) {
      ctx.currentTime += .3
      sound.update(true, strength, attendance, -1)
    }
  }
  ticks(0, .45)
  ticks(.8, .95)
  assert.equal(calls().length, 0)
  ticks(0, .95)
  assert.equal(calls().length, 1)
  mute.onclick()
  assert.ok(calls().every(c => c.stopped))
})

test('consecutive plate calls vary, replay repeats a take and a skip cancels a pending call', async t => {
  const { contexts, sound, files } = mixer(t)
  const ctx = contexts.at(-1)
  await load(files, 'kit/umpire/strike_1.wav', 'kit/umpire/strike_2.wav')
  const take = index => ({ index, ball: [], duration: .6, pitch: { call: 'CalledStrike', decision: .45 } })
  function pitch(index, continuous = false) {
    sound.select(take(index), { events: [] }, {}, take(index + 1), 42, null, { continuous })
    sound.update(true, 0, .8, .2)
    sound.update(true, 0, .8, .6)
    return ctx.nodes.at(-1)
  }
  const first = pitch(1)
  assert.ok(first.at > ctx.currentTime, 'let the mitt pop first')
  const second = pitch(2, true)
  assert.ok(!first.stopped, 'automatic advance lets a call finish')
  assert.notEqual(first.buffer, second.buffer)
  assert.equal(pitch(1).buffer, first.buffer)
  assert.ok(first.stopped && second.stopped)
  sound.update(true, 0, .8, 1.3)
  assert.ok(ctx.nodes.at(-1).stopped)
})

test('only an automatic next pitch carries the call into setup at double speed', async t => {
  const { contexts, sound, files, mute } = mixer(t)
  const ctx = contexts.at(-1)
  const voice = 'kit/umpire/ball.wav'
  await load(files, voice)
  const pitch = index => ({ index, ball: [], duration: .62, pitch: { call: 'Ball', decision: .45 } })
  const tick = elapsed => sound.update(true, 0, .8, elapsed, 2)
  function advance({ live = false, continuous = true, seed = 42, skip = false } = {}) {
    sound.select(pitch(1), { events: [] }, {}, live ? null : pitch(2), 42)
    for (const elapsed of [.3, .6, .9, 1.3]) tick(elapsed)
    const call = ctx.nodes.at(-1)
    assert.equal(call.buffer, voice)
    sound.select(pitch(skip ? 3 : 2), { events: [] }, {}, null, seed, null, { continuous })
    tick(-3.2)
    tick(-3.1)
    return call
  }
  assert.ok(advance({ continuous: false }).stopped, 'manual step to the very next pitch')
  assert.ok(advance({ skip: true }).stopped, 'a pitch was skipped')
  assert.ok(advance({ seed: 7 }).stopped, 'different game')
  const call = advance()
  assert.ok(!call.stopped)
  assert.equal(ctx.master.value, .37)
  sound.update(false, 0, .8, -3.1)
  assert.ok(call.stopped, 'pause during setup')
  const live = advance({ live: true })
  assert.ok(!live.stopped, 'next pitch was not recorded yet')
  mute.onclick()
  assert.ok(live.stopped, 'mute during setup')
})

test('a section starts and answers at normal speed, then stops chanting when playback speeds up', async t => {
  const { contexts, sound, files } = mixer(t)
  const ctx = contexts.at(-1)
  const chant = 'kit/sfx/chant/one.wav'
  const clap = 'kit/sfx/rallyClap/hands.wav'
  await load(files, chant, clap)
  const before = { inning: 9, top: true, balls: 3, strikes: 2, outs: 2, bases: [null, 0, null], score: [2, 3] }
  const pitch = { before, after: { ...before, outs: 3 }, call: 'CalledStrike', decision: .45 }
  const start = () => sound.select({ index: 0, pitch, ball: [], duration: 4 }, { events: [] }, {})
  const heard = () => ctx.nodes.filter(n => n.buffer === chant || n.buffer === clap)
  function tick(from, to, rate) {
    for (let i = from; i <= to; i++) sound.update(true, 0, .9, i / 10, rate)
  }
  for (const speed of [2, .5]) {
    start()
    tick(-50, 0, speed)
    assert.equal(heard().length, 0)
  }
  start()
  const rhythm = [chant, clap, clap, chant, clap, clap]
  tick(-50, -44, 1)
  assert.deepEqual(heard().map(n => n.buffer), rhythm)
  assert.deepEqual(heard().map(n => Math.round(n.at * 100)), [26, 156, 186, 241, 371, 401])
  tick(-43, 0, 2)
  assert.ok(heard().every(n => n.stopped))
  assert.equal(heard().length, rhythm.length)
  start()
  tick(-50, 0, 1)
  assert.deepEqual(heard().slice(rhythm.length).map(n => n.buffer), rhythm)
  // A slow draw leaves the scheduled beats alone. A seek cancels
  // everything and a replay starts only the beats still to come.
  start()
  tick(-50, -50, 1)
  const pending = heard().slice(-6)
  sound.update(true, 0, .9, -2.7, 1, 2300)
  assert.ok(pending.every(n => !n.stopped))
  assert.equal(heard().length, 3 * rhythm.length)
  sound.update(true, 0, .9, -1.5)
  assert.ok(pending.every(n => n.stopped))
  tick(-14, 0, 1)
  assert.deepEqual(heard().slice(3 * rhythm.length).map(n => n.buffer), [clap, clap])
})

test('a speed change stops both answering hands and a new announcement takes their place', async t => {
  const { contexts, sound, files } = mixer(t)
  const clap = 'kit/sfx/rallyClap/hands.wav'
  await load(files, clap)
  const before = { inning: 7, top: false, balls: 2, strikes: 1, outs: 1, bases: [0], score: [2, 2] }
  const play = Array.from({ length: 40 }, (_, index) =>
    ({ index, pitch: { before, after: before }, ball: [], duration: 4 }))
    .find(p => crowdLead(p)?.kind === 'organ')
  assert.ok(play)
  const heard = () => contexts.at(-1).nodes.filter(n => n.buffer === clap)
  function answer(opening) {
    sound.select(play, { events: [] }, {}, null, 1, null, { opening })
    for (let i = -16; i <= -11; i++) sound.update(true, 0, .9, i / 10)
  }
  answer({ substitute: true })
  assert.equal(heard().length, 0)
  answer(null)
  assert.equal(heard().length, 2)
  sound.update(true, 0, .9, -1, 2)
  assert.ok(heard().every(n => n.stopped))
})

test('the last reaction fades into the final card, with normal volume on replay and immediate mute', t => {
  const { sound, mute, contexts } = mixer(t)
  const { master } = contexts.at(-1)
  sound.finalCardAt(4)
  const level = elapsed => {
    sound.update(true, 0, .8, elapsed)
    return master.value
  }
  const full = level(3)
  assert.ok(full > 0)
  assert.ok(0 < level(3.7) && level(3.7) < full)
  assert.equal(level(4), 0)
  assert.equal(level(.2), full)
  mute.onclick()
  assert.equal(level(.3), 0)
  mute.onclick()
  assert.equal(level(3), full)
  sound.select({ ball: [], duration: 5 }, { events: [] }, {})
  assert.equal(level(4), full)
})

test('a jump stops the home crowd’s groan and replay brings it back only after the call', async t => {
  const { contexts, sound, files } = mixer(t)
  const ctx = contexts.at(-1)
  const path = 'kit/sfx/groan/row.wav'
  await load(files, path)
  const before = { inning: 9, top: false, outs: 2, strikes: 2, score: [2, 2], bases: [null, 0, null] }
  const pitch = { before, after: { ...before, outs: 3 }, call: 'CalledStrike', decision: .45 }
  sound.select({ pitch, ball: [], duration: 4 }, { events: [] }, {})
  const active = () => ctx.nodes.filter(n => n.buffer === path && !n.stopped)
  const play = time => sound.update(true, 0, .9, time)
  for (let replay = 0; replay < 2; replay++) {
    play(.2)
    play(.6)
    assert.equal(active().length, 0)
    play(1.08)
    assert.equal(active().length, 1)
    play(2.5)
    assert.equal(active().length, 0)
  }
  play(.2)
  play(1.1)
  assert.equal(active().length, 0, 'skipping over the call must not queue missed reactions')
})

test('applySettings syncs mute and volume, scales crowd layers without altering weather, and stops/gates voices', async t => {
  const contexts = []
  class AudioContext {
    sampleRate = 8000
    currentTime = 0
    state = 'running'
    nodes = []
    gains = []
    constructor() { contexts.push(this) }
    decodeAudioData(data) { return data }
    async resume() { this.state = 'running' }
    createGain() {
      const gain = { value: 0, setTargetAtTime(value) { this.value = value } }
      this.master ??= gain
      this.gains.push(gain)
      return { gain, connect() { return this } }
    }
    createBuffer(_, n) { return { getChannelData: () => new Float32Array(n) } }
    createBufferSource() {
      const nodes = this.nodes
      return {
        playbackRate: {},
        connect(target) { this.targetGain = target.gain; return target },
        start(at) { this.at = at; nodes.push(this) },
        stop() { this.stopped = true },
      }
    }
  }
  globalThis.window = { AudioContext }
  t.after(() => { delete globalThis.window })
  const mute = { attrs: {}, setAttribute(k, v) { this.attrs[k] = String(v) }, textContent: 'Mute' }
  const slider = { value: '0.55' }
  const files = {}
  const sound = stadiumSound(mute, slider, {}, files)
  sound.enable()
  await load(files, 'kit/umpire/strike.wav', 'kit/sfx/rain/rain.wav', 'kit/sfx/crowd/crowd.wav')

  const take = index => ({ index, ball: [], wallContacts: [{ at: .3, speed: 12 }], duration: .6, pitch: { call: 'CalledStrike', decision: .45 } })
  sound.select(take(1), { events: [] }, { weather: { rain: true, windMph: 10 } })
  const ctx = contexts.at(-1)
  const loopFor = buf => ctx.nodes.find(n => n.loop && n.buffer === buf)?.targetGain

  sound.update(true, 0, .8, .2)
  const fullCrowd = loopFor('kit/sfx/crowd/crowd.wav').value
  const fullRain = loopFor('kit/sfx/rain/rain.wav').value
  assert.ok(fullCrowd > 0 && fullRain > 0)

  // crowdVolume scales crowd ambient layer while rain stays untouched.
  sound.applySettings({ volume: 0.4, crowdVolume: 0.25 })
  assert.equal(slider.value, '0.4')
  assert.equal(ctx.master.value, 0.4)
  sound.update(true, 0, .8, .22)
  assert.ok(Math.abs(loopFor('kit/sfx/crowd/crowd.wav').value - fullCrowd * 0.25) < 1e-6)
  assert.equal(loopFor('kit/sfx/rain/rain.wav').value, fullRain)

  // Disabling voices stops an active voice call and prevents future ones, while impacts still play.
  sound.update(true, 0, .8, .6)
  const activeVoice = ctx.nodes.find(n => !n.loop && n.buffer === 'kit/umpire/strike.wav')
  assert.ok(activeVoice && !activeVoice.stopped)
  sound.applySettings({ voices: false })
  assert.equal(activeVoice.stopped, true)

  sound.select(take(2), { events: [] }, { weather: { rain: true, windMph: 10 } })
  sound.update(true, 0, .8, .2)
  sound.update(true, 0, .8, .6)
  assert.equal(ctx.nodes.filter(n => n.buffer === 'kit/umpire/strike.wav').length, 1)
  assert.ok(ctx.nodes.some(n => !n.loop && n.buffer !== 'kit/umpire/strike.wav' && !n.stopped))

  // Mute via applySettings updates #mute button and silences master gain.
  sound.applySettings({ muted: true })
  assert.equal(mute.attrs['aria-pressed'], 'true')
  assert.equal(mute.textContent, 'Unmute')
  assert.equal(ctx.master.value, 0)
  sound.applySettings({ muted: false })
  assert.equal(mute.attrs['aria-pressed'], 'false')
  assert.equal(mute.textContent, 'Mute')
})
