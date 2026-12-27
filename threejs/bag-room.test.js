import test from 'node:test'
import assert from 'node:assert/strict'
import { segmentDistance } from './arms.js'
import { bodyCapsules } from './body-tag.js'
import { divesBack, slideIn } from './field-slide.js'
import { findRoom, knowRoom, momentAt, stagedPlay } from './moment.js'
import { gamesUntil } from './movement-fixtures.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Every dive back to a base, and every slide by the hitter, as the viewer
// shows them (#240). A hitter's dive back is rare: play on until there is one
// from each batter's box.
const boxOf = (p) => Math.sign(p.actors.find((a) => a.id === p.batter).track[0][1][0])
const hitterDives = (side) => ({ plays }) =>
  plays.some((p) => boxOf(p) === side && divesBack(p).some((dive) => dive.runner === p.batter))
// A runner who dives back while a man takes a ball over him comes about once
// in ten games, so look at 60 of them (#844). Read twelve at a time and keep
// only the plays the tests use.
const wanted = (p) => p.dive || p.divesBack || p.slides?.some((e) => e.runner === p.batter)
const few = async (seeds) => {
  const read = []
  for (let i = 0; i < seeds.length; i += 12) read.push(...(await wholeGames(seeds.slice(i, i + 12))).map(({ park, plays }) => {
    const kept = plays.map((recorded, n) => ({ recorded, park, next: plays[n + 1] })).filter(({ recorded }) => wanted(recorded))
    return { plays: kept.map(({ recorded }) => recorded), kept }
  }))
  return read
}
const games = await gamesUntil(Array.from({ length: 60 }, (_, i) => i + 1), [-1, 1].map(hitterDives), 100, few)
const plays = games.flatMap(({ kept }) => kept).map(({ recorded, park, next }) => {
  const play = stagedPlay(recorded, park, next)
  return { recorded, play, park, next, info: review(play) }
})
const dives = plays.flatMap((p) => divesBack(p.play).map((dive) => ({ ...p, dive, label: `${p.play.index} (${p.play.summary}) runner ${dive.runner}` })))
const some = (list, what) => (assert.ok(list.length, 'no example of ' + what), list)
const flat = (a, b) => Math.hypot(a.x - b.x, a.y - b.y)

// A hitter who bats left is drawn turned over from side to side.
function bodyAt({ play, info, park }, id, t) {
  const pose = momentAt(play, t, info, park).poseOf(play.actors.find((a) => a.id === id))
  if (!(pose.mirror < 0)) return pose
  const back = (v) => v.clone().setX(-v.x)
  const all = (part, keys) => ({ ...part, ...Object.fromEntries(keys.map((key) => [key, back(part[key])])) })
  return {
    ...all(pose, ['pelvis', 'neck']),
    arms: pose.arms.map((arm) => all(arm, ['shoulder', 'elbow', 'hand'])),
    legs: pose.legs.map((leg) => all(leg, ['hip', 'knee', 'ankle'])),
  }
}
const between = (a, b) => {
  const [mine, his] = [a, b].map(bodyCapsules)
  return Math.min(...mine.flatMap(([p, q, r]) => his.map(([u, v, s]) => segmentDistance(p, q, u, v) - r - s)))
}
const smooth = (at, from, to, label) => {
  const step = 1 / 120
  let before = at(from)
  for (let t = from + step; t < to; t += step) {
    const pose = at(t)
    for (const key of ['pelvis', 'neck'])
      assert.ok(pose[key].distanceTo(before[key]) < 14 * step, `${label}: ${key} jumps at ${t.toFixed(2)}`)
    before = pose
  }
}

test('a hitter who has to go back to a base dives, like any other runner', () => {
  const boxes = new Set()
  for (const example of some(dives.filter((p) => p.dive.runner === p.play.batter), 'a hitter who dives back')) {
    const { dive, play, label } = example
    const at = (t) => bodyAt(example, dive.runner, t)
    const down = at(dive.end)
    assert.ok(down.pelvis.z < 0.45 && down.neck.z < 0.6, label + ' is on his feet')
    const [x, y] = dive.to
    assert.ok(Math.min(...down.arms.map(({ hand }) => flat(hand, { x, y }))) < 0.12, label + ' has no hand at the bag')
    smooth(at, dive.leave - 0.1, Math.min(dive.up + 0.2, play.duration), label)
    boxes.add(boxOf(play))
  }
  assert.equal(boxes.size, 2, 'hitters from both boxes')
})

test('a hitter slides into second or third on a long hit', () => {
  const slides = plays.flatMap((p) => (p.play.slides ?? []).filter((e) => e.runner === p.play.batter).map((slide) => ({ ...p, slide })))
    .filter(({ play, slide }) => slide.at != null && slideIn(play.actors.find((a) => a.id === slide.runner), slide))
  for (const example of some(slides, 'a slide by the hitter')) {
    const { play, slide } = example
    const at = (t) => bodyAt(example, slide.runner, t)
    assert.ok(at(slide.end).pelvis.z < 0.5, `${play.index} (${play.summary}) comes in on his feet`)
    smooth(at, slide.start - 0.1, Math.min((slide.up ?? slide.end + 1) + 0.2, play.duration), `${play.index} (${play.summary})`)
  }
})

test('the man at the bag keeps clear of a runner who gets up from a dive', () => {
  let inPlay = 0
  let pickoffs = 0
  for (const example of dives) {
    const { play, dive, info, label } = example
    const tag = info.events.flatMap((e) => e.tags).find((e) => e.runner === dive.runner)
    // His glove has to be on the runner at the tag. From then on he goes.
    const from = tag ? tag.at + 0.6 : dive.end
    const [x, y] = dive.to
    for (const man of play.actors.filter((a) => a.fielding && flat(poseAt(a.track, dive.end).position, { x, y }) < 1.6)) {
      dive === play.dive ? pickoffs++ : inPlay++
      for (let t = from; t <= Math.min(dive.up + 1, play.duration); t += 0.02) {
        const gap = between(bodyAt(example, man.id, t), bodyAt(example, dive.runner, t))
        // The capsules are a little wider than the drawn bodies. For a throw that comes in low
        // over the man on the ground he has to bend down over him.
        const bends = play.catches.some((c) => c.id === man.id && Math.abs(t - c.at) < 0.3)
        assert.ok(gap > (bends ? -0.12 : -0.08), `${label}: man ${man.id} is ${(-gap).toFixed(2)} m inside him ${(t - dive.end).toFixed(2)} s after the touch`)
      }
      smooth((t) => bodyAt(example, man.id, t), Math.max(0, dive.leave - 1), Math.min(dive.up + 1, play.duration), `${label}: man ${man.id}`)
    }
  }
  assert.ok(inPlay >= 3 && pickoffs >= 3, `${inPlay} on balls in play and ${pickoffs} pickoffs`)
})

test('a runner stays down until the man over him has the ball', () => {
  const waits = dives.filter(({ dive }) => dive.rise != null)
  for (const example of some(waits, 'a ball taken over a runner who dived back')) {
    const { play, recorded, dive, label } = example
    const as = divesBack(recorded).find((e) => e.runner === dive.runner && e.leave === dive.leave)
    // He takes as long to get up, only later.
    assert.ok(dive.rise > as.end + 0.27 && Math.abs(dive.up - dive.rise - (as.up - as.end - 0.27)) < 1e-6, label)
    const taken = play.catches.filter((c) => c.at > dive.leave && c.at < dive.rise).at(-1)
    assert.ok(taken, label + ' waits for nobody')
    for (let t = dive.end; t <= taken.at; t += 0.05)
      assert.ok(bodyAt(example, dive.runner, t).pelvis.z < 0.45, `${label} gets up ${(taken.at - t).toFixed(2)} s before the ball is there`)
  }
})

test('a play whose room was found beforehand is drawn the same', () => {
  let found = 0
  for (const { recorded, play, park, next } of new Set(dives.map((example) => plays.find(({ play }) => play === example.play)))) {
    // The worker gets a copy and sends its answer as a copy (room-ahead.js).
    const room = structuredClone(findRoom(structuredClone(recorded), park, structuredClone(next ?? null)))
    const copy = structuredClone(recorded)
    const after = next ?? null
    knowRoom(copy, after, room)
    const again = stagedPlay(copy, park, after)
    for (const key of ['actors', 'catches', 'divesBack']) assert.deepEqual(again[key], play[key], `${play.index} (${play.summary}): ${key}`)
    if (room.tracks.length) found++
  }
  assert.ok(found >= 5, `${found} plays with a man who makes room`)
})

test('he is where the recording has him when he tags a man or makes an out', () => {
  let moved = 0
  for (const { play, recorded } of plays) for (const man of play.actors.filter((a) => a.beside)) {
    moved++
    const own = recorded.actors.find((a) => a.id === man.id).track
    const off = (t) => flat(poseAt(man.track, t).position, poseAt(own, t).position)
    // After the recording ends the viewer lets him run out his last steps.
    const end = Math.min(play.duration, own.at(-1)[0])
    // While he goes round a teammate he can be farther off (pass-behind.js).
    const passes = (t) => man.passes?.some(({ from, home }) => t > from && t < home)
    for (const t of [...Array.from({ length: Math.ceil(end / 0.02) }, (_, k) => k * 0.02), end])
      assert.ok(off(t) < 1.5 || passes(t), `${play.index} (${play.summary}): ${man.id} is ${off(t).toFixed(2)} m from his place at ${t.toFixed(2)}`)
    for (const c of play.catches.filter((e) => e.id === man.id)) {
      if (c.base == null && !c.tags?.length && !c.caughtInAir) continue
      // For a tag he can step out of the runner's lane (tag-room.js).
      const tags = (c.tags ?? []).map((e) => e.at).filter((t) => !(t >= man.asideFrom))
      for (const t of [c.at, c.throwAt, ...tags]) if (t != null)
        assert.ok(off(t) < 0.01, `${play.index} (${play.summary}): ${off(t)} m from his place at ${t}`)
    }
  }
  assert.ok(moved >= 5, 'men who leave the bag to a runner: ' + moved)
})
