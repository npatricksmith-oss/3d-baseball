// Post-game highlights (#207): which plays to show again, and the window that lists them.
// The replay itself stays in main.js. The launcher keeps the recordings (bin/threejs_highlights.py).
import { startsGame } from './scoreboard.js'

export const MAX_HIGHLIGHTS = 8
const MIN_HIGHLIGHTS = 5
// A play that moves a club's chance to win by less than this is shown only to fill a quiet game.
const KEY_SHARE = 0.05
// Seconds on the replay clock between one highlight and the next.
export const HIGHLIGHT_GAP_S = 1.2

// Runs to the end of the half-inning by the bases occupied (first 1, second 2, third 4) and the
// outs: the table in sim/crates/bb_agents/src/running.rs, major leagues 2021-24.
const RUNS_TO_COME = [
  [0.5, 0.27, 0.1], [0.9, 0.54, 0.23], [1.14, 0.71, 0.33], [1.51, 0.94, 0.46],
  [1.37, 0.98, 0.38], [1.82, 1.19, 0.51], [2.04, 1.41, 0.57], [2.38, 1.63, 0.82],
]
const FRESH_HALF = RUNS_TO_COME[0][0]
// Variance of the runs in one half-inning. An estimate: it only ranks the plays.
const HALF_VARIANCE = 1.1

// The share of a normal curve below z (Abramowitz and Stegun 26.2.17).
function below(z) {
  const k = 1 / (1 + 0.2316419 * Math.abs(z))
  const tail = Math.exp(-z * z / 2) * 0.3989423 *
    k * (0.3193815 + k * (-0.3565638 + k * (1.781478 + k * (-1.821256 + k * 1.330274))))
  return z > 0 ? 1 - tail : tail
}

// The home club's chance to win from a state of the game: its lead, and the runs that each club
// can still expect. It assumes two equal clubs. Used only to choose plays, never shown.
export function homeChance({ inning, top, outs, bases, score }) {
  const lead = score[1] - score[0]
  if (outs >= 3) {
    if (inning >= 9 && (top ? lead > 0 : lead !== 0)) return lead > 0 ? 1 : 0
    return homeChance(top
      ? { inning, top: false, outs: 0, bases: [], score }
      : { inning: inning + 1, top: true, outs: 0, bases: [], score })
  }
  if (!top && inning >= 9 && lead > 0) return 1
  const occupied = [0, 1, 2].reduce((bits, i) => bits | (bases[i] != null) << i, 0)
  const now = RUNS_TO_COME[occupied][outs]
  // Whole half-innings to come after this one, for each club.
  const later = Math.max(0, 9 - inning)
  const expected = lead + (top ? FRESH_HALF - now : now)
  const halves = now / FRESH_HALF + 2 * later + Number(top)
  return below(expected / Math.sqrt(HALF_VARIANCE * halves))
}

const RESULT = /^[^:]+: /
const isHomeRun = (text) => /\bhome run\b/i.test(text)

// What made the play matter, for the list. The first one that fits.
function reason(play, last) {
  const { before, after } = play.pitch
  const side = before.top ? 0 : 1
  const lead = (score) => Math.sign(score[side] - score[1 - side])
  const [was, is] = [lead(before.score), lead(after.score)]
  if (last && !before.top && is > 0 && was <= 0) return 'Walk-off'
  if (last) return 'Final out'
  if (is > 0 && was <= 0) return was < 0 ? 'Lead change' : 'Takes the lead'
  if (is === 0 && was < 0) return 'Ties the game'
  if (isHomeRun(play.summary)) return 'Home run'
  if (divingOut(play)) return 'Diving catch'
  return play.summary.replace(RESULT, '').match(/^(?:Double|Triple) play\b/i)?.[0] ?? ''
}

const divingOut = (play) => play.pitch.after.outs > play.pitch.before.outs &&
  !!play.catches?.some((c) => c.diving)

// How much a play deserves a place: the change in the chance to win, and a little more for the
// plays that people like to see again.
function weight(play) {
  const { before, after } = play.pitch
  return Math.abs(homeChance(after) - homeChance(before)) +
    (isHomeRun(play.summary) ? 0.12 : 0) + (divingOut(play) ? 0.1 : 0) +
    (/^Triple\b/i.test(play.summary.replace(RESULT, '')) ? 0.05 : 0)
}

// A recording has highlights when it holds a game from its first pitch to its last play.
export function wholeGame(plays) {
  return startsGame(plays) && !!plays.at(-1).pitch.lineScore?.final
}

// The key plays of a finished game in the order they happened, or [] for any other recording.
// The last play is always one of them.
export function pickHighlights(plays, max = MAX_HIGHLIGHTS) {
  if (!wholeGame(plays)) return []
  const last = plays.length - 1
  const ranked = plays.slice(0, last)
    .map((play, at) => ({ at, weight: weight(play) }))
    .sort((a, b) => b.weight - a.weight || a.at - b.at)
  return ranked.filter((p, n) => p.weight >= KEY_SHARE || n < MIN_HIGHLIGHTS - 1)
    .slice(0, max - 1)
    .concat({ at: last })
    .sort((a, b) => a.at - b.at)
    .map(({ at }) => {
      const { summary, pitch } = plays[at]
      const { before: { inning, top }, after } = pitch
      return { at, inning, top, text: summary, tag: reason(plays[at], at === last), score: after.score }
    })
}

// A recording of only these plays that the viewer can show alone. Each one brings the play before
// it (the "Last play" line) and the play after it (how the play on screen ends).
export function highlightRecording(data, picks, { codes, names, title } = {}) {
  const kept = [...new Set(picks.flatMap(({ at }) => [at - 1, at, at + 1]))]
    .filter((at) => data.plays[at]).sort((a, b) => a - b)
  return {
    ...Object.fromEntries(['seed', 'day', 'park', 'kits', 'batting', 'inSeason']
      .filter((key) => data[key] != null).map((key) => [key, data[key]])),
    ...(codes ? { codes } : {}),
    ...(names ? { names } : {}),
    ...(title ? { title } : {}),
    plays: kept.map((at) => data.plays[at]),
    highlights: picks.map((pick) => ({ ...pick, at: kept.indexOf(pick.at) })),
  }
}

export const inningText = ({ inning, top }) => `${top ? 'Top' : 'Bottom'} ${inning}`

// "Lanterns 5, Foxes 6"
export function finalText(picks, names) {
  const [away, home] = picks.at(-1).score
  return `${names?.[0] ?? 'Away'} ${away}, ${names?.[1] ?? 'Home'} ${home}`
}

async function ask(body) {
  const response = await fetch('/highlights', {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body),
  })
  if (!response.headers.get('content-type')?.includes('application/json'))
    throw new Error('Close the launcher and open it again to keep highlights.')
  const result = await response.json()
  if (!response.ok) throw new Error(result.error || 'The highlights could not be read.')
  return result
}

function node(tag, text, className) {
  const el = document.createElement(tag)
  if (text != null) el.textContent = text
  if (className) el.className = className
  return el
}

function button(text, click, className) {
  const el = node('button', text, className)
  el.type = 'button'
  el.onclick = click
  return el
}

// The Highlights window: the key plays of the game on screen, and the earlier games that the
// launcher kept. `current` describes the game on screen, `play(n)` starts at one of its
// highlights and `open(recording)` shows an earlier game.
export function highlightsMenu(dialog, { current, play, open, pause, resume }) {
  const tabs = dialog.querySelector('#highlights-tabs')
  const body = dialog.querySelector('#highlights-body')
  const status = dialog.querySelector('#highlights-status')
  const launcher = location.hostname === '127.0.0.1' && import.meta.env.THREEJS_LAUNCHER
  // Games that the launcher was asked to keep since the page opened, so each is sent once.
  const sent = new WeakSet()
  let tab = 0
  let wasRunning = false
  let shown = null // The game whose result the viewer agreed to see.
  let turn = 0
  dialog.querySelector('#highlights-close').onclick = () => dialog.close()
  dialog.onclose = () => {
    if (wasRunning) resume()
    wasRunning = false
  }
  const leave = (then) => {
    wasRunning = false
    dialog.close()
    then()
  }

  function thisGame() {
    const { picks, names, ended, game, title } = current()
    if (!picks.length)
      return [node('div', 'Highlights need a whole game. This recording is only a part of one.', 'highlights-note')]
    if (!ended && shown !== game) {
      return [
        node('div', 'You have not seen the end of this game. The highlights show who wins.', 'highlights-note'),
        button('Show the highlights', () => {
          shown = game
          keep()
          draw()
        }),
      ]
    }
    const head = node('div', null, 'highlights-head')
    head.append(node('h2', (title ? title + ' · ' : '') + finalText(picks, names)),
      button('Play all', () => leave(() => play(0)), 'highlights-all'))
    const list = node('ol')
    picks.forEach((pick, n) => {
      const row = button(null, () => leave(() => play(n)))
      row.title = 'Play from here'
      row.append(node('small', inningText(pick)), node('span', pick.text),
        node('em', pick.tag), node('b', pick.score.join('–')))
      const item = node('li')
      item.append(row)
      list.append(item)
    })
    return [head, list]
  }

  async function earlier() {
    const mine = ++turn
    body.replaceChildren()
    status.textContent = 'Reading the kept highlights…'
    try {
      const { games, limit } = await ask({ action: 'list' })
      if (mine !== turn) return
      status.textContent = ''
      body.append(node('div', `The newest ${limit} games stay on this computer. Press Keep to hold a game for good.`, 'highlights-note'))
      if (!games.length) return body.append(node('div', 'None yet. Watch a game to its end to keep its highlights.', 'highlights-note'))
      const list = node('ul')
      for (const game of games) {
        const item = node('li', null, 'highlights-game')
        const about = node('div')
        about.append(node('strong', game.title),
          node('small', [game.about, new Date(game.saved_at).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' }),
            `${game.count} plays`].filter(Boolean).join(' · ')))
        const star = button(game.kept ? 'Kept' : 'Keep', async () => {
          star.disabled = true
          try {
            const on = (await ask({ action: 'mark', name: game.name, kept: !game.kept })).kept
            game.kept = on
            star.textContent = on ? 'Kept' : 'Keep'
            star.setAttribute('aria-pressed', String(on))
          } catch (error) {
            status.textContent = error.message
          }
          star.disabled = false
        })
        star.setAttribute('aria-pressed', String(game.kept))
        item.append(about, star, button('Watch', async () => {
          status.textContent = 'Opening the highlights…'
          try {
            const recording = await ask({ action: 'open', name: game.name })
            if (mine !== turn || !dialog.open) return
            const problem = await open(recording)
            if (problem) status.textContent = problem
            else leave(() => play(0))
          } catch (error) {
            status.textContent = error.message
          }
        }))
        list.append(item)
      }
      body.append(list)
    } catch (error) {
      if (mine === turn) status.textContent = error.message
    }
  }

  function draw() {
    const screens = ['This game', ...(launcher ? ['Earlier games'] : [])]
    tabs.replaceChildren(...screens.map((title, i) => {
      const el = button(title, () => {
        tab = i
        draw()
        tabs.children[i].focus()
      })
      if (i === tab) el.setAttribute('aria-current', 'page')
      return el
    }))
    status.textContent = ''
    if (tab) return earlier()
    turn++
    body.replaceChildren(...thisGame())
  }

  // Ask the launcher to keep the highlights of the game on screen. It keeps each game once.
  function keep() {
    const { picks, game, recording } = current()
    if (!launcher || !recording || !picks.length || sent.has(game)) return
    sent.add(game)
    ask({ action: 'keep', recording: recording() }).catch((error) => {
      sent.delete(game)
      if (dialog.open) status.textContent = error.message
      else console.warn(error.message)
    })
  }

  return {
    launcher,
    keep,
    open() {
      if (dialog.open) return
      wasRunning = pause()
      tab = 0
      draw()
      dialog.showModal()
    },
  }
}
