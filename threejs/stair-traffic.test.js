import test from 'node:test'
import assert from 'node:assert/strict'
import { exportReplay, wholeGame } from './replay-fixtures.js'
import { stagedPlay } from './moment.js'
import { onDeck } from './hitter-walk.js'
import { breakPose, isSideChange, moverMotion, sideChangePlan, sideChangeState } from './side-change.js'

test('visible incoming fielders leave room on both dugout flights in every park', ctx => {
  const game = wholeGame(1)
  const { plays } = game
  const changes = plays.flatMap((play, i) => isSideChange(play, plays[i + 1]) ? [i] : [])
  assert.ok(changes.length > 0)
  assert.equal(new Set(changes.map(i => plays[i].pitch.before.top)).size, 2)
  let pairs = 0, closest = Infinity
  for (const id of [...Array(30).keys(), undefined]) {
    const { park } = exportReplay(1, null, id)
    const flights = new Set()
    for (const i of changes) {
      const play = stagedPlay(plays[i], park, plays[i + 1])
      const deck = onDeck(plays, i, play, park)
      const plan = sideChangePlan(play, plays[i + 1], park, { deck })
      const d = plan.specs[plan.nextFielding]
      const flight = m => Math.sign(m.from.clone().sub(d.mid).dot(d.along))
      const men = plan.movers.filter(m => m.kind === 'enter-fielder')
      const end = Math.max(...men.map(m => m.depart)) + 4
      for (let t = 0; t < end; t += 1 / 30) {
        const visible = sideChangeState(plan, t).active.filter(m => m.kind === 'enter-fielder' &&
          moverMotion(m, t).position.clone().sub(d.mid).dot(d.out) > -1.5)
        if (visible.length < 2) continue
        const poses = visible.map(m => breakPose(m, t, plan))
        for (const [j, a] of visible.entries()) {
          for (let k = 0; k < j; k++) {
            if (flight(a) !== flight(visible[k])) continue
            flights.add(plan.nextFielding + ':' + flight(a))
            const gap = Math.min(...['pelvis', 'neck'].map(key => poses[j][key].distanceTo(poses[k][key])))
            assert.ok(gap > .55, park.name + ' fielders ' + a.actor.id + '/' + visible[k].actor.id + ' at ' + t + ' s, ' + gap + ' m')
            closest = Math.min(closest, gap)
            pairs++
          }
        }
      }
    }
    assert.equal(flights.size, 4, park.name)
  }
  ctx.diagnostic(changes.length + ' changes per park, ' + pairs + ' visible pairs, minimum hip or neck separation ' + closest + ' m')
})
