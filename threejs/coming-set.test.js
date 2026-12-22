import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGame } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { profile } from './profiles.js'
import { review } from './review.js'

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
const LIFT = -0.98

test('the sampled games have pitchers of both hands with men on', () => {
  for (const side of [-1, 1]) assert.ok(pitches.some((p) => p.side === side), 'no pitcher throws from side ' + side)
})

test('with men on he looks in for the sign standing tall with his hands apart', () => {
  for (const p of pitches) {
    const t = p.play.deliveryStart
    for (const at of [t, t + 0.4]) {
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
    const still = p.pose(LIFT - 0.7)
    assert.ok(handsApart(still) < 0.12, 'his hands are apart in the set' + where(p, LIFT - 0.7))
    for (const leg of still.legs) assert.ok(bend(leg) < 30, 'he sinks in the set' + where(p, LIFT - 0.7))
    const wide = p.pose(p.play.deliveryStart)
    const spread = (pose) => pose.legs[0].ankle.distanceTo(pose.legs[1].ankle)
    assert.ok(spread(still) < spread(wide) - 0.05, 'his front foot does not come in' + where(p, LIFT - 0.7))
    // The hands start up with the knee 0.19 s before the foot leaves the ground.
    for (let t = LIFT - 0.7; t <= LIFT - 0.2; t += 0.05) {
      const pose = p.pose(t)
      for (const i of [0, 1]) {
        assert.ok(pose.legs[i].ankle.distanceTo(still.legs[i].ankle) < 0.002, 'a foot moves in the set' + where(p, t))
        assert.ok(pose.arms[i].hand.distanceTo(still.arms[i].hand) < 0.002, 'a hand moves in the set' + where(p, t))
      }
    }
    const front = p.side > 0 ? 0 : 1
    assert.ok(p.pose(-0.66).legs[front].ankle.z > still.legs[front].ankle.z + 0.15, 'he does not lift his leg' + where(p, -0.66))
  }
})

test('he gets from the sign to the leg lift without a jump, in long and short recordings', () => {
  const sampled = [-1, 1].flatMap((side) => pitches.filter((p) => p.side === side).slice(0, 6))
  // An old recording has no start time, so the viewer shows the last 2.3 s.
  for (const p of [...sampled, ...sampled.map((q) => {
    const play = { ...q.play, deliveryStart: undefined }
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    return { ...q, play, pose: (t) => playerPose(play, pitcher, t, 0.45, [], games[0].park.base) }
  })]) {
    const step = 1 / 60
    let last = p.pose(p.play.deliveryStart ?? -2.3)
    for (let t = (p.play.deliveryStart ?? -2.3) + step; t < LIFT; t += step) {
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
