// "Flag play": Nathan writes a note about the moment on screen. The launcher
// keeps the game and files a GitHub issue labelled play-report for the agents.
// Only pages served by the launcher can do this; a static Vite build cannot.
import { typesText } from './keys.js'
import { draft, NO_LAUNCHER, post } from './launcher-link.js'
import { browserOutbox } from './outbox.js'
import { pitchCounts } from './scoreboard.js'

export function flagLink({ play, t, camera }) {
  return `#play=${play + 1}&t=${t.toFixed(3)}` + (camera ? `&view=${camera}` : '')
}

// Read a link made by flagLink. Returns null when the address names no play.
export function parseFlagLink(hash) {
  const fields = new URLSearchParams(String(hash || '').replace(/^#/, ''))
  const play = Number.parseInt(fields.get('play'), 10)
  if (!Number.isFinite(play) || play < 1) return null
  const t = Number.parseFloat(fields.get('t'))
  return { play: play - 1, t: Number.isFinite(t) ? t : null, camera: fields.get('view') || null }
}

function where(state) {
  return `${state.label} · ${state.t.toFixed(3)} s`
}

// True when a keydown event is Ctrl+Enter or Cmd+Enter (without Alt/Shift/repeat).
export function isFlagSubmitShortcut(event) {
  return Boolean(
    event &&
    event.key === 'Enter' &&
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    !event.repeat
  )
}

// The recording of one play with what the viewer needs to show it alone. The
// launcher keeps it with the note, so it still plays after the game code changes.
export function playRecording(data, index, codes, names) {
  // Only the whole game knows how many pitches the pitcher had thrown before.
  const thrown = data.thrown ?? pitchCounts(data.plays)
  return {
    playData: data.plays[index],
    // How a play ends, such as the change of sides, depends on the next one.
    nextPlay: data.plays[index + 1],
    park: data.park,
    kits: data.kits,
    names,
    // The season figures that the viewer showed.
    batting: data.batting,
    inSeason: data.inSeason,
    thrown: thrown?.slice(index, index + 2),
    seed: data.seed == null ? undefined : String(data.seed),
    matchup: codes.join(' @ '),
    // A practice game is on no day of the league.
    day: !data.practice && Number.isInteger(data.day) && data.day >= 0 ? data.day : undefined,
  }
}

// Build the POST /flag payload, forwarding optional standalone single-play
// fields when the caller supplies them (and keeping older callers unchanged).
export function flagPayload(state, note, picture) {
  const payload = { ...state, time: state.t, note }
  if (picture !== undefined) payload.picture = picture
  else delete payload.picture
  const duration = state.playData?.duration
  if (Number.isFinite(duration) && Number.isFinite(state.t) && state.t > duration) {
    payload.walkBack = true
  }
  return payload
}

// What to do when the launcher does not answer. `again` says what has to be opened for this
// address to work once more: the launcher's window, a terminal command or a saved game.
export function waitingWords(again, kept = true, note = '') {
  const how = {
    window: 'Open 3D Baseball (Three.js) and watch a new game',
    terminal: 'Start a game again in the same way as this one',
    saved: 'Open 3D Baseball (Three.js) and watch a saved game',
  }[again]
  if (!how) return `The report was not sent. ${NO_LAUNCHER} Copy your note before you close this page: “${note}”`
  if (!kept) return `The report was not sent. ${NO_LAUNCHER} Keep this page open. ${how}. Then the report goes out by itself.`
  return `Your report is safe, but it is not on GitHub yet. ${NO_LAUNCHER} ${how}. Then the report goes out by itself.`
}

// Send the reports and keep each one until the launcher has it. `tell` gets one of
//   { sent: [{ report, result }] }, { waiting: report, kept } or { refused: report, error, final }.
export function reportSender({ outbox = browserOutbox, tell, send = post, again = 10000, timer = setTimeout }) {
  const unsaved = new Map() // Reports that the browser could not keep. They last as long as the page.
  // A new controller can drain the same outbox. Check the durable queue
  // before announcing a failed send or retrying it in the previous window.
  const writing = new Set()
  async function remaining() {
    const reports = await outbox.all()
    for (const id of writing) {
      if (!reports.some(report => report.id === id)) {
        writing.delete(id)
        tell({ delivered: id })
      }
    }
    return reports
  }
  let retry = null
  let line = Promise.resolve()

  async function deliver(report) {
    const response = await send('/flag', report)
    if (!response.headers.get('content-type')?.includes('application/json'))
      throw new Error('Open a new game in the Three.js launcher to flag plays.')
    const result = await response.json()
    if (!response.ok)
      throw Object.assign(new Error(result.error || 'Could not keep the play report.'), {
        final: response.status === 400, lostControl: response.status === 409,
      })
    return result
  }

  async function forget(id) {
    writing.delete(id)
    unsaved.delete(id)
    await outbox.drop(id).catch(() => {})
  }

  // Everything that waits, oldest first. Stops when nobody answers.
  async function flush(retrying) {
    clearTimeout(retry)
    retry = null
    const kept = await remaining().catch(() => [])
    const waiting = [...kept, ...unsaved.values()].sort((a, b) => a.at - b.at)
    const sent = []
    for (const report of waiting) {
      try {
        const result = await deliver(report)
        await forget(report.id)
        sent.push({ report, result })
      } catch (error) {
        if (!unsaved.has(report.id) && !(await remaining().catch(() => kept)).some(r => r.id === report.id)) continue
        if (error.unreachable || error.lostControl) {
          retry = timer(() => queue(true), again)
          if (!retrying) tell({ waiting: report, kept: !unsaved.has(report.id), lostControl: error.lostControl })
          break
        }
        // A report that is refused stays refused, so only the note goes back to its writer.
        if (error.final) await forget(report.id)
        tell({ refused: report, error, final: !!error.final })
      }
    }
    if (sent.length) tell({ sent })
  }

  // One round at a time, so a report is not sent twice.
  function queue(retrying = false) {
    line = line.then(() => flush(retrying)).catch(() => {})
    return line
  }

  return {
    flush: queue,
    stored: id => writing.has(id),
    async add(report) {
      try {
        await outbox.keep(report)
        writing.add(report.id)
      } catch {
        unsaved.set(report.id, report)
      }
      return queue()
    },
    forget,
  }
}

export function flagMenu(current, pause, snapshot, { game, again } = {}) {
  const el = (id) => document.getElementById(id)
  const button = el('flag')
  const dialog = el('flag-dialog')
  const note = el('flag-note')
  const status = el('flag-status')
  const send = el('flag-send')
  if (!game || location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  button.hidden = false
  let state = null
  // A copied tab may inherit storage. A draft can supply text and the
  // original moment, never the game or play to which a new flag is sent.
  const key = () => 'flag-' + JSON.stringify([game.id, state.seed, state.league, state.play, state.playData?.pitch])

  function open() {
    if (dialog.open) return
    const now = current()
    if (!now) return
    pause()
    state = { ...now, game }
    try {
      state.picture = snapshot?.()
    } catch {
      state.picture = null // A picture is a bonus; the report still goes.
    }
    const saved = draft(key())
    note.value = saved?.note ?? ''
    if (saved) Object.assign(state, saved.moment, { picture: null })
    el('flag-picture').disabled = !state.picture
    el('flag-where').textContent = where(state)
    status.textContent = ''
    send.disabled = false
    dialog.showModal()
    note.focus()
  }
  button.onclick = open
  note.oninput = () => {
    const { t, camera, speed } = state
    draft(key(), note.value ? { moment: { t, camera, speed }, note: note.value } : null)
  }
  function discard() {
    note.value = ''
    draft(key(), null)
  }
  dialog.oncancel = discard
  el('flag-cancel').onclick = () => { discard(); dialog.close() }
  window.addEventListener('keydown', (event) => {
    if (event.altKey || event.metaKey || event.ctrlKey || event.repeat) return
    if (event.key !== 'f' && event.key !== 'F') return
    if (dialog.open || document.querySelector('dialog[open]')) return
    // Playback gives focus to the timeline. F still flags that exact frame.
    if (typesText(event.target) || event.target.tagName === 'SELECT') return
    event.preventDefault()
    open()
  })
  // A small notice over the game while the report is sent, so the window can close at once.
  const toast = el('flag-toast')
  let hide
  function notice(...parts) {
    clearTimeout(hide)
    toast.replaceChildren(...parts)
    toast.hidden = false
  }
  function later() {
    hide = setTimeout(() => (toast.hidden = true), 8000)
  }
  const link = (href, text) => Object.assign(document.createElement('a'), {
    href, target: '_blank', rel: 'noopener', textContent: text,
  })
  const form = dialog.querySelector('form')
  dialog.addEventListener('keydown', (event) => {
    if (!dialog.open || !isFlagSubmitShortcut(event)) return
    event.preventDefault()
    if (!send.disabled) form.requestSubmit(send)
  })
  const push = (textContent, onclick) => Object.assign(document.createElement('button'), {
    type: 'button', textContent, onclick,
  })
  const moments = new Map() // The moment of each report of this page, to write its note again.

  function tell({ delivered, sent, waiting, kept, lostControl, refused, error, final }) {
    if (delivered) {
      moments.delete(delivered)
      notice('Report delivered.')
      return later()
    }
    if (sent) {
      const { report, result } = sent.at(-1)
      const late = !moments.has(report.id) || sent.length > 1
      for (const one of sent) moments.delete(one.report.id)
      const here = sent.filter((one) => !one.result.issue)
      if (here.length)
        notice(`Saved on this laptop but not sent to GitHub. ${here.at(-1).result.problem || ''} ` +
          'It goes out by itself the next time you start a game.')
      else notice(sent.length > 1 ? `${sent.length} reports sent. ` : late ? 'The report that waited is sent. ' : 'Report sent. ',
        link(result.issue, sent.length > 1 ? 'Open the last one on GitHub' : 'Open it on GitHub'))
      later()
      return
    }
    if (waiting) {
      const words = lostControl ? 'Your report is waiting. Take control to send it.' + (kept ? '' : ' Copy your note: “' + waiting.note + '”') : waitingWords(again, kept, waiting.note)
      notice(words, push('Try now', () => {
        notice('Sending the report to GitHub…')
        sender.flush()
      }), push('Hide', () => (toast.hidden = true)))
      return
    }
    // Keep the note and the moment so nothing has to be typed again.
    const moment = moments.get(refused.id)
    if (!moment) {
      notice(`An earlier report was not sent. ${error.message} Its note: “${refused.note}”`,
        push('Hide', () => (toast.hidden = true)))
      return
    }
    notice(`The report was not sent. ${error.message} `, push('Try again', () => {
      toast.hidden = true
      if (dialog.open || document.querySelector('dialog[open]')) return
      moments.delete(refused.id)
      if (!final) sender.forget(refused.id) // The new one takes its place.
      pause()
      state = moment
      note.value = refused.note
      note.oninput()
      status.textContent = error.message
      dialog.showModal()
      note.focus()
    }))
  }
  const sender = reportSender({ tell })
  sender.flush()

  form.onsubmit = async (event) => {
    event.preventDefault()
    if (!note.value.trim()) {
      status.textContent = 'Write a note first.'
      return
    }
    const words = note.value
    const picture = el('flag-picture').checked && state.picture ? state.picture : undefined
    const report = { ...flagPayload(state, words, picture), id: crypto.randomUUID(), at: Date.now() }
    moments.set(report.id, state)
    const source = key()
    dialog.close()
    notice('Sending the report to GitHub…')
    await sender.add(report)
    if ((sender.stored(report.id) || !moments.has(report.id)) && draft(source)?.note === words) draft(source, null)
  }

  // A report can still be waiting for IndexedDB, or be safe only in this tab.
  return () => moments.size > 0
}
