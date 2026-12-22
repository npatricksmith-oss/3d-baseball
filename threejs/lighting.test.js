import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { nightGround } from './field.js'
import { skyline } from './skyline.js'
import { fieldLights } from './stands.js'
import { skyDome, parkLighting } from './lighting.js'
import { readFileSync } from 'node:fs'

test('switching the sky preserves time and lights every bank with cross shadows', () => {
  const { park } = JSON.parse(readFileSync('public/replay.json'))
  const scene = new T.Scene()
  scene.fog = new T.Fog(0)
  const world = new T.Group()
  const trees = new T.Mesh()
  trees.name = 'outer-trees'
  const ground = nightGround(park)
  const daylight = trees.material
  world.add(fieldLights(park), trees, ground)
  const dome = skyDome()
  const city = skyline(0)
  const lights = parkLighting(scene, world, park, dome, city)
  for (const night of [false, true, false]) {
    lights.update(night, false, 2.4)
    assert.equal(trees.material.color.getHex(), night ? 0x182642 : 0xffffff)
    assert.equal(ground.visible, night)
    assert.equal(city.material.uniforms.night.value, night)
    assert.equal(trees.material === daylight, !night)
    assert.equal(world.getObjectsByProperty('name', 'floodlight-glow').length, 6)
    assert.equal(world.getObjectByName('floodlight-glow').material.visible, night)
    lights.focus(false, { x: 1, y: 21 }, 45)
    const beams = scene.children.filter(o => o.isDirectionalLight && o.visible)
    assert.equal(beams.length, night ? 6 : 1)
    assert.equal(beams.filter(l => l.castShadow).length, night ? 2 : 1)
    if (night) {
      const down = beams.reduce((sum, b) =>
        sum + b.intensity * b.position.clone().sub(b.target.position).normalize().y, 0)
      assert.ok(down > 3, 'direct light on the diamond')
      for (const b of beams.filter(l => l.castShadow)) {
        const direct = b.intensity * b.position.clone().sub(b.target.position).normalize().y
        assert.ok(direct / down > .36 && direct / down < .42, 'each shadow removes a little over one third of the light')
      }
      assert.ok(dome.material.uniforms.horizon.value.b < .03)
    }
    let lenses = 0
    world.traverse(o => {
      if (!o.userData.isLightLens) return
      lenses++
      assert.equal(o.material.emissiveIntensity > 0, night)
    })
    assert.equal(lenses, 168)
    const u = dome.material.uniforms
    assert.equal(u.time.value, 2.4)
    for (const c of [u.high, u.cloud, u.horizon]) assert.ok(c.value.g < .65)
  }
  lights.dispose()
})

test('the night ground darkens both sides outside the seats and leaves the field open', () => {
  const { park } = JSON.parse(readFileSync('public/replay.json'))
  for (const layout of [park, { ...park, foulWalls: undefined }]) {
    const ground = nightGround(layout)
    ground.updateMatrixWorld()
    function covered(x, y) {
      const ray = new T.Raycaster(new T.Vector3(x, y, 10), new T.Vector3(0, 0, -1))
      return ray.intersectObject(ground).length > 0
    }
    for (const [x, y] of [[0, 0], [0, park.mound], ...layout.fence]) assert.ok(!covered(x, y))
    for (const [x, y] of [[-92, 40], [92, 40], [0, 158], [0, -60]]) assert.ok(covered(x, y))
  }
})
