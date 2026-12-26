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

test('he shows the pitcher the open palm of his free hand, above his shoulder', () => {
  for (const { wave, pose, pitcher, actor, where } of waves) {
    const t = (wave.up + Math.max(wave.up, wave.lower)) / 2
    const p = pose(t)
    const bare = 1 - p.gloveArm
    const arm = p.arms[bare]
    const { stature } = profile(actor)
    assert.ok(arm.hand.z > p.neck.z + 0.15 * stature, `${where}: his hand is at ${arm.hand.z}`)
    assert.ok(arm.open > 0.8, `${where}: his hand is closed`)
    solveArm(arm, shoulderCap(p, arm), bare ? 1 : -1, stature)
    const palm = new Vector3(0, 0, bare ? -1 : 1).applyMatrix4(arm.palm)
    const toward = poseAt(pitcher.track, t).position.sub(p.pelvis).setZ(0).normalize()
    assert.ok(palm.dot(toward) > 0.75, `${where}: his palm is ${palm.dot(toward)} to the pitcher`)
    assert.ok(new Vector3(1, 0, 0).applyMatrix4(arm.palm).z > 0.8, `${where}: his fingers do not point up`)
  }
})

test('the wave changes only the free arm and the head', () => {
  for (const { wave, pose, quiet, where } of waves)
    for (let t = wave.from - 0.1; t < wave.down + 0.1; t += 0.05) {
      const [a, b] = [pose(t), quiet(t)]
      assert.ok(a.ball && a.ball.distanceTo(b.ball) < 1e-9, `${where}: the ball left his glove`)
      assert.ok(a.arms[a.gloveArm].hand.distanceTo(b.arms[b.gloveArm].hand) < 1e-9, where)
      for (const i of [0, 1]) assert.ok(a.legs[i].ankle.distanceTo(b.legs[i].ankle) < 1e-9, where)
      if (t < wave.from || t > wave.down)
        assert.ok(a.arms[1 - a.gloveArm].hand.distanceTo(b.arms[1 - b.gloveArm].hand) < 1e-9, where)
    }
})

test('his hand goes up and down smoothly, clear of his face, and is down for the bag', () => {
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
  // A running arm alone reaches 9.6 m/s in these plays.
  assert.ok(fastest < 9.6, `his hand moves at ${fastest} m/s`)
  assert.ok(nearest > 0.17, `his arm comes within ${nearest} m of his head`)
})

test('he calls "I got it" as he waves', () => {
  for (const { play, park, at, where } of calls) {
    const said = voiceCues(play, review(play), park).filter((c) => c.kind === 'fielder/i_got_it')
    assert.deepEqual(said.map((c) => c.at), [at], where)
  }
})
