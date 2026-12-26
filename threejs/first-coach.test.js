// The first-base coach's sign to the batter on his way to first (#262).
import assert from 'node:assert/strict'
import test from 'node:test'
import { review } from './review.js'
import { wholeGames } from './replay-fixtures.js'
import { coachPose, firstCoach, firstCoachBox, firstSignText, thirdCoach } from './third-coach.js'
import { umpireSignals } from './umpires.js'

const signed = []
for (const { park, plays } of await wholeGames([1, 2, 3, 4]))
  for (const play of plays) if (play.firstSign) signed.push({ play, base: park.base })

test('both arms go up to round first, and one circles while the other points to second', () => {
  const seen = { true: 0, false: 0 }
  for (const { play, base } of signed) {
    const { at, go, choice } = play.firstSign
    const { events } = review(play)
    const signals = umpireSignals(play, events, base)
    const pose = (t, coach = firstCoach) => coachPose(play, coach(play), t, base, events, signals)
    const end = choice?.at ?? at + 1.4
    const before = pose(at - 0.05)
    assert.ok(before.arms.every((a) => a.hand.z < before.neck.z), `${play.summary}: arms down before the sign`)
    for (let t = at + 0.25; t < end; t += 0.1) {
      const { arms, neck, pelvis } = pose(t)
      assert.ok(pelvis.clone().setZ(0).distanceTo(firstCoachBox(base)) < 0.01)
      if (!go) {
        assert.ok(arms.every((a) => a.hand.z > neck.z + 0.3), `${play.summary}: both arms up`)
        continue
      }
      const second = pelvis.clone().set(0, Math.SQRT2 * base, 0).sub(pelvis).setZ(0).normalize()
      const points = arms[1].hand.clone().sub(arms[1].shoulder).setZ(0).normalize()
      assert.ok(points.dot(second) > 0.98, `${play.summary}: he points to second`)
      if (t + 0.37 < end)
        assert.ok(arms[0].hand.distanceTo(pose(t + 0.37).arms[0].hand) > 0.75, `${play.summary}: the arm circles`)
    }
    const after = pose(end + 0.31)
    assert.ok(after.arms.every((a) => a.hand.z < after.neck.z + 0.05), `${play.summary}: arms down again`)
    seen[go]++
    // The third-base coach makes none of it.
    const { firstSign, ...plain } = play
    assert.deepEqual(pose(at + 0.3, thirdCoach), coachPose(plain, thirdCoach(plain), at + 0.3, base, events, signals))
  }
  assert.ok(seen.true && seen.false, JSON.stringify(seen))
})

test('the line gives the sign first and the choice only once he has made it', () => {
  let differ = 0
  for (const { play } of signed) {
    const { at, go, choice } = play.firstSign
    assert.equal(firstSignText(play, at - 0.01), null)
    const said = firstSignText(play, at)
    assert.equal(said, go ? 'Coach: go for second' : 'Coach: round first')
    assert.ok(review(play).cues.some((c) => c.name === 'Coach at first' && c.t > at))
    if (!choice) {
      assert.equal(firstSignText(play, at + 1.41), null)
      continue
    }
    assert.ok(choice.at > at)
    assert.equal(firstSignText(play, choice.at - 0.01), said)
    assert.equal(firstSignText(play, choice.at),
      `${said} · Runner ${choice.go ? 'goes on' : 'stays at first'}`)
    assert.equal(firstSignText(play, choice.at + 1.41), null)
    if (choice.go !== go) differ++
  }
  assert.ok(differ, 'some batter goes on by his own look')
})
