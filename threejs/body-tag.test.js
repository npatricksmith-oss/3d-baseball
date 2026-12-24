import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Box3, Group, Ray, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { playerPose } from './defense.js'
import { fieldingAt } from './tags.js'
import { TAG_REACH_M, taggedLast, tagsShown } from './body-tag.js'
import { divesBack, stealSlide } from './field-slide.js'
import { finishRunners } from './runner-finish.js'
import { playerRig } from './rig.js'
import { poseAt } from './tracks.js'

// Every tag in these games on a runner who is up, or who slides on a ball in
// play (#663). Steals and dives back to a base have their own tags and tests.
const tags = []
for (const { plays, park: { base } } of await wholeGames(Array.from({ length: 24 }, (_, i) => i + 1)))
  for (const recorded of plays) {
    if (!recorded.catches?.some((c) => c.tags?.length)) continue
    const play = finishRunners(recorded, base)
    const { events } = review(play)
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
      const body = (t) => playerPose(play, runner, t, contact, events, base)
      const last = event.throwAt == null && i === event.tags.length - 1
      tags.push({ play, events, event, tag, runner, field, body, last })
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
    assert.ok(inside(at) < 0.1, `${inside(at)} of the glove is in him`)
    gaps.push(apart(at))
    assert.ok(gaps.at(-1) < 0.1, `the glove is ${gaps.at(-1)} m off him`)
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
