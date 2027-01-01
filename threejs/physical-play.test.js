import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { Group, Mesh, Vector3 } from 'three'
import { runInNewContext } from 'node:vm'
import { momentAt, stagedPlay } from './moment.js'
import { ballAt } from './tracks.js'
import { review } from './review.js'
import { evidence, physicalAt, inspectionCamera } from './physical-play.js'
import { physicalLayer } from './physical-model.js'
import { measure } from './physical-measure.js'

const page = readFileSync('../analysis/play-inspector/index.html', 'utf8')
const inspector = runInNewContext(page.match(/<script id="trace">([\s\S]*?)<\/script>/)[1] +
  '\n({readRecording, moments})')
const folder = process.env.BB_PHYSICAL_GAMES
function game(seed) {
  const json = folder ? readFileSync(folder + '/' + seed + '.json', 'utf8') :
    execFileSync('cargo', ['run', '--quiet', '--manifest-path', '../sim/Cargo.toml', '--locked', '--release',
      '-p', 'bb_game', '--example', 'three_replay', '--', '--stdout', String(seed), '--physical-first-base', '--whole-game'],
    { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })
  return JSON.parse(json)
}

// Compare the visible surfaces in world coordinates with the joints
// and radii from the recording. Correct joint centres alone would miss
// an enlarged cap or a skin that pokes through an adjacent player.
// The middle links use the midpoints in Rust's impact::bones.
function checkBodySurfaces(model, { r, frame }, label) {
  model.group.updateMatrixWorld(true)
  const origin = new Vector3(...r.origin)
  const v = new Vector3()
  let checked = 0
  for (const role of ['runner', 'receiver']) {
    const j = frame[role].joints.map(p => new Vector3(...p).add(origin))
    const hips = j[2].clone().lerp(j[5], 0.5), shoulders = j[6].clone().lerp(j[9], 0.5)
    const segments = [
      [j[13], j[12]], [j[6], j[9]], [hips, shoulders], [j[2], j[5]],
      [j[2], j[1]], [j[5], j[4]], [j[1], j[0]], [j[4], j[3]],
      [j[6], j[7]], [j[9], j[10]], [j[7], j[8]], [j[10], j[11]], [j[12], shoulders],
    ]
    for (const [i, [start, end]] of segments.entries()) {
      const [name, radius] = r[role].capsules[i]
      const { a, b, axis } = model[role].limbs[i]
      let worst = 0
      for (const mesh of [a, b, axis]) {
        const pts = mesh.geometry.getAttribute('position')
        for (let n = 0; n < pts.count; n++) {
          v.fromBufferAttribute(pts, n).applyMatrix4(mesh.matrixWorld)
          // The cylinder has one ring at each end. Triangle interiors
          // can sit slightly inside the analytic surface between vertices.
          const center = mesh === a || (mesh === axis && pts.getY(n) < 0) ? start : end
          worst = Math.max(worst, Math.abs(v.distanceTo(center) - radius))
        }
      }
      assert.ok(worst < 1e-7, label + ' ' + role + ' ' + name + ' at ' + frame.t + ' off by ' + worst + ' m')
      checked++
    }
  }
  return checked
}

test('actual games retain exact contacts, clearances and discontinuities in both viewers', t => {
  let handoffs = 0, attempts = 0, bodyChecks = 0, runThroughs = 0, hops = 0, probes = 0, flightChecks = 0, clear = 0, touches = 0, between = 0, checks = 0, events = 0, bytes = 0
  const kinds = new Set()
  const world = new Group(), base = new Mesh(), ball = new Mesh()
  const original = ball.geometry
  base.name = 'first-base'
  world.add(ball, base)
  const draw = physicalLayer(world, ball)
  for (let seed = 0; seed < (folder ? 24 : 2); seed++) {
    const data = game(seed)
    const races = data.plays.filter(p => p.physicalFirst)
    if (!races.length) continue
    const offline = inspector.readRecording(JSON.stringify({ seed, plays: races }))
    assert.equal(offline.plays.length, races.length)
    for (const [i, raw] of races.entries()) {
      const r = evidence(raw)
      assert.ok(r, 'unavailable evidence on pitch ' + raw.index)
      attempts++
      bytes += Buffer.byteLength(JSON.stringify(r))
      const play = stagedPlay(raw, data.park)
      const info = review(play)
      // Check interpolation independently. Remove Rust's millisecond
      // probes, then ask the viewer for the motion at those exact times.
      const times = new Set(r.events.map(([t]) => t))
      const frames = r.frames.filter(f => f.tick || times.has(f.t))
      const reduced = { ...play, physicalFirst: { ...r, frames } }
      const blind = { ...play, summary: '', physicalFirst: { ...r, call: null } }
      const trace = offline.plays[i]
      const jumps = inspector.moments(trace)
      const ticks = r.frames.filter(f => f.tick)
      const label = 'seed ' + seed + ' pitch ' + r.pitch
      for (const [at, name] of r.events) {
        events++
        const jump = jumps.find(j => j.t === at && j.labels.has(name))
        assert.ok(jump, label + ' ' + name)
        const f = trace.frames[jump.idx]
        const m = momentAt(play, at, info, data.park)
        if (r.nextRelease != null && at >= r.nextRelease) continue
        assert.ok(at <= play.duration, label + ' event beyond slider')
        assert.equal(m.physical.frame.t, at)
        assert.deepEqual(m.ball, physicalAt(blind, at).ball)
        assert.deepEqual([...f.ball], m.physical.frame.ball)
        assert.deepEqual([...f.glove], m.physical.frame.pocket)
        for (const view of ['feet', 'mitt']) assert.ok(inspectionCamera(m.physical, view))
        const side = inspectionCamera(m.physical, 'side')
        const infield = inspectionCamera(m.physical, 'infield')
        assert.deepEqual(side.target, infield.target)
        assert.ok(side.position.x > side.target.x && infield.position.x < infield.target.x)
      }
      if (r.hop != null) {
        hops++
        assert.ok(r.events.some(([at, name]) => at === r.hop && name === 'Ball bounces'), label)
        const knots = r.flight.filter(k => k[0] === r.hop)
        assert.ok(knots.length >= 2, label)
        const atDirt = new Vector3(...knots[0][1])
        assert.ok(atDirt.distanceTo(new Vector3(...knots[1][1])) < 1e-7, label)
        assert.ok(knots[0][2][2] < 0 && knots[1][2][2] > 0, label)
        assert.ok(atDirt.distanceTo(new Vector3(...physicalAt(blind, r.hop).frame.ball)) < 1e-7, label)
        const flight = r.flight.filter(k => k !== knots[0])
        assert.equal(evidence({ ...raw, physicalFirst: { ...r, flight } }), null)
        if (r.hit) assert.ok(r.hop <= r.hit.t, label)
      }
      if (r.hit) {
        kinds.add(r.hit.kind)
        const impact = physicalAt(play, r.hit.t).frame
        assert.deepEqual(impact.ball, r.hit.point)
        const knots = r.flight.filter(k => k[0] === r.hit.t)
        assert.deepEqual(knots[0][2], r.hit.incoming)
        if (r.hit.kind === 'Pocket') {
          assert.ok(!impact.held && impact.inPocket)
          assert.ok(Math.abs(impact.measure.depth) < 1e-7)
          if (r.control != null) {
            assert.ok(!physicalAt(play, r.control - 1e-6).frame.held)
            const controlled = physicalAt(play, r.control).frame
            assert.ok(controlled.held && controlled.inPocket)
            assert.deepEqual(controlled.ball, controlled.pocket)
          }
        } else {
          assert.deepEqual(knots.at(-1)[2], r.hit.velocity)
          assert.ok(!impact.inPocket)
        }
      } else if (r.missed != null) kinds.add('Miss')
      for (const [role, at] of [['receiver', r.receiverTouch], ['runner', r.runnerTouch]]) {
        if (at == null) continue
        const gap = f => Math.min(f[role].left.gap, f[role].right.gap)
        const atTouch = physicalAt(play, at).frame
        assert.ok(gap(atTouch) < 1e-7, label + ' ' + role + ' ' + at + ' ' + gap(atTouch))
        const a = ticks.findLast(f => f.t <= at), b = ticks.find(f => f.t >= at)
        if (gap(a) > 1e-7 && gap(b) > 1e-7) between++
      }
      if (r.tag != null) {
        const at = physicalAt(play, r.tag)
        assert.ok(at.frame.measure.tag < 1e-7, label)
        const { target } = inspectionCamera(at, 'side')
        // The panel occupies the left part of the view. A tag can
        // happen several metres down the line, well away from first.
        const delta = at.ball.clone().sub(target)
        assert.ok(Math.abs(delta.x + delta.y) / Math.SQRT2 < 1.25, label + ' tag outside side view')
      }
      if (r.call === 'Out at first' && r.nextRelease == null) {
        // The live runner stopped being eligible. His later steps remain
        // in both recordings, even with the official result removed.
        const end = ticks.at(-1)
        const m = momentAt(blind, end.t, info, data.park)
        assert.ok(end.t <= play.duration && m.physical?.frame.held, label)
        assert.deepEqual(m.physical.frame.ball, end.pocket)
        assert.deepEqual(m.physical.frame.runner.joints, end.runner.joints)
        assert.deepEqual([...trace.frames.at(-1).runnerJoints[2]], end.runner.joints[2])
        const hips = new Vector3(...end.runner.joints[2]).lerp(new Vector3(...end.runner.joints[5]), 0.5)
        assert.ok(hips.x + hips.y > 0, label + ' stopped before first')
        const route = raw.actors.find(a => a.id === r.runner.id).track
        const finish = new Vector3(...route.at(-1)[1]).sub(new Vector3(...r.origin))
        assert.ok(Math.hypot(finish.x - hips.x, finish.y - hips.y) < 1e-5, label + ' runner track')
        assert.equal(r.runnerTouch, null, label + ' post-out touch counted')
        runThroughs++
      }
      // Exercise a second release even on short recordings with
      // no follow-up throw. Use an actual pair of held poses and
      // change only the release sample to the throwing wrist.
      const iHeld = frames.findIndex((f, i) =>
        f.held && f.inPocket && frames[i + 1]?.held && frames[i + 1].inPocket)
      if (iHeld >= 0) {
        const a = frames[iHeld], b = frames[iHeld + 1]
        const handoff = frames.slice()
        handoff[iHeld + 1] = { ...b, held: false, inPocket: false, ball: b.receiver.joints[8] }
        const second = { ...play, physicalFirst: { ...r, frames: handoff, nextRelease: b.t } }
        const between = physicalAt(second, (a.t + b.t) / 2).frame
        assert.deepEqual(between.ball, between.pocket)
        assert.equal(physicalAt(second, b.t), null)
        handoffs++
      }
      // Run backwards too. The event, and the before/after probes, must
      // survive arbitrary camera, speed and visibility changes.
      for (const frame of r.frames.toReversed()) {
        if (frame.t >= r.release && frame.t < r.flight.at(-1)[0]) {
          const distance = ballAt(r.flight, frame.t).distanceTo(new Vector3(...frame.ball))
          assert.ok(distance < 1e-6, label + ' at ' + frame.t + ' ball off by ' + distance + ' m')
          flightChecks++
        }
        if (!frame.tick && !times.has(frame.t) && (r.nextRelease == null || frame.t < r.nextRelease)) {
          const f = physicalAt(reduced, frame.t).frame
          const near = (a, b) => assert.ok(Math.hypot(...a.map((v, i) => v - b[i])) < 1e-7,
            label + ' interpolation at ' + frame.t)
          near(f.ball, frame.ball)
          near(f.normal, frame.normal)
          near(f.pocket, frame.pocket)
          assert.equal(f.held, frame.held)
          assert.equal(f.inPocket, frame.inPocket)
          for (const role of ['receiver', 'runner']) {
            f[role].joints.forEach((p, i) => near(p, frame[role].joints[i]))
            for (const side of ['left', 'right']) {
              near(f[role][side].sole, frame[role][side].sole)
              near(f[role][side].forward, frame[role][side].forward)
            }
          }
          probes++
        }
        if (frame.tick && !r.events.some(([at]) => Math.abs(at - frame.t) < 1/60)) continue
        const at = physicalAt(play, frame.t)
        if (!at) continue
        ball.position.copy(at.ball)
        const model = draw(at, false)
        assert.ok(!base.visible)
        for (const row of measure(model, ball, at)) {
          checks++
          assert.ok(!row.mismatch, label + ' ' + JSON.stringify(row))
          if (row.surfaces.endsWith('/ first')) {
            if (row.rust < 1e-7) touches++
            else clear++
          }
        }
      }
      // Inspect the closest approach, plus an interpolated pose.
      // No expected outcome or specific game is needed.
      const approach = ticks.filter(f => f.t >= r.release && (r.nextRelease == null || f.t < r.nextRelease))
      const separation = f => new Vector3(...f.runner.joints[2]).distanceToSquared(new Vector3(...f.receiver.joints[2]))
      const closest = approach.reduce((a, b) => separation(a) < separation(b) ? a : b, approach[0])
      if (closest) {
        const prev = ticks[ticks.indexOf(closest) - 1]
        for (const t of [closest.t, prev && (prev.t + closest.t) / 2]) {
          if (t == null) continue
          const sample = physicalAt(play, t)
          bodyChecks += checkBodySurfaces(draw(sample), sample, label)
        }
      }
      const shoe = physicalAt(play, r.release)
      ball.position.copy(shoe.ball)
      const model = draw(shoe, true)
      bodyChecks += checkBodySurfaces(model, shoe, label)
      if (attempts === 1) {
        const torso = model.runner.limbs[r.runner.capsules.findIndex(([name]) => name === 'Torso')]
        torso.axis.scale.x *= 1.1
        assert.throws(() => checkBodySurfaces(model, shoe, label), /runner Torso/)
        torso.axis.scale.x = 1
      }
      model.receiver.feet.left.position.x += 100
      assert.ok(measure(model, ball, shoe).some(row => row.mismatch))
      draw(null)
      assert.ok(base.visible && ball.geometry === original && !model.group.parent)
      for (const physicalFirst of [null, {}, { ...r, version: 99 }, { ...r, frames: [] },
        { ...r, geometry: {} }, { ...r, frames: [{ ...r.frames[0], receiver: null }] }]) {
        assert.equal(physicalAt({ ...play, physicalFirst }, r.release), null)
      }
    }
  }
  t.diagnostic(JSON.stringify({ attempts, handoffs, bodyChecks, runThroughs, hops, events, flightChecks, probes, checks, touches, clear, between, bytes, kinds: [...kinds] }))
  assert.ok(attempts && handoffs && runThroughs && events && probes && flightChecks && touches && clear)
})
