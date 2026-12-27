// How a hitter loads, strides, turns and finishes (#231). The ranges come from
// 33 professionals against live pitching (Fortenbaugh 2011), Welch et al. 1995
// and MLB clips: MOTION-REFERENCES.md, "Stance, stride and swing".
import test from 'node:test'
import assert from 'node:assert/strict'
import { leaves } from './bat-drop.js'
import { soleHeight } from './legs.js'
import { struckOut } from './hitter-walk.js'
import { momentAt, stagedPlay } from './moment.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { RETURN } from './return-throw.js'
import { review } from './review.js'
import { swingPose } from './swing.js'

const deg = 180 / Math.PI
const flat = soleHeight(0)
const mean = (list) => list.reduce((sum, v) => sum + v, 0) / list.length
const bend = ({ hip, knee, ankle }) => knee.clone().sub(hip).angleTo(ankle.clone().sub(knee)) * deg

// Every pitch of two games with a hitter in the box, and how he looks at `t`.
const pitches = [1, 2].flatMap((seed) => {
  const { park, plays } = wholeGame(seed)
  return plays.flatMap((raw, i) => {
    const play = stagedPlay(raw, park, plays[i + 1])
    const info = review(play)
    if (!info.batting || play.pitch.hitBatter) return []
    const hitter = play.actors.find((a) => a.id === play.batter)
    return [{ play, info, park, hitter, batting: info.batting, where: `game ${seed}, play ${raw.index}`,
      pose: (t) => swingPose(play, hitter, t, info.batting, park.base) }]
  })
})
// A swing that he tried to stop is in checked-swing.test.js.
const swings = pitches.filter(({ batting }) => !batting.take && !batting.checked && !batting.stopped)
const takes = pitches.filter(({ batting }) => batting.take)
// When his front foot comes down for good.
const lands = ({ pose, batting }) => {
  let at = -0.5
  for (let t = -0.5; t < batting.contact; t += 0.01) if (pose(t).legs[1].ankle.z > flat + 0.005) at = t + 0.01
  return at
}

test('his hips turn before his shoulders, and both are open at contact', () => {
  assert.ok(swings.length > 40, 'only ' + swings.length + ' swings')
  const at = { hips: [], chest: [], most: [], when: [], knee: [], after: [] }
  for (const { pose, batting: { contact }, where } of swings) {
    const hit = pose(contact)
    at.hips.push(hit.hips * deg)
    at.chest.push(hit.chest * deg)
    let most = -Infinity
    let when
    for (let t = contact - 0.25; t < contact; t += 0.01) {
      const p = pose(t)
      const lead = (p.hips - p.chest) * deg
      if (lead > most) [most, when] = [lead, t - contact]
    }
    assert.ok(most > 8 && most < 40, `his hips lead by ${most.toFixed(0)} degrees: ${where}`)
    at.most.push(most)
    at.when.push(when)
    // The front leg straightens and stops his hips.
    at.knee.push(bend(pose(contact - 0.17).legs[1]) - bend(hit.legs[1]))
    at.after.push(bend(pose(contact + 0.075).legs[1]))
    assert.ok(hit.legs[1].ankle.z < flat + 1e-6, `his front foot is up at contact: ${where}`)
  }
  assert.ok(mean(at.hips) > 65 && mean(at.hips) < 90, 'hips at contact ' + mean(at.hips))
  assert.ok(mean(at.chest) > 52 && mean(at.chest) < 85, 'shoulders at contact ' + mean(at.chest))
  assert.ok(mean(at.most) > 14 && mean(at.most) < 30, 'hips lead by ' + mean(at.most))
  assert.ok(mean(at.when) < -0.05, 'the lead is greatest at ' + mean(at.when))
  assert.ok(mean(at.knee) > 10, 'the front knee straightens by ' + mean(at.knee))
  assert.ok(mean(at.after) < 20, 'the front knee just after contact ' + mean(at.after))
})

test('after a miss he finishes with both feet down and does not start for first', () => {
  const misses = swings.filter(({ play, hitter }) => play.pitch.call === 'SwingingStrike' && leaves(hitter.track) == null)
  assert.ok(misses.length > 10, 'only ' + misses.length + ' misses')
  for (const { play, info, park, hitter, batting: { contact, finish }, where } of misses) {
    const pose = (t) => momentAt(play, t, info, park).poseOf(hitter)
    // By then the hips have pulled his back foot along (swing.test.js).
    const planted = pose(contact + 0.2).legs.map(({ ankle }) => ankle.clone())
    for (let t = contact + 0.2; t < finish + RETURN.follow; t += 0.02)
      for (const [i, { ankle }] of pose(t).legs.entries())
        assert.ok(ankle.distanceTo(planted[i]) < 0.05, `his ${i ? 'front' : 'back'} foot leaves its spot at ${t.toFixed(2)} s: ${where}`)
  }
})

test('his eyes go down to the ball and stay there through contact', () => {
  for (const { pose, batting: { contact, finish }, where } of swings) {
    const before = pose(contact - 0.2).look
    const hit = pose(contact)
    const after = pose(contact + 0.06)
    assert.ok(hit.look < before - 0.3, `he does not look down: ${where}`)
    assert.ok(Math.abs(after.look - hit.look) < 0.06 && Math.abs(after.head - hit.head) < 0.12,
      `his head comes up too soon: ${where}`)
    assert.ok(pose(finish).look > hit.look + 0.3, `he never looks up: ${where}`)
  }
})

test('a take and a swing look the same until he decides', () => {
  assert.ok(takes.length > 40, 'only ' + takes.length + ' taken pitches')
  // One hitter, one ball, two decisions.
  for (const one of swings) {
    const { play, hitter, park, pose, batting, where } = one
    const take = { ...batting, take: true }
    const { stance } = profile(hitter)
    for (const t of [-1, -stance.gather, -0.1, 0, 0.1]) {
      if (t > batting.launch - 0.2) continue
      const [a, b] = [pose(t), swingPose(play, hitter, t, take, park.base)]
      assert.ok(a.pelvis.distanceTo(b.pelvis) < 0.05 && a.neck.distanceTo(b.neck) < 0.06, `his body gives it away at ${t}: ${where}`)
      assert.ok(Math.abs(a.hips - b.hips) < 0.1 && Math.abs(a.chest - b.chest) < 0.1, `his turn gives it away at ${t}: ${where}`)
      assert.ok(a.legs[1].ankle.distanceTo(b.legs[1].ankle) < 0.07, `his front foot gives it away at ${t}: ${where}`)
    }
  }
  // In a game he lands at about the same time on both.
  const gap = mean(takes.map(lands)) - mean(swings.map(lands))
  assert.ok(Math.abs(gap) < 0.05, `he lands ${gap.toFixed(3)} s later on a take`)
})

test('after a pitch he did not hit he goes back to his stance without a jump', () => {
  let seen = 0
  for (const { play, info, park, hitter, where } of pitches) {
    // After strike three he walks off (hitter-walk.test.js).
    if (!play.returnThrow || hitter.track.length > 1 || struckOut(play)) continue
    seen++
    const at = (t) => momentAt(play, t, info, park).poseOf(hitter)
    const start = at(-0.6)
    const end = at(info.batting.finish + 1.6)
    for (const i of [0, 1])
      assert.ok(start.legs[i].ankle.distanceTo(end.legs[i].ankle) < 0.04, `a foot is not back in its place: ${where}`)
    let last = at(info.batting.finish)
    for (let t = info.batting.finish; t < info.batting.finish + 1.6; t += 1 / 60) {
      const now = at(t)
      assert.ok(now.pelvis.distanceTo(last.pelvis) < 0.06 && now.neck.distanceTo(last.neck) < 0.14,
        `he jumps at ${t.toFixed(2)}: ${where}`)
      last = now
    }
  }
  assert.ok(seen > 20, 'only ' + seen + ' pitches thrown back')
})

test('each hitter has a stance, a stride and a finish of his own', () => {
  const forms = Array.from({ length: 300 }, (_, i) => profile({ id: 3, playerId: 400 + i }).stance)
  assert.equal(new Set(forms.map((f) => JSON.stringify(f))).size, forms.length)
  const share = (is) => forms.filter(is).length / forms.length
  // Three kinds of stride: MLB clips had 8 high kicks and 7 short steps in 27.
  assert.ok(Math.abs(share((f) => f.lift > 0.25) - 8 / 27) < 0.1)
  assert.ok(Math.abs(share((f) => f.lift < 0.1) - 7 / 27) < 0.1)
  // 10 of the 27 finished with one hand.
  assert.ok(Math.abs(share((f) => f.oneHand) - 10 / 27) < 0.1)
  // He keeps it in the field and on the bases.
  const man = { id: 3, playerId: 412 }
  assert.equal(profile(man).stance, profile({ ...man, id: 133, fielding: true }).stance)
})

test('some finish with one hand and some with two', () => {
  const seen = { one: 0, two: 0 }
  for (const { pose, hitter, batting: { contact, finish }, where } of swings) {
    const { oneHand } = profile(hitter).stance
    for (let t = contact - 0.3; t <= finish; t += 0.02) {
      const [top, bottom] = pose(t).arms
      assert.ok(bottom.grip, `the bottom hand is off the bat: ${where}`)
      if (t < contact + 0.14 || !oneHand) assert.ok(top.grip, `the top hand is off the bat at ${t.toFixed(2)}: ${where}`)
    }
    if (oneHand) assert.ok(!pose(finish).arms[0].grip, `he keeps both hands on the bat: ${where}`)
    seen[oneHand ? 'one' : 'two']++
  }
  assert.ok(seen.one && seen.two, 'all hitters finish the same way')
})
