import { matching, reels, relays, scoringDoubles } from './movement-fixtures.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Line3, Vector3 } from 'three'
import { profile } from './profiles.js'
import { cleatRise } from './cleat.js'
import { bagOffset, fitToBase } from './motion.js'
import { fieldingWindow, playerPose } from './defense.js'
import { swingTiming, swingPose } from './swing.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const { park, plays } = JSON.parse(readFileSync('public/replay.json'))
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
          [play.ball[0][0], [x, ...play.ball[0][1].slice(1)], play.ball[0][2]],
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
    if (!event.diving && !throwAt && height < 0.4)
      assert.ok(
        pose(actor, at + 0.01).arms[field.gloveArm].hand.distanceTo(
          ballAt(play.ball, at + 0.01),
        ) < 0.25,
      )
  })
}

test('a close pickup stays in front of the chest and the free hand covers the web', () => {
  for (const play of plays) {
    const { contact } = swingTiming(play)
    const event = fieldingWindow(play, contact)
    if (event.diving || event.riseAt) continue
    const p = playerPose(play, event.actor, event.at, contact, event)
    const mitt = p.arms[p.gloveArm].hand
    const other = p.arms[1 - p.gloveArm]
    const front = new Vector3(-Math.cos(p.head), Math.sin(p.head), 0)
    const depth = mitt.clone().sub(p.neck).dot(front)
    if (event.height < 0.3) {
      assert.ok(depth > 0.05)
      assert.ok(other.hand.distanceTo(mitt) < 0.18)
      assert.ok(other.open > 0.8)
    } else {
      assert.ok(depth > 0.29)
    }
  }
})

test('the outfielder loads, plants and opens his fingers through the return', () => {
  for (const play of matching(plays, 'an outfield return', (p) => {
    const e = review(p).events[0]
    return e?.throwAt && (e.actor.id & 127) >= 7
  })) {
    const { contact } = swingTiming(play)
    const event = fieldingWindow(play, contact)
    const at = (dt) => playerPose(play, event.actor, event.throwAt + dt, contact, event)
    assert.ok(at(-0.17).pelvis.z < at(0).pelvis.z - 0.04)
    const g = at(0).gloveArm
    assert.ok(at(-0.08).arms[1 - g].open < 0.1)
    assert.ok(at(0.08).arms[1 - g].open > 0.9)
    assert.ok(at(0.18).legs[1 - g].ankle.z > 0.37)
    assert.ok(at(0).legs[g].ankle.distanceTo(at(0.065).legs[g].ankle) < 0.01)
  }
})

test('arms keep their length and clear the face through the catch and transfer', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const e of events) {
      const { stature } = profile(e.actor)
      const end = Math.min(play.duration, (e.throwAt ?? e.at) + 0.36)
      let prev
      for (let t = e.at - 0.4; t < end; t += 1 / 120) {
        const s = playerPose(play, e.actor, t, timing.contact, events, park.base)
        const head = s.neck.clone().addScaledVector(s.neck.clone().sub(s.pelvis).normalize(), 0.106)
        head.z += 0.094
        for (const [j, { shoulder, elbow, hand }] of s.arms.entries()) {
          for (const end of [shoulder, hand]) {
            const length = elbow.distanceTo(end) / stature
            assert.ok(length > 0.32 && length < 0.38)
          }
          const near = new Line3(elbow, hand).closestPointToPoint(head, true, new Vector3())
          assert.ok(near.distanceTo(head) > 0.19)
          if (prev) assert.ok(elbow.distanceTo(prev.arms[j].elbow) < 22 / 120)
        }
        prev = s
      }
    }
  }
})

test('a waist-high feed stays underhand through release', () => {
  // Two rounded samples from seed 9, play 28. The double-play feed
  // leaves the second baseman's hand only 0.38 s after the pickup.
  const at = 2.325
  const throwAt = 2.709
  const actor = {
    id: 388,
    fielding: true,
    throwingSide: 1,
    track: [
      [at, [7.385, 35.261, 0]],
      [throwAt, [5.441, 34.119, 0]],
    ],
  }
  const ball = [
    [at, [7.2, 35.439, 0.037], [3.24, 0, 0]],
    [throwAt, [5.608, 34.621, 0.95], [0, 8.9, 0]],
  ]
  const event = {
    actor,
    at,
    throwAt,
    height: ball[0][1][2],
    point: ballAt(ball, at),
    facing: new Vector3(-0.185, 0.178, 0),
    target: new Vector3(-0.394, 0.297, 0.092),
  }
  const hand = (dt) => playerPose({ ball }, actor, throwAt + dt, 0.409, event).arms[1].hand
  assert.ok(hand(-0.09).z < 1.2)
  assert.ok(hand(0).distanceTo(ballAt(ball, throwAt)) < 1e-6)
  assert.ok(hand(0.1).z > 1.2)
})

test('a covering defender plants beside the bag and leaves the lane clear', () => {
  const covers = []
  for (const play of [...plays, ...scoringDoubles()]) {
    const { events } = review(play)
    for (const actor of play.actors.filter((a) => a.fielding && (a.id & 127) >= 2 &&
      (a.id & 127) <= 6 && !events.some((e) => e.actor.id === a.id))) {
      const bag = new Vector3(...actor.track.at(-1)[1])
      const d = park.base / Math.SQRT2
      if (![new Vector3(), new Vector3(d, d), new Vector3(-d, d), new Vector3(0, 2 * d)]
        .some((b) => b.distanceTo(bag) < 0.45)) continue
      const outside = actor.track.findLast(([, p]) => new Vector3(...p).distanceTo(bag) > 1)
      if (!outside) continue
      for (const runner of play.actors.filter((a) => !a.fielding)) {
        const touch = runner.track.find(([t, p]) => t > Math.max(1, outside[0]) &&
          new Vector3(...p).distanceTo(bag) < 0.22)
        if (touch) covers.push({ play, actor, runner, time: touch[0] })
      }
    }
  }
  assert.ok(covers.length, 'no defender covering a shared bag')
  for (const { play, actor, runner, time } of covers) {
    const { timing, events } = review(play)
    const pose = (a, t) => playerPose(play, a, t, timing.contact, events, park.base)
    const set = pose(actor, time)
    let prev
    for (let t = 1; t < time + 0.24; t += 1 / 120) {
      const p = pose(actor, t)
      for (const [i, { ankle }] of p.legs.entries()) {
        if (prev && ankle.z === 0.092 && prev.legs[i].ankle.z === 0.092)
          assert.ok(ankle.distanceTo(prev.legs[i].ankle) < 1e-8)
      }
      if (t > time - 0.24) {
        const b = runner.id === play.batter ? swingPose(play, runner, t, timing, park.base) : pose(runner, t)
        for (const key of ['neck', 'pelvis']) {
          const world = b[key].clone()
          world.x *= b.mirror
          assert.ok(world.distanceTo(p[key]) > 0.48)
        }
      }
      prev = p
    }
    assert.deepEqual(pose(actor, time), set)
  }
})

test('the eyes follow a pickup through the jump to the first held ball sample', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const e of events) {
      const pose = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
      if (e.heldAt && e.height < 0.3) {
        assert.ok(pose(e.heldAt).look < -0.4)
        assert.ok(pose(e.at + 0.35).look > -0.15)
      }
      const end = Math.min(play.duration, (e.throwAt ?? e.at) + 0.4)
      let prev = pose(e.at - 0.86)
      for (let t = e.at - 0.86; t < end; t += 1 / 120) {
        const p = pose(t)
        assert.ok(Math.abs(p.look - prev.look) < 8 / 120)
        assert.ok(Math.cos(p.head - prev.head) > Math.cos(13 / 120))
        prev = p
      }
    }
  }
})

test('the glove-side leg strides out while the other stays on first', () => {
  let steps = 0
  for (const play of matching(reels(97, 108, 11), 'a long stretch at first', (p) => {
    const e = review(p).events.at(-1)
    return e?.base === 1 && !e.reachOnly && e.stretchDistance > 1.7
  })) {
    const { timing, events } = review(play)
    const e = events.at(-1)
    const { stature } = profile(e.actor)
    const pose = (dt) => {
      const s = playerPose(play, e.actor, e.at + dt, timing.contact, events, park.base)
      for (const l of s.legs) fitToBase(l, park.base)
      return s
    }
    const s = pose(0)
    const g = s.gloveArm
    const anchor = s.legs[1 - g].ankle
    // Rolling onto the toe or banking the shoe can raise the ankle
    // without moving the print. Measure the stud against the rounded top.
    const gap = cleatRise(s.legs[1 - g], bagOffset(anchor, park.base))
    assert.ok(gap <= 1e-6 && gap >= -0.001, `gap at first ${gap} m`)
    if (!s.legs[1 - g].bank && !s.legs[1 - g].heel) assert.ok(Math.abs(anchor.z - 0.182) < 1e-6)
    assert.ok(anchor.clone().setZ(0).distanceTo(e.bag) < 0.16)
    assert.ok(pose(-0.19).legs[g].ankle.z > 0.22)
    assert.ok(s.legs[g].ankle.distanceTo(anchor) > 1)
    assert.ok(s.legs[g].ankle.z < 0.093)
    const stepsOff = e.throwAt == null && !e.tags.length && !e.diving && e.height <= 1.8 &&
      poseAt(e.actor.track, e.at).position.distanceTo(e.bag) < 0.45 &&
      poseAt(e.actor.track, e.at + 0.6).position.distanceTo(e.bag) < 0.9
    if (stepsOff) steps++
    const toward = e.facing.clone().setZ(0).normalize()
    for (let i = -29; i <= (stepsOff ? 66 : 36); i++) {
      const f = pose(i / 120)
      const held = f.legs[1 - g]
      assert.ok(f.neck.distanceTo(f.pelvis) < 0.6 * stature)
      for (const l of f.legs) assert.ok(l.ankle.distanceTo(l.hip) < 1.015 * stature)
      if (stepsOff && i >= 0) {
        assert.ok(f.legs[g].print.distanceTo(s.legs[g].print) < 1e-8)
        assert.ok(f.pelvis.clone().sub(s.pelvis).dot(toward) >= -0.001)
        if (i === 32) assert.ok(held.ankle.z > 0.23)
        if (i >= 60) {
          assert.ok(held.ankle.clone().sub(e.bag).dot(toward) > 0.8)
          assert.ok(held.ankle.z < 0.1)
          assert.ok(f.pelvis.clone().sub(e.bag).dot(toward) > 0.9)
        }
        if (i > 9) continue
      }
      assert.ok(held.print.distanceTo(s.legs[1 - g].print) < 1e-8)
      const clearance = cleatRise(held, bagOffset(held.ankle, park.base))
      assert.ok(clearance <= 1e-6 && clearance >= -0.001)
      if (!held.heel && !held.bank && !s.legs[1 - g].heel && !s.legs[1 - g].bank)
        assert.ok(held.ankle.distanceTo(anchor) < 1e-8)
    }
    if (!stepsOff && !e.terminal) assert.ok(pose(0.18).legs[g].ankle.z > 0.22)
    assert.deepEqual(pose(0), s)
  }
  assert.ok(steps, 'no final stretches with room to step off first')
})

// A throw is driven from the ground. A fielder with time to set his
// feet sits back over the rear leg, then carries his hips toward the
// target and up onto the front leg as the ball comes out.
test('a set throw gathers over the back leg and drives onto the front', () => {
  let throws = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const e of events) {
      if (e.throwAt == null || e.bag || e.touches?.length || e.diving) continue
      const at = e.throwAt
      const [before, after] = [at - 0.1, at + 0.1].map((t) => poseAt(e.actor.track, t).position)
      // Not a throw on the run, and not an underhand flip.
      if (before.distanceTo(after) / 0.2 > 0.75 || ballAt(play.ball, at).z < 1.25) continue
      throws++
      const pose = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
      const toward = ballAt(play.ball, at + 0.12).sub(ballAt(play.ball, at + 0.02)).setZ(0).normalize()
      const gathered = pose(at - 0.23).pelvis
      const driven = pose(at - 0.02).pelvis
      const label = `play ${play.index} fielder ${e.actor.id}`
      assert.ok(driven.clone().sub(gathered).dot(toward) > 0.3, label + ' hips toward the target')
      assert.ok(driven.z - gathered.z > 0.08, label + ' hips up onto the front leg')
    }
  }
  assert.ok(throws, 'no set throws')
})

test('the relay changes support feet over second, then steps toward first', () => {
  for (const play of relays()) {
    const { timing, events } = review(play)
    const e = events.find((event) => event.base === 2 && event.throwAt)
    const pose = (u) => playerPose(
      play, e.actor, e.at + u * (e.throwAt - e.at), timing.contact, events, park.base,
    )
    const catchPose = pose(0)
    const g = catchPose.gloveArm
    const back = catchPose.legs[1 - g]
    fitToBase(back, park.base)
    assert.ok(Math.abs(back.ankle.z - 0.182) < 1e-6)
    assert.ok(pose(0.19).legs[g].ankle.z > 0.2)
    assert.ok(pose(0.46).legs[1 - g].ankle.z > 0.2)
    assert.ok(pose(0.73).legs[g].ankle.z > 0.2)
    assert.ok(pose(1.25).legs[1 - g].ankle.z > 0.3)
    let prev = pose(0)
    for (let i = 1; i <= 160; i++) {
      const s = pose(i / 120)
      const [a, b] = s.legs
      assert.ok(a.ankle.distanceTo(b.ankle) > 0.18)
      assert.ok(Math.min(a.ankle.z, b.ankle.z) < 0.093)
      for (const [j, leg] of s.legs.entries()) {
        const last = prev.legs[j]
        if (leg.ankle.z < 0.09200001 && last.ankle.z < 0.09200001)
          assert.ok(leg.ankle.distanceTo(last.ankle) < 1e-6)
      }
      prev = s
    }
  }
})

test('one cleat supports the pickup and flat soles hold through the turn', () => {
  for (const play of [...relays(), ...scoringDoubles(), ...matching(reels(108, 17), 'a low infield pickup and throw', (p) => {
    const e = review(p).events[0]
    return e?.throwAt && !e.diving && e.height < 0.3 && (e.actor.id & 127) <= 6
  })]) {
    const { timing, events } = review(play)
    const e = events[0]
    const pose = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
    const pickup = pose(e.at)
    assert.ok(pickup.legs.some((l) => l.ankle.z < 0.093))
    let prev = pose(e.at - 0.59)
    for (let t = e.at - 0.59; t <= e.throwAt + 0.4; t += 1 / 120) {
      const s = pose(t)
      assert.ok(s.legs[0].ankle.distanceTo(s.legs[1].ankle) > 0.18)
      for (const [i, { ankle }] of s.legs.entries()) {
        const last = prev.legs[i].ankle
        if (ankle.z === 0.092 && last.z === 0.092) assert.ok(ankle.distanceTo(last) < 1e-8)
      }
      prev = s
    }
    assert.deepEqual(pickup, pose(e.at))
  }
})
