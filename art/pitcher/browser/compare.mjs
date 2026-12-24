// Pictures and measurements of BASE 05 beside the viewer's own pitcher (README.md).
//   node art/pitcher/browser/compare.mjs [pictures|measure]    pictures go to out/pitcher/browser/pictures
// Both are drawn by the real viewer, in the same game at the same moment. Needs Playwright.
import { mkdirSync, readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { serve } from './serve.mjs'

const { chromium } = createRequire(import.meta.url)('playwright')
const here = dirname(fileURLToPath(import.meta.url))
const models = resolve(here, '../../../out/pitcher/browser')
const folder = resolve(models, 'pictures')
mkdirSync(folder, { recursive: true })
const { server, url } = await serve()
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })

async function open(settings, scale = 1) {
  const page = await browser.newPage({ viewport: scale > 1 ? { width: 1280, height: 860 } : { width: 960, height: 640 }, deviceScaleFactor: scale })
  page.on('pageerror', (error) => console.log('page error:', error.message))
  await page.addInitScript((s) => (window.base05 = s), settings)
  await page.goto(url)
  await page.waitForFunction(() => document.getElementById('plays').options.length && window.base05.pose, null, {
    timeout: 120_000,
  })
  await page.evaluate(() => {
    const clock = document.getElementById('time')
    const canvas = document.querySelector('canvas')
    // Draw one moment and wait until the picture is really finished.
    window.show = async (t) => {
      clock.value = t
      clock.dispatchEvent(new Event('input'))
      const from = performance.now()
      await new Promise((done) => requestAnimationFrame(() => setTimeout(done)))
      const gl = canvas.getContext('webgl2')
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4))
      return performance.now() - from
    }
  })
  return page
}

// Where to stand, from the point to look at, in metres: toward first base, the outfield, up.
const LOOKS = {
  'grip-set': { t: -0.75, at: 'hand', from: [-0.75, -0.35, 0.25], tall: 0.5 },
  'grip-release': { t: -0.004, at: 'hand', from: [-0.7, 0.3, 0.1], tall: 0.42 },
  'grip-front': { t: -0.004, at: 'hand', from: [0.1, -0.8, 0.02], tall: 0.42 },
  'grip-thumb': { t: -0.004, at: 'hand', from: [0.6, -0.35, -0.3], tall: 0.42 },
  'arm-layback': { t: -0.04, at: 'elbow', from: [-1.5, -1.1, 0.1], tall: 0.95 },
  'arm-release': { t: -0.004, at: 'elbow', from: [-1.3, -1.3, 0.1], tall: 0.95 },
  'arm-finish': { t: 0.12, at: 'elbow', from: [-1.2, -1.6, 0.2], tall: 1.1 },
  'front-knee': { t: -0.004, at: 'knee', from: [1.5, -0.9, 0.1], tall: 1.1 },
  body: { t: -0.004, at: 'pelvis', from: [-3.2, -2.6, 0.4], tall: 2.5 },
  lift: { t: -0.85, at: 'pelvis', from: [-3.2, -2.6, 0.5], tall: 2.4 },
  face: { t: -1.5, at: 'neck', from: [-0.35, -1.5, 0.15], tall: 0.62 },
}

const report = {}
async function pictures() {
const page = await open({ on: true, level: 100 }, 2)
report.throws = await page.evaluate(() => Math.sign(base05.rig.scale.x) * (base05.pose.arms[1].ballGrip !== undefined ? 1 : -1))
for (const [name, look] of Object.entries(LOOKS)) {
  await page.evaluate(({ at, from, tall }) => {
    base05.look = () => {
      const { pose, rig } = base05
      const throwing = pose.arms[1].ballGrip !== undefined ? 1 : 0
      const arm = pose.arms[throwing]
      const point = { hand: arm.hand, elbow: arm.elbow, knee: pose.legs[1 - throwing].knee, pelvis: pose.pelvis, neck: pose.neck }[at].clone()
      if (at === 'pelvis') point.z += 0.08
      if (at === 'neck') point.z += 0.14
      point.x *= rig.scale.x
      point.z += rig.position.z
      const position = point.clone().add({ x: from[0] * rig.scale.x, y: from[1], z: from[2] })
      return { position, target: point, fov: (2 * Math.atan(tall / 2 / Math.hypot(...from)) * 180) / Math.PI, near: 0.05 }
    }
  }, look)
  for (const on of [false, true]) {
    await page.evaluate(async ([on, t]) => { base05.on = on; await show(t); await show(t) }, [on, look.t])
    await page.locator('canvas').screenshot({ path: resolve(folder, `${name}-${on ? 'base05' : 'viewer'}.png`) })
  }
}
// The television view of a pitch, with the level the distance asks for.
await page.evaluate(() => { base05.look = null; base05.level = 'auto' })
for (const [name, t] of [['tv-lift', -0.85], ['tv-release', -0.004]])
  for (const on of [false, true]) {
    await page.evaluate(async ([on, t]) => { base05.on = on; await show(t); await show(t) }, [on, t])
    await page.locator('canvas').screenshot({ path: resolve(folder, `${name}-${on ? 'base05' : 'viewer'}.png`) })
    report.tv = await page.evaluate(() => ({ level: base05.drawn, pixelsPerMetre: Math.round(base05.density) }))
  }

}

async function measure() {
  const page = await open({ on: true, level: 100 })
  report.loading = await page.evaluate(() => base05.log)
  report.fingersMm = {}
  for (const t of [-0.1, -0.03])
    for (const [name, on, scale] of [['viewer', false], ['base05', true], ['base05 at its own size', true, 1]])
      report.fingersMm[`${name}, ${t} s`] = await page.evaluate(async ([on, scale, t]) => {
        Object.assign(base05, { on, scale })
        // Close enough for the viewer to draw its detailed hand.
        document.getElementById('fielder-toggle').getAttribute('aria-pressed') === 'true' || document.getElementById('fielder-toggle').click()
        document.getElementById('fielder-pick').value = 'fielder-1'
        await show(t)
        return base05.fingers()
      }, [on, scale, t])
  report.size = await page.evaluate(async () => {
    base05.scale = null
    await show(-1)
    return +base05.size.toFixed(3)
  })
  report.stretch = await page.evaluate(async () => {
    const range = {}
    for (let t = -1.2; t < 0.4; t += 0.1) {
      await show(t)
      for (const [name, value] of Object.entries(base05.stretch())) {
        const [low, high] = range[name] ?? [Infinity, 0]
        range[name] = [Math.min(low, value), Math.max(high, value)]
      }
    }
    return Object.fromEntries(Object.entries(range).map(([name, ends]) => [name, ends.map((x) => +x.toFixed(2))]))
  })
  const release = JSON.parse(readFileSync(resolve(models, 'release.json'), 'utf8'))
  report.skinWorstMm = await page.evaluate((r) => base05.skin(r), release)
  await page.close()
  // Every drawing of one windup and pitch, from a page just opened: is one much slower than the rest?
  report.drawMs = {}
  for (const [name, settings] of [['viewer', { on: false }], ['base05', { on: true }], ['base05, full detail', { on: true, level: 100 }]]) {
    const fresh = await open(settings)
    const times = await fresh.evaluate(async () => {
      const list = []
      for (let i = 0; i < 24; i++) list.push(await show(-1.6 + i / 12))
      return list
    })
    const sorted = [...times].sort((a, b) => a - b)
    report.drawMs[name] = { first: Math.round(times[0]), middle: Math.round(sorted[12]), slowest: Math.round(sorted[23]), slowestIsNumber: times.indexOf(sorted[23]) + 1 }
    await fresh.close()
  }
}

if (process.argv[2] !== 'pictures') await measure()
if (process.argv[2] !== 'measure') await pictures()
console.log(JSON.stringify(report, null, 1))
await browser.close()
await server.close()
process.exit(0)
