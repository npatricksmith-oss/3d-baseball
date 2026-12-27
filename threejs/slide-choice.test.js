import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { playerPose } from './defense.js'
import { HEAD_FIRST_UP_S, slideIn, stealSlide } from './field-slide.js'
import { stagedPlay } from './moment.js'
import { across, angle } from './motion.js'
import { profile } from './profiles.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { chooseSlides } from './slide-choice.js'

// Issue #239: runners go into second, third and home feet first on either
// leg, or head first, go round the man with the ball, and get up again.
const base = 27.432
const d = base / Math.SQRT2
const bags = { 2: new V(0, 2 * d, 0), 3: new V(-d, d, 0), 4: new V() }
const from = { 2: new V(d, d, 0), 3: new V(0, 2 * d, 0), 4: new V(-d, d, 0) }
const flat = (v) => v.clone().setZ(0)

const roster = Array.from({ length: 26 }, (_, slot) => [slot, 256 + slot]).flat()

// Off his feet 3.4 m out at 8 m/s, his foot or hand there 0.43 s later. At
// home he goes on over the plate. `fielder` stands at a base with the ball. `past`: how far
// he slides on past second or third before he comes back to it.
function slidePlay(id, no, { headFirst = false, fielder, past = 0 } = {}) {
  const dir = bags[no].clone().sub(from[no]).normalize()
  const [start, at, end] = [3, 3.43, no === 4 ? 4.3 : 3.5]
  const point = (past) => bags[no].clone().addScaledVector(dir, past).toArray()
  const track = [[0, from[no].toArray(), 0]]
  if (no === 4) {
    track.push([start, point(-3.4), 0])
    for (let i = 0; i <= 10; i++) {
      const s = ((end - at) * i) / 10
      track.push([at + s, point(-0.3 + 6 * s - (3 * s * s) / (end - at)), 0])
    }
  } else {
    for (let i = 0; i <= 10; i++) track.push([start + ((end - start) * i) / 10, point(-3.4 * (1 - i / 10) ** 1.5), 0])
  }
  const to = new V(...track.at(-1)[1])
  if (past) for (let i = 1; i <= 20; i++) track.push([end + i / 10, point(past * Math.min(1, i / 2) * Math.min(1, (20 - i) / 10)), 0])
  track.push([end + 4, to.toArray(), 0])
  const runner = { id, fielding: false, track }
  const actors = [runner]
  const catches = []
  if (fielder) {
    const spot = bags[no].clone().addScaledVector(across(angle(dir)), fielder)
    actors.push({ id: 300, fielding: true, track: [[0, spot.toArray(), 0], [end + 4, spot.toArray(), 0]] })
    catches.push({ id: 300, at: at + 0.1, tags: [] })
  }
  const slide = { runner: id, base: no, start, at, end, up: end + 0.6, headFirst, ...(no === 4 ? { to: to.toArray() } : { spot: to.toArray() }) }
  const recorded = { ball: [[0, [0, 0, 0], [0, 0, 0]]], duration: end + 4, actors, catches, slides: [slide] }
  const play = chooseSlides(recorded)
  return { recorded, play, slide: play.slides[0], dir, runner, pose: (t) => playerPose(play, runner, t, 0.3, [], base) }
}

test('a man puts the same leg out each time and lies back as far, and a team has every kind', () => {
  const ways = roster.map((id) => profile({ id }).sliding)
  for (const leg of [0, 1]) assert.ok(ways.some((w) => w.leg === leg), `leg ${leg} never leads`)
  for (const id of roster) assert.deepEqual(profile({ id }).sliding, profile({ id }).sliding)
  assert.ok(ways.some((w) => w.back < 0.25) && ways.some((w) => w.back > 0.75))
})

test('head first, his hand is on the base at the touch and he is up again on time', () => {
  for (const no of [2, 3, 4]) {
    const { recorded, slide, dir, pose } = slidePlay(roster[no], no, { headFirst: true })
    assert.ok(slide.headFirst && slide.up > recorded.slides[0].up, 'he needs longer to get up')
    const p = pose(slide.at)
    assert.ok(p.pelvis.z < 0.35 && p.neck.z < 0.7, 'he is flat')
    assert.ok(p.arms.some((a) => flat(a.hand).distanceTo(bags[no]) < 0.12), `no hand on ${no}`)
    assert.ok(p.neck.clone().sub(p.pelvis).dot(dir) > 0.3, 'his head is in front')
    for (const leg of p.legs) assert.ok(leg.ankle.clone().sub(p.pelvis).dot(dir) < -0.4, 'his feet trail')
    // Onto his hands and knees, then his feet.
    const rising = pose((slide.end + slide.up) / 2 + 0.2)
    assert.ok(rising.pelvis.z > 0.25 && rising.pelvis.z < 0.8, `hips at ${rising.pelvis.z}`)
    assert.ok(pose(slide.up + 0.1).pelvis.z > 0.8)
  }
})

test('feet first, his own leg leads', () => {
  for (const lead of [0, 1]) {
    const id = roster.find((i) => profile({ id: i }).sliding.leg === lead )
    const { slide, dir, pose } = slidePlay(id, 2)
    assert.ok(!slide.headFirst)
    const { legs, arms, pelvis } = pose(slide.at)
    const ahead = (v) => v.clone().sub(pelvis).dot(dir)
    assert.ok(ahead(legs[lead].ankle) > ahead(legs[1 - lead].ankle) + 0.3, 'the other leg is folded')
    assert.ok(flat(legs[lead].ankle).distanceTo(bags[2]) < 0.15)
    // Six of seven real men throw up the arm over the leading leg and put the other hand on the dirt.
    assert.ok(arms[lead].hand.z > pose(slide.at).neck.z && arms[1 - lead].hand.z < 0.15, 'one arm up, one hand down')
  }
})

test('he goes by on the far side from the man with the ball and reaches back with the near hand', () => {
  for (const no of [2, 3, 4]) {
    for (const side of [1, -1]) {
      const { slide, dir, pose } = slidePlay(roster[no], no, { headFirst: true, fielder: 0.7 * side })
      assert.equal(slide.away, -side)
      const right = across(angle(dir))
      const p = pose(slide.at)
      const off = (v) => v.clone().sub(bags[no]).dot(right) * -side
      assert.ok(off(p.neck) > 0.25, `${no}: only ${off(p.neck)} m clear of him`)
      const near = p.arms[side > 0 ? 1 : 0]
      assert.ok(flat(near.hand).distanceTo(bags[no]) < 0.25, `${no}: ${flat(near.hand).distanceTo(bags[no])} m from it`)
    }
  }
  assert.equal(slidePlay(roster[2], 2, { headFirst: true }).slide.away, 0, 'nobody there: straight in')
})

test('he slides on past the base as far as the recording has him, over it and not through it', () => {
  for (const no of [2, 3]) for (const past of [0.3, 0.8, 1.6]) {
    const { slide, dir, pose } = slidePlay(roster[no], no, { headFirst: true, past })
    // One who goes far turns back to the base as soon as he stops.
    const hips = (t) => pose(t).pelvis.clone().sub(bags[no]).dot(dir)
    const farthest = [0, 0.05, 0.1, 0.15, 0.21].map((dt) => slide.end + dt).reduce((a, b) => (hips(b) > hips(a) ? b : a))
    const stopped = pose(farthest)
    const beyond = hips(farthest)
    assert.ok(Math.abs(beyond - (past - 0.9)) < 0.3, `${past}: hips ${beyond} m past it`)
    // A hand or a foot is still on it.
    const near = [...stopped.arms.map((a) => a.hand), ...stopped.legs.map((l) => l.toeEnd ?? l.ankle)]
      .map((v) => flat(v).distanceTo(bags[no]))
    assert.ok(Math.min(...near) < 0.5, `${past}: nothing of him within ${Math.min(...near)} m`)
    for (let t = slide.at; t < slide.end + 0.8; t += 0.02) {
      const p = pose(t)
      for (const [name, part, r] of [['hips', p.pelvis, 0.1], ...p.legs.map((l) => ['knee', l.knee, 0.05])])
        if (flat(part).distanceTo(bags[no]) < 0.19) assert.ok(part.z - r > 0.05, `${past}: his ${name} are in the base at ${t}, ${part.z}`)
    }
  }
})

// Whole games, found by what happens in them.
const live = []
const steals = []
const feet = [] // steals with the feet first
let seen = 0
for (let seed = 1; seed < 60 && (live.length < 5 || steals.length < 4 || feet.length < 4 || seen === live.length); seed += 4) {
  for (const { plays, park } of await wholeGames([seed, seed + 1, seed + 2, seed + 3])) {
    for (const [i, raw] of plays.entries()) {
      const play = stagedPlay(raw, park, plays[i + 1])
      const { timing, events } = review(play)
      const add = (list, runner, slide) => list.push({ play, slide,
        label: `${raw.summary} (${raw.index}, ${runner.id})`,
        pose: (t) => playerPose(play, runner, t, timing?.contact ?? events[0]?.at ?? 0.3, events, park.base) })
      for (const slide of play.slides ?? []) {
        const runner = play.actors.find((a) => !a.fielding && a.id === slide.runner)
        if (slide.at == null || !slideIn(runner, slide)) continue
        seen++
        if (slide.headFirst) add(live, runner, slide)
      }
      for (const id of raw.headFirst ?? []) {
        const runner = play.actors.find((a) => !a.fielding && a.id === id)
        const slide = runner && stealSlide(play, runner)
        if (slide) add(steals, runner, { ...slide, at: slide.end })
      }
      for (const runner of play.actors ?? []) {
        const slide = stealSlide(play, runner)
        if (slide && !slide.headFirst) add(feet, runner, slide)
      }
    }
  }
}

test('games have head-first slides on balls in play and on steals, and feet-first ones too', () => {
  assert.ok(live.length >= 5 && steals.length >= 4, `${live.length} on balls in play, ${steals.length} steals`)
  assert.ok(seen > live.length)
  for (const { slide, label } of steals) assert.ok(slide.headFirst, label)
})

test('he is flat with a hand on the base, and no part of him jumps on the way down or up', () => {
  const hz = 120
  for (const { play, slide, label, pose } of [...live, ...steals]) {
    const p = pose(slide.at)
    assert.ok(p.pelvis.z < 0.35, `${label}: hips at ${p.pelvis.z}`)
    if (slide.touched !== false) {
      const bag = slide.base ? bags[slide.base] : bags[slide.from ? 3 : 2]
      const off = Math.min(...p.arms.map((a) => flat(a.hand).distanceTo(bag)))
      assert.ok(off < 0.25, `${label}: his hand is ${off} m from it`)
    }
    let last
    for (let t = slide.start; t <= Math.min(play.duration, slide.at + 3); t += 1 / hz) {
      const { pelvis, neck, legs, arms } = pose(t)
      const now = [[pelvis, 12], [neck, 13], ...legs.map((l) => [l.ankle, 22]), ...arms.map((a) => [a.hand, 24])]
      if (last) now.forEach(([q, limit], i) => assert.ok(q.distanceTo(last[i][0]) < limit / hz,
        `${label}: part ${i} goes ${q.distanceTo(last[i][0]) * hz} m/s at ${t}`))
      last = now.map(([q]) => [q.clone()])
    }
  }
})

test('every part of a man who steals feet first has a place, and he is down at the base', () => {
  assert.ok(feet.length >= 4, `${feet.length} steals`)
  for (const { slide, label, pose } of feet) {
    for (let t = slide.start - 0.3; t < slide.end + 1.5; t += 0.05) {
      const { pelvis, neck, legs, arms } = pose(t)
      for (const p of [pelvis, neck, ...legs.flatMap((l) => [l.knee, l.ankle]), ...arms.flatMap((a) => [a.shoulder, a.elbow, a.hand])])
        assert.ok(p.toArray().every(Number.isFinite), `${label}: no place at ${t}`)
    }
    assert.ok(pose(slide.end).pelvis.z < 0.35, label)
  }
})

test('the picture stays with him until he is up, on a steal too', () => {
  for (const { play, slide, label, pose } of [...live, ...steals]) {
    const up = slide.up ?? slide.end + HEAD_FIRST_UP_S
    assert.ok(play.duration >= up + 0.1, `${label}: the picture ends ${up - play.duration} s before he is up`)
    assert.ok(pose(up + 0.1).pelvis.z > 0.7, `${label}: still down`)
  }
})
