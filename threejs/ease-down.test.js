import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 } from 'three'
import { deadBallAt, easeDown } from './ease-down.js'
import { playerPose } from './defense.js'
import { divesBack } from './field-slide.js'
import { holdsRunner } from './hold-runner.js'
import { breakLength, FOUL_BREAK_S } from './inning.js'
import { nextWait } from './manager.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { finishRunners } from './runner-finish.js'
import { scorers } from './scorer-finish.js'
import { isSideChange } from './side-change.js'
import { swingPose } from './swing.js'
import { fieldingAt } from './tags.js'
import { poseAt } from './tracks.js'
import { umpireSignals } from './umpires.js'

const games = await wholeGames([1, 2, 3, 4])
const speedAt = (track, t) =>
  poseAt(track, t).position.distanceTo(poseAt(track, t - 0.08).position) / 0.08
const isFoul = (play) => play.pitch?.call === 'Foul' && play.pitch.contact != null

const eased = games.flatMap(({ park, plays }) => plays.map((raw, i) => {
  const recorded = finishRunners(raw, park.base)
  return { raw, recorded, next: plays[i + 1], play: easeDown(recorded, park, plays[i + 1]), park }
}))

// Men the easing leaves alone: they scored, the recording has them wait at a bag for the
// ball, they had slid into their base before it ended, or they are down from a dive back.
// A first baseman who has only come off the bag for the pitch is drawn landing on his spot.
function waiting({ recorded, park }, actor) {
  const [last, [x, y]] = recorded.actors.find((a) => a.id === actor.id).track.at(-1)
  const d = park.base / Math.SQRT2
  const atBag = [[0, 0], [d, d], [0, 2 * d], [-d, d]].some(([bx, by]) => Math.hypot(x - bx, y - by) < 0.3)
  return scorers(recorded).some((a) => a.id === actor.id) ||
    holdsRunner(recorded, recorded.actors.find((a) => a.id === actor.id), park.base)?.arrive >= last ||
    atBag && [...recorded.slides ?? [], recorded.pivotSlide].some((s) => s?.runner === actor.id) ||
    divesBack(recorded).some((dive) => dive.runner === actor.id && dive.up > last - 0.02) ||
    recorded.catches?.some((c) => c.id === actor.id && Math.max(c.at, c.throwAt ?? 0) > last + 0.02)
}

test('nobody stops dead when the recording ends, after a third out or a foul', (ctx) => {
  let outs = 0, fouls = 0, before = 0
  for (const e of eased) {
    const { raw, play, next } = e
    const third = next && isSideChange(raw, next)
    for (const actor of play.actors) {
      const old = raw.actors.find((a) => a.id === actor.id).track
      if (old.length < 2 || waiting(e, actor)) continue
      const stop = Math.min(old.at(-1)[0], raw.duration)
      if (speedAt(old, stop) < 2.5) continue
      before++
      const end = Math.min(actor.track.at(-1)[0], play.duration)
      assert.ok(speedAt(actor.track, end) < 2.5, `${play.summary}: ${actor.id} stops from a run`)
      // The dirt and the bag stop a sliding man more quickly, partly in the recording itself.
      const sliding = raw.slides?.some((s) => s.runner === actor.id)
      // Never from a run to a stop in one step.
      let previous = speedAt(old, stop)
      for (let t = stop + 0.1; t <= end; t += 0.1) {
        const speed = speedAt(actor.track, t)
        assert.ok(sliding || previous - speed < 2.6, `${play.summary}: ${actor.id} loses ${previous - speed} m/s in 0.1 s`)
        previous = speed
      }
      if (third) outs++
      if (isFoul(raw)) fouls++
    }
  }
  assert.ok(outs > 20 && fouls > 100, 'the games need men on the run at third outs and fouls')
  ctx.diagnostic(`${before} men on the run at the end, ${outs} at third outs, ${fouls} at fouls`)
})

test('the recorded part of every route stays as it was', () => {
  for (const { recorded, play } of eased) for (const actor of play.actors) {
    const old = recorded.actors.find((a) => a.id === actor.id).track
    assert.deepEqual(actor.track.slice(0, old.length), old)
  }
})

test('men easing down stay inside the walls and out of each other', () => {
  let routes = 0
  const close = new Set()
  for (const { recorded, play, park } of eased) {
    const far = Math.max(...park.fence.map((p) => Math.hypot(...p)))
    for (const actor of play.actors) {
      const old = recorded.actors.find((a) => a.id === actor.id).track
      if (actor.track.length === old.length) continue
      routes++
      const start = old.at(-1)[0]
      for (const [t, [x, y, z]] of actor.track.slice(old.length)) {
        assert.ok(Number.isFinite(x + y + z) && Math.hypot(x, y) < far)
        for (const other of play.actors) {
          if (other.id === actor.id) continue
          // Within a stride of each other the recording has already put them on that course.
          const gap = (at) => poseAt(actor.track, at).position.distanceTo(poseAt(other.track, at).position)
          if (gap(t) < 0.5 && gap(start) > 2.1) close.add(`${play.summary}: ${actor.id} and ${other.id} at ${t}`)
        }
      }
    }
  }
  assert.ok(routes > 100)
  assert.ok(close.size <= 0.005 * routes, [...close].join('\n'))
})

test('bodies keep moving smoothly through the added time', () => {
  let checked = 0
  for (const { recorded, play, park } of eased.filter((_, i) => i % 3 === 0)) {
    if (play === recorded) continue
    const { timing, batting, events } = review(play)
    const contact = timing?.contact ?? events[0]?.at ?? play.ball.at(-1)[0]
    for (const actor of play.actors) {
      const start = recorded.actors.find((a) => a.id === actor.id).track.at(-1)[0]
      if (actor.track.at(-1)[0] <= start + 0.05) continue
      const hitter = actor.id === play.batter && batting
      let previous
      for (let t = start; t <= play.duration; t += 1 / 60) {
        const held = hitter ? null : fieldingAt(play, events, t, contact, park.base)
        const pose = hitter ? swingPose(play, actor, t, batting, park.base)
          : held?.actor === actor ? held.pose
            : playerPose(play, actor, t, contact, events, park.base)
        for (const part of ['pelvis', 'neck']) {
          assert.ok(Number.isFinite(pose[part].length()))
          if (previous) assert.ok(pose[part].distanceTo(previous[part]) * 60 < 15,
            `${play.summary}: ${actor.id} ${part} jumps at ${t}`)
        }
        previous = { pelvis: pose.pelvis.clone(), neck: pose.neck.clone() }
      }
      checked++
    }
  }
  assert.ok(checked > 100)
})

test('a foul ball travels on for three seconds while the umpire keeps his arms up', () => {
  let fouls = 0, balls = 0, moved = 0
  for (const { raw, play, next, park } of eased) {
    if (!isFoul(raw) || !next) continue
    fouls++
    assert.equal(breakLength([raw, next], 0), FOUL_BREAK_S)
    assert.equal(nextWait(raw), FOUL_BREAK_S)
    assert.ok(Math.abs(play.duration - raw.duration - FOUL_BREAK_S) < 1e-6)
    // The newest pitch of a live game has no next pitch yet, and the game waits as long.
    const live = easeDown(finishRunners(raw, park.base), park)
    assert.ok(Math.abs(live.duration - raw.duration - nextWait(raw)) < 1e-6, 'a live foul runs its full time')
    const call = umpireSignals(play, review(play).events, park.base).find((s) => s.kind === 'foul')
    assert.ok(call && call.at + call.duration >= play.duration - 1e-6, 'his arms stay up')
    if (!play.deadBall) continue
    balls++
    const start = play.deadBall[0][0]
    let previous = new Vector3(...raw.ball.at(-1)[1])
    const limit = Math.hypot(...raw.ball.at(-1)[2]) + 15
    for (let t = start + 0.02; t <= play.duration; t += 0.02) {
      const p = deadBallAt(play, t)
      assert.ok(p.z >= 0 && p.distanceTo(previous) < 0.02 * limit + 0.01)
      previous = p
    }
    if (previous.distanceTo(new Vector3(...raw.ball.at(-1)[1])) > 0.5) moved++
  }
  assert.ok(fouls > 40 && balls > 40)
  assert.ok(moved > 0.8 * balls, 'most of them keep going')
})

test('runners walk back toward their bases after a foul', () => {
  let runners = 0, turned = 0
  for (const { raw, play, next, park } of eased) {
    if (!isFoul(raw) || !next) continue
    const d = park.base / Math.SQRT2
    const bags = [[d, d], [0, 2 * d], [-d, d]]
    raw.pitch.before.bases.forEach((id, i) => {
      const old = raw.actors.find((a) => a.id === id)
      const runner = play.actors.find((a) => a.id === id)
      if (!old || runner.track.length === old.track.length) return
      const left = (t) => Math.hypot(...poseAt(runner.track, t).position.toArray().slice(0, 2).map((v, k) => v - bags[i][k]))
      const far = Math.max(...runner.track.map(([t]) => left(t)))
      if (far < 3) return
      runners++
      if (left(play.duration) < far - 0.3) turned++
    })
  }
  // One can wait for a fielder who stands in his way.
  assert.ok(runners > 5 && turned >= 0.85 * runners, `${turned} of ${runners} turn back`)
})
