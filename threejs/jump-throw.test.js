import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { flight, highest, jumps } from './jump-throw.js'
import { momentAt, stagedPlay } from './moment.js'
import { across, angle, forward } from './motion.js'
import { review } from './review.js'
import { ballAt } from './tracks.js'

// A shortstop and a third baseman who throw in the air from deep in the hole: play 365 of
// game 3003 and play 279 of game 3008 of the first version in which they do.
const saved = JSON.parse(brotliDecompressSync(readFileSync('fixtures/jump-throws.json.br')))
const staged = ({ park, play: recorded }) => {
  const play = stagedPlay(recorded, park)
  const info = review(play)
  const event = info.events.find(jumps)
  assert.ok(event, 'he jumps')
  const poseAt = (release) => momentAt(play, event.throwAt + release, info, park).poseOf(event.actor)
  const throwing = 1 - poseAt(0).gloveArm
  return { recorded, play, park, event, poseAt, throwing, other: 1 - throwing, toward: forward(angle(event.target)) }
}
const throws = saved.map(staged)

test('he goes up from the foot on his glove side and is in the air when the ball leaves his hand', () => {
  for (const { play, event, poseAt, throwing, other } of throws) {
    assert.ok(poseAt(-0.28).legs[other].ankle.z < 0.16, 'he plants the foot on his glove side')
    const now = poseAt(0)
    for (const leg of now.legs) assert.ok(leg.ankle.z > 0.3, `a foot is only ${leg.ankle.z} m up`)
    assert.ok(now.arms[throwing].hand.distanceTo(ballAt(play.ball, event.throwAt)) < 0.09, 'the ball leaves from his hand')
    assert.ok(now.arms[throwing].hand.z > now.neck.z + 0.4, 'over the top')
    const { lands } = flight(highest(event.releaseHeight, now.stature ?? 1), now.stature ?? 1)
    assert.ok(lands > 0.15 && lands < 0.5, `he comes down after ${lands} s`)
    assert.ok(poseAt(0.42).legs[other].ankle.z < 0.17, 'and lands on the foot he went up from')
    assert.ok(poseAt(0.42).legs[throwing].ankle.z > 0.17, 'with the other one still in the air')
  }
})

test('the other leg comes up past it and kicks out behind him, away from the target', () => {
  for (const { poseAt, throwing, other, toward } of throws) {
    const reach = (release, leg) => {
      const { ankle, hip } = poseAt(release).legs[leg]
      return ankle.clone().sub(hip).dot(toward)
    }
    assert.ok(reach(-0.38, throwing) > 0.1, 'it comes from the side of the target')
    assert.ok(reach(-0.12, throwing) < -0.55, `it kicks out only ${-reach(-0.12, throwing)} m`)
    assert.ok(poseAt(-0.12).legs[throwing].ankle.z > 0.5, 'high')
    assert.ok(reach(0, other) > 0.2, 'the leg he went up from swings to the target')
    const { knee, hip } = poseAt(-0.22).legs[throwing]
    assert.ok(knee.clone().sub(hip).dot(toward) < -0.2, 'the knee goes out to the side, not up in front of him')
  }
})

test('his hands meet at the shoulder he throws from, and the ball goes from there straight to his cap', () => {
  for (const { poseAt, throwing, other } of throws) {
    const before = poseAt(-0.26)
    assert.ok(before.arms[throwing].hand.distanceTo(before.arms[other].hand) < 0.25, 'the hands are together')
    assert.ok(before.arms[throwing].hand.distanceTo(before.arms[throwing].shoulder) < 0.45, 'at that shoulder')
    for (let release = -0.2; release < -0.05; release += 0.02) {
      const { arms, neck } = poseAt(release)
      assert.ok(arms[throwing].hand.z > neck.z - 0.25, `${release.toFixed(2)} s: his hand drops ${neck.z - arms[throwing].hand.z} m`)
    }
  }
})

test('he turns in the air: side-on as he goes up, his chest at the target when the ball goes', () => {
  for (const { event, poseAt, throwing } of throws) {
    const closed = (release) => forward(poseAt(release).chest).dot(across(angle(event.target))) * (throwing ? 1 : -1)
    assert.ok(closed(-0.18) > 0.9, 'side-on')
    assert.ok(Math.abs(closed(0)) < 0.4, 'open')
  }
})

test('his feet, hands and hips do not jump from one frame to the next', () => {
  for (const { event, poseAt } of throws) {
    let last = null
    for (let release = event.at - event.throwAt; release < 0.8; release += 1 / 60) {
      const now = poseAt(release)
      const points = [...now.arms.map((a) => a.hand), ...now.legs.map((l) => l.ankle), now.pelvis]
      const most = [...Math.abs(release) < 0.1 ? [32, 32] : [19, 19], 17, 17, 9.5]
      points.forEach((p, i) => last && assert.ok(p.distanceTo(last[i]) * 60 < most[i],
        `point ${i} at ${release.toFixed(2)} s: ${p.distanceTo(last[i]) * 60} m/s`))
      last = points
    }
  }
})

test('for a higher ball he goes higher, and his hips never fly faster than gravity lets them', () => {
  assert.ok(highest(2.6, 1) > highest(2.3, 1))
  for (const ball of [1.8, 2.2, 2.5, 3]) {
    const { heights, lands } = flight(highest(ball, 1), 1)
    const up = heights.filter(([s]) => s >= -0.17 && s <= lands + 1e-9)
    assert.ok(Math.max(...up.map(([, z]) => z)) < 1.35, `${ball} m: his hips are too high`)
    for (let i = 2; i < up.length; i++) {
      const [a, b, c] = up.slice(i - 2, i + 1)
      const fall = (b[1] - a[1]) / (b[0] - a[0]) - (c[1] - b[1]) / (c[0] - b[0])
      assert.ok(Math.abs(fall / ((c[0] - a[0]) / 2) - 9.81) < 0.05, `${ball} m: ${fall}`)
    }
  }
})

test('a left-hander does all of it on the other side', () => {
  const again = structuredClone(saved[0])
  const flip = (p) => { p[0] = -p[0] }
  const { play } = again
  for (const actor of play.actors) {
    actor.throwingSide = -actor.throwingSide
    for (const key of actor.track) { flip(key[1]); key[2] = -key[2] }
  }
  for (const [, at, speed] of play.ball) { flip(at); if (speed) flip(speed) }
  const event = review(stagedPlay(play, again.park)).events.find(jumps)
  assert.ok(event)
  const { poseAt, throwing, play: seen } = staged(again)
  assert.equal(throwing, 0)
  const now = poseAt(0)
  assert.ok(now.arms[0].hand.distanceTo(ballAt(seen.ball, event.throwAt)) < 0.09, 'the ball leaves from his left hand')
  for (const leg of now.legs) assert.ok(leg.ankle.z > 0.3, `a foot is only ${leg.ankle.z} m up`)
})
