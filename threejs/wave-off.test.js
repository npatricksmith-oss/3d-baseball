import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 } from 'three'
import { playerPose } from './defense.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { shoulderCap, solveArm } from './arms.js'
import { profile } from './profiles.js'
import { poseAt } from './tracks.js'
import { voiceCues } from './impacts.js'
import { waveOff } from './wave-off.js'

// Every "I got it" of the first baseman in these games (#189), and in the next ones
// until there are thirty: of a dozen, a few that he has no time to wave at decide too much.
const games = await wholeGames([1, 2, 4, 6, 8, 9])
const called = () => games.flatMap(({ plays }) => plays.filter((p) => p.firstBaseCall)).length
for (let seed = 10; seed < 60 && called() < 30; seed += 4)
  games.push(...await wholeGames([seed, seed + 1, seed + 2, seed + 3]))
const calls = games.flatMap(({ park, plays }) => plays.filter((p) => p.firstBaseCall).map((play) => {
  const { events } = review(play)
  const contact = play.pitch.contact
  const actor = play.actors.find((a) => a.id === play.firstBaseCall.id)
  const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  const event = events.find((e) => e.actor === actor && e.at <= play.firstBaseCall.at + 1e-3)
  const silent = { ...play, firstBaseCall: undefined }
  const draw = (from) => (t) => {
    const move = fieldingAt(from, events, t, contact, park.base)
    return move?.actor === actor
      ? { ...move.pose, ball: move.ball }
      : playerPose(from, actor, t, contact, events, park.base)
  }
  return {
    play, park, events, actor, pitcher, event, at: play.firstBaseCall.at, wave: waveOff(play, actor, event),
    pose: draw(play), quiet: draw(silent), where: `${play.summary} (${play.index})`,
  }
}))
const waves = calls.filter((c) => c.wave)

test('the first baseman who calls the pitcher off has the ball and waves', () => {
  assert.ok(calls.length > 5, `only ${calls.length} calls`)
  for (const { actor, event, where } of calls) {
    assert.equal(actor.id & 127, 3, where)
    assert.ok(event, `${where}: he calls without the ball`)
  }
  assert.ok(waves.length > 0.8 * calls.length, `${waves.length} waves in ${calls.length} calls`)
  for (const side of [-1, 1]) assert.ok(waves.some((w) => w.actor.throwingSide === side), `no thrower on side ${side}`)
})

test('he holds his free arm out level and shows the pitcher the open palm', () => {
  for (const { wave, pose, pitcher, actor, where } of waves)
    for (let t = wave.up; t <= Math.max(wave.up, wave.lower); t += 0.05) {
      const p = pose(t)
      const bare = 1 - p.gloveArm
      const arm = p.arms[bare]
      const { stature } = profile(actor)
      const reach = arm.hand.clone().sub(arm.shoulder)
      const rise = Math.asin(reach.z / reach.length()) * 180 / Math.PI
      assert.ok(Math.abs(rise) < 15, `${where}: his arm is ${rise} degrees from level at ${t}`)
      // As he bends to run, that shoulder is above the base of his neck and a level arm goes with it.
      assert.ok(arm.hand.z < p.neck.z + 0.08 * stature, `${where}: his hand is up at ${arm.hand.z}`)
      assert.ok(arm.open > 0.8, `${where}: his hand is closed`)
      const cap = shoulderCap(p, arm)
      solveArm(arm, cap, bare ? 1 : -1, stature)
      const elbow = cap.sub(arm.elbow).angleTo(arm.wrist.clone().sub(arm.elbow)) * 180 / Math.PI
      assert.ok(elbow > 130, `${where}: his elbow is bent to ${elbow} degrees`)
      const palm = new Vector3(0, 0, bare ? -1 : 1).applyMatrix4(arm.palm)
      const toward = poseAt(pitcher.track, t).position.sub(p.pelvis).setZ(0).normalize()
      assert.ok(palm.dot(toward) > 0.75, `${where}: his palm is ${palm.dot(toward)} to the pitcher`)
      assert.ok(new Vector3(1, 0, 0).applyMatrix4(arm.palm).z > 0.75, `${where}: his fingers do not point up`)
    }
})

test('the pitcher slows down and stops short of the bag when he sees it', () => {
  for (const { park, pitcher, at, where } of waves) {
    const first = new Vector3(park.base / Math.SQRT2, park.base / Math.SQRT2, 0)
    const spot = (t) => poseAt(pitcher.track, t).position
    const speed = (t) => spot(t + 0.1).distanceTo(spot(t)) / 0.1
    assert.ok(speed(at + 1.2) < 0.6 * speed(at), `${where}: he runs on at ${speed(at + 1.2)} m/s`)
    assert.ok(spot(at + 2.5).distanceTo(first) > 3, `${where}: he goes on to the bag`)
  }
})

test('the signal changes only his arms and his head, and the ball stays in his glove', () => {
  for (const { wave, pose, quiet, event, where } of waves)
    for (let t = event.at - 0.1; t < wave.down + 0.1; t += 0.05) {
      const [a, b] = [pose(t), quiet(t)]
      const [glove, still] = [a, b].map((p) => p.arms[p.gloveArm].hand)
      assert.equal(!a.ball, !b.ball, where)
      const [inGlove, before] = a.ball ? [a.ball.distanceTo(glove), b.ball.distanceTo(still)] : [0, 0]
      assert.ok(Math.abs(inGlove - before) < 0.03, `${where}: the ball is ${inGlove} m from his glove hand`)
      if (t < event.at || t > event.at + 0.7) assert.ok(glove.distanceTo(still) < 1e-9, where)
      assert.deepEqual(a.legs, b.legs, `${where}: his legs change`)
      if (t < wave.from || t > wave.down)
        assert.ok(a.arms[1 - a.gloveArm].hand.distanceTo(b.arms[1 - b.gloveArm].hand) < 1e-4, where)
    }
})

test('he brings the ball up to his belt with his glove elbow down', () => {
  for (const { pose, event, actor, where } of waves)
    for (let t = event.at + 0.1; t < event.at + 0.4; t += 1 / 60) {
      const p = pose(t)
      const side = p.gloveArm
      const { stature } = profile(actor)
      const arm = p.arms[side]
      assert.ok(arm.hand.z < p.neck.z - 0.16 * stature, `${where}: his glove is up at his neck at ${t}`)
      solveArm(arm, shoulderCap(p, arm), side ? 1 : -1, stature, p.glove)
      const under = arm.shoulder.z - arm.elbow.z
      assert.ok(under > 0.12 * stature, `${where}: his glove elbow is only ${under} m under his shoulder at ${t}`)
    }
})

test('his hand goes out and back smoothly, clear of his face, and is down for the bag', () => {
  let fastest = 0, nearest = Infinity
  for (const { wave, pose, event, actor, where } of waves) {
    const { stature } = profile(actor)
    for (const touch of event.touches) if (touch.at > wave.from) assert.ok(wave.down < touch.at, where)
    let last
    for (let t = wave.from; t <= wave.down; t += 1 / 60) {
      const p = pose(t)
      const { hand, elbow } = p.arms[1 - p.gloveArm]
      const local = hand.clone().sub(p.neck)
      if (last) fastest = Math.max(fastest, local.distanceTo(last) * 60)
      last = local
      const head = p.neck.clone().setZ(p.neck.z + 0.14 * stature)
      nearest = Math.min(nearest, hand.distanceTo(head), elbow.distanceTo(head))
    }
  }
  // A running arm alone reaches 9.8 m/s in these plays.
  assert.ok(fastest < 10, `his hand moves at ${fastest} m/s`)
  assert.ok(nearest > 0.17, `his arm comes within ${nearest} m of his head`)
})

test('he calls "I got it" as he waves', () => {
  for (const { play, park, at, where } of calls) {
    const said = voiceCues(play, review(play), park).filter((c) => c.kind === 'fielder/i_got_it')
    assert.deepEqual(said.map((c) => c.at), [at], where)
  }
})
