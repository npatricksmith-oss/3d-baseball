// Hands, mitts and protective gear as they look from close up (#226).
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Color, Group, Matrix4, Raycaster, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { canGather } from './exchange.js'
import { mitt } from './hands.js'
import { reels } from './movement-fixtures.js'
import { reel } from './pool-games.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { swingPose } from './swing.js'
import { fieldingAt } from './tags.js'
import { kits } from './uniform.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)
const athlete = { scene, maps: {} }
const { plays, park } = reel()

function cast(objects, from, direction) {
  const [hit] = new Raycaster(from, direction).intersectObjects(objects, true)
  return hit
}

test('each kind of mitt holds the ball in an open pocket, on either hand', () => {
  for (const position of [2, 3, 6]) for (const gloveArm of [0, 1]) {
    const world = new Group()
    const move = mitt(world, position, 0)
    move({ gloveArm, glove: { frame: new Matrix4(), close: 0 } }, { hand: new Vector3() })
    world.updateMatrixWorld(true)
    // The ball comes in along +X. Nothing is in its way, and there is leather right behind it.
    const hit = cast([world], new Vector3(-0.4, 0, 0), new Vector3(1, 0, 0))
    assert.ok(hit, `mitt ${position} has a hole in the pocket`)
    assert.ok(Math.abs(hit.point.x) < 0.037, `mitt ${position}: leather ${hit.point.x} m from the middle of the ball`)
  }
})

test('the catcher and the first baseman wear mitts without fingers, the rest a glove', () => {
  const size = (position) => {
    const world = new Group()
    mitt(world, position, 0)
    return world.children[0].children.map((m) => m.geometry.attributes.position.count).join()
  }
  const glove = size(6)
  for (const position of [1, 4, 5, 7, 8, 9]) assert.equal(size(position), glove)
  assert.equal(new Set([glove, size(2), size(3)]).size, 3)
})

test('a hitter has a guard in front of the shin nearest the pitcher, over the trousers of every build', () => {
  const sides = new Set()
  for (const play of [...plays, ...reels().flatMap((r) => r.plays)]) {
    const batter = play.actors.find((a) => a.id === play.batter)
    const { batting } = review(play)
    if (!batting) continue
    const seen = plays.includes(play) ? 15 : 3
    for (let playerId = 0; playerId < seen; playerId++) {
      const actor = { ...batter, playerId }
      const pose = swingPose(play, actor, -0.3, batting, park.base)
      const world = new Group()
      const move = playerRig(world, athlete, actor, pose.mirror)
      move(pose, -0.3)
      const guard = world.getObjectByName('shin-guard')
      assert.equal(guard.visible, false, 'a man on the bases wears no guard')
      move({ ...pose, batting: true }, -0.3)
      assert.equal(guard.visible, true)
      world.updateMatrixWorld(true)
      sides.add(pose.mirror)
      const [other, lead] = pose.legs.map((leg) => leg.ankle.y)
      assert.ok(lead > other, 'the guard is on the back leg')
      const meshes = []
      world.traverse((o) => o.isMesh && meshes.push(o))
      const front = new Vector3(-1, 0, 0).transformDirection(guard.matrixWorld)
      for (const z of [0.12, 0.17, 0.22, 0.27]) for (const y of [-0.03, 0, 0.03]) {
        const at = new Vector3(0, y, z).applyMatrix4(guard.matrixWorld)
        const hit = cast(meshes, at.clone().addScaledVector(front, 0.3), front.clone().negate())
        assert.equal(hit?.object, guard, `player ${playerId}: ${hit?.object.name || 'cloth'} shows through the guard at ${z}`)
      }
    }
  }
  assert.equal(sides.size, 2, 'no hitters from both sides of the plate')
})

test('batting gloves carry the club colour on the back of the hand and stay white in the palm', () => {
  const hitters = plays.map((play) => play.actors.find((a) => a.id === play.batter)).filter(Boolean)
  assert.ok(hitters.length, 'no hitters')
  for (const batter of hitters) for (const [team, kit] of kits.entries()) {
    const world = new Group()
    playerRig(world, athlete, { ...batter, id: (batter.id & 127) + 256 * team }, 1)
    const club = new Color(kit.gear ?? kit.primary).convertLinearToSRGB()
    for (const side of ['l', 'r']) for (const level of ['', 'Low']) {
      const { geometry, material: { map } } = world.getObjectByName('Hand_' + side + level)
      const { uv1, normal, position } = geometry.attributes
      const { data, width } = map.image
      assert.equal(map.channel, 1)
      const share = { up: [0, 0], down: [0, 0] }
      for (let i = 0; i < position.count; i++) {
        // At rest the arms hang out to the sides with the palms down.
        const face = normal.getY(i) > 0.7 ? share.up : normal.getY(i) < -0.7 ? share.down : null
        if (!face) continue
        face[1]++
        const at = 4 * Math.min(width - 1, Math.floor(uv1.getX(i) * width))
        const near = Math.hypot(data[at] / 255 - club.r, data[at + 1] / 255 - club.g, data[at + 2] / 255 - club.b) < 0.05
        if (near) face[0]++
      }
      const [up, down] = [share.up, share.down].map(([a, b]) => a / b)
      assert.ok(up > 0.1, `Hand_${side}${level}: ${up} of the back in the club colour`)
      assert.equal(down, 0)
    }
  }
})

test('the bare hand is closed round the ball after the handoff, whichever hand he throws with', () => {
  let checked = 0
  const v = new Vector3()
  for (const play of [...plays, ...reels().flatMap((r) => r.plays)]) for (const throws of [-1, 1]) {
    const copy = structuredClone(play)
    for (const a of copy.actors) if (a.fielding) a.throwingSide = throws
    const { timing, events } = review(copy)
    for (const event of events.filter(canGather)) {
      const at = (t) => fieldingAt(copy, events, t, timing?.contact, park.base)
      const { gloveArm } = at(event.at).pose
      assert.equal(gloveArm, throws < 0 ? 1 : 0)
      const world = new Group()
      const move = playerRig(world, athlete, event.actor, 1, gloveArm)
      const hand = world.getObjectByName(gloveArm ? 'Hand_l' : 'Hand_r')
      // Past the longest gather, before the release opens the fingers.
      const t = event.throwAt - 0.13
      const { pose, ball } = at(t)
      if (t - event.at < 0.4) continue
      move(pose, t)
      world.updateMatrixWorld(true)
      let closest = Infinity
      for (let i = 0; i < hand.geometry.attributes.position.count; i++)
        closest = Math.min(closest, hand.getVertexPosition(i, v).applyMatrix4(hand.matrixWorld).distanceTo(ball))
      assert.ok(closest > 0.034 && closest < 0.042, `fingers ${closest} m from the middle of the ball, throwing side ${throws}`)
      checked++
    }
  }
  assert.ok(checked >= 4, `only ${checked} handoffs`)
})
