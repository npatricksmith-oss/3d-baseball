import assert from 'node:assert/strict'
import test from 'node:test'
import { Vector3 } from 'three'
import { shoulderCap, solveArm } from './arms.js'
import { canGather } from './exchange.js'
import { playerPose } from './defense.js'
import { wholeGame } from './pool-games.js'
import { BUILD, STATURE } from './profiles.js'
import { softness } from './easy-throw.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { ballAt, poseAt } from './tracks.js'

// How tall a man is drawn at this stature, m (three_replay/body.rs).
const drawnHeight = stature => 1.81 + 1.43 * (stature - 1)

test('fielders present the web, give with the catch and recover the glove after throwing', ctx => {
  const { park, plays } = wholeGame(3)
  let high = 0, throws = 0
  for (const play of plays) {
    const { events, timing } = review(play)
    if (!timing) continue
    for (const e of events) {
      const { actor, at, throwAt } = e
      if ((actor.id & 127) <= 2 || e.receive || e.diving || e.tags?.length || e.reachOnly) continue
      const sample = t => playerPose(play, actor, t, timing.contact, events, park.base)
      const relative = pose => pose.arms[pose.gloveArm].hand.clone().sub(pose.neck)
      if (!e.bag && !e.riseAt && e.height > 1.5 && (throwAt == null || throwAt - at > 0.4)) {
        const start = relative(sample(at - 0.4))
        // Under a fly the glove comes up later (MOTION-REFERENCES.md, "Outfielders taking a fly"): at his belt
        // or above it 0.4 s before the ball, at his chest 0.3 s before it.
        if (e.caughtInAir) assert.ok(start.z > -0.5 && relative(sample(at - 0.3)).z > -0.24, 'bring the glove up before the ball is there')
        else assert.ok(start.z > -0.24, 'present the glove above the waist before reaching')
        const contact = fieldingAt(play, events, at, timing.contact, park.base)
        assert.equal(contact.actor, actor)
        assert.ok(contact.ball.distanceTo(e.point) < 1e-6)
        const taken = fieldingAt(play, events, at + 0.1, timing.contact, park.base)
        assert.ok(taken.pose.glove.close > 0.8)
        assert.ok(relative(taken.pose).distanceTo(relative(contact.pose)) > 0.025)
        assert.ok(taken.ball.distanceTo(taken.pose.arms[taken.pose.gloveArm].hand) < 1e-6)
        assert.deepEqual(relative(sample(at - 0.4)), start)
        high++
      }
      if (throwAt == null || throwAt - at < 0.55 || e.bag) continue
      const target = ballAt(play.ball, throwAt)
      if (target.z < 1.25) continue
      const release = sample(throwAt)
      assert.ok(release.arms[1 - release.gloveArm].hand.distanceTo(target) < 1e-6)
      // On film the glove is already at his ribs or in front of his chest as the ball goes, and stays there.
      for (const dt of [0, 0.12, 0.24])
        assert.ok(relative(sample(throwAt + dt)).z < -0.1, `the glove is up at his face ${dt} s after the ball has gone`)
      // On film it stays up beside him until the arm is through. The easier the throw, the lower it hangs all the time,
      // and in a low one it is below his shoulder as the ball goes.
      const after = Math.min(...[0.36, 0.48, 0.6, 0.8].map((dt) => relative(sample(throwAt + dt)).z))
      assert.ok(relative(release).z - after > ((actor.id & 127) <= 6 && target.z < 1.5 ? 0.05 : 0.12 - 0.22 * softness(e)),
        'the tucked glove falls as the throwing arm follows through')
      throws++
    }
  }
  assert.ok(high && throws, 'need both high catches and overhand returns')
  ctx.diagnostic(`${high} high catches and ${throws} overhand returns`)
})

test('on set throws the belt leads the chest and the hand accelerates through release', ctx => {
  const { park, plays } = wholeGame(3)
  let throws = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    for (const e of events) {
      const { actor, throwAt } = e
      if (throwAt == null || throwAt - e.at < 0.62 || (actor.id & 127) <= 2 ||
          e.bag || e.touches?.length || e.tags?.length || e.diving || e.riseAt || e.receive) continue
      const release = ballAt(play.ball, throwAt)
      if (release.z < 1.25) continue
      const root = dt => poseAt(actor.track, throwAt + dt).position
      if (root(-0.1).distanceTo(root(0.1)) > 0.15) continue
      const poses = Array.from({ length: 29 }, (_, i) =>
        playerPose(play, actor, throwAt + (i - 28) * 0.005, timing.contact, events, park.base))
      const hand = pose => pose.arms[1 - pose.gloveArm].hand
      const peak = delta => {
        const velocities = poses.slice(1).map((p, i) => delta(p, poses[i]))
        return velocities.indexOf(Math.max(...velocities))
      }
      const hips = peak((a, b) => Math.abs(a.hips - b.hips))
      const chest = peak((a, b) => Math.abs(a.chest - b.chest))
      // The hand is quick too as it comes up behind him. Its last drive is
      // the 70 ms before the release, and is as fast or nearly so.
      const drive = poses.length - 15
      const speeds = poses.slice(1).map((p, i) => hand(p).distanceTo(hand(poses[i])))
      const whip = speeds.indexOf(Math.max(...speeds.slice(drive)), drive)
      assert.ok(speeds[whip] > 0.9 * Math.max(...speeds), 'the arm is quickest at the throw')
      assert.ok(hips < chest && chest < whip, 'peak rotation must precede the final arm drive')
      assert.ok(hand(poses.at(-1)).distanceTo(release) < 1e-6)
      throws++
    }
  }
  assert.ok(throws, 'no planted overhand throws')
  ctx.diagnostic(`${throws} planted overhand throws`)
})

test('the fingers close inside the pocket before the ball leaves the glove', ctx => {
  const { park, plays } = wholeGame(3)
  let count = 0
  for (const play of plays) {
    const { events, timing } = review(play)
    if (!timing) continue
    for (const e of events) {
      if (!e.target || e.throwAt == null || e.throwAt - e.at < 0.42 ||
          (e.actor.id & 127) <= 2 || e.bag || e.touches?.length || e.tags?.length ||
          e.diving || e.riseAt || e.receive || e.reachOnly) continue
      if (ballAt(play.ball, e.throwAt).z < 1.25) continue
      const sample = dt => {
        const { ball, pose, actor } = fieldingAt(play, events, e.at + dt, timing.contact, park.base)
        assert.equal(actor, e.actor)
        const glove = pose.arms[pose.gloveArm]
        const hand = pose.arms[1 - pose.gloveArm]
        assert.ok(ball === glove.hand || ball === hand.hand)
        return { ball, glove, hand, head: pose.head }
      }
      const catchPose = sample(0)
      assert.ok(catchPose.ball.distanceTo(e.point) < 1e-6)
      let last = catchPose
      let together = 0
      let taken = false
      for (let tick = 1; tick / 120 < e.throwAt - e.at; tick++) {
        const dt = tick / 120
        const current = sample(dt)
        const { ball, glove, hand } = current
        if (ball === hand.hand && !taken) {
          assert.ok(together >= 3, 'hands need time together before separation')
          assert.ok(hand.ballGrip > 0.98)
          assert.ok(hand.hand.distanceTo(glove.hand) < 0.005)
          assert.ok(last.ball.distanceTo(ball) < 0.09)
          taken = true
          const replay = sample(dt)
          assert.deepEqual(replay.ball, ball)
          assert.equal(replay.head, current.head)
        }
        if (taken) assert.equal(ball, hand.hand, 'ball returned to the mitt')
        together = hand.hand.distanceTo(glove.hand) < 0.02 ? together + 1 : 0
        last = current
      }
      assert.ok(taken)
      assert.ok(sample(e.throwAt - e.at - 1e-6).ball.distanceTo(ballAt(play.ball, e.throwAt)) < 0.001)
      assert.deepEqual(sample(0).ball, catchPose.ball)
      count++
    }
  }
  assert.ok(count)
  ctx.diagnostic(count + ' clean transfers')
})

test('the pocket faces the receiving wrist across frame sizes and throwing sides', ctx => {
  const { park, plays } = wholeGame(3)
  const frames = BUILD.flatMap(build => STATURE.map(stature => ({ build, stature })))
  let count = 0, reached = 0
  for (const play of plays) {
    const { events, timing } = review(play)
    if (!timing) continue
    for (const event of events.filter(canGather)) {
      for (const physique of frames) for (const throwingSide of [-1, 1]) {
        const actor = { ...event.actor, physique, throwingSide }
        const variant = { ...event, actor, throwingSide }
        const sequence = events.map(e => e === event ? variant : e)
        const held = t => fieldingAt(play, sequence, t, timing.contact, park.base)
        assert.ok(held(event.at).ball.distanceTo(event.point) < 1e-6)
        const release = playerPose(play, actor, event.throwAt, timing.contact, sequence, park.base)
        const hand = release.arms[1 - release.gloveArm]
        // The throw was made by a man of his own height, who lets go at up to 1.03 of it
        // (docs/calibration/2026-12-26-throw-release-height.md). A much shorter frame put in
        // his place cannot reach that high.
        const thrown = ballAt(play.ball, event.throwAt)
        if (thrown.z < 1.1 * drawnHeight(physique.stature)) {
          assert.ok(hand.hand.distanceTo(thrown) < 1e-6)
          reached++
        }

        // Find the change of possession independently of the animation keys.
        let lo = event.at, hi = event.throwAt
        while (hi - lo > 0.001) {
          const mid = (lo + hi) / 2
          const { ball, pose } = held(mid)
          if (ball === pose.arms[pose.gloveArm].hand) lo = mid
          else hi = mid
        }
        const { pose } = held(hi)
        const bare = pose.arms[1 - pose.gloveArm]
        const mitt = pose.arms[pose.gloveArm]
        assert.equal(bare.ballGrip, 1)
        for (const arm of [bare, mitt]) {
          const cap = shoulderCap(pose, arm)
          const original = cap.clone()
          const side = arm === bare ? throwingSide : -throwingSide
          solveArm(arm, cap, side, physique.stature, arm === bare ? null : pose.glove)
          assert.ok(cap.distanceTo(original) < 0.01, 'shoulder pulled out of the shirt')
        }
        const web = new Vector3(-1, 0, 0).transformDirection(pose.glove.frame)
        assert.ok(web.dot(bare.wrist.clone().sub(mitt.hand).normalize()) > 0.5)
        count++
      }
    }
  }
  assert.ok(reached > count / 2, `the hand was checked on ${reached} of ${count}`)
  ctx.diagnostic(count + ' transfers with different frames and throwing sides')
})
