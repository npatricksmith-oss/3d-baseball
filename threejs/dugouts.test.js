import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Matrix3, Matrix4, Quaternion, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { framing, shotAt } from './camera.js'
import {
  BENCH_RESERVES,
  BENCH_SEAT_Z,
  PIT_FLOOR,
  ROOF_THICK,
  activeBenchCrew,
  benchReaction,
  buildDugouts,
  dugoutFloorZ,
  dugoutPose,
  dugoutRoster,
  dugoutSpecs,
  onDeckCircle,
} from './dugouts.js'
import { inning } from './pool-games.js'
import { profile } from './profiles.js'
import { exportReplay } from './pool-games.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import {
  TURN_PAUSE_S,
  isSideChange,
  moverMotion,
  sideChangePlan,
  sideChangePose,
  sideChangeState,
} from './side-change.js'
import { coachPose, firstCoach, firstCoachBox } from './third-coach.js'
import { umpireSignals } from './umpires.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)

const BASE = 27.432
const DEG = 180 / Math.PI

function rotation(m) {
  const a = new Matrix3().setFromMatrix4(m)
  const inverse = new Matrix3()
  for (let i = 0; i < 4; i++) {
    inverse.copy(a).invert().transpose()
    for (let j = 0; j < 9; j++) a.elements[j] = (a.elements[j] + inverse.elements[j]) / 2
  }
  return new Quaternion().setFromRotationMatrix(new Matrix4().setFromMatrix3(a)).normalize()
}

const axis = (q, x, y, z) => new V(x, y, z).applyQuaternion(q)
const degBetween = (u, v) => u.angleTo(v) * DEG
const lateral = (v, side) => Math.abs(degBetween(v, side) - 90)

function assertLegJoints(world, bones, stature, floorZ, label) {
  world.updateMatrixWorld(true)
  const byName = new Map(bones.map((b) => [b.name, b]))
  const boneAt = (name) => new V().setFromMatrixPosition(byName.get(name).matrixWorld)
  const boneRot = (name) => rotation(byName.get(name).matrixWorld)
  const belt = axis(boneRot('pelvis'), 1, 0, 0)

  for (const s of ['_l', '_r']) {
    const thigh = boneAt('thigh' + s)
    const knee = boneAt('calf' + s)
    const ankle = boneAt('foot' + s)
    const upper = knee.clone().sub(thigh)
    const shin = ankle.clone().sub(knee)
    const foot = boneRot('foot' + s)
    const hinge = axis(foot, 1, 0, 0)
    const toe = axis(foot, 0, 0, 1)
    const up = axis(foot, 0, 1, 0)
    const plane = upper.clone().cross(shin)

    const check = (name, value, lo, hi) =>
      assert.ok(
        value >= lo && value <= hi,
        `${label} ${name}${s} = ${value.toFixed(2)} outside [${lo}, ${hi}]`,
      )
    check('knee bend', degBetween(upper, shin), 2, 146)
    check('knee direction', degBetween(plane, hinge), 0, 50)
    check('hip spread', lateral(upper, belt), 0, 60)
    check('ankle tilt', lateral(shin, hinge), 0, 34)
    check('ankle flex', Math.atan2(-shin.dot(toe), -shin.dot(up)) * DEG, -60, 48)
    check('thigh length', upper.length() / stature, 0.4, 0.52)
    check('shin length', shin.length() / stature, 0.4, 0.52)
    assert.ok(ankle.z >= floorZ + 0.08, `${label} ankle${s} below floor (${ankle.z} < ${floorZ + 0.08})`)
  }
  const footGap = boneAt('foot_l').clone().setZ(0).distanceTo(boneAt('foot_r').clone().setZ(0))
  assert.ok(footGap >= 0.14, `${label} feet too close (${footGap.toFixed(3)} m)`)
}

test('dugout specs and structures adapt to every club park, Cedar Hollow, and legacy parks', () => {
  for (const id of [0, 5, 14, 27, 255]) {
    const { park } = exportReplay(1, null, id === 255 ? undefined : id)
    const specs = dugoutSpecs(park)
    assert.equal(specs.length, 2)
    const [away, home] = specs
    assert.ok(away.mid.x < -10 && away.team === 0 && away.side === -1)
    assert.ok(home.mid.x > 10 && home.team === 1 && home.side === 1)
    assert.ok(away.face.x > 0 && away.face.y > 0, 'away dugout faces infield')
    assert.ok(home.face.x < 0 && home.face.y > 0, 'home dugout faces infield')
    assert.ok(away.plateOrigin.lengthSq() < away.plateOrigin.clone().addScaledVector(away.awayAlong, away.length).lengthSq())
    assert.ok(home.plateOrigin.lengthSq() < home.plateOrigin.clone().addScaledVector(home.awayAlong, home.length).lengthSq())
    assert.equal(away.floorZ, PIT_FLOOR)
    assert.equal(home.seatZ, BENCH_SEAT_Z)

    const deckAway = onDeckCircle(0, park)
    const deckHome = onDeckCircle(1, park)
    assert.ok(deckAway.x < -5 && deckHome.x > 5)
    assert.ok(Math.abs(deckAway.x + deckHome.x) < 1e-4)

    const parent = new Group()
    const group = buildDugouts(parent, park)
    parent.updateMatrixWorld(true)
    assert.equal(group.children.length, 2)
    for (const [team, spec] of specs.entries()) {
      const dugGroup = group.getObjectByName(team ? 'dugout-home' : 'dugout-away')
      const plank = dugGroup.getObjectByName('bench-plank')
      assert.ok(plank, 'expected bench-plank mesh')
      const worldPos = new V()
      plank.getWorldPosition(worldPos)
      const rel = worldPos.clone().sub(spec.from)
      const outProj = rel.x * spec.out.x + rel.y * spec.out.y
      assert.ok(outProj > 2.4 && outProj < 3.2, `bench plank out=${outProj} outside rear of pit`)
      assert.ok(Math.abs(worldPos.z - (BENCH_SEAT_Z - 0.03)) < 1e-4, `bench plank z=${worldPos.z}`)
    }
    assert.ok(dugoutFloorZ(away.door, specs) <= PIT_FLOOR + 1e-5)
    assert.equal(dugoutFloorZ(new V(0, 10, 0), specs), 0)
  }

  // Legacy recording without foulWalls still gets valid default dugouts.
  const fallback = dugoutSpecs({ base: BASE })
  assert.equal(fallback.length, 2)
  assert.ok(fallback[0].mid.x < 0 && fallback[1].mid.x > 0)
})

test('both dugouts seat reserves and managers with non-colliding numbers, team caps, and no shadows', () => {
  const { park, plays } = exportReplay(1, 1)
  const roster = dugoutRoster(plays)
  assert.equal(roster.teams.length, 2)

  for (let team = 0; team < 2; team++) {
    const { lineup, reserves, manager } = roster.teams[team]
    assert.equal(lineup.length, 9)
    assert.equal(reserves.length, BENCH_RESERVES)
    const starterNums = new Set(lineup.map((p) => p.number ?? profile(p).number))
    const extraNums = new Set()
    for (const r of [...reserves, manager]) {
      assert.ok(!starterNums.has(r.number), `extra jersey #${r.number} collided with a starter`)
      assert.ok(!extraNums.has(r.number), `duplicate reserve/manager jersey #${r.number}`)
      extraNums.add(r.number)
      assert.equal((r.id >> 8) & 1, team)
      assert.equal(r.fielding, false)
    }
  }

  // Check active bench counts on a live play: batting team has full bench minus batter/runners;
  // fielding team shows its 4 reserves and manager.
  const play = plays[0]
  const battingTeam = (play.batter >> 8) & 1
  const fieldingTeam = 1 - battingTeam
  const crew = activeBenchCrew(roster, play, park)
  const battingBench = crew.filter((m) => m.team === battingTeam)
  const fieldingBench = crew.filter((m) => m.team === fieldingTeam)
  const activeBatters = play.actors.filter((a) => !a.fielding).length
  assert.equal(battingBench.length, (9 - activeBatters) + BENCH_RESERVES + 1)
  assert.equal(fieldingBench.length, BENCH_RESERVES + 1)

  // Verify nobody on the field appears on the bench simultaneously.
  const fieldIds = new Set(play.actors.map((a) => a.id))
  for (const m of crew) {
    assert.ok(!fieldIds.has(m.id), `actor ${m.id} shown on both field and bench`)
  }

  // Build near and far rigs for a starter on the bench, a reserve, and a manager:
  // none may carry a mitt or cast shadows under the dugout roof.
  const samples = [
    battingBench.find((m) => m.bench && !m.reserve),
    battingBench.find((m) => m.reserve),
    battingBench.find((m) => m.manager),
  ]
  for (const member of samples) {
    assert.ok(member)
    for (const far of [false, true]) {
      const world = new Group()
      const move = playerRig(world, { scene, maps: {} }, member, 1, null, far)
      const pose = dugoutPose(play, member, 0.2, [], [])
      move(pose, 0.2)
      assert.equal(world.getObjectByName('mitt'), undefined)
      world.traverse((obj) => {
        if (obj.isMesh) assert.equal(obj.castShadow, false, 'dugout figures must not cast shadows')
      })
      move.dispose()
    }
  }
})

test('both benches track the ball, react to outcomes without spoiling early, and respect roof and joint limits', () => {
  // Gather real plays from several innings and locate examples by behavior (rule 9).
  const pool = [1, 2, 6, 7, 9, 13, 23].flatMap((seed) => {
    const rec = exportReplay(seed, 1)
    return rec.plays.map((play) => ({ play, park: rec.park, plays: rec.plays }))
  })

  const scored = pool.find(({ play }) => {
    const b = play.pitch?.before
    const a = play.pitch?.after
    const side = (play.batter >> 8) & 1
    return b && a && a.score[side] > b.score[side]
  })
  const outPlay = pool.find(({ play }) => {
    const b = play.pitch?.before
    const a = play.pitch?.after
    // Not one that lets a run in: that is no cheer for the fielding bench.
    return b && a && a.outs > b.outs && a.score.join() === b.score.join() && play.pitch.call === 'InPlay'
  })
  const hitPlay = pool.find(({ play }) =>
    play.pitch?.call === 'InPlay' &&
    play.pitch.after.outs === play.pitch.before.outs &&
    /\b(?:single|double|triple)\b/i.test(play.summary),
  )
  assert.ok(scored, 'expected a run-scoring play in the sample pool')
  assert.ok(outPlay, 'expected an in-play out in the sample pool')
  assert.ok(hitPlay, 'expected a base hit in the sample pool')

  // 1. Run-scoring play: batting bench celebrates and rises after scoring; fielding bench deflates;
  // neither reacts before the pitch is thrown.
  {
    const { play, park, plays } = scored
    const { events } = review(play)
    const signals = umpireSignals(play, events, park.base)
    const battingTeam = (play.batter >> 8) & 1
    const fieldingTeam = 1 - battingTeam
    const preBat = benchReaction(play, battingTeam, -0.5, events, signals)
    // A long play can go on until the benches have sat down again: take the height of each reaction.
    const most = (team, feeling) => Math.max(...Array.from({ length: Math.ceil(play.duration * 10) + 1 }, (_, i) =>
      benchReaction(play, team, Math.min(i / 10, play.duration), events, signals)[feeling]))
    const postBat = { celebrate: most(battingTeam, 'celebrate') }
    const postFld = { deflate: most(fieldingTeam, 'deflate') }
    assert.equal(preBat.celebrate, 0, 'must not celebrate before the play')
    assert.ok(postBat.celebrate > 0.5, `batting bench should celebrate a run (${postBat.celebrate})`)
    assert.ok(postFld.deflate > 0.4, `fielding bench should deflate on a run (${postFld.deflate})`)

    const roster = dugoutRoster(plays)
    const crew = activeBenchCrew(roster, play, park)
    const seatedBat = crew.find((m) => m.team === battingTeam && m.bench)
    const pBefore = dugoutPose(play, seatedBat, -0.5, events, signals)
    const pAfter = dugoutPose(play, seatedBat, play.duration, events, signals)
    assert.ok(pAfter.pelvis.z > pBefore.pelvis.z + 0.15, 'celebrating bench player should rise up')
    // Reverse seek returns the exact same pose.
    assert.deepEqual(dugoutPose(play, seatedBat, -0.5, events, signals), pBefore)
  }

  // 2. In-play out: fielding bench cheers/celebrates at/after the out; batting bench deflates.
  {
    const { play, park } = outPlay
    const { events } = review(play)
    const signals = umpireSignals(play, events, park.base)
    const battingTeam = (play.batter >> 8) & 1
    const fieldingTeam = 1 - battingTeam
    const preFld = benchReaction(play, fieldingTeam, -0.4, events, signals)
    const postFld = benchReaction(play, fieldingTeam, play.duration, events, signals)
    const postBat = benchReaction(play, battingTeam, play.duration, events, signals)
    assert.equal(preFld.cheer + preFld.celebrate, 0)
    assert.ok(postFld.cheer > 0.4 || postFld.celebrate > 0.4, 'fielding bench reacts positively to out')
    assert.ok(postBat.deflate > 0.4, 'batting bench deflates on out')
  }

  // 3. Base hit: both benches anticipate while ball is in flight, then batting bench cheers;
  // heads follow the ball and every pose stays below the dugout roof with valid leg joints.
  {
    const { play, park, plays } = hitPlay
    const { events } = review(play)
    const signals = umpireSignals(play, events, park.base)
    const battingTeam = (play.batter >> 8) & 1
    const roster = dugoutRoster(plays)
    const crew = activeBenchCrew(roster, play, park)
    const midT = (play.pitch.contact ?? 0.4) + 0.5
    const midReact = benchReaction(play, battingTeam, midT, events, signals)
    const endReact = benchReaction(play, battingTeam, play.duration, events, signals)
    assert.ok(midReact.anticipate > 0.3 || endReact.cheer > 0.3)
    assert.ok(endReact.cheer > 0.4 || endReact.celebrate > 0.4)

    // Check head tracking + roof clearance + anatomical leg joints across all variants and manager.
    const checkedVariants = new Set()
    for (const member of crew) {
      if (member.bench && checkedVariants.has(`${member.team}:${member.variant}`)) continue
      if (member.bench) checkedVariants.add(`${member.team}:${member.variant}`)

      const world = new Group()
      const move = playerRig(world, { scene, maps: {} }, member, 1, null, false)
      const skinned = world.getObjectByProperty('isSkinnedMesh', true)
      const bones = skinned.skeleton.bones
      const { stature } = profile(member)
      const roofLimit = member.dugout.roof - ROOF_THICK

      const heads = []
      for (const sampleT of [-0.5, midT, play.duration]) {
        const pose = dugoutPose(play, member, sampleT, events, signals)
        heads.push(pose.head)
        assert.ok(pose.neck.z + 0.24 < roofLimit, `head clips dugout roof (${pose.neck.z + 0.24} >= ${roofLimit})`)
        for (const arm of pose.arms) {
          assert.ok(arm.hand.z < roofLimit, `hand clips dugout roof (${arm.hand.z} >= ${roofLimit})`)
        }
        move(pose, sampleT)
        assertLegJoints(world, bones, stature, member.floorZ, `dugout team=${member.team} mgr=${!!member.manager} v=${member.variant} @ ${sampleT}`)
      }
      // Head turns smoothly as the batted ball travels across the field.
      const headSpan = Math.max(...heads) - Math.min(...heads)
      assert.ok(headSpan > 0.01, 'dugout head should follow the live ball')
      move.dispose()
    }
  }
})

test('first-base coach stands in the 1B box, tracks the ball, and has valid leg joints', () => {
  const { park, plays } = exportReplay(1, 1)
  const play = plays.find((p) => p.pitch?.call === 'InPlay') ?? plays[0]
  const coach = firstCoach(play)
  assert.equal(coach.coach, true)
  assert.equal(coach.coachBase, 1)
  assert.equal(coach.id & 256, play.batter & 256)
  const box = firstCoachBox(park.base)
  assert.ok(box.x > 18 && box.y > 10)

  const world = new Group()
  const move = playerRig(world, { scene, maps: {} }, coach, 1, null, false)
  const bones = world.getObjectByProperty('isSkinnedMesh', true).skeleton.bones
  const { stature } = profile(coach)
  for (const t of [-0.5, -0.1, 0.5, play.duration]) {
    const pose = coachPose(play, coach, t, park.base)
    assert.ok(pose.pelvis.clone().setZ(0).distanceTo(box) < 0.2)
    move(pose, t)
    assertLegJoints(world, bones, stature, 0, `1B coach @ ${t}`)
  }
  move.dispose()
})

test('change of sides walks players and coaches without ever duplicating the leadoff hitter or catcher', () => {
  // 1. Test on a real simulated two-half inning from the engine.
  const rec = exportReplay(1, 1)
  const split = rec.plays.findIndex((p, i) => isSideChange(p, rec.plays[i + 1]))
  assert.ok(split >= 0, 'expected a half-inning side change in inning 1')
  const prev = rec.plays[split]
  const next = rec.plays[split + 1]
  const plan = sideChangePlan(prev, next, rec.park)
  assert.ok(plan && plan.duration >= 6)

  // Both outgoing and incoming coaches (1B and 3B) must walk during the changeover.
  const exitCoaches = plan.movers.filter((m) => m.kind === 'exit-coach')
  const enterCoaches = plan.movers.filter((m) => m.kind === 'enter-coach')
  assert.equal(exitCoaches.length, 2)
  assert.equal(enterCoaches.length, 2)
  assert.equal(plan.movers.filter((m) => m.kind === 'exit-fielder').length, 9)
  assert.equal(plan.movers.filter((m) => m.kind === 'enter-fielder').length, 9)
  const leadoff = plan.movers.find((m) => m.kind === 'enter-batter')
  assert.ok(leadoff, 'expected leadoff hitter walk-up')
  const outgoingCatcher = plan.movers.find((m) => m.kind === 'exit-fielder' && (m.actor.id & 127) === 2)
  assert.ok(leadoff.depart >= outgoingCatcher.arrive + TURN_PAUSE_S - 1e-6)

  // Broadcast switches to wide side-change framing past play.duration.
  const shot = shotAt('broadcast', prev.duration + 1, null, [], prev, plan)
  assert.equal(shot.mode, 'broadcast-change')
  const cam = framing(prev, prev.duration, shot, 16 / 9, [], { base: rec.park.base, park: rec.park })
  assert.ok(cam.position.y < -15 && cam.position.z > 12)

  // 2. Test explicit league-style playerId scenarios where:
  //    (a) leadoff hitter was the outgoing first baseman (different agent ID, same playerId)
  //    (b) leadoff hitter WAS the outgoing catcher
  //    (c) incoming catcher was the outgoing batter who made the 3rd out (same playerId)
  for (const leadoffWasCatcher of [false, true]) {
    const awayPlayers = Array.from({ length: 9 }, (_, i) => ({ playerId: 100 + i, number: 10 + i }))
    const homePlayers = Array.from({ length: 9 }, (_, i) => ({ playerId: 200 + i, number: 20 + i }))

    const prevPlay = {
      duration: 4.0,
      ball: [[0, [0, 18, 1.8], [0, -38, -2]], [0.45, [0, -1, 0.8], [0, -38, -2]]],
      bat: [[0, [0, 0, 1], [0, 0, 0, 1]]],
      catches: [],
      batter: 2, // away batting slot 2 (who is also the away catcher, playerId 101!)
      actors: [
        // Away batting (2 runners + batter; batter is playerId 101 = away catcher, runner is playerId 100 = away pitcher)
        { id: 2, fielding: false, playerId: awayPlayers[1].playerId, number: awayPlayers[1].number, track: [[0, [-0.8, 0, 0]], [4, [18, 19, 0]]] },
        { id: 1, fielding: false, playerId: awayPlayers[0].playerId, number: awayPlayers[0].number, track: [[0, [0, 38.8, 0]], [4, [-19, 19, 0]]] },
        // Home fielding (9 fielders: pos 1..9 -> homePlayers[0..8])
        ...homePlayers.map((hp, i) => ({
          id: 256 | 0x80 | (i + 1),
          fielding: true,
          playerId: hp.playerId,
          number: hp.number,
          track: [[0, [i === 1 ? 0 : (i - 4) * 10, i === 1 ? -1.2 : 22 + (i > 5 ? 55 : 0), 0]]],
        })),
      ],
      pitch: {
        before: { inning: 1, top: true, outs: 2, balls: 0, strikes: 0, bases: [1, null, null], score: [0, 0] },
        after: { inning: 1, top: true, outs: 3, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] },
        lineScore: { runs: [[0], []], total: [0, 0], hits: [0, 0], errors: [0, 0], final: false },
      },
    }

    // Home leadoff hitter is either the outgoing catcher (homePlayers[1]) or the outgoing 1B (homePlayers[2]).
    const leadoffHome = leadoffWasCatcher ? homePlayers[1] : homePlayers[2]
    const nextPlay = {
      duration: 3.0,
      batter: 257, // home batting slot 1
      actors: [
        { id: 257, fielding: false, playerId: leadoffHome.playerId, number: leadoffHome.number, track: [[0, [-0.85, 0, 0]]] },
        // Away fielding (pos 2 = catcher = awayPlayers[1] who just batted as id 2!)
        ...awayPlayers.map((ap, i) => ({
          id: 0x80 | (i + 1),
          fielding: true,
          playerId: ap.playerId,
          number: ap.number,
          track: [[0, [i === 1 ? 0 : (i - 4) * 10, i === 1 ? -1.2 : 22 + (i > 5 ? 55 : 0), 0]]],
        })),
      ],
      pitch: {
        before: { inning: 1, top: false, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] },
        after: { inning: 1, top: false, outs: 0, balls: 1, strikes: 0, bases: [null, null, null], score: [0, 0] },
      },
    }

    const leagueRoster = dugoutRoster([prevPlay, nextPlay])
    const leaguePlan = sideChangePlan(prevPlay, nextPlay, rec.park)
    assert.ok(leaguePlan)

    const outLeadoff = leaguePlan.movers.find((m) => m.kind === 'exit-fielder' && m.actor.playerId === leadoffHome.playerId)
    const outCatcher = leaguePlan.movers.find((m) => m.kind === 'exit-fielder' && (m.actor.id & 127) === 2)
    const inLeadoff = leaguePlan.movers.find((m) => m.kind === 'enter-batter')
    const outAwayCatcher = leaguePlan.movers.find((m) => m.kind === 'exit-runner' && m.actor.playerId === awayPlayers[1].playerId)
    const inAwayCatcher = leaguePlan.movers.find((m) => m.kind === 'enter-fielder' && (m.actor.id & 127) === 2)

    assert.ok(inLeadoff.depart >= outLeadoff.arrive + TURN_PAUSE_S - 1e-6, 'leadoff hitter waits for own fielding figure')
    assert.ok(inLeadoff.depart >= outCatcher.arrive + TURN_PAUSE_S - 1e-6, 'leadoff hitter waits for outgoing catcher')
    assert.ok(inAwayCatcher.depart >= outAwayCatcher.arrive + TURN_PAUSE_S - 1e-6, 'incoming catcher waits for own batting exit')

    // Dense time sweep: verify ZERO duplicate playerIds across field + both benches at every instant!
    for (let t = 0; t <= leaguePlan.duration + 1e-4; t += 0.1) {
      const state = sideChangeState(leaguePlan, t)
      const seenField = new Set()
      for (const m of state.active) {
        if (m.actor.playerId != null) {
          assert.ok(!seenField.has(m.actor.playerId), `duplicate playerId ${m.actor.playerId} on field at t=${t}`)
          seenField.add(m.actor.playerId)
        }
      }
      const benches = activeBenchCrew(leagueRoster, prevPlay, rec.park, state.benchOptions)
      for (const b of benches) {
        if (b.playerId != null) {
          assert.ok(!seenField.has(b.playerId), `playerId ${b.playerId} on both field and bench at t=${t}`)
        }
      }
    }

    // Check anatomical leg joints and carried bat for moving fielder, coach, and leadoff hitter.
    for (const mover of [outCatcher, inAwayCatcher, inLeadoff, leaguePlan.movers.find((m) => m.kind === 'enter-coach')]) {
      const world = new Group()
      const move = playerRig(world, { scene, maps: {} }, mover.actor, 1, mover.gloveArm, false)
      const bones = world.getObjectByProperty('isSkinnedMesh', true).skeleton.bones
      const { stature } = profile(mover.actor)
      const midT = (mover.depart + mover.arrive) / 2
      const pose = sideChangePose(mover, midT, leaguePlan)
      // Deterministic seek check (before playerRig's move() attaches solved wrist/glove caches).
      assert.deepEqual(sideChangePose(mover, midT, leaguePlan), pose)
      const floorZ = dugoutFloorZ(moverMotion(mover, midT).position, leaguePlan.specs)
      if (mover === inLeadoff) assert.ok(pose.carriedBat, 'walking leadoff hitter should carry his bat')
      move(pose, midT)
      assertLegJoints(world, bones, stature, floorZ, `side-change ${mover.kind} @ ${midT.toFixed(2)}`)
      move.dispose()
    }
  }
})
