import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Box3, Group, Ray, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { playerPose } from './defense.js'
import { fieldingAt } from './tags.js'
import { segmentDistance } from './arms.js'
import { asDrawn } from './bat-hold.js'
import { TAG_REACH_M, bodyCapsules, taggedLast, tagsShown } from './body-tag.js'
import { divesBack, stealSlide } from './field-slide.js'
import { momentAt, stagedPlay } from './moment.js'
import { playerRig } from './rig.js'
import { poseAt } from './tracks.js'

// Every tag in these games on a runner who is up, or who slides on a ball in
// play (#663). Steals and dives back to a base have their own tags and tests.
// There are only about 14 in 24 games, too few to say what is usual. So 48, in
// two halves to keep fewer whole games in memory.
const tags = []
for (const from of [1, 25]) for (const { plays, park } of await wholeGames(Array.from({ length: 24 }, (_, i) => from + i)))
  for (const [n, recorded] of plays.entries()) {
    const { base } = park
    if (!recorded.catches?.some((c) => c.tags?.length)) continue
    const play = stagedPlay(recorded, park, plays[n + 1])
    const info = review(play)
    const { events } = info
    const contact = events[0]?.at
    for (const event of events) for (const [i, tag] of event.tags.entries()) {
      const runner = play.actors.find((a) => a.id === tag.runner)
      const dives = divesBack(play).some((d) => d.runner === tag.runner && tag.at >= d.leave && tag.at <= d.up)
      if (dives || stealSlide(play, runner)) continue
      const gap = poseAt(runner.track, tag.at).position.distanceTo(poseAt(event.actor.track, tag.at).position)
      if (gap > TAG_REACH_M) continue
      const field = (t) => {
        const move = fieldingAt(play, events, t, contact, base)
        return move?.actor === event.actor ? move.pose : playerPose(play, event.actor, t, contact, events, base)
      }
      const body = (t) => asDrawn(playerPose(play, runner, t, contact, events, base))
      const last = event.throwAt == null && i === event.tags.length - 1
      // Between the bodies and legs of the two as the viewer draws them. Arms may touch.
      const apart = (t) => {
        const { poseOf } = momentAt(play, t, info, park)
        const [a, b] = [event.actor, runner].map((man) => bodyCapsules(asDrawn(poseOf(man))).filter((_, j) => j < 2 || j > 5))
        return Math.min(...a.flatMap(([p, q, r]) => b.map(([s, u, v]) => segmentDistance(p, q, s, u) - r - v)))
      }
      tags.push({ play, recorded, events, event, tag, runner, field, body, last, apart })
    }
  }
const some = (list) => (assert.ok(list.length, 'no examples'), list)
const glove = (pose) => pose.arms[pose.gloveArm].hand

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer, '')
const athlete = { scene, maps: {} }
const meshes = (group) => {
  const list = []
  group.traverse((m) => m.isMesh && list.push(m))
  return list
}
const points = (mesh) => Array.from({ length: mesh.geometry.attributes.position.count }, (_, i) =>
  mesh.getVertexPosition(i, new Vector3()).applyMatrix4(mesh.matrixWorld))
function triangles(mesh, bounds) {
  const { index } = mesh.geometry
  const at = points(mesh)
  const faces = []
  for (let i = 0; i < (index?.count ?? at.length); i += 3) {
    const face = [0, 1, 2].map((j) => at[index ? index.getX(i + j) : i + j])
    const box = new Box3().setFromPoints(face)
    if (!bounds || box.intersectsBox(bounds)) faces.push({ face, box })
  }
  return faces
}
const ray = new Ray()
const crosses = (edges, face) => edges.some((a, i) => {
  const b = edges[(i + 1) % 3]
  ray.origin.copy(a)
  ray.direction.subVectors(b, a).normalize()
  const hit = ray.intersectTriangle(...face, false, new Vector3())
  return hit && a.distanceToSquared(hit) <= a.distanceToSquared(b)
})

function drawn({ event, runner, field, body }) {
  const world = new Group()
  const move = playerRig(world, athlete, runner, 1)
  const other = new Group()
  const dress = playerRig(other, athlete, event.actor, 1, field(event.at).gloveArm)
  const mitt = meshes(other.getObjectByName('mitt'))
  const skin = meshes(world)
  const draw = (t) => {
    move(body(t), t)
    dress(field(t), t)
    world.updateMatrixWorld(true)
    other.updateMatrixWorld(true)
  }
  return {
    // The share of the glove's surface that cuts the runner's.
    inside(t) {
      draw(t)
      const leather = mitt.flatMap((m) => triangles(m))
      const bounds = leather.reduce((box, f) => box.union(f.box), new Box3())
      const near = skin.flatMap((m) => triangles(m, bounds))
      return leather.filter((a) => near.some((b) =>
        a.box.intersectsBox(b.box) && (crosses(a.face, b.face) || crosses(b.face, a.face)))).length / leather.length
    },
    apart(t) {
      draw(t)
      const him = skin.flatMap(points)
      const leather = mitt.flatMap(points).filter((_, i) => i % 3 === 0)
      return Math.sqrt(leather.reduce((best, a) => him.reduce((d, b) => Math.min(d, a.distanceToSquared(b)), best), Infinity))
    },
  }
}

test('the drawn glove stops on the runner at the tag and does not sink into him', () => {
  const gaps = []
  for (const example of some(tags)) {
    const { inside, apart } = drawn(example)
    const { at } = example.tag
    // A little more of it for a low tag, where the leather closes round a shin.
    assert.ok(inside(at) < 0.12, `${inside(at)} of the glove is in him`)
    gaps.push(apart(at))
    assert.ok(gaps.at(-1) < 0.12, `the glove is ${gaps.at(-1)} m off him`)
    // By the time it is up, the glove is clear of him.
    if (example.last) assert.equal(inside(at + 0.6), 0)
  }
  gaps.sort((a, b) => a - b)
  assert.ok(gaps[gaps.length >> 1] < 0.04, `usually ${gaps[gaps.length >> 1]} m off him`)
})

test('after the last tag he lifts the glove to show the umpire, and then lowers it', () => {
  for (const { events, tag, field } of some(tags.filter((e) => e.last))) {
    const shown = field(tag.at + 0.75)
    assert.ok(glove(shown).z > shown.neck.z - 0.15, 'the glove is up')
    assert.ok(glove(shown).distanceTo(shown.arms[shown.gloveArm].shoulder) < 0.6, 'his arm is bent')
    assert.ok(shown.glove.close > 0.9, 'the ball is held')
    assert.ok(tagsShown(events) >= tag.at + 0.75, 'the picture runs that long')
    assert.ok(taggedLast(events).has(tag.runner), 'the runner keeps moving until then')
  }
})

test('the glove moves without jumps through the tag', () => {
  const hz = 120
  for (const { event, tag, field } of some(tags)) {
    let before
    const end = Math.min(event.throwAt ?? Infinity, tag.at + 2.2) - 0.2
    for (let t = Math.max(event.at, tag.at - 0.4); t < end; t += 1 / hz) {
      const now = glove(field(t)).clone()
      if (before) assert.ok(now.distanceTo(before) < 24 / hz, `${now.distanceTo(before) * hz} m/s at ${t - tag.at}`)
      before = now
    }
  }
})

test('the two men do not go through each other at a tag (#244)', () => {
  // With less time than this from the catch to the tag he cannot step aside first.
  for (const { play, event, tag, apart } of some(tags.filter(({ event, tag }) => tag.at - event.at > 0.4))) {
    const end = Math.min(event.throwAt ?? Infinity, play.duration, tag.at + 2)
    for (let t = tag.at - 0.3; t < end; t += 0.04) {
      const gap = apart(t)
      assert.ok(gap > -0.05, `${play.pitch.batter}: ${-gap} m inside him ${t - tag.at} s after the tag`)
    }
  }
})

test('he steps aside for a tag only between the ball and his next throw (#244)', () => {
  let aside = 0
  const spot = (track, t) => poseAt(track, t).position.setZ(0)
  for (const { recorded, event, tag } of some(tags)) {
    // The path that he steps aside from. It is the recorded one, unless he
    // first goes to a throw that is off line (wide-throw.js).
    const track = event.actor.stepsFrom?.to ?? recorded.actors.find((a) => a.id === event.actor.id).track
    const off = (t) => spot(event.actor.track, t).distanceTo(spot(track, t))
    for (const t of [event.at, event.throwAt, ...event.touches.map((e) => e.at)])
      if (t != null) assert.ok(off(t) < 0.01, `${off(t)} m from his place at ${t}`)
    if (tag.at <= track.at(-1)[0] && off(tag.at) > 0.1) aside++
    assert.ok(off(tag.at) < 1.1, `${off(tag.at)} m aside`)
  }
  assert.ok(aside, 'nobody stepped aside')
})
