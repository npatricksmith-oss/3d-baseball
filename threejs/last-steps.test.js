import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 } from 'three'
import { gamesUntil } from './movement-fixtures.js'
import { review } from './review.js'
import { finishRunners } from './runner-finish.js'
import { playerPose } from './defense.js'
import { swingPose } from './swing.js'
import { fieldingAt } from './tags.js'
import { poseAt } from './tracks.js'
import { bagOffset, fitToBase } from './motion.js'
import { cleatRise } from './cleat.js'
import { stealSlide } from './field-slide.js'
import { receivingStance } from './footwork.js'
import { profile } from './profiles.js'

// A tag on a steal, with the runner safe or out.
const steal = (safe) => ({ plays }) => plays.some((play) =>
  play.pitch.contact == null && play.pitch.call !== 'Pickoff' &&
  review(play).events.some(({ tags }) => tags.some((tag) => play.pitch.after.bases.includes(tag.runner) === safe)))
const lane = new Vector3(1, 1, 0).normalize()
// The throws that beat the batter to first, and when he would have got there at his speed.
function outsAtFirst(raw, base) {
  const { before, after } = raw.pitch
  if (after.outs <= before.outs || after.bases.includes(raw.batter)) return null
  const hitter = raw.actors.find(a => a.id === raw.batter)
  if (hitter.track.length < 2) return null
  const [last, pos] = hitter.track.at(-1)
  const [prev, start] = hitter.track.at(-2)
  const speed = new Vector3(...pos).sub(new Vector3(...start)).dot(lane) / (last - prev)
  if (speed < 4) return null
  const play = finishRunners(raw, base)
  const info = review(play)
  return {
    play, info, hitter, speed,
    outs: info.events.filter(e => e.base === 1 && !e.reachOnly && e.at >= last - 0.001 && e.at <= last + 0.11),
    arrival: last + (base - new Vector3(...pos).dot(lane)) / speed,
  }
}
// Out by so much that he does not run through the bag.
const EARLY = 1.7
const earlyOut = ({ plays, park }) => plays.some((raw) => {
  const found = outsAtFirst(raw, park.base)
  return found?.outs.some((e) => found.arrival - e.at > EARLY)
})
const games = await gamesUntil([1, 2, 3], [steal(true), steal(false), earlyOut])
const rates = [30, 60, 120]

test('a man who is out at first runs through it, and one far away eases off, without rocking back', t => {
  let races = 0, beaten = 0, early = 0, plants = 0
  for (const { plays, park: { base } } of games) for (const raw of plays) {
    const found = outsAtFirst(raw, base)
    if (!found) continue
    const { play, info: { timing, batting, events }, hitter, speed, arrival, outs } = found
    const batter = play.actors.find(a => a.id === play.batter)
    for (const e of outs) {
      assert.deepEqual(batter.track.slice(0, hitter.track.length), hitter.track)
      const center = at => poseAt(batter.track, at).position
      if (arrival - e.at < 0.46) {
        races++
        assert.ok(center(arrival + 0.05).dot(lane) > base + 0.035 * speed)
      } else if (arrival - e.at < 1.5) {
        // Beaten by more than a step, he slows down a little but does not stop short (#246).
        const crossing = batter.track.find(([, p]) => new Vector3(...p).dot(lane) >= base)?.[0]
        beaten++
        assert.ok(crossing < arrival + 0.6, 'he runs through first')
        assert.ok(center(crossing + 0.1).distanceTo(center(crossing)) > 0.045 * speed, 'at a run')
        assert.ok(center(batter.track.at(-1)[0]).dot(lane) > base + 1, 'and stops past it')
      } else if (arrival - e.at > EARLY) {
        early++
        assert.ok(center(e.at + 0.65).dot(lane) < base)
        assert.ok(center(e.at + 0.65).distanceTo(center(e.at + 0.55)) < 0.7 * speed * 0.1)
      }
      const run = at => swingPose(play, batter, at, batting, base)
      const catchPose = at => fieldingAt(play, events, at, timing.contact, base).pose
      const caught = catchPose(e.at)
      assert.ok(caught.arms[caught.gloveArm].hand.distanceTo(e.point) < 1e-6)
      const stance = receivingStance(e)
      if (stance?.stepThrough) {
        plants++
        const back = 1 - caught.gloveArm
        const foot = caught.legs[back]
        fitToBase(foot, base)
        assert.ok(Math.abs(cleatRise(foot, bagOffset(foot.ankle, base))) < 0.001)
        assert.ok(catchPose(e.at + 0.07).legs[back].print.distanceTo(foot.print) < 0.001)
        assert.ok(catchPose(e.at + 0.82).legs[back].print.distanceTo(e.bag) > 0.35)
      }
      const saved = run(e.at)
      for (const hz of rates) {
        let previous
        for (let j = -2; j <= (play.duration - e.at) * hz; j++) {
          const at = e.at + j / hz
          const s = run(at)
          const direction = new Vector3(s.mirror, 1, 0).normalize()
          if (stance?.stepThrough && j >= 0 && arrival - e.at < 0.46) {
            const hips = s.pelvis.clone()
            hips.x *= s.mirror
            assert.ok(hips.distanceTo(catchPose(at).pelvis) > 0.28)
          }
          const spine = s.neck.clone().sub(s.pelvis).normalize()
          if (previous) assert.ok(spine.angleTo(previous) < 5 / hz)
          previous = spine
          if (s.pelvis.dot(direction) < base && center(at + 0.01).distanceTo(center(at - 0.01)) > 0.06)
            assert.ok(spine.dot(direction) > -0.09)
        }
        assert.deepEqual(run(e.at), saved)
      }
    }
  }
  t.diagnostic(JSON.stringify({ races, beaten, early, plants }))
  assert.ok(races && beaten && early && plants)
})

test('steals slide to the recorded stop and the receiver clears the lead leg after the tag', t => {
  let safe = 0, out = 0
  for (const { plays, park: { base } } of games) for (const play of plays) {
    if (play.pitch.contact != null || play.pitch.call === 'Pickoff') continue
    const { events } = review(play)
    for (const event of events) for (const tag of event.tags) {
      const runner = play.actors.find(a => a.id === tag.runner)
      const contact = events[0].at
      const slide = at => playerPose(play, runner, at, contact, events, base)
      const field = at => fieldingAt(play, events, at, contact, base)
      // Safe head first he slides on past the base and comes back. The slide ends as he gets there.
      const end = stealSlide(play, runner)?.end ?? runner.track.findLast(([, p], i, track) =>
        i && new Vector3(...p).distanceTo(new Vector3(...track[i - 1][1])) > 0.001)[0]
      const low = slide(end)
      assert.ok(low.pelvis.z < 0.3)
      if (play.pitch.after.bases.includes(runner.id)) {
        safe++
        const { legs, arms: [, { hand }] } = slide(end)
        if (play.headFirst?.includes(runner.id)) {
          const { x, y } = bagOffset(hand, base)
          assert.ok(Math.max(Math.abs(x), Math.abs(y)) < 0.2 && hand.z < 0.16, 'his hand is on the bag')
        } else {
          const leg = legs[profile(runner).sliding.leg]
          fitToBase(leg, base)
          assert.ok(Math.abs(cleatRise(leg, bagOffset(leg.ankle, base))) < 0.001)
        }
      } else {
        out++
        assert.ok(Math.abs(end - tag.at) < 1e-4)
      }
      assert.ok(field(event.at).ball.distanceTo(event.point) < 1e-6)
      const atTag = field(tag.at)
      for (const hz of rates) {
        let previous
        for (let j = -Math.floor(0.15 * hz); j <= Math.min(0.4, play.duration - tag.at) * hz; j++) {
          const at = tag.at + j / hz
          const s = slide(at)
          const { pose, ball } = field(at)
          assert.ok(s.pelvis.distanceTo(pose.pelvis) > 0.44)
          // On a quick tag the first frames can still be before the catch.
          // The glove must move smoothly even while the ball is in flight.
          const glove = pose.arms[pose.gloveArm].hand
          assert.deepEqual(ball, at < event.at ? undefined : glove)
          if (previous) assert.ok(glove.distanceTo(previous) < 20 / hz)
          previous = glove
        }
        assert.deepEqual(field(tag.at), atTag)
        assert.deepEqual(slide(end), low)
      }
    }
  }
  t.diagnostic(JSON.stringify({ safe, out }))
  assert.ok(safe && out)
})
