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
    // The back foot comes up behind him as he folds over the front leg,
    // then swings through to land beside the front foot.
    const kick = Math.max(...[0.1, 0.15, 0.2, 0.25].map((t) => pose(pitcher, t).legs[side].ankle.z))
    assert.ok(kick > 0.35 && kick < 0.7)
    assert.ok(finish.legs[side].ankle.z > 0.2)
    assert.ok(pose(pitcher, 0.6).legs[side].ankle.z < 0.12)
    assert.deepEqual(pose(pitcher, 0), start)
  })
  test(
    'a left-handed pitcher keeps his glove and throws opposite on play ' +
      play.index,
    () => {
      // Exercise the release-based fallback on a reel without roster data.
      const pitcher = {
        ...play.actors.find((a) => a.fielding && (a.id & 127) === 1),
        throwingSide: undefined,
      }
      const releasing = (x) => ({
        ...play,
        ball: [
          [play.ball[0][0], [x, ...play.ball[0][1].slice(1)]],
          ...play.ball.slice(1),
        ],
      })
      const righty = releasing(-1)
      const lefty = releasing(1)
      assert.equal(playerPose(righty, pitcher, 0, contact, event).gloveArm, 0)
      const left = playerPose(lefty, pitcher, 0, contact, event)
      assert.equal(left.gloveArm, 1)
      assert.ok(
        left.arms[0].hand.distanceTo(new Vector3(...lefty.ball[0][1])) < 1e-6,
      )
      // Fielding his own comebacker: glove arm reaches and the other arm throws.
      const comebacker = {
        actor: pitcher,
        at: contact + 0.5,
        height: 1,
        throwAt: contact + 1,
      }
      const load = playerPose(
        lefty,
        pitcher,
        comebacker.throwAt - 0.09,
        contact,
        comebacker,
      )
      assert.ok(load.arms[0].hand.z > load.neck.z)
      assert.ok(load.arms[1].hand.z < load.neck.z)
    },
  )
  test('first fielding play seeks repeatably on play ' + play.index, () => {
    const { actor, at, height, throwAt } = event
    assert.ok(actor.fielding && at > contact)
    const field = pose(actor, at)
    if (height < 0.3) assert.ok(field.pelvis.z < 0.6)
    if (height > 2) assert.ok(field.arms[field.gloveArm].hand.z > field.neck.z)
    if (throwAt) {
      const load = pose(actor, throwAt - 0.09)
      assert.ok(load.arms[1 - load.gloveArm].hand.z > load.neck.z)
    }
    assert.deepEqual(field, pose(actor, at))
    if (play.index === 13)
      assert.ok(
        pose(actor, at + 0.01).arms[field.gloveArm].hand.distanceTo(
          ballAt(play.ball, at + 0.01),
        ) < 0.25,
      )
  })
}
