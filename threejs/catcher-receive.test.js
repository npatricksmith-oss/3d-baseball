import test from 'node:test'
import assert from 'node:assert/strict'
import { Quaternion, Vector3 as V } from 'three'
import { segmentDistance, shoulderCap, solveArm } from './arms.js'
import { CATCHER, catcherDone, catcherStance, dirtBallAt, kneels, readPitch } from './catcher.js'
import { playerPose } from './defense.js'
import { lerp } from './motion.js'
import { profile } from './profiles.js'
import { wholeGame } from './pool-games.js'
import { review } from './review.js'
import { STRIKE_ZONE } from './strike-zone.js'
import { fieldingAt } from './tags.js'
import { ballAt } from './tracks.js'

// Every pitch of a whole game that the hitter does not touch.
const pitches = []
for (const play of wholeGame(26416).plays) {
  if (!play.pitch || play.pitch.call === 'Pickoff' || !play.ball?.length) continue
  const actor = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
  if (!actor) continue
  const { timing, events, ballEnd } = review(play)
  const event = events[0]
  const contact = timing?.contact ?? event?.at ?? Math.min(ballEnd, play.ball.at(-1)[0])
  const pose = (t) => {
    const fielding = fieldingAt(play, events, t, contact)
    return fielding?.actor === actor ? fielding.pose : playerPose(play, actor, t, contact, events)
  }
  const read = readPitch(play, event, contact)
  pitches.push({ play, actor, event, contact, pose, read, stance: catcherStance(play, actor),
    name: `pitch ${play.index}` })
}
const received = pitches.filter(({ event, read }) => event?.receive && !read.block)
const blocked = pitches.filter(({ read }) => read.block)
const some = (list, what) => {
  assert.ok(list.length, `no ${what} found`)
  return list
}
const bare = (pose) => pose.arms[1 - pose.gloveArm]
const mitt = (pose) => pose.arms[pose.gloveArm]
// +X in the replay is the catcher's right. Positive is toward his glove side.
const gloveSide = (pose) => (pose.gloveArm === 0 ? -1 : 1)
const deg = (a) => (a * 180) / Math.PI

test('he takes the stance the count, the bases and his own habit call for', () => {
  let crouchWithMenOn = 0
  const seats = { knee: [], primary: [], secondary: [] }
  for (const { play, actor, pose, stance, name } of pitches) {
    const { strikes, bases } = play.pitch.before
    const pressure = strikes === 2 || bases.some((id) => id != null)
    // Men on or two strikes bring everyone up, a knee catcher too.
    const expected = pressure ? 'secondary' : kneels(actor) ? 'knee' : 'primary'
    assert.equal(stance, expected, name)
    if (kneels(actor) && strikes < 2 && pressure) crouchWithMenOn++
    const set = pose(-0.1)
    const [left, right] = set.legs
    const { stature } = profile(actor)
    seats[stance].push(set.pelvis.z / stature)
    if (stance === 'knee') {
      const [down, up] = set.gloveArm === 0 ? [left, right] : [right, left]
      assert.ok(Math.abs(down.knee.z - CATCHER.kneeHeight) < 0.015, `${name}: glove knee ${down.knee.z}`)
      assert.ok(up.knee.z > 0.4, `${name}: other knee ${up.knee.z}`)
    } else {
      for (const leg of set.legs) assert.ok(leg.knee.z > 0.35, name)
    }
    if (stance === 'secondary') {
      assert.ok(right.ankle.x - left.ankle.x > 0.52, name)
      // The throwing foot is a little farther from the pitcher.
      const [glove, throwing] = set.gloveArm === 0 ? [left, right] : [right, left]
      assert.ok(glove.ankle.y - throwing.ankle.y > 0.06, name)
    }
  }
  some(seats.knee, 'one-knee stance')
  assert.ok(crouchWithMenOn, 'no knee catcher found with men on')
  assert.ok(Math.min(...some(seats.secondary, 'ready stance')) > Math.max(...seats.knee, ...seats.primary) + 0.01)
})

test('the bare hand is a fist behind him in every stance until he has stuck the catch', () => {
  const seen = new Set()
  for (const { event, pose, read, stance, name } of some(received, 'pitch received')) {
    seen.add(stance)
    const end = event.at + read.frameTime + CATCHER.stick
    for (let t = -1; t <= end; t += (end + 1) / 24) {
      const p = pose(t)
      const { hand, fist } = bare(p)
      assert.equal(fist, 1, `${name}: hand open at ${t}`)
      // Behind the shin and under the thigh, nowhere near the mitt.
      const leg = p.legs[1 - p.gloveArm]
      assert.ok(hand.y < leg.ankle.y && hand.y < leg.knee.y - 0.05, `${name}: hand in front at ${t}`)
      // Rising or lunging for a wide one, his arm runs out and lifts the hand.
      const top = t < 0 ? leg.knee.z - 0.05 : Math.max(leg.knee.z, leg.hip.z) + 0.02
      assert.ok(hand.z < top, `${name}: hand too high at ${t}`)
      assert.ok(hand.distanceTo(mitt(p).hand) > 0.35, `${name}: hand at the mitt at ${t}`)
    }
  }
  assert.equal(seen.size, 3, `only ${[...seen]}`)
})

test('on a steal the bare hand comes smoothly from behind him to the mitt before the catch', () => {
  for (const { actor, event, pose, name } of some(pitches.filter(({ read }) => read.thrown), 'steal')) {
    // The arm as it is drawn, at its true length.
    const drawn = (t) => {
      const p = pose(t)
      solveArm(bare(p), shoulderCap(p, bare(p)), p.gloveArm ? -1 : 1, profile(actor).stature, null)
      return { arm: bare(p), legs: p.legs, gap: bare(p).hand.distanceTo(mitt(p).hand) }
    }
    const start = event.at + CATCHER.stealReach[0]
    assert.ok(drawn(start).gap > 0.35, `${name}: hand already at the mitt`)
    assert.ok(drawn(event.at).gap < 0.25, `${name}: hand ${drawn(event.at).gap.toFixed(2)} m from the mitt at the catch`)
    let last = drawn(start)
    for (let t = start + 1 / 60; t < event.at; t += 1 / 60) {
      const now = drawn(t)
      for (const part of ['hand', 'elbow']) {
        const speed = 60 * now.arm[part].distanceTo(last.arm[part])
        assert.ok(speed < 9, `${name}: ${part} moves ${speed.toFixed(1)} m/s at ${(t - event.at).toFixed(2)}`)
      }
      const { shoulder, elbow, hand } = now.arm
      for (const { hip, knee, ankle } of now.legs)
        for (const [a, b] of [[hip, knee], [knee, ankle]])
          for (const [c, d] of [[shoulder.clone().lerp(elbow, 0.4), elbow], [elbow, hand]])
            assert.ok(segmentDistance(c, d, a, b) > 0.07, `${name}: arm through a leg at ${(t - event.at).toFixed(2)}`)
      last = now
    }
  }
})

test('the mitt arm stays bent, with the elbow outside the mitt and never above it by much', () => {
  for (const { actor, event, pose, read, name } of some(received, 'pitch received')) {
    const p = pose(event.at)
    const arm = mitt(p)
    solveArm(arm, shoulderCap(p, arm), gloveSide(p) < 0 ? 1 : -1, profile(actor).stature, p.glove)
    const bend = deg(arm.shoulder.clone().sub(arm.elbow).angleTo(arm.wrist.clone().sub(arm.elbow)))
    assert.ok(bend > 45 && bend < 145, `${name}: elbow ${bend.toFixed(0)} deg`)
    // Palm up, the elbow is behind the mitt instead.
    if (read.palmUp) assert.ok(arm.wrist.y > arm.elbow.y + 0.03, `${name}: elbow not behind the mitt`)
    else assert.ok((arm.elbow.x - arm.wrist.x) * gloveSide(p) > 0.03, `${name}: elbow jammed inside`)
    if (event.point.z > 0.65) assert.ok(arm.elbow.z < arm.wrist.z + 0.06, `${name}: elbow above the mitt`)
    // Out in front of the chest.
    if (event.point.z > 0.4) assert.ok(arm.hand.y > p.neck.y + 0.15, name)
  }
})

test('the mitt relaxes after release, then meets the recorded ball exactly', () => {
  for (const { event, pose, name } of some(received, 'pitch received')) {
    const drop = mitt(pose(0)).hand.z - mitt(pose(CATCHER.dropTime)).hand.z
    assert.ok(drop > 0.0254 && drop < 0.0762, `${name}: drops ${drop}`)
    assert.ok(mitt(pose(event.at)).hand.distanceTo(event.point) < 0.002, name)
  }
})

test('he sways to a pitch near the plate and steps to one well off it', () => {
  let steps = 0
  let sways = 0
  for (const { event, pose, read, name } of some(received, 'pitch received')) {
    const before = pose(0)
    const after = pose(event.at)
    const moved = after.legs.map((leg, i) => leg.ankle.x - before.legs[i].ankle.x)
    if (Math.abs(read.plate.x) - STRIKE_ZONE.halfWidth <= CATCHER.stepOutside) {
      // A shoe can rock on its toes. It never leaves its place.
      assert.ok(Math.max(...moved.map(Math.abs)) < 0.01, `${name}: feet move`)
      if (Math.abs(event.point.x) > 0.1) {
        assert.ok((after.pelvis.x - before.pelvis.x) * Math.sign(event.point.x) > 0.02, `${name}: no sway`)
        sways++
      }
    } else {
      const side = Math.sign(read.plate.x)
      const near = side > 0 ? 1 : 0
      assert.ok(moved[near] * side >= CATCHER.step[0] - 0.002 && moved[near] * side < 0.36, `${name}: ${moved}`)
      // It can roll a little as the leg stretches.
      assert.ok(Math.abs(moved[1 - near]) < 0.035, `${name}: far foot moves`)
      steps++
    }
  }
  assert.ok(steps && sways, `${steps} steps, ${sways} sways`)
})

test('his bare arm goes around his legs, never through them', () => {
  for (const { play, actor, event, pose, name } of some(received, 'pitch received')) {
    for (let t = 0; t <= catcherDone(play, event); t += 0.05) {
      const p = pose(t)
      // The arm as it is drawn, at its true length.
      const arm = bare(p)
      solveArm(arm, shoulderCap(p, arm), p.gloveArm ? -1 : 1, profile(actor).stature, null)
      const { shoulder, elbow, hand } = arm
      for (const { hip, knee, ankle } of p.legs)
        for (const [a, b] of [[hip, knee], [knee, ankle]])
          for (const [c, d] of [[shoulder.clone().lerp(elbow, 0.4), elbow], [elbow, hand]]) {
            const gap = segmentDistance(c, d, a, b)
            assert.ok(gap > 0.07, `${name}: arm ${gap.toFixed(3)} m from the middle of a leg at ${t.toFixed(2)}`)
          }
    }
  }
})

test('he frames only borderline pitches, a short way toward the zone', () => {
  const middle = new V(0, 0, STRIKE_ZONE.bottom + STRIKE_ZONE.height / 2)
  let framed = 0
  for (const { event, pose, read, name } of some(received, 'pitch received')) {
    const from = mitt(pose(event.at)).hand
    const to = mitt(pose(event.at + read.frameTime)).hand
    const shift = to.clone().sub(from)
    // Only a low pitch travels farther, and that is straight up.
    const most = Math.hypot(CATCHER.frameShift, lerp(CATCHER.frameShift, CATCHER.lowShift, read.lift ?? 0))
    assert.ok(Math.abs(shift.x) <= CATCHER.frameShift + 0.002 && shift.length() <= most + 0.002, `${name}: pulls ${shift.length()}`)
    const { x, z } = read.plate
    const off = Math.max(Math.abs(x) - STRIKE_ZONE.halfWidth, STRIKE_ZONE.bottom - z, z - STRIKE_ZONE.top)
    if (off > CATCHER.frameOutside[1] || off < -CATCHER.frameInside[0])
      assert.ok(shift.length() < 0.002, `${name}: frames a pitch nobody would argue about`)
    if (off > 0 && off < 0.08) {
      framed++
      const flat = (p) => Math.hypot(p.x, p.z - middle.z)
      assert.ok(flat(to) < flat(from) - 0.005, `${name}: not toward the zone`)
    }
    // A high pitch never drifts up.
    if (z > STRIKE_ZONE.top) assert.ok(shift.z < 0.002, name)
  }
  assert.ok(framed, 'no borderline pitch found')
})

// Up to 10 cm (4 in) under the zone and over the plate: worth framing.
const lowStrikes = received.filter(({ read }) => read.low > 0 && read.low < 0.1 && read.wide < 0 && !read.palmUp)

test('he gets under a low pitch early and carries it up where it can be seen', () => {
  for (const { event, pose, read, name } of some(lowStrikes, 'pitch just under the zone')) {
    const height = (t) => mitt(pose(t)).hand.z
    // Under the ball in good time, then up all the way through the catch.
    let last = height(event.at - CATCHER.underTime)
    assert.ok(last < event.point.z - 0.07, `${name}: only ${(event.point.z - last).toFixed(3)} m under it`)
    for (let t = event.at - CATCHER.underTime + 0.01; t < event.at + read.frameTime; t += 0.01) {
      assert.ok(height(t) > last - 0.001, `${name}: mitt dips at ${(t - event.at).toFixed(2)}`)
      last = height(t)
    }
    const rise = height(event.at + read.frameTime) - event.point.z
    assert.ok(rise > 0.07, `${name}: lifts it ${rise.toFixed(3)} m`)
    assert.ok(height(event.at + read.frameTime) < STRIKE_ZONE.bottom + 0.05, `${name}: lifts it too far`)
  }
})

test('he turns the mitt over only for a very low ball that missed badly', () => {
  let over = 0
  for (const { actor, event, pose, read, name } of some(received, 'pitch received')) {
    const p = pose(event.at)
    const arm = mitt(p)
    solveArm(arm, shoulderCap(p, arm), p.gloveArm ? 1 : -1, profile(actor).stature, p.glove)
    const { frame } = p.glove
    const palm = new V(-1, 0, 0).transformDirection(frame)
    const fingers = new V(0, 0, 1).transformDirection(frame)
    const missed = Math.hypot(Math.max(0, read.wide), Math.max(0, read.low))
    if (event.point.z < CATCHER.palmUpHeight && read.low > 0 && missed > CATCHER.palmUpMiss) {
      over++
      assert.ok(palm.z > 0.4 && palm.y > 0.4, `${name}: palm ${palm.toArray()}`)
      assert.ok(fingers.z < -0.2, `${name}: fingers ${fingers.toArray()}`)
      // A wrist only bends so far to the side.
      const forearm = arm.wrist.clone().sub(arm.elbow).normalize()
      const sideways = deg(Math.asin(Math.abs(forearm.dot(new V(0, 1, 0).transformDirection(frame)))))
      assert.ok(sideways < 40, `${name}: wrist bent ${sideways.toFixed(0)} deg sideways`)
      assert.ok(read.frame.length() < 1e-6, `${name}: frames a sure ball`)
    } else assert.ok(palm.z < 0.2 && fingers.z > -0.4, `${name}: turned over for no reason`)
  }
  assert.ok(over, 'no very low ball found')
})

test('the mitt never flips over between two frames', () => {
  for (const { play, actor, event, pose, name } of some(received, 'pitch received')) {
    let previous
    for (let t = 0; t <= catcherDone(play, event); t += 1 / 60) {
      const p = pose(t)
      const arm = mitt(p)
      solveArm(arm, shoulderCap(p, arm), p.gloveArm ? 1 : -1, profile(actor).stature, p.glove)
      const turn = new Quaternion().setFromRotationMatrix(p.glove.frame)
      if (previous) assert.ok(deg(turn.angleTo(previous)) < 45, `${name}: turns ${deg(turn.angleTo(previous)).toFixed(0)} deg at ${t.toFixed(2)}`)
      previous = turn
    }
  }
})

test('he sticks the catch: mitt, head and shoulders hold dead still', () => {
  assert.ok(CATCHER.stick >= 0.25 && CATCHER.stick <= 0.4)
  for (const { play, event, pose, read, name } of some(received, 'pitch received')) {
    const from = event.at + read.frameTime
    const set = pose(from)
    for (let t = from; t <= from + CATCHER.stick; t += 0.03) {
      const p = pose(t)
      assert.ok(mitt(p).hand.distanceTo(mitt(set).hand) < 0.0005, `${name}: mitt moves`)
      assert.ok(p.neck.distanceTo(set.neck) < 0.0005, `${name}: shoulders move`)
      assert.ok(Math.abs(p.head - set.head) + Math.abs(p.look - set.look) < 0.002, `${name}: head moves`)
      for (const k of ['roll', 'hinge', 'deviation'])
        assert.ok(Math.abs(p.glove[k] - set.glove[k]) < 0.002, `${name}: wrist ${k} moves`)
    }
    // Then the bare hand comes to the ball, and the picture waits for it.
    const done = pose(catcherDone(play, event))
    assert.ok(bare(done).hand.distanceTo(mitt(done).hand) < 0.12, `${name}: hand never reaches the ball`)
  }
})

test('he blocks a ball in the dirt on his knees with the mitt closing the gap', () => {
  for (const { play, event, contact, pose, read, name } of some(blocked, 'pitch in the dirt')) {
    const p = pose(read.at)
    const hand = mitt(p).hand
    // One who slides across to it comes down on one knee, with the other leg still out behind him.
    const [low, other] = p.legs.map((leg) => leg.knee.z).sort((m, n) => m - n)
    assert.ok(low < 0.15 && other < (read.slides ? 0.35 : 0.15), `${name}: knees ${low} and ${other}`)
    assert.ok(hand.z < 0.2, `${name}: mitt ${hand.z}`)
    assert.ok(bare(p).hand.y < hand.y - 0.05 && bare(p).fist === 1, `${name}: bare hand in front`)
    assert.ok(p.look < -0.5, `${name}: chin up`)
    const spine = p.neck.clone().sub(p.pelvis)
    assert.ok(Math.atan2(spine.y, spine.z) > 0.6, `${name}: chest up`)
    if (!read.landed) continue
    // The ball reaches him, then dies in front of him.
    let previous = dirtBallAt(play, event, contact, read.bounce.at)
    for (let t = read.bounce.at; t <= catcherDone(play, event); t += 1 / 120) {
      const ball = dirtBallAt(play, event, contact, t)
      assert.ok(ball.distanceTo(previous) < 0.35, `${name}: ball jumps`)
      assert.ok(ball.z > 0.03, `${name}: ball under the dirt`)
      previous = ball
    }
    assert.ok(previous.y > p.pelvis.y + 0.3 && previous.length() < 2, `${name}: ends at ${previous.toArray()}`)
  }
  some(blocked.filter(({ read }) => read.landed), 'ball that bounces')
})

test('nothing on him snaps from the sign to the held catch', () => {
  for (const { play, event, pose, name } of some([...received, ...blocked], 'pitch taken')) {
    const end = catcherDone(play, event)
    let previous = pose(-1)
    for (let t = -1; t <= end; t += 1 / 60) {
      const p = pose(t)
      const parts = (q) => [q.neck, q.pelvis, ...q.arms.flatMap((a) => [a.hand, a.elbow]), ...q.legs.flatMap((l) => [l.knee, l.ankle])]
      const was = parts(previous)
      parts(p).forEach((v, i) => assert.ok(v.distanceTo(was[i]) < 0.2, `${name}: part ${i} jumps ${v.distanceTo(was[i]).toFixed(2)} m at ${t.toFixed(2)}`))
      previous = p
    }
  }
})

// The game makes no foul tips yet (#353), so give a missed swing the touch of a bat.
test('a foul tip into the mitt is caught like any other pitch', () => {
  const missed = received.filter(({ play }) => play.pitch.call === 'SwingingStrike')
  for (const { play, actor, event, read, pose, name } of some(missed, 'missed swing')) {
    // A recording holds the ball twice at the moment it meets the bat.
    const contact = Math.min(play.pitch.swing[1], event.at - 0.01)
    const at = ballAt(play.ball, contact)
    const touch = [contact, at.toArray(), at.clone().sub(ballAt(play.ball, contact - 0.002)).divideScalar(0.002).toArray()]
    const ball = [...play.ball.filter(([t]) => t < contact), touch, touch, ...play.ball.filter(([t]) => t > contact)]
    const tip = { ...play, ball, pitch: { ...play.pitch, call: 'FoulTip', contact } }
    const { timing, events } = review(tip)
    // The camera, the hitter and the runners do not go after a hit ball.
    assert.equal(timing, null, name)
    assert.ok(events[0]?.receive, `nobody catches it: ${name}`)
    assert.ok(readPitch(tip, events[0], events[0].at).point.distanceTo(read.point) < 1e-9, name)
    for (const t of [event.at - 0.1, event.at, event.at + 0.2]) {
      const now = playerPose(tip, actor, t, events[0].at, events)
      const gap = mitt(now).hand.distanceTo(mitt(pose(t)).hand)
      assert.ok(gap < 0.01, `his mitt is ${gap.toFixed(2)} m off at ${t.toFixed(2)} s: ${name}`)
    }
  }
})
