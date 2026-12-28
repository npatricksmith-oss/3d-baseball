import { firstWith, gamesUntil, matching, reels, relays, scoringDoubles } from './movement-fixtures.js'
import { wholeGame, reel } from './pool-games.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { Line3, Vector3 } from 'three'
import { segmentDistance, shoulderCap, solveArm } from './arms.js'
import { soleHeight } from './legs.js'
import { profile } from './profiles.js'
import { cleatRise } from './cleat.js'
import { studShift } from './legs.js'
import { across, angle, bagOffset, fitToBase, forward, turn } from './motion.js'
import { fieldingWindow, playerPose } from './defense.js'
import { swingTiming, swingPose } from './swing.js'
import { softness } from './easy-throw.js'
import { review } from './review.js'
import { sideArm, slotOf } from './throw-arm.js'
import { ballAt, poseAt } from './tracks.js'
import { fieldingAt } from './tags.js'
import { receivingStance } from './footwork.js'

const { park, plays } = reel()
for (const play of plays) {
  const { contact } = swingTiming(play)
  const event = fieldingWindow(play, contact)
  // A ball that nobody fields.
  if (!event) continue
  const pose = (actor, t) => playerPose(play, actor, t, contact, event)
  test('release and recovery on play ' + play.index, () => {
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const side = play.ball[0][1][0] < 0 ? 1 : 0
    const start = pose(pitcher, 0)
    const finish = pose(pitcher, 0.32)
    assert.ok(
      start.arms[side].hand.distanceTo(new Vector3(...play.ball[0][1])) < 1e-6,
    )
    assert.ok(start.legs[1 - side].ankle.distanceTo(finish.legs[1 - side].ankle) < 1e-9)
    // The hips carry the rear leg out on his throwing side, from the height of
    // the belt to the height of the shoulders, as on MLB clips (#230).
    // delivery-finish.test.js has the rest.
    const trail = finish.legs[side]
    const rise = (trail.ankle.z - trail.hip.z) / profile(pitcher).stature
    assert.ok(rise > -0.15 && rise < 0.55, `his foot is ${rise.toFixed(2)} from the height of his hip`)
    assert.ok((trail.ankle.x - trail.hip.x) * (side ? -1 : 1) > 0.35, 'his rear leg is not out to the side')
    for (let i = 14; i <= 48; i++) {
      const p = pose(pitcher, i / 100)
      const { elbow, hand } = p.arms[side]
      const { hip, knee } = p.legs[1 - side]
      assert.ok(segmentDistance(elbow, hand, hip, knee) > 0.15, 'arm cuts through plant leg')
    }
    // Down by 0.53 s with somewhere to go, and up again as he leaves. At his own time without.
    const down = [0.54, profile(pitcher).delivery.lands + 0.02].map((t) => pose(pitcher, t).legs[side].ankle.z)
    assert.ok(Math.min(...down) < 0.12)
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
    if (height < 0.3) assert.ok(field.pelvis.z < 0.8 && field.neck.z < 1.1)
    if (height > 2) assert.ok(field.arms[field.gloveArm].hand.z > field.neck.z)
    if (throwAt) {
      const load = pose(actor, throwAt - 0.09)
      assert.ok(load.arms[1 - load.gloveArm].hand.z > load.neck.z)
    }
    assert.deepEqual(field, pose(actor, at))
    if (!event.diving && !throwAt && height < 0.4)
      assert.ok(
        // The ball as drawn: the recording holds a kept ball at his chest.
        pose(actor, at + 0.01).arms[field.gloveArm].hand.distanceTo(
          fieldingAt(play, [event], at + 0.01, contact)?.ball ?? ballAt(play.ball, at + 0.01),
        ) < 0.25,
      )
  })
}

test('a close pickup stays in front of the chest and the free hand covers the web', () => {
  for (const play of plays) {
    const { contact } = swingTiming(play)
    const event = fieldingWindow(play, contact)
    // A ball that rolls to him on the run he takes with one hand, beside his foot.
    if (!event || event.diving || event.riseAt || (event.height < 0.3 && event.form?.kind === 'one')) continue
    const p = playerPose(play, event.actor, event.at, contact, event)
    const mitt = p.arms[p.gloveArm].hand
    const other = p.arms[1 - p.gloveArm]
    const front = new Vector3(-Math.cos(p.head), Math.sin(p.head), 0)
    const depth = mitt.clone().sub(p.neck).dot(front)
    if (event.height < 0.3) {
      // An outfielder on the run scoops it up with the glove alone, down beside his foot.
      if ((event.actor.id & 127) > 6) continue
      assert.ok(depth > 0.05)
      assert.ok(other.hand.distanceTo(mitt) < 0.18)
      assert.ok(other.open > 0.8)
    } else {
      // An easy fly comes down close in front of his face.
      assert.ok(depth > 0.15)
    }
  }
})

test('fielders stay over the glove through the gather and tip into an overhand return', () => {
  let checked = 0
  const full = (play) => (e) => e.target && e.throwAt - e.at >= 0.73 &&
    e.height <= 0.35 && !e.diving && !e.bag && !e.tags?.length && !e.touches?.length &&
    // An easy one is a motion of its own (throw-range.test.js).
    ballAt(play.ball, e.throwAt).z >= 1.25 && softness(e) <= 0.3
  for (const play of firstWith('a ground-ball return with a full gather', (p) => review(p).events.some(full(p)))) {
    const { timing, events } = review(play)
    for (const e of events.filter(full(play))) {
      const pose = t => playerPose(play, e.actor, t, timing.contact, events, park.base)
      const gather = pose(e.at + 0.25)
      const spine = gather.neck.clone().sub(gather.pelvis)
      assert.ok(spine.dot(forward(gather.head)) > 0.08)
      assert.ok(gather.arms[gather.gloveArm].hand.z < gather.neck.z - 0.15)
      const release = pose(e.throwAt)
      const finish = pose(e.throwAt + 0.17)
      // For a ball from below his shoulder an infielder stands up as he lets go (arm-slot.test.js).
      const low = (e.actor.id & 127) <= 6 && sideArm(slotOf(e.releaseHeight, profile(e.actor).stature)) > 0.5
      assert.ok(release.neck.clone().sub(release.pelvis).dot(forward(release.head)) > (low ? -0.02 : 0.04))
      const arm = release.arms[1 - release.gloveArm]
      assert.ok(arm.shoulder.distanceTo(arm.hand) > 0.57 * profile(e.actor).stature)
      // An outfielder bows deep after his throw. An infielder stays more upright. On film the
      // front leg straightens under him at the same time, so that his head stays as high.
      const infield = (e.actor.id & 127) <= 6
      assert.ok(finish.neck.z < release.neck.z + 0.05)
      assert.ok(finish.neck.clone().sub(finish.pelvis).dot(forward(finish.head)) > (low ? 0.12 : infield ? 0.15 : 0.25))
      assert.deepEqual(pose(e.at + 0.25), gather)
      checked++
    }
  }
  assert.ok(checked, 'no ground-ball returns with a full gather')
})

test('the outfielder loads, plants and opens his fingers through the return', () => {
  for (const play of firstWith('an outfield return', (p) => {
    const e = review(p).events[0]
    // After an easy fly with no runner to throw out he lobs it in.
    return e?.throwAt - e?.at < 1.5 && (e.actor.id & 127) >= 7 && softness(e) <= 0.3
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
    releaseHeight: 0.95,
    releasePace: 8.9,
  }
  const hand = (dt) => playerPose({ ball }, actor, throwAt + dt, 0.409, event).arms[1].hand
  assert.ok(hand(-0.09).z < 1.2)
  assert.ok(hand(0).distanceTo(ballAt(ball, throwAt)) < 1e-6)
  // On film the hand stays about as high as it let the ball go.
  assert.ok(hand(0.1).z > 0.85 && hand(0.1).z < 1.4)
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
        assert.ok(pose(e.heldAt).look < -0.25)
        // His eyes stay on the ball until it is at his hip.
        assert.ok(pose(e.at + 0.5).look > -0.15)
      }
      const end = Math.min(play.duration, (e.throwAt ?? e.at) + 0.4)
      let prev = pose(e.at - 0.86)
      for (let t = e.at - 0.86; t < end; t += 1 / 120) {
        const p = pose(t)
        // A fly that he takes at his eyes falls past them faster than any other ball.
        assert.ok(Math.abs(p.look - prev.look) < (e.caughtInAir ? 10 : 8) / 120)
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
    // The ankle goes forward over the studs as the heel comes up.
    const { toe, heel } = s.legs[1 - g]
    const studs = anchor.clone().addScaledVector(forward(toe), studShift(0) - studShift(heel)).setZ(0)
    assert.ok(studs.distanceTo(e.bag) < 0.18, `${studs.distanceTo(e.bag)} m from the middle of the bag`)
    // The foot steps out early, and it is down before the ball comes.
    assert.ok(pose(-0.34).legs[g].ankle.z > 0.2, `foot at ${pose(-0.34).legs[g].ankle.z.toFixed(2)} m`)
    assert.ok(pose(-0.1).legs[g].ankle.z < 0.12)
    assert.ok(s.legs[g].ankle.distanceTo(anchor) > 1)
    assert.ok(s.legs[g].ankle.z < 0.093)
    // Even for a ball in the dirt his chest stays above his hips, as Votto's does on film.
    assert.ok(s.neck.z > s.pelvis.z + 0.08, `neck ${s.neck.z.toFixed(2)} m, hips ${s.pelvis.z.toFixed(2)} m`)
    const stepsOff = e.throwAt == null && !e.tags.length && !e.diving && e.height <= 1.8 &&
      poseAt(e.actor.track, e.at).position.distanceTo(e.bag) < 0.45 &&
      poseAt(e.actor.track, e.at + 0.92).position.distanceTo(e.bag) < 0.9
    if (stepsOff) steps++
    const toward = e.facing.clone().setZ(0).normalize()
    for (let i = -29; i <= (stepsOff ? 110 : 36); i++) {
      const f = pose(i / 120)
      const held = f.legs[1 - g]
      assert.ok(f.neck.distanceTo(f.pelvis) < 0.6 * stature)
      for (const l of f.legs) assert.ok(l.ankle.distanceTo(l.hip) < 1.015 * stature)
      if (stepsOff && i >= 0) {
        assert.ok(f.legs[g].print.distanceTo(s.legs[g].print) < 1e-8)
        // He pushes himself up off the front foot, so his hips go back a little first.
        assert.ok(f.pelvis.clone().sub(s.pelvis).dot(toward) >= -0.12)
        // On film his chest comes up first. His back foot is still at the bag 0.45 s after the catch.
        if (i === 41) {
          // One who went up on his toes for a high throw has come down on his heel by now.
          if (!s.legs[1 - g].heel) assert.ok(held.print.distanceTo(s.legs[1 - g].print) < 0.03, 'his foot left the bag early')
          assert.ok(f.neck.z - f.pelvis.z > 0.35 * stature)
        }
        if (i >= 108) {
          assert.ok(held.ankle.clone().sub(e.bag).dot(toward) > 0.5)
          const apart = held.ankle.distanceTo(f.legs[g].ankle)
          assert.ok(apart > 0.45 && apart < 0.8, `his feet are ${apart.toFixed(2)} m apart`)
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
      if (before.distanceTo(after) / 0.2 > 0.75 || ballAt(play.ball, at).z < 1.25 || softness(e) > 0.3) continue
      throws++
      const pose = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
      const toward = ballAt(play.ball, at + 0.12).sub(ballAt(play.ball, at + 0.02)).setZ(0).normalize()
      const gathered = pose(at - 0.23).pelvis
      // An outfielder stands tall over the back leg first and is lowest in the stride.
      const lowest = Math.min(...[-0.23, -0.18, -0.14].map((dt) => pose(at + dt).pelvis.z))
      const driven = pose(at - 0.02).pelvis
      const label = `play ${play.index} fielder ${e.actor.id}`
      assert.ok(driven.clone().sub(gathered).dot(toward) > 0.3 * (1 - softness(e)), label + ' hips toward the target')
      assert.ok(driven.z - lowest > 0.06, label + ' hips up onto the front leg')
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
    // For a feed from his throwing side he waits behind the bag, as on film: his glove foot is on
    // its edge, and he turns on the other one. That one steps first only if the throw takes him away.
    const edge = Boolean(receivingStance(e)?.straddle)
    const back = catchPose.legs[edge ? g : 1 - g]
    fitToBase(back, park.base)
    // On the bag, flat or a little rolled.
    assert.ok(Math.abs(back.ankle.z - 0.182) < 0.002)
    // Glove foot, bag foot, glove foot at the target. The back foot then swings
    // through after the ball. On a quick turn the first step comes before the catch,
    // and a man who runs in for it gets his other foot onto the bag just before that.
    const at = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
    const lifts = []
    for (let t = e.at - 0.12; t <= e.throwAt + 0.25; t += 1 / 240)
      for (const [i, { ankle, heel }] of at(t).legs.entries()) {
        const last = lifts.findLast((l) => l.i === i)
        // Up on his toes he is still on that foot.
        const up = ankle.z - soleHeight(heel)
        if (up < 0.058) { if (last) last.down = true }
        else if (!last || last.down) lifts.push({ i, from: t, peak: up })
        else last.peak = Math.max(last.peak, up)
      }
    const order = lifts.map(({ i }) => i)
    if (edge) assert.ok([[g, 1 - g], [1 - g, g, 1 - g]].some((steps) => steps.join() === order.join()), order.join())
    else assert.deepEqual(order, [g, 1 - g, g, 1 - g])
    const least = edge ? 0.058 : 0.108
    assert.ok(lifts.every(({ peak }) => peak > least), lifts.map(({ peak }) => peak.toFixed(2)).join())
    assert.ok(lifts.at(-1).from > e.throwAt - (edge ? 0.12 : 0) && lifts.at(-1).peak > (edge ? 0.1 : 0.15), `${(lifts.at(-1).from - e.throwAt).toFixed(2)} ${lifts.at(-1).peak}`)
    let prev = pose(0)
    for (let i = 1; i <= 160; i++) {
      const s = pose(i / 120)
      const [a, b] = s.legs
      assert.ok(a.ankle.distanceTo(b.ankle) > 0.18)
      // One shoe is on the ground, flat or rolled up on its studs.
      assert.ok(s.legs.some(({ ankle, heel }) => ankle.z - soleHeight(heel) < 0.001))
      for (const [j, leg] of s.legs.entries()) {
        const last = prev.legs[j]
        // He steps, however quick the throw. A shoe never jumps to its next place.
        assert.ok(leg.ankle.distanceTo(last.ankle) * 120 < 9)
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
    // On the run he takes it as he comes down on the ball of his foot.
    assert.ok(pickup.legs.some((l) => l.ankle.z - soleHeight(l.heel) < (e.height > 1 ? 0.03 : 0.01)))
    let prev = pose(e.at - 0.59)
    for (let t = e.at - 0.59; t <= e.throwAt + 0.4; t += 1 / 120) {
      const s = pose(t)
      assert.ok(s.legs[0].ankle.distanceTo(s.legs[1].ankle) > 0.18)
      for (const [i, { ankle }] of s.legs.entries()) {
        const last = prev.legs[i].ankle
        if (ankle.z === 0.092 && last.z === 0.092) assert.ok(ankle.distanceTo(last) < 1e-8)
        // The fastest step here moves a shoe at 22 m/s. One that jumps sideways goes at 30 to 60.
        assert.ok(ankle.distanceTo(last) * 120 < 26, `a shoe moves ${(ankle.distanceTo(last) * 120).toFixed(0)} m/s ${(t - e.at).toFixed(2)} s after the catch: ${play.summary}`)
      }
      prev = s
    }
    assert.deepEqual(pickup, pose(e.at))
  }
})

// A fielder taking a feed at a bag to throw on to another base should align
// between the incoming throw and outgoing target instead of chasing the ball's
// offset from the bag. Wide throwing-side feeds stay square so the glove arm
// never cuts back across the chest.
test('a double-play or relay catch at a bag aligns between the feed and the throw', async () => {
  const deg = (r) => (r * 180) / Math.PI
  const delta = (a, b) => turn(0, b - a, 1)
  function* bagThrows(play) {
    const { timing, events } = review(play)
    for (const e of events) {
      if (
        !e.bag ||
        e.throwAt == null ||
        !e.target?.lengthSq() ||
        !e.incoming?.lengthSq() ||
        e.diving ||
        e.reachOnly ||
        e.receive ||
        e.touches?.length ||
        // At the end of his reach, sideways and up from his shoulder, he stretches as he can.
        Math.hypot(e.stretchDistance, Math.max(0, e.height - 1.6)) > 1.1
      )
        continue
      yield { play, timing, events, e }
    }
  }
  const throwSideOf = ({ e }) => {
    const side = e.throwingSide ?? e.actor.throwingSide ?? 1
    const off = e.point.clone().sub(poseAt(e.actor.track, e.at).position).setZ(0)
    return off.dot(across(angle(e.incoming))) * side
  }
  // A wide feed on the throwing side is rare: read on until a game has one.
  const wide = ({ plays: all }) => all.some((p) => [...bagThrows(p)].some((c) => throwSideOf(c) >= 0.55))
  const games = await gamesUntil([9, 11, 14, 27], [wide])
  const cases = [...relays(), ...games.flatMap((g) => g.plays)].flatMap((p) => [...bagThrows(p)])
  assert.ok(cases.length >= 4, `too few bag-catch throws found (${cases.length})`)
  let opened = 0
  let heldSquare = 0
  for (const { play, timing, events, e } of cases) {
    const { stature } = profile(e.actor)
    const pose = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
    const feed = angle(e.incoming)
    const aim = angle(e.target)
    const gap = delta(feed, aim)
    const throwSide = throwSideOf({ e })
    const label = `play ${play.index} base ${e.base} role ${e.actor.id & 127}`

    const c = pose(e.at)
    const fromFeed = delta(feed, c.chest)
    assert.ok(
      Math.abs(deg(fromFeed)) <= 36,
      `${label}: chest ${deg(fromFeed).toFixed(1)}° off incoming feed`,
    )
    if (Math.abs(deg(gap)) > 5) {
      assert.ok(
        fromFeed * Math.sign(gap) >= -delta(0, (2 * Math.PI) / 180),
        `${label}: counter-rotated away from outgoing target (${deg(fromFeed).toFixed(1)}° vs gap ${deg(gap).toFixed(1)}°)`,
      )
      assert.ok(
        Math.abs(fromFeed) <= Math.abs(gap) + (2 * Math.PI) / 180,
        `${label}: overshot outgoing target (${deg(fromFeed).toFixed(1)}° vs gap ${deg(gap).toFixed(1)}°)`,
      )
    }
    if (throwSide <= 0.25 && Math.abs(deg(gap)) > 10) {
      opened++
      assert.ok(
        deg(fromFeed * Math.sign(gap)) >= Math.min(Math.abs(deg(gap)) * 0.4, 30) - 2,
        `${label}: did not open toward target (${deg(fromFeed).toFixed(1)}° vs gap ${deg(gap).toFixed(1)}°)`,
      )
    } else if (throwSide >= 0.55) {
      heldSquare++
      assert.ok(
        Math.abs(deg(fromFeed)) <= 2,
        `${label}: wide throwing-side feed should stay square (${deg(fromFeed).toFixed(1)}°)`,
      )
    }
    assert.ok(Math.abs(deg(delta(c.hips, c.chest))) <= 15, `${label}: twisted at catch`)
    assert.ok(Math.abs(deg(delta(c.head, c.chest))) <= 15, `${label}: head misaligned at catch`)
    for (const leg of c.legs) {
      assert.ok(
        // A shoe in the air is already on its way round for the throw.
        Math.abs(deg(delta(c.chest, leg.toe))) <= (leg.ankle.z > 0.13 ? 65 : 55),
        `${label}: toe ${deg(delta(c.chest, leg.toe)).toFixed(1)}° off receiving chest`,
      )
    }
    // A high one a full step to the side is at the edge of his reach: the web gets it, not the palm.
    const web = e.offset > 1 && e.height > 2 ? 0.1 : 0.05
    assert.ok(
      c.arms[c.gloveArm].hand.distanceTo(e.point) < web,
      `${label}: glove missed catch point`,
    )

    const release = pose(e.throwAt)
    assert.ok(
      Math.abs(deg(delta(aim, release.head))) < 15,
      `${label}: head off target at release`,
    )

    const start = Math.max(0, e.at - 0.1)
    const end = Math.min(play.duration, e.throwAt + 0.25)
    let prev = null
    for (let t = start; t <= end; t += 1 / 60) {
      // As the picture has him, with the ball on its way from the glove to the hand.
      const s = fieldingAt(play, events, t, timing.contact, park.base)?.pose ?? pose(t)
      for (const leg of s.legs) fitToBase(leg, park.base)
      const caps = s.arms.map((arm) => shoulderCap(s, arm))
      s.arms.forEach((arm, i) =>
        solveArm(arm, caps[i], i ? 1 : -1, stature, s.gloveArm === i ? s.glove : null),
      )
      assert.ok(
        Math.abs(deg(delta(s.hips, s.chest))) <= 55,
        `${label} t=${(t - e.at).toFixed(2)}: excessive hip-chest twist`,
      )
      assert.ok(
        s.legs[0].ankle.distanceTo(s.legs[1].ankle) > 0.18,
        `${label} t=${(t - e.at).toFixed(2)}: feet too close`,
      )
      // As the picture has him.
      const drawn = fieldingAt(play, events, t, timing.contact, park.base)?.pose ?? s
      const head = drawn.neck.clone().addScaledVector(drawn.neck.clone().sub(drawn.pelvis).normalize(), 0.106)
      head.z += 0.094
      for (const [ai, arm] of drawn.arms.entries()) {
        const nearHead = new Line3(arm.elbow, arm.hand).closestPointToPoint(head, true, new Vector3())
        // For a high feed the arms are up in front of his face.
        assert.ok(nearHead.distanceTo(head) > (throwSide >= 0.55 || e.height > 1.3 ? 0.17 : 0.19), `${label} ai=${ai}: arm clips head`)
        assert.ok(
          segmentDistance(arm.elbow, arm.wrist ?? arm.hand, drawn.pelvis, drawn.neck) > 0.08,
          `${label} ai=${ai} t=${(t - e.at).toFixed(2)}: forearm clips torso`,
        )
      }
      // His hands bring the ball up between his knees.
      for (const [ai, arm] of drawn.arms.entries()) {
        const cap = shoulderCap(drawn, arm)
        for (const leg of drawn.legs) {
          for (const [a, b] of [[cap, arm.elbow], [arm.elbow, arm.hand]]) {
            for (const [la, lb] of [[leg.hip, leg.knee], [leg.knee, leg.ankle]]) {
              assert.ok(segmentDistance(a, b, la, lb) >= 0.08, `${label} ai=${ai}: arm clips leg`)
            }
          }
        }
      }
      if (prev && t >= e.at && t <= e.throwAt) {
        assert.ok(
          Math.abs(deg(delta(prev.chest, s.chest))) < 15,
          `${label} t=${(t - e.at).toFixed(2)}: chest snapped during pivot`,
        )
      }
      prev = s
    }
    assert.deepEqual(pose(e.at), c)
  }
  assert.ok(opened > 0, 'no centered/glove-side bag catches found to verify opening toward target')
  assert.ok(heldSquare > 0, 'no wide throwing-side bag catches found to verify square guard')
})
