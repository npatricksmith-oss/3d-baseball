// Take pictures of flagged moments in a running viewer. Used by bin/play_reports.py.
// Reads one JSON job on stdin: { url, shots: [{ link, picture, times: [{ offset, file }] }] }.
// Prints one JSON line per shot: { label, moments: [{ file, t }] } or { error }.
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'

let chromium
try {
  // A plain require also finds a globally installed Playwright through NODE_PATH.
  ;({ chromium } = createRequire(import.meta.url)('playwright'))
} catch {
  console.error('Playwright is missing. Install it once with: npm install -g playwright')
  process.exit(2)
}

const job = JSON.parse(readFileSync(0, 'utf8'))
const browser = await chromium.launch({
  executablePath: process.env.BB_CHROMIUM || undefined,
  args: ['--enable-unsafe-swiftshader'],
})
const base = { width: 1600, height: 900 }

// Give the 3D view the shape of the flagged picture, so the camera frames the same field.
async function matchShape(page, picture) {
  const data = 'data:image/*;base64,' + readFileSync(picture).toString('base64')
  const height = await page.evaluate(async (src) => {
    const image = new Image()
    image.src = src
    await image.decode()
    const { width, height } = document.querySelector('canvas').getBoundingClientRect()
    return Math.round(innerHeight + (width * image.naturalHeight) / image.naturalWidth - height)
  }, data)
  await page.setViewportSize({ width: base.width, height: Math.min(2400, Math.max(300, height)) })
}

async function take(shot) {
  const page = await browser.newPage({ viewport: base })
  try {
    page.setDefaultTimeout(120_000)
    await page.goto(new URL(shot.link, job.url).href)
    // The page hides its loading notice when the game is on screen. An older viewer calls it `status`.
    const ready = await page.waitForFunction(() => {
      const notice = document.getElementById('replay-alert') ?? document.getElementById('status')
      if (notice?.classList.contains('is-error')) return { problem: notice.textContent.replace(/\s+/g, ' ').trim() }
      return (!notice || notice.hidden) && document.getElementById('plays').options.length > 0 && {}
    })
    const { problem } = await ready.jsonValue()
    if (problem) throw new Error(problem)
    // The note of a saved play was not on Nathan's screen.
    await page.addStyleTag({ content: '#saved-note { display: none !important }' })
    if (shot.picture) await matchShape(page, shot.picture)
    const label = await page.evaluate(() => document.getElementById('plays').selectedOptions[0]?.textContent ?? '')
    const start = await page.evaluate(() => document.getElementById('time').valueAsNumber)
    const moments = []
    for (const { offset, file } of shot.times) {
      const t = await page.evaluate(async (at) => {
        const time = document.getElementById('time')
        time.value = at
        time.dispatchEvent(new Event('input'))
        // Two frames: the seek draws on the first one.
        await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
        return time.valueAsNumber
      }, start + offset)
      const clip = await page.locator('canvas').boundingBox()
      await page.screenshot({ path: file, clip })
      moments.push({ file, t })
    }
    return { label, moments }
  } finally {
    await page.close()
  }
}

try {
  for (const shot of job.shots) {
    let result
    try {
      result = await take(shot)
    } catch (error) {
      result = { error: String(error.message).split('\n')[0] }
    }
    console.log(JSON.stringify(result))
  }
} finally {
  await browser.close()
}
