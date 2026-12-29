import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { PerspectiveCamera, Vector3 } from 'three'
import { CHANGE_CAMERAS, FOUL_PAN_LIMIT, HIGH_FOV, PAN_LIMIT, PITCH_CAM, PRESS_BOX_M, cornerLimit, framing, panLimit, resolveView, runnerInset, shotAt } from './camera.js'
import { playerPose } from './defense.js'
import { dugoutSpecs } from './dugouts.js'
import { flyCallAt } from './events.js'
import { momentAt, stagedPlay } from './moment.js'
import { firstWith, gamesUntil } from './movement-fixtures.js'
import { exportReplay, fieldPlays, wholeGame, reel } from './pool-games.js'
import { wholeGame as exhibition } from './replay-fixtures.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { finishRunners } from './runner-finish.js'
import { finishScorers } from './scorer-finish.js'
import { playStart } from './swing.js'
import { firstCoachBox } from './third-coach.js'
import { umpirePose, umpires } from './umpires.js'
import { ballAt, poseAt } from './tracks.js'

const defaultReel = reel()
// Scan exported reels and innings by play shape rather than fixed plays (rule 9).
const sample = [
  defaultReel,
  ...[4, 11, 28, 46, 97, 226].map((seed) => exportReplay(seed)),
  exportReplay(1, 1),
  exportReplay(6, 1),
  exportReplay(18, 1),
]

function pitchDegrees({ position, target }) {
  const dz = target.z - position.z
  const horiz = Math.hypot(target.x - position.x, target.y - position.y)
  return (Math.atan2(dz, horiz) * 180) / Math.PI
}

function makeCamera({ position, target, fov }, aspect) {
  const camera = new PerspectiveCamera(fov, aspect, 0.1, 500)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()
  return camera
}

test('camera selector keeps Broadcast first, includes the experimental panels and resolves legacy links', () => {
  const html = readFileSync(new URL('./index.html', import.meta.url), 'utf8')
  const select = html.match(/<select id="view"[^>]*>([\s\S]*?)<\/select>/)?.[1]
  assert.ok(select, 'expected #view select in index.html')
  const values = [...select.matchAll(/<option value="([^"]+)">/g)].map((m) => m[1])
  assert.deepEqual(values, [
    'broadcast',
    'action',
    'stands-lf',
    'stands-home',
    'stands-rf',
    'birds-eye',
    'overhead',
    'broadcast-panels',
  ])
  assert.equal(resolveView('broadcast'), 'broadcast')
  assert.equal(resolveView('broadcast-panels'), 'broadcast-panels')
  assert.equal(resolveView('action'), 'action')
  assert.equal(resolveView('game'), 'action')
  assert.equal(resolveView('field'), 'birds-eye')
  assert.equal(resolveView('stands-lf'), 'stands-lf')
  assert.equal(resolveView('stands-home'), 'stands-home')
  assert.equal(resolveView('stands-rf'), 'stands-rf')
  assert.equal(resolveView('birds-eye'), 'birds-eye')
  assert.equal(resolveView('overhead'), 'overhead')
  assert.equal(resolveView('unknown-view'), null)
})

test('Broadcast mimics MLB TV cuts: Center Field -> High Home tripod pan/zoom -> Base plays', (t) => {
  let batted = 0
  let highHomeFrames = 0
  let baseCutPlays = 0
  let uncaughtBatted = 0
  for (const { plays, park } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      batted++
      assert.equal(shotAt('broadcast', timing.contact, timing, events, play).mode, 'broadcast-pitch')
      assert.equal(shotAt('broadcast', timing.contact + 0.25, timing, events, play).mode, 'broadcast-high')
      if (!events.length) uncaughtBatted++

      let sawBaseCut = false
      let highPos = null
      for (let time = timing.contact + 0.25; time <= play.duration; time += 0.15) {
        const shot = shotAt('broadcast', time, timing, events, play)
        assert.ok(
          ['broadcast-high', 'broadcast-base'].includes(shot.mode),
          `unexpected Broadcast mode ${shot.mode}`,
        )
        if (shot.mode === 'broadcast-base') sawBaseCut = true
        if (shot.mode === 'broadcast-high') {
          const frame = framing(play, time, shot, 16 / 9, events, { base: park.base, park })
          // High Home is a fixed physical press-box mount behind home plate.
          if (highPos) assert.deepEqual(frame.position, highPos)
          else highPos = frame.position.clone()
          assert.ok(frame.position.y < -20 && frame.position.z > 15)
          // Only tilt up when the live ball is above the press box.
          const pitch = pitchDegrees(frame)
          assert.ok(pitch < 0 || ballAt(play.ball, time).z > frame.position.z)
          highHomeFrames++
        }
      }
      if (sawBaseCut) baseCutPlays++
    }
  }
  assert.ok(batted > 0, 'need batted balls')
  assert.ok(highHomeFrames > 0, 'need High Home frames')
  assert.ok(baseCutPlays > 0, 'need base plays with Broadcast base cuts')
  assert.ok(uncaughtBatted > 0, 'need uncaught batted balls (fouls/HRs)')
  t.diagnostic(
    `${batted} batted balls, ${highHomeFrames} High Home frames, ${baseCutPlays} base-cut plays, ${uncaughtBatted} uncaught`,
  )
})

test('Broadcast does not cut to a runner or coach close-up when there is no play on him (#470)', (t) => {
  let signPlays = 0
  let signFrames = 0
  for (const { plays } of sample) {
    for (const play of plays) {
      if (!play.homeDecisions?.length) continue
      const { timing, events } = review(play)
      signPlays++
      for (const sign of play.homeDecisions) {
        for (let dt = 0; dt <= 1.2; dt += 0.05) {
          const time = Math.min(play.duration, sign.at + dt)
          const shot = shotAt('broadcast', time, timing, events, play)
          assert.notEqual(
            shot.mode,
            'broadcast-coach',
            `unexpected runner/coach close-up cut at t=${time.toFixed(2)} on "${play.summary}"`,
          )
          signFrames++
        }
      }
    }
  }
  assert.ok(signPlays > 0, 'need plays with third-base coach signs')
  t.diagnostic(`${signPlays} plays with coach signs, ${signFrames} frames checked`)
})

test('Broadcast skips base cut on throws to an empty bag while keeping contested base plays', (t) => {
  let emptyThrows = 0
  let contestedThrows = 0
  for (const { plays } of [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      for (let i = 1; i < events.length; i++) {
        const e = events[i]
        const prev = events[i - 1]
        if (!e.bag || prev?.throwAt == null) continue
        if (e.tags?.length || (play.pivotSlide && e.actor.id === play.pivotSlide.fielder)) continue
        const bag = e.bag.clone().setZ(0)
        const contested = play.actors.some((r) => {
          if (r.fielding) return false
          const p = poseAt(r.track, e.at).position.setZ(0)
          const toBag = bag.clone().sub(p)
          const d = toBag.length()
          if (d <= 3.0) return true
          const p0 = poseAt(r.track, e.at - 0.25).position.setZ(0)
          const closing = d > 1e-3 ? p.clone().sub(p0).divideScalar(0.25).dot(toBag) / d : 0
          return d <= 18 && closing >= 2.0
        })
        const shot = shotAt('broadcast', e.at, timing, events, play)
        if (contested) {
          assert.deepEqual(shot, { mode: 'broadcast-base', index: i }, `expected base cut on "${play.summary}"`)
          contestedThrows++
        } else {
          assert.equal(shot.mode, 'broadcast-high', `expected High Home on empty-base throw in "${play.summary}"`)
          emptyThrows++
        }
      }
    }
  }
  assert.ok(emptyThrows > 0, 'need throws to an empty base')
  assert.ok(contestedThrows > 0, 'need contested throws to a base')
  t.diagnostic(`${contestedThrows} contested base cuts kept, ${emptyThrows} empty-base throws kept on High Home`)
})

test('Broadcast base and pickoff cameras stay on the home side without flipping 180 deg (#466, #472)', (t) => {
  const counts = { '1b': 0, '2b': 0, '3b': 0, 'dp-pivot': 0 }
  let minFy = Infinity
  const thirdBase = { park: defaultReel.park, plays: fieldPlays.third }
  const atSecond = firstWith('a throw to second with no double play', (p) => p.catches?.length > 1 && p.catches.at(-1).base === 2 && !p.pivotSlide)
  for (const { plays, park } of [...sample, thirdBase, { park: defaultReel.park, plays: atSecond }]) {
    for (const play of plays) {
      const { timing, events } = review(play)
      const isPickoff = play.pitch?.call === 'Pickoff'
      const start = isPickoff ? (play.deliveryStart ?? 0) : timing ? timing.contact + 0.25 : 0
      const highFrame = framing(play, start, { mode: 'broadcast-high', index: 0 }, 16 / 9, events, {
        base: park.base,
        park,
      })
      const highFwdY = highFrame.target.y - highFrame.position.y
      assert.ok(highFwdY > 0, 'High Home faces +Y')
      for (let time = start; time <= play.duration; time += 0.1) {
        const shot = shotAt('broadcast', time, timing, events, play)
        if (shot.mode !== 'broadcast-base') continue
        for (const aspect of [16 / 9, 4 / 3]) {
          const frame = framing(play, time, shot, aspect, events, { base: park.base, park })
          const fy = frame.target.y - frame.position.y
          assert.ok(
            fy > 0,
            `flipped broadcast-base camera (fy=${fy.toFixed(2)}) on "${play.summary}" at t=${time.toFixed(2)}`,
          )
          assert.ok(fy * highFwdY > 0, 'base camera flipped relative to High Home')
          minFy = Math.min(minFy, fy)
        }
        const e = events[shot.index]
        const isDP =
          e &&
          play.pivotSlide &&
          e.actor.id === play.pivotSlide.fielder &&
          e.at <= play.pivotSlide.at &&
          (e.throwAt ?? Infinity) >= play.pivotSlide.at
        if (isDP) counts['dp-pivot']++
        else if (e?.base === 2 || (!e?.base && e && Math.abs((e.bag ?? e.point).x) < 6 && (e.bag ?? e.point).y > 24))
          counts['2b']++
        else if (e?.base === 3 || (e && (e.bag ?? e.point).x < 0)) counts['3b']++
        else counts['1b']++
      }
    }
  }
  for (const [kind, n] of Object.entries(counts)) {
    assert.ok(n > 0, `expected sample plays with ${kind} Broadcast base cuts`)
  }

  // Also cover branches that may be absent from the small sample reel:
  // pickoff with no catch event, pickoffs at 1B/2B/3B, home plate, and crowded DP pivots.
  const base = 27.432
  const d = base / Math.SQRT2
  const bags = [
    [1, new Vector3(d, d, 0)],
    [2, new Vector3(0, 2 * d, 0)],
    [3, new Vector3(-d, d, 0)],
    [4, new Vector3(0, 0, 0)],
  ]
  const pitcher = { id: 129, fielding: true, track: [[0, [0, 18.44, 0]], [2, [0, 18.44, 0]]] }
  const runner = { id: 2, fielding: false, track: [[0, [d - 1.5, d + 1.5, 0]], [2, [d, d, 0]]] }
  const batter = { id: 1, fielding: false, track: [[0, [0.9, 0, 0]], [2, [0.9, 0, 0]]] }
  const noEvtPickoff = {
    batter: 1,
    pitch: { call: 'Pickoff' },
    actors: [batter, runner, pitcher],
    ball: [[0, [0, 18.44, 1.8], [0, 0, 0]]],
  }
  const fNoEvt = framing(noEvtPickoff, 0.2, { mode: 'broadcast-base', index: -1, pickoff: true }, 16 / 9, [], { base })
  assert.ok(fNoEvt.target.y - fNoEvt.position.y > 0, 'pickoff without event faces +Y')
  for (const [b, bag] of bags) {
    const fielder = { id: 130 + b, fielding: true, track: [[0, [bag.x, bag.y, 0]], [2, [bag.x, bag.y, 0]]] }
    const play = {
      batter: 1,
      pitch: { call: b === 4 ? 'InPlay' : 'Pickoff' },
      actors: [batter, runner, pitcher, fielder],
      ball: [
        [0, [0, 18.44, 1.8], [0, 0, 0]],
        [0.6, [bag.x, bag.y, 1.1], [0, 0, 0]],
      ],
    }
    const events = [{ at: 0.6, base: b, bag, point: new Vector3(bag.x, bag.y, 1.1), actor: fielder }]
    for (const time of [0.1, 0.6]) {
      const f = framing(play, time, { mode: 'broadcast-base', index: 0, pickoff: b !== 4 }, 16 / 9, events, { base })
      const fy = f.target.y - f.position.y
      assert.ok(fy > 0, `base ${b} t=${time} flipped (fy=${fy.toFixed(2)})`)
      minFy = Math.min(minFy, fy)
    }
  }
  for (const exitY of [2 * d + 2, 2 * d - 2]) {
    const pivot = { id: 132, fielding: true, track: [[0, [0, 2 * d, 0]], [1, [0, exitY, 0]]] }
    const extra = { id: 134, fielding: true, track: [[0, [0.8, 2 * d + 0.5, 0]], [1, [0.8, 2 * d + 0.5, 0]]] }
    const play = {
      batter: 1,
      pivotSlide: { fielder: 132, at: 0.5, end: 1.0 },
      actors: [batter, runner, pivot, extra],
      ball: [
        [0, [d, d, 1.0], [0, 0, 0]],
        [0.5, [0, 2 * d, 1.0], [0, 0, 0]],
      ],
    }
    const events = [{ at: 0.5, base: 2, bag: new Vector3(0, 2 * d, 0), point: new Vector3(0, 2 * d, 1.0), actor: pivot }]
    const f = framing(play, 0.5, { mode: 'broadcast-base', index: 0 }, 16 / 9, events, { base })
    assert.ok(f.target.y - f.position.y > 0, `crowded DP pivot (exitY=${exitY.toFixed(1)}) flipped`)
    minFy = Math.min(minFy, f.target.y - f.position.y)
  }
  t.diagnostic(`1b=${counts['1b']}, 2b=${counts['2b']}, 3b=${counts['3b']}, dp-pivot=${counts['dp-pivot']}, plus synthetic pickoffs/home/crowded-DP; min forward.y=${minFy.toFixed(2)}`)
})

test('Broadcast looks down on the catch and feet at first, clear of the coach (#547, #932)', (t) => {
  let playsChecked = 0
  let throwsChecked = 0
  let closeRunners = 0
  let worstFaceDot = -Infinity
  const pool = [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]
  for (const { plays, park } of pool) {
    const d = park.base / Math.SQRT2
    const bag = new Vector3(d, d, 0)
    const coach = firstCoachBox(park.base)
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      const batter = play.actors.find((a) => a.id === play.batter)
      for (let i = 0; i < events.length; i++) {
        const e = events[i]
        if (e.base !== 1) continue
        const shot = shotAt('broadcast', e.at, timing, events, play)
        if (shot.mode !== 'broadcast-base') continue
        playsChecked++
        const prev = i > 0 ? events[i - 1] : null
        const { poseOf } = momentAt(play, e.at, review(play), park)
        const feet = ({ legs, mirror }) => legs.map(({ ankle }) => new Vector3(ankle.x * mirror, ankle.y, ankle.z))
        const receiverFeet = feet(poseOf(e.actor))
        const runnerFeet = feet(poseOf(batter))
        for (const aspect of [16 / 9, 4 / 3, 390 / 660, 844 / 280]) {
          const frame = framing(play, e.at, shot, aspect, events, { base: park.base, park })
          // Enough angle to see the top of the bag and separate the two feet.
          assert.ok(pitchDegrees(frame) < -14)
          // The coach stays behind the bag.
          assert.ok(frame.position.x < 0, `expected 3B-side 1B camera, got x=${frame.position.x.toFixed(1)}`)
          assert.ok(
            coach.distanceTo(frame.position) > bag.distanceTo(frame.position),
            `1B coach sits in front of the camera on "${play.summary}"`,
          )
          const cam = makeCamera(frame, aspect)
          for (const [label, pt] of [
            ['bag', bag],
            ['stretch', e.point],
            ...receiverFeet.map(p => ['receiver foot', p]),
            ['first baseman', poseAt(e.actor.track, e.at).position.setZ(1)],
            ['ball', ballAt(play.ball, e.at)],
          ]) {
            const p = pt.clone().project(cam)
            assert.ok(
              Math.abs(p.x) < 0.9 && Math.abs(p.y) < 0.9 && p.z < 1,
              `${label} out of frame on "${play.summary}" (aspect ${aspect.toFixed(2)}): ${p.toArray()}`,
            )
          }
          const runnerPos = poseAt(batter.track, e.at).position.setZ(1)
          const runnerDist = Math.hypot(runnerPos.x - bag.x, runnerPos.y - bag.y)
          if (runnerDist < (aspect >= 1.7 ? 8 : 6)) {
            for (const point of [runnerPos, ...runnerFeet]) {
              const rp = point.clone().project(cam)
              assert.ok(
                Math.abs(rp.x) < 0.95 && Math.abs(rp.y) < 0.95,
                `close runner out of frame on "${play.summary}" (dist=${runnerDist.toFixed(1)} m): ${rp.toArray()}`,
              )
            }
            if (aspect === 16 / 9) closeRunners++
          }
          if (aspect === 16 / 9 && prev && prev.point.x < bag.x - 5) {
            const lookDir = bag.clone().sub(frame.position).setZ(0).normalize()
            const toThrower = prev.point.clone().sub(bag).setZ(0).normalize()
            const dot = lookDir.dot(toThrower)
            worstFaceDot = Math.max(worstFaceDot, dot)
            assert.ok(
              dot < 0.25,
              `1B camera shows the back of the first baseman (dot=${dot.toFixed(2)}) on "${play.summary}"`,
            )
            throwsChecked++
          }
        }
      }
    }
  }
  // Confirm the first-base camera stays on the field side of the third-base dugout wall in all 31 parks.
  for (const id of [...Array(30).keys(), undefined]) {
    const { park, plays } = exportReplay(1, null, id)
    const d = park.base / Math.SQRT2
    const bag = new Vector3(d, d, 0)
    const dg3 = dugoutSpecs(park)[0]
    const play = plays[0]
    const fielder = play.actors.find((a) => a.fielding)
    const f = framing(
      play,
      0.5,
      { mode: 'broadcast-base', index: 0 },
      16 / 9,
      [{ at: 0.5, base: 1, bag, point: bag.clone().setZ(1), actor: fielder }],
      { base: park.base, park },
    )
    const perp = f.position.clone().sub(dg3.from).dot(dg3.out)
    assert.ok(perp < 0, `park ${park.name}: first-base camera sits behind 3B dugout wall (perp=${perp.toFixed(1)} m)`)
  }
  assert.ok(playsChecked > 0, 'need first-base cut plays')
  assert.ok(throwsChecked > 0, 'need infield throws to first base')
  assert.ok(closeRunners > 0, 'need close batter-runners at first base')
  t.diagnostic(
    `${playsChecked} 1B cuts, ${throwsChecked} infield throws (worst faceDot=${worstFaceDot.toFixed(2)}), ${closeRunners} close runners, 31 parks clear`,
  )
})

test('Broadcast pitch camera matches the WBC picture: pitcher head to cleats, mound, batter, catcher and plate (#499)', (t) => {
  let pitches = 0
  let frames = 0
  let lhh = 0
  let rhh = 0
  const heights = []
  let minMoundBack = Infinity
  let minCleatY = Infinity
  let maxBatY = -Infinity
  for (const { plays, park } of sample) {
    const moundBack = new Vector3(0, park.mound + park.moundRadius, 0)
    const moundFront = new Vector3(0, park.mound - park.moundRadius, 0)
    for (const play of plays) {
      if (!play.pitch || play.pitch.call === 'Pickoff') continue
      const { timing, events } = review(play)
      const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
      const batter = play.actors.find((a) => a.id === play.batter)
      const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
      const side = Math.sign(batter.track[0][1][0]) || 1
      if (side < 0) rhh++
      else lhh++
      const contact = timing?.contact ?? events[0]?.at ?? play.ball.at(-1)[0]
      for (const time of [play.deliveryStart ?? -1, 0]) {
        const shot = shotAt('broadcast', time, timing, events, play)
        assert.equal(shot.mode, 'broadcast-pitch')
        const pp = playerPose(play, pitcher, time, contact, events, park.base)
        for (const aspect of [16 / 9, 4 / 3, 1.28, 0.6, 0.5]) {
          const frame = framing(play, time, shot, aspect, events, { base: park.base, park })
          const lens = makeCamera(frame, aspect)
          const at = (actor, z) => poseAt(actor.track, time).position.setZ(z).project(lens)
          // In the picture the pitcher is 43% of the frame's height and the batter
          // 37%. A shorter lens from closer in shrinks the batter.
          const height = (at(pitcher, 1.85).y - at(pitcher, 0).y) / 2
          const batterHeight = (at(batter, 1.85).y - at(batter, 0).y) / 2
          if (aspect >= 1.28) {
            assert.ok(height > 0.38 && height < 0.48, `pitcher ${(100 * height).toFixed(0)}% of frame height`)
            assert.ok(batterHeight / height > 0.8, `batter only ${(100 * batterHeight / height).toFixed(0)}% of the pitcher`)
          }
          // One fixed camera, whoever is batting, with the pitcher left of the plate.
          assert.deepEqual(frame.position.toArray(), [PITCH_CAM.x, PITCH_CAM.y, PITCH_CAM.z])
          assert.ok(at(pitcher, 1.3).x < new Vector3(0, 0.2, 0).project(lens).x)
          // Nothing between the camera and the mound is drawn, and the mound is.
          const nearest = frame.position.distanceTo(moundBack)
          assert.ok(frame.near > 90 && frame.near < nearest - 5, 'mound cut off by the near limit')
          // A phone in portrait must still see grass at the bottom edge.
          lens.near = frame.near
          lens.updateProjectionMatrix()
          const bottom = new Vector3(0, -1, -1).unproject(lens)
          assert.ok(bottom.z > 0, `near plane cuts through the field at aspect ${aspect}`)
          if (aspect === 16 / 9) heights.push(height)

          // Both cleats on the dirt and the full front-to-back mound circle stay
          // inside the viewport with comfortable bottom margin.
          const mBack = moundBack.clone().project(lens)
          const mFront = moundFront.clone().project(lens)
          assert.ok(
            mBack.y > -0.95 && mBack.y < mFront.y && mFront.y < 0,
            `mound clipped at aspect ${aspect.toFixed(2)}: back=${mBack.y.toFixed(3)}, front=${mFront.y.toFixed(3)}`,
          )
          minMoundBack = Math.min(minMoundBack, mBack.y)
          for (const leg of pp.legs) {
            const cleat = leg.ankle.clone().setZ(0).project(lens)
            assert.ok(
              Math.abs(cleat.x) < 0.9 && cleat.y > -0.82 && cleat.y < 0.9,
              `pitcher cleat near/out of frame at aspect ${aspect.toFixed(2)}: ${cleat.toArray()}`,
            )
            minCleatY = Math.min(minCleatY, cleat.y)
          }
          const pHead = at(pitcher, 1.85)
          assert.ok(Math.abs(pHead.x) < 0.9 && pHead.y < 0.9, `pitcher head out of frame: ${pHead.toArray()}`)

          // Batter (head to feet, plus raised bat clearance), catcher and plate stay inside.
          const batTop = at(batter, 2.35)
          maxBatY = Math.max(maxBatY, batTop.y)
          assert.ok(batTop.y < 1, `raised bat cut off: ${batTop.toArray()}`)
          for (const p of [
            at(batter, 2.0),
            at(batter, 0),
            at(catcher, 1.2),
            at(catcher, 0),
            new Vector3(0, 0.2, 0).project(lens),
          ]) {
            assert.ok(
              Math.abs(p.x) < 0.95 && Math.abs(p.y) < 0.95,
              `out of frame at aspect ${aspect.toFixed(2)}: ${p.toArray()}`,
            )
          }
          // The pitcher's body stands to one side of the plate, never in front of it.
          assert.ok(Math.abs(at(pitcher, 1.3).x - new Vector3(0, 0.2, 0).project(lens).x) > 0.12)
          frames++
        }
      }
      pitches++
    }
  }
  assert.ok(pitches > 0 && lhh > 0 && rhh > 0, `need both LHH and RHH pitches (lhh=${lhh}, rhh=${rhh})`)
  t.diagnostic(
    `${pitches} pitches (${lhh} LHH, ${rhh} RHH), ${frames} frames, pitcher ${(100 * Math.min(...heights)).toFixed(0)}-${(100 * Math.max(...heights)).toFixed(0)}% height, mound back min y=${minMoundBack.toFixed(3)}, cleat min y=${minCleatY.toFixed(3)}, bat max y=${maxBatY.toFixed(3)}`,
  )
})

// A foul nobody caught. A caught foul pop-up stays on the fielder (#569).
const looseFoul = (play, events) => (play.pitch?.call === 'Foul' || play.summary === 'Foul') && !events.length

test('Broadcast High Home zooms in after contact and stops panning short of the corners', (t) => {
  let corner = 0, cornerIn = 0, firsts = 0, frames = 0
  for (const { plays, park } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      const maxLens = highLensLimit(play, events, park)
      let first = true
      for (let time = timing.contact + 0.25; time <= play.duration; time += 0.1) {
        const shot = shotAt('broadcast', time, timing, events, play)
        if (shot.mode !== 'broadcast-high') continue
        const frame = framing(play, time, shot, 16 / 9, events, { base: park.base, park })
        const { position, target, fov } = frame
        // Tight lens right after the cut (it was 34 deg), never wider than the cap.
        if (first) {
          assert.ok(fov <= HIGH_FOV.contact + 1e-9, `first High Home lens ${fov.toFixed(1)} deg`)
          firsts++
          first = false
        }
        assert.ok(fov <= maxLens + 1e-9)
        // The pan never turns past the limit toward either corner, except
        // after a foul ball, which has a wider limit and its own test.
        if (play.pitch?.call === 'Foul' || play.summary === 'Foul') continue
        const yaw = Math.atan2(target.x - position.x, target.y - position.y)
        assert.ok(Math.abs(yaw) <= PAN_LIMIT + 1e-9, `pan ${((yaw * 180) / Math.PI).toFixed(1)} deg`)
        frames++
        // A ball out past the limit is not centered, but is usually still in frame.
        const ball = ballAt(play.ball, time)
        const bearing = Math.atan2(ball.x - position.x, ball.y - position.y)
        // Once a home run is in the seats the picture is of the hitter.
        if (Math.abs(bearing) > PAN_LIMIT + 0.03 && !/\bhome run\b/i.test(play.summary)) {
          const p = ball.clone().project(makeCamera(frame, 16 / 9))
          assert.ok(Math.abs(p.x) > 0.05, 'corner ball kept centered')
          if (Math.abs(p.x) < 1 && Math.abs(p.y) < 1) cornerIn++
          corner++
        }
      }
    }
  }
  assert.ok(firsts > 0 && frames > 0, 'need High Home frames')
  assert.ok(corner > 0, 'need balls hit toward the corners')
  assert.ok(cornerIn / corner > 0.85, `corner ball in frame only ${cornerIn}/${corner}`)
  // The limit is smooth: no jumps and never past it.
  for (const limit of [PAN_LIMIT, FOUL_PAN_LIMIT]) {
    for (let b = -2; b < 2; b += 0.01) {
      assert.ok(Math.abs(panLimit(b, limit)) <= limit)
      assert.ok(Math.abs(panLimit(b + 0.01, limit) - panLimit(b, limit)) <= 0.0101)
      assert.ok(panLimit(b + 0.01, limit) >= panLimit(b, limit))
    }
  }
  t.diagnostic(`${frames} High Home frames, ${firsts} cuts, ball in frame ${cornerIn}/${corner} corner frames`)
})

// Nathan, 2026-12-23: follow foul balls into the side seats.
test('Broadcast turns past the corners to keep a foul ball in the picture', (t) => {
  let fouls = 0, wide = 0, frames = 0, seen = 0
  for (const { plays, park } of [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing || !looseFoul(play, events)) continue
      fouls++
      let most = 0
      for (let time = timing.contact + 0.25; time <= play.ball.at(-1)[0]; time += 1 / 30) {
        const shot = shotAt('broadcast', time, timing, events, play)
        if (shot.mode !== 'broadcast-high') continue
        const frame = framing(play, time, shot, 16 / 9, events, { base: park.base, park })
        const { position, target } = frame
        const yaw = Math.abs(Math.atan2(target.x - position.x, target.y - position.y))
        assert.ok(yaw <= FOUL_PAN_LIMIT + 1e-9, `pan ${((yaw * 180) / Math.PI).toFixed(1)} deg`)
        most = Math.max(most, yaw)
        const ball = ballAt(play.ball, time)
        // One that goes back beside the camera leaves the picture, as on television.
        const bearing = Math.abs(Math.atan2(ball.x - position.x, ball.y - position.y))
        if (bearing > FOUL_PAN_LIMIT) continue
        const p = ball.project(makeCamera(frame, 16 / 9))
        if (p.z < 1 && Math.abs(p.x) < 1 && Math.abs(p.y) < 1) seen++
        frames++
      }
      if (most > PAN_LIMIT + 0.05) wide++
    }
  }
  assert.ok(fouls > 20 && wide > 5, `need sharp fouls (${fouls} fouls, ${wide} past the corner limit)`)
  assert.ok(seen / frames > 0.98, `foul ball in the picture only ${seen}/${frames} frames`)
  t.diagnostic(`${fouls} fouls, ${wide} past the corner limit, ball in the picture ${seen}/${frames} frames`)
})

test('Broadcast keeps the lead runner in the inset only during the pitch', (t) => {
  let empty = 0, multiple = 0, reels = 0, frames = 0, cuts = 0
  const seen = new Set()
  for (const { plays, park } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      const insetAt = (time, view = 'broadcast', w = 1280, h = 580) =>
        runnerInset(play, time, shotAt(view, time, timing, events, play), park.base, w, h)
      const runners = play.actors.filter((a) => !a.fielding && a.id !== play.batter)
      if (!runners.length) {
        assert.equal(insetAt(0), null)
        empty++
        continue
      }
      if (play.pitch?.call === 'Pickoff') {
        assert.equal(insetAt(0), null)
        continue
      }
      for (const view of ['action', 'birds-eye', 'stands-home', 'stands-lf', 'stands-rf'])
        assert.equal(insetAt(0, view), null)
      const lead = runners.sort((a, b) => a.track[0][1][0] - b.track[0][1][0])[0]
      if (runners.length > 1) multiple++
      if (!play.pitch) reels++
      const release = insetAt(0)
      if (play.pitch) assert.equal(release.start, play.pitch.before.bases.indexOf(lead.id) + 1)
      seen.add(release.start)
      if (timing) {
        assert.equal(insetAt(timing.contact + 0.25), null)
        cuts++
      }
      const contact = timing?.contact ?? events[0]?.at ?? play.ball.at(-1)[0]
      for (const time of [play.deliveryStart ?? -1, 0, contact - 0.01]) {
        const pose = playerPose(play, lead, time, contact, events, park.base)
        for (const [width, height] of [[1280, 580], [390, 612]]) {
          const inset = insetAt(time, 'broadcast', width, height)
          const { x, y, w, h, start } = inset
          assert.ok(x >= 0 && x + w <= width && y >= 0 && y + h <= height)
          if (start === 1) {
            assert.ok(x < width / 2, '1st base inset should be on the left')
            if (width < 560) assert.ok(y + h < height / 2)
            else assert.ok(y + h <= height - 150, '1st base inset should sit below the scoreboard')
          } else {
            assert.ok(x > width / 2, `${start} base inset should be on the right`)
            assert.ok(width < 560 ? y + h < height / 2 : y > height / 2)
          }
          const lens = makeCamera(inset, w / h)
          const helmet = pose.neck.clone().add(new Vector3(0, 0, 0.35))
          for (const point of [helmet, ...pose.legs.map((leg) => leg.ankle)]) {
            const p = point.clone().project(lens)
            assert.ok(Math.abs(p.x) < 0.95 && Math.abs(p.y) < 0.95 && Math.abs(p.z) < 1,
              'runner out of frame at ' + time + ': ' + p.toArray())
          }
          frames++
        }
      }
      assert.deepEqual(insetAt(0), release)
    }
  }
  assert.deepEqual(seen, new Set([1, 2, 3]))
  assert.ok(empty && multiple && reels && frames && cuts)
  t.diagnostic(`${frames} frames, ${multiple} multiple runners, ${reels} highlights, ${cuts} cuts, ${empty} empty`)
})

test('the runner inset keeps clear of the boxes that lie over the picture', () => {
  const [width, height, score] = [1280, 485, 185]
  const box = (left, top, w, h) => ({ left, top, right: left + w, bottom: top + h })
  const note = box(72, 215, 346, 100), tallNote = box(72, 215, 346, 165), side = box(1004, 12, 264, 460)
  const seen = new Set()
  for (const { plays, park } of sample)
    for (const play of plays) {
      const { timing, events } = review(play)
      const shot = shotAt('broadcast', 0, timing, events, play)
      const at = (...panels) => runnerInset(play, 0, shot, park.base, width, height, score, panels)
      const usual = at()
      if (!usual) continue
      seen.add(usual.start)
      const left = usual.start === 1
      const covers = ({ x, y, w, h }, p) => p.left < x + w && p.right > x && p.top < height - y && p.bottom > height - y - h
      for (const panels of [[note], [tallNote], [side], [note, side]]) {
        const inset = at(...panels)
        assert.ok(!panels.some((p) => covers(inset, p)), `${usual.start}: covered`)
        assert.ok(inset.x >= 0 && inset.x + inset.w <= width && inset.y >= 0 && inset.y + inset.h <= height)
        assert.deepEqual([inset.w, inset.h, inset.start], [usual.w, usual.h, usual.start])
        if (!panels.some((p) => covers(usual, p))) assert.deepEqual(inset, usual, 'it moves only when it must')
      }
      // The note is short enough to leave room on the side of first base.
      if (left) assert.ok(at(note).x < width / 2 && at(note).y < usual.y)
      // With no free corner it stays where it belongs.
      assert.deepEqual(at(box(0, 0, width, height)), usual)
    }
  assert.deepEqual(seen, new Set([1, 2, 3]))
})

test('the first baseman does not screen the runner taking his lead', (t) => {
  let checked = 0
  for (const { plays, park } of sample) {
    for (const play of plays) {
      const bases = play.pitch?.before.bases
      if (bases?.[0] == null || bases[1] != null || bases[2] != null || play.pitch.call === 'Pickoff') continue
      const runner = play.actors.find((a) => a.id === bases[0])
      const first = play.actors.find((a) => a.fielding && (a.id & 127) === 3)
      const { timing, events } = review(play)
      for (let time = playStart(play); time <= 0; time += 0.1) {
        const shot = shotAt('broadcast', time, timing, events, play)
        const inset = runnerInset(play, time, shot, park.base, 1280, 580)
        const lens = makeCamera(inset, inset.w / inset.h)
        const chest = (actor) => poseAt(actor.track, time).position.setZ(1.2).project(lens)
        const a = chest(first), b = chest(runner)
        // When the defender is in front, allow about a torso's width.
        if (a.z < b.z && Math.abs(a.y - b.y) < 0.75)
          assert.ok(Math.abs(a.x - b.x) > 0.12, 'first baseman blocks the lead at ' + time)
        checked++
      }
    }
  }
  assert.ok(checked > 0)
  t.diagnostic(checked + ' frames with a lone runner at first')
})

test('Action cam brings the batter closer and frames the plate and infield in every park (#1112)', () => {
  const wide = 1280 / 576
  const sides = new Set()
  const plateUmp = umpires()[0]
  for (const id of [...Array(30).keys(), undefined]) {
    const { plays, park } = exportReplay(1, null, id)
    const d = park.base / Math.SQRT2
    const backY = Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
    for (const play of plays) {
      const { timing, events } = review(play)
      const batter = play.actors.find((a) => a.id === play.batter)
      sides.add(Math.sign(batter.track[0][1][0]))
      const { legs } = umpirePose(play, plateUmp, 0, events, park.base, timing)
      for (const [aspect, minShare] of [[wide, 0.27], [16 / 9, 0.22], [390 / 682, 0.13], [844 / 279, 0.35]]) {
        const frame = framing(play, 0, shotAt('action', 0, timing, events, play), aspect, events, {
          base: park.base, park,
        })
        assert.ok(frame.position.y > backY + 1, 'camera stays in front of the backstop')
        const camera = makeCamera(frame, aspect)
        const check = (point, label) => {
          const p = point.project(camera)
          assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y)) < 0.98 && Math.abs(p.z) < 1,
            `${label} at ${p.toArray()} in ${park.name}, aspect ${aspect}`)
          return p
        }
        for (const { ankle } of legs) {
          const foot = check(ankle.clone().setZ(0), 'umpire foot')
          assert.ok(foot.y < -0.82, `too much grass behind umpire at ${foot.y}`)
        }
        for (const x of [-d, d]) {
          const bag = check(new Vector3(x, d, 0), 'corner bag')
          // With the last at-bat row the score reaches 174 px down this picture.
          if (aspect === wide && x < 0) assert.ok((1 - bag.y) * 288 > 174, 'third behind the score')
        }
        check(new Vector3(0, 2 * d, 0), 'second base')
        for (const role of [1, 4, 6]) {
          const actor = play.actors.find((a) => a.fielding && (a.id & 127) === role)
          const root = poseAt(actor.track, 0).position
          for (const z of [0, 2.2]) check(root.clone().setZ(z), `fielder ${role}`)
        }
        const root = poseAt(batter.track, 0).position
        const foot = check(root.clone().setZ(0), 'batter foot')
        const head = check(root.clone().setZ(1.85), 'batter head')
        // At 12 m this 1.85 m reference filled 23.6% on the wide screen,
        // 18.9% at 16:9, and 12.8% / 32% on the phone.
        const share = (head.y - foot.y) / 2
        assert.ok(share > minShare, `batter fills only ${(100 * share).toFixed(1)}% at aspect ${aspect}`)
      }
    }
  }
  assert.deepEqual(sides, new Set([-1, 1]))
})

test('Action cam glides from the pitch lens through contact even on an upright phone', () => {
  const { plays, park } = defaultReel
  let checked = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    for (const aspect of [1280 / 576, 390 / 682]) {
      const at = (t) => framing(play, t, shotAt('action', t, timing, events, play), aspect, events, { park })
      const start = at(timing.contact)
      const next = at(timing.contact + 1 / 60)
      assert.ok(start.position.distanceTo(next.position) < 0.05)
      assert.ok(Math.abs(start.fov - next.fov) < 0.1)
      assert.ok(makeCamera(start, aspect).quaternion.angleTo(makeCamera(next, aspect).quaternion) < 0.01)
      if (play.duration > timing.contact + 2) {
        assert.ok(at(timing.contact + 2).fov <= 62, 'the wider pitch lens carried into the play')
      }
      checked++
    }
  }
  assert.ok(checked > 0, 'need a batted ball')
})

test('Action cam starts slightly above behind catcher, glides smoothly, and zooms closer on fly catches than on hits', (t) => {
  const flyDistances = []
  const hitDistances = []
  const flyFovs = []
  const hitFovs = []
  let checked = 0

  for (const { plays, park } of sample) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      checked++

      // Start behind the catcher slightly above, with catcher, batter and pitcher visible.
      const start = framing(play, 0, shotAt('action', 0, timing, events, play), 16 / 9, events, {
        base: park.base,
        park,
      })
      assert.ok(start.position.y < -2.5 && start.position.z > 1.8)
      const cam0 = makeCamera(start, 16 / 9)
      for (const role of [1, 2]) {
        const actor = play.actors.find((a) => a.fielding && (a.id & 127) === role)
        if (!actor) continue
        const p = poseAt(actor.track, 0).position.setZ(1.0).project(cam0)
        assert.ok(Math.abs(p.x) < 0.95 && Math.abs(p.y) < 0.95 && Math.abs(p.z) < 1)
      }

      // Smooth camera travel after contact (no abrupt teleport jump between adjacent 60 Hz frames).
      let prevPos = null
      for (let time = timing.contact; time <= Math.min(play.duration, timing.contact + 2.5); time += 1 / 60) {
        const liveBall = fieldingAt(play, events, time, timing.contact)?.ball ?? ballAt(play.ball, time)
        const frame = framing(play, time, shotAt('action', time, timing, events, play), 16 / 9, events, {
          base: park.base,
          ball: liveBall,
          park,
        })
        if (prevPos) {
          const step = frame.position.distanceTo(prevPos)
          assert.ok(step < 1.8, `Action cam jumped ${step.toFixed(2)} m in 1/60 s at t=${time.toFixed(2)}`)
        }
        prevPos = frame.position.clone()
      }

      // Compare fly-ball catches (bases empty, no runner action elsewhere) vs outfield hits.
      const runnersOn = play.actors.some((a) => !a.fielding && a.id !== play.batter)
      const first = events[0]
      if (first?.caughtInAir && !runnersOn && Math.hypot(first.point.x, first.point.y) > 35) {
        const frame = framing(play, first.at - 0.15, shotAt('action', first.at - 0.15, timing, events, play), 16 / 9, events, {
          base: park.base,
          park,
        })
        const fielder = poseAt(first.actor.track, first.at - 0.15).position
        flyDistances.push(frame.position.distanceTo(fielder))
        flyFovs.push(frame.fov)
      }
      const isOutfieldHit =
        first &&
        !first.caughtInAir &&
        Math.hypot(first.point.x, first.point.y) > 48 &&
        /\b(?:single|double|triple)\b/i.test(play.summary || '')
      if (isOutfieldHit) {
        const frame = framing(play, first.at - 0.15, shotAt('action', first.at - 0.15, timing, events, play), 16 / 9, events, {
          base: park.base,
          park,
        })
        const fielder = poseAt(first.actor.track, first.at - 0.15).position
        hitDistances.push(frame.position.distanceTo(fielder))
        hitFovs.push(frame.fov)
      }
    }
  }

  assert.ok(checked > 0, 'need batted balls')
  assert.ok(flyDistances.length > 0, 'need isolated outfield fly-ball catches')
  assert.ok(hitDistances.length > 0, 'need outfield hits')
  const avg = (arr) => arr.reduce((a, b) => a + b, 0) / arr.length
  assert.ok(
    avg(flyDistances) < avg(hitDistances) - 6,
    `expected fly catch distance (${avg(flyDistances).toFixed(1)} m) noticeably closer than hit distance (${avg(hitDistances).toFixed(1)} m)`,
  )
  assert.ok(
    avg(flyFovs) < avg(hitFovs) - 4,
    `expected fly catch FOV (${avg(flyFovs).toFixed(1)} deg) tighter than hit FOV (${avg(hitFovs).toFixed(1)} deg)`,
  )
  t.diagnostic(
    `fly catch avg ${avg(flyDistances).toFixed(1)} m / ${avg(flyFovs).toFixed(1)}° vs hit avg ${avg(hitDistances).toFixed(1)} m / ${avg(hitFovs).toFixed(1)}°`,
  )
})

test('each change of sides shows a different camera, with the infield in the picture in every park', () => {
  const half = (n) => ({ duration: 4, pitch: { before: { inning: 1 + (n >> 1), top: n % 2 === 0 } } })
  const shots = Array.from({ length: 24 }, (_, n) => shotAt('broadcast', 5, null, [], half(n), {}))
  for (const [n, shot] of shots.entries()) {
    assert.equal(shot.mode, 'broadcast-change')
    if (n) assert.notEqual(shot.index, shots[n - 1].index)
  }
  assert.equal(new Set(shots.map((shot) => shot.index)).size, CHANGE_CAMERAS.length)
  // A camera the viewer picked stays.
  assert.equal(shotAt('stands-lf', 5, null, [], half(2), {}).mode, 'stands-lf')

  for (const id of [...Array(30).keys(), undefined]) {
    const { park, plays } = exportReplay(1, null, id)
    const d = park.base / Math.SQRT2
    for (const index of CHANGE_CAMERAS.keys()) {
      for (const aspect of [16 / 9, 4 / 3]) {
        const f = framing(plays[0], 0, { mode: 'broadcast-change', index }, aspect, [], { base: park.base, park })
        const cam = makeCamera(f, aspect)
        for (const [x, y] of [[0, 0], [d, d], [0, 2 * d], [-d, d]]) {
          const p = new Vector3(x, y, 1).project(cam)
          assert.ok(
            Math.abs(p.x) < 0.95 && Math.abs(p.y) < 0.95 && Math.abs(p.z) < 1,
            `park ${id} ${CHANGE_CAMERAS[index]} aspect ${aspect}: (${x}, ${y}) at ${p.x}, ${p.y}`,
          )
        }
      }
    }
  }
})

test('Action cam stays smooth across overlapping coach signs, solo fly/pop outs, and low line outs (#431)', (t) => {
  let multiSignPlays = 0
  let soloFlyOuts = 0
  let lineOuts = 0
  let worstPos = 0
  let worstAng = 0
  let worstFov = 0
  const pool = [...sample, wholeGame(1), wholeGame(2), wholeGame(3), wholeGame(4)]
  for (const { plays, park } of pool) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      const first = events[0]
      const runnersOn = play.actors.some((a) => !a.fielding && a.id !== play.batter)
      const isMultiSign = (play.homeDecisions?.length ?? 0) >= 2
      const isSoloFlyOut = !!(first?.caughtInAir && !runnersOn)
      let peakZ = 0
      for (const [at, p] of play.ball) {
        if (at >= timing.contact && p[2] > peakZ) peakZ = p[2]
      }
      const isLineOut = !!(first?.caughtInAir && peakZ <= 4.2)
      if (!isMultiSign && !isSoloFlyOut && !isLineOut) continue
      if (isMultiSign) multiSignPlays++
      if (isSoloFlyOut) soloFlyOuts++
      if (isLineOut) lineOuts++

      let prev = null
      const start = timing.contact + (isMultiSign ? 0 : 0.2)
      for (let time = start; time <= play.duration; time += 1 / 60) {
        const liveBall = fieldingAt(play, events, time, timing.contact)?.ball ?? ballAt(play.ball, time)
        const frame = framing(play, time, shotAt('action', time, timing, events, play), 16 / 9, events, {
          base: park.base,
          ball: liveBall,
          park,
        })
        const cam = makeCamera(frame, 16 / 9)
        if (prev && (isMultiSign || time >= timing.contact + 0.6 || isLineOut)) {
          const dPos = frame.position.distanceTo(prev.position)
          const dAng = (cam.quaternion.angleTo(prev.cam.quaternion) * 180) / Math.PI
          const dFov = Math.abs(frame.fov - prev.fov)
          worstPos = Math.max(worstPos, dPos)
          worstAng = Math.max(worstAng, dAng)
          worstFov = Math.max(worstFov, dFov)
          assert.ok(
            dPos < 2.2,
            `Action cam jumped ${dPos.toFixed(2)} m in 1/60 s on "${play.summary}" at t=${time.toFixed(2)}`,
          )
          assert.ok(
            dAng < 3.5,
            `Action cam whipped ${dAng.toFixed(2)} deg in 1/60 s on "${play.summary}" at t=${time.toFixed(2)}`,
          )
          if (isLineOut) {
            assert.ok(
              dFov < 3.0,
              `Action cam zoomed ${dFov.toFixed(2)} deg in 1/60 s on "${play.summary}" at t=${time.toFixed(2)}`,
            )
          }
        }
        prev = { position: frame.position.clone(), fov: frame.fov, cam }
      }
    }
  }
  assert.ok(multiSignPlays > 0, 'need plays with multiple coach signs')
  assert.ok(soloFlyOuts > 0, 'need solo fly outs / pop outs')
  assert.ok(lineOuts > 0, 'need low line outs')
  t.diagnostic(
    `${multiSignPlays} multi-sign, ${soloFlyOuts} solo fly/pop outs, ${lineOuts} line outs; worst dPos=${worstPos.toFixed(2)} m, dAng=${worstAng.toFixed(2)}°, dFov=${worstFov.toFixed(2)}°`,
  )
})

test('Stands sub-cameras sit in fixed lower-bowl seats across all 31 parks and frame the game cleanly', (t) => {
  const modes = ['stands-lf', 'stands-home', 'stands-rf']
  let parksChecked = 0
  for (const id of [...Array(30).keys(), undefined]) {
    const { park, plays } = exportReplay(1, null, id)
    const play = plays[0]
    const { timing, events } = review(play)
    parksChecked++
    for (const mode of modes) {
      const f0 = framing(play, 0, shotAt(mode, 0, timing, events, play), 16 / 9, events, {
        base: park.base,
        park,
      })
      const f1 = framing(play, play.duration * 0.6, shotAt(mode, play.duration * 0.6, timing, events, play), 16 / 9, events, {
        base: park.base,
        park,
      })
      // Spectator stays seated at a fixed seat position and natural fixed FOV.
      assert.deepEqual(f0.position, f1.position)
      assert.equal(f0.fov, f1.fov)
      assert.ok(f0.position.z >= 6.5 && f0.position.z <= 9.5)
      if (mode === 'stands-lf') assert.ok(f0.position.x < -30)
      if (mode === 'stands-rf') assert.ok(f0.position.x > 30)
      const backY = Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
      if (mode === 'stands-home') assert.ok(Math.abs(f0.position.x) < 1 && f0.position.y < backY - 3)

      // During the pitch, pitcher, batter and catcher are all visible in frame.
      for (const aspect of [16 / 9, 4 / 3]) {
        const cam = makeCamera(
          framing(play, 0, { mode }, aspect, events, { base: park.base, park }),
          aspect,
        )
        for (const role of [1, 2]) {
          const actor = play.actors.find((a) => a.fielding && (a.id & 127) === role)
          const p = poseAt(actor.track, 0).position.setZ(1.0).project(cam)
          assert.ok(
            Math.abs(p.x) < 0.96 && Math.abs(p.y) < 0.96 && Math.abs(p.z) < 1,
            `park ${park.id} ${mode} aspect ${aspect} clipped role ${role}`,
          )
        }
      }
    }
  }
  assert.equal(parksChecked, 31)
  t.diagnostic(`verified all 3 stands seats across ${parksChecked} parks`)
})

test('Birds-eye view is static, covers the entire field and partial CF bleachers across all 31 parks', (t) => {
  let parksChecked = 0
  for (const id of [...Array(30).keys(), undefined]) {
    const { park, plays } = exportReplay(1, null, id)
    const play = plays[0]
    const { timing, events } = review(play)
    const f0 = framing(play, 0, shotAt('birds-eye', 0, timing, events, play), 16 / 9, events, {
      base: park.base,
      park,
    })
    const f1 = framing(play, play.duration, shotAt('birds-eye', play.duration, timing, events, play), 16 / 9, events, {
      base: park.base,
      park,
    })
    assert.deepEqual(f0, f1)
    const pitch = pitchDegrees(f0)
    assert.ok(pitch < -25 && pitch > -36, `expected Birds-eye pitch between -36 and -25 deg, got ${pitch.toFixed(1)}`)

    for (const aspect of [16 / 9, 4 / 3]) {
      const frame = framing(play, 0, { mode: 'birds-eye' }, aspect, events, { base: park.base, park })
      const cam = makeCamera(frame, aspect)
      // Catcher, all fielders, LF/RF foul poles, and CF wall + partial CF bleachers stay in view.
      for (const actor of play.actors) {
        const p = poseAt(actor.track, 0).position.setZ(1.0).project(cam)
        assert.ok(Math.abs(p.x) < 0.97 && Math.abs(p.y) < 0.97 && Math.abs(p.z) < 1)
      }
      const lf = park.fence[0]
      const rf = park.fence.at(-1)
      const cfY = Math.max(...park.fence.map(([, y]) => y))
      for (const pt of [
        new Vector3(lf[0], lf[1], 0),
        new Vector3(rf[0], rf[1], 0),
        new Vector3(0, cfY, 3),
        new Vector3(0, cfY + 10, 5), // partial centerfield bleachers behind CF wall
      ]) {
        const p = pt.project(cam)
        assert.ok(
          Math.abs(p.x) < 0.99 && Math.abs(p.y) < 0.99 && Math.abs(p.z) < 1,
          `park ${park.id} aspect ${aspect} clipped landmark ${pt.toArray()} -> ${p.toArray()}`,
        )
      }
    }
    parksChecked++
  }
  assert.equal(parksChecked, 31)
  t.diagnostic(`verified static Birds-eye framing across ${parksChecked} parks`)
})

function popupMaxSpanDeg(play, events, park) {
  const first = events[0]
  const contact = play.pitch?.contact ?? play.ball.find((k, i) => i > 0 && k[0] === play.ball[i - 1][0])?.[0]
  if (!first?.caughtInAir || contact == null) return 0
  const backY = park?.foulWalls?.length
    ? Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
    : -18.288
  const camY = backY - 9.0
  const camZ = 19.8
  let maxSpan = 0
  for (let t = contact + 0.25; t < first.at; t += 0.1) {
    const b = ballAt(play.ball, t)
    if (b.z < 10) continue
    const f = poseAt(first.actor.track, t).position
    const bHoriz = Math.max(1, Math.hypot(b.x, b.y - camY))
    const fHoriz = Math.max(1, Math.hypot(f.x, f.y - camY))
    const span = ((Math.atan2(b.z - camZ, bHoriz) - Math.atan2(-camZ, fHoriz)) * 180) / Math.PI
    if (span > maxSpan) maxSpan = span
  }
  return maxSpan
}

// The ball and an outfielder can be more than 40° apart. Allow room
// around that measured span only on these very high outfield pops.
function highLensLimit(play, events, park) {
  if ((events[0]?.actor.id & 127) >= 7) {
    const span = popupMaxSpanDeg(play, events, park)
    if (span > 32) return span / 0.7
  }
  return HIGH_FOV.max
}

test('Broadcast keeps high flies above the press box below the top edge', () => {
  let checked = 0
  let popupsSkipped = 0
  for (const { plays, park } of [...sample, wholeGame(1), wholeGame(2)]) for (const play of plays) {
    const { timing, events } = review(play)
    // Infield popups stay on the caller (#569). Keep checking the outfield.
    if ((events[0]?.actor.id & 127) < 7 && popupMaxSpanDeg(play, events, park) > 32) {
      popupsSkipped++
      continue
    }
    for (const [t, xyz] of play.ball) {
      if (xyz[2] <= 20) continue
      const shot = shotAt('broadcast', t, timing, events, play)
      if (shot.mode !== 'broadcast-high') continue
      // A foul that goes back over the press box is out of its sight.
      const mount = framing(play, timing.contact, shot, 2, events, { base: park.base, park }).position
      if (looseFoul(play, events) && ballAt(play.ball, t).y < mount.y + PRESS_BOX_M) break
      const frame = framing(play, t, shot, 2, events, { base: park.base, park })
      const projected = new Vector3(...xyz).project(makeCamera(frame, 2))
      assert.ok(projected.y < .95, String(projected.y))
      checked++
    }
  }
  assert.ok(checked > 0)
  assert.ok(popupsSkipped > 0)
})

test('Broadcast focuses on the calling fielder during high fair and foul pop flies (#569)', (ctx) => {
  let fairPopups = 0
  let foulPopups = 0
  let frames = 0
  const pool = [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]
  for (const { plays, park } of pool) {
    for (const play of plays) {
      const { timing, events } = review(play)
      const first = events[0]
      if (!timing || !first?.caughtInAir) continue
      if (popupMaxSpanDeg(play, events, park) <= 32) continue
      const maxLens = highLensLimit(play, events, park)
      if (play.pitch?.fair === false) foulPopups++
      else fairPopups++

      for (const aspect of [16 / 9, 4 / 3]) {
        let prev = null
        let midFrame = null
        const midTime = (timing.contact + 1.05 + first.at) / 2
        for (let t = timing.contact + 0.25; t <= first.at; t += 1 / 60) {
          const shot = shotAt('broadcast', t, timing, events, play)
          assert.equal(shot.mode, 'broadcast-high', `unexpected cut ${shot.mode} on "${play.summary}"`)
          const frame = framing(play, t, shot, aspect, events, { base: park.base, park })
          assert.ok(frame.fov <= maxLens + 1e-9, `fov ${frame.fov.toFixed(1)} exceeded max`)
          const cam = makeCamera(frame, aspect)
          if (t >= timing.contact + 1.05) {
            if ((first.actor.id & 127) >= 7) {
              const ball = ballAt(play.ball, t).project(cam)
              assert.ok(Math.max(Math.abs(ball.x), Math.abs(ball.y)) < 0.95, 'lost high outfield popup')
            } else {
              assert.ok(pitchDegrees(frame) < 0, 'tilted up on an infield popup')
            }
            const pos = poseAt(first.actor.track, t).position
            const feet = pos.clone().setZ(0).project(cam)
            const head = pos.clone().setZ(1.85).project(cam)
            assert.ok(
              Math.abs(feet.x) < 0.85 && Math.abs(feet.y) < 0.75 && Math.abs(head.y) < 0.75,
              `caller out of frame on "${play.summary}" (aspect ${aspect.toFixed(2)}, t=${t.toFixed(2)}): feet=${feet.toArray()}, head=${head.toArray()}`,
            )
            if (midFrame === null && t >= midTime) midFrame = { t, frame }
            frames++
          }
          if (prev) {
            assert.ok(
              prev.quaternion.angleTo(cam.quaternion) < 0.035,
              `abrupt pan on "${play.summary}" at t=${t.toFixed(2)}`,
            )
            assert.ok(
              Math.abs(prev.fov - cam.fov) < 1.5,
              `abrupt zoom on "${play.summary}" at t=${t.toFixed(2)}`,
            )
          }
          prev = cam
        }
        const catchFrame = framing(play, first.at, shotAt('broadcast', first.at, timing, events, play), aspect, events, {
          base: park.base,
          park,
        })
        const catchCam = makeCamera(catchFrame, aspect)
        const catchBall = ballAt(play.ball, first.at).project(catchCam)
        assert.ok(
          Math.abs(catchBall.x) < 0.9 && Math.abs(catchBall.y) < 0.9,
          `ball missing at catch on "${play.summary}": ${catchBall.toArray()}`,
        )
        if (midFrame) {
          const rewound = framing(
            play,
            midFrame.t,
            shotAt('broadcast', midFrame.t, timing, events, play),
            aspect,
            events,
            { base: park.base, park },
          )
          assert.deepEqual(rewound, midFrame.frame, 'seeking back returned different pop-fly frame')
        }
      }
    }
  }
  assert.ok(fairPopups > 0, 'need fair high pop flies')
  assert.ok(foulPopups > 0, 'need foul high pop flies')
  assert.ok(frames > 0, 'need high pop-fly frames')
  ctx.diagnostic(`${fairPopups} fair and ${foulPopups} foul high pop flies, ${frames} frames checked`)
})

test('Broadcast tightens on routine infield pickups but keeps the play in view (#931)', t => {
  for (const aspect of [390 / 660, 844 / 280, 16 / 9]) {
    const lenses = []
    for (const { plays, park } of sample) for (const play of plays) {
      const { timing, events } = review(play)
      const [first] = events
      if (!timing || !first || first.caughtInAir || (first.actor.id & 127) > 6) continue
      if (play.actors.some(a => !a.fielding && a.id !== play.batter)) continue
      // A grounder with time to close in, away from either foul line.
      if (first.at < timing.contact + 1.6 || Math.abs(first.point.x) > 0.6 * first.point.y) continue
      const shot = shotAt('broadcast', first.at, timing, events, play)
      if (shot.mode !== 'broadcast-high') continue
      const frame = framing(play, first.at, shot, aspect, events, { park, base: park.base })
      const cam = makeCamera(frame, aspect)
      const feet = poseAt(first.actor.track, first.at).position
      for (const point of [feet, feet.clone().setZ(2.1), ballAt(play.ball, first.at)]) {
        const p = point.project(cam)
        assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y), Math.abs(p.z)) < 1)
      }
      lenses.push(frame.fov)
    }
    assert.ok(lenses.length, 'need unopposed infield pickups')
    const mean = lenses.reduce((sum, v) => sum + v, 0) / lenses.length
    t.diagnostic(`${lenses.length} pickups at aspect ${aspect.toFixed(2)}, mean lens ${mean.toFixed(1)}°`)
    assert.ok(mean < (aspect < 1 ? 39 : 20))
  }
})

function outfieldGames() {
  return [1, 2, 3].map(exhibition)
}

// Project the same standing height so the fielder's crouch, leap and model
// proportions don't count as a change in camera magnification.
function heightShare(camera, actor, at) {
  const feet = poseAt(actor.track, at).position.setZ(0)
  const top = feet.clone().setZ(1.85)
  return (top.project(camera).y - feet.project(camera).y) / 2
}

const screens = [16 / 9, 844 / 280, 390 / 660]

test('Broadcast matches outfield catches and pickups to infield grounders (#1086)', ctx => {
  const median = values => {
    values.sort((a, b) => a - b)
    const mid = Math.floor(values.length / 2)
    return values.length % 2 ? values[mid] : (values[mid - 1] + values[mid]) / 2
  }
  const games = outfieldGames()
  for (const aspect of screens) {
    const grounders = []
    const groups = new Map()
    for (const { plays, park } of games) for (const play of plays) {
      const { timing, events } = review(play)
      const [first] = events
      if (!timing || !first) continue
      const position = first.actor.id & 127
      const shot = shotAt('broadcast', first.at, timing, events, play)
      if (shot.mode !== 'broadcast-high') continue
      const cam = makeCamera(framing(play, first.at, shot, aspect, events, { park }), aspect)
      const height = heightShare(cam, first.actor, first.at)
      if (position < 7) {
        // Same routine grounders as #931.
        if (!first.caughtInAir && first.at >= timing.contact + 1.6 &&
            Math.abs(first.point.x) <= 0.6 * first.point.y &&
            !play.actors.some(a => !a.fielding && a.id !== play.batter)) grounders.push(height)
        continue
      }
      for (const group of [position, first.caughtInAir ? 'catch' : 'pickup']) {
        if (!groups.has(group)) groups.set(group, [])
        groups.get(group).push(height)
      }
    }
    assert.ok(grounders.length)
    const target = median(grounders)
    for (const group of [7, 8, 9, 'catch', 'pickup']) {
      const values = groups.get(group)
      assert.ok(values?.length, 'need ' + group)
      const ratio = median(values) / target
      ctx.diagnostic(`${aspect.toFixed(2)} · ${group} · ${values.length} plays, ${ratio.toFixed(2)} of infield height`)
      assert.ok(ratio > 0.82 && ratio < 1.18)
    }
  }
})

test('Broadcast keeps the ball inside the picture from High Home through the outfield return (#1086)', ctx => {
  let frames = 0, high = 0, returns = 0, arrivals = 0
  for (const { plays, park } of outfieldGames()) for (const play of plays) {
    const { timing, events } = review(play)
    const [first, receiver] = events
    if (!timing || !first || (first.actor.id & 127) < 7) continue
    for (const aspect of screens) {
      const frame = t => framing(play, t, shotAt('broadcast', t, timing, events, play), aspect, events, { park })
      const pickup = frame(first.at)
      for (let t = timing.contact + 0.22; t <= play.duration; t += 1 / 30) {
        if (shotAt('broadcast', t, timing, events, play).mode !== 'broadcast-high') continue
        const current = frame(t)
        assert.deepEqual(current.position, pickup.position)
        const ball = ballAt(play.ball, t)
        if (ball.z > 15) high++
        const camera = makeCamera(current, aspect)
        if (first.throwAt != null && t > first.throwAt) {
          returns++
          if (receiver && t > receiver.at - 0.4 && t <= receiver.at) {
            const p = poseAt(receiver.actor.track, t).position.setZ(1).project(camera)
            assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y)) < 0.97, 'return arrived off screen')
            arrivals++
          }
        }
        const { x, y, z } = ball.project(camera)
        assert.ok(Math.max(Math.abs(x), Math.abs(y)) < 0.95 && Math.abs(z) < 1,
          `lost ball at ${t} on ${play.summary} (${aspect})`)
        frames++
      }
      assert.deepEqual(frame(first.at), pickup, 'rewinding changed the catch')
    }
  }
  assert.ok(high && returns && arrivals)
  ctx.diagnostic(`${frames} frames, ${high} high, ${returns} after release`)
})

test('Broadcast holds both outfielders on a rolling ball, closes on the pickup and follows the return', (ctx) => {
  let chases = 0, tight = 0, throws = 0, frames = 0
  for (const { plays, park } of sample) for (const play of plays) {
    const { timing, events } = review(play)
    const [pickup, receiver] = events
    if (!timing || !pickup || pickup.caughtInAir || (pickup.actor.id & 127) < 7) continue
    const roll = play.ball.find(([t, p]) => t > timing.contact && t < pickup.at && p[2] < 0.18)
    if (!roll) continue
    const nearby = play.actors.filter((a) => {
      if (!a.fielding || a === pickup.actor || (a.id & 127) < 7) return false
      const gap = (t) => poseAt(a.track, t).position.distanceTo(pickup.point)
      return gap(pickup.at) < Math.min(27, gap(timing.contact))
    })
    if (!nearby.length) continue
    const aspect = 16 / 9
    const frameAt = (t) => framing(play, t, shotAt('broadcast', t, timing, events, play), aspect, events, { park })
    // With men on base the lens stays open for the lead runner instead (#216).
    if (!play.actors.some((a) => !a.fielding && a.id !== play.batter)) {
      assert.ok(frameAt(pickup.at).fov < frameAt(pickup.at - 1.45).fov, 'should tighten on the pickup')
      tight++
    }
    chases++
    const end = pickup.throwAt != null && receiver ? receiver.at : pickup.at
    if (end > pickup.at) throws++
    let previous
    for (let t = Math.max(roll[0], timing.contact + 1.15); t <= end; t += 1 / 60) {
      if (shotAt('broadcast', t, timing, events, play).mode !== 'broadcast-high') break
      const lens = makeCamera(frameAt(t), aspect)
      const check = (point) => {
        const { x, y } = point.project(lens)
        assert.ok(Math.max(Math.abs(x), Math.abs(y)) < 0.95, `off screen at ${t} on ${play.summary}`)
      }
      check(ballAt(play.ball, t))
      if (t <= pickup.at) for (const actor of [pickup.actor, ...nearby]) {
        const feet = poseAt(actor.track, t).position
        check(feet.clone())
        check(feet.setZ(2))
      }
      if (previous) {
        assert.ok(previous.quaternion.angleTo(lens.quaternion) < 0.012, 'abrupt pan')
        assert.ok(Math.abs(previous.fov - lens.fov) < 1, 'abrupt zoom')
      }
      previous = lens
      frames++
    }
  }
  assert.ok(chases && tight && throws && frames)
  ctx.diagnostic(`${chases} chases (${tight} with the bases empty), ${throws} returns, ${frames} frames at 60 Hz`)
})

test('moving cameras hold the recorded end of a home run, then follow the batter home', async (ctx) => {
  const overTheWall = (play) => /\bhome run\b/i.test(play.summary) && !/inside-the-park/i.test(play.summary)
  const { plays, park } = (await gamesUntil([1], [(game) => game.plays.some(overTheWall)])).find((game) => game.plays.some(overTheWall))
  let homers = 0, frames = 0
  for (const play of plays) {
    if (!overTheWall(play)) continue
    const hitter = play.actors.find((a) => a.id === play.batter)
    // Also exercise the old recording shape which ends in the air at the wall.
    const wall = play.ball.findLastIndex(([, p]) => p[2] > 3)
    const tracks = [play.ball]
    if (wall > 0) tracks.push(play.ball.slice(0, wall + 1))
    for (const ball of tracks) {
      const replay = { ...play, ball }
      const { timing, events } = review(replay)
      const end = ball.at(-1)[0]
      for (const view of ['broadcast', 'action']) {
        const aspect = 16 / 9
        const frameAt = (t) => framing(replay, t, shotAt(view, t, timing, events, replay), aspect, events, { park })
        const hold = frameAt(end)
        for (let t = timing.contact + 0.25; t < end; t += 1 / 30) {
          const p = ballAt(ball, t).project(makeCamera(frameAt(t), aspect))
          assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y)) < 1, `${view} lost flight at ${t}`)
        }
        // The camera settles over the landing instead of stopping dead, then
        // holds nearly still until the trot.
        const steady = view === 'broadcast' ? { turn: 0.6, move: 0 } : { turn: 1.8, move: 4 }
        const direction = (f) => f.target.clone().sub(f.position)
        for (const dt of [0.5, 1, 2, 2.2]) {
          const frame = frameAt(end + dt)
          const turned = (direction(frame).angleTo(direction(hold)) * 180) / Math.PI
          assert.ok(turned <= steady.turn, `${view} drifted ${turned.toFixed(2)} deg after the landing`)
          assert.ok(frame.position.distanceTo(hold.position) <= steady.move)
        }
        assert.notDeepEqual(frameAt(end + 3), hold)
        for (let t = end + 3.7; t <= play.duration; t += 1 / 30) {
          const lens = makeCamera(frameAt(t), aspect)
          const p = poseAt(hitter.track, t).position.setZ(1).project(lens)
          assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y)) < 0.45, `${view} lost trot at ${t}`)
          frames++
        }
        assert.deepEqual(frameAt(end), hold, 'rewind to landing')
      }
    }
    homers++
  }
  assert.ok(homers && frames)
  ctx.diagnostic(`${homers} home runs, ${frames} trot frames including shortened tracks`)
})

// Nathan, 2026-12-16 (#216) and 2026-12-23 (#718).
test('moving cameras turn to the lead runner on a hit to the outfield and show each man cross the plate', (ctx) => {
  const games = [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]
  const seen = {}
  for (const view of ['broadcast', 'action']) {
    let hits = 0, moving = 0, runner = 0, live = 0, ball = 0, scored = 0, crossed = 0
    for (const { plays, park } of games) for (const [n, recorded] of plays.entries()) {
      const play = stagedPlay(recorded, park, plays[n + 1])
      const { timing, events } = review(play)
      const pickup = events[0]
      const men = play.actors.filter((a) => !a.fielding && a.id !== play.batter)
      if (!timing || !pickup || !men.length) continue
      const route = (a) => a.recorded ?? a.track
      const plate = (a) => route(a).find(([t, [x, y]]) => t > (pickup.caughtInAir ? pickup.at : timing.contact) && Math.hypot(x, y) < 0.9)?.[0]
      const inside = (t, point) => {
        const shot = shotAt(view, t, timing, events, play)
        const p = point.project(makeCamera(framing(play, t, shot, 16 / 9, events, { base: park.base, park }), 16 / 9))
        return p.z < 1 && Math.max(Math.abs(p.x), Math.abs(p.y)) < 0.97
      }
      for (const man of men) {
        const at = plate(man)
        if (at == null) continue
        // With two out he runs on contact. The catch ends that run, and he does not score.
        if (pickup.caughtInAir && poseAt(route(man), pickup.at).position.length() < park.base / 2) continue
        // A tag or an out at another base has the picture first.
        if (shotAt(view, at, timing, events, play).mode === 'broadcast-base') continue
        scored++
        const feet = () => poseAt(route(man), at).position.setZ(0)
        // While the ball is still far from the outfielder, the picture stays on it. From the belt up is enough.
        const low = at < pickup.at - 1.5 ? 1 : 0
        if (inside(at, feet().setZ(low)) && inside(at, feet().setZ(1.9))) crossed++
      }
      if (pickup.caughtInAir || (pickup.actor.id & 127) < 7) continue
      hits++
      for (let t = pickup.at; t < Math.min(events.at(-1).at, play.duration); t += 0.1) {
        if (shotAt(view, t, timing, events, play).mode === 'broadcast-base') continue
        live++
        if (inside(t, ballAt(play.ball, t))) ball++
        const place = (a, dt = 0) => poseAt(route(a), t + dt).position
        const lead = men.filter((a) => !(plate(a) < t) && place(a, -0.1).distanceTo(place(a, 0.1)) > 0.8)
          .sort((a, b) => a.track[0][1][0] - b.track[0][1][0])[0]
        if (!lead) continue
        moving++
        if (inside(t, place(lead).setZ(1))) runner++
      }
    }
    assert.ok(hits > 10 && scored > 5 && moving > 100, `need hits with men on base (${hits}, ${scored} scored)`)
    // A drive to the wall can still be high in the air as the first of three men comes in.
    assert.ok(crossed / scored > 0.97, `${view} shows ${crossed} of ${scored} men cross the plate`)
    assert.ok(ball / live > 0.98, `${view} holds the ball ${ball}/${live}`)
    assert.ok(runner / moving > 0.9, `${view} holds the lead runner ${runner}/${moving}`)
    seen[view] = `${hits} hits, ${crossed}/${scored} at the plate, runner ${runner}/${moving}, ball ${ball}/${live}`
  }
  ctx.diagnostic(JSON.stringify(seen))
})

const inFrame = (view, play, park, timing, events, aspect) => (t, point) => {
  const shot = shotAt(view, t, timing, events, play)
  const p = point.clone().project(makeCamera(framing(play, t, shot, aspect, events, { base: park.base, park }), aspect))
  return p.z < 1 && Math.max(Math.abs(p.x), Math.abs(p.y)) < 0.97
}

test('moving cameras pull back to the batter as an outfielder throws the ball in (#218)', (ctx) => {
  const seen = {}
  for (const view of ['broadcast', 'action']) {
    let throws = 0, frames = 0, batter = 0, ball = 0, close = 0
    for (const { plays, park } of [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]) for (const [n, recorded] of plays.entries()) {
      const play = stagedPlay(recorded, park, plays[n + 1])
      const { timing, events } = review(play)
      const [pickup, next] = events
      const hitter = play.actors.find((a) => a.id === play.batter)
      if (!timing || !next || pickup.throwAt == null || pickup.caughtInAir || (pickup.actor.id & 127) < 7) continue
      if (play.actors.some((a) => !a.fielding && a !== hitter)) continue
      const place = (t) => poseAt(hitter.recorded ?? hitter.track, t).position
      const inside = inFrame(view, play, park, timing, events, 16 / 9)
      const lens = (t) => framing(play, t, shotAt(view, t, timing, events, play), 16 / 9, events, { base: park.base, park }).fov
      if (lens(pickup.at) <= HIGH_FOV.contact) close++
      throws++
      for (let t = pickup.throwAt + 0.5; t < next.at; t += 0.1) {
        if (shotAt(view, t, timing, events, play).mode === 'broadcast-base') break
        if (place(t - 0.1).distanceTo(place(t + 0.1)) < 0.4) continue
        frames++
        if (inside(t, place(t).setZ(1))) batter++
        if (inside(t, ballAt(play.ball, t))) ball++
      }
    }
    assert.ok(throws > 10 && frames > 50, `need throws from the outfield with the bases empty (${throws}, ${frames} frames)`)
    // It opens for the throw, not before the outfielder has the ball.
    if (view === 'broadcast') assert.ok(close / throws > 0.9, `the lens is close at the pickup on ${close} of ${throws}`)
    assert.ok(batter / frames > 0.95, `${view} shows the batter ${batter}/${frames}`)
    assert.ok(ball / frames > 0.98, `${view} holds the ball ${ball}/${frames}`)
    seen[view] = `${throws} throws, batter ${batter}/${frames}, ball ${ball}/${frames}`
  }
  ctx.diagnostic(JSON.stringify(seen))
})

test('Broadcast on an upright phone turns far enough for a fly to the corner (#218)', (ctx) => {
  assert.equal(cornerLimit(16 / 9), PAN_LIMIT)
  assert.equal(cornerLimit(2.2), PAN_LIMIT)
  assert.ok(cornerLimit(0.6) > PAN_LIMIT && cornerLimit(0.46) < (30 * Math.PI) / 180)
  let corners = 0, frames = 0, ball = 0
  for (const { plays, park } of [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]) for (const play of plays) {
    const { timing, events } = review(play)
    const first = events[0]
    if (!timing || !first || (first.actor.id & 127) < 7) continue
    if (Math.abs(Math.atan2(first.point.x, first.point.y)) < 0.5) continue
    corners++
    const inside = inFrame('broadcast', play, park, timing, events, 0.6)
    for (let t = first.at - 1; t <= first.at; t += 0.1) {
      frames++
      if (inside(t, ballAt(play.ball, t))) ball++
    }
  }
  assert.ok(corners > 10, `need balls hit toward the corners (${corners})`)
  assert.ok(ball / frames > 0.87, `ball in the picture ${ball}/${frames}`)
  ctx.diagnostic(`${corners} balls toward the corners, ball in the picture ${ball}/${frames}`)
})

// The game has few of these, so take ordinary throws and let the ball go on past everyone.
test('moving cameras follow a throw that gets away, past first base or behind the catcher (#218)', (ctx) => {
  let past = 0
  for (const { plays, park } of sample) for (const recorded of plays) {
    const timing = review(recorded).timing
    const thrower = recorded.catches?.[0]
    if (!timing || thrower?.throwAt == null || thrower.caughtInAir || past >= 40) continue
    const from = ballAt(recorded.ball, thrower.throwAt).toArray()
    for (const to of [[24, 6], [19, -6], [2, -14]]) {
      const end = [...to, 0.04]
      const speed = end.map((x, k) => (x - from[k]) / 1.6)
      const play = {
        ...recorded, catches: [thrower], pivotSlide: null, homeDecisions: [],
        ball: [...recorded.ball.filter(([t]) => t < thrower.throwAt), [thrower.throwAt, from, speed],
          [thrower.throwAt + 3, end, [0, 0, 0]], [thrower.throwAt + 5, end, [0, 0, 0]]],
        duration: thrower.throwAt + 5,
      }
      const { events } = review(play)
      assert.ok(events.length === 1 && events[0].throwAt != null)
      past++
      // A narrow window keeps the lead runner before the ball on a throw from the outfield.
      const shapes = (events[0].actor.id & 127) < 7 ? [16 / 9, 0.6] : [16 / 9]
      for (const view of ['broadcast', 'action']) for (const aspect of shapes) {
        const inside = inFrame(view, play, park, timing, events, aspect)
        for (let t = thrower.throwAt; t <= play.duration; t += 0.2)
          assert.ok(inside(t, ballAt(play.ball, t)), `${view} ${aspect.toFixed(2)} lost the ball to ${to} ${(t - thrower.throwAt).toFixed(1)} s after the throw`)
      }
    }
  }
  assert.ok(past > 10, 'need throws')
  ctx.diagnostic(`${past} throws past everyone`)
})

// Pan and tilt rates (deg/s) of consecutive 60 Hz frames in one unbroken shot.
function shotRuns(view, play, park, aspect = 16 / 9) {
  const { timing, events } = review(play)
  const runs = []
  let run = null
  for (let t = timing.contact + 0.25; t <= play.duration; t += 1 / 60) {
    const shot = shotAt(view, t, timing, events, play)
    if (shot.mode !== 'broadcast-high' && shot.mode !== 'action') { run = null; continue }
    if (!run) runs.push((run = []))
    const frame = framing(play, t, shot, aspect, events, { base: park.base, park })
    const d = frame.target.clone().sub(frame.position)
    const deg = 180 / Math.PI
    run.push({ t, frame, yaw: Math.atan2(d.x, d.y) * deg, tilt: Math.atan2(d.z, Math.hypot(d.x, d.y)) * deg })
  }
  return { runs, timing, events }
}

test('moving cameras change speed gently on every batted ball, infield to outfield and back', (ctx) => {
  // Before the planned moves these reached 27,632 and 14,261 deg/s^2: a kick
  // each time the play passed from one fielder to the next.
  const limits = { broadcast: { turn: 260, zoom: 60 }, action: { turn: 1300, zoom: 90 } }
  let returns = 0
  for (const [view, limit] of Object.entries(limits)) {
    let worstTurn = 0, worstZoom = 0
    for (const { plays, park } of sample) for (const play of plays) {
      if (!review(play).timing) continue
      const { runs, events } = shotRuns(view, play, park)
      if ((events[0]?.actor.id & 127) >= 7 && events[0].throwAt != null && events[1]) returns++
      for (const run of runs) for (let i = 2; i < run.length; i++) {
        const [a, b, c] = [run[i - 2], run[i - 1], run[i]]
        const turn = Math.hypot(c.yaw - 2 * b.yaw + a.yaw, c.tilt - 2 * b.tilt + a.tilt) * 3600
        const zoom = Math.abs(c.frame.fov - b.frame.fov) * 60
        const where = `on "${play.summary}" at ${c.t.toFixed(2)}`
        assert.ok(turn < limit.turn, `${view} jolted ${turn.toFixed(0)} deg/s^2 ${where}`)
        assert.ok(zoom < limit.zoom, `${view} zoomed ${zoom.toFixed(0)} deg/s ${where}`)
        worstTurn = Math.max(worstTurn, turn)
        worstZoom = Math.max(worstZoom, zoom)
      }
    }
    ctx.diagnostic(`${view}: worst ${worstTurn.toFixed(0)} deg/s^2, zoom ${worstZoom.toFixed(0)} deg/s`)
  }
  assert.ok(returns > 0, 'need outfield plays with a throw back in')
})

test('Broadcast pans one way with a throw and never swings back', (ctx) => {
  let throws = 0
  for (const { plays, park } of sample) for (const play of plays) {
    if (!review(play).timing) continue
    const { runs, events } = shotRuns('broadcast', play, park)
    for (const [i, event] of events.entries()) {
      const next = events[i + 1]
      if (event.throwAt == null || !next) continue
      for (const run of runs) {
        const flight = run.filter(({ t }) => t >= event.throwAt && t <= next.at)
        if (flight.length < 10) continue
        const way = Math.sign(flight.at(-1).yaw - flight[0].yaw)
        let far = flight[0].yaw
        for (const { t, yaw } of flight) {
          if ((yaw - far) * way > 0) far = yaw
          assert.ok((far - yaw) * way < 1.5, `swung back ${((far - yaw) * way).toFixed(1)} deg on "${play.summary}" at ${t.toFixed(2)}`)
        }
        throws++
      }
    }
  }
  assert.ok(throws > 0, 'need throws covered from High Home')
  ctx.diagnostic(`${throws} throws`)
})

test('moving cameras hold a fielder who calls for the ball until he catches it', (ctx) => {
  let calls = 0
  for (const view of ['broadcast', 'action']) for (const { plays, park } of sample) for (const play of plays) {
    const { timing, events } = review(play)
    const first = events[0]
    const callAt = timing && flyCallAt(first, timing.contact)
    if (callAt == null) continue
    for (let t = callAt; t <= first.at; t += 1 / 30) {
      const shot = shotAt(view, t, timing, events, play)
      if (shot.mode === 'broadcast-base') continue
      const lens = makeCamera(framing(play, t, shot, 16 / 9, events, { base: park.base, park }), 16 / 9)
      const { x, y } = poseAt(first.actor.track, t).position.setZ(1).project(lens)
      assert.ok(Math.max(Math.abs(x), Math.abs(y)) < 0.95, `${view} lost the caller on "${play.summary}" at ${t.toFixed(2)}`)
    }
    calls++
  }
  assert.ok(calls > 0, 'need fly balls a fielder calls for')
  ctx.diagnostic(`${calls} called balls`)
})

test('Broadcast keeps one camera side for the whole of each shot at a base', (t) => {
  let shots = 0
  let crossings = 0
  for (const { plays, park } of [...sample, wholeGame(1), wholeGame(2), wholeGame(3)]) {
    for (const [n, recorded] of plays.entries()) {
      // Prepare the play as the viewer does: a slide into second it adds here
      // hands the shot to the double-play camera.
      const play = finishScorers(finishRunners(recorded, park.base), park, plays[n + 1])
      const { timing, events } = review(play)
      if (!timing && !events.length) continue
      const seen = new Map()
      for (let at = timing?.contact ?? 0; at <= play.duration; at += 1 / 60) {
        const shot = shotAt('broadcast', at, timing, events, play)
        const event = shot.mode === 'broadcast-base' ? events[shot.index] : null
        if (!event) continue
        const { position } = framing(play, at, shot, 16 / 9, events, { base: park.base, park })
        const man = poseAt(event.actor.track, at).position.x
        const last = seen.get(shot.index)
        if (last) {
          const jump = position.distanceTo(last.position)
          assert.ok(
            jump < 3,
            `${play.summary}: camera jumped ${jump.toFixed(1)} m at ${at.toFixed(2)} s in one shot at a base`,
          )
          if (event.base === 2 && Math.sign(man) !== Math.sign(last.man)) crossings++
        } else shots++
        seen.set(shot.index, { position: position.clone(), man })
      }
    }
  }
  assert.ok(shots > 30, `expected many shots at a base, saw ${shots}`)
  assert.ok(crossings > 0, 'expected a fielder to cross the middle of second base during a shot')
  t.diagnostic(`${shots} shots at a base, ${crossings} crossings of second base`)
})

test('Broadcast cuts directly between consecutive base plays on double plays without flashing High Home (#589)', (t) => {
  const isContestedBag = (play, event) => {
    if (!event.bag) return false
    const bag = event.bag.clone().setZ(0)
    return play.actors.some((r) => {
      if (r.fielding) return false
      const p = poseAt(r.track, event.at).position.setZ(0)
      const toBag = bag.clone().sub(p)
      const d = toBag.length()
      if (d <= 3.0) return true
      const p0 = poseAt(r.track, event.at - 0.25).position.setZ(0)
      const closing = d > 1e-3 ? p.clone().sub(p0).divideScalar(0.25).dot(toBag) / d : 0
      return d <= 18 && closing >= 2.0
    })
  }
  const isBaseEvent = (play, events, i) => {
    const e = events[i]
    if (!e) return false
    const prev = i > 0 ? events[i - 1] : null
    return !!(
      e.tags?.length > 0 ||
      (play.pivotSlide && e.actor.id === play.pivotSlide.fielder) ||
      (e.bag && prev?.throwAt != null && isContestedBag(play, e))
    )
  }

  let chainedPairs = 0
  let longFlights = 0
  let rundownsSeen = 0
  let framesChecked = 0
  const pool = [
    ...sample,
    wholeGame(1),
    wholeGame(2),
    wholeGame(3),
    { park: defaultReel.park, plays: fieldPlays.tags },
  ]
  for (const { plays, park } of pool) {
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      for (let i = 0; i < events.length - 1; i++) {
        const cur = events[i]
        const next = events[i + 1]
        if (cur.throwAt == null || !isBaseEvent(play, events, i) || !isBaseEvent(play, events, i + 1)) continue
        const flight = next.at - cur.throwAt
        const isPivot = !!(
          play.pivotSlide &&
          cur.actor.id === play.pivotSlide.fielder &&
          cur.at <= play.pivotSlide.at &&
          (cur.throwAt ?? Infinity) >= play.pivotSlide.at
        )
        const times = []
        for (let time = cur.at; time <= next.at; time += 1 / 120) times.push(time)
        if (times.at(-1) < next.at) times.push(next.at)

        // An open-field rundown chase leaves the bag (> 2.2 m) for an off-bag tag (!next.bag),
        // so returning to High Home keeps the running fielder in frame.
        const leavesForOffBagTag =
          !isPivot &&
          !next.bag &&
          !!cur.bag &&
          !cur.tags?.length &&
          times.some((time) => time > cur.at + 0.25 && poseAt(cur.actor.track, time).position.distanceTo(cur.bag) > 2.2)
        if (leavesForOffBagTag) {
          rundownsSeen++
          continue
        }

        chainedPairs++
        if (flight > 0.72) longFlights++
        let sawNext = false
        const forwardShots = []
        for (const time of times) {
          const shot = shotAt('broadcast', time, timing, events, play)
          forwardShots.push(shot)
          assert.equal(
            shot.mode,
            'broadcast-base',
            `flashed to ${shot.mode} between base events ${i} and ${i + 1} at t=${time.toFixed(3)} on "${play.summary}"`,
          )
          assert.ok(
            shot.index === i || shot.index === i + 1,
            `unexpected base index ${shot.index} (expected ${i} or ${i + 1}) on "${play.summary}"`,
          )
          if (shot.index === i + 1) sawNext = true
          else assert.ok(!sawNext, `camera jumped back from event ${i + 1} to ${i} on "${play.summary}"`)
          const frame = framing(play, time, shot, 16 / 9, events, { base: park.base, park })
          assert.ok(
            frame.target.y - frame.position.y > 0,
            `broadcast-base flipped during chained cut at t=${time.toFixed(3)} on "${play.summary}"`,
          )
          framesChecked++
        }
        assert.ok(sawNext, `never cut to event ${i + 1} on "${play.summary}"`)
        for (let k = times.length - 1; k >= 0; k--) {
          assert.deepEqual(
            shotAt('broadcast', times[k], timing, events, play),
            forwardShots[k],
            `reverse seek differed at t=${times[k].toFixed(3)} on "${play.summary}"`,
          )
        }
      }
    }
  }
  assert.ok(chainedPairs > 0, 'need chained base-play pairs')
  assert.ok(longFlights > 0, 'need chained base-play throws longer than 0.72 s')
  assert.ok(rundownsSeen > 0, 'need rundown chase leaving the bag for an off-bag tag')
  t.diagnostic(
    `${chainedPairs} chained pairs (${longFlights} with flight > 0.72 s), ${rundownsSeen} off-bag rundown(s), ${framesChecked} frames checked`,
  )
})

test('Broadcast handles synthetic chained DPs, pivot drift, triple plays, leaving-bag, empty-bag, and rundowns (#589)', () => {
  const base = 27.432
  const d = base / Math.SQRT2
  const bag1 = new Vector3(d, d, 0)
  const bag2 = new Vector3(0, 2 * d, 0)
  const bag3 = new Vector3(-d, d, 0)
  const bagH = new Vector3(0, 0, 0)
  const staticTrack = (pos, end = 6) => [[0, [pos.x, pos.y, 0]], [end, [pos.x, pos.y, 0]]]
  const timing = { contact: 0.2 }

  const assertDirectChain = (play, events, fromIdx, toIdx, label) => {
    const start = events[fromIdx].at
    const end = events[toIdx].at
    const shots = []
    const times = []
    let current = fromIdx
    for (let time = start; time <= end; time += 1 / 120) {
      const shot = shotAt('broadcast', time, timing, events, play)
      assert.equal(shot.mode, 'broadcast-base', `${label}: flashed ${shot.mode} at t=${time.toFixed(3)}`)
      assert.ok(shot.index >= current && shot.index <= toIdx, `${label}: bad index ${shot.index} at t=${time.toFixed(3)}`)
      current = shot.index
      times.push(time)
      shots.push(shot)
    }
    assert.equal(current, toIdx, `${label}: did not reach final base index ${toIdx}`)
    for (let k = times.length - 1; k >= 0; k--) {
      assert.deepEqual(shotAt('broadcast', times[k], timing, events, play), shots[k], `${label}: seek mismatch`)
    }
  }

  const ss = { id: 134, fielding: true, track: staticTrack(new Vector3(-6, 32, 0)) }
  const pivot2B = {
    id: 132,
    fielding: true,
    track: [
      [0, [0, 2 * d, 0]],
      [1.8, [0, 2 * d, 0]],
      [2.1, [2.8, 2 * d, 0]],
      [6, [2.8, 2 * d, 0]],
    ],
  }
  const firstB = { id: 131, fielding: true, track: staticTrack(bag1) }
  const thirdB = { id: 133, fielding: true, track: staticTrack(bag3) }
  const catcher = { id: 130, fielding: true, track: staticTrack(bagH) }
  const runner1 = { id: 2, fielding: false, track: staticTrack(bag2) }
  const batter = { id: 1, fielding: false, track: staticTrack(bag1) }
  const runner2 = { id: 3, fielding: false, track: staticTrack(bag3) }
  const runner3 = { id: 4, fielding: false, track: staticTrack(bagH) }

  // A. Synthetic 6-4-3 DP with 1.0 s throw flight and pivot drifting 2.8 m off 2B (no pivotSlide).
  const dpPlay = {
    batter: 1,
    actors: [batter, runner1, ss, pivot2B, firstB],
    ball: [[0, [0, 0, 1]], [6, [d, d, 1]]],
  }
  const dpEvents = [
    { at: 0.9, throwAt: 1.2, base: null, bag: null, actor: ss, tags: [], touches: [], point: new Vector3(-6, 32, 1) },
    { at: 1.7, throwAt: 2.4, base: 2, bag: bag2, actor: pivot2B, tags: [], touches: [], point: new Vector3(0, 2 * d, 1) },
    { at: 3.4, throwAt: null, base: 1, bag: bag1, actor: firstB, tags: [], touches: [], point: new Vector3(d, d, 1) },
  ]
  assertDirectChain(dpPlay, dpEvents, 1, 2, '6-4-3 DP drift + long flight')

  // B. Synthetic 5-4-3-2 triple play with consecutive long throws between bags.
  const tpPlay = {
    batter: 1,
    actors: [batter, runner1, runner2, runner3, ss, thirdB, pivot2B, firstB, catcher],
    ball: [[0, [0, 0, 1]], [6, [0, 0, 1]]],
  }
  const tpEvents = [
    { at: 0.9, throwAt: 1.1, base: null, bag: null, actor: ss, tags: [], touches: [], point: new Vector3(-6, 32, 1) },
    { at: 1.6, throwAt: 2.0, base: 3, bag: bag3, actor: thirdB, tags: [], touches: [], point: new Vector3(-d, d, 1) },
    { at: 2.9, throwAt: 3.3, base: 2, bag: bag2, actor: pivot2B, tags: [], touches: [], point: new Vector3(0, 2 * d, 1) },
    { at: 4.3, throwAt: 4.7, base: 1, bag: bag1, actor: firstB, tags: [], touches: [], point: new Vector3(d, d, 1) },
    { at: 5.6, throwAt: null, base: 4, bag: bagH, actor: catcher, tags: [], touches: [], point: new Vector3(0, 0, 1) },
  ]
  assertDirectChain(tpPlay, tpEvents, 1, 4, '5-4-3-2 quadruple-bag chain')

  // C. Non-chained base play leaving bag > 2.2 m still returns to High Home.
  const nonChainedEvents = dpEvents.slice(0, 2).map((e, i) => (i === 1 ? { ...e, throwAt: null } : e))
  assert.equal(shotAt('broadcast', 2.2, timing, nonChainedEvents, dpPlay).mode, 'broadcast-high')

  // D. Throw from 2B to an empty 1B still returns to High Home after 2B release.
  const emptyFirstPlay = { ...dpPlay, actors: [runner1, ss, pivot2B, firstB] }
  assert.equal(shotAt('broadcast', 2.7, timing, dpEvents, emptyFirstPlay).mode, 'broadcast-high')
  assert.equal(shotAt('broadcast', 3.4, timing, dpEvents, emptyFirstPlay).mode, 'broadcast-high')

  // E. pivotSlide fielder drifting > 2.2 m off 2B stays on base cams straight into 1B.
  const pivotSlidePlay = {
    ...dpPlay,
    pivotSlide: { fielder: pivot2B.id, at: 2.0, end: 2.5 },
  }
  assertDirectChain(pivotSlidePlay, dpEvents, 1, 2, 'pivotSlide DP drift')

  // F. Rundown chase leaving bag > 2.2 m for an off-bag tag returns to High Home during the chase.
  const rundownEvents = [
    dpEvents[0],
    dpEvents[1],
    { at: 3.4, throwAt: null, base: null, bag: null, actor: firstB, tags: [{ at: 3.5, runner: 2 }], touches: [], point: new Vector3(10, 28, 1) },
  ]
  assert.equal(shotAt('broadcast', 2.2, timing, rundownEvents, dpPlay).mode, 'broadcast-high')
  assert.deepEqual(shotAt('broadcast', 3.4, timing, rundownEvents, dpPlay), { mode: 'broadcast-base', index: 2 })
})
