import { swingTiming } from './swing.js'
import { createScene } from './scene.js'

const byId = (id) => document.getElementById(id)
const list = byId('plays'),
  time = byId('time'),
  toggle = byId('toggle')
const speed = byId('speed'),
  view = byId('view')
const status = document.querySelector('[role=alert]')

async function start() {
  const response = await fetch('./replay.json')
  if (!response.ok)
    throw new Error('Run npm run export to generate the replay.')
  const data = await response.json()
  const render = createScene(document.querySelector('canvas'), data)
  byId('seed').textContent = 'SEED ' + data.seed
  data.plays.forEach((p, i) =>
    list.add(new Option('#' + p.index + ' · ' + p.summary, i)),
  )
  const example = data.plays.findIndex(
    (p) => Number(data.seed) === 1 && p.index === 13,
  )
  if (example >= 0) list.selectedIndex = example
  let play, t, last, running, pending
  function schedule() {
    if (!pending) pending = requestAnimationFrame(frame)
  }
  function run(on) {
    running = on
    toggle.textContent = on ? 'Pause' : t >= play.duration ? 'Replay' : 'Play'
    last = performance.now()
    schedule()
  }
  function select() {
    play = data.plays[list.value]
    time.max = play.duration
    byId('mph').textContent = Math.round(play.speed * 2.23694) + ' mph'
    t = 0
    const timing = swingTiming(play)
    byId('contact').disabled = !timing
    byId('contact').onclick = () => {
      t = timing.contact
      run(false)
    }
    run(view.value !== 'side')
  }
  list.onchange = select
  toggle.onclick = () => {
    if (t >= play.duration) t = 0
    run(!running)
  }
  time.oninput = () => {
    t = time.valueAsNumber
    run(false)
  }
  function frame(now) {
    pending = null
    if (running) {
      t = Math.min(
        play.duration,
        t + (Math.max(0, now - last) * speed.value) / 1000,
      )
      if (t >= play.duration) run(false)
    }
    last = now
    time.value = t
    byId('clock').textContent = t.toFixed(2) + 's'
    render(play, t, view.value)
    if (running) schedule()
  }
  select()
  view.onchange = schedule
  window.addEventListener('resize', schedule)
  status.hidden = true
}

start().catch((error) => {
  status.textContent = error.message
})
