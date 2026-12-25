import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGame } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { playStart } from './swing.js'

// Every pitch thrown with a man on base in whole games, found by the runner
// and never by which pitch it is (#595).
const games = [1, 2].map(wholeGame)
const pitches = games.flatMap(({ plays, park }) =>
  plays
    .filter((p) => p.pitch.call !== 'Pickoff' && p.actors.some((a) => !a.fielding && a.id !== p.batter))
    .map((play) => {
      const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
      const { timing, events } = review(play)
      return {
        play,
        side: pitcher.throwingSide,
        stature: profile(pitcher).stature,
        pose: (t) => playerPose(play, pitcher, t, timing?.contact ?? 0.45, events, park.base),
      }
    }),
)

const bend = ({ hip, knee, ankle }) =>
  180 - (hip.clone().sub(knee).angleTo(ankle.clone().sub(knee)) * 180) / Math.PI
const handsApart = (pose) => pose.arms[0].hand.distanceTo(pose.arms[1].hand)
const where = ({ play }, t) => ` at ${t.toFixed(2)} s, pitch ${play.index} (${play.summary})`
// His front shoe leaves the dirt 0.1 s after his first move out of the set.
const liftOf = (play) => (play.deliveryCommit == null ? -0.98 : play.deliveryCommit + 0.1)

test('the sampled games have pitchers of both hands with men on', () => {
  for (const side of [-1, 1]) assert.ok(pitches.some((p) => p.side === side), 'no pitcher throws from side ' + side)
})

test('with men on he looks in for the sign standing tall with his hands apart', () => {
  for (const p of pitches) {
    const t = playStart(p.play)
    for (const at of [t, t + 0.4, t + 1]) {
      const pose = p.pose(at)
      for (const leg of pose.legs) assert.ok(bend(leg) < 25, 'a knee is bent ' + bend(leg).toFixed(0) + '°' + where(p, at))
      assert.ok(pose.neck.z - pose.pelvis.z > 0.5 * p.stature, 'he is bent over' + where(p, at))
      assert.ok(handsApart(pose) > 0.3 * p.stature, 'his hands are already together' + where(p, at))
      for (const arm of pose.arms) assert.ok(arm.hand.z < pose.pelvis.z, 'a hand is above his belt' + where(p, at))
    }
  }
})

test('he then brings his hands together, stops and only then lifts his leg', () => {
  for (const p of pitches) {
    const LIFT = liftOf(p.play)
    const still = p.pose(LIFT - 0.7)
    assert.ok(handsApart(still) < 0.12, 'his hands are apart in the set' + where(p, LIFT - 0.7))
    for (const leg of still.legs) assert.ok(bend(leg) < 30, 'he sinks in the set' + where(p, LIFT - 0.7))
    const wide = p.pose(playStart(p.play))
    const spread = (pose) => pose.legs[0].ankle.distanceTo(pose.legs[1].ankle)
    assert.ok(spread(still) < spread(wide) - 0.05, 'his front foot does not come in' + where(p, LIFT - 0.7))
    for (let t = LIFT - 0.7; t <= LIFT - 0.1; t += 0.05) {
      const pose = p.pose(t)
      for (const i of [0, 1]) {
        assert.ok(pose.legs[i].ankle.distanceTo(still.legs[i].ankle) < 0.002, 'a foot moves in the set' + where(p, t))
        assert.ok(pose.arms[i].hand.distanceTo(still.arms[i].hand) < 0.002, 'a hand moves in the set' + where(p, t))
      }
    }
    const front = p.side > 0 ? 0 : 1
    const top = LIFT + 0.667 * (-0.5 - LIFT)
    const up = p.pose(top).legs[front].ankle.z - still.legs[front].ankle.z
    // The less time he has, the lower the knee: from a full lift to a slide step.
    assert.ok(up > 0.3 * (-0.5 - LIFT), 'he does not lift his leg (' + up.toFixed(2) + ' m)' + where(p, top))
  }
})

test('he has stopped when the recording says so, and moves just before that', () => {
  for (const p of pitches) {
    const stop = p.play.deliveryStart
    const still = p.pose(stop)
    assert.ok(handsApart(still) < 0.12, 'his hands are still apart' + where(p, stop))
    for (let t = stop; t < p.play.deliveryCommit; t += 0.1) {
      const pose = p.pose(t)
      for (const i of [0, 1]) {
        assert.ok(pose.legs[i].ankle.distanceTo(still.legs[i].ankle) < 0.002, 'a foot moves in the set' + where(p, t))
        assert.ok(pose.arms[i].hand.distanceTo(still.arms[i].hand) < 0.002, 'a hand moves in the set' + where(p, t))
      }
    }
    assert.ok(handsApart(p.pose(stop - 0.6)) > 0.3 * p.stature, 'his hands are together too early' + where(p, stop - 0.6))
  }
})

test('he gets from the sign to the leg lift without a jump, in long and short recordings', () => {
  // An old recording does not say when he stopped, so the viewer picks a time.
  for (const p of [...pitches, ...pitches.map((q) => {
    const play = { ...q.play, deliveryStart: undefined, deliveryCommit: undefined }
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    return { ...q, play, pose: (t) => playerPose(play, pitcher, t, 0.45, [], games[0].park.base) }
  })]) {
    const step = 1 / 60
    const LIFT = liftOf(p.play)
    let last = p.pose(playStart(p.play))
    for (let t = playStart(p.play) + step; t < LIFT; t += step) {
      const pose = p.pose(t)
      for (const i of [0, 1]) {
        assert.ok(pose.arms[i].hand.distanceTo(last.arms[i].hand) < 0.06, 'a hand jumps' + where(p, t))
        assert.ok(pose.arms[i].elbow.distanceTo(last.arms[i].elbow) < 0.05, 'an elbow jumps' + where(p, t))
        assert.ok(pose.legs[i].knee.distanceTo(last.legs[i].knee) < 0.03, 'a knee jumps' + where(p, t))
      }
      last = pose
    }
  }
})
