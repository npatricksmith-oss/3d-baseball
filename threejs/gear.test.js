// Hands, mitts and protective gear as they look from close up (#226).
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Box3, Color, Group, Matrix4, Raycaster, Triangle, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { shoulderCap, solveArm } from './arms.js'
import { bareHanded } from './bare-hand.js'
import { BALL_RADIUS } from './ball-trail.js'
import { canGather } from './exchange.js'
import { flips } from './flip-throw.js'
import { prepareOpening, trackTransfer } from './glove-transfer.js'
import { mitt } from './hands.js'
import { stagedPlay } from './moment.js'
import { fromTheMound } from './on-the-mound.js'
import { reels } from './movement-fixtures.js'
import { reel } from './pool-games.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { backCurve } from './spine.js'
import { swingPose } from './swing.js'
import { fieldingAt, prepareTransfers } from './tags.js'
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

function glove(position, gloveArm, far = false) {
  const world = new Group()
  const move = mitt(world, position, 0, far)
  const frame = new Matrix4(), hand = new Vector3()
  const mesh = world.getObjectByName('mitt').children[0]
  function bend(close) {
    move({ gloveArm, glove: { frame, close } }, { hand })
    world.updateMatrixWorld(true)
    return new Box3().setFromObject(world, true).getSize(new Vector3())
  }
  return { world, bend, mesh }
}

test('the ball seats against the leather through the whole close, on either hand and at both distances', () => {
  const origin = new Vector3(), hit = new Vector3(), tri = new Triangle()
  for (const position of [1, 2, 3, 6, 8]) for (const far of [false, true]) for (const arm of [0, 1]) {
    const { world, mesh, bend } = glove(position, arm, far)
    const { index, attributes } = mesh.geometry
    const label = [position, far, arm].join('/')
    const open = bend(0)
    const seat = cast([world], new Vector3(-0.4, 0, 0), new Vector3(1, 0, 0))
    assert.ok(seat && Math.abs(seat.point.x - BALL_RADIUS) < 0.001, 'open pocket ' + label)
    assert.ok(open.y > 0.23 && open.y < 0.30 && open.z > 0.23 && open.z < 0.31, label)
    assert.ok(index.count / 3 < (far ? 260 : 8000), 'triangle budget ' + label)
    const vertices = Array.from({ length: attributes.position.count }, () => new Vector3())
    for (const close of [0, 0.25, 0.5, 0.75, 1]) {
      const size = bend(close)
      if (close === 1) assert.ok(size.y < 0.9 * open.y && size.x > open.x, 'wrap ' + label)
      // The sleeve is about 42 mm thick from the wrist centre (x = 76 mm).
      // Its front must stay behind leather, including on either side of the heel.
      for (const y of [-0.023, 0, 0.023]) for (const z of [-0.055, -0.068, -0.085]) {
        const heel = cast([world], new Vector3(-0.4, y, z), new Vector3(1, 0, 0))
        assert.ok(heel && heel.point.x < 0.034, 'cuff exposed ' + label)
      }
      // At a sharp wrist bend the cuff tips forward to x = 12 mm.
      for (const y of [-0.012, 0, 0.012]) for (const z of [-0.059, -0.063]) {
        const heel = cast([world], new Vector3(-0.4, y, z), new Vector3(1, 0, 0))
        assert.ok(heel && heel.point.x < 0.01, 'bent wrist exposed ' + label)
      }
      // On a two-handed infield pickup the free fingertips reach
      // 12 mm forward of the wrist pad beside the ball.
      if (position === 6) for (const [y, z] of [[25, -59], [26, -56], [24, -63]]) {
        const heel = cast([world], new Vector3(-0.4, (arm ? -y : y) / 1000, z / 1000), new Vector3(1, 0, 0))
        assert.ok(heel && heel.point.x < -0.012, 'fingertips through the heel ' + label)
      }
      vertices.forEach((v, i) => mesh.getVertexPosition(i, v).applyMatrix4(mesh.matrixWorld))
      let closest = Infinity
      for (let i = 0; i < index.count; i += 3) {
        tri.set(vertices[index.getX(i)], vertices[index.getX(i + 1)], vertices[index.getX(i + 2)])
        closest = Math.min(closest, tri.closestPointToPoint(origin, hit).length())
      }
      assert.ok(Math.abs(closest - BALL_RADIUS) < 0.001, label + ' ball to hide ' + closest)
    }
    assert.deepEqual(bend(0), open, 'a reverse seek restores the glove')
  }
})

// Test the moving ball against the actual triangles, including the
// binding. A fixed probe at the pocket misses contact on the way out.
function clearance(position, far) {
  const world = new Group()
  const move = mitt(world, position, 0, far)
  const mesh = world.getObjectByName('mitt').children[0]
  const { attributes, index } = mesh.geometry
  const vertices = Array.from({ length: attributes.position.count }, () => new Vector3())
  const tri = new Triangle(), hit = new Vector3()
  const tip = new Vector3()
  return (pose, ball, previous, label) => {
    move(pose, pose.arms[pose.gloveArm])
    world.updateMatrixWorld(true)
    // Work in the hand frame so an ordinary wrist swing cannot hide a
    // jump in the leather. Follow the tips and binding through the entire
    // return, including the part where the ball is out of reach.
    const step = Math.ceil(vertices.length / 72)
    if (previous.rotation) {
      const turn = previous.rotation.angleTo(mesh.quaternion)
      assert.ok(turn < 0.5, label + ' glove turn in 1/120 s ' + turn)
    }
    previous.rotation = mesh.quaternion.clone()
    for (let i = 0; i < vertices.length; i += step) {
      mesh.getVertexPosition(i, tip).applyMatrix4(mesh.matrix)
      const was = previous.vertices.get(i)
      if (was) {
        const motion = tip.distanceTo(was)
        assert.ok(motion < 0.09, label + ' glove movement in 1/120 s ' + motion)
        was.copy(tip)
      } else previous.vertices.set(i, tip.clone())
    }
    if (ball.distanceTo(pose.arms[pose.gloveArm].hand) > 0.34) return null
    // On the way out the heel must still cover the catcher's cuff.
    // His padded sleeve is about 34 mm thick at the strap.
    if (position === 2) {
      const cuff = mesh.worldToLocal(pose.arms[pose.gloveArm].wrist.clone())
      assert.ok(cuff.x > 0.034, 'catcher cuff through the heel during the transfer')
    }
    const center = mesh.worldToLocal(ball.clone())
    for (let i = 0; i < vertices.length; i++) mesh.getVertexPosition(i, vertices[i])
    let closest = Infinity
    for (let i = 0; i < index.count; i += 3) {
      tri.set(vertices[index.getX(i)], vertices[index.getX(i + 1)], vertices[index.getX(i + 2)])
      closest = Math.min(closest, tri.closestPointToPoint(center, hit).distanceToSquared(center))
    }
    return Math.sqrt(closest) - BALL_RADIUS
  }
}

test('a direct seek into a clean gather uses only the current pose', () => {
  const sample = () => assert.fail('a clean gather should not reconstruct other frames')
  for (const gloveArm of [0, 1]) for (const far of [false, true]) {
    const event = { actor: { id: 6 }, at: 0, throwAt: 1, releaseHeight: 1.5, target: new Vector3(1, 0, 0) }
    assert.ok(canGather(event))
    assert.equal(prepareOpening(event, sample), false)
    const world = new Group(), move = mitt(world, 6, 0, far)
    const mesh = world.getObjectByName('mitt').children[0]
    const arms = [{ hand: new Vector3() }, { hand: new Vector3() }]
    const glove = { frame: new Matrix4(), close: 1, exchangeAt: 0.285, exchange: 1.1 }
    arms[1 - gloveArm].hand.set(0, 0.04, 0)
    trackTransfer(glove, event, glove.exchange * glove.exchangeAt, sample)
    move({ arms, gloveArm, glove }, arms[gloveArm])
    assert.equal(mesh.morphTargetInfluences[1], 1)
    assert.ok(mesh.position.x > 0, 'pocket gives as the bare hand passes the rim')
  }
})

test('the leather clears the moving ball through the whole exchange on either hand and at both distances', (ctx) => {
  const checks = new Map()
  let count = 0, samples = 0, returns = 0
  const tags = new Set()
  // Look for a tag followed by a throw as well as ordinary exchanges.
  const games = [3, 7, 24727]
  for (const seed of [...games, 27, 28, 29, 30, 31]) {
    const tagsOnly = !games.includes(seed)
    if (tagsOnly && tags.size === 2) break
    const game = wholeGame(seed)
    for (const play of game.plays) for (const side of [-1, 1]) {
      if (!play.catches?.some((c) => c.throwAt != null)) continue
      if (tagsOnly && !review(play).events.some((e) => e.tags.length && e.throwAt)) continue
      const copy = structuredClone(play)
      for (const a of copy.actors) if (a.fielding) a.throwingSide = side
      const { timing, events } = review(copy)
      for (const event of events) {
        const { actor, at, throwAt } = event
        if (throwAt == null || event.reachOnly || bareHanded(event)) continue
        const position = actor.id & 127
        if (!checks.has(position)) checks.set(position, [false, true].map((far) => clearance(position, far)))
        const previous = [0, 1].map(() => ({ vertices: new Map() }))
        let leaving = false
        for (let tick = 0; at + tick / 120 < throwAt; tick++) {
          const t = at + tick / 120
          // Exercise both paths: sampled ahead during playback or fitted
          // immediately when the viewer seeks straight to the handoff.
          if (side > 0) prepareTransfers(copy, events, t, timing?.contact ?? 0, game.park)
          const held = fieldingAt(copy, events, t, timing?.contact ?? 0, game.park.base, game.park)
          if (!held?.ball || held.actor !== actor) continue
          const { pose, ball } = held
          const arm = pose.arms[pose.gloveArm]
          const target = ball.clone()
          for (const [i, a] of pose.arms.entries())
            solveArm(a, shoulderCap(pose, a), i ? 1 : -1, profile(actor).stature, a === arm ? pose.glove : null)
          for (const [level, check] of checks.get(position).entries()) {
            const label = `position ${position} arm ${pose.gloveArm} level ${level} at ${t}`
            const gap = check(pose, ball, previous[level], label)
            if (gap == null) {
              returns++
              continue
            }
            assert.ok(gap >= -0.001, label + ' clearance ' + gap)
            samples++
          }
          assert.deepEqual(ball, target, 'fitting the glove moved the ball')
          if (ball === pose.arms[1 - pose.gloveArm].hand && ball.distanceTo(arm.hand) > 0.01) leaving = true
        }
        if (leaving) {
          count++
          if (event.tags.length) tags.add(side)
        }
      }
    }
  }
  assert.ok(count, 'no transfers')
  assert.equal(tags.size, 2, 'missing tag-to-throw exchanges on both hands')
  assert.ok(returns, 'no release motion beyond the glove')
  ctx.diagnostic(`${count} transfers, ${samples} ball and glove checks, ${returns} distant release checks`)
})

// A pitcher setting for an easy return can brush past the heel a
// second time. A direct seek must fit that pass without replaying
// every 8 ms of the intervening hold. Count pose solves, not wall time.
test('a slow pitcher return clears the ball without sampling the whole hold', (ctx) => {
  const checks = [false, true].map((far) => clearance(1, far))
  let count = 0, samples = 0, most = 0
  for (const seed of [5, 29, 40, 41, 48]) {
    const { plays, park } = wholeGame(seed)
    for (const [i, recording] of plays.entries()) {
      if (!recording.catches?.some((c) => c.throwAt != null)) continue
      const returns = (e) => (e.actor.id & 127) === 1 && e.kind === 'easy' &&
        e.throwAt - e.at >= 0.95 && !e.reachOnly && !bareHanded(e)
      if (!review(recording).events.some(returns)) continue
      const play = stagedPlay(recording, park, plays[i + 1])
      const { events, timing } = review(play)
      const contact = timing?.contact ?? 0
      const level = fromTheMound(play, events, contact, park) ?? { play, events }
      for (const event of level.events.filter(returns)) {
        const { at, throwAt, actor } = event
        const get = (t) => fieldingAt(level.play, level.events, t, contact, park.base, park)
        let probes = 0
        const sample = (t) => {
          probes++
          return get(t).pose
        }
        const previous = checks.map(() => ({ vertices: new Map() }))
        for (let tick = 0; at + tick / 120 < throwAt; tick++) {
          const t = at + tick / 120
          const { pose, ball } = get(t)
          trackTransfer(pose.glove, event, t, sample)
          const arm = pose.arms[pose.gloveArm]
          solveArm(arm, shoulderCap(pose, arm), pose.gloveArm ? 1 : -1, profile(actor).stature, pose.glove)
          for (const [k, check] of checks.entries()) {
            const gap = check(pose, ball, previous[k], 'pitcher return')
            if (gap == null) continue
            assert.ok(gap >= -0.001, 'ball through pitcher glove at ' + t)
            samples++
          }
        }
        assert.ok(probes < 24 + 14 * (throwAt - at), 'too many probes on a direct seek ' + probes)
        most = Math.max(most, probes)
        count++
      }
    }
  }
  assert.ok(count && most && samples, 'no constrained pitcher returns')
  ctx.diagnostic(`${count} pitcher returns, ${samples} ball checks, at most ${most} probes`)
})

// Check the solved forearms against the triangles of the bent shirt
// and both trouser legs. A hand outside the jersey can still leave an
// elbow buried in a raised knee. Sample a 40 mm radius along the arm.
function checkForearms(mesh, arms, label, panels) {
  const { position } = mesh.geometry.attributes
  const index = mesh.geometry.index
  const vertices = Array.from({ length: position.count }, (_, i) =>
    mesh.getVertexPosition(i, new Vector3()).applyMatrix4(mesh.matrixWorld))
  const tri = new Triangle(), box = new Box3(), point = new Vector3(), near = new Vector3()
  for (const { elbow, wrist } of arms) {
    const bounds = new Box3().setFromPoints([elbow, wrist]).expandByScalar(0.04)
    for (let i = 0; i < index.count; i += 3) {
      const a = index.getX(i)
      // The distant jersey (0) and trousers (1) share one mesh with the limbs.
      if (panels && panels.getX(a) > 1) continue
      tri.set(vertices[a], vertices[index.getX(i + 1)], vertices[index.getX(i + 2)])
      if (!bounds.intersectsBox(box.setFromPoints([tri.a, tri.b, tri.c]))) continue
      for (let k = 0; k <= 12; k++) {
        point.lerpVectors(elbow, wrist, k / 12)
        tri.closestPointToPoint(point, near)
        assert.ok(near.distanceTo(point) >= 0.04, 'forearm through clothing ' + label)
      }
    }
  }
}

// Prove separation from the actual bent shirt. Checking just the pocket
// against the ball can miss a handoff that goes right through the ribs.
test('low underhand transfers stay in front of the jersey on both hands at both distances', (ctx) => {
  const roles = new Set(), v = new Vector3()
  let transfers = 0, samples = 0
  function edge(mesh, front, foremost) {
    let bound = foremost ? -Infinity : Infinity
    for (let i = 0; i < mesh.geometry.attributes.position.count; i++) {
      const projection = mesh.getVertexPosition(i, v).applyMatrix4(mesh.matrixWorld).dot(front)
      bound = foremost ? Math.max(bound, projection) : Math.min(bound, projection)
    }
    return bound
  }
  for (const seed of [4, 22, 29, 46]) {
    const game = wholeGame(seed)
    for (const original of game.plays) for (const side of [-1, 1]) {
      if (!original.catches?.some((c) => c.throwAt != null)) continue
      const play = structuredClone(original)
      for (const a of play.actors) if (a.fielding) a.throwingSide = side
      const { timing, events } = review(play)
      for (const event of events) {
        const { actor, at, throwAt } = event
        if (!flips(event) || event.height >= 0.35 || throwAt - at < 0.5 ||
            event.reachOnly || bareHanded(event) || event.bag || event.tags.length || event.touches.length ||
            event.receive || event.diving || event.riseAt) continue
        const position = actor.id & 127
        const held = (t) => fieldingAt(play, events, t, timing?.contact ?? 0, game.park.base, game.park)
        const meet = at + Math.min(0.25, (throwAt - at) * 0.35)
        const arm = side > 0 ? 0 : 1
        const world = new Group(), small = new Group()
        const draw = playerRig(world, athlete, actor, 1, arm)
        const distant = playerRig(small, athlete, actor, 1, arm, true)
        const panels = scene.getObjectByName('Field').geometry.attributes._panel
        const legs = []
        world.traverse((o) => {
          if (o.isSkinnedMesh && o.skeleton.bones.length === 4 && (!o.name || o.name === 'trousers')) legs.push(o)
        })
        assert.equal(legs.length, 2)
        const shirt = world.getObjectByName('jersey')
        const gloves = [world, small].map((group) => group.getObjectByName('mitt').children[0])
        for (let tick = -4; tick <= 10; tick++) {
          const t = meet + tick / 80
          const { pose, ball } = held(t)
          const label = `position ${position}, arm ${arm} at ${t}`
          assert.equal(pose.gloveArm, arm, label)
          assert.equal(pose.glove.exchangeAt, meet, label)
          assert.equal(ball, pose.arms[tick < 0 ? arm : 1 - arm].hand, label)
          draw(pose, t)
          distant(held(t).pose, t)
          world.updateMatrixWorld(true)
          small.updateMatrixWorld(true)
          // Follow both forearms through the gather until the free hand
          // has cleared the glove and is swinging down into the toss.
          if (tick <= 0 || pose.arms[0].hand.distanceTo(pose.arms[1].hand) < 0.34) {
            for (const mesh of [shirt, ...legs]) checkForearms(mesh, pose.arms, label)
            checkForearms(small.getObjectByName('Field'), pose.arms, label, panels)
          }
          const front = backCurve(pose)(0.68).back.negate()
          const chest = edge(shirt, front, true)
          for (const mesh of gloves) assert.ok(edge(mesh, front, false) > chest, 'glove behind shirt ' + label)
          for (const a of pose.arms) assert.ok(a.wrist.dot(front) - 0.04 > chest, 'wrist behind shirt ' + label)
          assert.ok(ball.dot(front) - BALL_RADIUS > chest, 'ball behind shirt ' + label)
          samples++
        }
        draw.dispose()
        distant.dispose()
        transfers++
        roles.add(position)
      }
    }
  }
  assert.ok(roles.has(3) && roles.size > 1, 'no first baseman or comparison position')
  ctx.diagnostic(`${transfers} low transfers across ${roles.size} positions, ${samples} poses`)
})

test('the supporting fingertips stay clear of the ball on a two-handed pickup', (ctx) => {
  const v = new Vector3()
  let samples = 0
  for (const seed of [3, 7]) {
    const game = wholeGame(seed)
    for (const play of game.plays) {
      const { events, timing } = review(play)
      for (const event of events) {
        if (event.throwAt == null || event.height > 0.3 || event.reachOnly || bareHanded(event)) continue
        const world = new Group()
        let move
        // Check the rise as well as the first touch. The open fingers
        // on the back of the glove can reach farther in as he lifts it.
        for (let tick = 0; tick <= 10; tick++) {
          const t = event.at + tick / 100
          const held = fieldingAt(play, events, t, timing?.contact ?? 0, game.park.base, game.park)
          if (held?.actor !== event.actor) continue
          const { pose, ball } = held
          const bare = pose.arms[1 - pose.gloveArm]
          if (ball !== pose.arms[pose.gloveArm].hand || !(bare.open > 0.75) || bare.hand.distanceTo(ball) > 0.17) continue
          move ??= playerRig(world, athlete, event.actor, 1, pose.gloveArm)
          move(pose, t)
          world.updateMatrixWorld(true)
          const hand = world.getObjectByName(pose.gloveArm ? 'Hand_l' : 'Hand_r')
          let nearest = Infinity
          for (let i = 0; i < hand.geometry.attributes.position.count; i++)
            nearest = Math.min(nearest, hand.getVertexPosition(i, v).applyMatrix4(hand.matrixWorld).distanceTo(ball))
          assert.ok(nearest > BALL_RADIUS, `supporting finger ${nearest} m from ball center at ${t}`)
          samples++
        }
        move?.dispose()
      }
    }
  }
  assert.ok(samples, 'no two-handed pickups')
  ctx.diagnostic(`${samples} supporting hand poses`)
})

test('each position gets its own web and glove outline', () => {
  for (const arm of [0, 1]) for (const far of [false, true]) {
    const gloves = Array.from({ length: 9 }, (_, i) => glove(i + 1, arm, far))
    const sizes = gloves.map(({ bend }) => bend(0))
    const [pitcher, catcher, first, infield, , , outfield] = sizes
    assert.ok(outfield.z > infield.z + 0.025 && first.z > infield.z + 0.025)
    assert.ok(catcher.y > first.y + 0.01 && catcher.z < first.z - 0.02)
    assert.ok(pitcher.z > infield.z && pitcher.z < outfield.z)
    // Probe the open spaces and posts on the thumb side, not vertex counts.
    const webs = gloves.map(({ world }) => [0.033, 0.052, 0.069].map((y) =>
      Boolean(cast([world], new Vector3(-0.4, arm ? -y : y, 0.077), new Vector3(1, 0, 0)))))
    for (const web of webs.slice(3, 6)) assert.deepEqual(web, [false, true, false])
    for (const web of webs.slice(6)) assert.deepEqual(web, [true, false, true])
    assert.deepEqual(webs[0], [true, true, true])
    assert.deepEqual(webs[1], [true, true, true])
  }
})

test('the distant player hides only the hand wearing the mitt', () => {
  const original = scene.getObjectByName('Field').geometry.attributes
  const fielders = plays.flatMap((play) => play.actors.filter((a) => a.fielding))
  assert.ok(fielders.length)
  for (const arm of [0, 1]) for (const actor of fielders) {
    const world = new Group()
    playerRig(world, athlete, actor, 1, arm, true)
    const { index } = world.getObjectByName('Field').geometry
    const hands = new Set()
    for (const i of index.array) if (original._panel.getX(i) === 6)
      hands.add(original.position.getX(i) > 0 ? 0 : 1)
    assert.deepEqual([...hands], [1 - arm])
  }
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
