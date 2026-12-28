import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { missedDives } from './events.js'
import { divesFor } from './fielder-dive.js'
import { flyHands, gloveAt } from './fly-hands.js'
import { soleHeight } from './legs.js'
import { angle, forward, turn } from './motion.js'
import { gamesUntil } from './movement-fixtures.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// How an outfielder takes a fly, against MLB replays (MOTION-REFERENCES.md): the
// glove alone, a loose arm, eyes on the ball. The plays are found by what
// happens in them.
const catches = ({ park, plays }) => plays.flatMap((play) => {
  const { timing, events } = review(play)
  if (!timing) return []
  return events.filter((e) => e.actor.fielding && e.form).map((event) => ({
    name: `play ${play.index}`, play, event, plan: flyHands(event), contact: timing.contact,
    pose: (dt) => playerPose(play, event.actor, event.at + dt, timing.contact, events, park.base),
  }))
})
const kinds = {
  easy: ({ plan }) => plan && !plan.over && !plan.high && plan.run < 0.1 && !plan.throws,
  over: ({ plan }) => plan?.over && !plan.throws,
  low: ({ plan }) => plan?.low > 0.9 && !plan.throws,
  high: ({ plan }) => plan?.high > 0.9 && !plan.over && !plan.throws,
  // Not the man who missed with his dive and takes the loose ball on his knees.
  dive: ({ play, event }) => event.diving && (event.actor.id & 127) >= 7 &&
    !missedDives(play).some((d) => d.actor === event.actor && d.at < event.at && event.at < d.up),
}
const games = await gamesUntil([3, 5, 11], Object.values(kinds).map((is) => (game) => catches(game).some(is)))
const all = games.flatMap(catches)
const find = (kind) => {
  const found = all.filter(kinds[kind])
  assert.ok(found.length, 'no ' + kind)
  return found
}
const glove = (p) => p.arms[p.gloveArm].hand
const bare = (p) => p.arms[1 - p.gloveArm]

test('an outfielder takes an easy fly with the glove alone and leaves it up a moment', (t) => {
  const found = find('easy')
  for (const { name, event, pose } of found) {
    const { stature } = profile(event.actor)
    const now = pose(0)
    assert.ok(glove(now).distanceTo(event.point) < 0.02, name + ' glove off the ball')
    const arm = bare(now)
    assert.ok(arm.hand.z < arm.shoulder.z - 0.45 * stature, name + ' other arm not hanging')
    assert.ok(arm.hand.distanceTo(glove(now)) > 0.4, name + ' two hands')
    // From over his cap it gives down beside his face, and no lower.
    const soon = pose(0.2)
    assert.ok(glove(soon).z > Math.min(event.point.z - 0.2, soon.neck.z + 0.12 * stature), name + ' glove down at once')
    assert.ok(glove(pose(0.95)).z < pose(0.95).neck.z - 0.15, name + ' glove still up')
  }
  t.diagnostic(found.length + ' easy flies')
})

// Play report #1049 and two MLB replays: the ball goes into a glove that is up over his cap. Around the
// catch the glove is on its own side of his face and never in front of his eyes.
test('he takes an easy fly over his cap, with the glove beside his face and not in front of it', (t) => {
  const found = find('easy')
  let over = 0
  for (const { name, event, pose } of found) {
    const { stature } = profile(event.actor)
    for (const dt of [-0.3, -0.2, -0.1, 0, 0.1, 0.2, 0.3]) {
      const now = pose(dt)
      const hand = glove(now).clone().sub(now.neck)
      const ahead = forward(now.chest)
      const beside = Math.abs(hand.x * ahead.y - hand.y * ahead.x)
      // His eyes are 0.14 of his stature above the base of his neck.
      if (hand.z > 0.06 * stature && hand.z < 0.22 * stature)
        assert.ok(beside > 0.12 * stature, `${name} glove in front of his face at ${dt} s`)
    }
    if (glove(pose(0)).z > pose(0).neck.z + 0.22 * stature) over++
  }
  assert.ok(over > found.length / 2, `only ${over} of ${found.length} over his cap`)
  t.diagnostic(`${over} of ${found.length} easy flies taken over the cap`)
})

test('over his shoulder his chin is up and the other arm is out for balance', (t) => {
  const found = find('over')
  for (const { name, event, pose } of found) {
    const now = pose(0)
    // One that is down at his chest he follows with his eyes a little lower.
    assert.ok(now.look > (event.height < 1.7 ? 0.4 : 0.6), `${name} looks up ${now.look.toFixed(2)}`)
    const arm = bare(now)
    assert.ok(arm.hand.clone().sub(arm.shoulder).setZ(0).length() > 0.4 * profile(event.actor).stature, name + ' arm tucked in')
  }
  t.diagnostic(found.length + ' over the shoulder')
})

test('on a low one on the run the glove swings on under him and comes up in front', (t) => {
  const found = find('low')
  for (const { name, pose } of found) {
    const from = (dt) => {
      const p = pose(dt)
      return glove(p).clone().sub(p.neck).dot(forward(p.hips))
    }
    assert.ok(from(0.25) < from(0) - 0.35, name + ' no swing')
    assert.ok(from(0.6) > from(0.25) + 0.35, name + ' glove stays under him')
    const p = pose(0.12)
    const arm = bare(p)
    assert.ok(arm.hand.clone().sub(arm.shoulder).dot(forward(p.hips)) < 0, name + ' other arm not back')
  }
  t.diagnostic(found.length + ' low ones')
})

test('for a ball far over his head he leans away under the glove', (t) => {
  const found = find('high')
  for (const { name, pose } of found) {
    const p = pose(0.15)
    const trunk = p.neck.clone().sub(p.pelvis)
    assert.ok(trunk.dot(glove(p).clone().sub(bare(p).shoulder).setZ(0).normalize()) < 0, name + ' no lean')
  }
  t.diagnostic(found.length + ' high ones')
})

test('he dives off one foot, both arms out, and his legs come up as he lands', (t) => {
  const found = find('dive')
  for (const { name, play, event, pose } of found) {
    const foot = (dt) => pose(dt).legs.map((leg) => leg.ankle.z - soleHeight(leg.pitch ?? leg.heel))
    assert.ok(Math.min(...foot(-0.24)) < 0.06, name + ' in the air too soon')
    const now = pose(0)
    assert.ok(now.pelvis.z > 0.35, name + ' slides on his belly')
    const front = forward(now.chest)
    assert.ok(bare(now).hand.clone().sub(bare(now).shoulder).dot(front) > 0.25, name + ' one arm')
    const [dive] = divesFor(play, event.actor, review(play).events)
    const highest = Math.max(...[0.3, 0.36, 0.42].flatMap((dt) => pose(dt).legs.map((leg) => leg.ankle.z)))
    if (dive?.speed > 4) assert.ok(highest > 0.45, `${name} legs stay down ${highest.toFixed(2)}`)
  }
  t.diagnostic(found.length + ' dives')
})

test('going back for a fly he first keeps his eyes on the ball over his shoulder', (t) => {
  let back = 0
  for (const { name, play, event, contact, pose } of all) {
    if (!event.caughtInAir || (event.actor.id & 127) < 7 || event.at < contact + 3) continue
    const at = contact + 0.8
    const p = pose(at - event.at)
    const { position } = poseAt(event.actor.track, at)
    const ball = angle(ballAt(play.ball, at).sub(position))
    const away = Math.abs(turn(0, p.hips - ball, 1))
    if (away < 1.6 || away > 2.3) continue
    back++
    // His eyes turn the last part of the way.
    assert.ok(Math.abs(turn(0, p.head - ball, 1)) < 0.95, `${name} looks away`)
  }
  assert.ok(back, 'nobody went back')
  t.diagnostic(back + ' went back')
})

test('he breaks the short way from his ready stance, whatever his first centimetres do', (t) => {
  let turned = 0
  for (const { name, play, event, contact, pose } of all) {
    if (!event.caughtInAir || (event.actor.id & 127) < 7 || event.at < contact + 2) continue
    const at = (u) => pose(contact + u - event.at).hips
    const before = at(0)
    let far = 0
    // He has turned by 0.6 s. After that his route can bend, which is not part of this turn.
    for (let u = 0.1; u < 0.65; u += 0.1) far = Math.max(far, Math.abs(at(u) - before))
    if (far > 1) turned++
    // Straight back is half round, and he can go a little past it.
    assert.ok(far < 3.5, `${name} goes ${far.toFixed(1)} rad round`)
  }
  assert.ok(turned, 'nobody turned to run')
  t.diagnostic(turned + ' turned')
})

test('a quick throw after a high catch does not snap the glove down', () => {
  const from = [0.05, 0.2, 0.55]
  for (const pace of [0.02, 0.1, 0.3, 0.5, 0.8, 1])
    for (const [across, up] of [[0, 0], [0, 1], [1, 1]]) {
      const plan = { hang: 0.3 * pace, end: 0.92 * pace, low: 0, over: 0, across, up, throws: true }
      let last = gloveAt(plan, 0, from)
      for (let dt = 1 / 60; dt < 1.2; dt += 1 / 60) {
        const now = gloveAt(plan, dt, from)
        const step = Math.hypot(...now.map((v, i) => v - last[i]))
        assert.ok(step < 0.25, `pace ${pace}: the glove moves ${step.toFixed(2)} of his height in one picture at ${dt.toFixed(2)} s`)
        last = now
      }
    }
})
