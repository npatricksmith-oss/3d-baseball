import assert from 'node:assert/strict'
import test from 'node:test'
import { Box3, Color, Group, Vector3 as V } from 'three'
import { dugoutSpecs, onDeckCircle } from './dugouts.js'
import {
  MAT_BASE_Z,
  MAT_TOP_Z,
  ON_DECK_RADIUS,
  buildOnDeckCircles,
  onDeckBattingTeam,
  onDeckBranding,
} from './on-deck.js'
import { exportReplay, wholeGames } from './replay-fixtures.js'
import { asDrawn } from './bat-hold.js'
import { onDeck, onDeckMan, sendBack, sendToPlate } from './hitter-walk.js'
import { breakPose, isSideChange, sideChangePlan } from './side-change.js'
import { moverMotion } from './change-steps.js'

const FT = 0.3048

function worldBox(obj) {
  const box = new Box3()
  obj.traverse((child) => {
    if (!child.isMesh) return
    const pos = child.geometry.attributes.position
    for (let i = 0; i < pos.count; i++) {
      box.expandByPoint(new V().fromBufferAttribute(pos, i).applyMatrix4(child.matrixWorld))
    }
  })
  assert.ok(!box.isEmpty(), obj.name)
  return box
}

function verticesOf(obj) {
  const pts = []
  obj.traverse((child) => {
    if (!child.isMesh) return
    const pos = child.geometry.attributes.position
    for (let i = 0; i < pos.count; i++) {
      pts.push(new V().fromBufferAttribute(pos, i).applyMatrix4(child.matrixWorld))
    }
  })
  return pts
}

test('on-deck mats and equipment fit every club park, Cedar Hollow, and legacy parks', () => {
  for (const id of [...Array(30).keys(), undefined, 'legacy']) {
    const park = id === 'legacy' ? {} : exportReplay(1, null, id).park
    const label = id === 'legacy' ? 'legacy' : park.name
    const parent = new Group()
    const update = buildOnDeckCircles(parent, park)
    parent.updateMatrixWorld(true)

    const root = parent.getObjectByName('on-deck-circles')
    assert.ok(root, label)
    const specs = dugoutSpecs(park)
    const awaySpot = onDeckCircle(0, park)
    const homeSpot = onDeckCircle(1, park)
    assert.ok(Math.abs(awaySpot.x + homeSpot.x) < 1e-4, `${label} symmetry x`)
    assert.ok(Math.abs(awaySpot.y - homeSpot.y) < 1e-4, `${label} symmetry y`)

    for (const team of [0, 1]) {
      const d = specs[team]
      const spot = team ? homeSpot : awaySpot
      const circle = root.getObjectByName(team ? 'on-deck-home' : 'on-deck-away')
      assert.ok(circle, `${label} circle ${team}`)
      assert.ok(circle.position.distanceTo(spot) < 1e-4, `${label} position ${team}`)

      // Right-handed local frame with +Y pointing outward toward the dugout curb.
      const xAxis = new V(1, 0, 0).applyQuaternion(circle.quaternion)
      const yAxis = new V(0, 1, 0).applyQuaternion(circle.quaternion)
      const zAxis = new V(0, 0, 1).applyQuaternion(circle.quaternion)
      assert.ok(xAxis.clone().cross(yAxis).dot(zAxis) > 0.999, `${label} right-handed basis ${team}`)
      assert.ok(yAxis.dot(d.out) > 0.999, `${label} +Y toward dugout ${team}`)

      // Placement: 37 ft from home, not clamped 28-30 ft behind plate on wide parks.
      const distHome = Math.hypot(spot.x, spot.y)
      assert.ok(Math.abs(distHome - 37 * FT) < 0.05, `${label} distHome=${(distHome / FT).toFixed(2)} ft`)
      assert.ok(spot.y >= -12 * FT && spot.y <= 0, `${label} y=${(spot.y / FT).toFixed(2)} ft`)

      // Clearances from home-plate dirt circle, foul line, and dugout curb.
      const side = team ? 1 : -1
      const c = (side * spot.x - spot.y) / Math.SQRT2
      const clear = (Math.abs(d.plateOrigin.x) - d.plateOrigin.y) / Math.SQRT2
      assert.ok(distHome - ON_DECK_RADIUS > 13 * FT, `${label} clears home dirt circle`)
      assert.ok(c - ON_DECK_RADIUS > 15 * FT, `${label} stays well in foul territory`)
      assert.ok(clear - c - ON_DECK_RADIUS > 2.5, `${label} clears dugout curb`)

      // Mat dimensions: 5 ft diameter, beveled edge flush in turf, low-profile top.
      const face = circle.getObjectByName('on-deck-face')
      const mat = circle.getObjectByName('on-deck-mat')
      assert.ok(face && mat, `${label} mat parts`)
      face.geometry.computeBoundingSphere()
      assert.ok(Math.abs(face.geometry.boundingSphere.radius - ON_DECK_RADIUS) < 0.01, `${label} 5-ft face`)
      assert.ok(Math.abs(ON_DECK_RADIUS * 2 - 5 * FT) < 1e-4, `${label} 5-ft diameter`)
      const matBox = worldBox(mat)
      assert.ok(matBox.min.z <= MAT_BASE_Z + 0.001, `${label} mat bottom rests in turf (${matBox.min.z})`)
      assert.ok(matBox.max.z >= MAT_TOP_Z && matBox.max.z <= 0.01, `${label} mat top low-profile (${matBox.max.z})`)

      // Equipment cluster: strictly outside mat, grounded, low-profile.
      const gear = circle.getObjectByName('on-deck-equipment')
      assert.ok(gear, `${label} equipment ${team}`)
      assert.equal(gear.visible, false, `${label} equipment starts hidden`)
      const gearPts = verticesOf(gear)
      assert.ok(gearPts.length > 50, `${label} equipment has geometry`)
      const gearBox = worldBox(gear)
      const gearCenter = gearBox.getCenter(new V())

      for (const p of gearPts) {
        const radial = Math.hypot(p.x - spot.x, p.y - spot.y)
        assert.ok(radial > ON_DECK_RADIUS + 0.08, `${label} gear outside mat (${radial.toFixed(3)} m)`)
        assert.ok(Math.hypot(p.x, p.y) > 13 * FT, label)
        const pFoul = (side * p.x - p.y) / Math.SQRT2
        assert.ok(pFoul > 15 * FT, label)
        assert.ok(clear - pFoul > 3.14, `${label} gear clears dirt and dark edge (${(clear - pFoul).toFixed(2)} m)`)
      }
      assert.ok(gearCenter.y < spot.y - ON_DECK_RADIUS, `${label} gear toward backstop`)
      assert.ok(gearBox.min.z >= -0.015 && gearBox.min.z <= 0.005, `${label} gear grounded (${gearBox.min.z})`)
      assert.ok(gearBox.max.z <= 0.1, `${label} gear stays low-profile (${gearBox.max.z})`)
    }

    // Exercise update toggle.
    update(0)
    assert.equal(root.getObjectByName('on-deck-away').getObjectByName('on-deck-equipment').visible, true)
    assert.equal(root.getObjectByName('on-deck-home').getObjectByName('on-deck-equipment').visible, false)
    update(1)
    assert.equal(root.getObjectByName('on-deck-away').getObjectByName('on-deck-equipment').visible, false)
    assert.equal(root.getObjectByName('on-deck-home').getObjectByName('on-deck-equipment').visible, true)
    update(null)
    assert.equal(root.getObjectByName('on-deck-away').getObjectByName('on-deck-equipment').visible, false)
    assert.equal(root.getObjectByName('on-deck-home').getObjectByName('on-deck-equipment').visible, false)
  }
})

test('equipment shows only for the batting team and clears during half-inning changes', async () => {
  const [{ plays, park }] = await wholeGames([1])
  const topPlay = plays.find((p) => p.pitch?.before?.top === true)
  const bottomPlay = plays.find((p) => p.pitch?.before?.top === false)
  assert.ok(topPlay && bottomPlay, 'need both top and bottom inning plays')
  assert.equal(onDeckBattingTeam(topPlay, null, 0), 0)
  assert.equal(onDeckBattingTeam(bottomPlay, null, 0), 1)

  let foundChange = 0
  for (let i = 1; i < plays.length; i++) {
    const plan = sideChangePlan(plays[i - 1], plays[i], park)
    if (!plan) continue
    foundChange++
    const prev = plays[i - 1]
    assert.equal(onDeckBattingTeam(prev, plan, prev.duration - 0.1), plan.prevBatting)
    assert.equal(onDeckBattingTeam(prev, plan, prev.duration + 0.05), null)
    if (plan.walkUpAt > 0.2) {
      assert.equal(onDeckBattingTeam(prev, plan, prev.duration + plan.walkUpAt - 0.05), null)
    }
    assert.equal(onDeckBattingTeam(prev, plan, prev.duration + plan.walkUpAt + 0.05), plan.nextBatting)
  }
  assert.ok(foundChange > 0, 'expected at least one half-inning side change')
})

test('branding falls back gracefully and repeated updates are idempotent', () => {
  const withKit = onDeckBranding(
    { name: 'Harlem Yard Park', wallColor: 0x1c2b4a },
    [
      { cap: '#b52d29', trim: '#ffd24a', initial: 'B' },
      { cap: '#1c2b4a', trim: '#3a6ea5', initial: 'N' },
    ],
  )
  assert.deepEqual(withKit, { key: '#1c2b4a|#3a6ea5|N', primary: '#1c2b4a', accent: '#3a6ea5', initial: 'N' })

  const fromPark = onDeckBranding({ name: 'Charles Bend Park', wallColor: 0x1f5a3a })
  assert.deepEqual(fromPark, { key: '#1f5a3a|#e8c45a|C', primary: '#1f5a3a', accent: '#e8c45a', initial: 'C' })

  const legacy = onDeckBranding({})
  assert.deepEqual(legacy, { key: '#163d43|#e8c45a|B', primary: '#163d43', accent: '#e8c45a', initial: 'B' })

  const parent = new Group()
  const update = buildOnDeckCircles(parent, { name: 'Test Park', wallColor: 0x163d43 })
  const face = parent.getObjectByName('on-deck-home').getObjectByName('on-deck-face')
  const version0 = face.material.version
  update(1, undefined)
  assert.equal(face.material.version, version0, 'same branding does not rebuild material')
  update(0, [{ cap: '#111111' }, { cap: '#8a1f2d', trim: '#d9b24c', initial: 'P' }])
  for (const circle of update.group.children) {
    const gear = circle.getObjectByName('on-deck-equipment')
    const colors = gear.children[0].geometry.attributes.color
    const palette = new Set()
    for (let i = 0; i < colors.count; i++) palette.add(new Color().fromBufferAttribute(colors, i).getHexString())
    assert.ok(palette.has('d9b24c') && !palette.has('e8c45a'), 'sleeve follows home trim')
  }
  assert.ok(face.material.version > version0, 'new branding updates material')
  assert.equal(face.material.color.getHexString(), '8a1f2d', 'headless fallback uses new primary color')
})

test('visible gear clears walkers and carried bats on both sides in every park', async () => {
  const [{ plays }] = await wholeGames([1])
  // Exercise both directions and the delayed seventh-inning walk-up.
  const changes = plays.flatMap((play, i) =>
    isSideChange(play, plays[i + 1]) && onDeckMan(plays, i + 1)?.play ? [i] : [])
  const failures = []
  for (const id of [...Array(30).keys(), undefined]) {
    const park = exportReplay(1, null, id).park
    const update = buildOnDeckCircles(new Group(), park)
    update.group.updateMatrixWorld(true)
    const seen = new Set()
    for (const i of changes) {
      const prev = plays[i]
      const next = plays[i + 1]
      const following = onDeck(plays, i + 1, next, park)
      const plan = sideChangePlan(prev, next, park, { following })
      const team = onDeckBattingTeam(prev, plan, prev.duration + plan.walkUpAt + 0.01)
      update(team)
      const gear = update.group.children[team].getObjectByName('on-deck-equipment')
      assert.ok(gear.visible)
      seen.add(team)
      if (prev.pitch.before.top && prev.pitch.before.inning === 7 && plan.walkUpAt >= 26) seen.add('stretch')
      // Use the tight box in the gear's own frame. Project bodies and
      // shoes onto the turf, but allow a raised bat to pass overhead.
      const local = gear.matrixWorld.clone().invert()
      const box = new Box3().setFromPoints(verticesOf(gear).map(p => p.applyMatrix4(local)))
      const gap = p => box.distanceToPoint(p.clone().applyMatrix4(local).setZ(0))
      // Also check a mid-inning return and walk-up with the equipment still out.
      const options = { deck: following, movers: [], depart: 0, ahead: next.duration, park }
      const back = sendBack(options)
      const up = sendToPlate({ ...options, actor: following.actor, next: onDeckMan(plays, i + 1).play })
      for (const m of [...plan.movers, back, up]) {
        let body = Infinity, foot = Infinity, bat = Infinity
        const start = m === back || m === up ? m.depart : Math.max(plan.walkUpAt, m.depart)
        for (let t = start; t <= m.arrive; t += 1 / 30) {
          const { position } = moverMotion(m, t)
          if (gap(position) > 2) continue
          const pose = asDrawn(breakPose(m, t, plan))
          body = Math.min(body, gap(position), gap(pose.pelvis))
          for (const leg of pose.legs) foot = Math.min(foot, gap(leg.ankle))
          if (pose.carriedBat) {
            const { position, rotation } = pose.carriedBat
            for (let j = 0; j <= 22; j++) {
              const point = new V(j * 0.04, 0, 0).applyQuaternion(rotation).add(position)
              bat = Math.min(bat, box.distanceToPoint(point.applyMatrix4(local)))
            }
          }
        }
        // Allow for torso width, the full cleat from the ankle, and the
        // barrel radius plus space between samples along the bat.
        if (body < 0.35 || foot < 0.3 || bat < 0.09)
          failures.push([park.name, team, m.kind, body, foot, bat].join(' '))
      }
    }
    assert.deepEqual(seen, new Set([0, 1, 'stretch']))
  }
  assert.equal(failures.length, 0, failures.join('\n'))
})
