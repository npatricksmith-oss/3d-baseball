import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { angle, turn } from './motion.js'
import { gamesUntil } from './movement-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const degrees = 180 / Math.PI

// Every overhand throw by an infielder who has the ball for a second or more
// after a pickup, that is not made on the run.
const throwsIn = ({ park, plays }) => plays.flatMap((play) => {
  const { timing, events } = review(play)
  if (!timing) return []
  return events.flatMap((e) => {
    const { actor, at, throwAt } = e
    const role = actor.id & 127
    if (role < 3 || role > 6 || throwAt == null || throwAt - at < 1 || !e.target || e.bag || e.diving ||
        e.riseAt || e.touches?.length || e.tags?.length || ballAt(play.ball, throwAt).z < 1.25) return []
    const pace = poseAt(actor.track, throwAt + 0.1).position
      .distanceTo(poseAt(actor.track, throwAt - 0.1).position) / 0.2
    if (pace > 2) return []
    const release = ballAt(play.ball, throwAt)
    const hard = ballAt(play.ball, throwAt + 0.04).distanceTo(release) / 0.04 > 29
    const hand = actor.throwingSide ?? e.throwingSide ?? 1
    const aim = angle(e.target)
    return [{
      e, hard, hand,
      pose: (dt) => playerPose(play, actor, throwAt + dt, timing.contact, events, park.base),
      // Degrees away from facing the target, glove shoulder leading.
      closed: (heading) => hand * turn(0, heading - aim, 1) * degrees,
      label: `play ${play.index} fielder ${actor.id}`,
    }]
  })
})

// Four games, then more until one has a hard throw: few men wait that long and then throw hard.
const games = await gamesUntil([3, 5, 9, 97], [(game) => throwsIn(game).some(({ hard }) => hard)])
const throws = games.flatMap(throwsIn)

test('an infielder with time turns his glove shoulder to the target well before he throws', () => {
  assert.ok(throws.some(({ hard }) => hard), 'no hard throws after a long hold')
  for (const { e, hard, pose, closed, label } of throws) {
    const least = hard ? 60 : 35
    // From here until the ordinary windup he waits side-on, not square to the plate.
    const { hips, chest } = pose(-0.45)
    assert.ok(closed(chest) > least, `${label}: chest only ${closed(chest).toFixed(0)} degrees side-on`)
    assert.ok(closed(hips) > least, `${label}: hips only ${closed(hips).toFixed(0)} degrees side-on`)
    let last
    for (let t = e.at; t <= e.throwAt; t += 1 / 120) {
      const p = pose(t - e.throwAt)
      if (last) for (const part of ['hips', 'chest'])
        assert.ok(Math.abs(p[part] - last[part]) * 120 < 22, `${label}: ${part} snap round at ${(t - e.at).toFixed(2)}`)
      last = p
    }
  }
})

test('he shuffles with his shoes across the throw and does not patter', () => {
  for (const { e, hard, hand, pose, closed, label } of throws) {
    const landings = []
    // A shoe that has come down and rolls a few millimetres has not taken
    // another step. It has to leave the ground, toe and all, before it can land again.
    const up = pose(e.at - e.throwAt).legs.map(({ ankle }) => ankle.z >= 0.095)
    for (let t = e.at; t <= e.throwAt; t += 1 / 120) {
      pose(t - e.throwAt).legs.forEach(({ ankle, heel }, i) => {
        if (up[i] && ankle.z < 0.095) {
          landings.push({ t, i })
          up[i] = false
        } else if (ankle.z > soleHeight(heel) + 0.01) up[i] = true
      })
    }
    const most = Math.max(5, Math.ceil((e.throwAt - e.at) / 0.29))
    assert.ok(landings.length <= most, `${label}: ${landings.length} steps in ${(e.throwAt - e.at).toFixed(2)} s`)
    if (!hard) continue
    const back = pose(-0.3).legs[hand > 0 ? 1 : 0]
    assert.ok(closed(back.toe) > 35, `${label}: back shoe points at the target`)
  }
})
