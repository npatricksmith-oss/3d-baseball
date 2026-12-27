import assert from 'node:assert/strict'
import test from 'node:test'
import { Group, Vector3 as V } from 'three'
import { shotAt, framing } from './camera.js'
import { pitcherBanner } from './change-banner.js'
import { bentPath, moverMotion, TURN_TIME } from './change-steps.js'
import { activeBenchCrew, dugoutRoster } from './dugouts.js'
import { soleHeight, studShift } from './legs.js'
import { stagedPlay } from './moment.js'
import { pitchesFrom } from './delivery.js'
import { forward } from './motion.js'
import { drawPenGates, gateOf, penGate } from './pen-gate.js'
import { breakPlan, gateOpen, isPitchingChange, pitchingChangePlan } from './pitching-change.js'
import { exportReplay, wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { isSideChange, sideChangePose, sideChangeState } from './side-change.js'

const games = await wholeGames([1, 2, 3, 4, 5, 6])
const changes = games.flatMap(({ plays, park }) => plays.flatMap((raw, i) => {
  const next = plays[i + 1]
  if (!isPitchingChange(raw, next)) return []
  const play = stagedPlay(raw, park, next)
  return [{ plays, park, raw, play, next, plan: pitchingChangePlan(play, next, park) }]
}))
const pitcher = (play) => play.actors.find((a) => a.fielding && (a.id & 127) === 1)
const here = (m, t) => !(m.hideBeforeDepart && t < m.depart) && !(!m.stayAfterArrive && t >= m.arrive)
const flat = ([x, y]) => new V(x, y, 0)

test('every new pitcher in the middle of an inning gets a walk, and nothing else does (#224)', (t) => {
  assert.ok(changes.length >= 6, `${changes.length} changes`)
  for (const { plays, park } of games) for (const [i, play] of plays.entries()) {
    const next = plays[i + 1]
    if (!next) continue
    const half = isSideChange(play, next)
    const other = pitcher(play).playerId !== pitcher(next).playerId
    assert.equal(isPitchingChange(play, next), !half && other)
    if (!half && !other) assert.equal(breakPlan(play, next, park), null)
  }
  // The average players of the test pool have no ids, so nobody can be told apart.
  const { raw, next, park } = changes[0]
  const nameless = (p) => ({ ...p, actors: p.actors.map(({ playerId, ...a }) => a) })
  assert.equal(breakPlan(nameless(raw), nameless(next), park), null)
  t.diagnostic(`${changes.length} changes`)
})

test('the old pitcher walks to his own dugout as himself while the new one comes in through the gate', () => {
  for (const { raw, next, park, plan } of changes) {
    const { old, relief } = plan.pitchers
    const [was, now] = [pitcher(raw), pitcher(next)]
    assert.equal(old.kind, 'exit-fielder')
    assert.equal(relief.kind, 'enter-fielder')
    for (const [mover, man] of [[old, was], [relief, now]]) {
      for (const key of ['playerId', 'number', 'physique']) assert.deepEqual(mover.actor[key], man[key])
      assert.equal(mover.gloveArm, man.throwingSide < 0 ? 1 : 0)
    }
    const dugout = plan.specs[old.team]
    assert.ok(old.to.clone().sub(dugout.mid).dot(dugout.out) > 0, 'he ends inside his dugout')
    assert.ok(old.depart < relief.depart && relief.arrive < plan.duration)
    const gate = gateOf(park, relief.team)
    assert.ok(relief.from.distanceTo(gate.at) < 2)
    assert.ok(relief.to.distanceTo(flat(pitchesFrom(now).toArray())) < 0.6, 'he ends on the rubber')
    // The gate is open as he goes through it, and closed before and after.
    let through = 0
    for (let t = 0; t < plan.duration; t += 0.05) {
      if (!here(relief, t)) continue
      const beyond = moverMotion(relief, t).position.sub(gate.at).dot(gate.out)
      if (Math.abs(beyond) > 0.6) continue
      through++
      assert.equal(gateOpen(plan, t), 1)
    }
    assert.ok(through)
    assert.equal(gateOpen(plan, 0), 0)
    assert.equal(gateOpen(plan, plan.duration), 0)
  }
})

test('everyone else is there once, on the field or on the bench, and ends at his place for the next pitch', () => {
  for (const { plays, play, next, park, plan } of changes) {
    const roster = dugoutRoster(plays)
    for (let t = 0; t <= plan.duration; t += 0.5) {
      const state = sideChangeState(plan, t)
      const ids = state.active.map((m) => m.actor.playerId).filter((id) => id != null)
      assert.equal(new Set(ids).size, ids.length, 'one man twice on the field')
      for (const man of activeBenchCrew(roster, play, park, state.benchOptions))
        assert.ok(man.playerId == null || !ids.includes(man.playerId), `${man.playerId} on the field and the bench`)
    }
    const { active } = sideChangeState(plan, plan.duration)
    const players = active.filter((m) => !m.kind.endsWith('-coach'))
    assert.deepEqual(players.map((m) => m.actor.playerId).sort(), next.actors.map((a) => a.playerId).sort())
    for (const { actor, to } of players)
      assert.ok(to.distanceTo(flat(next.actors.find((a) => a.id === actor.id).track[0][1])) < 1.4, `${actor.id} is out of place`)
  }
})

test('the new pitcher and the umpires keep clear of the men on the field', () => {
  for (const { plan } of changes) {
    const { relief } = plan.pitchers
    for (let t = relief.depart; t < relief.arrive; t += 0.1) {
      const at = moverMotion(relief, t).position
      for (const m of plan.movers)
        if (m !== relief && here(m, t)) assert.ok(at.distanceTo(moverMotion(m, t).position) > 0.9, `he ran into ${m.key}`)
    }
    for (const u of plan.umpires) for (let t = u.out.depart; t < u.back.arrive; t += 0.1) {
      const at = moverMotion(t < u.back.depart ? u.out : u.back, t).position
      for (const m of plan.movers)
        if (here(m, t)) assert.ok(at.distanceTo(moverMotion(m, t).position) > 0.7, `umpire ${u.role} met ${m.key}`)
    }
  }
})

test('a man on a bent way keeps his planted shoes still and his speed even', () => {
  let bent = 0, planted = 0
  for (const { plan } of changes) for (const mover of plan.movers) {
    if (!mover.path) continue
    bent++
    const prev = [null, null]
    for (let t = mover.depart; t < mover.arrive + TURN_TIME; t += 1 / 120) {
      const h = 1e-4
      const step = moverMotion(mover, t + h).position.distanceTo(moverMotion(mover, t - h).position)
      assert.ok(Math.abs(moverMotion(mover, t).speed - step / (2 * h)) < 0.05)
      for (const [k, { ankle, toe, heel }] of sideChangePose(mover, t, plan).legs.entries()) {
        // Not on the dugout steps, which locomotion.test.js looks at.
        const down = Math.abs(ankle.z - soleHeight(heel)) < 1e-6
        const stud = ankle.clone().addScaledVector(forward(toe), -studShift(heel)).setZ(0)
        if (down && prev[k]) {
          assert.ok(stud.distanceTo(prev[k]) < 0.001, `${mover.key} slid ${stud.distanceTo(prev[k])}`)
          planted++
        }
        prev[k] = down ? stud : null
      }
    }
  }
  assert.ok(bent && planted, `${bent} bent ways`)
  const path = bentPath(new V(20, 100, 0), new V(0, 18, 0), 8)
  assert.ok(path.at(0).position.distanceTo(new V(20, 100, 0)) < 1e-9)
  assert.ok(path.at(path.length).position.distanceTo(new V(0, 18, 0)) < 1e-9)
})

test('every club park has a gate in the fence on both sides', () => {
  for (let id = 0; id < 30; id += 3) {
    const { park } = exportReplay(1, 1, id)
    const field = new Group()
    const open = drawPenGates(field, park)
    assert.equal(field.children.length, 2, park.name)
    for (const side of [-1, 1]) {
      const { at, height, out } = penGate(park, side)
      assert.equal(Math.sign(at.x), side)
      assert.ok(Math.min(...park.fence.map((p) => flat(p).distanceTo(at))) < 1.5)
      assert.ok(height > 1.9)
      assert.ok(out.dot(at) > 0)
      open(side, 1)
      const [left, right] = [-1, 1].map((s) => field.getObjectByName(s < 0 ? 'left-pen-gate' : 'right-pen-gate').getObjectByName('leaf').rotation.z)
      assert.ok(side < 0 ? left && !right : right && !left, 'only one gate opens')
    }
    open(undefined, 0)
  }
})

test('Broadcast shows the old pitcher, the gate as it opens, and the old pitcher at his dugout', () => {
  for (const { play, park, plan } of changes) {
    const { events, timing } = review(play)
    const { old, relief } = plan.pitchers
    const look = (since) => {
      const shot = shotAt('broadcast', play.duration + since, timing, events, play, plan)
      const { position, target, fov } = framing(play, play.duration, shot, 16 / 9, events, { base: park.base, park })
      assert.ok(fov > 0.5 && fov <= 50 && position.distanceTo(target) > 1)
      return target.setZ(0)
    }
    for (const since of [0.1, 2, old.arrive - 1]) assert.ok(look(since).distanceTo(moverMotion(old, since).position) < 0.01)
    for (const since of [relief.depart, relief.depart + 1, plan.duration]) {
      if (since >= old.arrive - 4 && since < old.arrive) continue
      assert.ok(look(since).distanceTo(moverMotion(relief, since).position) < 0.01)
    }
  }
})

test('the banner names both pitchers', () => {
  for (const { raw, next, plan } of changes) {
    const { side, code, comesIn, goesOut } = pitcherBanner(raw, next, plan.pitchers, ['AWY', 'HOM'])
    assert.equal(code, side ? 'HOM' : 'AWY')
    assert.equal(comesIn, `#${pitcher(next).number} ${next.pitch.pitcher}`)
    assert.equal(goesOut, `#${pitcher(raw).number} ${raw.pitch.pitcher}`)
  }
})

test('the bench of a play as it is shown has the substitutes, not the men who started', () => {
  let substitutes = 0
  for (const { plays, park } of games) {
    const roster = dugoutRoster(plays)
    for (const [i, raw] of plays.entries()) {
      const play = stagedPlay(raw, park, plays[i + 1])
      const bench = (p) => activeBenchCrew(roster, p, park).map((m) => m.playerId)
      assert.deepEqual(bench(play), bench(raw))
      const starters = roster.teams.flatMap((team) => team.lineup.map((m) => m.playerId))
      if (play !== raw && bench(raw).some((id) => id != null && !starters.includes(id))) substitutes++
    }
  }
  assert.ok(substitutes > 0, 'no substitute sat on a bench')
})
