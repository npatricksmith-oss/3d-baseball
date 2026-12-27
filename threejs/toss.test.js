import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { flips } from './flip-throw.js'
import { angle, forward } from './motion.js'
import { profile } from './profiles.js'
import { gamesUntil } from './movement-fixtures.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// Every underhand toss by a man on his feet (#256). A hard ball from as low is a sidearm throw.
const cache = new WeakMap()
function tosses(game) {
  if (cache.has(game)) return cache.get(game)
  const found = []
  for (const play of game.plays) {
    if (!play.catches?.length) continue
    const { timing, events } = review(play)
    if (!timing) continue
    for (const e of events) {
      const { actor, throwAt } = e
      if (throwAt == null || !e.target || e.bag || e.diving || e.riseAt || e.touches?.length ||
          e.tags?.length || !flips(e)) continue
      const toward = forward(angle(e.target))
      const spot = (dt) => poseAt(actor.track, throwAt + dt).position
      const move = spot(0.05).sub(spot(-0.05)).setZ(0).multiplyScalar(10)
      const along = move.dot(toward)
      found.push({
        toward, along, speed: move.length(), hold: throwAt - e.at,
        stray: move.clone().addScaledVector(toward, -along).length(),
        // How long he is drawn after the ball has gone.
        after: Math.min(play.duration - throwAt, 0.9),
        ball: ballAt(play.ball, throwAt),
        stature: profile(actor).stature,
        pose: (dt) => playerPose(play, actor, throwAt + dt, timing.contact, events, game.park.base),
        label: `play ${play.index} fielder ${actor.id}`,
      })
    }
  }
  cache.set(game, found)
  return found
}
// Set, or going at his target at no more than a jog.
const steps = ({ along, stray, speed }) => speed < 3.5 && stray < 1 && along > -0.3
const onTheRun = ({ hold, speed }) => hold < 0.45 && speed > 2.5
const games = await gamesUntil([1, 2, 3, 4], [
  (game) => tosses(game).some((toss) => toss.speed < 0.5),
  (game) => tosses(game).some((toss) => steps(toss) && onTheRun(toss)),
  (game) => tosses(game).some((toss) => onTheRun(toss) && !steps(toss)),
], 100, wholeGames)
const all = games.flatMap(tosses)
const bare = (pose) => pose.arms[1 - pose.gloveArm].hand
const mitt = (pose) => pose.arms[pose.gloveArm].hand

test('he bends over an underhand toss and stays low after it', () => {
  for (const { pose, toward, stature, after, label } of all) {
    const release = pose(0)
    assert.ok(release.neck.clone().sub(release.pelvis).dot(toward) > 0.15,
      `${label}: his chest is not out over his hips`)
    // On film he comes up over his front leg as he follows the ball.
    for (const [dt, high] of [[0, 0.905], [0.1, 0.91], [0.25, 0.95]].filter(([dt]) => dt <= after))
      assert.ok(pose(dt).pelvis.z < high * stature, `${label}: he stands up ${dt} s after the toss`)
  }
})

test('the glove stays below his chin and out of the way of the ball', () => {
  for (const { pose, label } of all)
    for (let dt = -0.2; dt <= 0.1; dt += 0.02) {
      const now = pose(dt)
      assert.ok(mitt(now).z < now.neck.z - 0.1, `${label}: glove up at his face ${dt.toFixed(2)} s from the toss`)
    }
})

test('the hand meets the ball, does not swing behind him and stays out at the target', () => {
  for (const { pose, toward, ball, hold, after, label } of all) {
    assert.ok(bare(pose(0)).distanceTo(ball) < 1e-6, `${label}: hand off the ball`)
    for (let dt = -0.16; dt < 0; dt += 0.02) {
      if (-dt > hold - 0.1) continue
      const now = pose(dt)
      assert.ok(bare(now).clone().sub(now.pelvis).dot(toward) > -0.15, `${label}: hand behind his leg`)
    }
    for (const dt of [0.2, 0.35].filter((dt) => dt <= after)) {
      const now = pose(dt)
      // Not up to his face: on film it stays about as high as it let the ball go.
      assert.ok(bare(now).z > ball.z - 0.2, `${label}: hand drops ${dt} s after the toss`)
      assert.ok(bare(now).z < now.neck.z + 0.02, `${label}: hand up at his face ${dt} s after the toss`)
      assert.ok(bare(now).clone().sub(now.neck).dot(toward) > 0.3, `${label}: hand comes back ${dt} s after the toss`)
    }
  }
})

test('with room he steps at the target and holds that foot through the toss', () => {
  const stepping = all.filter(steps)
  assert.ok(stepping.length, 'no set tosses')
  for (const { pose, toward, label } of stepping) {
    const front = pose(0).gloveArm
    const plant = pose(0).legs[front].ankle
    assert.ok(plant.clone().sub(pose(0).pelvis).dot(toward) > 0, `${label}: front foot is under or behind him`)
    for (const dt of [-0.07, 0.05]) {
      const { ankle } = pose(dt).legs[front]
      assert.ok(Math.hypot(ankle.x - plant.x, ankle.y - plant.y) < 0.03, `${label}: front foot moves ${dt} s from the toss`)
    }
  }
})
