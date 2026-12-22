import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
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
  world.add(fieldLights(park), trees)
  const dome = skyDome()
  const lights = parkLighting(scene, world, park, dome)
  for (const night of [false, true, false]) {
    lights.update(night, false, 2.4)
    assert.equal(trees.material.color.getHex(), night ? 0x384765 : 0xffffff)
    lights.focus(false, { x: 1, y: 21 }, 45)
    const beams = scene.children.filter(o => o.isDirectionalLight && o.visible)
    assert.equal(beams.length, night ? 6 : 1)
    assert.equal(beams.filter(l => l.castShadow).length, night ? 2 : 1)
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
