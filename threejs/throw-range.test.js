import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { takesItHimself } from './exchange.js'
import { flips } from './flip-throw.js'
import { momentAt, stagedPlay } from './moment.js'
import { angle, forward } from './motion.js'
import { review } from './review.js'
import { ballAt } from './tracks.js'

// Four throws of game 96951: a set one across the infield, one with a step on the way, a toss, and that of a second
// baseman who takes the ball to the base himself.
const saved = JSON.parse(brotliDecompressSync(readFileSync('fixtures/throw-range.json.br')))
// The same throw as if the recording said that he puts `effort` of his arm into it.
function thrown({ park, play: recorded }, kind, effort) {
  const copy = structuredClone(recorded)
  const thrower = copy.catches.find((c) => c.throwAt != null)
  if (kind) Object.assign(thrower, { throw: kind, effort })
  const play = stagedPlay(copy, park)
  const info = review(play)
  const event = info.events.find((e) => e.throwAt != null && e.target && e.actor.id === thrower.id)
  const pose = (release) => momentAt(play, event.throwAt + release, info, park).poseOf(event.actor)
  const now = pose(0)
  return { play, event, pose, now, throwing: 1 - now.gloveArm, glove: now.gloveArm, toward: forward(angle(event.target)) }
}
const grows = (values, name, least) => {
  for (let i = 1; i < values.length; i++)
    assert.ok(values[i] >= values[i - 1] - 0.012, `${name}: ${values.map((v) => v.toFixed(3))}`)
  assert.ok(values.at(-1) - values[0] > least, `${name} grows too little: ${values.map((v) => v.toFixed(3))}`)
}
const behind = ({ pose, throwing, toward }, release) => {
  const { arms, neck } = pose(release)
  return -arms[throwing].hand.clone().sub(neck).dot(toward)
}
const stride = ({ pose, throwing, glove, toward }, release) => {
  const { legs } = pose(release)
  return legs[glove].ankle.clone().sub(legs[throwing].ankle).dot(toward)
}

test('from a soft overhand throw to a full one there is no jump: arm, step and bend grow with the effort', () => {
  const range = [0.6, 0.68, 0.76, 0.84, 0.92, 1].map((effort) => thrown(saved.overhand, effort < 0.8 ? 'easy' : 'full', effort))
  for (const { now, play, event, throwing } of range)
    assert.ok(now.arms[throwing].hand.distanceTo(ballAt(play.ball, event.throwAt)) < 0.09, 'the ball leaves from his hand')
  const farthest = (it) => Math.max(...[-0.4, -0.35, -0.3, -0.25, -0.2, -0.15].map((release) => behind(it, release)))
  grows(range.slice(0, 4).map(farthest), 'how far the ball goes back', 0.3)
  grows(range.map((it) => stride(it, -0.1)), 'the step', 0.12)
  grows(range.map(({ pose }) => -pose(-0.4).pelvis.z), 'how low he is before it', 0.08)
})

test('a little more effort changes the throw only a little', () => {
  let last = null
  for (let effort = 0.55; effort < 1; effort += 0.03) {
    const { pose, throwing } = thrown(saved.overhand, 'easy', effort)
    const now = [-0.5, -0.3, -0.15, 0.1].map(pose)
    if (last)
      for (const [i, p] of now.entries()) {
        const moved = p.arms[throwing].hand.distanceTo(last[i].arms[throwing].hand)
        assert.ok(moved < 0.3, `effort ${effort.toFixed(2)}, picture ${i}: his hand is ${moved.toFixed(2)} m farther`)
        for (const [k, leg] of p.legs.entries()) {
          const step = leg.ankle.distanceTo(last[i].legs[k].ankle)
          // A foot in the air is on its way to a print a little farther on, a little later.
          assert.ok(step < (leg.ankle.z > 0.13 || last[i].legs[k].ankle.z > 0.13 ? 0.45 : 0.16), `effort ${effort.toFixed(2)}, picture ${i}: his foot is ${step.toFixed(2)} m farther`)
        }
      }
    last = now
  }
})

test('a softer toss has a smaller swing and a shorter step', () => {
  const range = [0.33, 0.4, 0.47, 0.55].map((effort) => thrown(saved.toss, 'flip', effort))
  for (const { now, play, event, throwing } of range) {
    assert.ok(flips(event))
    assert.ok(now.arms[throwing].hand.distanceTo(ballAt(play.ball, event.throwAt)) < 0.09, 'the ball leaves from his hand')
  }
  grows(range.map((it) => behind(it, -0.15)), 'how far the ball goes back', 0.1)
  grows(range.map((it) => stride(it, 0)), 'the step', 0.12)
  const [soft, firm] = [range[0], range.at(-1)].map(({ pose, throwing }) => pose(0.18).arms[throwing].hand.z)
  assert.ok(soft < firm - 0.05, `after it his hand comes up to ${soft} and ${firm} m`)
})

test('the kind of throw that the recording gives decides, not its height', () => {
  assert.ok(flips(thrown(saved.toss, null).event))
  assert.ok(!flips(thrown(saved.toss, 'easy', 0.7).event))
})

test('a man who takes the ball to the base himself carries it in both hands at his chest until he is there', () => {
  const { event, pose, now, throwing, glove, play } = thrown(saved.himself)
  assert.ok(takesItHimself(event))
  const touch = event.touches[0].at - event.throwAt
  for (let release = event.at + 0.45 - event.throwAt; release < touch; release += 0.05) {
    const { arms, neck, pelvis } = pose(release)
    const apart = arms[throwing].hand.distanceTo(arms[glove].hand)
    assert.ok(apart < 0.24, `${release.toFixed(2)} s: his hands are ${apart.toFixed(2)} m apart`)
    const up = (arms[throwing].hand.z - pelvis.z) / (neck.z - pelvis.z)
    assert.ok(up > 0.2 && up < 0.95, `${release.toFixed(2)} s: the ball is at ${up.toFixed(2)} of the way from his belt to his neck`)
  }
  assert.ok(now.arms[throwing].hand.distanceTo(ballAt(play.ball, event.throwAt)) < 0.09, 'the ball leaves from his hand')
})

test('with any effort his shoes swing to their prints, and none jumps there in one picture', () => {
  for (const [name, kind, efforts] of [['overhand', 'easy', [0.55, 0.62, 0.7, 0.78, 0.86, 1]], ['stepping', 'easy', [0.55, 0.62, 0.7, 0.78, 0.86, 1]], ['toss', 'flip', [0.33, 0.44, 0.55]]])
    for (const effort of efforts) {
      const { event, pose } = thrown(saved[name], kind, effort)
      let last = null
      for (let release = event.at + 0.1 - event.throwAt; release < 0.5; release += 1 / 60) {
        const { legs } = pose(release)
        for (const [k, { ankle }] of legs.entries()) {
          const step = last ? ankle.distanceTo(last[k].ankle) * 60 : 0
          assert.ok(step < 12.5, `${name}, effort ${effort}, ${release.toFixed(2)} s: a shoe goes at ${step.toFixed(1)} m/s`)
        }
        last = legs
      }
    }
})

test('the harder an infielder throws, the farther he goes on after the ball', () => {
  for (const name of ['overhand', 'stepping']) {
    const range = [0.6, 0.8, 1].map((effort) => thrown(saved[name], effort > 0.92 ? 'full' : 'easy', effort))
    const bow = ({ pose, event }) => {
      const { neck, pelvis } = pose(0.14)
      return neck.clone().sub(pelvis).dot(forward(angle(event.target)))
    }
    grows(range.map(bow), `${name}: how far his neck goes past his hips`, 0.08)
  }
})

test('after a hard throw from a stand he stays on the front foot until the other one is down', () => {
  const { pose, throwing } = thrown(saved.stepping, 'full', 1)
  for (let release = 0; release < 0.4; release += 1 / 60) {
    const { legs } = pose(release)
    assert.ok(Math.min(...legs.map((leg) => leg.ankle.z)) < 0.13, `${release.toFixed(2)} s: both feet are in the air`)
  }
  assert.ok(pose(0.22).legs[throwing].ankle.z > 0.6, 'his back leg goes up behind him')
})
