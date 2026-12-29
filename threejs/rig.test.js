import { beatenOut, firstWith, matching, reels, relays, scoringDoubles, staysDown, turnaround, walkBacks } from './movement-fixtures.js'
import { exportReplay, pickedOff, savedPlays, wholeGame, reel } from './pool-games.js'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Box3, Group, Ray, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { playerPose } from './defense.js'
import { across, course, fitToBase, forward } from './motion.js'
import { fitMound } from './mound.js'
import { sideArm, slotOf } from './throw-arm.js'
import { ballAt } from './tracks.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { settleArm, shoulderCap, shoulderSettle, solveArm } from './arms.js'
import { BACK_RISE, playerRig } from './rig.js'
import { pelvisPitch } from './spine.js'
import { BUILD, STATURE, profile } from './profiles.js'
import { swingPose, swingTiming } from './swing.js'
import { onTheRun } from './run-throw.js'
import { softness } from './easy-throw.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)
const athlete = { scene, maps: {} }
const { plays, park } = reel()

// Exercise the actual rendered cloth, including the reflected box and both
// cuff lengths. The skeleton must update on a seek without rendering a frame
// in between, even when the player moves well outside the initial bounds.
test('both trouser legs keep their shape at the knee across a run and reverse seek', () => {
  for (const play of [...plays, ...scoringDoubles()]) {
    const actor = play.actors.find((a) => a.id === play.batter)
    const pose = (t) => swingPose(play, actor, t, swingTiming(play), park.base)
    const world = new Group()
    world.rotation.x = -Math.PI / 2
    const move = playerRig(world, athlete, actor, pose(0).mirror)
    const panels = []
    world.traverse((m) => {
      if (!m.isSkinnedMesh || m.skeleton.bones.length !== 4) return
      const { position } = m.geometry.attributes
      const ring = []
      for (let i = 0; i < position.count; i++) if (Math.abs(position.getZ(i)) < 0.002) ring.push(i)
      if (ring.length) panels.push({ m, ring })
    })
    assert.equal(panels.length, 2)
    function check(t) {
      const p = pose(t)
      move(p, t)
      world.updateMatrixWorld()
      return panels.map(({ m, ring }, side) =>
        ring.map((i) => {
          const v = m.getVertexPosition(i, new Vector3())
          const radius = v.distanceTo(p.legs[side].knee)
          assert.ok(radius > 0.052 && radius < 0.12)
          return v
        }),
      )
    }
    const initial = check(-1.24)
    for (const t of [0.36, 1.56, 3.2, play.duration]) check(t)
    assert.deepEqual(check(-1.24), initial)
  }
})

test('jersey covers both shoulders and stays tucked through a pitch', () => {
  for (const play of plays) {
    const actor = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const { timing, events } = review(play)
    const pose = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
    const world = new Group()
    const move = playerRig(world, athlete, actor, 1, pose(0).gloveArm)
    const jersey = world.getObjectByName('jersey')
    const { position } = jersey.geometry.attributes
    // The cloth over each shoulder is a piece of its own, between the shirt and the sleeve.
    const shoulders = ['shoulder_l', 'shoulder_r'].map((name) => world.getObjectByName(name))
    assert.ok(shoulders.every(Boolean))
    const v = new Vector3()
    for (const t of [-1.8, -0.78, -0.13, 0, 0.08, 0.29, 0.74, 0]) {
      const p = pose(t)
      move(p, t)
      world.updateMatrixWorld()
      const nearest = [Infinity, Infinity]
      // His belt tips with his trunk, and the shirt goes with it.
      const side = p.legs[1].hip.clone().sub(p.legs[0].hip).normalize()
      const belt = forward(p.hips).multiplyScalar(Math.tan(pelvisPitch(p))).add(new Vector3(0, 0, 1))
      belt.addScaledVector(side, -belt.dot(side)).normalize()
      for (let i = 0; i < position.count; i++) {
        jersey.getVertexPosition(i, v)
        // The part that is tucked in. Above it the cloth hangs 1 cm down over the belt.
        if (position.getZ(i) < 0.07) assert.ok(v.clone().sub(p.pelvis).dot(belt) < 0.086)
        if (position.getZ(i) < 0.4) continue
        for (const [j, arm] of p.arms.entries())
          nearest[j] = Math.min(nearest[j], v.distanceTo(arm.shoulder))
      }
      for (const [j, cloth] of shoulders.entries())
        for (let i = 0; i < cloth.geometry.attributes.position.count; i++)
          nearest[j] = Math.min(nearest[j], cloth.getVertexPosition(i, v).distanceTo(p.arms[j].shoulder))
      for (const d of nearest) assert.ok(d < 0.055, `gap of ${d} m at ${t} s`)
    }
  }
})

test('a wide shot sheds facial detail without losing the close-up on return', () => {
  for (const play of plays) {
    const actor = play.actors.find((a) => a.id === play.batter)
    const p = swingPose(play, actor, -1.2, swingTiming(play), park.base)
    const world = new Group()
    const move = playerRig(world, athlete, actor, p.mirror)
    function triangles(density) {
      move(p, -1.2, density)
      let count = 0
      world.traverseVisible((m) => {
        if (m.isMesh) count += m.geometry.index.count / 3
      })
      return count
    }
    const close = triangles(680)
    assert.ok(triangles(120) < 0.8 * close)
    assert.equal(triangles(680), close)
  }
})

function shoeBottom(mesh) {
  const { position } = mesh.geometry.attributes
  let bottom = Infinity
  const v = new Vector3()
  for (let i = 0; i < position.count; i++) {
    v.fromBufferAttribute(position, i).applyMatrix4(mesh.matrixWorld)
    bottom = Math.min(bottom, v.z)
  }
  return bottom
}

function walkBack(play) {
  const actor = play.actors.find((a) => a.id === play.batter)
  const timing = swingTiming(play)
  const pose = (t) => swingPose(play, actor, t, timing, park.base)
  const world = new Group()
  const move = playerRig(world, athlete, actor, pose(0).mirror)
  const shoes = world.getObjectsByProperty('name', 'cleat')
  const where = `play ${play.index} (${play.summary})`
  // The walk back to first, starting half a second after he turns.
  const walk = turnaround(actor) + 0.5
  let both = 0
  for (let i = 0; i <= 120; i++) {
    const t = walk + i / 144
    move(pose(t), t)
    world.updateMatrixWorld()
    const soles = shoes.map(shoeBottom)
    const low = Math.min(...soles)
    assert.ok(low >= -1e-6 && low < 0.004, `a stud stays on the dirt, ${where} at ${t.toFixed(3)} s, bottom ${low}`)
    if (Math.max(...soles) < 0.003) both++
  }
  assert.ok(both >= 10, `both feet share the weight, ${where}: ${both} frames`)
}

test('a walk keeps a rendered stud on the dirt through the weight transfer', () => {
  for (const play of beatenOut()) walkBack(play)
})

test('every walk back in the sampled games keeps both feet down through the weight transfer', () => {
  for (const play of walkBacks()) walkBack(play)
})

test('the actual cleat rolls over the toe on a back-foot pivot and a pitching push-off', () => {
  // Opposite batter boxes, high set and rocker deliveries.
  for (const play of [...plays, ...reels(2)]) {
    const { timing, events } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    for (const actor of [hitter, pitcher]) {
      const pose = (t) =>
        actor === hitter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
      const world = new Group()
      const move = playerRig(world, athlete, actor, pose(0).mirror, pose(0).gloveArm)
      const shoes = world.getObjectsByProperty('name', 'cleat')
      assert.equal(shoes.length, 2)
      for (let frame = -144; frame <= 66; frame++) {
        const t = frame / 60
        const p = pose(t)
        move(p, t)
        world.updateMatrixWorld()
        const soles = shoes.map(shoeBottom)
        assert.ok(Math.min(...soles) >= -1e-6, `cleat below ground at ${t}`)
        if (actor === pitcher) {
          // After breaking to field the ball a pitcher can be airborne.
          if (t < (course(pitcher.track, t)?.start ?? Infinity))
            assert.ok(Math.min(...soles) < 0.003, `pitcher at ${t} s`)
        } else if (t < timing.finish - 0.08) assert.ok(soles[0] < 0.003)
      }
    }
  }
})

test('the imported skeleton follows the replay pose on both sides of the plate and on defense', () => {
  const checked = new Set()
  for (const play of [...plays, ...relays(), ...scoringDoubles()]) {
    const { timing, events } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    // On a ball that nobody gets to, only those two.
    for (const actor of [hitter, pitcher, ...events.slice(0, 1).map((e) => e.actor)]) {
      const pose = (t) =>
        actor === hitter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
      const world = new Group()
      const { mirror, gloveArm } = pose(0)
      const move = playerRig(world, athlete, actor, mirror, gloveArm)
      if (actor === hitter) checked.add(mirror)
      const skin = world.getObjectByName('Face')
      const bone = (name) => {
        const v = new Vector3().setFromMatrixPosition(world.getObjectByName(name).matrixWorld)
        v.x *= mirror
        return v
      }
      function capture(t) {
        const p = pose(t)
        move(p, t)
        world.updateMatrixWorld()
        const near = (a, b) => assert.ok(a.distanceTo(b) < 1e-6, actor.id + ' at ' + t)
        near(bone('pelvis'), p.pelvis)
        // The base of the neck is drawn higher than the pose has it.
        near(bone('neck_01'), p.neck.clone().addScaledVector(p.neck.clone().sub(p.pelvis), BACK_RISE))
        for (const [i, suffix] of ['_l', '_r'].entries()) {
          near(bone('thigh' + suffix), p.legs[i].hip)
          near(bone('calf' + suffix), p.legs[i].knee)
          near(bone('foot' + suffix), p.legs[i].ankle)
          near(bone('lowerarm' + suffix), p.arms[i].elbow)
          const hand = bone('hand' + suffix)
          const reach = hand.distanceTo(p.arms[i].hand)
          if (p.arms[i].ballGrip === 1) assert.ok(reach > 0.136 && reach < 0.139)
          // A hand on its way off the bat has its place set by the arm itself.
          else if (!(p.arms[i].finishGrip && p.arms[i].release < 1)) assert.ok(reach < (p.arms[i].ballGrip ? 0.139 : 0.11))
          assert.ok(hand.distanceTo(bone('middle_01' + suffix)) > 0.09)
        }
        for (const joint of skin.skeleton.bones)
          assert.ok(Math.abs(joint.matrixWorld.determinant()) > 0.001, joint.name + ' at ' + t)
        return skin.skeleton.bones.map((joint) => joint.matrixWorld.clone())
      }
      const start = capture(-1.25)
      for (const t of [-0.73, 0, timing.contact, timing.finish, ...events.slice(0, 1).map((e) => e.at), play.duration])
        capture(t)
      assert.deepEqual(capture(-1.25), start)
    }
  }
  assert.equal(checked.size, 2)
})

test('the wide shot uses the same joints and keeps each planted toe above the dirt', () => {
  for (const play of plays) {
    const actor = play.actors.find((a) => a.id === play.batter)
    const pose = (t) => swingPose(play, actor, t, swingTiming(play), park.base)
    const worlds = [new Group(), new Group()]
    const moves = worlds.map((world, i) =>
      playerRig(world, athlete, actor, pose(0).mirror, undefined, i === 1),
    )
    const field = worlds[1].getObjectByName('Field')
    const { position, color } = field.geometry.attributes
    assert.equal(position.count, color.count)
    assert.ok(field.isSkinnedMesh && field.geometry.index.count / 3 < 2000)
    const soles = []
    for (let i = 0; i < position.count; i++) if (position.getY(i) < 0.14) soles.push(i)
    assert.ok(soles.length > 10)
    for (let frame = -120; frame < 220; frame++) {
      const t = frame / 60
      for (const [i, move] of moves.entries()) {
        move(pose(t), t)
        worlds[i].updateMatrixWorld()
      }
      for (const key of ['head', 'hand_l', 'hand_r', 'calf_l', 'calf_r', 'foot_l', 'foot_r']) {
        const [a, b] = worlds.map((world) =>
          new Vector3().setFromMatrixPosition(world.getObjectByName(key).matrixWorld),
        )
        assert.ok(a.distanceTo(b) < 1e-6)
      }
      const bottom = Math.min(...soles.map((i) => field.getVertexPosition(i, new Vector3()).z))
      assert.ok(bottom >= -1e-6, 'buried by ' + -bottom + ' m at ' + t)
      if (t < 0.5) assert.ok(bottom < 0.004)
    }
    moves[1](null)
    assert.equal(worlds[1].children.length, 0)
    moves[1](pose(0), 0)
    assert.equal(worlds[1].getObjectByName('Field'), field)
  }
})

test('the skinned batting gloves wrap around the handle and unwind without a wrist flip', () => {
  for (const play of plays) {
    const actor = play.actors.find((a) => a.id === play.batter)
    const timing = swingTiming(play)
    if (!timing) continue
    const world = new Group()
    const pose = (t) => swingPose(play, actor, t, timing, park.base)
    const move = playerRig(world, athlete, actor, pose(0).mirror)
    const hands = ['l', 'r'].map((s) => ({
      palm: world.getObjectByName('Hand_' + s),
      joints: ['hand_', 'index_03_', 'middle_03_'].map((prefix) =>
        world.getObjectByName(prefix + s),
      ),
    }))
    const v = new Vector3()
    // The taped handle has a radius of 12.7 mm. The base of the fingers gives
    // by 2 to 3 mm round it. Check the actual surface on both hands, including
    // the mirrored box, instead of just the hand centres.
    for (const t of [-1.24, timing.launch, timing.contact, timing.finish]) {
      const p = pose(t)
      move(p, t)
      world.updateMatrixWorld()
      for (const [i, { palm }] of hands.entries()) {
        const { hand, grip } = p.arms[i]
        // The top hand of some hitters has let go by the end of the swing.
        if (!grip && t === timing.finish) continue
        let gap = Infinity
        for (let k = 0; k < palm.geometry.attributes.position.count; k++) {
          palm.getVertexPosition(k, v).sub(hand).projectOnPlane(grip)
          gap = Math.min(gap, v.length())
        }
        assert.ok(gap >= 0.009 && gap < 0.0135, 'palm radius ' + gap + ' at ' + t)
      }
    }
    let previous
    for (let t = timing.launch; t < timing.finish + 0.4; t += 1 / 240) {
      move(pose(t), t)
      world.updateMatrixWorld()
      const now = hands.flatMap(({ joints }) =>
        joints.map((joint) => new Vector3().setFromMatrixPosition(joint.matrixWorld)),
      )
      if (previous)
        now.forEach((v, i) =>
          assert.ok(v.distanceTo(previous[i]) < 22 / 240, 'jump at ' + play.index + ', ' + t),
        )
      previous = now
    }
  }
})

test('the held pitch reaches the first knot and the ball clears the actual fingers', () => {
  for (const play of [...plays, ...exportReplay(108).plays]) {
    const actor = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const { timing, events } = review(play)
    const pose = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
    const world = new Group()
    const { gloveArm } = pose(0)
    const move = playerRig(world, athlete, actor, 1, gloveArm)
    const hand = world.getObjectByName(gloveArm ? 'Hand_l' : 'Hand_r')
    const v = new Vector3()
    for (const t of [-1, -0.42, -0.105, -0.006, -1e-7, 0, 0.0005, 0.001, 0.002, 0.007]) {
      const p = pose(t)
      const recorded = ballAt(play.ball, t)
      if (t < 0) {
        assert.equal(p.heldBall, p.arms[1 - gloveArm].hand)
        if (t === -1e-7) assert.ok(p.heldBall.distanceTo(recorded) < 0.00001)
      } else assert.equal(p.heldBall, undefined)
      move(p, t)
      world.updateMatrixWorld()
      const ball = p.heldBall ?? recorded
      let closest = Infinity
      for (let k = 0; k < hand.geometry.attributes.position.count; k++)
        closest = Math.min(closest, hand.getVertexPosition(k, v).distanceTo(ball))
      // The ball is 36.6 mm from its middle to its cover.
      assert.ok(closest >= 0.0367, `finger ${(1000 * closest).toFixed(1)} mm from the middle of the ball at ${t}`)
      if (t <= 0) assert.ok(closest < 0.038)
      if (t >= 0.002) assert.ok(closest > 0.041, `finger ${(1000 * closest).toFixed(1)} mm from the middle of the ball at ${t}`)
    }
  }
})

test('the glove elbow leads the stride, then the pocket stays between the belt and the chin without stretching the cuff', () => {
  for (const play of [...plays, ...exportReplay(108).plays]) {
    const actor = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const { timing, events } = review(play)
    const at = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
    const world = new Group()
    const side = at(0).gloveArm
    const move = playerRig(world, athlete, actor, 1, side)
    // Some show the glove to the batter and some hang it down, but the
    // upper arm of all of them is near shoulder height and out toward the plate.
    const lead = at(-0.21).arms[side]
    assert.ok(lead.elbow.z > lead.shoulder.z - 0.12 && lead.elbow.y < lead.shoulder.y - 0.2)
    const finish = at(0.28)
    const pocket = finish.arms[side].hand
    assert.ok(pocket.z > finish.pelvis.z - 0.16 && pocket.z < finish.neck.z)
    // Some keep it on the chest, some let it swing out to that side.
    assert.ok(pocket.distanceTo(finish.neck) < 0.95)
    assert.ok(finish.arms[1 - side].hand.z < finish.arms[side].hand.z - 0.14)
    const kick = finish.legs[1 - side].ankle
    // Some kick up to the belt, some well above it.
    assert.ok(kick.z > finish.pelvis.z - 0.16 && kick.z < finish.neck.z + 0.1)
    assert.ok(kick.y > finish.legs[side].ankle.y + 0.4)
    const cuff = world.getObjectByName(side ? 'hand_r' : 'hand_l')
    for (let i = -48; i <= 72; ++i) {
      const t = i / 120
      const p = at(t)
      move(p, t)
      const wrist = cuff.getWorldPosition(new Vector3())
      const length = wrist.distanceTo(p.arms[side].elbow)
      assert.ok(length > 0.24 && length < 0.35)
      assert.ok(p.neck.distanceTo(p.pelvis) < 0.57)
    }
  }
})

test('both levels of detail turn the mitt opening into the flight and meet at the cuff', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const event of events) {
      if (event.reachOnly || !event.incoming?.lengthSq()) continue
      const { actor, at } = event
      const pose = (t) => playerPose(play, actor, t, timing?.contact ?? 0, events, park.base)
      const i = pose(at).gloveArm
      const suffix = i ? '_r' : '_l'
      const paths = [false, true].map((far) => {
        const world = new Group()
        const move = playerRig(world, athlete, actor, 1, i, far)
        const glove = world.getObjectByName('mitt')
        const bone = (name) =>
          new Vector3().setFromMatrixPosition(world.getObjectByName(name + suffix).matrixWorld)
        return (t) => {
          const p = pose(t)
          const target = p.arms[i].hand.clone()
          move(p, t)
          world.updateMatrixWorld()
          const palm = new Vector3(-1, 0, 0).transformDirection(glove.matrixWorld)
          const tip = new Vector3(0, 0, 1).transformDirection(glove.matrixWorld)
          if (t === at)
            assert.ok(
              palm.angleTo(event.incoming) < Math.PI / 6,
              'back of mitt at ' + play.index + ' ' + at,
            )
          const wrist = bone('hand')
          const cuff = target.addScaledVector(palm, -0.076).addScaledVector(tip, -0.068)
          assert.ok(wrist.distanceTo(cuff) < 1e-6)
          const elbow = bone('lowerarm')
          const joint = bone('upperarm').sub(elbow).angleTo(wrist.clone().sub(elbow))
          assert.ok(joint > 0.58 && joint < 3)
          // Applying a second time must not feed the solved elbow back into the pole.
          move(p, t)
          world.updateMatrixWorld()
          assert.deepEqual(elbow, bone('lowerarm'))
          return [wrist, elbow, palm]
        }
      })
      for (const t of [at, at - 0.22, at + 0.14, at]) assert.deepEqual(paths[0](t), paths[1](t))
    }
  }
})

test('the hips lead the pitch and the throwing elbow opens only after layback', () => {
  for (const play of plays) {
    const actor = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const { timing, events } = review(play)
    const pose = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
    const world = new Group()
    const lead = pose(0).gloveArm
    const move = playerRig(world, athlete, actor, 1, lead)
    const side = lead ? '_l' : '_r'
    const bone = (part) => world.getObjectByName(part + side).getWorldPosition(new Vector3())
    const sample = (t) => {
      const p = pose(t)
      move(p, t)
      const arm = p.arms[1 - lead]
      const elbow = bone('lowerarm')
      const upper = elbow.clone().sub(bone('upperarm'))
      const lower = bone('hand').sub(elbow)
      const down = p.pelvis.clone().sub(p.neck)
      // His knee on the mound, as he is drawn: this foot lands below the rubber.
      const onMound = pose(t)
      fitMound(onMound, park, t)
      const leg = onMound.legs[lead]
      const thigh = leg.knee.clone().sub(leg.hip)
      const shin = leg.ankle.clone().sub(leg.knee)
      return {
        p,
        arm,
        elbow,
        bend: (upper.angleTo(lower) * 180) / Math.PI,
        out: actor.throwingSide * upper.dot(across(p.chest)),
        elevation: (upper.angleTo(down) * 180) / Math.PI,
        frontKnee: (thigh.angleTo(shin) * 180) / Math.PI,
      }
    }
    const drop = sample(-0.28)
    const stride = sample(-0.15)
    const laidBack = sample(-0.05)
    const through = sample(0)
    const finish = sample(0.28)
    const twist = (p) => actor.throwingSide * (p.chest - p.hips)
    assert.ok(twist(stride.p) > 0.72 && twist(stride.p) < 1.08)
    assert.ok(twist(through.p) < 0.2)
    // While the hand drops, lead back with the elbow instead of
    // rotating the shoulder backwards and pointing the elbow at home.
    assert.ok(drop.out > 0.18)
    assert.ok(drop.arm.wrist.z < drop.elbow.z - 0.12)
    // American professionals: 45 ± 10 as the foot lands, 38 ± 13 at release
    // (Oi et al. 2019). Any one pitcher is within twice that spread.
    assert.ok(stride.frontKnee > 25 && stride.frontKnee < 65)
    assert.ok(through.frontKnee > 12 && through.frontKnee < stride.frontKnee - 4, `front knee ${stride.frontKnee.toFixed(0)}, then ${through.frontKnee.toFixed(0)}`)
    assert.ok(laidBack.out > 0.19)
    assert.ok(laidBack.elevation > 80 && laidBack.elevation < 112, `upper arm ${laidBack.elevation.toFixed(0)} degrees from the trunk`)
    assert.ok(through.elevation < 132)
    assert.ok(laidBack.bend > 80 && laidBack.bend < 112)
    assert.ok(laidBack.arm.hand.y > laidBack.elbow.y + 0.25)
    // Laid right back, the forearm is almost level.
    assert.ok(Math.abs(laidBack.arm.hand.z - laidBack.elbow.z) < 0.24, `hand ${(laidBack.arm.hand.z - laidBack.elbow.z).toFixed(2)} m above the elbow`)
    assert.ok(through.bend > 9 && through.bend < 30)
    assert.ok(through.arm.hand.y < through.elbow.y - 0.13)
    assert.ok(through.arm.hand.distanceTo(ballAt(play.ball, 0)) < 1e-6)
    assert.ok(through.p.arms[lead].hand.z < drop.p.arms[lead].hand.z - 0.06)
    assert.ok(finish.arm.hand.z < finish.p.pelvis.z)
    const kick = finish.p.legs[1 - lead].ankle
    assert.ok(kick.z > finish.p.pelvis.z - 0.16 && kick.z < finish.p.neck.z + 0.1)
    // That knee is bent and lower than the hip, and the shin kicks up from it.
    const swung = finish.p.legs[1 - lead]
    assert.ok(swung.knee.z < swung.hip.z + 0.03, `his back knee is ${(swung.knee.z - swung.hip.z).toFixed(2)} m above the hip`)
    // Down by 0.53 s with somewhere to go, in his own time without.
    const down = [0.55, profile(actor).delivery.lands + 0.02]
    assert.ok(down.some((t) => Math.abs(pose(t).legs[1 - lead].ankle.z - 0.092) < 1e-6))
  }
})

test('field throws brace the front cleat, lead with the elbow and tuck the glove', () => {
  for (const play of [...plays, ...relays()]) {
    const { timing, events } = review(play)
    for (const event of events) {
      const { actor, throwAt, target, hurry } = event
      // On the run he has another way to throw: run-throw.test.js.
      // An easy one is a motion of its own too: throw-range.test.js.
      const soft = softness(event)
      if (throwAt == null || ballAt(play.ball, throwAt).z < 1.25 || onTheRun(event) || soft > 0.3) continue
      const at = (dt) => playerPose(play, actor, throwAt + dt, timing.contact, events, park.base)
      const g = at(0).gloveArm
      const world = new Group()
      const move = playerRig(world, athlete, actor, 1, g)
      const side = g ? '_l' : '_r'
      const bone = (name) => world.getObjectByName(name + side).getWorldPosition(new Vector3())
      const aim = target.clone().setZ(0).normalize()
      const sample = (dt) => {
        const p = at(dt)
        move(p, throwAt + dt)
        const elbow = bone('lowerarm')
        const upper = elbow.clone().sub(bone('upperarm'))
        const lower = bone('hand').sub(elbow)
        return {
          bend: (upper.angleTo(lower) * 180) / Math.PI,
          hand: p.arms[1 - g].hand,
          ahead: p.arms[1 - g].hand.clone().sub(elbow).dot(aim),
          separation: actor.throwingSide * (p.chest - p.hips),
          glove: p.arms[g].hand.clone().sub(p.neck).dot(aim),
          front: p.legs[g].ankle,
          back: p.legs[1 - g].ankle,
        }
      }
      const load = sample(-0.155)
      const lift = sample(-0.084)
      const release = sample(0)
      const finish = sample(0.145)
      // The less of his arm he uses, the less he winds up.
      assert.ok(lift.separation > 0.65 - 0.3 * soft && lift.separation > release.separation)
      // An outfielder is wound up the most while his long arm is still behind him.
      const outfielder = [7, 8, 9].includes(actor.id & 127)
      // In a hurry he gets there a little later.
      assert.ok(outfielder ? load.separation > (hurry > 0.9 ? 0.55 : 0.65) : load.separation < lift.separation)
      // The hand lies back behind the elbow until the last few hundredths.
      assert.ok(sample(-0.045).ahead < -0.14 && release.ahead > -0.02)
      // Turning two he keeps the ball by his ear with the arm folded, as a catcher does.
      const turningTwo = event.bag && throwAt - event.at < 0.6
      assert.ok(lift.bend > 80 && lift.bend < (turningTwo ? 130 : 122))
      // From a low arm an infielder's elbow is bent a little more as he lets go.
      const low = !outfielder && ballAt(play.ball, throwAt).z < 1.6
      assert.ok(release.bend > 14 && release.bend < (low ? 55 : 48))
      // Extend through the ball. On a high release the elbow used
      // to open early, fold at release, then open again.
      // An outfielder lets go at up to 2 m, and is a little straighter by then.
      // From beside him the arm is open sooner (arm-slot.test.js).
      assert.ok(sample(-0.026).bend > release.bend + (low && sideArm(slotOf(event.releaseHeight, profile(actor).stature)) > 0.5 ? 0 : 12))
      // It stays nearly straight past the release and folds slowly after that.
      assert.ok(sample(0.024).bend < release.bend + 6 && sample(0.08).bend < release.bend + 15)
      // On film an infielder's arm stays long until it is past his chest.
      assert.ok(low || !outfielder || sample(0.24).bend > sample(0.024).bend + 8)
      assert.ok(release.hand.distanceTo(ballAt(play.ball, throwAt)) < 1e-6)
      // With so little time to turn two he has time for a short step only.
      assert.ok(release.front.clone().sub(release.back).dot(aim) > (turningTwo ? 0.24 : 0.28))
      assert.ok(release.front.distanceTo(sample(-0.022).front) < 0.001)
      assert.ok(release.front.z < 0.093 && release.back.z > 0.1)
      // An outfielder's glove comes from out in front of him to his ribs. On film an infielder's
      // stays up in front of his chest until the ball is gone, and on a base it is folded there.
      const where = `play ${play.index} fielder ${actor.id}: glove ${load.glove.toFixed(2)} to ${release.glove.toFixed(2)}`
      assert.ok(outfielder ? load.glove - release.glove > 0.08 : release.glove < 0.45, where)
      // A soft toss needs less of a follow-through than a throw.
      const speed = Math.hypot(...play.ball.find(([at]) => Math.abs(at - throwAt) < 1e-6)[2])
      // From a low arm it comes round across him, level, and on film ends near his other shoulder.
      const down = release.hand.z < 1.5 ? 0.05 : speed < 10 ? 0.5 : 0.56
      assert.ok(finish.hand.z < release.hand.z - down, `play ${play.index} fielder ${actor.id}: his hand goes down ${(release.hand.z - finish.hand.z).toFixed(2)} m`)
      assert.deepEqual(sample(0), release)
    }
  }
})

// Check the skinned fingers against the flat top of first, not just the
// hand target. A wrist can be over the bag while the fingers miss it.
// Scan whole games until one holds a contested dive that beat the tag, and keep
// every contested dive on the way. The recorded times decide who won. A dive
// that did not beat it is too rare to wait for, so a saved one joins them.
const beatTag = (p) => p.dive.touch <= p.catches[0].tags[0].at
const liveDives = []
for (let seed = 1; seed <= 80 && !liveDives.some(beatTag); seed++) {
  liveDives.push(...wholeGame(seed).plays
    .filter((p) => p.dive && p.dive.runner === p.pitch.before.bases[0] &&
      p.catches?.some((c) => c.tags?.some((tag) => tag.runner === p.dive.runner))))
}
const dives = [...liveDives, ...savedPlays.pickoffs, ...pickedOff]

function pickoffAtFirst(play) {
  const { events } = review(play)
  const [event] = events
  const [tag] = event.tags
  const actor = play.actors.find((a) => a.id === play.pitch.before.bases[0])
  assert.equal(tag.runner, actor.id)
  const world = new Group()
  const move = playerRig(world, athlete, actor, 1)
  const hand = world.getObjectByName('Hand_r')
  const cleats = []
  world.traverse((mesh) => {
    if (mesh.name === 'cleat') cleats.push(mesh)
  })
  const first = park.base / Math.SQRT2
  function sample(t) {
    const pose = playerPose(play, actor, t, event.at, events, park.base)
    for (const leg of pose.legs) fitToBase(leg, park.base)
    move(pose, t)
    world.updateMatrixWorld()
    const v = new Vector3()
    function clearance(mesh) {
      let gap = Infinity
      for (let i = 0; i < mesh.geometry.attributes.position.count; i++) {
        mesh.localToWorld(mesh.getVertexPosition(i, v))
        if (Math.abs(v.x - first) + Math.abs(v.y - first) < 0.204 * Math.SQRT2)
          gap = Math.min(gap, v.z - 0.09)
      }
      return gap
    }
    return { pose, gap: clearance(hand), foot: Math.min(...cleats.map(clearance)) }
  }
  // A short dive must also come back down on the dirt. Check the
  // skinned free hand, the two cleats and the bend of both knees.
  function checkSupport(t) {
    const { pose } = sample(t)
    for (const leg of pose.legs) assert.ok(leg.knee.z > 0.075, `knee at ${leg.knee.z} m, ${t} s`)
    const v = new Vector3()
    let bottom = Infinity
    for (const mesh of [world.getObjectByName('Hand_l'), ...cleats]) {
      for (let i = 0; i < mesh.geometry.attributes.position.count; i++) {
        mesh.localToWorld(mesh.getVertexPosition(i, v))
        bottom = Math.min(bottom, v.z)
      }
    }
    assert.ok(bottom > -0.01 && bottom < 0.03, `support at ${bottom} m, ${t} s`)
  }
  return { sample, checkSupport, tag: tag.at, dive: play.dive }
}

test('safe dives retain contact with first from the recorded touch through standing up', () => {
  const safe = (p) => p.dive.touch <= p.catches[0].tags[0].at
  assert.ok(liveDives.some(safe), 'no live safe dive at first')
  for (const play of dives.filter(safe)) {
    const { sample, tag, dive } = pickoffAtFirst(play)
    assert.equal(dive.end, dive.touch)
    assert.ok(sample(dive.leave).pose.pelvis.z > 0.75)
    assert.ok(sample(dive.touch - 0.03).gap > 0.02)
    for (const t of [dive.touch, (dive.touch + tag) / 2, tag]) {
      const { pose, gap } = sample(t)
      assert.ok(Math.abs(gap) < 0.004, `hand gap ${gap} m at ${t} s`)
      assert.ok(pose.pelvis.z < 0.25 && pose.neck.z < 0.4)
    }
    for (let frame = 0; frame < (dive.up - tag) * 120; frame++) {
      const t = tag + frame / 120
      const { gap, foot } = sample(t)
      const clearance = Math.min(gap, foot)
      assert.ok(Math.abs(clearance) < 0.005, `bag gap ${clearance} m at ${t} s`)
    }
    const up = sample(dive.up)
    assert.ok(up.pose.pelvis.z > 0.75 && Math.abs(up.foot) < 0.004)
  }
})

test('an earlier tag stops the dive short of first', () => {
  const outs = dives.filter((p) => !beatTag(p))
  assert.ok(outs.length > 0, 'no tag before the touch')
  for (const play of outs) {
    const { sample, tag, dive, checkSupport } = pickoffAtFirst(play)
    assert.equal(tag, dive.end)
    for (let t = tag; t < dive.up; t += 1 / 120) checkSupport(t)
    assert.ok(sample(tag).gap > 0)
    assert.ok(sample(dive.touch).gap > 0)
  }
})

function triangles(mesh, bounds) {
  const { index, attributes } = mesh.geometry
  const vertices = Array.from({ length: attributes.position.count }, (_, i) =>
    mesh.getVertexPosition(i, new Vector3()).applyMatrix4(mesh.matrixWorld))
  const faces = []
  for (let i = 0; i < index.count; i += 3) {
    const points = [0, 1, 2].map((j) => vertices[index.getX(i + j)])
    const box = new Box3().setFromPoints(points)
    if (!bounds || box.intersectsBox(bounds)) faces.push({ points, box })
  }
  return faces
}

// Test both sets of triangle edges against the opposite surface.
// Neither the pocket point nor the elbow alone measures visible contact.
function intersects(mitt, arm, sleeve) {
  const faces = [...triangles(arm), ...triangles(sleeve)]
  const bounds = faces.reduce((box, f) => box.union(f.box), new Box3())
  const ray = new Ray()
  const hit = new Vector3()
  function crosses(edge, face) {
    return edge.some((a, i) => {
      const b = edge[(i + 1) % 3]
      ray.origin.copy(a)
      ray.direction.subVectors(b, a).normalize()
      return ray.intersectTriangle(...face, false, hit) && a.distanceToSquared(hit) <= a.distanceToSquared(b)
    })
  }
  for (const mesh of mitt.children)
    for (const a of triangles(mesh, bounds))
      for (const b of faces)
        if (a.box.intersectsBox(b.box) && (crosses(a.points, b.points) || crosses(b.points, a.points)))
          return true
  return false
}

// Dress both players and report whether the mitt is touching the
// runner's reaching arm or its sleeve at a given time.
function tagContact(play) {
  const { events } = review(play)
  const [event] = events
  const [tag] = event.tags
  const runner = play.actors.find((a) => a.id === tag.runner)
  const world = new Group()
  const move = playerRig(world, athlete, runner, 1)
  const arm = world.getObjectByName('Arm_r')
  const sleeve = world.getObjectByName('sleeve_r')
  const at = (t) => fieldingAt(play, events, t, event.at, park.base).pose
  const { gloveArm } = at(event.at)
  const field = playerRig(world, athlete, event.actor, 1, gloveArm)
  const mitt = world.getObjectByName('mitt')
  function contact(t) {
    move(playerPose(play, runner, t, event.at, events, park.base), t)
    field(at(t), t)
    world.updateMatrixWorld()
    return intersects(mitt, arm, sleeve)
  }
  return { contact, event, tag, runner, gloveArm }
}

test('the rendered mitt first touches the diving arm at the recorded tag', () => {
  assert.ok(liveDives.length > 0)
  for (const play of dives) {
    const { contact, event, tag } = tagContact(play)
    // Sample backwards from the precise tag so the last pre-contact
    // check is one millisecond away, even on a fractional frame.
    assert.ok(contact(tag.at), `missed tag before pitch ${play.pitch.beforePitch}`)
    for (let ms = 1; ms <= (tag.at - event.at) * 1000; ms++) {
      const t = tag.at - ms / 1000
      assert.ok(!contact(t), `early tag at ${t} s before pitch ${play.pitch.beforePitch}`)
    }
    assert.ok(!contact(event.at))
  }
})

// Where the leather lands depends on the runner's body and on which
// hand wears the mitt. The plays above have whoever happened to be on
// first. Put all eight exhibition frames on each of them, with and
// without an elbow guard, and give the first baseman each hand in turn.
// The mitt comes down about 7 mm in each of the last milliseconds.
test('the mitt meets every exhibition build at the tag, on either hand', () => {
  const safe = (p) => p.dive.touch <= p.catches[0].tags[0].at
  assert.ok(dives.some(safe), 'no dive that beat the tag')
  assert.ok(dives.some((p) => !safe(p)), 'no tag that beat the dive')
  const builds = new Set()
  const hands = new Set()
  for (const recorded of dives) {
    const first = review(recorded).events[0].actor.id
    for (const throws of [-1, 1]) {
      // Exercise the original eight joint frames with both guard
      // choices even though league IDs now span a continuous range.
      // Then the smallest and largest men the game can send.
      const cases = Array.from({ length: 24 }, (_, id) => [id, profile({ id: id % 8 })])
        .filter(([id]) => id % 3 !== 2)
      for (const build of BUILD) for (const stature of STATURE)
        cases.push([3, { build, stature }], [4, { build, stature }])
      for (const [playerId, { build: width, stature: height }] of cases) {
        const play = structuredClone(recorded)
        play.actors.find((a) => a.id === first).throwingSide = throws
        const actor = play.actors.find((a) => a.id === play.dive.runner)
        actor.playerId = playerId
        actor.physique = { build: width, stature: height }
        const { contact, tag, runner, gloveArm } = tagContact(play)
        const { build, stature, guard } = profile(runner)
        builds.add(`${build} ${stature} ${guard}`)
        hands.add(gloveArm)
        const who = `build ${build}, stature ${stature}, ${guard ? 'guard' : 'no guard'}, mitt on arm ${gloveArm}, before pitch ${play.pitch.beforePitch}`
        assert.ok(contact(tag.at), `missed tag: ${who}`)
        for (let ms = 1; ms <= 12; ms++)
          assert.ok(!contact(tag.at - ms / 1000), `tag ${ms} ms early: ${who}`)
      }
    }
  }
  assert.equal(builds.size, 24, 'not every build with and without a guard')
  assert.equal(hands.size, 2, 'the mitt was only ever on one hand')
})

test('a diving man lays his open hand and his mitt on the ground and not through it', () => {
  for (const play of firstWith('a diving pickup followed by a rise', (p) => {
    if (!p.catches?.[0]?.diving) return false
    const [e] = review(p).events
    return e.riseAt && !e.terminal && staysDown(e)
  }, 6)) {
    const { timing, events } = review(play)
    const [e] = events
    const pose = (t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
    const g = pose(e.at).gloveArm
    const world = new Group()
    const move = playerRig(world, athlete, e.actor, 1, g)
    const hand = world.getObjectByName(g ? 'Hand_l' : 'Hand_r')
    const mitts = []
    world.getObjectByName('mitt').traverse((mesh) => mesh.isMesh && mitts.push(mesh))
    const vertex = new Vector3()
    const lowest = (mesh) => {
      let z = Infinity
      for (let i = 0; i < mesh.geometry.attributes.position.count; i++)
        z = Math.min(z, mesh.localToWorld(mesh.getVertexPosition(i, vertex)).z)
      return z
    }
    for (let t = e.at; t < e.riseAt; t += 0.1) {
      const p = pose(t)
      move(p, t)
      world.updateMatrixWorld()
      const [bare, web] = [lowest(hand), Math.min(...mitts.map(lowest))]
      assert.ok(bare > -0.01, `hand ${bare.toFixed(3)} m at ${(t - e.at).toFixed(1)} s`)
      assert.ok(web > -0.025, `mitt ${web.toFixed(3)} m at ${(t - e.at).toFixed(1)} s`)
      if (t > e.at + 0.25 && t < e.riseAt - 0.4) {
        assert.ok(bare < 0.06, `hand ${bare.toFixed(3)} m up at ${(t - e.at).toFixed(1)} s`)
        assert.ok(p.arms[1 - g].open > 0.8)
      }
    }
  }
})

test('the force keeps a stud on the rounded bag and steps off without crossing boots', () => {
  const v = new Vector3()
  for (const play of [...plays, ...relays()]) {
    const { timing, events } = review(play)
    for (const event of events.filter((e) => e.bag && !e.reachOnly)) {
      const pose = (t) => playerPose(play, event.actor, t, timing.contact, events, park.base)
      const p = pose(event.at)
      const world = new Group()
      const move = playerRig(world, athlete, event.actor, p.mirror, p.gloveArm)
      for (const leg of p.legs) fitToBase(leg, park.base)
      move(p, event.at)
      world.updateMatrixWorld()
      let gap = Infinity
      for (const shoe of world.getObjectsByProperty('name', 'cleat')) {
        const { position } = shoe.geometry.attributes
        for (let i = 0; i < position.count; i++) {
          v.fromBufferAttribute(position, i).applyMatrix4(shoe.matrixWorld).sub(event.bag)
          // Distance to the top of the 46 cm rounded box in field.js.
          const x = Math.abs(v.x + v.y) / Math.SQRT2
          const y = Math.abs(v.x - v.y) / Math.SQRT2
          const distance =
            Math.hypot(Math.max(0, x - 0.204), Math.max(0, y - 0.204), Math.max(0, v.z - 0.064)) -
            0.026
          gap = Math.min(gap, distance)
        }
      }
      assert.ok(Math.abs(gap) < 0.004, 'bag contact in ' + play.index + ' gap ' + gap)
      for (let i = 0; i <= 96 && event.at + i / 120 <= play.duration; i++) {
        const [a, b] = pose(event.at + i / 120).legs
        assert.ok(a.ankle.distanceTo(b.ankle) > 0.18)
      }
    }
  }
})

test('both arms carry the last handle pose into the run, including on a cold backwards seek', () => {
  for (const play of plays) {
    const timing = swingTiming(play)
    if (!timing) continue
    const actor = play.actors.find((a) => a.id === play.batter)
    const world = new Group()
    const mirror = Math.sign(actor.track[0][1][0])
    const move = playerRig(world, athlete, actor, mirror)
    const joints = world
      .getObjectByName('Face')
      .skeleton.bones.filter((b) => /^(clavicle|upperarm|lowerarm|hand|index_03)_/.test(b.name))
    assert.equal(joints.length, 10)
    function at(replay, t) {
      const pose = swingPose(replay, actor, t, timing, park.base)
      move(pose, t)
      world.updateMatrixWorld()
      return joints.map((b) => b.matrixWorld.toArray())
    }
    // A new track forces a new plan. Start on the far side of the cut.
    const replay = { ...play, bat: play.bat.slice() }
    const after = at(replay, timing.finish + 1e-7)
    const end = at(play, timing.finish)
    at(play, timing.contact)
    assert.deepEqual(at(replay, timing.finish), end)
    assert.deepEqual(at(play, timing.finish + 1e-7), after)
    for (const [j, values] of after.entries()) {
      const max = Math.max(...values.map((value, i) => Math.abs(value - end[j][i])))
      assert.ok(
        max < 0.00001,
        'play ' + play.index + ' ' + joints[j].name + ' release delta ' + max,
      )
    }
  }
})

// A neck turns at its top. Its base is wider than it is deep and lies in the collar: when it
// turned with the head, it came out through the back of each batter's and each pitcher's shirt.
test('the base of the neck stays in the collar when the head turns', () => {
  let checked = 0
  for (const play of plays) {
    const actor = play.actors.find((a) => a.id === play.batter)
    if (!actor) continue
    checked++
    const pose = swingPose(play, actor, -0.6, swingTiming(play), park.base)
    const world = new Group()
    const move = playerRig(world, athlete, actor, pose.mirror)
    const frames = (head) => {
      move({ ...pose, head }, -0.6)
      world.updateMatrixWorld(true)
      return ['neck_00', 'head'].map((name) => world.getObjectByName(name).matrixWorld.clone())
    }
    const [base, top] = frames(pose.chest)
    const [turnedBase, turnedTop] = frames(pose.chest + 1.2)
    const moved = (a, b) => Math.max(...a.elements.map((e, i) => Math.abs(e - b.elements[i])))
    assert.ok(moved(base, turnedBase) < 1e-9, `the base moved ${moved(base, turnedBase)}`)
    assert.ok(moved(top, turnedTop) > 0.5, 'the head turned')
  }
  assert.ok(checked > 0, 'no batter in his stance was checked')
})

// A pose has its shoulder joints level with the base of the neck. Drawn there, a man in a play
// had no neck. The drawn shoulder of a low arm goes down the trunk, and nothing that a hand does
// changes: MOTION-REFERENCES.md, "Shoulders in play".
test('a low arm lets its shoulder down, and the hand, the wrist and a straight elbow stay as they were', (ctx) => {
  let arms = 0, lowered = 0, kept = 0, most = 0, held = 0
  const bendOf = (cap, arm) => arm.elbow.clone().sub(cap).angleTo(arm.wrist.clone().sub(arm.elbow))
  for (const play of plays) {
    const { timing, events } = review(play)
    const times = [timing.contact, ...events.flatMap((e) => (e.throwAt == null ? [e.at] : [e.at, e.throwAt, e.throwAt + 0.1]))]
    for (const actor of play.actors) {
      if (!actor.fielding) continue
      for (const t of times) {
        const p = playerPose(play, actor, t, timing.contact, events, park.base)
        const settle = shoulderSettle(p)
        p.arms.forEach((arm, i) => {
          if (arm.grip || arm.finishGrip) return
          const cap = shoulderCap(p, arm)
          solveArm(arm, cap, i ? 1 : -1, profile(actor).stature, p.gloveArm === i ? p.glove : null)
          const before = { cap: cap.clone(), elbow: arm.elbow.clone(), wrist: arm.wrist.clone(), palm: arm.palm.clone(), bend: bendOf(cap, arm) }
          settleArm(arm, cap, settle[i], p.legs)
          const where = `play ${play.index} fielder ${actor.id & 127} arm ${i} at ${t}`
          arms++
          assert.deepEqual(arm.wrist, before.wrist, where)
          assert.deepEqual(arm.palm, before.palm, where)
          assert.ok(Math.abs(arm.elbow.distanceTo(cap) - before.elbow.distanceTo(before.cap)) < 1e-9, where)
          assert.ok(Math.abs(arm.wrist.distanceTo(arm.elbow) - before.wrist.distanceTo(before.elbow)) < 1e-9, where)
          // No arm gets straighter, and an arm that is nearly straight keeps its bend.
          const bend = bendOf(cap, arm)
          assert.ok(bend > before.bend - 1e-6 && bend < before.bend + 0.51, `${where}: bend ${before.bend} to ${bend}`)
          if (before.bend < 0.9) {
            assert.ok(Math.abs(bend - before.bend) < 1e-6, `${where}: a straight arm bent from ${before.bend} to ${bend}`)
            kept++
          }
          // It goes down the trunk, never up, and never below where a man at ease has it. (Round the
          // wrist of a straight arm it can go a little farther down than straight down the trunk.)
          const down = cap.clone().sub(before.cap).dot(settle[i].clone().normalize())
          assert.ok(settle[i].length() < 1e-9 || (down > -1e-9 && down < 1.1 * settle[i].length() + 1e-9), `${where}: down ${down} of ${settle[i].length()}`)
          const trunk = p.pelvis.clone().sub(p.neck)
          const level = p.arms.reduce((sum, a) => sum + a.shoulder.clone().sub(p.neck).dot(trunk), 0) / 2 / trunk.lengthSq()
          assert.ok(level + settle[i].length() / trunk.length() < 0.1261, `${where}: ${level} and ${settle[i].length()}`)
          // The shirt's shoulder is at the arm's joint or below it, and never below the at-ease level.
          const cloth = settle[i].cloth
          assert.ok(cloth.length() < 1e-9 || cloth.clone().normalize().dot(trunk) > 0.999 * trunk.length(), `${where}: cloth ${cloth.toArray()}`)
          assert.ok(level + (settle[i].length() + cloth.length()) / trunk.length() < 0.1261, `${where}: cloth ${cloth.length()}`)
          if (cloth.length() > 0.02) held++
          most = Math.max(most, cap.distanceTo(before.cap))
          if (cap.distanceTo(before.cap) > 0.03) lowered++
          // The same pose drawn again gives the same arm.
          const again = shoulderSettle(p)[i]
          assert.ok(again.distanceTo(settle[i]) < 1e-12, where)
        })
      }
    }
  }
  assert.ok(arms > 100 && lowered > arms / 5 && kept > 10 && most > 0.05 && held > 5, `${arms} arms, ${lowered} lowered, ${kept} straight, most ${most}, ${held} held`)
  ctx.diagnostic(`${arms} arms, ${lowered} lowered by more than 3 cm, ${kept} straight ones kept, most ${most.toFixed(3)} m, shirt shoulder held down for ${held}`)
})
