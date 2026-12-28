import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { momentAt, stagedPlay } from './moment.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// A man who takes a throw and tags a runner who slides (low-tag.js). In most
// games there is no such play, so five are kept: two at home and one at third,
// from whole games 14 (main at 4894ce9f), 113 and 9 (with the relay changes), and two
// at home where he steps out to the runner first, from whole games 216 and 257 (682f658e).
const saved = JSON.parse(brotliDecompressSync(readFileSync('fixtures/low-tags.json.br')))
const cases = saved.map(({ park, play: recorded }) => {
  const play = stagedPlay(recorded, park)
  const info = review(play)
  const event = info.events.find((e) => e.tags.length && e.throwAt == null)
  const tag = event.tags.at(-1)
  const runner = play.actors.find((a) => a.id === tag.runner)
  const at = (t) => {
    const { poseOf } = momentAt(play, t, info, park)
    const pose = poseOf(event.actor)
    return { pose, runner: poseOf(runner), hand: pose.arms[pose.gloveArm].hand, bare: pose.arms[1 - pose.gloveArm].hand }
  }
  return { event, tag, runner, at }
})
const span = (from, to, step = 1 / 60) => Array.from({ length: Math.ceil((to - from) / step) }, (_, i) => from + i * step)

test('he is down on his glove-side knee at the tag, with the other foot flat', () => {
  for (const { event, tag, at } of cases) {
    const { pose } = at(tag.at)
    const [down, up] = [pose.legs[pose.gloveArm], pose.legs[1 - pose.gloveArm]]
    assert.ok(down.knee.z < 0.14, `${event.actor.id}: knee ${down.knee.z.toFixed(2)} m up`)
    assert.ok(up.knee.z > 0.35 && up.ankle.z < 0.12, `${event.actor.id}: the other foot is not flat`)
    assert.ok(pose.pelvis.z < 0.55 * pose.neck.distanceTo(pose.pelvis) / 0.5, `${event.actor.id}: hips ${pose.pelvis.z.toFixed(2)} m up`)
  }
})

test('from the catch to the tag the glove stays low, and both hands are at it', () => {
  for (const { event, tag, at } of cases) {
    for (const t of span(event.at + 0.05, tag.at)) {
      const { hand } = at(t)
      assert.ok(hand.z < Math.max(0.42, event.height + 0.05), `${event.actor.id}: glove ${hand.z.toFixed(2)} m up, ${(tag.at - t).toFixed(2)} s before the tag`)
    }
    const { hand, bare } = at(tag.at)
    assert.ok(hand.z < 0.42, `${event.actor.id}: glove ${hand.z.toFixed(2)} m up at the tag`)
    assert.ok(hand.distanceTo(bare) < 0.3, `${event.actor.id}: hands ${hand.distanceTo(bare).toFixed(2)} m apart`)
  }
})

test('the glove stays on the runner as he slides on past it', () => {
  for (const { event, tag, at } of cases)
    for (const t of span(tag.at, tag.at + 0.25)) {
      const { hand, runner } = at(t)
      const near = Math.min(...runner.legs.flatMap(({ hip, knee, ankle }) =>
        [0, 0.25, 0.5, 0.75, 1].flatMap((u) => [hip.clone().lerp(knee, u), knee.clone().lerp(ankle, u)]))
        .map((p) => p.distanceTo(hand)))
      assert.ok(near < 0.36, `${event.actor.id}: glove ${near.toFixed(2)} m from his legs ${(t - tag.at).toFixed(2)} s after the tag`)
    }
})

test('he goes down and gets up again without a jump', () => {
  for (const { event, tag, at } of cases) {
    let last = null
    for (const t of span(event.at - 0.6, tag.at + 1.4)) {
      const { pose } = at(t)
      if (last) {
        const pace = pose.pelvis.distanceTo(last.pelvis) * 60
        assert.ok(pace < 6.5, `${event.actor.id}: hips at ${pace.toFixed(1)} m/s ${(t - tag.at).toFixed(2)} s after the tag`)
      }
      last = pose
    }
  }
})

test('he is beside the runner’s way, not in it', () => {
  for (const { event, tag, runner, at } of cases) {
    const from = poseAt(runner.track, tag.at - 0.45).position.setZ(0)
    const { pose, runner: him } = at(tag.at)
    const way = him.pelvis.clone().setZ(0).sub(from).normalize()
    const off = pose.pelvis.clone().setZ(0).sub(from)
    const beside = off.addScaledVector(way, -off.dot(way)).length()
    assert.ok(beside > 0.4, `${event.actor.id}: ${beside.toFixed(2)} m from the runner's way`)
  }
})
