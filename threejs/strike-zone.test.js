import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { STRIKE_ZONE, createStrikeZone, strikeZoneVisible } from './strike-zone.js'

const approx = (actual, expected, tol = 1e-6, label = '') =>
  assert.ok(Math.abs(actual - expected) < tol, `${label}: expected ${expected}, got ${actual}`)

test('strike zone uses fixed regulation MLB dimensions', () => {
  // Home plate width is 17 in (0.4318 m); midpoint is 8.5 in from the front edge.
  approx(STRIKE_ZONE.width, 17 * 0.0254, 1e-6, 'width')
  approx(STRIKE_ZONE.halfWidth, 8.5 * 0.0254, 1e-6, 'halfWidth')
  approx(STRIKE_ZONE.plateY, 8.5 * 0.0254, 1e-6, 'plateY')

  // 2026 MLB ABS ratios (27%–53.5%) at a standard 6'2" (74 in) height.
  approx(STRIKE_ZONE.bottom, 0.27 * 74 * 0.0254, 1e-6, 'bottom')
  approx(STRIKE_ZONE.top, 0.535 * 74 * 0.0254, 1e-6, 'top')
  approx(STRIKE_ZONE.height, STRIKE_ZONE.top - STRIKE_ZONE.bottom, 1e-6, 'height')
  assert.equal(Object.isFrozen(STRIKE_ZONE), true)
})

test('strike zone shows only in Broadcast pitch view when enabled and card is hidden', () => {
  assert.equal(strikeZoneVisible(true, 'broadcast-pitch', false), true)
  assert.equal(strikeZoneVisible(false, 'broadcast-pitch', false), false)
  assert.equal(strikeZoneVisible(true, 'broadcast-pitch', true), false)

  for (const mode of [
    'broadcast-high',
    'broadcast-base',
    'broadcast-coach',
    'action',
    'stands-lf',
    'stands-home',
    'stands-rf',
    'birds-eye',
  ]) {
    assert.equal(strikeZoneVisible(true, mode, false), false, mode)
  }
})

test('createStrikeZone builds a subtle white 4-edge border over the plate midpoint', () => {
  const world = new T.Group()
  const zone = createStrikeZone(world)

  assert.equal(zone.parent, world)
  assert.equal(zone.visible, false)
  assert.equal(zone.children.length, 4)

  const byName = Object.fromEntries(zone.children.map((c) => [c.name, c]))
  assert.ok(byName['strike-zone-top'])
  assert.ok(byName['strike-zone-bottom'])
  assert.ok(byName['strike-zone-left'])
  assert.ok(byName['strike-zone-right'])

  for (const edge of zone.children) {
    assert.equal(edge.material.color.getHex(), 0xffffff)
    assert.equal(edge.material.transparent, true)
    assert.ok(edge.material.opacity > 0 && edge.material.opacity < 1)
    assert.equal(edge.position.y, STRIKE_ZONE.plateY)
  }

  approx(byName['strike-zone-top'].position.z, STRIKE_ZONE.top)
  approx(byName['strike-zone-bottom'].position.z, STRIKE_ZONE.bottom)
  approx(byName['strike-zone-left'].position.x, -STRIKE_ZONE.halfWidth)
  approx(byName['strike-zone-right'].position.x, STRIKE_ZONE.halfWidth)
})
