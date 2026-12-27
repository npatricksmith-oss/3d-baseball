import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { momentAt, stagedPlay } from './moment.js'
import { across, angle, forward } from './motion.js'
import { review } from './review.js'
import { onTheRun } from './run-throw.js'
import { ballAt } from './tracks.js'

// The bare-hand plays with a throw, of those that bare-hand.test.js keeps.
const saved = JSON.parse(brotliDecompressSync(readFileSync('fixtures/bare-hands.json.br')))
const thrown = saved.map(({ park, play: recorded }) => {
  const play = stagedPlay(recorded, park)
  const info = review(play)
  return { recorded, play, park, info, event: info.events.find((e) => e.bare) }
}).filter(({ event }) => event.throwAt != null)
assert.ok(thrown.length, 'no saved bare-hand play with a throw')

for (const { recorded, play, park, info, event } of thrown) {
  const name = `play ${recorded.index}`
  const poseAt = (release) => momentAt(play, event.throwAt + release, info, park).poseOf(event.actor)
  const { throwAt, target } = event
  const pose = poseAt(0)
  const throwing = 1 - pose.gloveArm
  const side = throwing ? 1 : -1
  const toward = forward(angle(target))

  test(`${name}: he throws off the foot on his throwing side, with the other one in the air`, () => {
    assert.ok(onTheRun(event) > 0.9)
    const [back, front] = [pose.legs[throwing], pose.legs[pose.gloveArm]]
    assert.ok(back.ankle.z < 0.14, `the foot he throws from is ${back.ankle.z} m up`)
    assert.ok(front.ankle.z > 0.2, `the other foot is ${front.ankle.z} m up`)
    assert.ok(front.ankle.clone().sub(back.ankle).dot(toward) > 0.5, 'it goes out at the target')
    // He stood on it, and it did not slide, while the arm went back.
    const before = poseAt(-0.08).legs[throwing].ankle
    assert.ok(before.distanceTo(back.ankle) < 0.12, `it moved ${before.distanceTo(back.ankle)} m`)
    assert.ok(poseAt(0.22).legs[pose.gloveArm].ankle.z < 0.13, 'the other foot lands after the ball is gone')
  })

  test(`${name}: his arm goes out long, bends with the hand up beside his cap, then comes round level`, () => {
    const arm = pose.arms[throwing]
    assert.ok(arm.hand.distanceTo(ballAt(play.ball, throwAt)) < 0.09, 'the ball leaves from his hand')
    const at = (release) => {
      const { hand, shoulder, elbow } = poseAt(release).arms[throwing]
      return { reach: hand.distanceTo(shoulder) / elbow.distanceTo(shoulder), up: hand.z - shoulder.z, elbow: elbow.z - shoulder.z }
    }
    for (const release of [-0.2, 0]) {
      assert.ok(at(release).reach > 1.65, `${release} s: the arm is long`)
      assert.ok(Math.abs(at(release).up) < 0.25, `${release} s: his hand is ${at(release).up} m above his shoulder`)
    }
    const back = at(-0.1)
    assert.ok(back.reach < 1.6, 'the arm is bent')
    assert.ok(back.up > 0.05 && back.up > back.elbow + 0.1, `his hand is ${back.up} m above his shoulder`)
    assert.ok(back.elbow < 0.05, 'the elbow does not fly up')
  })

  test(`${name}: his chest stays side-on until the arm comes through`, () => {
    const closed = (release) => forward(poseAt(release).chest).dot(across(angle(target))) * side
    assert.ok(closed(-0.15) > 0.9, 'side-on')
    assert.ok(closed(0) < 0.6, 'open')
  })

  test(`${name}: his feet and hands do not jump`, () => {
    let last = null
    for (let release = event.at - throwAt; release < 0.6; release += 1 / 60) {
      const now = poseAt(release)
      const points = [...now.arms.map((a) => a.hand), ...now.legs.map((l) => l.ankle)]
      const most = Math.abs(release) < 0.1 ? 32 : 16
      points.forEach((p, i) => last && assert.ok(p.distanceTo(last[i]) * 60 < (i > 1 ? 19 : most),
        `${i > 1 ? 'foot' : 'hand'} ${release.toFixed(2)} s: ${p.distanceTo(last[i]) * 60} m/s`))
      last = points
    }
  })

  test(`${name}: for a ball that leaves low he stays up on that leg and his elbow comes down`, () => {
    const again = structuredClone(recorded)
    again.ball.find(([t]) => t >= again.catches.find((c) => c.bare).throwAt)[1][2] = 1.2
    const low = stagedPlay(again, park)
    const seen = review(low)
    const { actor } = seen.events.find((e) => e.bare)
    const { arms, pelvis } = momentAt(low, throwAt, seen, park).poseOf(actor)
    assert.ok(arms[throwing].hand.distanceTo(ballAt(low.ball, throwAt)) < 0.09, 'the ball leaves from his hand')
    assert.ok(pelvis.z > pose.pelvis.z - 0.06, `his hips are ${pose.pelvis.z - pelvis.z} m lower`)
    assert.ok(arms[throwing].elbow.z < pose.arms[throwing].elbow.z - 0.12, 'his elbow is lower')
  })
}

// Two infielders who keep on running until they let it go, from game 7 of the first
// version in which they do: one takes it with the bare hand, the other with the glove.
test('at a full run he throws off that foot after a pickup with the glove too', () => {
  const plays = JSON.parse(brotliDecompressSync(readFileSync('fixtures/run-throws.json.br')))
  const seen = plays.map(({ park, play: recorded }) => {
    const play = stagedPlay(recorded, park)
    const info = review(play)
    const event = info.events.find((e) => e.throwAt != null && onTheRun(e) > 0.9)
    assert.ok(event, 'he throws on the run')
    const at = (release) => momentAt(play, event.throwAt + release, info, park).poseOf(event.actor)
    const now = at(0)
    const hand = 1 - now.gloveArm
    assert.ok(now.arms[hand].hand.distanceTo(ballAt(play.ball, event.throwAt)) < 0.09, 'the ball leaves from his hand')
    assert.ok(now.legs[hand].ankle.z < 0.16, `the foot he throws from is ${now.legs[hand].ankle.z} m up`)
    assert.ok(now.legs[now.gloveArm].ankle.z > 0.35, `the other foot is ${now.legs[now.gloveArm].ankle.z} m up`)
    let last = null
    for (let release = event.at - event.throwAt; release < 0.5; release += 1 / 60) {
      const hands = at(release).arms.map((a) => a.hand)
      hands.forEach((p, i) => last && assert.ok(p.distanceTo(last[i]) * 60 < (Math.abs(release) < 0.1 ? 32 : 18),
        `hand ${release.toFixed(2)} s: ${p.distanceTo(last[i]) * 60} m/s`))
      last = hands
    }
    return Boolean(event.bare)
  })
  assert.deepEqual(seen, [true, false])
})
