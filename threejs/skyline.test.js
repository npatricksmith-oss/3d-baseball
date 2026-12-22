import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import * as T from 'three'
import { cityElements, kindOf, skylineCities, skylineGeometry } from './skyline.js'

const clubs = [...Array(skylineCities).keys()]

test('each of the 30 home clubs has its own city, and other parks have none', () => {
  assert.equal(skylineCities, 30)
  const seen = new Set()
  for (const club of clubs) {
    const geometry = skylineGeometry(club)
    const position = geometry.getAttribute('position')
    assert.ok(position.count > 1000 && position.count % 3 === 0)
    assert.ok(position.array.every(Number.isFinite))
    const colors = geometry.getAttribute('color').array
    assert.ok(colors.every((c) => c >= 0 && c <= 1))
    // Built the same way every time, and unlike any other club's.
    assert.deepEqual(skylineGeometry(club).getAttribute('position').array, position.array)
    const names = cityElements(club).map((e) => e.name).join('|')
    assert.ok(!seen.has(names))
    seen.add(names)
  }
  for (const park of [255, undefined, null, -1, 30, 1.5]) assert.equal(skylineGeometry(park), null)
})

// The score box in the top-left corner, from style.css: its margins and its
// size in ems. The title strip and the two rows come to 6.7 em.
function scoreBox(width, page) {
  const css = readFileSync(new URL('./style.css', import.meta.url), 'utf8')
  const rule = css.match(/\n#scoreboard \{([^}]*)\}/)[1]
  const read = (pattern) => {
    const match = rule.match(pattern)
    assert.ok(match, `style.css #scoreboard lacks ${pattern}`)
    return match.slice(1).map(Number)
  }
  const clamp = (low, value, high) => Math.min(high, Math.max(low, value))
  const vw = width / 100, vh = page / 100
  const [small, perVw, perVh, large] = read(/font: \d+ clamp\((\d+)px, min\(([\d.]+)vw, ([\d.]+)dvh\), (\d+)px\)/)
  const font = clamp(small, Math.min(perVw * vw, perVh * vh), large)
  const [ems] = read(/width: ([\d.]+)em;/)
  const [minTop, topVh, maxTop, minLeft, leftVw, maxLeft] =
    read(/margin: clamp\((\d+)px, ([\d.]+)dvh, (\d+)px\) 0 0 clamp\((\d+)px, ([\d.]+)vw, (\d+)px\)/)
  const left = clamp(minLeft, leftVw * vw, maxLeft)
  const top = clamp(minTop, topVh * vh, maxTop)
  return { left, top, right: left + ems * font, bottom: top + 6.7 * font }
}

// Browser page sizes the owner uses: the laptop's 1280 x 800 page,
// maximised and full screen, and the 3440 x 1440 screen, maximised and
// half width; plus two common screens. The picture is the page less the
// bar above it and the controls below (217 px together).
const pages = [[1280, 690], [1280, 800], [1720, 1330], [3440, 1330], [1920, 1080], [1366, 768]]

// A level eye-height look out from just behind the catcher: the old Action
// cam pitch view, which the city layouts were tuned for. The Action cam now
// tilts down at the infield (Nathan, 2026-12-21), so it no longer shows the
// city during the pitch, but a look out from behind home still must not put
// a landmark behind the score box.
function behindHome(width, height, side) {
  const fit = Math.max(1, 1.28 / (width / height))
  const camera = new T.PerspectiveCamera(50, width / height, 1, 1e5)
  camera.up.set(0, 0, 1)
  camera.position.set(-0.18 * side, -4.45 * fit, 2.02)
  camera.lookAt(0.14 * side, 18, 2.15)
  camera.updateMatrixWorld()
  return camera
}

function onScreen(camera, width, height, point) {
  const v = point.clone().project(camera)
  return { x: ((v.x + 1) / 2) * width, y: ((1 - v.y) / 2) * height, ahead: v.z < 1 }
}

test('seen from behind home, no landmark stands behind the score box', () => {
  const hidden = []
  let checked = 0
  for (const club of clubs) {
    const geometry = skylineGeometry(club)
    const position = geometry.getAttribute('position')
    // Long mountain ranges and hill lines are the horizon itself and may
    // pass behind it. Every tower, bridge, monument and peak must not.
    const landmarks = geometry.userData.parts.filter((p) => p.kind === 'landmark' || p.kind === 'land')
    assert.ok(landmarks.length >= 8)
    for (const [width, page] of pages) {
      const height = page - 217
      const box = scoreBox(width, page)
      for (const side of [-1, 1]) {
        const camera = behindHome(width, height, side)
        const point = new T.Vector3()
        for (const part of landmarks) {
          checked++
          for (let i = part.start; i < part.start + part.count; i++) {
            const { x, y, ahead } = onScreen(camera, width, height, point.fromBufferAttribute(position, i))
            if (ahead && x > box.left && x < box.right && y > box.top && y < box.bottom) {
              hidden.push(`club ${club} ${part.name} at ${width}x${page}`)
              break
            }
          }
        }
      }
    }
  }
  assert.ok(checked > 0)
  assert.deepEqual(hidden, [])
})

test('each city rises above the outfield from behind home', () => {
  for (const club of clubs) {
    const geometry = skylineGeometry(club)
    const position = geometry.getAttribute('position')
    const elements = cityElements(club)
    const buildings = new Set(['Box', 'Slab', 'TowerSpire', 'Stepped', 'Cylinder', 'Pyramid', 'Needle', 'Arch', 'Dome'])
    const landmarks = elements.filter((e) => kindOf(e) === 'landmark' && buildings.has(e.shape))
    const tallest = landmarks.reduce((a, b) => (b.height > a.height ? b : a))
    const part = geometry.userData.parts.find((p) => p.name === tallest.name && p.kind === 'landmark')
    for (const [width, page] of pages) {
      const height = page - 217
      for (const side of [-1, 1]) {
        const camera = behindHome(width, height, side)
        let top = null
        const point = new T.Vector3()
        for (let i = part.start; i < part.start + part.count; i++) {
          const p = onScreen(camera, width, height, point.fromBufferAttribute(position, i))
          if (!top || p.y < top.y) top = p
        }
        // The tallest landmark is in the picture and well above the
        // horizon, where the stands and the tree line cannot hide it.
        assert.ok(top.ahead && top.x > 0 && top.x < width, `club ${club} ${tallest.name} is out of the picture at ${width}x${page} side ${side}: ${JSON.stringify(top)}`)
        assert.ok(top.y > 0 && top.y < height * 0.36, `club ${club} ${tallest.name} is too low at ${width}x${page}`)
      }
    }
  }
})

test('night lights stay on offices, streets and bridge decks in every city', () => {
  let bridges = 0
  for (const club of clubs) {
    const geometry = skylineGeometry(club)
    const lights = geometry.getAttribute('cityLight')
    assert.equal(lights.count, geometry.getAttribute('position').count)
    assert.ok(lights.array.every(Number.isFinite))
    assert.deepEqual(lights.array, skylineGeometry(club).getAttribute('cityLight').array)
    const crossings = cityElements(club).filter(e => e.shape.endsWith('Bridge'))
    const seen = new Set()
    for (const { name, kind, start, count } of geometry.userData.parts) {
      const modes = new Set()
      for (let i = start; i < start + count; i += 3) {
        const mode = lights.getZ(i)
        assert.equal(lights.getZ(i + 1), mode)
        assert.equal(lights.getZ(i + 2), mode)
        modes.add(mode)
        seen.add(mode)
      }
      if (['water', 'land', 'horizon', 'bank'].includes(kind)) assert.deepEqual([...modes], [0])
      if (crossings.some(e => e.name === name)) {
        bridges++
        assert.ok(modes.has(2) && modes.has(4), name)
      }
    }
    assert.ok(seen.has(1) && seen.has(3), 'office and street lights for club ' + club)
  }
  assert.ok(bridges > 0)
})
