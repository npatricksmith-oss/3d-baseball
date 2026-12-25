import test from 'node:test'
import assert from 'node:assert/strict'
import { playerPose } from './defense.js'
import { angle, bagDistance, fitToBase, forward } from './motion.js'
import { profile } from './profiles.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { tagUp } from './tag-up.js'
import { ballAt, poseAt } from './tracks.js'

// Runners who go back to tag up, in whole games. Each is found by what he does:
// he stands on the base he led from while a ball that was hit is in the air.
const games = await wholeGames(Array.from({ length: 16 }, (_, i) => i + 1))
const { base } = games[0].park
const d = base / Math.SQRT2
const bags = [null, [d, d], [0, 2 * d], [-d, d], [0, 0]]
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a))
const off = (p, [x, y]) => Math.hypot(p.x - x, p.y - y)

const runners = games.flatMap(({ plays }) => plays).filter((p) => p.pitch?.call === 'InPlay').flatMap((play) => {
  const { timing, events } = review(play)
  const first = play.catches?.find((c) => c.at > timing.contact)
  return play.actors.filter((a) => !a.fielding && a.id !== play.batter && a.track[0][0] < 0).map((actor) => {
    const at = (t) => poseAt(actor.track, t).position
    const from = [1, 2, 3].find((k) => off(at(actor.track[0][0]), bags[k]) < 1)
    const caught = first?.caughtInAir ? first.at : null
    // When he is back on his base, and when he goes again.
    let back = timing.contact + 0.1
    const last = actor.track.at(-1)[0]
    const on = (t) => from && off(at(t), bags[from]) < 0.05
    while (back < last && !on(back)) back += 0.01
    let goes = back
    while (goes < last && on(goes)) goes += 0.01
    return {
      play, actor, from, caught, back, goes, contact: timing.contact, stature: profile(actor).stature,
      line: from && angle({ x: bags[from + 1][0] - bags[from][0], y: bags[from + 1][1] - bags[from][1] }),
      pose: (t) => {
        const pose = playerPose(play, actor, t, timing.contact, events, base)
        for (const leg of pose.legs) fitToBase(leg, base)
        return pose
      },
      where: (t) => ` at ${t.toFixed(2)} s, runner from ${from}, play ${play.index} (${play.summary})`,
    }
  })
}).filter((r) => r.from)
const waits = runners.filter((r) => r.caught && r.caught - r.back > 0.8 && r.goes - r.back > 0.8)

test('a runner who goes back to tag gets set on his base and watches the ball until the catch', (t) => {
  assert.ok(waits.length > 5, 'only ' + waits.length + ' runners wait on a base for a catch')
  assert.ok(waits.some((r) => r.goes < r.actor.track.at(-1)[0]), 'none of them goes after the catch')
  for (const r of waits) {
    const plan = tagUp(r.play, r.actor, r.contact, base)
    assert.ok(plan, 'he is not set' + r.where(r.back))
    const until = Math.min(r.caught, r.goes)
    const spot = { x: bags[r.from][0], y: bags[r.from][1], z: 0 }
    const ahead = (p) => p.clone().sub(spot).dot(forward(r.line))
    let before = null
    for (let at = r.back + 0.75; at < until; at += 0.05) {
      const pose = r.pose(at)
      const [rear, front] = plan.foot < 0 ? pose.legs : [...pose.legs].reverse()
      // One shoe is on top of the bag, and the other one is off it toward the next.
      assert.ok(bagDistance(rear.ankle, base) < 0.2 && rear.ankle.z > 0.17, 'he has no foot on the base' + r.where(at))
      assert.ok(ahead(front.ankle) > 0.4 * r.stature && front.ankle.z < 0.12, 'his other foot is not down toward the next base' + r.where(at))
      if (before) for (const i of [0, 1]) assert.ok(pose.legs[i].ankle.clone().sub(before.legs[i].ankle).setZ(0).length() < 0.005, 'a shoe slides' + r.where(at))
      before = pose
    }
    const last = until - 0.05
    const pose = r.pose(last)
    assert.ok(pose.pelvis.z < 0.87 * r.stature, `he stands tall (${pose.pelvis.z.toFixed(2)} m)` + r.where(last))
    assert.ok(ahead(pose.neck) > ahead(pose.pelvis), 'he does not lean toward the next base' + r.where(last))
    assert.ok(Math.abs(wrap(pose.hips - r.line)) < 1.6, 'his hips face away from the next base' + r.where(last))
    // The rest of the way is for his eyes.
    const sight = angle(ballAt(r.play.ball, last).sub(pose.neck))
    assert.ok(Math.abs(wrap(sight - pose.head)) < 0.95, 'he does not look at the ball' + r.where(last))
  }
  t.diagnostic(waits.length + ' runners set to tag up')
})

test('he goes off the foot on the base, and it lands past the other one', () => {
  const gone = waits.filter((r) => {
    const later = poseAt(r.actor.track, Math.min(r.goes + 1.5, r.actor.track.at(-1)[0])).position
    return off(later, bags[r.from]) > 4
  })
  assert.ok(gone.length, 'nobody goes after the catch')
  for (const r of gone) {
    const { foot } = tagUp(r.play, r.actor, r.contact, base)
    const [rear, front] = foot < 0 ? [0, 1] : [1, 0]
    const still = r.pose(r.goes - 0.05)
    assert.ok(r.pose(r.goes).legs[rear].ankle.distanceTo(still.legs[rear].ankle) < 0.05, 'he leaves before the recording does' + r.where(r.goes))
    // Until the back shoe has gone past it, the front one stays where it is.
    let t = r.goes
    const ahead = (leg) => leg.ankle.clone().sub(still.pelvis).dot(forward(r.line))
    for (; t < r.goes + 1; t += 1 / 120) {
      const { legs } = r.pose(t)
      if (ahead(legs[rear]) > ahead(legs[front])) break
      const shoe = legs[front].ankle.clone().sub(still.legs[front].ankle).setZ(0)
      assert.ok(shoe.length() < 0.2, 'the front shoe goes first' + r.where(t))
    }
    assert.ok(t < r.goes + 1, 'he does not step past his front foot' + r.where(t))
  }
})

test('a runner who stays comes up a little and keeps both shoes down', () => {
  const stay = waits.filter((r) => Math.min(r.goes, r.play.duration) > r.caught + 1.5)
  assert.ok(stay.length, 'nobody stays on his base after the catch')
  for (const r of stay) {
    const { foot } = tagUp(r.play, r.actor, r.contact, base)
    const low = r.pose(r.caught - 0.05).pelvis.z
    for (let t = r.caught + 1.2; t < Math.min(r.goes - 0.3, r.play.duration, r.caught + 4); t += 0.2) {
      const pose = r.pose(t)
      const front = pose.legs[foot < 0 ? 1 : 0]
      assert.ok(front.ankle.z < 0.105, `his front shoe floats (${front.ankle.z.toFixed(3)} m)` + r.where(t))
      assert.ok(pose.pelvis.z > low + 0.03, 'he does not come up' + r.where(t))
    }
  }
})

test('he turns and gets down without a jerk', () => {
  for (const r of waits) {
    let before = r.pose(r.back - 0.6)
    for (let t = r.back - 0.6; t < Math.min(r.goes + 1, r.play.duration); t += 1 / 60) {
      const pose = r.pose(t)
      assert.ok(Math.abs(wrap(pose.chest - before.chest)) < 0.16, 'his chest jumps round' + r.where(t))
      assert.ok(Math.abs(pose.pelvis.z - before.pelvis.z) < 0.03, 'his hips jump' + r.where(t))
      before = pose
    }
  }
})

test('a shoe with its toe on the base comes up before he steps off it into the stance', (t) => {
  let near = 0
  for (const r of waits) {
    const { foot, from, quick } = tagUp(r.play, r.actor, r.contact, base)
    const { timing, events } = review(r.play)
    const shoe = (at) => {
      const leg = playerPose(r.play, r.actor, at, timing.contact, events, base).legs[foot < 0 ? 1 : 0]
      const low = leg.ankle.z
      fitToBase(leg, base)
      return { ankle: leg.ankle, low, held: leg.ankle.z - low }
    }
    // The base holds the shoe up where his stride starts. The stride ends on the dirt.
    // A shoe that is on its way up already belongs to his last running step.
    const start = from + 0.09 * quick
    const stands = shoe(start)
    if (stands.held < 0.02 || stands.low > 0.095) continue
    near++
    for (let at = start; at < from + 0.56 * quick; at += 1 / 240) {
      const { ankle, held } = shoe(at)
      const gone = ankle.clone().sub(stands.ankle).setZ(0).length()
      if (gone > 0.05) assert.ok(held < 0.01, `his shoe drags over the edge, ${(1000 * held).toFixed(0)} mm too low` + r.where(at))
    }
  }
  assert.ok(near, 'nobody steps from the base')
  t.diagnostic(near + ' of ' + waits.length + ' step from the base')
})

test('nobody gets set for a ball on the ground or after the catch', () => {
  const late = runners.filter((r) => r.caught && r.back > r.caught)
  const ground = runners.filter((r) => {
    for (let t = r.contact + 0.1; t < r.back; t += 0.02) if (ballAt(r.play.ball, t).z < 0.1) return true
    return false
  })
  assert.ok(late.length && ground.length, 'no such runner in the games')
  for (const r of [...late, ...ground])
    assert.equal(tagUp(r.play, r.actor, r.contact, base), null, 'he is set' + r.where(r.back))
})

test('at third the left foot is on the base, and the right one for a ball down the left-field line', () => {
  const third = waits.filter((r) => r.from === 3)
  assert.ok(third.length, 'nobody tags at third')
  for (const r of third) {
    // The same wait with the ball hit somewhere else.
    const hit = (x, y) => {
      const { actor, play, contact, caught } = r
      const ball = [[contact, [0, 0, 1], [0, 0, 0]], [(contact + caught) / 2, [x / 2, y / 2, 25], [0, 0, 0]], [caught, [x, y, 1.5], [0, 0, 0]]]
      return tagUp({ ...play, ball }, { ...actor, track: [...actor.track] }, contact, base)
    }
    assert.equal(hit(0, 100).foot, -1, 'center field' + r.where(r.back))
    assert.equal(hit(-75, 60).foot, 1, 'the left-field line' + r.where(r.back))
  }
})
