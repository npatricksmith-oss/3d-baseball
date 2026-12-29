import test from 'node:test'
import assert from 'node:assert/strict'
import { Matrix4, PerspectiveCamera, Sphere, Vector3 as V } from 'three'
import { baseCameras } from './base-cameras.js'
import { broadcastPanels, PANEL_VIEW, runnersAboard } from './broadcast-panels.js'
import { shotAt } from './camera.js'
import { helmetPivot } from './head.js'
import { momentAt, stagedPlay } from './moment.js'
import { fitMound } from './mound.js'
import { exportReplay } from './replay-fixtures.js'
import { review } from './review.js'
import { playStart } from './swing.js'
import { pitchEnd } from './tracks.js'
import { umpires, umpirePose } from './umpires.js'

const sizes = [[1280, 484, 190], [1600, 920, 210], [844, 280, 0], [390, 664, 0], [768, 730, 170]]

function lens({ position, target, fov, near = .1, far = 500 }, aspect) {
  const camera = new PerspectiveCamera(fov, aspect, near, far)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()
  return camera
}

function body(pose, park, time) {
  fitMound(pose, park, time)
  const place = p => new V(p.x * pose.mirror, p.y, p.z + pose.moundLift)
  return {
    head: place(helmetPivot(pose)).add(new V(0, 0, .14)),
    neck: place(pose.neck), hip: place(pose.pelvis),
    feet: pose.legs.map(l => place(l.ankle)),
  }
}

function check(camera, points, message, clear = () => true) {
  for (const point of points) {
    const p = point.clone().project(camera)
    if (!(Math.max(Math.abs(p.x), Math.abs(p.y), Math.abs(p.z)) < 1 && clear(p)))
      assert.fail(message + ' ' + point.toArray() + ' projected ' + p.toArray())
  }
}

const ends = b => [b.head, b.neck, b.hip, ...b.feet]

function checkOcclusion(camera, man, arm, blockers, place) {
  // A runner in front of the mound must not mask the pitcher's
  // torso. Check other bodies nearer the lens against his, too.
  const top = man.head.clone().project(camera)
  const hip = arm.hip.clone().project(camera)
  assert.ok(top.y < hip.y || Math.abs(top.x - hip.x) > .1, place + ' covers pitcher')
  const mid = man.hip.clone().lerp(man.neck, .5).project(camera)
  for (const other of blockers) {
    const near = other.hip.clone().project(camera)
    if (near.z < -1 || near.z >= mid.z) continue
    const span = other.head.clone().project(camera).y - near.y
    assert.ok(Math.abs(near.x - mid.x) * camera.aspect > .45 * span ||
      Math.abs(near.y - mid.y) > span, place + ' runner obscured')
  }
}

test('pitch framing keeps the lead and both bags clear across parks, hands and screens', t => {
  let seconds = 0, frames = 0, corners = 0, loaded = 0, empty = 0, pickoffs = 0, steals = 0, hits = 0
  const hands = new Set()
  const crew = umpires()
  // If a changed game loses a rare play, keep searching instead of relying on
  // any one game's result. Check every pitch in each game we draw.
  for (const [seed, site] of [[243, null], [4, 11], [7, 3], [8, 15], [11, 28], [13, 2]]) {
    const { plays, park } = exportReplay(seed, null, site, true)
    const d = park.base / Math.SQRT2
    for (const [i, raw] of plays.entries()) {
      const info = review(raw)
      const { timing, events } = info
      const bases = raw.pitch.before.bases
      const shot = time => shotAt(PANEL_VIEW, time, timing, events, raw)
      if (raw.pitch.call === 'Pickoff') {
        assert.equal(shot(0).mode, 'broadcast-base')
        pickoffs++
        continue
      }
      if (timing || events.some(e => e.throwAt != null || e.tags.length)) {
        if (timing) hits++
        else steals++
        for (const time of [raw.duration, ...events.flatMap(e => [e.at, ...e.tags.map(tag => tag.at)])])
          assert.deepEqual(shot(time), shotAt('broadcast', time, timing, events, raw))
      }
      assert.equal(runnersAboard(raw), bases.some(id => id != null))
      if (bases.every(x => x == null)) {
        empty++
        assert.deepEqual(shot(0), shotAt('broadcast', 0, timing, events, raw))
        continue
      }
      if (bases.every(x => x != null)) loaded++
      const hasSecond = bases[1] != null
      if (hasSecond) seconds++
      const play = hasSecond ? stagedPlay(raw, park, plays[i + 1]) : raw
      const staged = hasSecond ? review(play) : info
      const hitter = play.actors.find(a => a.id === play.batter)
      const pitcher = play.actors.find(a => a.fielding && (a.id & 127) === 1)
      const runner = bases.map(id => play.actors.find(a => !a.fielding && a.id === id))
      const end = timing?.contact ?? pitchEnd(play, events) ?? Math.min(info.ballEnd, play.ball.at(-1)[0])
      const start = playStart(play)
      const times = [start, 0, end]
      // Keep checking until the director cuts away, including a runner's
      // break and the short hold just after contact.
      if (timing) times.push(timing.contact + .21)
      else if (events.some(e => e.throwAt != null || e.tags.length))
        for (let time = .1; time < events[0].at; time += .1) times.push(time)
      if (hasSecond) {
        hands.add(Math.sign(hitter.track[0][1][0]))
        for (let time = start + .15; time < end; time += .15) times.push(time)
      }
      for (const time of times) {
        if (shot(time).mode !== 'broadcast-pitch') continue
        const where = [seed, i, time].join('/')
        const { poseOf } = momentAt(play, time, staged, park)
        const pose = actor => body(poseOf(actor), park, time)
        const men = runner.map(a => a && pose(a))
        const arm = pose(pitcher), bat = pose(hitter)
        const blockers = !hasSecond ? [] : [
          ...play.actors.filter(a => a.fielding && [4, 6].includes(a.id & 127)).map(pose),
          body(umpirePose(play, crew[2], time, staged.events, park.base, staged.timing), park, time),
        ]
        for (const [w, h, score] of sizes) {
          const { bottom, main, insets } = broadcastPanels(play, time, park.base, w, h, score)
          const camera = lens(main, w / (h - bottom))
          const place = where + '/' + w
          assert.deepEqual(insets.map(box => box.start), bases[2] == null ? [1] : [1, 3], place)
          if (insets.length === 2) assert.equal(insets[0].y, insets[1].y, place)
          const clear = p => {
            const x = (1 + p.x) * w / 2, y = (1 + p.y) * (h - bottom) / 2 + bottom
            if (score && x < .315 * w && h - y < score) return false
            return !insets.some(box => x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h)
          }
          check(camera, [new V(), new V(0, 2 * d, 0), ...ends(arm), ...ends(bat)], place + ' duel', clear)
          if (hasSecond) {
            const man = men[1]
            check(camera, ends(man), place + ' second', clear)
            checkOcclusion(camera, man, arm, blockers, place)
            frames++
          }
          for (const box of insets) {
            const man = men[box.start - 1]
            check(lens(box, box.w / box.h),
              [new V((2 - box.start) * d, d, 0), ...(man ? ends(man) : [])], place + ' base ' + box.start)
            corners++
          }
        }
      }
    }
    if (site != null && loaded && steals && pickoffs && hands.size === 2) break
  }
  t.diagnostic(JSON.stringify({ seconds, frames, corners, loaded, empty, pickoffs, steals, hits }))
  assert.equal(hands.size, 2)
  for (const count of [seconds, frames, corners, loaded, empty, pickoffs, steals, hits]) assert.ok(count)
})

test('empty bases use the regular pitch even on reels without a scorecard', () => {
  const batter = { id: 7 }, pitcher = { id: 1, fielding: true }
  const play = { batter: batter.id, actors: [batter, pitcher] }
  assert.equal(runnersAboard(play), false)
  play.actors.push({ id: 0 })
  assert.equal(runnersAboard(play), true)
  play.pitch = { before: { bases: [null, null, null] } }
  assert.equal(runnersAboard(play), false)
  play.pitch.before.bases[1] = 0
  assert.equal(runnersAboard(play), true)
})

test('a runner at second keeps just first clear of the score and open panels', () => {
  const second = { pitch: { before: { bases: [null, 0, null] } }, actors: [{ id: 0, track: [[0, [0, 38.8, 0]]] }] }
  const views = (...args) => broadcastPanels(second, 0, 27.432, ...args)
  for (const [w, h, score] of [...sizes, [375, 575, 0]]) {
    const { bottom, main, insets } = views(w, h, score)
    const [first] = insets
    assert.deepEqual(insets.map(box => box.start), [1])
    if (bottom) assert.equal(first.w, w)
    assert.ok(h - first.y - first.h >= score)
    assert.ok(bottom < h / 3)
    for (const box of insets) {
      assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.w <= w && box.y + box.h <= h)
      assert.ok(box.w >= 80 && box.h >= 48)
    }
    const camera = lens(main, w / (h - bottom))
    // The near plane must clear the full depth of a middle infielder
    // as he starts in from up to eight metres behind second.
    for (const y of [39, 47]) {
      const p = new V(-3, y, 1).project(camera)
      assert.ok(p.z > -1 && p.z < 1)
    }
    assert.ok(new V(19.4, 19.4, 0).project(camera).x < new V(-19.4, 19.4, 0).project(camera).x)
  }
  const tracking = { left: 1020, right: 1268, top: 12, bottom: 450 }
  assert.deepEqual(views(1280, 484, 190, [tracking]).insets.map(box => box.start), [1])
  assert.equal(views(380, 95).insets.length, 0)
})

test('only a runner at third gets a level right inset, including leads and replay seeks', () => {
  const base = 27.432
  const d = base / Math.SQRT2
  const first = [d, d, 0], second = [0, 2 * d, 0], third = [-d, d, 0]
  for (let mask = 0; mask < 8; mask++) {
    const bases = [2, 1, 0].map((id, i) => mask & (1 << i) ? id : null)
    const actors = [first, second, third].flatMap((bag, i) =>
      bases[i] == null ? [] : [{ id: bases[i], track: [[0, bag]] }])
    const play = { pitch: { before: { bases } }, actors }
    for (const [w, h, score] of sizes) {
      assert.equal(runnersAboard(play), mask !== 0)
      const boxes = runnersAboard(play) ? broadcastPanels(play, 0, base, w, h, score).insets : []
      assert.deepEqual(boxes.map(b => b.start), mask & 4 ? [1, 3] : mask ? [1] : [])
      if (boxes.length === 2) {
        const [left, right] = boxes
        assert.equal(left.y, right.y)
        assert.equal(left.h, right.h)
        assert.ok(left.x + left.w <= right.x)
        assert.ok(h - right.y - right.h >= score)
      }
    }
  }
  // No scorecard. One runner leaves for home and another reaches third.
  const play = { actors: [
    { id: 0, track: [[0, third], [1, [-d + 4, d - 4, 0]], [3, [0, 0, 0]]] },
    { id: 1, track: [[0, second], [4, third]] },
  ] }
  for (const [w, h, score] of sizes) {
    const frame = t => broadcastPanels(play, t, base, w, h, score)
    const lead = frame(1)
    assert.equal(lead.insets.length, 2)
    assert.equal(frame(3).insets.length, 1)
    assert.equal(frame(4).insets.length, 2)
    assert.deepEqual(frame(1), lead)
  }
})

test('both corner lenses draw on one canvas and release it for the director', () => {
  const labels = [1, 3].map(() => ({
    style: {}, setAttribute(key, value) { this[key] = value },
  }))
  const base = 27.432
  const third = { id: 0, track: [[0, [-19.4, 19.4, 0]]] }
  const { insets } = broadcastPanels({ actors: [third] }, 0, base, 1280, 500)
  const views = baseCameras((camera, frustum, box, aspect) => {
    camera.copy(lens(box, aspect))
    frustum.setFromProjectionMatrix(new Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse))
    return 2 * Math.tan(box.fov * Math.PI / 360)
  }, labels)
  views.prepare(insets)
  const d = base / Math.SQRT2
  for (const sign of [1, -1]) assert.ok(views.detail(new Sphere(new V(sign * d, d, 0), 1)).pixels > 0)
  assert.equal(views.detail(new Sphere(new V(0, 2 * d, 0), 1)), null)
  assert.deepEqual(labels.map(l => l['aria-label']), ['1st base', '3rd base'])
  const frames = []
  const renderer = {
    shadowMap: { autoUpdate: true },
    setViewport(...rect) { this.viewport = rect },
    setScissor(...rect) { this.scissor = rect },
    setScissorTest(on) { this.scissoring = on },
    clearDepth() {},
    render() {
      assert.ok(this.scissoring)
      assert.deepEqual(this.viewport, this.scissor)
      assert.equal(this.shadowMap.autoUpdate, false)
      frames.push(this.viewport)
    },
  }
  views.draw(renderer, {}, 1280, 500, true, () => {})
  assert.deepEqual(frames, insets.map(({ x, y, w, h }) => [x, y, w, h]))
  assert.deepEqual(renderer.viewport, [0, 0, 1280, 500])
  assert.equal(renderer.scissoring, false)
  assert.ok(renderer.shadowMap.autoUpdate)
  views.prepare(insets.slice(0, 1))
  assert.deepEqual(labels.map(l => l.hidden), [false, true])
  assert.equal(views.detail(new Sphere(new V(-d, d, 0), 1)), null)
  views.prepare([])
  assert.ok(labels.every(l => l.hidden))
  assert.equal(views.detail(new Sphere(new V(d, d, 0), 1)), null)
})
