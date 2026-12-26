// The Saved plays window (#208): pick one saved play and watch it alone, with its own park, teams,
// board, note and motion. The launcher lists the plays (bin/threejs_saved_plays.py). Files can be
// chosen from the disk in any build of the viewer. The replay itself stays in main.js.
import { CHECKSUM_KEYS, parseReplayText } from './validate.js'
import { parseToml, savedPlayRecording } from './saved-play.js'

const result = (data, warnings = []) => ({ ok: true, data, errors: [], warnings })
const failed = (...errors) => ({ ok: false, data: null, errors, warnings: [] })

// The recording as a saved play. Its file was checked before this, and a checksum of the file does not
// fit the recording with these words added.
function savedAs(recording, saved) {
  const copy = { ...recording, saved }
  for (const key of CHECKSUM_KEYS) delete copy[key]
  const teams = recording.matchup?.split(' @ ')
  if (teams?.length === 2) {
    // Reports from before #734 have the word practice after the clubs, and the league's next day.
    const [home, word] = teams[1].split(' ')
    copy.codes = [teams[0], home]
    if (word === 'practice') copy.practice = true
  }
  return copy
}

// The launcher keeps a flagged play as a recording of that play and the next one, which is there only
// for the way the first one ends. A longer recording is a game, and all of its plays are to be watched.
function asSavedPlay(recording) {
  const { plays, saved, seed, matchup, day, practice } = recording
  if (saved || plays.length > 2) return recording
  const game = matchup ? [practice && 'Practice game', day != null && `Day ${day}`, matchup].filter(Boolean).join(' · ') : seed != null && `Seed ${seed}`
  const about = [game, `Play ${plays[0].index}`].filter(Boolean).join(' · ')
  return savedAs(recording, { about, note: '', when: '', commit: recording.game_commit ?? '' })
}

// The recording in the files that the person chose: one .json recording, or the .toml and
// .timeline files of one saved play.
export async function readPlayFiles(files, options) {
  const named = (end) => files.filter((f) => f.name.toLowerCase().endsWith(end))
  const [notes, timelines] = [named('.toml'), named('.timeline')]
  if (!notes.length && !timelines.length) {
    if (files.length !== 1) return failed('Choose one recording at a time.')
    const answer = await parseReplayText(await files[0].text())
    return answer.ok ? { ...answer, data: asSavedPlay(answer.data) } : answer
  }
  if (notes.length > 1 || timelines.length > 1) return failed('Choose one play at a time.')
  if (!notes.length) return failed('Choose the .toml file with the same name too. It has the players and the board.')
  try {
    const bytes = timelines.length ? new Uint8Array(await timelines[0].arrayBuffer()) : null
    return result(savedPlayRecording(await notes[0].text(), bytes, options))
  } catch (error) {
    return failed(error.message)
  }
}

const half = (save) => (save.inning ? `${save.half === 'top' ? 'Top' : 'Bottom'} ${save.inning}` : '')

// The launcher's list as the window shows it, newest first. `notes` counts the old saves that
// have no recording, which nobody can watch.
export function listPlays({ pairs, flagged }) {
  const plays = flagged.map((f) => ({ ...f, kind: 'flagged' }))
  let notes = 0
  for (const { name, toml, recorded } of pairs) {
    let save
    try {
      save = parseToml(toml)
    } catch {
      continue // A file of another kind.
    }
    if (!save.timeline || !recorded) {
      notes++
      continue
    }
    const game = save.league ? `${save.away_abbr} @ ${save.home_abbr}, day ${save.day}` : `Seed ${save.seed}`
    plays.push({
      kind: 'pair', name, note: (save.comment ?? '').trim(), when: save.saved ?? '',
      about: [game, `Play ${save.play}`, half(save)].filter(Boolean).join(' · '),
    })
  }
  const time = ({ when }) => Date.parse(when) || 0
  return { plays: plays.sort((a, b) => time(b) - time(a)), notes }
}

// Whether every word that was typed is in the play's note or description.
export function matches(play, words) {
  const text = `${play.note} ${play.about}`.toLowerCase()
  return words.toLowerCase().split(/\s+/).every((word) => text.includes(word))
}

const bytesOf = (base64) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))

// What to show for one answer of the launcher: the recording, the play in it and, for a flagged
// play, the moment of the flag.
export function openedPlay(play, answer, options) {
  if (play.kind === 'pair')
    return { recording: savedPlayRecording(answer.toml, bytesOf(answer.timeline), options), at: 0, moment: null }
  const { recording, at, moment } = answer
  return {
    recording: savedAs(recording, { about: play.about, note: play.note, when: play.when, commit: answer.commit }),
    at, moment,
  }
}

async function ask(body) {
  const response = await fetch('/saved-plays', {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body),
  })
  if (!response.headers.get('content-type')?.includes('application/json'))
    throw new Error('Close the launcher and open it again to see the saved plays.')
  const answer = await response.json()
  if (!response.ok) throw new Error(answer.error || 'The saved plays could not be read.')
  return answer
}

function node(tag, text, className) {
  const el = document.createElement(tag)
  if (text != null) el.textContent = text
  if (className) el.className = className
  return el
}

export function dateText(when) {
  const date = new Date(when)
  return Number.isNaN(date.valueOf()) ? '' : date.toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })
}

// `open(recording, at, moment)` shows a play and returns the reason if that is not possible.
// `spare` gives a park for an old save that has none.
export function savedPlaysMenu(dialog, { open, spare, pause, resume }) {
  const find = dialog.querySelector('#saved-plays-find')
  const status = dialog.querySelector('#saved-plays-status')
  const body = dialog.querySelector('#saved-plays-body')
  const files = dialog.querySelector('#saved-plays-files')
  const launcher = location.hostname === '127.0.0.1' && import.meta.env.THREEJS_LAUNCHER
  let list = { plays: [], notes: 0 }
  let shown = null // The play on screen, by its name.
  let wasRunning = false
  let turn = 0
  dialog.querySelector('#saved-plays-close').onclick = () => dialog.close()
  dialog.onclose = () => {
    turn++
    if (wasRunning) resume()
    wasRunning = false
  }

  // Show what `read` gives, unless the window was closed or another play was chosen meanwhile.
  async function watch(name, read) {
    const mine = ++turn
    status.textContent = 'Opening the play…'
    let problem
    try {
      const { recording, at, moment } = await read()
      if (mine !== turn) return
      problem = await open(recording, at, moment)
      if (mine !== turn) return
    } catch (error) {
      if (mine !== turn) return
      problem = error.message
    }
    status.textContent = problem ?? ''
    if (problem) return
    shown = name
    wasRunning = false
    dialog.close()
    resume()
  }

  function draw() {
    const plays = list.plays.filter((play) => matches(play, find.value))
    const rows = node('ol')
    for (const play of plays) {
      const row = node('button')
      row.type = 'button'
      row.title = 'Watch this play'
      if (play.name === shown) row.setAttribute('aria-current', 'true')
      row.append(node('span', play.note || 'No note'),
        node('small', [play.about, dateText(play.when)].filter(Boolean).join(' · ')))
      row.onclick = () => watch(play.name, async () =>
        openedPlay(play, await ask({ action: 'open', kind: play.kind, name: play.name }), { spare: spare() }))
      const item = node('li')
      item.append(row)
      rows.append(item)
    }
    const words = !launcher ? 'Open the game with the launcher to see the list. You can still choose files here.'
      : !list.plays.length ? 'None yet. Flag a play to keep it here.'
        : !plays.length ? 'No saved play has these words.' : ''
    body.replaceChildren(...(words ? [node('div', words, 'highlights-note')] : []), rows)
    if (list.notes) body.append(node('div', `${list.notes} older saves have only a note and no recording, so they cannot be shown.`, 'highlights-note'))
  }

  async function read() {
    const mine = ++turn
    if (!list.plays.length) status.textContent = 'Reading the saved plays…'
    try {
      const answer = listPlays(await ask({ action: 'list' }))
      if (mine !== turn) return
      list = answer
      status.textContent = ''
      draw()
    } catch (error) {
      if (mine === turn) status.textContent = error.message
    }
  }

  find.oninput = draw
  dialog.querySelector('#saved-plays-pick').onclick = () => {
    files.value = ''
    files.click()
  }
  files.onchange = () => {
    const chosen = [...files.files]
    if (!chosen.length) return
    watch(null, async () => {
      const { ok, data, errors } = await readPlayFiles(chosen, { spare: spare() })
      if (!ok) throw new Error(errors[0])
      return { recording: data, at: 0, moment: null }
    })
  }

  return {
    left: () => (shown = null),
    open() {
      if (dialog.open) return
      wasRunning = pause()
      status.textContent = ''
      find.parentElement.hidden = !launcher
      draw()
      dialog.showModal()
      if (launcher) read()
    },
  }
}
