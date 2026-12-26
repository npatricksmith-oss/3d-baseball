import test from 'node:test'
import assert from 'node:assert/strict'
import { stadiumSound } from './sound.js'

// The flag dialog pauses at the current moment. The browser can interrupt
// audio while the note is open, even though the replay clock is stopped.
function mixer(t) {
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
      const gain = { setTargetAtTime(value) { this.value = value } }
      this.master ??= gain
      return { gain, connect() {} }
    }
    createBuffer(_, n) { return { getChannelData: () => new Float32Array(n) } }
    createBufferSource() {
      const nodes = this.nodes
      return {
        playbackRate: {},
        connect(gain) { return gain },
        start(at) { this.at = at; nodes.push(this) },
        stop() { this.stopped = true },
      }
    }
  }
  globalThis.window = { AudioContext }
  t.after(() => { delete globalThis.window })
  const mute = { setAttribute() {} }
  const files = {}
  const sound = stadiumSound(mute, { value: '.37' }, {}, files)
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
  function pitch(index) {
    sound.select(take(index), { events: [] }, {}, take(index + 1), 42)
    sound.update(true, 0, .8, .2)
    sound.update(true, 0, .8, .6)
    return ctx.nodes.at(-1)
  }
  const first = pitch(1)
  assert.ok(first.at > ctx.currentTime, 'let the mitt pop first')
  const second = pitch(2)
  assert.ok(!first.stopped, 'automatic advance lets a call finish')
  assert.notEqual(first.buffer, second.buffer)
  assert.equal(pitch(1).buffer, first.buffer)
  assert.ok(first.stopped && second.stopped)
  sound.update(true, 0, .8, 1.3)
  assert.ok(ctx.nodes.at(-1).stopped)
})
