import test from 'node:test'
import assert from 'node:assert/strict'
import { stadiumSound } from './sound.js'

// The flag dialog pauses at the current moment. The browser can interrupt
// audio while the note is open, even though the replay clock is stopped.
function mixer(t) {
  const contexts = []
  class AudioContext {
    sampleRate = 8000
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
        start() { nodes.push(this) },
        stop() { this.stopped = true },
      }
    }
  }
  globalThis.window = { AudioContext }
  t.after(() => { delete globalThis.window })
  const mute = { setAttribute() {} }
  const sound = stadiumSound(mute, { value: '.37' }, {}, {})
  const wallContacts = [{ at: .1, speed: 12 }, { at: .3, speed: 8 }]
  sound.select({ ball: [], wallContacts }, { events: [] }, {})
  sound.enable()
  sound.update(true, 0, .7, 0)
  sound.update(true, 0, .7, .15)
  sound.update(false, 0, .7, .15)
  return { sound, mute, contexts }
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
