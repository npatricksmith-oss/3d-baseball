import test from 'node:test'
import assert from 'node:assert/strict'
import { segmentDistance } from './arms.js'
import { bodyCapsules } from './body-tag.js'
import { readPitch } from './catcher.js'
import { stealSlide } from './field-slide.js'
import { impacts } from './impacts.js'
import { gamesUntil } from './movement-fixtures.js'
import { across, forward } from './motion.js'
import { momentAt, stagedPlay } from './moment.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'
import { umpireSignals } from './umpires.js'

// A steal from the jump to the next pitch (#243).
const stealsIn = ({ plays, park }) => plays.flatMap((raw, i) => {
  const { pitch } = raw
  if (!pitch?.after || pitch.contact != null || !raw.catches?.length) return []
  const play = stagedPlay(raw, park, plays[i + 1])
  const slides = raw.actors.filter((a) => stealSlide(raw, a))
  const seen = review(play)
  // Let go: he takes the next base and nobody throws. A ball that the catcher
  // blocks in the dirt is not thrown back (return-throw.js).
  const [first] = seen.events
  const free = !slides.length && /defensive indifference/i.test(raw.summary) && !readPitch(play, first, first.at).block
  if (!slides.length && !free) return []
  const id = slides[0]?.id ?? pitch.before.bases.find((man) => man != null && !pitch.after.bases.slice(0, pitch.before.bases.indexOf(man) + 1).includes(man))
  const over = pitch.after.outs >= 3
  const tag = raw.catches.flatMap((c) => c.tags ?? []).find((e) => e.runner === id)
  const out = tag && !pitch.after.bases.includes(id)
  return [{ raw, play, park, seen, id, over, tag, out, free, slide: stealSlide(raw, slides[0]),
    at: (t) => momentAt(play, t, seen, park), runner: play.actors.find((a) => a.id === id), name: `play ${i} (${raw.summary})` }]
})
const kinds = {
  safe: (s) => s.tag && !s.out && !s.over,
  out: (s) => s.out && !s.over,
  third: (s) => s.out && s.over,
  free: (s) => s.free,
}
const steals = (await gamesUntil([1, 4, 6, 9, 11, 23], Object.values(kinds).map((has) => (game) => stealsIn(game).some(has)))).flatMap(stealsIn)
const some = (has) => {
  const list = steals.filter(has)
  assert.ok(list.length, 'no examples')
  return list
}
const step = 1 / 60

test('he turns on his right foot and the left one crosses over it', () => {
  let checked = 0
  for (const { raw, at, runner, slide, name } of some(({ slide }) => slide)) {
    // Up the line, how far each shoe and his hips are from where they were.
    const [, , ...moves] = raw.actors.find((a) => a.id === runner.id).track
    const go = moves.find(([t, p], i) => t > -4 && t < 0.5 && i && Math.hypot(p[0] - moves[i - 1][1][0], p[1] - moves[i - 1][1][1]) / (t - moves[i - 1][0]) > 2.5)?.[0]
    if (go == null) continue
    const way = forward(slide.heading)
    const { stature } = profile(runner)
    const look = (t) => {
      const pose = at(t).poseOf(runner)
      return { shoes: pose.legs.map((l) => l.ankle.clone()), hips: pose.pelvis.z / stature }
    }
    const along = ({ shoes }) => shoes[0].clone().sub(shoes[1]).dot(way)
    // The first moment that the left shoe is past the right one.
    let crossed = go - 0.9
    while (crossed < go + 1 && along(look(crossed)) < 0.2) crossed += step
    assert.ok(crossed < go + 1, `${name}: no crossover`)
    // Until then the right shoe turns, but does not go anywhere.
    // One who creeps off at a walk still ends his last shuffle step just before it.
    const walks = poseAt(runner.track, crossed - 0.3).position.distanceTo(poseAt(runner.track, crossed - 0.5).position) > 0.1
    const early = look(crossed - (walks ? 0.13 : 0.3)).shoes[1]
    assert.ok(look(crossed).shoes[1].distanceTo(early) < 0.25, `${name}: right shoe left before the crossover`)
    // He sinks before he goes, and does not stand up out of the lead he waited in.
    const lead = look(crossed - 1.3).hips
    assert.ok(look(crossed - 0.45).hips < lead - 0.02, `${name}: does not sink before he goes`)
    for (let t = crossed - 0.5; t < crossed + 0.4; t += step)
      assert.ok(look(t).hips < lead + 0.07, `${name}: stands up at ${t.toFixed(2)}`)
    checked++
  }
  assert.ok(checked, 'nothing checked')
})

test('the umpire calls it after the touch and the tag, and finishes his call', () => {
  for (const { play, seen, park, tag, out, slide, name } of some(({ tag }) => tag)) {
    const call = umpireSignals(play, seen.events, park.base).find((s) => s.base && s.kind === (out ? 'out' : 'safe'))
    assert.ok(call, `${name}: no call`)
    assert.ok(call.at > Math.max(tag.at, out ? 0 : slide.end), `${name}: called at ${call.at}, tag ${tag.at}`)
    assert.ok(call.at < tag.at + 0.4, `${name}: late`)
    assert.ok(play.duration >= call.at + call.duration - 1e-6, `${name}: call cut short`)
  }
})

test('safe or out, the runner slides through to the bag before getting up', () => {
  for (const { play, park, runner, slide, tag, out, at, name } of some(({ tag }) => tag)) {
    const d = park.base / Math.SQRT2
    const bag = slide.from ? [-d, d] : [0, 2 * d]
    const distance = ({ x, y }) => Math.hypot(x - bag[0], y - bag[1])
    const drawn = stealSlide(play, runner)
    if (out) {
      assert.ok(drawn.end > tag.at, `${name}: stopped at the tag`)
      const tagged = poseAt(runner.track, tag.at).position
      assert.ok(tagged.distanceTo(slide.spot) < 0.001, `${name}: moved the tag`)
      const middle = at((tag.at + drawn.end) / 2).poseOf(runner)
      const then = at(tag.at).poseOf(runner)
      assert.ok(distance(middle.pelvis) < distance(then.pelvis), `${name}: stopped moving`)
    } else assert.equal(drawn.end, slide.end, name)
    const pose = at(drawn.end).poseOf(runner)
    const lead = slide.headFirst ? pose.arms[1].hand : pose.legs[profile(runner).sliding.leg].ankle
    assert.ok(distance(lead) < 0.23 && lead.z < 0.25, `${name}: missed the bag`)
    assert.ok(pose.pelvis.z < 0.35, `${name}: already getting up`)
  }
})

test('the runner is on his feet before the next pitch, and on his bag if he is safe', () => {
  for (const { raw, play, at, runner, out, name } of some(({ slide }) => slide)) {
    const pose = at(play.duration).poseOf(runner)
    assert.ok(pose.pelvis.z > 0.8 * profile(runner).stature, `${name}: still down`)
    if (!out) assert.deepEqual(play.actors.find((a) => a.id === runner.id).track, raw.actors.find((a) => a.id === runner.id).track, name)
  }
})

// The capsules are a little wider than the drawn bodies. Just after a tag the two men can still
// brush past each other (#1024).
test('once the tag is made, or there is none, the man at the bag keeps clear of the runner', () => {
  for (const { play, at, runner, slide, tag, name } of some((s) => s.slide && !s.free)) {
    let touching = 0
    for (let t = tag ? tag.at + 0.3 : slide.end - 0.3; t <= play.duration; t += 0.04) {
      const near = play.actors.filter((a) => a.fielding && (a.id & 127) !== 2 &&
        poseAt(a.track, t).position.distanceTo(poseAt(runner.track, t).position) < 2)
      if (!near.length) continue
      const { poseOf } = at(t)
      const his = bodyCapsules(poseOf(runner))
      for (const man of near) {
        const gap = Math.min(...bodyCapsules(poseOf(man)).flatMap(([p, q, r]) => his.map(([u, v, s]) => segmentDistance(p, q, u, v) - r - s)))
        assert.ok(gap > -0.18, `${name}: man ${man.id} is ${(-gap).toFixed(2)} m inside him at ${t.toFixed(2)}`)
        if (gap < -0.08) touching += 0.04
      }
    }
    assert.ok(touching < 0.21, `${name}: inside each other for ${touching.toFixed(2)} s`)
  }
})

test('one who is out walks toward his dugout, clear of everyone, unless the half is over', () => {
  for (const { play, runner, slide, name } of some(kinds.out)) {
    const spot = poseAt(runner.recorded, slide.end).position
    const gone = poseAt(runner.track, play.duration).position
    assert.ok(gone.distanceTo(spot) > 1, `${name}: he stays`)
    assert.ok(gone.x ** 2 + (gone.y - 19) ** 2 < spot.x ** 2 + (spot.y - 19) ** 2, `${name}: wrong way`)
    for (let t = slide.end + 2.4; t <= play.duration; t += 0.05) for (const other of play.actors) {
      if (other === runner) continue
      const gap = poseAt(other.track, t).position.distanceTo(poseAt(runner.track, t).position)
      assert.ok(gap > 0.5, `${name}: ${gap.toFixed(2)} m from ${other.id} at ${t.toFixed(2)}`)
    }
  }
  for (const { runner, play, name } of some(kinds.third)) {
    assert.equal(runner.recorded, undefined, name)
    assert.equal(play.returnThrow, undefined, `${name}: thrown back after the third out`)
  }
})

test('the man with the ball gives it back to the pitcher, with no jump', () => {
  for (const { play, at, park, name } of some((s) => kinds.safe(s) || kinds.out(s))) {
    const { toss } = play
    assert.ok(toss, `${name}: ball not thrown back`)
    const { from, throwAt, at: caught, end, thrower, pitcher } = toss
    assert.ok(end <= play.duration, name)
    let last = null
    for (let t = from - 0.6; t <= end; t += step) {
      const now = at(t)
      const men = [thrower, pitcher].map((man) => now.poseOf(man))
      if (last) {
        const speed = now.ball.distanceTo(last.ball) / step
        assert.ok(speed < 26, `${name}: ball at ${speed.toFixed(0)} m/s at ${t.toFixed(2)}`)
        for (const [i, pose] of men.entries()) {
          const was = last.men[i]
          assert.ok(pose.pelvis.distanceTo(was.pelvis) / step < 4.1, `${name}: hips jump at ${t.toFixed(2)}`)
          for (const k of [0, 1]) {
            // The back foot comes down fast after a hard throw.
            assert.ok(pose.legs[k].ankle.distanceTo(was.legs[k].ankle) / step < 14, `${name}: shoe jumps at ${t.toFixed(2)}`)
            assert.ok(pose.arms[k].hand.distanceTo(was.arms[k].hand) / step < 25, `${name}: hand jumps at ${t.toFixed(2)}`)
          }
        }
      }
      last = { ball: now.ball.clone(), men }
    }
    // It leaves his hand and lands in the glove, on the mound.
    const [release, taken] = [at(throwAt - 1e-4), at(caught + 1e-4)]
    const hand = release.poseOf(thrower)
    assert.ok(release.ball.distanceTo(hand.arms[1 - hand.gloveArm].hand) < 0.05, `${name}: release`)
    const mitt = taken.poseOf(pitcher)
    const before = at(caught - 1e-4).ball
    assert.ok(Math.hypot(before.x - mitt.arms[mitt.gloveArm].hand.x, before.y - mitt.arms[mitt.gloveArm].hand.y) < 0.05, `${name}: catch`)
    // He faces the throw, with his feet under him and not crossed.
    const way = release.ball.clone().sub(before).setZ(0).normalize()
    assert.ok(forward(mitt.hips).dot(way) > 0.7, `${name}: pitcher looks away`)
    assert.ok(mitt.legs[1].ankle.clone().sub(mitt.legs[0].ankle).dot(across(mitt.hips)) > 0.2, `${name}: feet crossed`)
    assert.ok(impacts(play, review(play), park).some((c) => c.kind === 'return' && c.at === caught), `${name}: no sound`)
  }
})

test('with no throw he goes in standing up and the catcher throws the ball back', () => {
  for (const { raw, play, at, runner, name } of some(kinds.free)) {
    assert.ok(play.returnThrow && !play.toss, `${name}: no throw back`)
    const { stature } = profile(runner)
    for (let t = 0.5; t <= play.duration; t += 0.05)
      assert.ok(at(t).poseOf(runner).pelvis.z > 0.7 * stature, `${name}: down at ${t.toFixed(2)}`)
    const to = raw.actors.find((a) => a.id === runner.id).track.at(-1)[1]
    assert.ok(Math.hypot(...to.map((v, i) => v - runner.track.at(-1)[1][i])) < 0.05, `${name}: not on the bag`)
  }
})
