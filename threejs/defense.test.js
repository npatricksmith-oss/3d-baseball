import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Vector3 } from 'three'
import { fieldingWindow, playerPose } from './defense.js'
import { swingTiming } from './swing.js'
import { ballAt } from './tracks.js'

const { plays } = JSON.parse(readFileSync('public/replay.json'))
for (const play of plays) {
  const { contact } = swingTiming(play)
  const event = fieldingWindow(play, contact)
  const pose = (actor, t) => playerPose(play, actor, t, contact, event)
  test('release and recovery on play ' + play.index, () => {
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const side = play.ball[0][1][0] < 0 ? 1 : 0
    const start = pose(pitcher, 0)
    const finish = pose(pitcher, 0.32)
    assert.ok(
      start.arms[side].hand.distanceTo(new Vector3(...play.ball[0][1])) < 1e-6,
    )
    assert.deepEqual(start.legs[1 - side].ankle, finish.legs[1 - side].ankle)
    assert.ok(finish.legs[side].ankle.z > 0.8)
    assert.deepEqual(pose(pitcher, 0), start)
  })
  test(
    "glove stays opposite the pitcher's throwing hand on play " + play.index,
    () => {
      const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
      const lefty = {
        ...play,
        ball: [
          [
            play.ball[0][0],
            [Math.abs(play.ball[0][1][0]), ...play.ball[0][1].slice(1)],
          ],
          ...play.ball.slice(1),
        ],
      }
      const right = playerPose(play, pitcher, 0, contact, event)
      const left = playerPose(lefty, pitcher, 0, contact, event)
      assert.equal(right.gloveArm, 0)
      assert.equal(left.gloveArm, 1)
      assert.ok(
        left.arms[0].hand.distanceTo(new Vector3(...lefty.ball[0][1])) < 1e-6,
      )
    },
  )
  test('first fielding play seeks repeatably on play ' + play.index, () => {
    const { actor, at, height, throwAt } = event
    assert.ok(actor.fielding && at > contact)
    const field = pose(actor, at)
    if (height < 0.3) assert.ok(field.pelvis.z < 0.6)
    if (height > 2) assert.ok(field.arms[0].hand.z > field.neck.z)
    if (throwAt) {
      const load = pose(actor, throwAt - 0.09)
      assert.ok(load.arms[1].hand.z > load.neck.z)
    }
    assert.deepEqual(field, pose(actor, at))
    if (play.index === 13)
      assert.ok(
        pose(actor, at + 0.01).arms[0].hand.distanceTo(
          ballAt(play.ball, at + 0.01),
        ) < 0.25,
      )
  })
}
