import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { gameWeather } from './weather.js'
import { fieldWeather } from './field-weather.js'

function conditions(towardDeg, windMph = 10, rain = false, elevationFt = 0) {
  return gameWeather({ weather: { tempF: 62, windMph, towardDeg, rain }, elevationFt })
}

function parkScene() {
  const world = new T.Group()
  const fence = Array.from({ length: 101 }, (_, i) => [i - 50, 100])
  const draw = fieldWeather(world, { fence })
  const flags = world.children.filter(child => child.geometry.type === 'PlaneGeometry')
  assert.equal(flags.length, 3)
  return { world, flags, draw }
}

test('flags and score agree on where wind blows as seen from home', () => {
  const { flags, draw } = parkScene()
  for (const [degrees, name, x, y] of [
    [0, 'out to center', 0, 1], [45, 'out to right', 1, 1],
    [90, 'across to right', 1, 0], [135, 'in from left', 1, -1],
    [180, 'in from center', 0, -1], [225, 'in from right', -1, -1],
    [270, 'across to left', -1, 0], [315, 'out to left', -1, 1],
  ]) {
    const weather = conditions(degrees)
    assert.equal(weather.label, '62°F · 10 mph ' + name)
    assert.ok(Math.abs(Math.hypot(weather.x, weather.y) - 4.4704) < 1e-8)
    draw(weather, 0.5)
    for (const flag of flags) {
      assert.ok(flag.position.y > 100)
      const pos = flag.geometry.attributes.position
      const tip = new T.Vector3().fromBufferAttribute(pos, pos.count - 1).applyQuaternion(flag.quaternion)
      assert.ok(tip.x * x + tip.y * y > 3)
      assert.ok(Math.abs(tip.x * y - tip.y * x) < 0.8)
    }
  }
  assert.match(conditions(337).label, /out to left/)
  assert.match(conditions(338).label, /out to center/)
})

test('weather needs a recording, and only high parks get an elevation', () => {
  assert.equal(gameWeather({ elevationFt: 5200 }), null)
  assert.equal(gameWeather({ weather: { windMph: 5 } }), null)
  assert.equal(conditions(270, 0, false, 2999).label, '62°F · Calm')
  assert.equal(conditions(0, 0, true, 3000).label, '62°F · Calm · Rain · 3,000 ft')
})

test('rain and cloth follow seeks and switching between league and exhibition games', () => {
  const { world, flags, draw } = parkScene()
  const wet = conditions(227, 16, true)
  const calm = conditions(90, 0)
  const pose = () => flags.map(f => f.geometry.attributes.position.array.slice())
  draw(calm, 0)
  const still = pose()
  draw(calm, 1)
  assert.deepEqual(pose(), still)
  assert.ok(!world.children.some(o => o.isLineSegments))
  draw(wet, -0.5)
  const before = pose()
  const drops = world.children.find(o => o.isLineSegments)
  const { time, wind } = drops.material.uniforms
  assert.deepEqual(wind.value.toArray(), [wet.x, wet.y])
  draw(wet, 1.75)
  assert.notDeepEqual(pose(), before)
  assert.equal(time.value, 1.75)
  draw(null, 0)
  assert.ok(world.children.every(o => !o.visible))
  draw(calm, 0)
  assert.ok(!drops.visible && flags.every(f => f.visible))
  assert.deepEqual(pose(), still)
  draw(wet, -0.5)
  assert.ok(drops.visible)
  assert.equal(time.value, -0.5)
  assert.deepEqual(pose(), before)
  assert.equal(world.children.filter(o => o.isLineSegments).length, 1)
})

test('a game with a start time is shown in the light it was played in', () => {
  const at = (firstPitchMin, more) =>
    gameWeather({ weather: { tempF: 70, windMph: 0, towardDeg: 0, rain: false, firstPitchMin, ...more } })
  assert.deepEqual([at(13 * 60 + 10).night, at(16 * 60 + 5).night, at(18 * 60 + 40).night], [false, false, true])
  assert.equal(at(13 * 60 + 10, { sunny: true }).label, '70°F · Calm · Sunny')
  assert.equal(at(19 * 60 + 5, { sunny: true }).label, '70°F · Calm')
  assert.equal(at(13 * 60 + 10, { sunny: true, rain: true }).label, '70°F · Calm · Rain')
  // An older replay, or a game with no start time.
  for (const none of [undefined, 0]) assert.deepEqual([at(none).firstPitch, at(none).night], [null, null])
})
