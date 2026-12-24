// "Flag play": Nathan writes a note about the moment on screen. The launcher
// keeps the game and files a GitHub issue labelled play-report for the agents.
// "Save play" (#210) uses the same window to keep only the play on screen with a comment, on this computer.
// Only pages served by the launcher can do this; a static Vite build cannot.
import { typesText } from './keys.js'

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
  return {
    playData: data.plays[index],
    // How a play ends, such as the change of sides, depends on the next one.
    nextPlay: data.plays[index + 1],
    park: data.park,
    kits: data.kits,
    names,
    // Season figures and ratings, as the viewer showed them.
    batting: data.batting,
    inSeason: data.inSeason,
    players: data.players,
    seed: data.seed == null ? undefined : String(data.seed),
    matchup: codes?.join(' @ '),
    day: Number.isInteger(data.day) && data.day >= 0 ? data.day : undefined,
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

// The two things that the window does with the play on screen.
const ACTIONS = {
  flag: {
    url: '/flag',
    title: 'Flag this play',
    ask: 'What should the agents look at?',
    example: 'The shortstop should have thrown to second…',
    send: 'Save and send to GitHub',
    empty: 'Write a note first.',
    busy: 'Sending the report to GitHub…',
    failed: 'The report was not sent.',
    old: 'Open a new game in the Three.js launcher to flag plays.',
  },
  save: {
    url: '/save-play',
    title: 'Save this play',
    ask: 'Your comment',
    example: 'What a catch…',
    send: 'Save play',
    empty: 'Write a comment first.',
    busy: 'Saving the play…',
    failed: 'The play was not saved.',
    old: 'Close the launcher and open it again to save plays.',
  },
}

// `current(action)` gives the moment on screen, or null when it cannot be kept.
export function flagMenu(current, pause, snapshot) {
  const el = (id) => document.getElementById(id)
  const dialog = el('flag-dialog')
  const note = el('flag-note')
  const status = el('flag-status')
  const send = el('flag-send')
  if (location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  let state = null
  let action = 'flag'
  // What was typed and not sent. A comment to keep must not end up in a report.
  const drafts = { flag: '', save: '' }

  function show(kind, moment, words, problem = '') {
    action = kind
    state = moment
    const text = ACTIONS[kind]
    el('flag-title').textContent = text.title
    el('flag-ask').textContent = text.ask
    note.placeholder = text.example
    note.value = words
    send.textContent = text.send
    send.title = `${text.send} (Ctrl+Enter)`
    el('flag-with-picture').hidden = kind !== 'flag'
    el('flag-picture').disabled = !state.picture
    el('flag-where').textContent = where(state)
    status.textContent = problem
    dialog.showModal()
    note.focus()
  }
  function open(kind) {
    if (dialog.open) return
    const now = current(kind)
    if (!now) return
    pause()
    if (kind === 'flag') {
      try {
        now.picture = snapshot?.()
      } catch {
        now.picture = null // A picture is a bonus; the report still goes.
      }
    }
    show(kind, now, drafts[kind])
  }
  for (const [kind, id] of [['flag', 'flag'], ['save', 'save-play']]) {
    el(id).hidden = false
    el(id).onclick = () => open(kind)
  }
  el('flag-cancel').onclick = () => dialog.close()
  dialog.addEventListener('close', () => (drafts[action] = note.value))
  window.addEventListener('keydown', (event) => {
    if (event.altKey || event.metaKey || event.ctrlKey || event.repeat) return
    const kind = { f: 'flag', s: 'save' }[event.key.toLowerCase()]
    if (!kind || dialog.open || document.querySelector('dialog[open]')) return
    if (typesText(event.target) || event.target.tagName === 'SELECT') return
    event.preventDefault()
    open(kind)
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
    form.requestSubmit(send)
  })
  form.onsubmit = async (event) => {
    event.preventDefault()
    const kind = action
    const text = ACTIONS[kind]
    if (!note.value.trim()) {
      status.textContent = text.empty
      return
    }
    const sent = state
    const words = note.value
    const picture = kind === 'flag' && el('flag-picture').checked && sent.picture ? sent.picture : undefined
    dialog.close()
    notice(text.busy)
    try {
      const response = await fetch(text.url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(flagPayload(sent, words, picture)),
      })
      if (!response.headers.get('content-type')?.includes('application/json')) throw new Error(text.old)
      const result = await response.json()
      if (!response.ok) throw new Error(result.error || 'Try again.')
      if (drafts[kind] === words) drafts[kind] = ''
      if (kind === 'save') notice('Play saved. Open Saved plays to watch it again.')
      else if (result.issue) notice('Report sent. ', link(result.issue, 'Open it on GitHub'))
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
          show(kind, sent, words, error.message)
        },
      })
      notice(`${text.failed} ${error.message} `, retry)
    }
  }
}
