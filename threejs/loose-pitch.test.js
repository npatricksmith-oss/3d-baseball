import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGames } from './replay-fixtures.js'
import { stagedPlay, momentAt } from './moment.js'
import { review } from './review.js'
import { readPitch } from './catcher.js'
import { stepAside } from './hitter-walk.js'

// Pitches that got away from the catcher (#491), in as many games as it takes to see
// each kind of them.
const SEEDS = Array.from({ length: 24 }, (_, i) => 300 + i)
const games = await wholeGames(SEEDS)
const got = games.flatMap(({ plays, park }, g) => plays.flatMap((raw, i) => {
  if (!raw.pitch?.loose) return []
  const play = stagedPlay(raw, park, plays[i + 1])
  const info = review(play)
  const man = (role) => play.actors.find((a) => a.fielding && (a.id & 127) === role)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const at = (t) => momentAt(play, t, info, park).poseOf
  return [{ raw, play, info, park, catcher: man(2), hitter, at, loose: raw.pitch.loose, label: `${SEEDS[g]}, ${raw.index}: ${raw.summary}` }]
}))

test('there are pitches that get away', () => assert.ok(got.length >= 8, `${got.length}`))

test('he is on his knees behind a ball in the dirt, and gets up to go after it', () => {
  let blocks = 0
  for (const { play, info, catcher, at, loose, label } of got) {
    const knees = (t) => Math.min(...at(t)(catcher).legs.map((leg) => leg.knee.z))
    if (readPitch(play, info.events[0], 0).slides) {
      blocks++
      const pose = at(loose.at)(catcher)
      assert.ok(knees(loose.at) < 0.2, `${label}: knee ${knees(loose.at)}`)
      const { x } = readPitch(play, info.events[0], 0).point
      assert.ok(Math.abs(pose.pelvis.x - Math.max(-0.55, Math.min(0.55, x))) < 0.35, `${label}: ${pose.pelvis.x} for ${x}`)
    }
    // Up on his feet, unless he already bends for the ball.
    const t = loose.go + 0.45
    if (info.events[0]?.at > t + 0.6) assert.ok(at(t)(catcher).pelvis.z > 0.6, `${label}: ${at(t)(catcher).pelvis.z}`)
  }
  assert.ok(blocks >= 4, `${blocks}`)
})

test('he does not run through the hitter', () => {
  for (const { play, catcher, hitter, at, loose, info, label } of got) {
    if (stepAside(play) == null) continue
    const end = Math.min(info.events[0]?.at ?? play.duration, play.duration)
    const [bx, by] = catcher.track.at(-1)[1]
    const [hx, hy] = hitter.track[0][1]
    // A ball at the hitter's feet brings him there.
    if (Math.hypot(bx - hx, by - hy) < 1.6) continue
    for (let t = loose.go; t < end; t += 0.05) {
      const pose = at(t)
      // A right-handed hitter is posed as his own mirror image.
      const stands = pose(hitter).pelvis.clone()
      stands.x *= Math.sign(hx)
      const gap = pose(catcher).pelvis.clone().sub(stands).setZ(0).length()
      assert.ok(gap > 0.5, `${label}: ${gap.toFixed(2)} m at ${t.toFixed(2)}`)
    }
  }
})

test('the hitter leaves the box without a jump', () => {
  let left = 0
  for (const { play, hitter, at, label } of got) {
    const aside = stepAside(play)
    if (!aside) continue
    let last = at(aside.home - 0.1)(hitter).pelvis
    for (let t = aside.home - 0.1 + 1 / 60; t < play.duration; t += 1 / 60) {
      const { pelvis } = at(t)(hitter)
      assert.ok(pelvis.distanceTo(last) < 0.08, `${label}: ${pelvis.distanceTo(last).toFixed(3)} m at ${t.toFixed(2)}`)
      last = pelvis
    }
    if (play.duration > aside.mover.arrive) {
      left++
      assert.ok(Math.abs(last.x) > 1.5, `${label}: ${last.x}`)
    }
  }
  assert.ok(left)
})
