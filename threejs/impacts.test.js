import test from 'node:test'
import assert from 'node:assert/strict'
import { effect, impacts, readKit, surface } from './impacts.js'
import { stadiumSound } from './sound.js'

const park = {
  base: 27.432, dirt: 28.956, cut: 3.9624, rubber: 18.5166,
  moundRadius: 2.7432, mound: 17.9832, homeRadius: 3.9624,
  fence: [[-70,75],[0,120],[70,75]], height: 3,
  foulWalls: [{from: [-4,-14], to: [4,-14], height: 10}],
}
const ball = [[0,[0,1,1],[0,-30,0]], [.1,[0,0,1],[0,20,0]], [.2,[0,2,1],[0,20,0]]]
const info = { events: [] }
const play = { ball, bat: [[.1,[-.71,0,1],[0,0,0,1]]], pitch: {contact: .1} }
const kinds = (p, i = info) => impacts(p,i,park).map(c => c.kind)

test('bat position, tip, break, miss and checked swing have separate cues', () => {
  assert.deepEqual(kinds(play), ['bat_sweet'])
  assert.deepEqual(kinds({...play, bat: [], brokenBat: true}), ['bat_off','break'])
  assert.deepEqual(kinds({...play, pitch: {contact: .1, call: 'FoulTip'}}), ['bat_tip'])
  const miss = {ball, pitch: {swing:[.01,.16]}}
  assert.deepEqual(kinds(miss), ['whoosh'])
  assert.deepEqual(kinds(miss, { ...info, batting: {checked: true} }), [])
})

test('mitt, return in the pause, relay, slide and missed reach', () => {
  const take = {ball, duration: .6, batter: 7, pitch: {}}
  const receipt = {at: .12, receive: true}
  assert.deepEqual(impacts(take, {events:[receipt]}, park, take).map(c => c.kind), ['mitt','return'])
  assert.deepEqual(kinds({...take, pivotSlide:{end:1}}, {
    events:[{...receipt, throwAt: .3}, {at:.16, actor:{id:3}}, {at:.18, reachOnly:true}],
  }), ['mitt','glove','slide'])
})

test('cutouts, grass, track and wall use actual park geometry', () => {
  for (const [point, kind] of [
    [[0,18],'dirt'], [[5,16],'grass'], [[20,20],'dirt'], [[0,44],'dirt'],
    [[0,60],'grass'], [[0,117],'track'],
  ]) assert.equal(surface(point, park), kind)
  const bounce = {ball:[[0,[0,115,1],[0,20,-8]], [.1,[0,117,.05],[0,18,3]], [.26,[0,120,.5],[0,-10,1]]]}
  assert.deepEqual(kinds(bounce), ['bounce_track','wall'])
  assert.deepEqual(kinds({ball:[[0,[0,-12,1],[0,-20,0]], [.1,[0,-14,1],[0,10,0]]]}), ['backstop'])
  const recorded = { ...bounce, groundContacts: [{at:.09, surface:'grass'}], wallContacts: [] }
  assert.deepEqual(impacts(recorded,info,park).map(c => [c.kind,c.at]), [['bounce_grass',.09]])
})

test('all missing recordings yield finite, bounded waves with quiet ends', () => {
  const context = { sampleRate: 48000, createBuffer: (_,n) => {
    const data = new Float32Array(n)
    return {getChannelData: () => data}
  }}
  for (const k of ['mitt','glove','bat_sweet','bat_off','bat_tip','wall','backstop','slide',
    'break','return','whoosh','bounce_grass','bounce_track','bounce_dirt']) {
    const wave = effect(context,k).getChannelData(0)
    assert.ok(wave.every(x => Math.abs(x) <= 1))
    assert.ok(wave.some(x => Math.abs(x) > .05))
    assert.ok(wave[0] === 0 && wave.at(-1) === 0)
  }
})

test('kit skips corrupt takes and ignores unrelated files', async () => {
  const take = name => ({name, webkitRelativePath:'sfx/mitt/'+name, arrayBuffer: () => name})
  const kit = await readKit({decodeAudioData: data => {
    if (data === 'bad.wav') throw new Error('broken')
    return data
  }}, ['b.wav','a.wav','bad.wav','notes.txt'].map(take))
  assert.deepEqual(kit.get('mitt'), ['a.wav','b.wav'])
})

test('one sound per crossing, mute and pause stop it, long seeks skip missed events', () => {
  const nodes = []
  globalThis.window = globalThis
  globalThis.AudioContext = class {
    sampleRate = 8000
    createBuffer(_,n) { return {getChannelData: () => new Float32Array(n)} }
    createGain() { return {gain: {setTargetAtTime() {}}, connect() {}} }
    createBufferSource() {
      return { playbackRate: {}, start() { nodes.push(this) }, stop() { this.stopped = true }, connect(g) { return g } }
    }
  }
  try {
    const mute = {setAttribute() {}}
    const sound = stadiumSound(mute, {value:.5}, {}, {})
    sound.select(play,info,park)
    const tick = (at,on=true) => sound.update(on,0,.7,at)
    tick(0,false)
    sound.enable()
    tick(.12)
    tick(.13)
    assert.equal(nodes.length,2)
    tick(0,false)
    assert.ok(nodes.at(-1).stopped)
    tick(.7)
    tick(0)
    tick(.12)
    mute.onclick()
    assert.ok(nodes.at(-1).stopped)
    tick(0)
    tick(.12)
    assert.equal(nodes.length,3)
  } finally {
    delete globalThis.AudioContext
    delete globalThis.window
  }
})
