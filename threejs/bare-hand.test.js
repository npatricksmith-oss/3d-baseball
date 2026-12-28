import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { bareMisses } from './events.js'
import { momentAt, stagedPlay } from './moment.js'
import { gamesUntil } from './movement-fixtures.js'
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

test('a bare hand that does not hold the ball is still drawn at it, and the play goes on', async () => {
  const missed = (play) => play.missedBareHands?.length > 0
  const games = await gamesUntil([1, 2, 3, 4], [({ plays }) => plays.some(missed)])
  const tries = games.flatMap(({ park, plays }) => plays.filter(missed).flatMap((recorded) => {
    const play = stagedPlay(recorded, park)
    const info = review(play)
    return bareMisses(play).map((miss) => ({ play, park, info, miss }))
  }))
  assert.ok(tries.length, 'a bare hand that misses')
  for (const { play, park, info, miss } of tries) {
    assert.ok(!info.events.some((e) => e.actor.id === miss.actor.id && e.at === miss.at), 'a try that is not a catch')
    const at = (t) => {
      const pose = momentAt(play, t, info, park).poseOf(miss.actor)
      return { hand: pose.arms[1 - pose.gloveArm].hand, glove: pose.arms[pose.gloveArm].hand, neck: pose.neck, pelvis: pose.pelvis }
    }
    const { hand, glove } = at(miss.at)
    assert.ok(hand.distanceTo(miss.point) < 0.07, `his hand is ${hand.distanceTo(miss.point)} m from the ball`)
    assert.ok(glove.distanceTo(miss.point) > 0.5, `his glove is ${glove.distanceTo(miss.point)} m from the ball`)
    // Whoever has the ball next, he comes out of the try without a jump.
    const next = info.events.find((e) => e.actor.id === miss.actor.id && e.at > miss.at)
    // Up to the throw, where the arm is meant to be fast.
    const end = Math.min(play.duration, (next?.at ?? miss.at + 1) + 0.5, (next?.throwAt ?? Infinity) - 0.15)
    if (next && !next.bare) assert.ok(at(next.at).glove.distanceTo(next.point) < 0.1, 'then he takes it with his glove')
    let last = at(miss.at - 0.7)
    for (let t = miss.at - 0.7 + 1 / 60; t < end; t += 1 / 60) {
      const now = at(t)
      for (const part in now)
        assert.ok(now[part].distanceTo(last[part]) * 60 < 16, `${part} ${(t - miss.at).toFixed(2)} s: ${now[part].distanceTo(last[part]) * 60} m/s`)
      last = now
    }
  }
})
