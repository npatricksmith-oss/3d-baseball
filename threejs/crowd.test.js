import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { attendance, crowd, reaction } from './crowd.js'
import { crowdLoop } from './sound.js'

test('attendance varies, walkers move and a seek restores their position', () => {
  const park = { rubber: 18, id: 10 }
  const fractions = Array.from({ length: 20 }, (_, seed) => attendance({ seed, park }))
  assert.ok(Math.max(...fractions) - Math.min(...fractions) > .4)
  const world = new T.Group()
  const draw = crowd(world, park, [[-40, 50], [0, 100], [40, 50], [-40,50]], .7)
  const walkers = world.getObjectByName('concourse')
  assert.ok(walkers.count > 0 && world.getObjectByName('spectators').count > 0)
  draw(2, .4)
  const frame = walkers.instanceMatrix.array.slice()
  draw(3, .7)
  assert.notDeepEqual(frame, walkers.instanceMatrix.array)
  draw(2, .4)
  assert.deepEqual(frame, walkers.instanceMatrix.array)
})
test('crowd waits for visible events, builds on deep drives and reacts to close calls', () => {
  const play = { pitch: { before: { inning: 9, score: [1,1] }, after: { score: [1,2] } },
    duration: 7, ball: [[3, [0, 100, 11]]] }
  const energy = t => reaction(play, t, { timing: { contact: 1 } }, [{ at: 5, kind: 'safe' }])
  assert.equal(energy(.9), 0)
  assert.ok(energy(1.5) > 0 && energy(3.5) > energy(1.5))
  assert.ok(energy(5.5) > energy(3.5))
  assert.equal(energy(7), 1)
  assert.equal(energy(.9), 0)
})
test('ambient loop is stereo with finite, audible samples and quiet joins', () => {
  const data = []
  crowdLoop({ sampleRate: 48000, createBuffer: (_, n) => ({
    getChannelData: i => data[i] = new Float32Array(n),
  }) })
  assert.notDeepEqual(data[0], data[1])
  for (const channel of data) {
    assert.ok(channel.every(n => Math.abs(n) < 1))
    assert.ok(channel.some(n => Math.abs(n) > .15))
    assert.equal(Math.abs(channel[0]), 0)
    assert.equal(Math.abs(channel.at(-1)), 0)
  }
})
