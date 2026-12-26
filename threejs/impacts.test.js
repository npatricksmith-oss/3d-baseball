import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { poppedCatches } from './events.js'
import { savedPlayRecording } from './saved-play.js'
import { fieldPosition, listenTo } from './stands-sound.js'
import { Vector3 } from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { readPitch } from './catcher.js'
import { effect, impacts, isVoice, playEffect, readKit, resolveVoice, surface, voiceCues } from './impacts.js'
import { pitchLocation } from './pitch-marker.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { stadiumSound } from './sound.js'
import { STRIKE_ZONE } from './strike-zone.js'
import { poseAt } from './tracks.js'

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

test('a pitch that hops into a block sounds once at the landing, before the catcher', () => {
  let found = 0
  for (let seed = 1; !found && seed <= 15; seed++) {
    const game = wholeGame(seed)
    for (const p of game.plays) {
      const details = review(p)
      if (details.events.length || p.groundContacts) continue
      const hop = readPitch(p, null, p.pitch?.contact ?? 0).bounce
      if (!hop) continue
      found++
      const bounces = (changes) => impacts({ ...p, ...changes }, details, game.park)
        .filter(c => c.kind.startsWith('bounce_')).map(c => [c.kind, c.at])
      assert.ok(hop.at < hop.meet)
      assert.deepEqual(bounces(), [['bounce_dirt', hop.at]])
      // An upward final velocity would also trip the usual reversal check.
      const [at, point, [vx, vy]] = p.ball.at(-1)
      const rising = p.ball.with(-1, [at, point, [vx, vy, 2]])
      assert.deepEqual(bounces({ ball: rising }), [['bounce_dirt', hop.at]])
      assert.deepEqual(bounces({ wallContacts: [] }), [['bounce_dirt', hop.at]])
      assert.deepEqual(bounces({ groundContacts: [] }), [])
      const recorded = { at: hop.at - .01, surface: 'grass' }
      assert.deepEqual(bounces({ groundContacts: [recorded] }), [['bounce_grass', recorded.at]])
    }
  }
  assert.ok(found, 'no pitches blocked after a bounce')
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

function pitchBall(x, z) {
  return [
    [0, [x, 18, z], [0, -36, 0]],
    [.49, [x, STRIKE_ZONE.plateY, z], [0, -36, 0]],
    [.51, [x, -.5, z], [0, -36, 0]],
  ]
}

test('kit reads optional umpire and fielder layouts alongside sfx and skips corrupt/unknown files', async () => {
  const file = (webkitRelativePath, data = webkitRelativePath) => ({
    name: webkitRelativePath.split('/').at(-1),
    webkitRelativePath,
    arrayBuffer: () => data,
  })
  const kit = await readKit({ decodeAudioData: data => {
    if (data === 'bad') throw new Error('corrupt')
    return data
  }}, [
    file('Sounds/sfx/mitt/m1.wav'),
    file('Sounds/umpire/strike.wav'),
    file('Sounds/umpire/strike_2.wav'),
    file('Sounds/umpire/strike_three/t1.wav'),
    file('Sounds/umpire/ball_low_1.wav'),
    file('Sounds/umpire/out.wav', 'bad'),
    file('Sounds/umpire/unknown.wav'),
    file('Sounds/umpire/notes.txt'),
    file('Sounds/fielder/i_got_it.wav'),
    file('Sounds/fielder/take_it/a.wav'),
    file('umpire/safe.wav'),
    file('fielder/i_got_it/z.wav'),
  ])
  assert.deepEqual(kit.get('mitt'), ['Sounds/sfx/mitt/m1.wav'])
  assert.deepEqual(kit.get('umpire/strike').slice().sort(), ['Sounds/umpire/strike.wav', 'Sounds/umpire/strike_2.wav'])
  assert.deepEqual(kit.get('umpire/strike_three'), ['Sounds/umpire/strike_three/t1.wav'])
  assert.deepEqual(kit.get('umpire/ball_low'), ['Sounds/umpire/ball_low_1.wav'])
  assert.equal(kit.has('umpire/out'), false)
  assert.equal(kit.has('umpire/unknown'), false)
  assert.deepEqual(kit.get('umpire/safe'), ['umpire/safe.wav'])
  assert.deepEqual(kit.get('fielder/i_got_it'), ['Sounds/fielder/i_got_it.wav', 'fielder/i_got_it/z.wav'])
  assert.deepEqual(kit.get('fielder/take_it'), ['Sounds/fielder/take_it/a.wav'])
})

test('voice fallbacks resolve properly and missing voices stay silent with no synth fallback', () => {
  const started = []
  const context = {
    createBuffer() { throw new Error('must never synthesize voice fallback') },
    createGain() { return { gain: {}, connect() {} } },
    createBufferSource() {
      const s = { playbackRate: {}, start() { started.push(this) }, connect(g) { return g } }
      return s
    },
  }
  const strikeOnly = new Map([['umpire/strike', ['strike-buf']]])
  assert.deepEqual(resolveVoice(strikeOnly, 'umpire/strike_three'), ['strike-buf'])
  assert.equal(resolveVoice(strikeOnly, 'umpire/out'), null)
  const strikeAndThree = new Map([
    ['umpire/strike', ['strike-buf']],
    ['umpire/strike_three', ['three-buf']],
  ])
  assert.deepEqual(resolveVoice(strikeAndThree, 'umpire/strike_three'), ['three-buf'])

  const ballOnly = new Map([['umpire/ball', ['ball-buf']]])
  for (const kind of ['umpire/ball_low', 'umpire/ball_high', 'umpire/ball_inside', 'umpire/ball_outside', 'umpire/ball_four']) {
    assert.deepEqual(resolveVoice(ballOnly, kind), ['ball-buf'], kind + ' should fall back to umpire/ball')
  }
  const empty = new Map()
  for (const kind of [
    'umpire/strike', 'umpire/strike_three', 'umpire/ball', 'umpire/ball_low', 'umpire/ball_high',
    'umpire/ball_inside', 'umpire/ball_outside', 'umpire/ball_four', 'umpire/hit_by_pitch',
    'umpire/out', 'umpire/safe', 'fielder/i_got_it', 'fielder/take_it',
  ]) {
    assert.equal(isVoice(kind), true)
    assert.equal(playEffect(context, {}, empty, new Map(), { kind, at: .5, speed: 0 }, 7), null)
  }
  assert.equal(started.length, 0)

  const played = playEffect(context, {}, ballOnly, new Map(), { kind: 'umpire/ball_four', at: .5, speed: 0 }, 3)
  assert.equal(played.buffer, 'ball-buf')
  assert.equal(played.playbackRate.value, 1)
  assert.equal(started.length, 1)
})

test('pitch location classifies low, high, inside and outside relative to batter handedness and foul tips call strikes', () => {
  const midZ = (STRIKE_ZONE.bottom + STRIKE_ZONE.top) / 2
  const state = (balls, strikes, outs) => ({ inning: 1, top: true, balls, strikes, outs, score: [0, 0] })
  const makeBall = (x, z, batterX, beforeBalls = 0) => ({
    duration: .7,
    batter: 1,
    ball: pitchBall(x, z),
    actors: [{ id: 1, fielding: false, track: [[0, [batterX, 0, 0], 0]] }],
    pitch: { call: 'Ball', before: state(beforeBalls, 0, 0), after: state(beforeBalls + 1, 0, 0) },
    summary: beforeBalls === 3 ? 'Walk' : 'Ball',
  })
  const callOf = (p) => voiceCues(p, { events: [] }, park).map(c => c.kind)
  assert.deepEqual(callOf(makeBall(0, .1, -.8)), ['umpire/ball_low'])
  assert.deepEqual(callOf(makeBall(0, 1.4, -.8)), ['umpire/ball_high'])
  assert.deepEqual(callOf(makeBall(-.5, midZ, -.8)), ['umpire/ball_inside'])
  assert.deepEqual(callOf(makeBall(.5, midZ, -.8)), ['umpire/ball_outside'])
  assert.deepEqual(callOf(makeBall(.5, midZ, .8)), ['umpire/ball_inside'])
  assert.deepEqual(callOf(makeBall(-.5, midZ, .8)), ['umpire/ball_outside'])
  assert.deepEqual(callOf(makeBall(0, STRIKE_ZONE.top + BALL_RADIUS * .5, -.8)), ['umpire/ball'])
  assert.deepEqual(callOf(makeBall(0, .1, -.8, 3)), ['umpire/ball_four'])

  const foulTip = {
    duration: .8,
    ball: pitchBall(0, midZ),
    pitch: { call: 'FoulTip', contact: .48, before: state(0, 1, 0), after: state(0, 2, 0) },
    summary: 'Foul tip',
  }
  assert.deepEqual(voiceCues(foulTip, { events: [{ at: .55, receive: true }] }, park).map(c => c.kind), ['umpire/strike'])
  assert.deepEqual(voiceCues(foulTip, { events: [] }, park), [])
  const foulTipOut = {
    ...foulTip,
    pitch: { call: 'FoulTip', contact: .48, before: state(0, 2, 0), after: state(0, 0, 1) },
    summary: 'Strikeout',
  }
  assert.deepEqual(voiceCues(foulTipOut, { events: [{ at: .55, receive: true }] }, park).map(c => c.kind), ['umpire/strike_three'])
})

test('swinging strikes with contact follow the tip signal, mitt and strike count', () => {
  for (const strikes of [0, 2]) {
    const tip = { ...play, duration: 1, pitch: {
      call: 'SwingingStrike', contact: .1,
      before: { inning: 1, top: true, strikes, outs: 0, score: [0, 0] },
      after: { inning: 1, top: true, outs: strikes === 2 ? 1 : 0, score: [0, 0] },
    } }
    const catchInfo = { events: [{ at: .19, receive: true }] }
    assert.deepEqual(kinds(tip, catchInfo), ['bat_tip', 'mitt'])
    assert.deepEqual(voiceCues(tip, catchInfo, park).map(c => c.kind),
      [strikes === 2 ? 'umpire/strike_three' : 'umpire/strike'])
  }
})

test('saved flies sound at each glove touch, including the bobble before a recovery', () => {
  const folder = new URL('../saved-plays/', import.meta.url)
  let bobbles = 0
  for (const file of readdirSync(folder).filter(name => name.endsWith('.timeline'))) {
    const text = readFileSync(new URL(file.replace('.timeline', '.toml'), folder), 'utf8')
    const game = savedPlayRecording(text, readFileSync(new URL(file, folder)))
    for (const p of game.plays) {
      const details = review(p)
      const pops = poppedCatches(p)
      bobbles += pops.length
      const touches = [...pops, ...details.events.filter(e => !e.reachOnly)].map(e => e.at).sort((a,b) => a-b)
      const sounds = impacts(p, details, game.park).filter(c => ['glove', 'mitt'].includes(c.kind))
      assert.deepEqual(sounds.map(c => c.at), touches)
    }
  }
  assert.ok(bobbles, 'no bobbled flies in saved replays')
})

test('a slide follows the runner across the diamond even with the ball elsewhere', () => {
  const runner = { id: 7, fielding: false, track: [[0, [-12, 26, 0], 0], [1, [-19, 19, 0], 0]] }
  const slide = { runner: runner.id, start: .5, end: 1, base: 3 }
  for (const slides of [{ slides: [slide] }, { pivotSlide: slide }]) {
    const p = { ...slides, actors: [runner], ball: [[0, [30, 50, 2], [0, 0, 0]]] }
    const cue = impacts(p, info, park).find(c => c.kind === 'slide')
    const point = listenTo(p, info, park).point(cue)
    assert.deepEqual(fieldPosition(point), fieldPosition(poseAt(runner.track, slide.start).position))
    assert.ok(fieldPosition(point).pan < 0)
  }
})

test('a long fly sounds the same before the catch, a drop or a late bounce', () => {
  const actor = (id, x, y) => ({ id, fielding: true, track: [[0, [x, y, 0], 0], [4, [0, 70, 0], 0]] })
  const caller = actor(136, -2, 59)
  const helper = actor(135, 6, 59)
  const fly = {
    duration: 4, bat: [], actors: [caller, helper], pitch: { call: 'InPlay', contact: .5 },
    ball: [[.5, [0, 0, 1.5], [0, 21, 15]], [1.7, [0, 25, 12], [0, 20, 3]], [3.5, [0, 70, 1.5], [0, 0, -15]]],
  }
  const caught = { events: [{ at: 3.5, caughtInAir: true, actor: caller, point: new Vector3(0, 70, 1.5) }] }
  const calls = (changes, details = info) => {
    const p = { ...fly, ...changes }
    const scene = listenTo(p, details, park)
    return voiceCues(p, details, park).filter(c => c.kind.startsWith('fielder/'))
      .map(c => [c.kind, c.at, fieldPosition(scene.point(c)).pan])
  }
  assert.deepEqual(calls({ ball: undefined }), [])
  assert.deepEqual(calls({ ball: fly.ball.map(([at, point]) => [at, point]) }, caught), [])
  const expected = calls({}, caught)
  assert.deepEqual(expected.map(c => c[0]), ['fielder/i_got_it', 'fielder/take_it'])
  assert.equal(expected[0][1], 1.7)
  assert.equal(expected[1][1], 1.7 + .45)
  assert.ok(expected[0][2] < 0 && expected[1][2] > 0)
  assert.deepEqual(calls({}), expected)
  const away = fly.ball.with(-1, [3.5, [35, 60, 1], [15, 12, -15]])
  assert.deepEqual(calls({ ball: away, actors: [caller, actor(135, 6, 59)] }), expected)
  assert.deepEqual(calls({ groundContacts: [{ at: 3, surface: 'grass' }] }), expected)
  assert.deepEqual(calls({ groundContacts: [{ at: 2, surface: 'grass' }] }), expected.slice(0, 1))
  assert.deepEqual(calls({ groundContacts: [{ at: 1, surface: 'grass' }] }), [])
  assert.deepEqual(calls({ actors: [caller, actor(135, 25, 59)] }), expected.slice(0, 1))
  assert.deepEqual(calls({ actors: [caller, actor(135, 12, 59)] }), expected.slice(0, 1))
  assert.deepEqual(calls({ ball: fly.ball.with(1, [1.7, [0, 25, 3], [0, 20, -4]]) }, caught), [])
})

test('whole-game scan verifies every umpire and fielder voice cue category and rule', () => {
  const counts = {
    'umpire/strike': 0, 'umpire/strike_three': 0, 'umpire/ball': 0, 'umpire/ball_low': 0,
    'umpire/ball_high': 0, 'umpire/ball_inside': 0, 'umpire/ball_outside': 0, 'umpire/ball_four': 0,
    'umpire/hit_by_pitch': 0, 'umpire/out': 0, 'umpire/safe': 0, silentFouls: 0,
    'fielder/i_got_it': 0, 'fielder/take_it': 0, 'fielder/cut': 0,
    insideLeft: 0, insideRight: 0, outsideLeft: 0, outsideRight: 0,
  }
  // A hit batter is rarer than one in six games, so go on until there is one.
  for (let seed = 1; seed <= 15 || (!counts['umpire/hit_by_pitch'] && seed <= 60); seed++) {
    const { park: gamePark, plays } = wholeGame(seed)
    for (const p of plays) {
      const playInfo = review(p)
      const sfx = impacts(p, playInfo, gamePark)
      const cues = voiceCues(p, playInfo, gamePark, sfx)
      for (const cue of cues) {
        assert.equal(isVoice(cue.kind), true, `unexpected voice kind ${cue.kind}`)
        assert.ok(Number.isFinite(cue.at))
        if (Number.isFinite(p.duration)) assert.ok(cue.at <= p.duration + 1e-9)
        counts[cue.kind]++
      }
      const kindsSet = new Set(cues.map(c => c.kind))
      if (p.pitch?.call === 'Foul') {
        counts.silentFouls++
        assert.ok(!cues.some(c => c.kind.startsWith('umpire/')), 'ordinary fouls have no spoken call')
        assert.ok(sfx.some(c => c.kind.startsWith('bat_')), 'contact is still audible')
      }
      if (p.pitch?.hitBatter || p.pitch?.call === 'HitByPitch') {
        assert.deepEqual(cues.map(c => c.kind), ['umpire/hit_by_pitch'])
        continue
      }
      if (p.pitch?.call === 'Ball') {
        const ballKinds = cues.filter(c => c.kind.startsWith('umpire/ball'))
        assert.equal(ballKinds.length, 1, 'each ball pitch emits exactly one ball/walk voice cue')
        if (p.pitch.before?.balls === 3) {
          assert.equal(ballKinds[0].kind, 'umpire/ball_four')
        } else {
          const loc = pitchLocation(p)
          const batter = p.actors.find(a => !a.fielding && a.id === p.batter)
          const lefty = (batter?.track?.[0]?.[1]?.[0] ?? -0.8) > 0
          const low = STRIKE_ZONE.bottom - (loc.z + BALL_RADIUS)
          const high = (loc.z - BALL_RADIUS) - STRIKE_ZONE.top
          const wide = Math.abs(loc.x) - BALL_RADIUS - STRIKE_ZONE.halfWidth
          const most = Math.max(low, high, wide)
          if (ballKinds[0].kind === 'umpire/ball_inside') {
            assert.ok(most > 0 && most === wide && (loc.x > 0) === lefty)
            lefty ? counts.insideLeft++ : counts.insideRight++
          } else if (ballKinds[0].kind === 'umpire/ball_outside') {
            assert.ok(most > 0 && most === wide && (loc.x > 0) !== lefty)
            lefty ? counts.outsideLeft++ : counts.outsideRight++
          }
        }
      }
      if (p.firstBaseCall) {
        // The first baseman's call to the pitcher, on a grounder (#189).
        const calls = cues.filter(c => c.kind === 'fielder/i_got_it')
        assert.deepEqual(calls.map(c => c.at), [p.firstBaseCall.at])
        assert.ok(!kindsSet.has('fielder/take_it'))
      } else if (kindsSet.has('fielder/i_got_it')) {
        const contact = p.pitch?.contact ?? playInfo.timing?.contact
        const call = cues.find(c => c.kind === 'fielder/i_got_it')
        assert.ok(contact != null && call.at >= contact + 1.2)
        const answer = cues.find(c => c.kind === 'fielder/take_it')
        if (answer) assert.equal(answer.at, call.at + .45)
        for (const cue of [call, answer].filter(Boolean)) {
          assert.ok(!sfx.some(c => (c.kind.startsWith('bounce_') || c.kind === 'glove') && c.at <= cue.at))
          const spots = p.actors.filter(a => a.fielding).map(a => a.track.findLast(([t]) => t <= cue.at)?.[1])
          assert.ok(spots.some(spot => spot && spot[0] === cue.spot[0] && spot[1] === cue.spot[1]))
        }
      }
    }
  }
  for (const [key, value] of Object.entries(counts)) {
    assert.ok(value > 0, `expected at least one ${key} across scanned games, found ${value}`)
  }
})

test('stadiumSound picks voice takes deterministically, stays quiet when missing, and respects pause/mute/skip', async () => {
  const nodes = []
  globalThis.window = globalThis
  globalThis.AudioContext = class {
    sampleRate = 8000
    decodeAudioData(data) { return data }
    createBuffer(_, n) { return { getChannelData: () => new Float32Array(n) } }
    createGain() { return { gain: { setTargetAtTime() {} }, connect() {} } }
    createBufferSource() {
      return {
        playbackRate: {},
        start() { nodes.push(this) },
        stop() { this.stopped = true },
        connect(g) { return g },
      }
    }
  }
  try {
    const mute = { setAttribute() {} }
    const kitBtn = {}
    const files = { files: [], value: 'picked' }
    const sound = stadiumSound(mute, { value: .5 }, kitBtn, files)
    const strikePlay = {
      index: 4,
      duration: .8,
      ball: pitchBall(0, .75),
      pitch: {
        call: 'CalledStrike',
        before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, score: [0, 0] },
        after: { inning: 1, top: true, balls: 0, strikes: 1, outs: 0, score: [0, 0] },
      },
      summary: 'Called strike',
    }
    const strikeInfo = { events: [{ at: .5, receive: true }] }
    sound.enable()

    // With no voice clips loaded, only the crowd loop (1) and mitt (1) start; no strike voice plays.
    sound.select(strikePlay, strikeInfo, park, null, '18446744073709551615')
    sound.update(true, 0, .7, .4)
    sound.update(true, 0, .7, .65)
    assert.equal(nodes.length, 2)

    // Load multiple takes of umpire/strike and confirm deterministic replay selection.
    files.files = ['strike_1.wav', 'strike_2.wav', 'strike_3.wav', 'strike_4.wav'].map(name => ({
      name,
      webkitRelativePath: 'Sounds/umpire/' + name,
      arrayBuffer: () => name,
    }))
    await files.onchange()
    assert.equal(kitBtn.textContent, 'Kit (1)')

    const pickFor = (gameSeed) => {
      const before = nodes.length
      sound.select(strikePlay, strikeInfo, park, null, gameSeed)
      sound.update(true, 0, .7, .4)
      sound.update(true, 0, .7, .65)
      return nodes.slice(before).find(n => typeof n.buffer === 'string')?.buffer
    }
    const first = pickFor('18446744073709551615')
    const repeat = pickFor('18446744073709551615')
    assert.ok(first)
    assert.equal(repeat, first)

    // Pause, speed > 2x (playing=false), mute, and skips > 0.5 s suppress voice calls.
    const beforeSuppressed = nodes.length
    sound.select(strikePlay, strikeInfo, park, null, '18446744073709551615')
    sound.update(true, 0, .7, 0)
    sound.update(true, 0, .7, .75) // skip > 0.5 s
    sound.update(false, 0, .7, .5) // paused / > 2x
    sound.update(false, 0, .7, .6)
    mute.onclick()
    sound.update(true, 0, .7, .5)
    sound.update(true, 0, .7, .65)
    assert.equal(nodes.length, beforeSuppressed)

    // Missing voice cue on a saturated 48-source mixer must not evict an active source.
    mute.onclick()
    const silentBall = {
      index: 7,
      duration: 2,
      ball: [[0, [0, 18, .1], [0, -26, 0]], [.7, [0, -.5, .1], [0, -26, 0]]],
      pitch: {
        call: 'Ball',
        before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, score: [0, 0] },
        after: { inning: 1, top: true, balls: 1, strikes: 0, outs: 0, score: [0, 0] },
      },
      summary: 'Ball',
      groundContacts: Array.from({ length: 48 }, (_, i) => ({ at: .1 + i * .01, surface: 'grass' })),
    }
    const beforeFlood = nodes.length
    sound.select(silentBall, { events: [] }, park, null, 1)
    sound.update(true, 0, .7, 0)
    for (let t = .15; t <= .6; t += .15) sound.update(true, 0, .7, t)
    const saturated = nodes.slice(beforeFlood)
    assert.equal(saturated.length, 48)
    sound.update(true, 0, .7, .85) // crosses missing umpire/ball_low cue at .76 s
    assert.equal(nodes.length - beforeFlood, 48)
    assert.ok(saturated.every(n => !n.stopped))

    // Selecting a new play resets the previous clock so no cue fires on its first tick.
    const beforeReset = nodes.length
    sound.select(strikePlay, strikeInfo, park, null, 1)
    sound.update(true, 0, .7, .65)
    assert.equal(nodes.length, beforeReset)
  } finally {
    delete globalThis.AudioContext
    delete globalThis.window
  }
})
