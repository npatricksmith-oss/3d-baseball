// "Flag play": Nathan writes a note about the moment on screen. The launcher
// keeps the game and files a GitHub issue labelled play-report for the agents.
// Only pages served by the launcher can do this; a static Vite build cannot.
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

export function flagMenu(current, pause, snapshot) {
  const el = (id) => document.getElementById(id)
  const button = el('flag')
  const dialog = el('flag-dialog')
  const note = el('flag-note')
  const status = el('flag-status')
  const send = el('flag-send')
  if (location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  button.hidden = false
  let state = null

  function open() {
    if (dialog.open) return
    const now = current()
    if (!now) return
    pause()
    state = now
    try {
      state.picture = snapshot?.()
    } catch {
      state.picture = null // A picture is a bonus; the report still goes.
    }
    el('flag-picture').disabled = !state.picture
    el('flag-where').textContent = where(state)
    status.textContent = ''
    send.disabled = false
    dialog.showModal()
    note.focus()
  }
  button.onclick = open
  el('flag-cancel').onclick = () => dialog.close()
  window.addEventListener('keydown', (event) => {
    if (event.altKey || event.metaKey || event.ctrlKey || event.repeat) return
    if (event.key !== 'f' && event.key !== 'F') return
    if (dialog.open || document.querySelector('dialog[open]')) return
    if (['INPUT', 'TEXTAREA', 'SELECT'].includes(event.target.tagName)) return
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
  form.onsubmit = async (event) => {
    event.preventDefault()
    if (!note.value.trim()) {
      status.textContent = 'Write a note first.'
      return
    }
    const sent = state
    const words = note.value
    const picture = el('flag-picture').checked && sent.picture ? sent.picture : undefined
    dialog.close()
    notice('Sending the report to GitHub…')
    try {
      const response = await fetch('/flag', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(flagPayload(sent, words, picture)),
      })
      if (!response.headers.get('content-type')?.includes('application/json'))
        throw new Error('Open a new game in the Three.js launcher to flag plays.')
      const result = await response.json()
      if (!response.ok) throw new Error(result.error || 'Could not keep the play report.')
      if (note.value === words) note.value = ''
      if (result.issue) notice('Report sent. ', link(result.issue, 'Open it on GitHub'))
      else notice(`Saved on this laptop but not sent to GitHub. ${result.problem || ''} ` +
        'Run bin/threejs_launcher.py --send-reports later to send it.')
      later()
    } catch (error) {
      // Keep the note and the moment so nothing has to be typed again.
      const retry = Object.assign(document.createElement('button'), {
        type: 'button',
        textContent: 'Try again',
        onclick: () => {
          toast.hidden = true
          if (dialog.open || document.querySelector('dialog[open]')) return
          pause()
          state = sent
          note.value = words
          status.textContent = error.message
          dialog.showModal()
          note.focus()
        },
      })
      notice(`The report was not sent. ${error.message} `, retry)
    }
  }
}
