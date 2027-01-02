import { evidence } from './physical-play.js'

const mm = v => v == null || !Number.isFinite(v) ? 'n/a' : Math.abs(v) < 0.0000005 ? '0.000' : (v * 1000).toFixed(3)
const seconds = t => t.toFixed(6) + ' s'

export function firstBasePanel({ select, seek, schedule, now }) {
  const el = id => document.getElementById(id)
  const races = el('first-races'), panel = el('first-review'), jumps = el('first-events')
  const angle = el('first-angle'), reveal = el('first-call'), readout = el('first-gaps')
  const measuredBox = el('first-measured')
  const urlMeasured = new URLSearchParams(location.search).get('measured') === '1'
  if (measuredBox) measuredBox.checked = urlMeasured
  let current, blind, index

  function reset(data) {
    races.replaceChildren(new Option('Inspect first base…', ''))
    data.plays.forEach((play, i) => {
      if (!evidence(play)) return
      const before = play.pitch?.before
      const where = before ? (before.top ? 'Top ' : 'Bottom ') + before.inning + ' · ' : ''
      races.add(new Option(where + 'Pitch ' + (play.physicalFirst.pitch + 1), i))
    })
    races.hidden = races.length === 1
  }

  function hide() {
    panel.hidden = true
    races.value = ''
    document.body.classList.remove('first-blind')
    blind = false
    schedule()
  }

  function changed(play, i) {
    hide()
    index = i
    current = evidence(play)
    const note = el('first-evidence')
    note.hidden = !!current
    note.textContent = play.physicalFirst ? 'Incomplete or unsupported first-base evidence · reconstructed' :
      'Reconstructed poses · no measured first-base contact data'
  }

  function showCall(show) {
    blind = !show
    document.body.classList.toggle('first-blind', blind)
    reveal.textContent = blind ? 'Show call' : 'Hide call'
    el('first-result').textContent = blind ? '' : current.call ?? 'No call on this attempt'
    schedule()
  }

  races.onchange = () => {
    if (!races.value) return hide()
    const i = Number(races.value)
    select(i)
    if (!current) return
    races.value = String(index)
    panel.hidden = false
    showCall(false)
    angle.value = 'side'
    jumps.replaceChildren(...current.events.map(([t, label], n) => new Option(label + ' · ' + seconds(t), n)))
    const at = current.hit?.t ?? current.missed ?? current.release
    jumps.selectedIndex = current.events.findIndex(([t]) => t === at)
    seek(at)
  }
  jumps.onchange = () => seek(current.events[jumps.selectedIndex][0])
  el('first-jump').onclick = jumps.onchange
  angle.onchange = el('first-wire').onchange = schedule
  if (measuredBox) measuredBox.onchange = schedule
  reveal.onclick = () => showCall(blind)
  el('first-close').onclick = hide
  for (const [id, delta] of [['first-prev', -1], ['first-next', 1]]) {
    el(id).onclick = () => seek(now() + delta / 1000)
  }

  function report(physical, rows) {
    const f = physical?.frame
    el('first-clock').textContent = seconds(now()) + ' · ' + (!f ? 'Outside measured race' :
      f.inPocket ? f.held ? 'Control' : 'Closing' :
      current.recovery && f.t >= current.recovery[0] ? 'Approximate pickup' :
      f.held ? 'Held' : 'Free ball')
    readout.replaceChildren()
    for (const { role, player, surfaces, rust, mesh, mismatch } of rows) {
      const row = document.createElement('tr')
      if (mismatch) row.className = 'mismatch'
      row.insertCell().textContent = (role === 'receiver' ? '1B ' : 'R ') + player + ' · ' + surfaces
      row.insertCell().textContent = mm(rust)
      row.insertCell().textContent = mm(mesh)
      readout.append(row)
    }
  }
  return { reset, changed, get blind() { return blind },
    options: () => panel.hidden
      ? (urlMeasured ? { blind: false, camera: '', wire: false, measured: true, report: null } : null)
      : { blind, camera: angle.value, wire: el('first-wire').checked, measured: Boolean(measuredBox?.checked), report },
    ordinaryCamera: () => { angle.value = '' },
  }
}
