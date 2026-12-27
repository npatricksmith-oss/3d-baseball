import test from 'node:test'
import assert from 'node:assert/strict'
import { roundBases } from './bag-turn.js'
import { divesBack, stealSlide } from './field-slide.js'
import { readFouls } from './foul-read.js'
import { stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { checkClips } from './runner-sweep.js'
import { poseAt } from './tracks.js'

// How runners go round a base, or through first and back to it (#246).
const games = await wholeGames(Array.from({ length: 8 }, (_, i) => i + 1))
const all = games.flatMap(({ park, plays }) => plays.filter((play) => play.pitch.contact != null)
  // On a clear foul the men stop before the recording ends (foul-read.js).
  .map((play) => ({ play: readFouls(play), park, staged: stagedPlay(play, park, plays[plays.indexOf(play) + 1]) })))
const LOOK_S = 0.1

const spot = (track, t) => poseAt(track, t).position
function bagsOf(base) {
  const d = base / Math.SQRT2
  return [[d, d], [0, 2 * d], [-d, d]]
}
const off = ({ x, y }, [bx, by]) => Math.hypot(x - bx, y - by)

// The sharpest turn a man makes on a base, in radians in 0.2 s, at a run.
function sharpest({ track }, bag) {
  let most = 0
  for (const [t, [x, y]] of track) {
    if (Math.hypot(x - bag[0], y - bag[1]) > 0.6) continue
    const [a, b, c] = [spot(track, t - LOOK_S), spot(track, t), spot(track, t + LOOK_S)]
    const [before, after] = [b.clone().sub(a), c.sub(b)]
    if (Math.min(before.length(), after.length()) > 2 * LOOK_S) most = Math.max(most, before.angleTo(after))
  }
  return most
}

test('a runner goes round a base on a curve, over the base and at the recorded times', () => {
  let corners = 0
  let trots = 0
  for (const { play, park } of all) {
    const shown = roundBases(play, park.base)
    for (const [i, actor] of play.actors.entries()) {
      if (actor.fielding) continue
      const label = `play ${play.index} (${play.summary}) runner ${actor.id}`
      const drawn = shown.actors[i]
      for (const bag of bagsOf(park.base)) {
        const recorded = sharpest(actor, bag)
        // A right angle at a run, as the recording has it on a home run.
        if (recorded < 1.2 || stealSlide(play, actor) || play.slides?.some((e) => e.runner === actor.id) ||
          divesBack(play).some((e) => e.runner === actor.id)) continue
        corners++
        if (/home run/i.test(play.summary)) trots++
        assert.ok(sharpest(drawn, bag) < 0.6 * recorded, label + ' still turns on the spot')
      }
      if (drawn.track === actor.track) continue
      const [first, last] = [actor.track[0], actor.track.at(-1)]
      assert.equal(drawn.track[0], first, label)
      assert.ok(drawn.track.at(-1)[0] <= last[0] + 1e-6 && spot(drawn.track, last[0]).distanceTo(spot(actor.track, last[0])) < 0.05,
        label + ' does not come back to the recording')
      for (const bag of bagsOf(park.base)) {
        const nearest = (track) => Math.min(...track.map(([t]) => off(spot(track, t), bag)))
        if (nearest(actor.track) < 0.05) assert.ok(nearest(drawn.track) < 0.06, label + ' misses a base he touched')
      }
      for (let k = 1; k < drawn.track.length; k++) {
        const [[t0, a], [t1, b]] = [drawn.track[k - 1], drawn.track[k]]
        assert.ok(t1 > t0, label + ' goes back in time')
        // The recording's own dives may be faster than that.
        if (!actor.track.includes(drawn.track[k]) && !actor.track.includes(drawn.track[k - 1]))
          assert.ok(Math.hypot(b[0] - a[0], b[1] - a[1]) / (t1 - t0) < 10.8, label + ' is faster than a man can run')
      }
    }
  }
  assert.ok(corners >= 10 && trots >= 5, `need square corners: ${corners}, on home runs ${trots}`)
})

test('a man who ran through first walks back and stays on the base', () => {
  let found = 0
  for (const { play, park, staged } of all) {
    const { batter, pitch } = play
    const recorded = play.actors.find((a) => a.id === batter)
    const [bag] = bagsOf(park.base)
    if (pitch.after.bases[0] !== batter || recorded.track.length < 5) continue
    const end = recorded.track.at(-1)[0]
    const walks = off(spot(recorded.track, end), bag) < 0.05 && off(spot(recorded.track, end - 0.3), bag) > 0.3
    if (!walks) continue
    found++
    const label = `play ${play.index} (${play.summary})`
    const { track } = staged.actors.find((a) => a.id === batter)
    const last = track.at(-1)[0]
    // The base is 0.46 m wide, so he still stands on it.
    assert.ok(off(spot(track, last), bag) < 0.12, label + ' goes on past the base')
    assert.ok(last < end + 1.5, label + ' takes too long')
    const speed = (t) => spot(track, t).distanceTo(spot(track, t - LOOK_S)) / LOOK_S
    assert.ok(speed(last) < 0.5, label + ' stops dead')
    for (let t = end - 0.5; t < last; t += 0.05)
      assert.ok(spot(track, t).x >= bag[0] - 0.1 || spot(track, t).y >= bag[1] - 0.1, label + ' is beyond the base')
  }
  assert.ok(found >= 10, 'need men who walk back to first: ' + found)
})

test('a man who is out at first leaves the man on the base room as he runs by', () => {
  let found = 0
  for (const { play, park, staged } of all) {
    const hitter = staged.actors.find((a) => a.id === play.batter)
    if (hitter.runOut == null) continue
    const recorded = play.actors.find((a) => a.id === play.batter).track.at(-1)
    const [bag] = bagsOf(park.base)
    // Nearer than this he has no time left to bear off the line.
    if (Math.hypot(recorded[1][0] - bag[0], recorded[1][1] - bag[1]) < 5) continue
    for (const man of staged.actors.filter((a) => a.fielding)) {
      const on = (t) => off(spot(man.track, t), bag) < 0.3
      for (let t = recorded[0]; t < hitter.track.at(-1)[0]; t += 0.05) {
        if (!on(t) || off(spot(hitter.track, t), bag) > 1.5) continue
        found++
        assert.ok(spot(hitter.track, t).distanceTo(spot(man.track, t)) > 0.4, `play ${play.index} (${play.summary}): he runs into him`)
      }
    }
  }
  assert.ok(found >= 10, 'need outs with a man still on the base: ' + found)
})

test('his shoes keep clear of each other and of the base on these new steps', (t) => {
  const wanted = { curve: 6, walk: 4, out: 8 }
  for (const { play, park, staged } of all) {
    const hitter = (p) => p.actors.find((a) => a.id === play.batter)
    const curved = roundBases(play, park.base)
    const kind = hitter(staged).runOut != null ? 'out'
      : curved.actors.some((a, i) => a.track !== play.actors[i].track) ? 'curve'
        : play.pitch.after.bases[0] === play.batter && hitter(staged).track !== hitter(play).track ? 'walk' : null
    if (!kind || !wanted[kind]) continue
    // On a foul the viewer leaves the hitter at the plate: nobody runs, so there are no steps.
    if (!staged.actors.some((a) => !a.fielding && a.track.length > 1)) continue
    wanted[kind]--
    checkClips(t, kind, [staged], park.base)
  }
  assert.deepEqual(wanted, { curve: 0, walk: 0, out: 0 })
})
