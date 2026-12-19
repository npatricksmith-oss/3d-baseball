// Only fresh launcher pages can access league files. A replay saved with
// a copy of the viewer and the static Vite build are still self-contained.
async function request(action, fields = {}) {
  const response = await fetch('/league', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, ...fields }),
  })
  if (!response.headers.get('content-type')?.includes('application/json'))
    throw new Error('Open a new game in the Three.js launcher to use leagues.')
  const data = await response.json()
  if (!response.ok) throw new Error(data.error || 'Could not open this league.')
  return data
}

function node(tag, text) {
  const el = document.createElement(tag)
  if (text != null) el.textContent = text
  return el
}

function button(label, click) {
  const el = node('button', label)
  el.type = 'button'
  el.onclick = click
  return el
}

function table(labels, rows) {
  const table = node('table')
  const head = table.createTHead().insertRow()
  for (const label of labels) head.append(node('th', label))
  const body = table.createTBody()
  for (const { values, mine } of rows) {
    const row = body.insertRow()
    if (mine) row.className = 'mine'
    for (const value of values) row.insertCell().textContent = value
  }
  return table
}

export function divisions(view) {
  const clubs = new Map(view.clubs.map((club) => [club.id, club]))
  const groups = new Map()
  for (const id of view.standings) {
    const club = clubs.get(id)
    const name = club.league + ' · ' + club.division
    if (!groups.has(name)) groups.set(name, [])
    groups.get(name).push(club)
  }
  return [...groups].sort(([a], [b]) => a.localeCompare(b))
}

export function battingLines(lineup) {
  const players = new Map([...lineup.vsRight, ...lineup.vsLeft].map((p) => [p.id, p]))
  return [...players.values()].map((p) => ({
    values: [p.name, p.ab, p.h, p.hr, p.rbi, p.avg == null ? '—' : p.avg.toFixed(3).replace(/^0/, '')],
  }))
}

function field(form, label, control) {
  const pair = node('label', label)
  pair.append(control)
  form.append(pair)
  return control
}

function submit(form, label, action) {
  form.append(node('button', label))
  form.onsubmit = (event) => {
    event.preventDefault()
    action()
  }
}

export function leagueMenu(pause) {
  const el = (id) => document.getElementById(id)
  const dialog = el('hub')
  const tabs = el('hub-tabs')
  const content = el('hub-content')
  const status = el('hub-status')
  const launch = el('league')
  let view, club, teams, saves, pending = false
  // Discover support without changing any save or blocking replay startup.
  if (location.hostname !== '127.0.0.1') return
  request('list').then(() => {
    launch.hidden = false
  }).catch(() => {}) // Ordinary static viewer or archived page.
  launch.onclick = () => {
    pause()
    dialog.showModal()
    if (pending) return
    if (view) show('Hub')
    else load('list', {}, 'Leagues')
  }
  el('hub-close').onclick = () => dialog.close()

  async function load(action, fields, next = 'Hub') {
    if (pending) return
    pending = true
    content.inert = tabs.inert = true
    status.textContent = action === 'day'
      ? 'Playing today’s games and saving the results. This can take a few minutes…'
      : 'Opening league… The first build can take a few minutes.'
    try {
      const data = await request(action, fields)
      if (action === 'list') saves = data.saves
      else {
        view = data
        teams = new Map(view.clubs.map((team) => [team.id, team]))
        club = teams.get(view.myClub)
      }
      show(next)
    } catch (error) {
      status.textContent = error.message
    } finally {
      pending = false
      content.inert = tabs.inert = false
    }
  }

  function library() {
    const grid = node('div')
    grid.className = 'hub-grid'
    const open = node('form')
    open.append(node('h2', 'Continue a league'))
    if (saves.length) {
      const select = field(open, 'Saved leagues', node('select'))
      for (const name of saves) select.add(new Option(name, name, false, name === view?.name))
      submit(open, 'Open league', () => load('open', { name: select.value }))
    } else open.append(node('div', 'Your saved leagues will appear here.'))
    const create = node('form')
    create.append(node('h2', 'Start a season'), node('div', '30 clubs · 162 games per club'))
    const name = field(create, 'League name', node('input'))
    name.maxLength = 40
    name.required = true
    name.placeholder = 'My league'
    const seed = field(create, 'Seed', node('input'))
    seed.inputMode = 'numeric'
    seed.value = String(crypto.getRandomValues(new Uint32Array(1))[0])
    seed.required = true
    submit(create, 'Create league', () => load('create', { name: name.value.trim(), seed: seed.value }))
    grid.append(open, create)
    content.append(grid)
  }

  function fixtures(title, games) {
    content.append(node('h2', title))
    if (!games.length) return content.append(node('div', 'No games scheduled.'))
    content.append(table(['Away', 'Score', 'Home'], games.map((g) => ({
      mine: g.home === view.myClub || g.away === view.myClub,
      values: [teams.get(g.away).name, g.runs?.join(' – ') ?? 'vs', teams.get(g.home).name],
    }))))
  }

  function summary() {
    const bar = node('div')
    bar.className = 'hub-bar'
    bar.append(node('h2', club ? club.name + ' · ' + club.w + '–' + club.l : 'Choose a club to follow'))
    bar.append(button(club ? 'Change club' : 'Choose My club', () => show('My club')))
    content.append(bar)
    if (view.complete) content.append(node('h2', 'Season complete'))
    else {
      const play = button('Play day ' + view.nextDay, () => {
        if (confirm('Play day ' + view.nextDay + ' for the whole league and save the results?'))
          load('day', { name: view.name, revision: view.revision })
      })
      play.className = 'primary'
      content.append(play, node('span', '  Results save automatically.'))
    }
    const mine = (g) => !club || g.home === club.id || g.away === club.id
    if (!view.complete) fixtures('Next up · Day ' + view.nextDay, view.nextGames.filter(mine))
    if (view.day) fixtures('Results · Day ' + view.day, view.games.filter(mine))
  }

  function myClub() {
    const form = node('form')
    form.append(node('h2', club?.name ?? 'Pick your club'))
    if (club) form.append(node('div', [club.league, club.division, club.w + ' wins', club.l + ' losses'].join(' · ')))
    const select = field(form, 'My club', node('select'))
    for (const c of view.clubs) select.add(new Option(c.name, c.id, false, c.id === view.myClub))
    submit(form, 'Save club', () => {
      const id = Number(select.value)
      if (confirm('Make ' + teams.get(id).name + ' your club in ' + view.name + '?'))
        load('club', { name: view.name, revision: view.revision, club: id })
    })
    content.append(form)
  }

  function show(screen) {
    status.textContent = ''
    content.replaceChildren()
    tabs.replaceChildren()
    content.scrollTop = 0
    el('hub-title').textContent = screen === 'Leagues' ? screen : view.name
    el('hub-season').textContent = screen === 'Leagues' ? '3D Baseball'
      : 'Season ' + view.season + (view.day ? ' · Day ' + view.day : ' · Opening day')
    if (view) {
      for (const title of ['Hub', 'Standings', 'Schedule', 'My club', 'Lineups', 'Stats', 'Leagues']) {
        const tab = button(title, () => title === 'Leagues' ? load('list', {}, title) : show(title))
        if (title === screen) tab.setAttribute('aria-current', 'page')
        tabs.append(tab)
      }
      tabs.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    if (screen === 'Leagues') return library()
    if (screen === 'Hub') return summary()
    if (screen === 'My club') return myClub()
    if (screen === 'Schedule') {
      if (!view.complete) fixtures('Next up · Day ' + view.nextDay, view.nextGames)
      if (view.day) fixtures('Results · Day ' + view.day, view.games)
      return
    }
    if (screen === 'Standings') {
      for (const [division, clubs] of divisions(view)) {
        content.append(node('h2', division), table(['Club', 'W', 'L', 'Runs', 'Allowed'], clubs.map((c) => ({
          mine: c.id === view.myClub, values: [c.name, c.w, c.l, c.rs, c.ra],
        }))))
      }
      return
    }
    if (!club) return content.append(button('Choose My club', () => show('My club')))
    if (screen === 'Stats') {
      content.append(node('h2', club.name + ' · Regular season batting'),
        table(['In the lineups', 'AB', 'H', 'HR', 'RBI', 'AVG'], battingLines(view.lineup)))
      return
    }
    for (const [key, opponent] of [['vsRight', 'right-handers'], ['vsLeft', 'left-handers']]) {
      content.append(node('h2', club.code + ' vs ' + opponent),
        table(['Batter', 'Position', 'Bats'], view.lineup[key].map((p, i) => ({
          values: [(i + 1) + '. ' + p.name, p.position, p.bats],
        }))))
    }
  }
}
