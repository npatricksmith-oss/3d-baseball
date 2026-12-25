import test from 'node:test'
import assert from 'node:assert/strict'
import { stagedPlay, momentAt } from './moment.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { answerAt, callAt, SIGN, signPlan } from './signs.js'
import { leavesSign } from './delivery.js'
import { playStart, shakesOff } from './swing.js'

// Every pitch and pickoff throw of whole games (#233).
const plays = [1, 2, 3].map(wholeGame).flatMap(({ plays, park }) =>
  plays.map((recorded, i) => {
    const play = stagedPlay(recorded, park, plays[i + 1])
    const man = (number) => play.actors.find((a) => a.fielding && (a.id & 127) === number)
    const [pitcher, catcher] = [man(1), man(2)]
    const info = review(play)
    return {
      play, pitcher, catcher, sign: signPlan(play), name: `pitch ${play.index} (${play.summary})`,
      empty: play.pitch.call !== 'Pickoff' && play.pitch.before.bases.every((id) => id == null),
      pose: (t, actor) => momentAt(play, t, info, park).poseOf(actor),
    }
  }))
const step = 1 / 60

test('the catcher calls every pitch and the pitcher answers before he starts to move', () => {
  assert.ok(plays.some((p) => p.empty) && plays.some((p) => !p.empty))
  for (const { play, pitcher, sign, name } of plays) {
    assert.ok(sign, `no sign: ${name}`)
    assert.ok(sign.pace > 0.75, `a sign in a hurry, ${sign.pace.toFixed(2)}: ${name}`)
    const leaves = leavesSign(play, pitcher, profile(pitcher))
    const done = sign.start + sign.pace * ((sign.rounds - 1) * SIGN.again + SIGN.nod[1])
    assert.ok(done <= leaves + 1e-6, `he moves before he has nodded: ${name}`)
    // Nothing of it is left when the picture starts or the pitcher goes.
    for (const t of [playStart(play), leaves, 0]) {
      const { hold } = callAt(play, t), { down, side } = answerAt(play, t)
      assert.ok(hold < 0.01 && Math.abs(down) < 0.01 && Math.abs(side) < 0.01, `a sign left at ${t.toFixed(2)} s: ${name}`)
    }
  }
})

test('he presses the keypad on his glove forearm with his bare hand', () => {
  for (const { sign, catcher, pose, name } of plays) {
    const at = sign.start + sign.pace * SIGN.presses[1]
    const { arms, gloveArm } = pose(at, catcher)
    const [glove, bare] = [arms[gloveArm], arms[1 - gloveArm]]
    const gap = bare.hand.distanceTo(glove.elbow.clone().lerp(glove.hand, 0.5))
    assert.ok(gap < 0.24, `his hand is ${gap.toFixed(2)} m from his forearm: ${name}`)
  }
})

test('now and then the pitcher shakes his head, and the catcher calls another pitch', () => {
  const empty = plays.filter((p) => p.empty)
  const shaken = empty.filter((p) => p.sign.rounds === 2)
  assert.ok(shaken.length, 'nobody shook his head')
  const share = shaken.length / empty.length
  assert.ok(share > 0.02 && share < 0.13, `${(100 * share).toFixed(0)}% of the signs`)
  for (const { play, sign, pitcher, pose, name } of empty) {
    assert.equal(sign.rounds === 2, shakesOff(play), name)
    const heads = []
    for (let s = SIGN.shake[0]; s < SIGN.shake[1]; s += step) heads.push(pose(sign.start + sign.pace * s, pitcher).head)
    const turns = Math.max(...heads) - Math.min(...heads)
    if (sign.rounds === 2) assert.ok(turns > 0.3, `no shake to see, ${turns.toFixed(2)}: ${name}`)
    else assert.ok(turns < 0.15, `he shakes his head at a sign he takes, ${turns.toFixed(2)}: ${name}`)
  }
})

test('the hands and heads of a sign move smoothly', () => {
  for (const { sign, catcher, pitcher, pose, name } of plays) {
    let last
    for (let t = sign.start; t < sign.start + 2.1 && t < -0.6; t += step) {
      const c = pose(t, catcher), p = pose(t, pitcher)
      if (last) {
        for (const i of [0, 1]) {
          const speed = c.arms[i].hand.distanceTo(last.c.arms[i].hand) / step
          assert.ok(speed < 7, `a hand at ${speed.toFixed(1)} m/s, ${t.toFixed(2)} s: ${name}`)
        }
        const nod = Math.abs(p.look - last.p.look) / step
        assert.ok(nod < 4, `his head at ${nod.toFixed(1)} rad/s, ${t.toFixed(2)} s: ${name}`)
      }
      last = { c, p }
    }
  }
})
