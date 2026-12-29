import test from 'node:test'
import assert from 'node:assert/strict'
import { exportReplay, wholeGame } from './replay-fixtures.js'
import { stagedPlay } from './moment.js'
import { onDeck } from './hitter-walk.js'
import { breakPose, isSideChange, moverMotion, sideChangePlan, sideChangeState } from './side-change.js'

test('visible incoming fielders leave room on both dugout flights in every park', ctx => {
  const game = wholeGame(1)
  const { plays } = game
  // Use the same two changes everywhere, one in each direction with a bat coming back.
  const changes = new Map()
  for (const [i, play] of plays.entries()) {
    if (!isSideChange(play, plays[i + 1])) continue
    const side = play.pitch.before.top
    if (!changes.has(side) && onDeck(plays, i, play, game.park)) changes.set(side, i)
    if (changes.size === 2) break
  }
  assert.equal(changes.size, 2)
  let pairs = 0, closest = Infinity
  for (const id of [...Array(30).keys(), undefined]) {
    const { park } = exportReplay(1, null, id)
    for (const i of changes.values()) {
      const play = stagedPlay(plays[i], park, plays[i + 1])
      const deck = onDeck(plays, i, play, park)
      assert.ok(deck)
      const plan = sideChangePlan(play, plays[i + 1], park, { deck })
      const d = plan.specs[plan.nextFielding]
      const flights = new Set()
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
            flights.add(flight(a))
            const gap = Math.min(...['pelvis', 'neck'].map(key => poses[j][key].distanceTo(poses[k][key])))
            assert.ok(gap > .55, park.name + ' fielders ' + a.actor.id + '/' + visible[k].actor.id + ' at ' + t + ' s, ' + gap + ' m')
            closest = Math.min(closest, gap)
            pairs++
          }
        }
      }
      assert.equal(flights.size, 2, park.name)
    }
  }
  ctx.diagnostic(pairs + ' visible pairs, minimum hip or neck separation ' + closest + ' m')
})
