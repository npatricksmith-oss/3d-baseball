import assert from 'node:assert/strict'
import test from 'node:test'
import { segmentDistance } from './arms.js'
import { inMirror } from './bat-hold.js'
import { bodyCapsules } from './body-tag.js'
import { holdsRunner } from './hold-runner.js'
import { momentAt, stagedPlay } from './moment.js'
import { boundaries, differences } from './boundary-sweep.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playStart } from './swing.js'
import { coachPose, firstCoach } from './third-coach.js'
import { umpirePose, umpires } from './umpires.js'

const first = p => p.actors.find(a => a.fielding && (a.id & 127) === 3)

test('back at first before the next pitch, a step at a time and clear of the runner and crew', ctx => {
  let seen = 0, throws = 0, nearest = Infinity
  const hands = new Set()
  for (let seed = 1; seed <= 3; seed++) {
    const { plays, park } = wholeGame(seed)
    for (const [i, raw] of plays.entries()) {
      const next = plays[i + 1]
      const id = raw.pitch.before.bases[0]
      if (id == null || !next || next.batter !== raw.batter || next.pitch.before.bases[0] !== id ||
          !['Ball', 'CalledStrike', 'SwingingStrike', 'Pickoff', 'FoulTip'].includes(raw.pitch.call) || !holdsRunner(next, first(next), park.base)) continue
      const play = stagedPlay(raw, park, next)
      const info = review(play)
      const runner = play.actors.find(a => a.id === id)
      const at = t => momentAt(play, t, info, park)
      const target = stagedPlay(next, park, plays[i + 2])
      const goal = momentAt(target, playStart(target), review(target), park).poseOf(first(target))
      const label = `game ${seed}, ${raw.index ?? i} ${raw.pitch.call}`
      const delta = differences(at(play.duration - 1 / 30).poseOf(first(play)), goal)
      assert.ok(delta[0] < 0.04 && delta[1] < 0.08 && delta[2] < 6, `${label} jumps ${delta}`)
      // A live game cannot supply the next pitch until this one finishes.
      const live = stagedPlay(raw, park)
      const livePose = momentAt(live, live.duration, review(live), park).poseOf(first(live))
      const liveDelta = differences(livePose, goal)
      assert.ok(liveDelta[0] < 0.04 && liveDelta[1] < 0.08 && liveDelta[2] < 6, `${label} live jumps ${liveDelta}`)
      const coach = firstCoach(play)
      const ump = umpires().find(a => a.umpireRole === 1)
      let previous, steps = 0, up = false
      for (let t = play.toss ? play.toss.throwAt + 0.2 : 1; t < play.duration; t += 0.1) {
        const frame = at(t)
        const pose = frame.poseOf(first(play))
        const lifted = pose.legs.some(leg => leg.ankle.z > 0.135)
        if (lifted && !up) steps++
        up = lifted
        if (previous) assert.ok(pose.pelvis.distanceTo(previous) < (play.pitch.bunt ? 0.58 : 0.35), label + ' rushes at ' + t)
        previous = pose.pelvis
        const others = [
          inMirror(frame.poseOf(runner), 1),
          coachPose(play, coach, t, park.base, info.events),
          umpirePose(play, ump, t, info.events, park.base, info.timing),
        ]
        for (const other of others) {
          if (pose.pelvis.distanceTo(other.pelvis) > 2) continue
          const his = bodyCapsules(other)
          for (const [a, b, r] of bodyCapsules(pose)) for (const [c, d, q] of his)
            nearest = Math.min(nearest, segmentDistance(a, b, c, d) - r - q)
        }
        assert.ok(nearest > 0, label + ' contact at ' + t)
      }
      if (!play.pitch.bunt && runner.backOn && holdsRunner(play, first(play), park.base)) assert.ok(steps >= 3, label + ' too few steps')
      const sought = at(play.duration - 1 / 30).poseOf(first(play))
      assert.deepEqual(differences(sought, goal), delta, label + ' depends on seek order')
      hands.add(goal.gloveArm)
      if (raw.pitch.call === 'Pickoff') throws++
      seen++
    }
  }
  ctx.diagnostic(`${seen} returns, ${throws} pickoffs, nearest ${nearest.toFixed(3)} m`)
  assert.ok(seen && throws && hands.size === 2)
})

test('everyone settles when the catcher throws back between pitches to the same batter', () => {
  let count = 0
  // Same-batter breaks only. A ball in play, a chased foul or a change of
  // personnel has a separate route and is included in the full audit.
  const same = (p, next) => p.batter === next.batter && p.pitch.call !== 'Foul'
  for (const b of boundaries(wholeGame(1), [2], same)) {
    if (b.kind !== 'pitch' || !b.ordinary) continue
    for (const [role, move, pose, heading] of b.changes) {
      assert.ok(move < 0.1 && pose < 0.2 && heading < 20, `${b.i} ${role}: ${move} ${pose} ${heading}`)
      count++
    }
  }
  assert.ok(count)
})

test('on a safe throw back to first the umpire returns too and the hitter keeps his bat', () => {
  let seen = 0
  const safe = (play, next) => play.pitch.call === 'Pickoff' && play.pitch.before.bases[0] != null &&
    play.pitch.after.bases[0] === play.pitch.before.bases[0] && next.batter === play.batter
  for (const seed of [1, 2, 3, 4]) {
    for (const { changes, i } of boundaries(wholeGame(seed), [2, 0], safe)) {
      for (const [role, move, pose, heading] of changes) {
        assert.ok(move < 0.1 && pose < 0.2 && heading < 20, `${seed} ${i} ${role}: ${move} ${pose} ${heading}`)
      }
      seen++
    }
  }
  assert.ok(seen)
})
