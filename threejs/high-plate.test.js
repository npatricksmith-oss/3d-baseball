import test from 'node:test'
import assert from 'node:assert/strict'
import { Matrix4, PerspectiveCamera, Sphere, Vector3 as V } from 'three'
import { baseCameras } from './base-cameras.js'
import { trailShown } from './ball-trail.js'
import { framing, resolveView, runnerInset, shotAt } from './camera.js'
import { helmetPivot } from './head.js'
import {
  HIGH_PLATE_MOUNT,
  HIGH_PLATE_VIEW,
  highPlateBackY,
  highPlateLayout,
  highPlatePanels,
  highPlateStartFrame,
  updateHighPlateCards,
} from './high-plate.js'
import { momentAt } from './moment.js'
import { fitMound } from './mound.js'
import { exportReplay } from './replay-fixtures.js'
import { review } from './review.js'
import { strikeZoneVisible } from './strike-zone.js'
import { ballAt } from './tracks.js'

const DESKTOP_SIZES = [
  [1280, 680],
  [1440, 820],
  [1920, 980],
  [1024, 620],
]
const COMPACT_SIZES = [
  [844, 300], // phone landscape
  [390, 680], // phone portrait
  [320, 520], // smallest portrait phone
  [768, 900], // tablet portrait
]

function lens({ position, target, fov, near = 0.1, far = 500 }, aspect) {
  const camera = new PerspectiveCamera(fov, aspect, near, far)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()
  return camera
}

function body(pose, park, time) {
  fitMound(pose, park, time)
  const place = (p) => new V(p.x * pose.mirror, p.y, p.z + pose.moundLift)
  return {
    head: place(helmetPivot(pose)).add(new V(0, 0, 0.14)),
    hip: place(pose.pelvis),
    feet: pose.legs.map((l) => place(l.ankle)),
  }
}

function inside(camera, point, margin = 0.99) {
  const p = point.clone().project(camera)
  return p.z > -1 && p.z < 1 && Math.abs(p.x) <= margin && Math.abs(p.y) <= margin
}

test('highPlateLayout produces non-overlapping 3-panel splits across desktop, landscape and portrait viewports', () => {
  for (const [w, h] of DESKTOP_SIZES) {
    const layout = highPlateLayout(w, h)
    assert.equal(layout.stacked, false)
    assert.equal(layout.single, false)
    assert.equal(layout.sideCards, true)
    assert.equal(layout.left.x, 0)
    assert.equal(layout.left.y, 0)
    assert.equal(layout.left.h, h)
    assert.equal(layout.center.x, layout.left.w + layout.divider)
    assert.equal(layout.center.h, h)
    assert.equal(layout.right.x, layout.center.x + layout.center.w + layout.divider)
    assert.equal(layout.right.x + layout.right.w, w)
    assert.equal(layout.right.h, h)
    // Center panel stays narrower than half width on wide desktops for tall framing.
    assert.ok(layout.center.w > layout.left.w, `center wider than wing at ${w}x${h}`)
    assert.ok(layout.left.w >= 250 && layout.right.w >= 250, `side panels fit cards at ${w}x${h}`)
  }

  // Phone landscape: 3 vertical panels without duplicate desktop side cards.
  const phoneLand = highPlateLayout(844, 300)
  assert.equal(phoneLand.stacked, false)
  assert.equal(phoneLand.sideCards, false)
  assert.equal(phoneLand.left.h, 300)
  assert.equal(phoneLand.right.x + phoneLand.right.w, 844)

  // Phone portrait (including 320px narrow): stacked top center + bottom 3B/1B pair.
  for (const [w, h] of [[390, 680], [320, 520], [768, 900]]) {
    const layout = highPlateLayout(w, h)
    assert.equal(layout.stacked, true, `expected stacked at ${w}x${h}`)
    assert.equal(layout.sideCards, false)
    assert.equal(layout.center.x, 0)
    assert.equal(layout.center.w, w)
    assert.equal(layout.center.y, layout.left.h + layout.divider)
    assert.equal(layout.center.y + layout.center.h, h)
    assert.equal(layout.left.x, 0)
    assert.equal(layout.right.x, layout.left.w + layout.divider)
    assert.equal(layout.right.x + layout.right.w, w)
    assert.equal(layout.left.h, layout.right.h)
  }

  // Tiny window falls back cleanly to single center panel.
  const tiny = highPlateLayout(180, 140)
  assert.equal(tiny.single, true)
  assert.equal(tiny.left, null)
  assert.equal(tiny.right, null)
  assert.deepEqual(tiny.center, { id: 'center', x: 0, y: 0, w: 180, h: 140 })
})

test('High Behind Plate frames catcher, plate, full-body LHB/RHB batter, pitcher, 2nd base and both corner bags across parks and screens', (t) => {
  const hands = new Set()
  let pitchChecks = 0
  let battedChecks = 0
  let runnerChecks = 0

  // Test tightest backstop (park 0 = Charles Bend, -14.02 m), deep backstop (park 14 = Estuary, -24.38 m), and reference park.
  for (const [seed, site] of [[1, 0], [4, 14], [7, null]]) {
    const { plays, park } = exportReplay(seed, 1, site, false)
    const d = park.base / Math.SQRT2
    const backY = park.foulWalls
      ? Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
      : -18.288

    for (const play of plays) {
      const info = review(play)
      const { timing, events } = info
      const shot = shotAt(HIGH_PLATE_VIEW, 0, timing, events, play)
      assert.equal(shot.mode, HIGH_PLATE_VIEW)
      assert.equal(runnerInset(play, 0, shot, park.base, 1280, 680), null)
      assert.equal(strikeZoneVisible(true, shot.mode, false), false)
      assert.equal(trailShown({ start: 0, pitch: true }, shot.mode), false)
      assert.equal(trailShown({ start: 0.5, pitch: false }, shot.mode), true)

      const hitter = play.actors.find((a) => a.id === play.batter)
      const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
      const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
      if (!hitter || !pitcher || !catcher) continue
      hands.add(Math.sign(hitter.track[0][1][0]))

      const { poseOf } = momentAt(play, 0, info, park)
      const bat = body(poseOf(hitter), park, 0)
      const pit = body(poseOf(pitcher), park, 0)
      const cat = body(poseOf(catcher), park, 0)

      for (const [w, h] of [...DESKTOP_SIZES.slice(0, 2), ...COMPACT_SIZES.slice(0, 3)]) {
        const layout = highPlateLayout(w, h)
        const mainFrame = framing(play, 0, shot, layout.center.w / layout.center.h, events, {
          base: park.base,
          park,
        })
        // Never clip behind or into the backstop wall or netting in any park.
        assert.ok(mainFrame.position.y > backY + 1.5, `camera clears backstop in ${park.name}`)
        assert.ok(mainFrame.position.y < -3.5, 'camera stays well behind plate umpire')
        assert.ok(mainFrame.position.z >= 5.5 && mainFrame.position.z <= 8.5)
        assert.ok(mainFrame.target.z < mainFrame.position.z, 'camera pitches downward toward diamond')

        const centerCam = lens(mainFrame, layout.center.w / layout.center.h)
        const plate = new V(0, 0, 0).project(centerCam)
        const second = new V(0, 2 * d, 0).project(centerCam)
        const pitMid = pit.hip.clone().project(centerCam)
        const catHead = cat.head.clone().project(centerCam)

        // Vertical hierarchy: plate & catcher in lower foreground, pitcher centered middle, 2B behind him.
        assert.ok(inside(centerCam, new V(0, 0, 0)), `plate visible at ${w}x${h}`)
        assert.ok(inside(centerCam, cat.head), `catcher helmet visible at ${w}x${h}`)
        assert.ok(inside(centerCam, bat.head), `batter head visible at ${w}x${h}`)
        for (const foot of bat.feet) assert.ok(inside(centerCam, foot), `batter foot visible at ${w}x${h}`)
        assert.ok(inside(centerCam, pit.head), `pitcher head visible at ${w}x${h}`)
        assert.ok(inside(centerCam, pit.feet[0]), `pitcher feet visible at ${w}x${h}`)
        assert.ok(inside(centerCam, new V(0, 2 * d, 0)), `second base visible at ${w}x${h}`)
        assert.ok(plate.y < -0.25 && catHead.y < -0.2, `foreground sits low at ${w}x${h}`)
        assert.ok(pitMid.y > plate.y && second.y > pitMid.y, `front-to-back order at ${w}x${h}`)

        // Side panels keep 3rd base (left) and 1st base (right) clearly inside frame and clear of backstop.
        const { insets } = highPlatePanels(play, 0, park.base, w, h, { park, mainFrame })
        assert.equal(insets.length, 2)
        assert.deepEqual(
          insets.map((b) => b.start),
          [3, 1],
        )
        for (const box of insets) {
          assert.ok(box.position.y > backY + 1.5, `side camera clears backstop in ${park.name}`)
          const bag = new V((box.start === 1 ? 1 : -1) * d, d, 0)
          const sideCam = lens(box, box.w / box.h)
          assert.ok(inside(sideCam, bag, 0.85), `bag ${box.start} visible in side panel at ${w}x${h}`)
          if (play.pitch?.before?.bases?.[box.start - 1] != null) {
            const runner = play.actors.find((a) => !a.fielding && a.id === play.pitch.before.bases[box.start - 1])
            if (runner) {
              const rBody = body(poseOf(runner), park, 0)
              assert.ok(inside(sideCam, rBody.hip, 0.95), `runner on ${box.start} visible at ${w}x${h}`)
              runnerChecks++
            }
          }
        }
        pitchChecks++
      }

      // On batted balls, post-contact framing stays in front of backstop, is seek-deterministic, and tracks smoothly.
      if (timing) {
        const aspect = 0.85
        const tMid = Math.min(play.duration, timing.contact + 0.9)
        const fForward = framing(play, tMid, shot, aspect, events, { base: park.base, park })
        const fContact = framing(play, timing.contact, shot, aspect, events, { base: park.base, park })
        const fAgain = framing(play, tMid, shot, aspect, events, { base: park.base, park })
        assert.deepEqual(fForward.position.toArray(), fAgain.position.toArray())
        assert.deepEqual(fForward.target.toArray(), fAgain.target.toArray())
        assert.equal(fForward.fov, fAgain.fov)
        assert.ok(fForward.position.y > backY + 1.5, 'post-contact camera stays in front of backstop')
        assert.ok(fForward.position.z >= fContact.position.z - 1e-6)
        assert.ok(fForward.fov >= 22 && fForward.fov <= 56)
        // Continuity right across contact: no sudden snap.
        const fJustAfter = framing(play, timing.contact + 0.02, shot, aspect, events, { base: park.base, park })
        assert.ok(fJustAfter.position.distanceTo(fContact.position) < 0.25)
        assert.ok(Math.abs(fJustAfter.fov - fContact.fov) < 1.5)
        // Verify ball is tracked (direction points generally toward ball/field, never flips backward).
        const bPos = ballAt(play.ball, tMid)
        if (bPos.y > 0) assert.ok(fForward.target.y > fForward.position.y)
        battedChecks++
      }
    }
  }

  t.diagnostic(JSON.stringify({ hands: [...hands], pitchChecks, battedChecks, runnerChecks }))
  assert.equal(hands.size, 2, 'must test both left- and right-handed batters')
  assert.ok(pitchChecks > 0, 'must verify pitch framing')
  assert.ok(battedChecks > 0, 'must verify batted-ball tracking')
  assert.ok(runnerChecks > 0, 'must verify runners in corner base panels')
})

test('highPlateBackY clamps cleanly in front of tight custom backstops and keeps default perch otherwise', () => {
  assert.equal(highPlateBackY({ backY: -18.288 }), -HIGH_PLATE_MOUNT.back)
  assert.equal(highPlateBackY({ backY: -14.02 }), -HIGH_PLATE_MOUNT.back)
  assert.ok(Math.abs(highPlateBackY({ backY: -6.5 }) - -4.7) < 1e-9)
  assert.equal(resolveView('high-plate'), HIGH_PLATE_VIEW)
  assert.equal(resolveView('high-behind-plate'), HIGH_PLATE_VIEW)
})

test('side panels render sky pass and suppress inset chrome in baseCameras while preserving Broadcast insets', () => {
  const labels = [3, 1].map(() => ({
    hidden: false,
    style: {},
    setAttribute(k, v) {
      this[k] = v
    },
  }))
  const { insets } = highPlatePanels({ actors: [] }, 0, 27.432, 1280, 680)
  const views = baseCameras((camera, frustum, box, aspect) => {
    camera.copy(lens(box, aspect))
    frustum.setFromProjectionMatrix(
      new Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse),
    )
    return 2 * Math.tan((box.fov * Math.PI) / 360)
  }, labels)

  views.prepare(insets)
  assert.ok(labels.every((l) => l.hidden), 'full-panel side views hide popup inset chrome')
  const d = 27.432 / Math.SQRT2
  assert.ok(views.detail(new Sphere(new V(-d, d, 0), 1)).pixels > 0, '3B bag visible in left frustum')
  assert.ok(views.detail(new Sphere(new V(d, d, 0), 1)).pixels > 0, '1B bag visible in right frustum')

  const rendered = []
  const renderer = {
    shadowMap: { autoUpdate: true },
    setViewport(...rect) {
      this.viewport = rect
    },
    setScissor(...rect) {
      this.scissor = rect
    },
    setScissorTest(on) {
      this.scissoring = on
    },
    clearDepth() {},
    render(scene) {
      rendered.push({ scene, viewport: [...this.viewport] })
    },
  }
  const far = { scene: 'sky', camera: new PerspectiveCamera() }
  views.draw(renderer, 'main', 1280, 680, true, () => {}, far)
  // Two side panels × (sky + main) = 4 render passes, each scissored to its panel.
  assert.equal(rendered.length, 4)
  assert.deepEqual(
    rendered.map((r) => r.scene),
    ['sky', 'main', 'sky', 'main'],
  )
  assert.equal(renderer.scissoring, false)
  assert.deepEqual(renderer.viewport, [0, 0, 1280, 680])
})

test('updateHighPlateCards populates original Batter and Pitcher cards and hides cleanly when inactive', () => {
  function fakeEl(tag = 'div') {
    const el = {
      tagName: tag.toUpperCase(),
      className: '',
      textContent: '',
      hidden: false,
      dataset: {},
      children: [],
      style: {
        vars: {},
        setProperty(k, v) {
          this.vars[k] = v
        },
      },
      append(...nodes) {
        this.children.push(...nodes)
      },
      replaceChildren(...nodes) {
        this.children = [...nodes]
      },
      querySelector(sel) {
        const cls = sel.replace(/^\./, '')
        const walk = (node) => {
          for (const child of node.children ?? []) {
            if (child.className === cls) return child
            const found = walk(child)
            if (found) return found
          }
          return null
        }
        return walk(this)
      },
    }
    return el
  }
  const fakeDoc = { createElement: (tag) => fakeEl(tag) }
  const batterEl = { ...fakeEl('aside'), ownerDocument: fakeDoc }
  const pitcherEl = { ...fakeEl('aside'), ownerDocument: fakeDoc }
  const boardFrame = {
    matchup: {
      batter: { name: 'Alex Torres', position: 'RF' },
      pitcher: { name: 'Gerrit Cole', position: 'P' },
    },
    batterSlot: 3,
    batterAverage: '.312',
    batterDay: { text: '1-2, HR, 2 RBI' },
    thrown: 42,
    lastVelocity: '96 mph',
    lastPitchType: 'Four-seam',
    battingClub: '#1c2b4a',
    fieldingClub: '#b3282d',
  }

  updateHighPlateCards({
    batterEl,
    pitcherEl,
    boardFrame,
    readout: { exitText: 'Exit 104 mph · 22°' },
    visible: true,
  })
  assert.equal(batterEl.hidden, false)
  assert.equal(pitcherEl.hidden, false)
  assert.equal(batterEl.style.vars['--club'], '#1c2b4a')
  assert.equal(pitcherEl.style.vars['--club'], '#b3282d')
  assert.equal(batterEl.querySelector('.hp-name').textContent, 'Torres')
  assert.equal(batterEl.querySelector('.hp-meta').textContent, '#3 · RF')
  assert.equal(batterEl.querySelector('.hp-badge').textContent, '.312 AVG')
  assert.equal(batterEl.querySelector('.hp-stat').textContent, '1-2, HR, 2 RBI')
  assert.equal(batterEl.querySelector('.hp-extra').textContent, 'Exit 104 mph · 22°')
  assert.equal(pitcherEl.querySelector('.hp-name').textContent, 'Cole')
  assert.equal(pitcherEl.querySelector('.hp-meta').textContent, '42 pitches')
  assert.equal(pitcherEl.querySelector('.hp-stat').textContent, '96 mph · Four-seam')

  updateHighPlateCards({ batterEl, pitcherEl, boardFrame, readout: null, visible: false })
  assert.equal(batterEl.hidden, true)
  assert.equal(pitcherEl.hidden, true)
})
