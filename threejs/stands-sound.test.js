import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fieldBank, standBank, unpack } from './sound-bank.js'
import { fieldPosition, listenTo } from './stands-sound.js'
import { isVoice, readKit } from './impacts.js'

test('both local sound files have space between takes and audible categories have a source', () => {
  for (const [name, layout] of [['field', fieldBank], ['stands', standBank]]) {
    const bytes = readFileSync(new URL('./audio/' + name + '.mp3', import.meta.url))
    assert.ok(bytes.length > 100000)
    let start = 0
    for (const [kind, [offset, duration, count]] of Object.entries(layout)) {
      assert.equal(offset, start, kind)
      assert.ok(duration > 0 && count > 0)
      start += (duration + 100) * count
      if (kind.includes('/')) assert.ok(isVoice(kind))
    }
    // One sample per millisecond keeps the stereo boundary check small.
    const channels = [1, -1].map(sign => Float32Array.from({ length: start }, (_, i) => sign * i))
    const mock = {
      createBuffer: (n, length) => {
        const data = Array.from({ length: n }, () => new Float32Array(length))
        return { data, copyToChannel: (samples, i) => data[i].set(samples) }
      },
    }
    const bank = unpack(mock, {
      sampleRate: 1000, length: start, numberOfChannels: 2, getChannelData: i => channels[i],
    }, layout)
    for (const [kind, [offset, duration, count]] of Object.entries(layout)) {
      assert.equal(bank.get(kind).length, count)
      for (const [i, { data }] of bank.get(kind).entries()) {
        const first = offset + i * (duration + 100)
        assert.equal(data[0][0], first)
        assert.equal(data[1].at(-1), -(first + duration - 1))
      }
    }
  }
})

test('local kits can replace a bed, a passing concession call or a field effect', async () => {
  const keys = [...Object.keys(standBank), 'aisle', 'vendor', 'mitt']
  const kit = await readKit({ decodeAudioData: x => x }, keys.map(name => ({
    name: 'a.wav', webkitRelativePath: 'kit/sfx/' + name + '/a.wav', arrayBuffer: () => name,
  })))
  for (const key of keys) assert.deepEqual(kit.get(key), [key])
})

test('an outfield catch is quieter and darker than home and both foul lines pan away from center', () => {
  const plate = fieldPosition()
  assert.equal(plate.pan, 0)
  for (const x of [-60, 60]) {
    const field = fieldPosition({ x, y: 85 })
    assert.ok(field.pan * x > 0 && Math.abs(field.pan) < 1)
    assert.ok(field.cutoff < plate.cutoff)
    assert.ok(field.gain < plate.gain && field.gain > 0)
  }
})

function drive(top, inning = 2, strikes = 0, weather = {}, bases = []) {
  const before = { inning, top, balls: 0, strikes, outs: 0, score: [2, 2], bases }
  const after = { ...before, bases: [], score: top ? [3 + bases.length, 2] : [2, 3 + bases.length] }
  const pitch = { before, after, contact: .4, call: 'InPlay', homeRun: true }
  const ball = [[.4, [0, 0, 1], [0, 40, 20]], [1, [0, 24, 8], [0, 37, 10]],
    [2, [0, 60, 16], [0, 33, 3]], [3, [0, 94, 12], [0, 25, -7]], [4, [0, 122, 4], [0, 22, -17]]]
  return listenTo({ pitch, ball, duration: 19 }, { events: [], ballEnd: 4 }, { weather })
}

test('either side gets anticipation, only the home side gets a prolonged home run celebration', () => {
  const home = drive(false), away = drive(true)
  const level = (scene, at) => scene.levels(at, .7, .85)
  assert.deepEqual(level(home, 2.8), level(away, 2.8))
  assert.ok(home.reactions.some(cue => cue.kind === 'eruption' && cue.at >= 4))
  assert.ok(away.reactions.some(cue => cue.kind === 'groan' && cue.at >= 4))
  assert.ok(home.levels(2, .2, 1).roar > home.levels(1, .2, 1).roar)
  assert.ok(home.levels(3, .2, 1).roar > home.levels(2, .2, 1).roar)
  assert.ok(level(home, 5).cheer > level(away, 5).cheer)
  assert.ok(level(home, 5).cheer > level(home, 13).cheer)
  for (const scene of [home, away]) {
    assert.deepEqual(scene.levels(19, 0, .8), scene.levels(19, 1, .8), 'no second reaction at the plate')
  }
  assert.deepEqual(level(home, 2.8), level(away, 2.8), 'rewinding removes the result')
})

test('anticipation and attendance change the crowd, weather follows the park independently', () => {
  const late = drive(true, 9, 2, { windMph: 20, rain: true })
  const early = drive(true, 3, 0, { windMph: 2, rain: false })
  const full = late.levels(-1, 0, 1)
  const sparse = late.levels(-1, 0, .45)
  const quiet = early.levels(-1, 0, 1)
  assert.ok(full.applause > quiet.applause && full.applause > sparse.applause)
  assert.ok(full.crowd > sparse.crowd)
  assert.equal(full.breeze, sparse.breeze)
  assert.ok(full.breeze > quiet.breeze)
  assert.ok(full.rain > 0)
  assert.equal(quiet.rain, 0)
  assert.ok(early.lull(-1) && !early.lull(.4) && !late.lull(-1))
})

test('a grand slam holds the roar while the runners come around, then settles', () => {
  const slam = drive(false, 6, 1, {}, [1, 2, 3])
  const solo = drive(false, 6, 1)
  assert.ok(slam.levels(-1, 0, 1).applause > solo.levels(-1, 0, 1).applause)
  const roar = (scene, t) => scene.levels(t, 0, 1).roar
  assert.equal(roar(slam, 5), roar(slam, 8))
  assert.ok(roar(slam, 9) > roar(solo, 9))
  assert.ok(roar(slam, 9) > roar(slam, 18))
  assert.ok(roar(slam, 18) > 0)
  assert.equal(roar(slam, 26), 0)
})

test('PA messages come in separate long changes of sides and never on the final card', () => {
  const announcements = []
  for (let inning = 1; inning <= 12; inning++) {
    for (const top of [true, false]) {
      const before = { inning, top, score: [1, 1] }
      for (const final of [true, false]) {
        const pitch = { before, lineScore: { final } }
        const scene = listenTo({ pitch, duration: 5 }, { events: [] }, {})
        for (const cue of scene.reactions.filter(c => c.kind === 'pa')) {
          assert.ok(!final && cue.at > 8)
          assert.ok(!scene.lull(cue.at), 'hold the vendor until after the PA')
          announcements.push(cue.message)
        }
      }
    }
  }
  assert.ok(announcements.length > 1 && announcements.length <= 3)
  assert.equal(new Set(announcements).size, announcements.length)
})
