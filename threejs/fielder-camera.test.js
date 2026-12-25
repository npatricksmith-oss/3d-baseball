import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { PerspectiveCamera } from 'three'
import { framing, resolveView, shotAt } from './camera.js'
import { walls } from './ease-down.js'
import { missedDives } from './events.js'
import { START_ORBIT, orbitBy } from './fielder-camera.js'
import { exportReplay, reel, wholeGame } from './pool-games.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { playerPose } from './defense.js'
import { fitMound, moundHeight } from './mound.js'
import { isSideChange, sideChangePlan, sideChangeState } from './side-change.js'
import { moverMotion } from './change-steps.js'

const reels = [
  reel(),
  ...[4, 11, 28].map((seed) => exportReplay(seed)),
  exportReplay(1, 1),
  exportReplay(6, 1),
]
const dove = ({ play, events }) => events.some((e) => e.diving) || missedDives(play).length > 0
const seen = ({ plays, park }) => plays.map((play) => ({ play, park, ...review(play) }))
const all = reels.flatMap(seen)
// Dives are rare: read whole games until one has some.
for (let seed = 1; !all.some(dove) && seed <= 40; seed++) all.push(...seen(wholeGame(seed)).filter(dove))
const role = (actor) => actor.id & 127

function lens({ position, target, fov }, aspect) {
  const camera = new PerspectiveCamera(fov, aspect, 0.1, 500)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()
  return camera
}

test('the Fielder button lists every position and its links open the close-up', () => {
  const html = readFileSync(new URL('./index.html', import.meta.url), 'utf8')
  const pick = html.match(/<select id="fielder-pick"[^>]*>([\s\S]*?)<\/select>/)[1]
  const values = [...pick.matchAll(/value="([^"]+)"/g)].map((m) => m[1])
  assert.deepEqual(values, ['fielder', ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => 'fielder-' + n)])
  for (const value of values) assert.equal(resolveView(value), value)
  assert.equal(resolveView('fielder-0'), null)
  const flags = readFileSync(new URL('../bin/threejs_flags.py', import.meta.url), 'utf8')
  assert.match(flags, /"fielder": /)
})

test('the close-up keeps the whole fielder in the picture, close, on every play', () => {
  let dives = 0
  let plays = 0
  for (const { play, park, timing, events } of all) {
    plays++
    const contact = timing?.contact ?? events[0]?.at ?? play.ball.at(-1)[0]
    if (dove({ play, events })) dives++
    for (const aspect of [16 / 9, 0.6])
      for (let t = 0; t <= play.duration; t += 0.2) {
        const shot = shotAt('fielder', t, timing, events, play)
        assert.equal(shot.mode, 'fielder')
        const camera = lens(framing(play, t, shot, aspect, events, { base: park.base, park }), aspect)
        const held = fieldingAt(play, events, t, contact, park.base)
        const pose = held?.actor === shot.actor ? held.pose
          : playerPose(play, shot.actor, t, contact, events, park.base)
        fitMound(pose, park, t)
        const points = [pose.pelvis, pose.neck, ...pose.arms.map((a) => a.hand), ...pose.legs.map((l) => l.ankle)]
        for (const point of points) {
          const at = point.clone()
          at.z += pose.moundLift
          at.x *= pose.mirror ?? 1
          const { x, y } = at.project(camera)
          assert.ok(Math.abs(x) < 1 && Math.abs(y) < 1,
            `${play.index} at ${t.toFixed(1)} s: fielder ${role(shot.actor)} leaves the picture (${x.toFixed(2)}, ${y.toFixed(2)})`)
        }
      }
  }
  assert.ok(plays && dives, 'need plays and a dive')
})

test('following the play shows each man as he gets the ball; a picked man stays', () => {
  let throws = 0
  for (const { play, timing, events } of all) {
    for (const [i, event] of events.entries()) {
      if (i && event.at - (events[i - 1].throwAt ?? event.at) < 0.4) continue
      assert.equal(shotAt('fielder', event.at, timing, events, play).actor.id, event.actor.id)
      if (i) throws++
    }
    for (let t = 0; t < play.duration; t += 0.5)
      assert.equal(role(shotAt('fielder-6', t, timing, events, play).actor), 6)
  }
  assert.ok(throws, 'need a throw to another fielder')
})

test('during the change of sides the close-up goes in with one team and comes out with the other', () => {
  let changes = 0
  for (const { plays, park } of reels)
    plays.slice(1).forEach((next, i) => {
      const play = plays[i]
      if (!next.pitch || !isSideChange(play, next)) return
      changes++
      const plan = sideChangePlan(play, next, park)
      const { timing, events } = review(play)
      for (const since of [0.5, plan.duration - 0.1]) {
        const { at } = shotAt('fielder-8', play.duration + since, timing, events, play, plan)
        const men = sideChangeState(plan, since).active.filter((m) => /-fielder$/.test(m.kind) && role(m.actor) === 8)
        assert.ok(men.some((m) => moverMotion(m, since).position.distanceTo(at) < 0.01))
      }
    })
  assert.ok(changes, 'need a change of sides')
})

test('dragging and scrolling stay within useful limits', () => {
  const far = orbitBy(START_ORBIT, { up: 9, closer: 99 })
  assert.ok(far.tilt < Math.PI / 2 && far.zoom <= 3)
  const low = orbitBy(START_ORBIT, { up: -9, closer: 0.001 })
  let checked = 0
  for (const { play, park, timing, events } of all)
    for (const actor of play.actors.filter((a) => a.fielding)) {
      const shot = shotAt('fielder-' + role(actor), 0, timing, events, play)
      const { position } = framing(play, 0, shot, 1.6, events, { park, orbit: low })
      const ground = moundHeight(position.x, position.y, park)
      assert.ok(position.z > ground + 0.2, 'the camera stays above the ground and the mound')
      checked++
    }
  assert.ok(checked, 'need fielders')
})

// A man near a wall used to be hidden by it, because the lens was in the stands (#214).
test('the wall never comes between the close-up and the fielder', () => {
  const side = (a, b, p) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
  const between = (a, b, { from, to }) =>
    side(a, b, from) * side(a, b, to) < 0 && side(from, to, a) * side(from, to, b) < 0
  let turned = 0, usual = 0
  for (const { play, park, timing, events } of all) {
    const sides = walls(park).filter((w) => w.height > 0)
    const open = { ...park, fence: [], foulWalls: [] }
    for (const actor of play.actors.filter((a) => a.fielding)) {
      const shots = []
      for (let t = 0; t <= play.duration; t += 0.2) shots.push(shotAt('fielder-' + role(actor), t, timing, events, play))
      const look = (inPark) => {
        const frames = shots.map((shot) => framing(play, 0, shot, 1.6, events, { base: park.base, park: inPark }))
        return {
          ways: new Set(frames.map(({ position: p, target: at }) => Math.atan2(p.y - at.y, p.x - at.x).toFixed(6))),
          hidden: frames.filter(({ position: p, target: at }) =>
            sides.some((w) => between([at.x, at.y], [p.x, p.y], w))).length,
        }
      }
      const { ways, hidden } = look(park), before = look(open)
      assert.equal(hidden, 0, `${play.index}: a wall hides fielder ${role(actor)}`)
      assert.equal(ways.size, 1, 'the lens keeps one direction for the whole play')
      if (before.hidden) {
        turned++
        assert.notDeepEqual(ways, before.ways)
      } else if ([...ways][0] === [...before.ways][0]) usual++
    }
  }
  assert.ok(turned && usual > turned, `need a fielder near a wall, and most in the open (${turned}, ${usual})`)
})
