import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { PerspectiveCamera, Vector3 } from 'three'
import { framing, resolveView, shotAt } from './camera.js'
import { exportReplay } from './replay-fixtures.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { ballAt, poseAt } from './tracks.js'

const defaultReel = JSON.parse(readFileSync('public/replay.json'))
// Scan exported reels and innings by play shape rather than fixed plays (rule 9).
const sample = [
  defaultReel,
  ...[4, 11, 28, 97].map((seed) => exportReplay(seed)),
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

test('camera selector exposes only the 4 requested camera angles and resolves legacy links', () => {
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
  ])
  assert.equal(resolveView('broadcast'), 'broadcast')
  assert.equal(resolveView('action'), 'action')
  assert.equal(resolveView('game'), 'action')
  assert.equal(resolveView('field'), 'birds-eye')
  assert.equal(resolveView('stands-lf'), 'stands-lf')
  assert.equal(resolveView('stands-home'), 'stands-home')
  assert.equal(resolveView('stands-rf'), 'stands-rf')
  assert.equal(resolveView('birds-eye'), 'birds-eye')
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
          ['broadcast-high', 'broadcast-base', 'broadcast-coach'].includes(shot.mode),
          `unexpected Broadcast mode ${shot.mode}`,
        )
        if (shot.mode === 'broadcast-base') sawBaseCut = true
        if (shot.mode === 'broadcast-high') {
          const frame = framing(play, time, shot, 16 / 9, events, { base: park.base, park })
          // High Home is a fixed physical press-box mount behind home plate.
          if (highPos) assert.deepEqual(frame.position, highPos)
          else highPos = frame.position.clone()
          assert.ok(frame.position.y < -20 && frame.position.z > 15)
          // Always angled downward toward the field rather than tilting into empty sky.
          const pitch = pitchDegrees(frame)
          assert.ok(pitch < 0, `expected downward Broadcast High Home pitch, got ${pitch.toFixed(1)} deg`)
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
      if (mode === 'stands-home') assert.ok(Math.abs(f0.position.x) < 1 && f0.position.y < -20)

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
