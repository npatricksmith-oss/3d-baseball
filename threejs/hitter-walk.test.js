import assert from 'node:assert/strict'
import test from 'node:test'
import { Vector3 as V } from 'three'
import { across, turn } from './axes.js'
import { asDrawn } from './bat-hold.js'
import { soleHeight } from './legs.js'
import { framing, shotAt } from './camera.js'
import { moverMotion } from './change-steps.js'
import { onDeckCircle } from './dugouts.js'
import { STRUCK_OUT_MPS, deckPlace, deckPose, onDeck, stanceOf, strikeoutWalk, struckOut } from './hitter-walk.js'
import { momentAt, stagedPlay } from './moment.js'
import { breakAfter, breakPlan, isNextHitter, isPitchingChange } from './pitching-change.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { breakPose, isSideChange, sideChangeState } from './side-change.js'

// The next hitter and his bat (#235), found by what happens in whole games.
const games = await wholeGames([1, 3])
const steps = games.flatMap(({ plays, park }) => plays.flatMap((raw, i) => {
  if (!plays[i + 1] || plays[i + 1].batter === raw.batter) return []
  const play = stagedPlay(raw, park, plays[i + 1])
  return [{ plays, park, i, play, next: plays[i + 1], plan: breakAfter(plays, i, play, park, { hitters: true }) }]
}))
const walks = steps.filter((s) => s.plan.walkUp && !s.plan.pitchers)
const halves = steps.filter((s) => isSideChange(s.play, s.next))
const outs = steps.filter((s) => struckOut(s.play))

const here = (m, t) => !(m.hideBeforeDepart && t < m.depart) && !(!m.stayAfterArrive && t >= m.arrive)
const world = (pose, v) => new V(v.x * pose.mirror, v.y, v.z)
// The bat from just above the knob to the tip.
function batOf(pose) {
  const { position, rotation } = pose.carriedBat
  const way = new V(1, 0, 0).applyQuaternion(rotation)
  return [0.05, 0.86].map((d) => position.clone().addScaledVector(way, d))
}
function gap([a, b], [c, d]) {
  let least = Infinity
  const line = d.clone().sub(c)
  for (let i = 0; i <= 20; i++) {
    const p = a.clone().lerp(b, i / 20)
    const along = Math.min(1, Math.max(0, p.clone().sub(c).dot(line) / line.lengthSq()))
    least = Math.min(least, p.distanceTo(c.clone().addScaledVector(line, along)))
  }
  return least
}
const legs = (pose) => pose.legs.flatMap(({ knee, ankle }) => [
  [knee, pose.pelvis.clone().lerp(knee, 0.35)], [knee, ankle]].map((bone) => bone.map((v) => world(pose, v))))
// A bat's own radius and a thigh's.
const CLEAR_M = 0.12

test('a new hitter walks from the on-deck circle to his box with the bat in his hands', (t) => {
  assert.ok(walks.length && halves.length && outs.length, `${walks.length} ${halves.length} ${outs.length}`)
  for (const { plays, park, i, play, next, plan } of walks) {
    const { walkUp } = plan
    const hitter = next.actors.find((a) => a.id === next.batter)
    assert.ok(isNextHitter(play, next))
    assert.equal(walkUp.actor.playerId, hitter.playerId)
    const deck = onDeck(plays, i, play, park)
    assert.equal(deck.actor.playerId, hitter.playerId, 'he is the man who waited there')
    if (!deck.dodge) assert.ok(walkUp.from.distanceTo(onDeckCircle(walkUp.team, park)) < 0.01)
    assert.ok(walkUp.to.distanceTo(new V(...hitter.track[0][1]).setZ(0)) < 0.01)
    assert.ok(plan.duration < 16, `${plan.duration} s`)
    assert.equal(breakPlan(play, next, park), null, 'only a viewer that shows every pitch has the walk')
  }
  t.diagnostic(`${walks.length} hitters, ${(walks.reduce((s, w) => s + w.plan.duration, 0) / walks.length).toFixed(1)} s on average`)
})

test('the belt stays level enough and the shoes have room as he walks up with the bat', ctx => {
  let checked = 0
  for (const { plan } of walks) {
    const mover = plan.walkUp
    const shift = [], yaw = [], roll = [], lanes = []
    // Leave the turn out of the circle and the turn into his stance out
    // of the belt swing. Measure across his route, even on a bend.
    for (let t = mover.depart + 1; t < mover.arrive - 1; t += 1 / 60) {
      const { position, course } = moverMotion(mover, t)
      const { pelvis, hips, legs } = asDrawn(breakPose(mover, t, plan))
      const belt = legs[1].hip.clone().sub(legs[0].hip)
      shift.push(pelvis.clone().sub(position).dot(across(course)))
      yaw.push(turn(course, hips, 1) - course)
      roll.push(Math.atan2(belt.z, Math.hypot(belt.x, belt.y)))
      for (const { ankle, toe, heel } of legs)
        if (ankle.z - soleHeight(heel) < 1e-6)
          lanes.push(Math.abs(ankle.clone().sub(position).dot(across(toe))))
    }
    if (shift.length < 90) continue
    const span = values => Math.max(...values) - Math.min(...values)
    assert.ok(span(shift) > 0.025 && span(shift) < 0.05)
    assert.ok(span(yaw) > 0.04 && span(yaw) < 0.18)
    assert.ok(span(roll) > 0.1 && span(roll) < 0.23)
    const lane = lanes.sort((a, b) => a - b)[Math.floor(lanes.length / 2)]
    assert.ok(lane > 0.063 && lane < 0.09)
    checked++
  }
  assert.ok(checked)
  ctx.diagnostic(`${checked} walks to the plate`)
})

test('the bat stays clear of his legs and of the catcher, and moves without a jump', () => {
  for (const { plan, i } of [...walks, ...halves]) {
    const catcher = plan.movers.find((m) => /^(shift|enter)-fielder$/.test(m.kind) && (m.actor.id & 127) === 2)
    for (const mover of plan.movers.filter((m) => m.pose && !m.actor.fielding)) {
      let last = null
      for (let t = 0; t < plan.duration; t += 1 / 30) {
        if (!here(mover, t)) { last = null; continue }
        const pose = breakPose(mover, t, plan)
        const bat = batOf(pose)
        for (const bone of legs(pose)) assert.ok(gap(bat, bone) > CLEAR_M, `play ${i} ${mover.kind} ${t.toFixed(2)} s: ${gap(bat, bone)}`)
        if (catcher && here(catcher, t)) {
          const at = moverMotion(catcher, t).position
          const near = gap(bat, [at.clone().setZ(0.4), at.clone().setZ(1.7)])
          // His chest and the bat together are about 0.3 m from the middle.
          assert.ok(near > 0.4, `play ${i} ${mover.kind} ${t.toFixed(2)} s: ${near} m from the catcher`)
        }
        for (const arm of pose.arms) for (const v of [arm.hand, arm.elbow]) assert.ok(Number.isFinite(v.x + v.y + v.z))
        if (last) {
          const speed = Math.max(...bat.map((p, k) => p.distanceTo(last[k]))) * 30
          // Quicker only as he brings it back from his swing.
          assert.ok(speed < (mover.kind === 'exit-runner' && t < mover.depart ? 16 : 8), `play ${i} ${mover.kind} ${t.toFixed(2)} s: the bat jumps, ${speed} m/s`)
        }
        last = bat
      }
    }
  }
})

test('he sets his feet and his grip before the pitch, and the next play starts from there', () => {
  let checked = 0
  for (const { plan, next, park } of walks) {
    const stance = stanceOf(next, park.base)
    // Before his first pitch the pitcher can throw to a base. That play does not record him at bat.
    if (!stance) {
      assert.equal(next.pitch.call, 'Pickoff')
      continue
    }
    checked++
    const pose = breakPose(plan.walkUp, plan.duration, plan)
    const { pose: ready } = stance
    assert.equal(pose.mirror, ready.mirror)
    assert.ok(pose.pelvis.distanceTo(ready.pelvis) < 0.005)
    for (const k of [0, 1]) {
      assert.ok(pose.legs[k].ankle.distanceTo(ready.legs[k].ankle) < 0.005, 'his feet')
      assert.ok(pose.arms[k].hand.distanceTo(ready.arms[k].hand) < 0.03, 'his hands')
    }
  }
  assert.ok(checked > 60, `${checked} hitters`)
})

test('after a strikeout he walks slowly to his dugout with the bat', () => {
  for (const { play, park, i } of outs) {
    const walk = strikeoutWalk(play, park)
    const { mover, pose, home } = walk
    const dugout = ownSide(mover)
    assert.ok(mover.speed <= 1.9 && (play.pitch.after.outs >= 3 || play.pitch.after.top !== play.pitch.before.top || mover.speed === STRUCK_OUT_MPS))
    assert.equal(Math.sign(mover.to.x), dugout, 'his own dugout')
    // The play and the walk are one movement: no jump where one takes over from the other.
    const info = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const poseAt = (t) => momentAt(play, t, info, park).poseOf(hitter)
    for (const at of [walk.from, home, mover.depart]) {
      const [a, b] = [poseAt(at - 0.001), poseAt(at + 0.001)]
      assert.ok(world(a, a.pelvis).distanceTo(world(b, b.pelvis)) < 0.03, `play ${i} at ${at}`)
      for (const k of [0, 1]) assert.ok(a.arms[k].hand.distanceTo(b.arms[k].hand) < 0.05, `play ${i} at ${at}: hand ${k}`)
    }
    assert.ok(poseAt(mover.depart + 3).carriedBat && poseAt(mover.depart + 3).pelvis.distanceTo(poseAt(home).pelvis) > 2)
    let last = poseAt(walk.from)
    for (let t = walk.from; t < mover.depart + 3; t += 1 / 60) {
      const now = poseAt(t)
      for (const key of ['pelvis', 'neck'])
        assert.ok(world(now, now[key]).distanceTo(world(last, last[key])) < (key === 'neck' ? 0.14 : 0.06), `play ${i} ${t.toFixed(2)} s: he jumps`)
      last = now
    }
    for (let t = home; t < mover.depart + 3; t += 1 / 30)
      for (const bone of legs(pose(t))) assert.ok(gap(batOf(pose(t)), bone) > CLEAR_M, `play ${i} ${t.toFixed(2)} s`)
  }
})
const ownSide = (mover) => (mover.team ? 1 : -1)

test('the man on deck is nobody else on the field and gets out of the way of the play', (t) => {
  let dodges = 0
  for (const { plays, park } of games) for (const [i, raw] of plays.entries()) {
    const play = stagedPlay(raw, park, plays[i + 1])
    const deck = onDeck(plays, i, play, park)
    assert.ok(deck, `nobody on deck at play ${i}`)
    assert.equal(deck.team, (play.batter >> 8) & 1)
    assert.ok(play.actors.every((a) => a.playerId !== deck.actor.playerId && a.id !== deck.actor.id))
    if (deck.dodge) dodges++
    const { pelvis, carriedBat, mirror } = deckPose(deck, play.duration)
    assert.ok(carriedBat)
    if (!deck.dodge) assert.ok(new V(pelvis.x * mirror, pelvis.y, 0).distanceTo(deck.spot) < 0.3)
  }
  t.diagnostic(`${dodges} times`)
})

test('the man on deck stays there when a new pitcher comes in and the same hitter is up', () => {
  // The computer changes its pitcher between hitters, but a manager can do it at any time.
  // Give the pitcher of the next pitch another name.
  for (const { plays, park } of games) {
    const same = plays.flatMap((raw, i) => plays[i + 1]?.batter === raw.batter && !isSideChange(raw, plays[i + 1]) ? [i] : [])
    assert.ok(same.length, 'no hitter sees two pitches')
    for (const i of same) {
      const changed = plays.with(i + 1, { ...plays[i + 1], actors: plays[i + 1].actors.map((a) =>
        a.fielding && (a.id & 127) === 1 ? { ...a, playerId: 99999 } : a) })
      const play = stagedPlay(plays[i], park, changed[i + 1])
      assert.ok(isPitchingChange(play, changed[i + 1]))
      const plan = breakAfter(changed, i, play, park)
      const deck = onDeck(changed, i, play, park)
      const men = plan.movers.filter((m) => m.actor.playerId === deck.actor.playerId)
      assert.deepEqual(men.map((m) => m.kind), ['stay-deck'], `play ${i}`)
      for (const at of [0, plan.duration / 2, plan.duration]) {
        assert.ok(sideChangeState(plan, at).active.includes(men[0]))
        const { pelvis, mirror } = breakPose(men[0], at, plan)
        assert.ok(new V(pelvis.x * mirror, pelvis.y, 0).distanceTo(deckPlace(deck)) < 0.3)
      }
    }
  }
})

test('between halves the leadoff man comes out of the dugout with his bat, never twice on the field (#692)', () => {
  for (const { plan, next, i } of halves) {
    const leadoff = plan.movers.find((m) => m.kind === 'enter-batter')
    const dugout = plan.specs[leadoff.team]
    assert.ok(leadoff.from.clone().sub(dugout.mid).dot(dugout.out) > 0, 'he starts inside his dugout')
    assert.ok(leadoff.hideBeforeDepart && breakPose(leadoff, leadoff.depart + 1, plan).carriedBat)
    assert.equal(leadoff.actor.id, next.batter)
    for (let t = 0; t < plan.duration; t += 0.1) {
      const ids = sideChangeState(plan, t).active.filter((m) => !m.kind.endsWith('coach')).map((m) => m.actor.playerId)
      assert.equal(new Set(ids).size, ids.length, `play ${i} ${t.toFixed(1)} s`)
    }
  }
  for (const { plan, i } of walks) for (let t = 0; t < plan.duration; t += 0.2) {
    const ids = sideChangeState(plan, t).active.filter((m) => !m.kind.endsWith('coach')).map((m) => m.actor.playerId)
    assert.equal(new Set(ids).size, ids.length, `play ${i} ${t.toFixed(1)} s`)
  }
})

test('Broadcast follows the next hitter to the plate', () => {
  for (const { play, plan, park } of walks) for (const share of [0.6, 0.8, 1]) {
    const since = share * plan.duration
    const shot = shotAt('broadcast', play.duration + since, null, [], play, plan)
    assert.equal(shot.mode, 'broadcast-batter')
    const { position, target, fov } = framing(play, play.duration, shot, 16 / 9, [], { base: park.base, park })
    const man = moverMotion(plan.walkUp, since).position.setZ(0.95)
    const off = target.clone().sub(position).angleTo(man.sub(position)) * 180 / Math.PI
    assert.ok(off < fov / 2, `${off} degrees off with a lens of ${fov}`)
  }
})

test('strike three cuts once between moving hitters and never frames the gap (#934)', () => {
  const calls = new Set()
  let changes = 0
  for (const { play, plan, park, next } of outs) {
    if (isSideChange(play, next)) {
      assert.equal(shotAt('broadcast', play.duration + .1, null, [], play, plan).mode, 'broadcast-change')
      changes++
      continue
    }
    if (!plan.walkUp || plan.pitchers) continue
    const { walkUp, struck } = plan
    calls.add(play.pitch.call)
    const shots = new Set()
    let previous
    for (let since = .01; since < plan.duration; since += .05) {
      const t = play.duration + since
      const shot = shotAt('broadcast', t, null, [], play, plan)
      assert.equal(shot.mode, 'broadcast-batter')
      assert.equal(shotAt('stands-home', t, null, [], play, plan).mode, 'stands-home')
      const man = shot.index ? walkUp : struck
      if (man === walkUp) assert.ok(since >= walkUp.depart)
      else assert.ok(since < struck.arrive)
      assert.ok(shot.at.distanceTo(moverMotion(man, since).position) < .001)
      if (previous && previous.index !== shot.index) {
        assert.equal(previous.index, 0)
        assert.notEqual(previous.dugout, shot.dugout)
      }
      shots.add(shot.index)
      for (const aspect of [16 / 9, 9 / 16]) {
        const { position, target, fov } = framing(play, t, shot, aspect, [], { base: park.base, park })
        const forward = target.clone().sub(position)
        for (const height of [0, 2.1]) {
          const point = shot.at.clone().setZ(height).sub(position)
          assert.ok(forward.angleTo(point) < fov * Math.PI / 360)
        }
      }
      previous = shot
    }
    assert.deepEqual([...shots], [0, 1])
  }
  assert.ok(changes > 0)
  assert.ok(calls.has('CalledStrike') && calls.has('SwingingStrike'))
})
