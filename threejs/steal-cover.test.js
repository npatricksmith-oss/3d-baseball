import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Box3, Group, Ray, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { gamesUntil } from './movement-fixtures.js'
import { stagedPlay } from './moment.js'
import { review } from './review.js'
import { playerPose } from './defense.js'
import { fieldingAt } from './tags.js'
import { playerRig } from './rig.js'
import { across, angle, bagOffset, forward, turn } from './motion.js'
import { cleatRise } from './cleat.js'
import { poseAt } from './tracks.js'
import { stealCover } from './steal-cover.js'

// Every steal of second or third with a throw and a tag in these games (#655).
const stealsIn = ({ plays, park }) =>
  plays.flatMap((raw, i) => {
    if (!raw.catches?.some((c) => c.tags?.length) || raw.pitch?.contact != null) return []
    const { base } = park
    const play = stagedPlay(raw, park, plays[i + 1])
    const { events } = review(play)
    const event = events.at(-1)
    const plan = event && stealCover(play, event.actor, event, base)
    if (!plan) return []
    const contact = events[0].at
    const field = (t) => {
      const move = fieldingAt(play, events, t, contact, base)
      return move?.actor === event.actor ? move.pose : playerPose(play, event.actor, t, contact, events, base)
    }
    const runner = play.actors.find((a) => a.id === event.tags[0].runner)
    const slide = (t) => playerPose(play, runner, t, contact, events, base)
    return [{ play, event, plan, base, field, slide, runner }]
  })
// The glove is down and waits for him. This is rare.
const outOnSlide = ({ plan }) => plan.tag <= plan.slide.end + 0.001
const steals = (await gamesUntil([1, 2, 3, 7, 42], [
  (game) => stealsIn(game).some(outOnSlide),
  (game) => stealsIn(game).some(({ plan }) => plan.step.length() > 0.4),
])).flatMap(stealsIn)
const some = (list) => (assert.ok(list.length, 'no examples'), list)

test('the man covering a steal shuffles square to the hitter until the pitch is by', () => {
  for (const { event, plan, field } of some(steals)) {
    for (let t = plan.start + 0.35; t <= plan.plate; t += 0.05) {
      const home = angle(poseAt(event.actor.track, t).position.negate())
      const { chest } = field(t)
      assert.ok(Math.abs(turn(home, chest, 1) - home) < 0.35, `${chest - home} rad at ${t}`)
    }
  }
})

test('he straddles the bag before the throw comes, low, with the runner lane open', () => {
  let checked = 0
  for (const { event, plan, field, base } of some(steals)) {
    const { bag, right, out, rest, at, slide } = plan
    // Late men and wide throws leave no still moment to look at.
    if (at - rest < 0.35 || plan.step.length() > 0.02) continue
    checked++
    const t = at - 0.31
    const pose = field(t)
    const lane = across(slide.heading)
    for (const [i, side] of [-1, 1].entries()) {
      const { ankle } = pose.legs[i]
      const from = ankle.clone().sub(bag)
      assert.ok(side * from.dot(right) > 0.3, 'one foot on each side')
      assert.ok(cleatRise(pose.legs[i], bagOffset(ankle, base)) <= 0, 'neither foot is on the bag')
      const ahead = from.dot(forward(slide.heading))
      assert.ok(ahead > 0 || Math.abs(from.dot(lane)) > 0.3, 'the lane is open')
    }
    assert.ok(Math.abs(turn(plan.face, pose.chest, 1) - plan.face) < 0.1)
    assert.ok(pose.pelvis.z < 0.75 && pose.pelvis.clone().sub(bag).dot(out) < 0)
    const glove = pose.arms[pose.gloveArm].hand
    assert.ok(glove.z > pose.pelvis.z && glove.z < pose.neck.z, 'a chest-high target')
    // The ball comes to him. He is never more than a short reach in front of the bag.
    assert.ok(field(at).pelvis.clone().sub(bag).dot(out) < 0)
    assert.ok(field(at).arms[pose.gloveArm].hand.distanceTo(event.point) < 0.001)
  }
  assert.ok(checked, 'no throws taken from the straddle')
})

test('he leaves the straddle for a wide throw and comes back to the bag to tag', () => {
  for (const { event, plan, field } of some(steals.filter(({ plan }) => plan.step.length() > 0.4))) {
    const away = (t) => field(t).pelvis.clone().sub(plan.center(plan.rest)).setZ(0).length()
    assert.ok(field(event.at).arms[field(event.at).gloveArm].hand.distanceTo(event.point) < 0.001)
    assert.ok(away(plan.at) > away(plan.tag) + 0.1)
    assert.ok(away(plan.tag) < 0.8)
  }
})

test('he moves without jumps from the shuffle to the end of the tag', () => {
  const hz = 120
  for (const { play, field } of some(steals)) {
    let last
    for (let t = -1; t <= play.duration; t += 1 / hz) {
      const { pelvis, neck, legs, arms } = field(t)
      const now = [[pelvis, 12], [neck, 13], ...legs.map((l) => [l.ankle, 22]), ...arms.map((a) => [a.hand, 24])]
      if (last) now.forEach(([p, limit], i) => assert.ok(p.distanceTo(last[i][0]) < limit / hz, `part ${i} at ${t}`))
      last = now.map(([p]) => [p.clone()])
    }
  }
})

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer, '')
const athlete = { scene, maps: {} }

function triangles(mesh, bounds) {
  const { index, attributes } = mesh.geometry
  const points = Array.from({ length: attributes.position.count }, (_, i) =>
    mesh.getVertexPosition(i, new Vector3()).applyMatrix4(mesh.matrixWorld))
  const faces = []
  for (let i = 0; i < (index?.count ?? points.length); i += 3) {
    const face = [0, 1, 2].map((j) => points[index ? index.getX(i + j) : i + j])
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
const meshes = (group) => {
  const list = []
  group.traverse((m) => m.isMesh && list.push(m))
  return list
}

test('the drawn glove meets the runner at the tag, and is down waiting for one who is out', () => {
  let waiting = 0
  for (const { event, plan, field, slide, runner } of some(steals)) {
    const world = new Group()
    const move = playerRig(world, athlete, runner, 1)
    const body = meshes(world)
    const other = new Group()
    const dress = playerRig(other, athlete, event.actor, 1, field(event.at).gloveArm)
    const mitt = meshes(other.getObjectByName('mitt'))
    const touching = (t) => {
      move(slide(t), t)
      dress(field(t), t)
      world.updateMatrixWorld(true)
      other.updateMatrixWorld(true)
      const leather = mitt.flatMap((m) => triangles(m))
      const bounds = leather.reduce((box, f) => box.union(f.box), new Box3())
      const near = body.flatMap((m) => triangles(m, bounds))
      return leather.some((a) => near.some((b) =>
        a.box.intersectsBox(b.box) && (crosses(a.face, b.face) || crosses(b.face, a.face))))
    }
    const { tag } = plan
    assert.ok(touching(tag), 'the glove misses him')
    for (const early of [0.02, 0.05]) assert.ok(!touching(tag - early), `touches ${early} s early`)
    if (outOnSlide({ plan })) {
      waiting++
      const hand = (t) => field(t).arms[field(t).gloveArm].hand
      assert.ok(hand(tag).z < 0.25)
      assert.ok(hand(tag - 0.02).distanceTo(hand(tag)) < 0.03, 'the glove is there first')
      if (plan.tag < plan.slide.end) assert.ok(!touching(tag + 0.14), 'the mitt stays in his path')
    }
    // Then he lifts it away. From his knee he keeps it on the runner a little longer.
    const after = tag + (plan.kneels ? 0.7 : 0.4)
    assert.ok(field(after).arms[field(after).gloveArm].hand.z > field(tag).arms[field(tag).gloveArm].hand.z + 0.2)
  }
  assert.ok(waiting, 'no runner out on his slide')
})
