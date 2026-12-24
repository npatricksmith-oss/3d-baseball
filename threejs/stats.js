// The statistics screen (#186, #274): the box score so far and, in a league game, both clubs'
// regular season before the game (`seasonStats` in the recording). Every season figure is the
// league statistics engine's; nothing is counted here.
import { formatInnings, renderBoxScore } from './box-score.js'
import { nextSortState, sortRows } from './league.js'
import { clubText } from './scoreboard.js'

const count = (key) => ({ key, show: (v) => (v == null ? '—' : String(v)) })
const fixed = (key, digits) => ({ key, show: (v) => (v == null ? '—' : v.toFixed(digits).replace(/^-(?=[0.]+$)/, '')) })
// Averages are written without the zero: .284, but 1.024.
const average = (key) => ({ key, show: (v) => (v == null ? '—' : v.toFixed(3).replace(/^0/, '')) })

export const BATTING = [
  ['G', count('g')], ['PA', count('pa')], ['AB', count('ab')], ['R', count('r')], ['H', count('h')],
  ['2B', count('doubles')], ['3B', count('triples')], ['HR', count('hr')], ['RBI', count('rbi')],
  ['BB', count('bb')], ['K', count('k')], ['SB', count('sb')], ['AVG', average('avg')],
  ['OBP', average('obp')], ['SLG', average('slg')], ['OPS', average('ops')],
  ['OPS+', fixed('opsPlus', 0)], ['WAR', fixed('war', 1)],
]
export const PITCHING = [
  ['G', count('g')], ['GS', count('gs')], ['W', count('w')], ['L', count('l')], ['SV', count('sv')],
  ['IP', { key: 'outs', show: formatInnings }], ['H', count('h')], ['R', count('r')], ['ER', count('er')],
  ['BB', count('bb')], ['K', count('k')], ['HR', count('hr')], ['ERA', fixed('era', 2)],
  ['WHIP', fixed('whip', 2)], ['ERA+', fixed('eraPlus', 0)], ['WAR', fixed('war', 1)],
]

// One table: the men with the most playing time first, and the club's totals for the last row.
export function seasonTable(columns, men, total) {
  const cells = (line) => columns.map(([, { key, show }]) => show(line[key]))
  const time = columns === BATTING ? 'pa' : 'outs'
  return {
    rows: [...men].sort((a, b) => b[time] - a[time]).map((man) => ({
      values: [man.name, ...cells(man)],
      sortValues: [man.name, ...columns.map(([, { key }]) => man[key])],
    })),
    total: ['Club', ...cells(total)],
  }
}

export function recordLine({ w, l, rs, ra }) {
  return `${w}–${l} · ${rs} runs scored, ${ra} allowed`
}

function node(tag, text, className) {
  const el = document.createElement(tag)
  if (text != null) el.textContent = text
  if (className) el.className = className
  return el
}

function sortable(label, columns, { rows, total }) {
  const wrap = node('div', null, 'stats-wrap')
  let sort = null
  function draw() {
    const table = node('table')
    const head = table.createTHead().insertRow()
    ;[label, ...columns.map(([title]) => title)].forEach((title, col) => {
      const th = node('th', null, col ? '' : 'left')
      const mine = sort?.col === col
      th.setAttribute('aria-sort', mine ? (sort.dir === 'asc' ? 'ascending' : 'descending') : 'none')
      const button = node('button', title + (mine ? (sort.dir === 'asc' ? ' ▲' : ' ▼') : ''))
      button.type = 'button'
      button.onclick = () => {
        sort = nextSortState(sort, col, col ? 'desc' : 'asc')
        draw()
        wrap.querySelectorAll('th button')[col].focus()
      }
      th.append(button)
      head.append(th)
    })
    const body = table.createTBody()
    const add = (values, className) => {
      const row = body.insertRow()
      row.className = className
      values.forEach((value, col) => row.append(node('td', value, col ? '' : 'left')))
    }
    for (const { values } of sort ? sortRows(rows, sort.col, sort.dir) : rows) add(values, '')
    add(total, 'box-total')
    wrap.replaceChildren(table)
  }
  draw()
  return wrap
}

function renderSeason(team, name, color) {
  const root = node('div')
  const heading = node('h2', name, 'box-team-head')
  if (color) {
    heading.style.setProperty('--club', color)
    heading.style.setProperty('--club-text', clubText(color))
  }
  root.append(heading, node('div', `Regular season before this game · ${recordLine(team)}`, 'box-note'))
  if (!team.batters.length) {
    root.append(node('div', 'This club has not played yet this season.', 'box-empty'))
    return root
  }
  root.append(
    node('h3', 'Batting'), sortable('Batter', BATTING, seasonTable(BATTING, team.batters, team.batting)),
    node('h3', 'Pitching'), sortable('Pitcher', PITCHING, seasonTable(PITCHING, team.pitchers, team.pitching)),
  )
  return root
}

// `read` gives the box score at the moment on screen, the season tables if the game has them
// and the clubs' colors. The replay is held while the screen is open and then goes on.
// Once the game on screen is over, `highlights` plays its highlights and `hub` leaves a league or
// practice game for the League Hub.
export function statsScreen(dialog, { read, pause, resume, highlights, hub }) {
  const tabs = dialog.querySelector('#stats-tabs')
  const body = dialog.querySelector('#stats-body')
  let wasRunning = false
  const reel = dialog.querySelector('#stats-highlights')
  const home = dialog.querySelector('#stats-hub')
  dialog.querySelector('#stats-close').onclick = () => dialog.close()
  const leave = (then) => () => {
    wasRunning = false
    dialog.close()
    then()
  }
  reel.onclick = leave(highlights)
  home.onclick = leave(hub)
  dialog.onclose = () => {
    if (wasRunning) resume()
    wasRunning = false
  }
  return {
    open() {
      if (dialog.open) return
      wasRunning = pause()
      const { box, season, colors, over, inLeague } = read()
      reel.hidden = !over
      home.hidden = !over || !inLeague
      const names = box.codes
      const screens = [['Box score', () => renderBoxScore(box, { colors })]]
      season?.teams.forEach((team, side) => {
        screens.push([`${names[side]} season`, () => renderSeason(team, names[side], colors?.[side])])
      })
      const show = (at) => {
        tabs.replaceChildren(...screens.map(([title], i) => {
          const tab = node('button', title)
          tab.type = 'button'
          tab.onclick = () => {
            show(i)
            tabs.children[i].focus()
          }
          if (i === at) tab.setAttribute('aria-current', 'page')
          return tab
        }))
        body.replaceChildren(screens[at][1]())
        body.scrollTop = 0
      }
      show(0)
      dialog.showModal()
    },
  }
}
