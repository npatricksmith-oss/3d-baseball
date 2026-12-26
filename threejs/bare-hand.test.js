import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { momentAt, stagedPlay } from './moment.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'

// An infielder who takes a slow roller with his bare hand (bare-hand.js). A game has
// two or three at most, so three plays are kept, from whole games 1, 6 and 11 of the
// first version that marks them: one with a throw, two without.
const saved = JSON.parse(brotliDecompressSync(readFileSync('fixtures/bare-hands.json.br')))
const cases = saved.map(({ park, play: recorded }) => {
  const play = stagedPlay(recorded, park)
  const info = review(play)
  const event = info.events.find((e) => e.bare)
  const at = (t) => {
    const pose = momentAt(play, t, info, park).poseOf(event.actor)
    return { pose, hand: pose.arms[1 - pose.gloveArm].hand, glove: pose.arms[pose.gloveArm].hand }
  }
  const ballAt = (t) => fieldingAt(play, info.events, t, info.timing.contact, park.base, park).ball
  return { event, at, ballAt, end: Math.min(play.duration, event.throwAt ?? Infinity) }
})

test('his bare hand takes the ball, and the glove is out on the other side', () => {
  assert.ok(cases.some(({ event }) => event.throwAt != null) && cases.length === 3)
  for (const { event, at } of cases) {
    const { hand, glove, pose } = at(event.at)
    assert.ok(hand.distanceTo(event.point) < 0.07, `his hand is ${hand.distanceTo(event.point)} m from the ball`)
    assert.ok(glove.distanceTo(event.point) > 0.55, `his glove is ${glove.distanceTo(event.point)} m from the ball`)
    // That arm is long and hangs down to it.
    const arm = hand.clone().sub(pose.arms[1 - pose.gloveArm].shoulder)
    assert.ok(-arm.z > 0.75 * arm.length(), 'his arm hangs down')
  }
})

test('the ball stays in that hand until he throws, and nothing jumps', () => {
  for (const { event, at, ballAt, end } of cases) {
    let last = null
    for (let t = event.at - 0.6; t < Math.min(end - 0.15, event.at + 1); t += 1 / 60) {
      const now = at(t)
      const ball = t >= event.at ? ballAt(t) : null
      if (t > event.at + 0.1) assert.ok(ball.distanceTo(now.hand) < 1e-6, 'the ball is in his hand')
      if (last) {
        for (const part of ['hand', 'glove'])
          assert.ok(now[part].distanceTo(last[part]) * 60 < 16, `${part} ${(t - event.at).toFixed(2)} s: ${now[part].distanceTo(last[part]) * 60} m/s`)
        if (ball && last.ball) assert.ok(ball.distanceTo(last.ball) * 60 < 16, `the ball jumps ${(t - event.at).toFixed(2)} s after he takes it`)
      }
      last = { ...now, ball }
    }
  }
})
