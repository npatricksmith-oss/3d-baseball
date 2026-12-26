import assert from 'node:assert/strict'
import test from 'node:test'
import { activeBenchCrew, dugoutRoster } from './dugouts.js'
import { physique, profile } from './profiles.js'
import { exportReplay, wholeGame } from './replay-fixtures.js'
import { isSideChange, sideChangePlan, sideChangeState } from './side-change.js'

const makeActor = (overrides) => ({
  id: 1,
  fielding: false,
  track: [[0, [0, 0, 0]], [2, [0, 0, 0]]],
  ...overrides,
})

test('profile and physique keep each player distinct across slot reuse, fallback numbers, and negative IDs (#224)', () => {
  // Outgoing RHP and incoming LHP share fielding slot 1 (id 129) but keep distinct looks and numbers.
  const outgoing = makeActor({
    id: 0x80 | 1,
    fielding: true,
    playerId: 41,
    throwingSide: 1,
    physique: { build: 1.09, stature: 1.04, chest: 1.08 },
  })
  const reliever = makeActor({
    id: 0x80 | 1,
    fielding: true,
    playerId: 58,
    throwingSide: -1,
    physique: { build: 0.95, stature: 0.98, chest: 0.96 },
  })
  const outProfile = profile(outgoing)
  const relProfile = profile(reliever)
  assert.notEqual(outProfile.face, relProfile.face)
  assert.notEqual(outProfile.number, relProfile.number, 'fallback numbers must follow playerId, not slot 1')
  assert.notEqual(outProfile.build, relProfile.build)
  assert.notEqual(outProfile.stature, relProfile.stature)
  assert.equal(outProfile.pitcher, true)
  assert.equal(relProfile.pitcher, true)
  assert.notDeepEqual(physique(outgoing), physique(reliever))

  // Same league player switching between batting, fielding, and bench keeps identical look and fallback number.
  const batting = profile(makeActor({ id: 5, fielding: false, playerId: 73 }))
  const fielding = profile(makeActor({ id: 0x80 | 6, fielding: true, playerId: 73 }))
  const bench = profile(makeActor({ id: 5, fielding: false, bench: true, playerId: 73 }))
  for (const key of ['face', 'skin', 'hair', 'beard', 'jaw', 'build', 'stature', 'number', 'socks']) {
    assert.equal(fielding[key], batting[key], `mismatch on ${key} between batting and fielding`)
    assert.equal(bench[key], batting[key], `mismatch on ${key} between batting and bench`)
  }
  assert.deepEqual(physique({ id: 5, fielding: false, playerId: 73 }), physique({ id: 0x80 | 6, fielding: true, playerId: 73 }))

  // Negative playerIds never crash modulo lookups.
  for (const pid of [-1, -7, -23]) {
    const p = profile(makeActor({ id: 3, playerId: pid }))
    assert.ok(p.skin && p.hair && p.stance)
    assert.ok(p.number >= 1 && p.number <= 89)
    const body = physique({ id: 3, playerId: pid })
    assert.ok(Object.values(body).every((v) => Number.isFinite(v) && v >= 0.88 && v <= 1.14))
  }
})

test('dugoutRoster merges traits across roles and tracks substitutions and pitching changes per play (#224)', () => {
  const { park } = exportReplay(1, 1)
  const makeLineup = (team, basePid) =>
    Array.from({ length: 9 }, (_, i) =>
      makeActor({
        id: (team << 8) | (i + 1),
        fielding: false,
        playerId: basePid + i,
        number: 10 + i,
        throwingSide: i === 0 ? -1 : 1,
        physique: i === 4 ? { build: 1.11, stature: 1.05, chest: 1.1 } : undefined,
      }),
    )
  const awayStart = makeLineup(0, 100)
  const homeField = Array.from({ length: 9 }, (_, i) =>
    makeActor({
      id: 256 | 0x80 | (i + 1),
      fielding: true,
      playerId: 200 + i,
      number: 20 + i,
      throwingSide: i === 0 ? 1 : -1,
    }),
  )
  const homeBat = Array.from({ length: 9 }, (_, i) =>
    makeActor({
      id: 256 | (i + 1),
      fielding: false,
      playerId: 200 + i,
      number: 20 + i,
      // Omit throwingSide while batting; dugoutRoster should merge it from fielding.
      physique: i === 2 ? { waist: 0.91 } : undefined,
    }),
  )

  const play1 = {
    duration: 2,
    batter: 1,
    actors: [
      awayStart[0],
      // Starter pitcher (108) only appears in fielding shape on play 1 with physique & throwingSide.
      ...awayStart.slice(1),
      ...homeField,
    ],
    pitch: { before: { top: true, outs: 0 }, after: { top: true, outs: 0 } },
  }
  const play2 = {
    duration: 2,
    batter: 257,
    actors: [
      homeBat[0],
      ...homeBat.slice(1),
      ...awayStart.map((a, i) =>
        makeActor({
          id: 0x80 | (i + 1),
          fielding: true,
          playerId: a.playerId,
          number: a.number,
          family: 'Original',
          throwingSide: a.throwingSide,
          physique: i === 8 ? { build: 1.06, stature: 1.04 } : undefined,
        }),
      ),
    ],
    pitch: { before: { top: false, outs: 0 }, after: { top: false, outs: 0 } },
  }
  // Play 3: Away pinch-hitter (playerId 199, #31) replaces slot 5 (104), and Home brings in reliever (playerId 299, #32).
  const pinchHitter = makeActor({
    id: 5,
    fielding: false,
    playerId: 199,
    number: 31,
    family: 'Pinch',
    throwingSide: -1,
    physique: { build: 0.94, stature: 0.97, chest: 0.95 },
  })
  const reliever = makeActor({
    id: 256 | 0x80 | 1,
    fielding: true,
    playerId: 299,
    number: 32,
    family: 'Relief',
    throwingSide: -1,
    physique: { build: 1.03, stature: 1.05 },
  })
  const play3 = {
    duration: 2,
    batter: 5,
    actors: [
      pinchHitter,
      ...homeField.map((a, i) => (i === 0 ? reliever : a)),
    ],
    pitch: { before: { top: true, outs: 1 }, after: { top: true, outs: 1 } },
  }
  // Play 4: Another away batter (slot 1) bats; pinch-hitter 199 should now sit in slot 5 (NOT removed 104).
  const play4 = {
    duration: 2,
    batter: 1,
    actors: [
      awayStart[0],
      ...homeField.map((a, i) => (i === 0 ? reliever : a)),
    ],
    pitch: { before: { top: true, outs: 2 }, after: { top: true, outs: 2 } },
  }

  const plays = [play1, play2, play3, play4]
  const roster = dugoutRoster(plays)

  // Reserves and managers avoid numbers used by starters AND substitutes (#31, #32).
  for (const [team, subNum] of [[0, 31], [1, 32]]) {
    const extraNums = [...roster.teams[team].reserves, roster.teams[team].manager].map((p) => p.number)
    assert.ok(!extraNums.includes(subNum), `reserve/manager collided with substitute #${subNum}`)
  }

  // Merged physique & throwingSide from fielding appear on bench entries.
  const crewPlay2 = activeBenchCrew(roster, play2, park)
  const benchAwayP = roster.teams[0].lineup[8]
  assert.equal(benchAwayP.playerId, 108)
  assert.deepEqual(benchAwayP.physique, { build: 1.06, stature: 1.04 })
  assert.equal(profile(benchAwayP).build, profile({ id: 0x80 | 9, fielding: true, playerId: 108, physique: { build: 1.06, stature: 1.04 } }).build)
  assert.ok(crewPlay2.length > 0)

  // On play 4, slot 5 on the away bench is pinch-hitter 199 with his own number, throwing hand, and physique.
  const crewPlay4 = activeBenchCrew(roster, play4, park)
  const slot5After = crewPlay4.find((m) => m.team === 0 && m.order === 5)
  assert.ok(slot5After)
  assert.equal(slot5After.playerId, 199)
  assert.equal(slot5After.number, 31)
  assert.equal(profile(slot5After).family, pinchHitter.family)
  assert.equal(slot5After.throwingSide, -1)
  assert.deepEqual(slot5After.physique, { build: 0.94, stature: 0.97, chest: 0.95 })

  // Seeking backward to play 1 still shows starter 104 in slot 5 (not future pinch-hitter 199).
  const crewPlay1Again = activeBenchCrew(roster, { ...play1, actors: [awayStart[0], ...homeField] }, park)
  assert.ok(crewPlay1Again.every((m) => m.playerId !== 199))
  const slot5Play1 = roster.lineupsByPlay.get(play1)[0][4]
  assert.equal(slot5Play1.playerId, 104)
  assert.equal(profile(slot5Play1).family, 'Original')
  assert.deepEqual(slot5Play1.physique, { build: 1.11, stature: 1.05, chest: 1.1 })

  // Non-DH pitching change immediately updates the outgoing pitcher's batting slot (home slot 1 -> reliever 299).
  assert.equal(roster.lineupsByPlay.get(play2)[1][0].playerId, 200)
  assert.equal(roster.lineupsByPlay.get(play3)[1][0].playerId, 299)
  assert.equal(profile(roster.lineupsByPlay.get(play3)[1][0]).family, reliever.family)
  assert.equal(roster.lineupsByPlay.get(play4)[1][0].playerId, 299)
  assert.ok(crewPlay4.every((m) => m.playerId !== 299), 'active reliever must not appear on the bench')

  // In a DH game (pitcher's playerId is not in batting slots 1..9), a pitching change keeps the DH slot intact.
  const dhTeam = makeLineup(1, 300)
  const dhPlay1 = {
    duration: 2,
    batter: 257,
    actors: [...dhTeam, makeActor({ id: 0x80 | 1, fielding: true, playerId: 900, number: 50, throwingSide: 1 })],
  }
  const dhPlay2 = {
    duration: 2,
    batter: 1,
    actors: [awayStart[0], makeActor({ id: 0x80 | 1, fielding: true, playerId: 901, number: 51, throwingSide: -1 })],
  }
  const dhRoster = dugoutRoster([dhPlay1, dhPlay2])
  assert.deepEqual(dhRoster.lineupsByPlay.get(dhPlay2)[1].map((p) => p.playerId), dhTeam.map((p) => p.playerId))
})

test('sideChangePlan keeps outgoing/incoming pitchers distinct, preserves inferred glove hands, and blocks mixed-id slot matches (#224)', () => {
  const { park } = exportReplay(1, 1)
  const awayField = Array.from({ length: 9 }, (_, i) =>
    makeActor({
      id: 0x80 | (i + 1),
      fielding: true,
      playerId: 100 + i,
      number: 10 + i,
      // Omit throwingSide on SS (pos 6) so it comes from adjacent play or events.
      throwingSide: i === 0 ? 1 : i === 5 ? undefined : 1,
      track: [[0, [i === 1 ? 0 : (i - 4) * 8, i === 1 ? -1.2 : 24, 0]]],
    }),
  )
  const homeBat = [
    makeActor({ id: 257, fielding: false, playerId: 200, number: 20, throwingSide: 1, track: [[0, [-0.8, 0, 0]], [4, [18, 19, 0]]] }),
    // Outgoing runner is a left-handed SS on the other team's next fielding lineup, carrying throwingSide: -1.
    makeActor({ id: 258, fielding: false, playerId: 205, number: 25, throwingSide: -1, track: [[0, [0, 38.8, 0]], [4, [-18, 19, 0]]] }),
  ]
  const prevPlay = {
    duration: 4.0,
    ball: [[0, [0, 18.4, 1.8], [0, -38, -2]], [0.45, [0, -1, 0.8], [0, -38, -2]]],
    bat: [[0, [0, 0, 1], [0, 0, 0, 1]]],
    catches: [],
    batter: 257,
    actors: [
      ...homeBat,
      ...awayField,
      // Outgoing away pitcher is playerId 100 (RHP); away fielding side has catcher 101.
    ],
    pitch: {
      before: { inning: 2, top: false, outs: 2, balls: 0, strikes: 0, bases: [258, null, null], score: [0, 0] },
      after: { inning: 2, top: false, outs: 3, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] },
      lineScore: { runs: [[0], [0]], total: [0, 0], hits: [0, 0], errors: [0, 0], final: false },
    },
  }
  const homeFieldNext = Array.from({ length: 9 }, (_, i) =>
    makeActor({
      id: 256 | 0x80 | (i + 1),
      fielding: true,
      playerId: i === 0 ? 299 : 200 + i, // Incoming pitcher is reliever 299 (LHP), distinct from starter 200!
      number: i === 0 ? 44 : 20 + i,
      // Omit throwingSide on 205 so it must inherit -1 from prevPlay's runner 258.
      throwingSide: i === 0 ? -1 : i === 5 ? undefined : 1,
      track: [[0, [i === 1 ? 0 : (i - 4) * 8, i === 1 ? -1.2 : 24, 0]]],
    }),
  )
  // Next batter is away's catcher (101) switching roles, and away's outgoing SS (105) is NOT playerId-matched to an unrelated null-id actor.
  const nextPlay = {
    duration: 3.0,
    batter: 2,
    actors: [
      makeActor({ id: 2, fielding: false, playerId: 101, number: 11, track: [[0, [-0.8, 0, 0]]] }),
      ...homeFieldNext,
    ],
    pitch: {
      before: { inning: 3, top: true, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 3, top: true, outs: 0, balls: 1, strikes: 0, bases: [null, null, null], score: [0, 0] },
    },
  }

  const plan = sideChangePlan(prevPlay, nextPlay, park)
  assert.ok(plan)

  const exitPitcher = plan.movers.find((m) => m.kind === 'exit-fielder' && (m.actor.id & 127) === 1)
  const enterPitcher = plan.movers.find((m) => m.kind === 'enter-fielder' && (m.actor.id & 127) === 1)
  assert.notEqual(exitPitcher.key, enterPitcher.key)
  assert.equal(exitPitcher.actor.playerId, 100)
  assert.equal(enterPitcher.actor.playerId, 299)
  assert.equal(exitPitcher.gloveArm, 0, 'outgoing RHP keeps glove on left hand')
  assert.equal(enterPitcher.gloveArm, 1, 'incoming LHP keeps glove on right hand')

  const enter205 = plan.movers.find((m) => m.kind === 'enter-fielder' && m.actor.playerId === 205)
  assert.equal(enter205.gloveArm, 1, 'incoming fielder inherits throwingSide -1 from prevPlay runner')
  assert.equal(enter205.actor.throwingSide, -1)

  // Mixed playerId vs missing playerId on same slot must NOT match as the same player.
  const mixedPrev = {
    ...prevPlay,
    actors: [
      makeActor({ id: 0x80 | 5, fielding: true, playerId: 500, track: [[0, [0, 20, 0]], [4, [0, 20, 0]]] }),
      ...prevPlay.actors.filter((a) => (a.id & 127) !== 5),
    ],
  }
  const mixedNext = {
    ...nextPlay,
    batter: 5,
    actors: [
      makeActor({ id: 5, fielding: false, track: [[0, [-0.8, 0, 0]]] }),
      ...nextPlay.actors.filter((a) => a.id !== 2),
    ],
  }
  const mixedPlan = sideChangePlan(mixedPrev, mixedNext, park)
  const mixedBatter = mixedPlan.movers.find((m) => m.kind === 'enter-batter')
  const mixedCatcher = mixedPlan.movers.find((m) => m.kind === 'exit-fielder' && (m.actor.id & 127) === 2)
  const mixedThird = mixedPlan.movers.find((m) => m.kind === 'exit-fielder' && (m.actor.id & 127) === 5)
  assert.ok(mixedThird.arrive > mixedCatcher.arrive, 'fixture needs third baseman arriving after catcher')
  // He may still let a man pass who is in his way (#235).
  assert.ok(mixedBatter && mixedPlan.walkUpAt < mixedThird.arrive, 'unrelated null-id batter should not wait on playerId 500')

  // Forward and reverse sweep: zero duplicate playerIds across field and both benches.
  const roster = dugoutRoster([prevPlay, nextPlay])
  const snapshots = []
  const times = []
  for (let t = 0; t <= plan.duration; t += 0.15) {
    const state = sideChangeState(plan, t)
    const onField = new Set()
    for (const m of state.active) {
      if (m.actor.playerId != null) {
        assert.ok(!onField.has(m.actor.playerId), `duplicate playerId ${m.actor.playerId} on field at t=${t}`)
        onField.add(m.actor.playerId)
      }
    }
    const bench = activeBenchCrew(roster, prevPlay, park, state.benchOptions)
    for (const b of bench) {
      if (b.playerId != null) {
        assert.ok(!onField.has(b.playerId), `playerId ${b.playerId} on field and bench at t=${t}`)
      }
    }
    times.push(t)
    snapshots.push([...onField].sort((a, b) => a - b))
  }
  for (let i = times.length - 1; i >= 0; i--) {
    const rev = sideChangeState(plan, times[i])
    assert.deepEqual([...rev.benchOptions.onFieldPlayerIds].sort((a, b) => a - b), snapshots[i])
  }
})

test('real games and walk-off / saved single-play replays keep field and bench disjoint (#224)', (t) => {
  const game = wholeGame(1)
  const roster = dugoutRoster(game.plays)
  let sideChanges = 0
  let finals = 0
  for (const [i, play] of game.plays.entries()) {
    const bench = activeBenchCrew(roster, play, game.park)
    const fieldIds = new Set(play.actors.map((a) => a.id))
    const fieldPlayerIds = new Set(play.actors.filter((a) => a.playerId != null).map((a) => a.playerId))
    for (const member of bench) {
      assert.ok(!fieldIds.has(member.id), `play ${i}: actor ${member.id} on field and bench`)
      if (member.playerId != null) {
        assert.ok(!fieldPlayerIds.has(member.playerId), `play ${i}: playerId ${member.playerId} on field and bench`)
      }
    }
    if (play.pitch?.lineScore?.final) {
      finals++
      assert.equal(isSideChange(play, game.plays[i + 1]), false, 'walk-off/final must not trigger side change')
      // Saved single-play replay works standalone with no other plays or league state.
      const singleRoster = dugoutRoster([play])
      const singleBench = activeBenchCrew(singleRoster, play, game.park)
      for (const member of singleBench) {
        assert.ok(!fieldIds.has(member.id), `saved single play: actor ${member.id} on field and bench`)
      }
    }
    const next = game.plays[i + 1]
    if (next && isSideChange(play, next)) {
      sideChanges++
      const plan = sideChangePlan(play, next, game.park)
      for (let st = 0; st <= plan.duration; st += 0.25) {
        const state = sideChangeState(plan, st)
        const activeIds = new Set(state.active.filter((m) => m.kind !== 'exit-coach' && m.kind !== 'enter-coach').map((m) => m.actor.id))
        const crew = activeBenchCrew(roster, play, game.park, state.benchOptions)
        for (const member of crew) {
          assert.ok(!activeIds.has(member.id), `side change ${i} at ${st}: actor ${member.id} on field and bench`)
        }
      }
    }
  }
  assert.ok(sideChanges > 0, 'need half-inning side changes in wholeGame(1)')
  assert.ok(finals > 0, 'need final/walk-off play in wholeGame(1)')
  t.diagnostic(`${game.plays.length} plays, ${sideChanges} side changes, ${finals} final play(s) checked`)
})
