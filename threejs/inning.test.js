import { catcherQuiet, playerPose } from './defense.js'
import { kneels } from './catcher.js'
import { fieldPlays } from './pool-games.js'
import { exportReplay, inning, wholeGame } from './pool-games.js'
import { easeDown } from './ease-down.js'
import { framing, runnerInset, shotAt } from './camera.js'
import { STRIKE_ZONE } from './strike-zone.js'
import { segmentDistance } from './arms.js'
import { review } from './review.js'
import { fitToBase } from './motion.js'
import { profile } from './profiles.js'
import { stealSlide } from './field-slide.js'
import { GLOVE_M } from './fielder-dive.js'
import { ballAt, poseAt } from './tracks.js'
import { fakeBoard } from './board-fixture.js'
import { caption, scoreboard } from './scoreboard.js'
import { fieldingAt } from './tags.js'
import assert from 'node:assert/strict'
import test from 'node:test'
import { advancePitch, breakLength, destination } from './inning.js'

const plays = [1, 1, 2, 257, 257].map((batter) => ({ batter, duration: 1 }))

test('pitch clock holds the result longer between hitters and stops after the last pitch', () => {
  assert.equal(advancePitch(plays, 0, 0.9), 'play')
  assert.equal(advancePitch(plays, 0, 1), 'hold')
  assert.equal(advancePitch(plays, 0, 2), 'next')
  assert.equal(advancePitch(plays, 1, 2), 'hold')
  assert.equal(advancePitch(plays, 1, 3.5), 'next')
  assert.equal(breakLength(plays, 2), breakLength(plays, 1))
  assert.equal(advancePitch(plays, 4, 1), 'stop')
  assert.equal(advancePitch(plays, 4, 100), 'stop')
})

test('at every speed a long frame advances only one pitch and never skips a batter', () => {
  for (const rate of [0.25, 0.5, 1, 2]) {
    const seen = [0]
    let elapsed = -2.4
    for (let frame = 0; frame < 1000; frame++) {
      elapsed += rate * (frame === 10 ? 30 : 0.25)
      const action = advancePitch(plays, seen.at(-1), elapsed)
      if (action === 'stop') break
      if (action === 'next') {
        seen.push(destination(plays, seen.at(-1), 'next'))
        elapsed = -2.4
      }
    }
    assert.deepEqual(seen, [0, 1, 2, 3, 4])
  }
})

test('batter jumps land on first pitches in either direction, including across halves', () => {
  assert.deepEqual(plays.map((_, i) => destination(plays, i, 'nextBatter')), [2, 2, 3, -1, -1])
  assert.deepEqual(plays.map((_, i) => destination(plays, i, 'previousBatter')), [-1, -1, 0, 2, 2])
  assert.equal(destination(plays, 2, 'previous'), 1)
  assert.equal(destination(plays, 2, 'next'), 3)
})

// These innings are a pool of examples. A change in one game's outcome
// is fine as long as the pool still exercises each kind of play.
const possessionInnings = [[1, 2], [9, 2], [7, 1], [103, 1], [201, 3], [201, 4], [219, 1]]
let recordings
function matching(description, predicate) {
  recordings ??= [
    ...possessionInnings, [150], [75], [23], [42], [0], [6], [36, 5], [13], [26, 2],
    [49, 7], [55, 6], [71, 1], [48, 2], [17, 4],
  ].flatMap((args) => {
    const clips = inning(...args)
    return clips.map((play, i) => ({ play, clips, i }))
  }).concat(fieldPlays.tags.map(play => ({ play, clips: [play], i: 0 })))
  const matches = recordings.filter(({ play }) => predicate(play))
  // A rare play can be in none of these innings. Then read whole games until one has it.
  for (let seed = 1; !matches.length && seed <= 150; seed++) {
    const { plays: clips } = wholeGame(seed)
    clips.forEach((play, i) => predicate(play) && matches.push({ play, clips, i }))
  }
  assert.ok(matches.length, 'no examples of ' + description)
  return matches
}

function checkPlays(title, predicate, check) {
  test(title, (t) => {
    const matches = matching(title, predicate)
    for (const { play, clips, i } of matches) check(play, clips, i)
    t.diagnostic('matches: ' + matches.length)
  })
}

const steal = ({ pitch, catches }) =>
  pitch.contact == null && pitch.call !== 'Pickoff' && catches[0]?.throwAt != null &&
  (catches[0].id & 127) === 2 && pitch.before.bases[0] != null &&
  catches[1]?.tags?.some((tag) => tag.runner === pitch.before.bases[0])

// Simulate contradictory older recordings without mutating the other tests' inputs.
const bodyHit = (play) => ({ ...play, pitch: { ...play.pitch, hitBatter: true } })

for (const call of ['SwingingStrike', 'CalledStrike', 'Ball', 'HitByPitch']) {
  checkPlays('no false contact or catch on ' + call,
    (p) => p.pitch.call === call && (call === 'HitByPitch' || p.catches[0]?.receive),
    (play) => {
      const { timing, batting, events, cues, ballEnd } = review(play)
      assert.equal(timing, null)
      assert.ok(batting.finish <= play.duration)
      // A checked swing that is called a ball still has a swing to hear. He can
      // also offer to bunt, and pull the bat back or miss.
      const { swing, bunt } = play.pitch
      assert.ok(cues.some((c) => c.name === (swing ? 'Swing' : bunt ? 'Bunt' : 'Take')))
      assert.ok(ballEnd > 0 && ballEnd <= play.ball.at(-1)[0])
      assert.equal(shotAt('broadcast', play.duration, timing, events, play).mode, 'broadcast-pitch')
      if (call === 'HitByPitch') {
        assert.equal(play.pitch.hitBatter, true)
        assert.equal(events.length, 0)
        assert.equal(play.pitch.after.bases[0], play.batter)
      } else {
        assert.equal(events[0].actor.id & 127, 2)
        assert.equal(events[0].at, ballEnd)
        assert.ok(events[0].terminal)
      }
    })
}

checkPlays('a steal replaces free flight at the catch and preserves the throw to second',
  (p) => steal(p) && p.pitch.after.bases[1] === p.pitch.before.bases[0],
  (play) => {
    const { events, cues, ballEnd } = review(play)
    const [catcher, receiver] = events
    assert.equal(play.pitch.after.bases[1], play.pitch.before.bases[0])
    assert.match(play.summary, /stole second/)
    assert.equal(ballEnd, Infinity)
    assert.deepEqual(cues.slice(-4).map((c) => c.name), ['Catch', 'Throw', 'Receive', 'Tag'])
    const tag = checkTag(play, receiver, play.pitch.before.bases[0])
    assert.equal(tag, play.catches[1].tags[0].at)
    assert.ok(tag > receiver.at && tag <= play.duration)
    const runner = play.actors.find((a) => a.id === play.pitch.before.bases[0])
    assert.ok(poseAt(runner.track, tag).position.y > 38)
    assert.ok(play.ball.every(([t], i) => !i || t > play.ball[i - 1][0]))
    const exchange = play.ball.filter(([t]) => t >= catcher.at && t <= catcher.throwAt)
    assert.deepEqual(exchange.map(([t]) => t), [catcher.at, catcher.throwAt])
    // The steal begins at plate crossing (bb_physics::zone::Y_JUDGE).
    assert.ok(Math.abs(ballAt(play.ball, catcher.at).y - 0.2159) < 1e-5)
    // A poor throw takes him a step off the bag. He comes back to it with the tag.
    assert.ok(Math.hypot(receiver.point.x, receiver.point.y - 27.432 * Math.SQRT2) < 2)
  })

function checkTag(play, event, runnerId, tag = event.tags[0]) {
  const { events, cues, timing } = review(play)
  assert.equal(tag.runner, runnerId)
  assert.ok(cues.some((c) => c.name === 'Tag' && c.t === tag.at))
  const at = (t) => {
    const move = fieldingAt(play, events, t, timing?.contact ?? events[0].at)
    const { pose } = move
    assert.equal(move.actor, event.actor)
    assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(move.ball) < 0.001)
    if (t === tag.at) assert.ok(pose.glove.close > 0.8)
    return move.ball
  }
  const runner = play.actors.find((a) => a.id === runnerId)
  const point = at(tag.at)
  if (play.dive?.runner === runnerId) {
    // A runner diving back reaches for the bag. The glove tags his outstretched arm,
    // which can be well away from his body, so measure to that arm.
    const dive = playerPose(play, runner, tag.at, event.at, [event])
    const { shoulder, elbow, hand } = dive.arms[1]
    const gap = Math.min(segmentDistance(point, point, shoulder, elbow), segmentDistance(point, point, elbow, hand))
    assert.ok(gap < 0.2, `${gap} m from his arm`)
  } else if (stealSlide(play, runner)?.headFirst) {
    // Head first, he is tagged on the arm, or runs his hand into the glove.
    const [, arm] = playerPose(play, runner, tag.at, events[0].at, events).arms
    assert.ok(Math.min(point.distanceTo(arm.elbow), point.distanceTo(arm.hand)) < 0.24)
  } else if (stealSlide(play, runner)) {
    // steal-cover.test.js checks the leather itself. Here the ball must be
    // beside the actual leading leg, including the height of the bag.
    const leg = playerPose(play, runner, tag.at, events[0].at, events).legs[profile(runner).sliding.leg]
    fitToBase(leg, 27.432)
    const shin = leg.knee.clone().sub(leg.ankle)
    const along = Math.min(1, Math.max(0, point.clone().sub(leg.ankle).dot(shin) / shin.lengthSq()))
    const gap = point.distanceTo(leg.ankle.clone().addScaledVector(shin, along))
    assert.ok(gap > 0.12 && gap < 0.26)
  } else {
    // body-tag.test.js checks the leather itself. Here the ball must be a
    // glove's thickness from him, not inside him.
    // With the base distance, as the picture has it: he is drawn differently near a bag.
    const him = playerPose(play, runner, tag.at, timing?.contact ?? events[0].at, events, 27.432)
    const parts = [[him.pelvis, him.neck], ...him.arms.flatMap((a) => [[a.shoulder, a.elbow], [a.elbow, a.hand]]),
      ...him.legs.flatMap((l) => [[l.hip, l.knee], [l.knee, l.ankle]])]
    const gap = Math.min(...parts.map(([a, b]) => segmentDistance(point, point, a, b)))
    assert.ok(gap > 0.09 && gap < 0.4, `${gap} m from him`)
  }
  // He carries the ball to a dive. A man on his feet can be met where it was caught.
  if (play.dive?.runner === runnerId) assert.ok(point.distanceTo(event.point) > 0.25)
  for (let t = Math.max(event.at, tag.at - 0.28) + 1 / 60; t < tag.at; t += 1 / 60)
    at(t)
  assert.ok(at(event.at).distanceTo(event.point) < 0.001)
  assert.deepEqual(at(tag.at), point)
  return tag.at
}

// Sample the same ball the scene draws, including both sides of each tag
// and the return to recorded flight. At 5 ms, 11 cm allows a 20 m/s arm
// on a man stepping into his throw at 2 m/s. Just before the release the hand
// comes up to the speed of the ball, 30 m/s and more, 37 m/s in the hardest throws.
function checkPossession(play, events, contact, event) {
  const at = (t) => fieldingAt(play, events, t, contact)
  const end = event.throwAt ?? play.duration
  assert.equal(at(event.at - 0.0001)?.ball, undefined)
  // A mitt that lies on the ground holds the ball this high, so a man who dives
  // for a ball on the ground lifts it that far as he takes it.
  // In the last moment before the release his hand moves as fast as the ball that
  // leaves it, 30 m/s and more, and no faster. The air has taken 1 or 2% of the
  // ball's speed by the time it is measured here. From a low arm it is quick a little sooner.
  const thrown = event.throwAt == null ? 0
    : ballAt(play.ball, end + 0.06).distanceTo(ballAt(play.ball, end + 0.01)) / 0.05
  const fastest = Math.max(0.18, 0.0051 * thrown)
  let previous = event.point.clone()
  if (event.diving) previous.z = Math.max(previous.z, GLOVE_M)
  for (let t = event.at; t < end; t += 0.005) {
    const move = at(t)
    const ball = move?.ball ?? ballAt(play.ball, t)
    const step = ball.distanceTo(previous)
    assert.ok(step < (event.throwAt != null && end - t < (event.releaseHeight < 1.5 ? 0.07 : 0.06) ? fastest : 0.11), `play ${play.index} at ${t}s moved ${step} m`)
    assert.equal(move?.actor.id, event.actor.id)
    // A mitt lying on the ground has its middle 15.2 cm up (fielder-dive.js), so the ball
    // of a man who dives for a lower one is that high in it.
    if (t === event.at) {
      const at = event.diving ? event.point.clone().setZ(Math.max(0.152, event.point.z)) : event.point
      assert.ok(ball.distanceTo(at) < 0.001)
    }
    // His bare hand comes over a ball on the ground, so the ball is in his fingers (bare-hand.test.js).
    const near = event.bare && t < event.at + 0.1 ? 0.06 : 0.001
    assert.ok(move.pose.arms.some((arm) => arm.hand.distanceTo(ball) < near), `play ${play.index} at ${t} s: the ball is not in a hand`)
    previous = ball
  }
  if (event.throwAt == null) {
    assert.ok(previous.distanceTo(at(end).ball) < 0.1)
    return
  }
  const release = ballAt(play.ball, end)
  assert.ok(previous.distanceTo(release) < fastest)
  const { pose, ball } = at(end - 0.0001)
  assert.ok(ball.distanceTo(pose.arms[1 - pose.gloveArm].hand) < 0.001)
  assert.ok(ball.distanceTo(release) < 0.01)
  assert.equal(at(end)?.ball, undefined)
}

test('smooth pickups, tags and throws through every possession in the sample innings', () => {
  let tags = 0
  let throws = 0
  // The sample innings, then the first innings of more games until one has a tag.
  for (let i = 0; i < possessionInnings.length || (!tags && i < 100); i++) {
    const [seed, number] = possessionInnings[i] ?? [i, 1]
    // As the scene draws them: a man still running with the ball when the
    // recording stops slows down over a few steps.
    const { plays: recorded, park } = exportReplay(seed, number)
    for (const play of recorded.map((p, i) => easeDown(p, park, recorded[i + 1]))) {
      const { events, timing, ballEnd } = review(play)
      for (const event of events) {
        if (event.reachOnly || event.at >= ballEnd) continue
        tags += event.tags.length
        if (event.throwAt != null) throws++
        checkPossession(play, events, timing?.contact ?? events[0].at, event)
      }
    }
  }
  assert.ok(tags, 'no tags')
  assert.ok(throws, 'no throws')
})

checkPlays('the catcher carries the ball from glove to throwing hand until release', steal, (play) => {
  const { events } = review(play)
  const { at, throwAt } = events[0]
  const exchange = (t) => fieldingAt(play, events, t, at)
  assert.equal(exchange(at - 0.001)?.ball, undefined)
  const { pose, ball } = exchange(at + (throwAt - at) / 4)
  assert.ok(ball.distanceTo(pose.arms[pose.gloveArm].hand) < 0.001)
  let previous = exchange(at).ball
  for (let t = at; t < throwAt; t += 0.005) {
    const { pose, ball } = exchange(t)
    assert.ok(pose.arms.some((arm) => ball.distanceTo(arm.hand) < 0.001))
    // At the release his hand moves as fast as the ball it lets go: 30 m/s and more.
    assert.ok(ball.distanceTo(previous) < 0.19)
    previous = ball
  }
  const last = exchange(throwAt - 0.0001)
  assert.ok(last.ball.distanceTo(last.pose.arms[1 - last.pose.gloveArm].hand) < 0.001)
  assert.ok(last.ball.distanceTo(ballAt(play.ball, throwAt)) < 0.01)
  assert.equal(exchange(throwAt), null)
})

checkPlays('the runner inset gives way to the steal and returns on a backward seek', steal, (play) => {
  const { events, timing } = review(play)
  const inset = (t) => runnerInset(play, t, shotAt('broadcast', t, timing, events, play), 27.432, 1280, 580)
  const before = inset(events[0].at - 0.01)
  assert.ok(before)
  assert.equal(inset(events[0].at), null)
  assert.equal(inset(events[1].at), null)
  assert.deepEqual(inset(events[0].at - 0.01), before)
})

checkPlays('Broadcast follows a strikeout and caught stealing through the tag and on reverse seeks',
  (p) => steal(p) && p.pitch.call === 'SwingingStrike' && p.pitch.before.strikes === 2 &&
    !p.pitch.after.bases.includes(p.pitch.before.bases[0]),
  (play) => {
    const { events, timing } = review(play)
    const [catcher, receiver] = events
    const shot = (t) => shotAt('broadcast', t, timing, events, play)
    assert.equal(timing, null)
    assert.equal(play.pitch.after.outs - play.pitch.before.outs, 2)
    assert.match(play.summary, /Strikeout swinging.*caught stealing/)
    assert.equal(shot(catcher.throwAt).mode, 'broadcast-high')
    assert.deepEqual(shot(receiver.at), { mode: 'broadcast-base', index: 1 })
    const runner = play.actors.find((a) => a.id === play.pitch.before.bases[0])
    const tag = checkTag(play, receiver, runner.id)
    assert.ok(runner.track.some(([t]) => t === tag))
    assert.deepEqual(poseAt(runner.track, tag).position, poseAt(runner.track, play.duration).position)
    const ball = (t) => fieldingAt(play, events, t, catcher.at).ball
    assert.ok(ball((tag + receiver.at) / 2).distanceTo(receiver.point) > 0.1)
    // The fielder lifts the closed glove off the leg after the call.
    const tagged = ball(tag)
    const end = fieldingAt(play, events, play.duration, catcher.at)
    assert.ok(end.ball.z > tagged.z)
    assert.deepEqual(end.ball, end.pose.arms[end.pose.gloveArm].hand)
    assert.deepEqual(ball(tag), tagged)
    assert.ok(tag > receiver.at)
    assert.deepEqual(shot(tag), shot(receiver.at))
    assert.deepEqual(shot(play.duration), shot(receiver.at))
    assert.equal(shot(catcher.at - 0.01).mode, 'broadcast-pitch')
    assert.equal(shotAt('birds-eye', tag, timing, events, play).mode, 'birds-eye')
  })

checkPlays('Action cam leaves behind-catcher smoothly on a steal and tracks the tagging glove', steal, (play) => {
  const { events, timing } = review(play)
  const [catcher, receiver] = events
  const tag = receiver.tags[0].at
  const before = framing(play, catcher.at - 0.01, shotAt('action', catcher.at - 0.01, timing, events, play), 16 / 9, events)
  const { ball } = fieldingAt(play, events, tag, catcher.at)
  const atTag = framing(play, tag, shotAt('action', tag, timing, events, play), 16 / 9, events, { ball })
  assert.ok(before.position.y < -2.5 && before.position.z > 1.8)
  assert.ok(atTag.position.y > before.position.y + 4)
  assert.ok(ball.distanceTo(ballAt(play.ball, tag)) > 0.1)
})

function checkTags(title, matches, check) {
  checkPlays(title, (play) => play.catches.some(matches), (play) => {
    const { events, timing } = review(play)
    for (const [j, caught] of play.catches.entries()) {
      if (!matches(caught, j, play.catches)) continue
      const event = events[j]
      assert.equal(event.actor.id, caught.id)
      assert.deepEqual(event.tags, caught.tags)
      for (const recorded of caught.tags) {
        assert.ok(play.pitch.before.bases.includes(recorded.runner))
        const tag = checkTag(play, event, recorded.runner, recorded)
        const shot = shotAt('broadcast', tag, timing, events, play)
        assert.deepEqual({ mode: shot.mode, index: shot.index }, { mode: 'broadcast-base', index: j })
        check({ play, events, timing, event, tag, j })
      }
    }
  })
}

checkTags('a tag between bases leaves the following throw to first intact',
  (c, j, catches) => c.tags?.length && c.throwAt != null && catches[j + 1]?.base === 1,
  ({ play, events, timing, event, tag, j }) => {
    assert.ok(tag < event.throwAt)
    assert.equal(fieldingAt(play, events, event.throwAt, timing.contact), null)
    assert.equal(events[j + 1].base, 1)
  })

checkTags('the catcher tags a runner between third and home after a relay',
  (c, j) => j >= 2 && (c.id & 127) === 2 && c.tags?.length,
  ({ event }) => assert.equal(event.actor.id & 127, 2))

checkPlays('a rundown tags the runner on the first baseman’s second catch only',
  ({ catches }) => catches.length === 4 && catches[1].base === 1 && catches[1].id === catches[3].id &&
    catches[3].tags.length,
  (play) => {
    const { events, timing } = review(play)
    assert.equal(events[1].actor, events[3].actor)
    assert.equal(events[1].base, 1)
    assert.deepEqual(events.map((e) => e.tags.length), [0, 0, 0, 1])
    const tag = checkTag(play, events[3], play.pitch.before.bases[0])
    assert.deepEqual(shotAt('broadcast', tag, timing, events, play), { mode: 'broadcast-base', index: 3 })
    assert.deepEqual(shotAt('broadcast', events[1].at, timing, events, play), { mode: 'broadcast-base', index: 1 })
  })

checkPlays('a safe pickoff has its own clock and leaves the next pitch intact',
  (p) => p.pitch.call === 'Pickoff' && p.pitch.before.bases[0] != null &&
    p.pitch.after.bases[0] === p.pitch.before.bases[0],
  (play, plays, i) => {
    if (i > 0) assert.deepEqual(play.pitch.before, plays[i - 1].pitch.after)
    assert.deepEqual(play.pitch.after, play.pitch.before)
    assert.deepEqual(plays[i + 1].pitch.before, play.pitch.after)
    const previous = plays.slice(0, i).findLast((p) => p.index != null)
    const next = plays.slice(i + 1).find((p) => p.index != null)
    if (previous) assert.equal(next.index, previous.index + 1)
    assert.equal(play.pitch.beforePitch, next.index)
    assert.equal(play.index, null)
    assert.equal(play.speed, null)
    const { events, cues, batting } = review(play)
    assert.ok(!batting)
    assert.ok(play.deliveryStart < -2.4)
    // The picture starts with the sign, before the set that the recording starts with.
    assert.ok(cues[0].t < play.deliveryStart - 1)
    assert.deepEqual(cues.map((c) => c.name), ['Setup', 'Step', 'Throw', 'Catch', 'Tag'])
    const release = play.ball[0][0]
    assert.equal(cues[2].t, release)
    const shot = shotAt('broadcast', release, null, events, play)
    assert.equal(runnerInset(play, release, shot, 27.432, 1280, 580), null)
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const pose = playerPose(play, pitcher, release, events[0].at, events)
    assert.ok(pose.arms[1 - pose.gloveArm].hand.distanceTo(ballAt(play.ball, release)) < 0.001)
    checkTag(play, events[0], play.pitch.before.bases[0])
  })

test('a pickoff receiver can tag a returning runner without a catcher exchange', () => {
  // Older reels can have a tag with no pitch metadata.
  const play = {
    duration: 1.5, bat: [], batter: 1,
    actors: [
      { id: 1, track: [[0, [1, 0, 0]]] },
      { id: 2, track: [[0, [17, 22, 0]], [1.2, [19, 19.8, 0]]] },
      { id: 131, fielding: true, track: [[0, [19.4, 19.4, 0]]] },
    ],
    ball: [[0, [0, 18, 1.8], [30, 2, 0]], [0.6, [19.1, 19.4, 1.2], [30, 2, -3]]],
    catches: [{ id: 131, at: 0.6, caughtInAir: true, tags: [{ at: 1.2, runner: 2 }] }],
  }
  const { events, timing } = review(play)
  const tag = checkTag(play, events[0], 2)
  assert.deepEqual(shotAt('broadcast', tag, timing, events, play), { mode: 'broadcast-base', index: 0 })
})

test('First step follows the final fair ruling and skips caught and uncaught fouls', () => {
  for (const [call, fair] of [['Foul', false], ['InPlay', true], ['InPlay', false]]) {
    for (const { play } of matching(call + ' fair=' + fair,
      (p) => p.pitch.call === call && p.pitch.fair === fair)) {
      const { cues, events } = review(play)
      assert.equal(cues.some((c) => c.name === 'First step'), fair)
      if (!fair && call === 'InPlay') assert.ok(events[0].caughtInAir)
    }
  }
})

// The pitch dies on the ground at least half a metre short of the catcher. A low
// catch also ends near the ground, but at the catcher's own spot.
function inTheDirt(play) {
  const [, [, y, z]] = play.ball.at(-1)
  const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
  // A throw to second that got away also ends on the ground, in the outfield.
  return z < 0.04 && y < 5 && y > poseAt(catcher.track, play.ball.at(-1)[0]).position.y + 0.5
}

test('a pitch ending in the dirt has no invented catch, even on strike three', () => {
  for (const call of ['Ball', 'SwingingStrike']) {
    for (const { play } of matching(call + ' in the dirt',
      // One that gets away from the catcher he runs after and picks up (loose-pitch.test.js).
      (p) => p.pitch.call === call && inTheDirt(p) && !p.pitch.loose &&
        (call === 'Ball' || p.pitch.before.strikes === 2))) {
      if (call === 'SwingingStrike')
        assert.equal(play.pitch.after.outs, play.pitch.before.outs + 1)
      assert.deepEqual(play.catches, [])
      assert.deepEqual(review(play).events, [])
    }
  }
})

checkPlays('a body hit on a swing ends at the batter even with a receive marker',
  (p) => p.pitch.call === 'SwingingStrike' && p.catches[0]?.receive,
  (recorded) => {
    const play = bodyHit(recorded)
    const { ballEnd, events, cues } = review(play)
    const depth = play.actors.find((a) => a.id === play.batter).track[0][1][1]
    assert.equal(ballEnd, play.ball.find(([, p]) => p[1] <= depth)[0])
    assert.deepEqual(events, [])
    assert.deepEqual(cues.slice(-2).map((c) => c.name), ['Swing', 'Hit batter'])
  })

checkPlays('body contact ends the visible play even with recorded catches, a throw and a tag',
  (p) => steal(p) && p.pitch.call === 'SwingingStrike',
  (recorded) => {
    const play = bodyHit(recorded)
    const { ballEnd, fieldEnd, events, cues, timing } = review(play)
    assert.equal(play.catches.length, 2)
    assert.ok(play.catches[0].throwAt < play.catches[1].at)
    assert.equal(play.catches[1].tags[0].runner, play.pitch.before.bases[0])
    assert.ok(ballEnd > 0 && ballEnd <= play.catches[0].at)
    assert.equal(fieldEnd, ballEnd)
    assert.deepEqual(events, [])
    assert.equal(fieldingAt(play, events, (play.catches[0].at + play.catches[0].throwAt) / 2, ballEnd), null)
    assert.deepEqual(cues.slice(-2).map((c) => c.name), ['Swing', 'Hit batter'])
    assert.equal(shotAt('broadcast', play.duration, timing, events, play).mode, 'broadcast-pitch')
  })

test('scoreboard keeps recorded snapshots but flags a dead-ball conflict instead of crediting a steal', () => {
  for (const result of ['caught stealing second', 'stole second']) {
    for (const { play: recorded, clips, i: index } of matching(result + ' on a strikeout',
      (p) => steal(p) && p.pitch.before.strikes === 2 && p.pitch.call === 'SwingingStrike' &&
        (p.pitch.after.bases[1] === p.pitch.before.bases[0]) === (result === 'stole second'))) {
      assert.ok(recorded.summary.endsWith(result))
      const play = bodyHit(recorded)
      const plays = clips.with(index, play)
      assert.ok(play.catches[0].throwAt)
      assert.deepEqual(review(play).events, [])

      const box = fakeBoard()
      const show = scoreboard(plays, box.board, undefined, undefined, { strip: box.strip })
      for (const [i, current] of plays.entries()) {
        for (const done of [false, true]) {
          const state = done ? current.pitch.after : current.pitch.before
          const { top, inning, score, balls, strikes, outs, bases } = state
          show(i, done)
          assert.equal(box.text('.bug-sr-score'), `${top ? '▲' : '▼'} ${inning}    Away ${score[0]}    Home ${score[1]}`)
          assert.equal(box.text('.score-count'), `${balls}-${strikes}`)
          assert.equal(box.outs(), Math.min(2, outs))
          assert.deepEqual(box.bases(), [0, 1, 2].map((j) => bases[j] != null))
          const last = done ? current : plays[i - 1]
          if (last === play) {
            assert.match(box.last(), /Strikeout .*Dead ball.*conflicts/)
            assert.doesNotMatch(box.last(), /stolen base|stole second|caught stealing/i)
          } else assert.equal(box.last(), 'Last  ·  ' + caption(last))
        }
      }
    }
  }
})

test('uncaught fouls stop the play even with a runner going or a recorded pickup', () => {
  const going = (p) => p.pitch.before.bases.some((id) => {
    if (id == null) return false
    const { track } = p.actors.find((a) => a.id === id)
    return poseAt(track, 0).position.distanceTo(poseAt(track, 2).position) > 10
  })
  let runners = 0
  let pickups = 0
  // Few fouls are picked up, so look for one by itself.
  const fouls = new Set([
    ...matching('uncaught foul', (p) => p.pitch.call === 'Foul'),
    ...matching('foul with a pickup', (p) => p.pitch.call === 'Foul' && p.catches.length),
  ].map(({ play }) => play))
  for (const play of fouls) {
    if (going(play)) runners++
    if (play.catches.length) pickups++
    assert.deepEqual(play.pitch.before.bases, play.pitch.after.bases)
    assert.deepEqual(review(play).events, [])
    assert.ok(review(play).timing)
  }
  assert.ok(runners, 'no runner going on a foul')
  assert.ok(pickups, 'no recorded pickup on a foul')
})

checkPlays('catchers shift over planted feet and set the mitt before release',
  (play) => play.catches[0]?.receive, (play) => {
    const { events } = review(play)
    const { actor, at } = events[0]
    const pose = (t) => playerPose(play, actor, t, at, events)
    const set = pose(-0.12)
    const offsets = []
    for (let t = -2.4; t < -0.2; t += 0.1) {
      const p = pose(t)
      offsets.push(p.pelvis.x)
      // The feet re-set while the pitcher gets ready, then stay planted.
      if (t < catcherQuiet) continue
      for (const [i, leg] of p.legs.entries())
        assert.ok(leg.ankle.distanceTo(set.legs[i].ankle) < 0.001)
    }
    const travel = Math.max(...offsets) - Math.min(...offsets)
    assert.ok(travel > 0.04 && travel < 0.09)
    assert.ok(set.pelvis.distanceTo(pose(0).pelvis) < 0.001)
    const pitch = ballAt(play.ball, at)
    const mitt = set.arms[set.gloveArm].hand
    if (Math.abs(pitch.x) > 0.12) assert.ok(mitt.x * Math.sign(pitch.x) > 0.04)
    // The target is inside the strike zone, below his chin.
    assert.ok(mitt.z > STRIKE_ZONE.bottom && mitt.z < STRIKE_ZONE.top)
    assert.ok(Math.abs(mitt.x) < STRIKE_ZONE.halfWidth)
    assert.ok(mitt.z < set.neck.z - 0.05)
    assert.deepEqual(pose(-0.12), set)
  })

checkPlays('catchers of the same build can crouch and load a throw differently', steal, (play) => {
  const { events } = review(play)
  const { actor, at, throwAt } = events[0]
  function style(playerId) {
    const player = { ...actor, playerId, physique: { build: 0.92, stature: 0.96 } }
    const event = { ...events[0], actor: player }
    const pose = (t) => playerPose(play, player, t, at, event)
    // Compare the settled stance, after his feet stop re-setting.
    const stance = pose(catcherQuiet)
    const load = pose(throwAt - 0.142)
    return {
      height: stance.pelvis.z,
      width: stance.legs[0].ankle.distanceTo(stance.legs[1].ankle),
      hand: load.arms[1 - load.gloveArm].hand.z - load.neck.z,
    }
  }
  // Hold the frame fixed so only the catching style changes.
  // Compare two who crouch with a man on, not one who stays on a knee.
  const crouching = (like) => {
    for (let id = like; id < like + 200; id += 20) if (!kneels({ playerId: id })) return id
    assert.fail('no crouching catcher found')
  }
  const tall = style(crouching(5))
  const deep = style(crouching(29))
  assert.ok(tall.height > deep.height + 0.03)
  assert.ok(tall.width < deep.width - 0.05)
  assert.ok(tall.hand > deep.hand + 0.02)
})
