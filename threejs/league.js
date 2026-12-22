import { liveGame } from './manager.js'

// Only fresh launcher pages can access league files. A replay saved with
// a copy of the viewer and the static Vite build are still self-contained.
export async function request(action, fields = {}) {
  const response = await fetch('/league', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, ...fields }),
  })
  // SimpleHTTPRequestHandler sends an HTML 501 on the first in-place
  // upgrade from a launcher that has no do_POST. It cannot open saves.
  if (action === 'list' && response.status === 501) return { relaunch: true }
  if (!response.headers.get('content-type')?.includes('application/json'))
    throw new Error('Open a new game in the Three.js launcher to use leagues.')
  const data = await response.json()
  if (!response.ok) {
    const error = new Error(data.error || 'Could not open this league.')
    error.status = response.status
    throw error
  }
  return data
}

// List is read-only. A writer in another launcher can hold the directory
// lock for minutes. Retry only that conflict, never replay a write.
export async function discoverLeagues(wait = (ms) => new Promise((done) => setTimeout(done, ms))) {
  let delay = 500
  for (;;) {
    try {
      return await request('list')
    } catch (error) {
      if (error.status !== 409) return null
      await wait(delay)
      delay = Math.min(5000, delay * 2)
    }
  }
}

export function clubGame(games, club) {
  return games.find((g) => g.away === club || g.home === club)
}

export function matchesResult(recording, game) {
  const score = recording.plays?.at(-1)?.pitch?.after?.score
  return game && recording.game === game.id && recording.day === game.day &&
    recording.away === game.away && recording.home === game.home &&
    score?.length === 2 && score.every((runs, i) => runs === game.runs[i])
}

// The save holds each color as a number. The picture and the score box use CSS colors.
export function uniformsFor(kits) {
  const css = (color) => '#' + color.toString(16).padStart(6, '0')
  const [away, home] = kits.map((kit) => ({ primary: css(kit.primary), accent: css(kit.accent), home: css(kit.home) }))
  return [
    { primary: away.primary, trim: away.accent, dark: '#18202c', pants: '#dadfe2' },
    { primary: home.home, trim: home.accent, dark: home.primary, pants: home.home, numeral: home.primary },
  ]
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

function table(labels, rows, leftCols = [0]) {
  const left = new Set(leftCols)
  const table = node('table')
  const head = table.createTHead().insertRow()
  labels.forEach((label, index) => {
    const cell = node('th', label)
    if (left.has(index)) cell.className = 'left'
    head.append(cell)
  })
  const body = table.createTBody()
  for (const { values, mine } of rows) {
    const row = body.insertRow()
    if (mine) row.className = 'mine'
    values.forEach((value, index) => {
      const cell = row.insertCell()
      cell.textContent = value
      if (left.has(index)) cell.className = 'left'
    })
  }
  return table
}

function tableWrap(labels, rows, leftCols = [0]) {
  const wrap = node('div')
  wrap.className = 'hub-table-wrap'
  wrap.append(table(labels, rows, leftCols))
  return wrap
}

export function clubDivision(club) {
  return club ? club.league + ' · ' + club.division : null
}

export function divisions(view) {
  const clubs = new Map(view.clubs.map((club) => [club.id, club]))
  const groups = new Map()
  for (const id of view.standings) {
    const club = clubs.get(id)
    const name = clubDivision(club)
    if (!groups.has(name)) groups.set(name, [])
    groups.get(name).push(club)
  }
  return [...groups].sort(([a], [b]) => a.localeCompare(b))
}

export function newsOptions(view) {
  const clubs = Array.isArray(view?.clubs) ? view.clubs : []
  const leagues = [...new Set(clubs.map((club) => club.league).filter(Boolean))]
    .sort((a, b) => a.localeCompare(b))
  const divisionNames = [...new Set(clubs.map(clubDivision).filter(Boolean))]
    .sort((a, b) => a.localeCompare(b))
  const sortedClubs = [...clubs]
    .map((club) => ({
      id: club.id,
      name: club.name,
      league: club.league,
      division: clubDivision(club),
    }))
    .sort((a, b) => a.name.localeCompare(b.name))
  return { leagues, divisions: divisionNames, clubs: sortedClubs }
}

export function filterNews(news, filter = {}, view = null) {
  const items = Array.isArray(news) ? news : []
  const scope = filter?.scope || 'all'
  if (scope === 'all') return items
  const clubs = Array.isArray(view?.clubs) ? view.clubs : []
  const byId = new Map(clubs.map((club) => [club.id, club]))
  const targetClub = filter.clubId ?? view?.myClub ?? null
  const club = targetClub == null ? null : byId.get(targetClub) ?? null
  if (scope === 'club') {
    if (targetClub == null) return []
    return items.filter((item) => Array.isArray(item.clubIds) && item.clubIds.includes(targetClub))
  }
  if (scope === 'division') {
    const target = filter.division ?? clubDivision(club)
    if (!target) return []
    return items.filter((item) => Array.isArray(item.divisions) && item.divisions.includes(target))
  }
  if (scope === 'league') {
    const target = filter.league ?? club?.league ?? null
    if (!target) return []
    return items.filter((item) => Array.isArray(item.leagues) && item.leagues.includes(target))
  }
  return items
}

export function formatWhen(season, day) {
  if (day == null) return 'Season ' + season
  if (day === 0) return 'Season ' + season + ' · Preseason'
  return 'Season ' + season + ' · Day ' + day
}

export function newsKindLabel(kind) {
  if (kind === 'trade') return 'Trade'
  if (kind === 'champion') return 'Champion'
  if (kind === 'award') return 'Award'
  if (kind === 'hall') return 'Hall of Fame'
  return kind || 'Update'
}

export function formatStatValue(value, digits = 0) {
  if (value == null || !Number.isFinite(value)) return '—'
  const fixed = value.toFixed(digits)
  return digits === 3 ? fixed.replace(/^0/, '') : fixed
}

export function formatSignedRuns(value) {
  if (value == null || !Number.isFinite(value)) return '—'
  const fixed = value.toFixed(1)
  if (fixed === '-0.0') return '0.0'
  return Number(fixed) > 0 ? '+' + fixed : fixed
}

export function formatTradePlayers(players) {
  return Array.isArray(players) && players.length
    ? players.map((player) => player.name).join(', ')
    : '—'
}

export function transactionRows(view) {
  const byId = new Map((view?.clubs ?? []).map((club) => [club.id, club]))
  const short = (id, fallback) => byId.get(id)?.code ?? fallback ?? '—'
  return (view?.transactions ?? []).map((tx) => {
    const moves = []
    for (const cut of tx.cut ?? []) {
      moves.push('Cut: ' + cut.name + ' (' + short(cut.club, cut.clubName) + ')')
    }
    for (const signed of tx.signed ?? []) {
      moves.push('Signed: ' + signed.name + ' (' + short(signed.club, signed.clubName) + ')')
    }
    const labelA = short(tx.clubA, tx.clubAName)
    const labelB = short(tx.clubB, tx.clubBName)
    return {
      mine: view?.myClub != null && (tx.clubA === view.myClub || tx.clubB === view.myClub),
      values: [
        formatWhen(tx.season, tx.day),
        (tx.clubAName ?? labelA) + ' ↔ ' + (tx.clubBName ?? labelB),
        labelA + ' sends ' + formatTradePlayers(tx.aGives) + ' for ' + formatTradePlayers(tx.bGives),
        moves.length ? moves.join('; ') : '—',
      ],
    }
  })
}

export function championRows(champions, myClub = null) {
  return (champions ?? []).map((item) => ({
    mine: myClub != null && item.clubId === myClub,
    values: [
      'Season ' + item.season,
      item.club ?? 'None',
      item.w != null && item.l != null ? item.w + '–' + item.l : '—',
      item.games ?? '—',
    ],
  }))
}

export function awardRows(awards, myClub = null) {
  return (awards ?? []).map((award) => ({
    mine: myClub != null && award.clubId === myClub,
    values: [
      award.season,
      award.league ?? '—',
      award.title ?? '—',
      award.player ?? '—',
      award.club ?? '—',
      formatSignedRuns(award.score),
    ],
  }))
}

export function recordRows(records) {
  return (records ?? []).map((record) => ({
    values: [
      record.title ?? '—',
      record.scope === 'career' ? 'Career' : 'Season',
      record.player ?? '—',
      record.season ?? '—',
      formatStatValue(record.value, record.digits),
    ],
  }))
}

export function leaderRows(leaders) {
  return (leaders ?? []).map((leader) => ({
    values: [
      leader.title ?? leader.key ?? '—',
      leader.player ?? '—',
      leader.team ?? '—',
      formatStatValue(leader.value, leader.digits),
    ],
  }))
}

export function hallRows(hallOfFame, myClub = null) {
  return (hallOfFame ?? []).map((member) => ({
    mine: myClub != null && member.lastClubId != null && member.lastClubId === myClub,
    values: [
      member.player ?? '—',
      member.position || '—',
      member.inducted ?? '—',
      member.seasons ?? '—',
      member.lastClub ?? '—',
      formatSignedRuns(member.score),
    ],
  }))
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

// The short codes and the nicknames, away then home, that the league sends for a game.
// The line score card names the clubs by their nicknames.
export function gameLabels(teams, result) {
  const [away, home] = [teams.get(result.away), teams.get(result.home)]
  return { codes: [away.code, home.code], names: [away.nickname, home.nickname] }
}

export function leagueMenu(pause, watch, backToExhibition) {
  const el = (id) => document.getElementById(id)
  const dialog = el('hub')
  const tabs = el('hub-tabs')
  const content = el('hub-content')
  const status = el('hub-status')
  const launch = el('league')
  let view, club, teams, saves, pending = false
  let watching = false
  let newsFilter = { scope: 'all', league: null, division: null, clubId: null }
  if (location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  discoverLeagues().then((library) => {
    if (library?.relaunch) {
      const notice = el('league-upgrade')
      notice.hidden = false
      notice.querySelector('button').onclick = () => { notice.hidden = true }
      return
    }
    if (!Array.isArray(library?.saves)) return // Archived or unsupported page.
    launch.hidden = false
    const resume = history.state?.league
    if (resume && library.saves.includes(resume.name)) {
      pause()
      dialog.showModal()
      // Reloads can only read. Recover even if a save finished while
      // the browser was waiting for a response from the launcher.
      load('open', { name: resume.name }, 'Hub', resume.game)
    }
  })

  launch.onclick = () => {
    pause()
    if (watching === 'practice' && !confirm('Leave the practice game? It is not saved.')) return
    if (watching) {
      watching = false
      backToExhibition()
      launch.textContent = 'League'
    }
    dialog.showModal()
    if (view) load('open', { name: view.name })
    else load('list', {}, 'Leagues')
  }
  el('hub-close').onclick = () => dialog.close()
  dialog.onclose = () => {
    if (!watching) history.replaceState(null, '')
  }

  function saved() {
    return { name: view.name, revision: view.revision }
  }

  async function load(action, fields, next = 'Hub', game = fields.game) {
    if (pending) return
    pending = true
    content.inert = tabs.inert = true
    const advancing = action === 'day' || action === 'watch'
    status.textContent = advancing
      ? 'Playing day ' + view.nextDay + ' and saving the results. This can take a few minutes…'
      : 'Opening league… The first build can take a few minutes.'
    try {
      if (action === 'list') {
        saves = (await request(action)).saves
      } else if (action !== 'replay') {
        const previousName = view?.name
        view = await request(action, fields)
        if (!previousName || previousName !== view.name) {
          newsFilter = { scope: 'all', league: null, division: null, clubId: null }
        }
        teams = new Map(view.clubs.map((team) => [team.id, team]))
        club = teams.get(view.myClub)
      }
      if (dialog.open && view) history.replaceState({ league: { name: view.name } }, '')
      const result = view && clubGame(view.games, view.myClub)
      if (dialog.open && game && result?.id === game) {
        status.textContent = 'Day saved. Preparing the full game in 3D…'
        const recording = await request('replay', { ...saved(), game })
        if (!matchesResult(recording, result)) throw new Error('Replay does not match the saved game.')
        if (dialog.open) {
          const { codes, names } = gameLabels(teams, result)
          watch(recording, codes, uniformsFor(recording.kits), names)
          watching = true
          launch.textContent = 'Back to Hub'
          history.replaceState({ league: { name: view.name, game } }, '')
          dialog.close()
        }
      }
      show(next)
    } catch (error) {
      if (view) show('Hub')
      status.textContent = error.message + ' '
      // A lost response may still mean a successful commit. Offer a read
      // of the saved day so the player can recover without a second write.
      if (fields.name) status.append(button('Reopen league', () => load('open', { name: fields.name })))
      else status.append(button('Retry', () => load('list', {}, 'Leagues')))
    } finally {
      pending = false
      content.inert = tabs.inert = false
    }
  }

  // A practice game reads the league and never changes it.
  async function practice(opponent, place) {
    if (pending) return
    pending = true
    content.inert = tabs.inert = true
    status.textContent = 'Preparing the practice game… The first build can take a few minutes.'
    try {
      const { recording, before, state, token } = await request('practice', { ...saved(), opponent, place })
      status.textContent = ''
      if (!dialog.open) {
        request('end', { token }).catch(() => {})
        return
      }
      const { codes, names } = gameLabels(teams, recording)
      const started = await watch(recording, codes, uniformsFor(recording.kits), names, liveGame(request, token, before, state))
      if (!started) return
      watching = 'practice'
      launch.textContent = 'Back to Hub'
      dialog.close()
    } catch (error) {
      status.textContent = error.message
    } finally {
      pending = false
      content.inert = tabs.inert = false
    }
  }

  function practiceForm() {
    const form = node('form')
    form.append(node('h2', 'Manage a practice game'),
      node('div', 'You manage ' + club.name + ': pitchers, pinch hitters and runners, intentional walks and steals. The computer makes your defensive changes. The game does not count and is not saved.'))
    const select = field(form, 'Opponent', node('select'))
    for (const c of view.clubs) if (c.id !== view.myClub) select.add(new Option(c.name, c.id))
    const place = field(form, 'Where', node('select'))
    place.add(new Option('At home', 'home'))
    place.add(new Option('Away', 'away'))
    submit(form, 'Manage in 3D', () => practice(Number(select.value), place.value))
    content.append(form)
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

  function gameDay() {
    const upcoming = clubGame(view.nextGames, view.myClub)
    const result = clubGame(view.games, view.myClub)
    if (view.complete) content.append(node('h2', 'Season complete'))
    else {
      const card = node('section')
      card.className = 'game-day'
      card.append(node('small', (upcoming?.playoff ? 'Playoffs' : 'Next up') + ' · Day ' + view.nextDay))
      const title = upcoming
        ? teams.get(upcoming.away).name + ' at ' + teams.get(upcoming.home).name
        : club ? 'No game for ' + club.name : 'Follow a club to watch its games in 3D'
      card.append(node('h2', title))
      const actions = node('div')
      actions.className = 'hub-actions'
      function advance(watch) {
        const prompt = 'Play day ' + view.nextDay + ' for the whole league and save the results?'
        if (!confirm(prompt + (watch ? ' Then watch ' + title + ' in 3D.' : ''))) return
        if (watch) load('watch', { ...saved(), game: upcoming.id })
        else load('day', { ...saved(), day: view.nextDay })
      }
      if (upcoming) actions.append(button('Watch in 3D', () => advance(true)))
      actions.append(button('Play day ' + view.nextDay, () => advance(false)))
      actions.firstElementChild.className = 'primary'
      card.append(actions, node('div', 'The whole day saves automatically. Replays won’t change your record.'))
      content.append(card)
    }
    if (result) {
      fixtures((result.playoff ? 'Playoffs' : 'Final') + ' · Day ' + result.day, [result])
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(button('Replay in 3D', () => load('replay', { ...saved(), game: result.id })),
        button('Box score', () => show('Box score')))
      content.append(actions)
    } else if (!club && view.day) fixtures('Results · Day ' + view.day, view.games)
  }

  function summary() {
    const bar = node('div')
    bar.className = 'hub-bar'
    bar.append(node('h2', club ? club.name + ' · ' + club.w + '–' + club.l : 'Choose a club to follow'))
    bar.append(button(club ? 'Change club' : 'Choose My club', () => show('My club')))
    content.append(bar)
    if (club) content.append(node('div', [club.league, club.division, view.capRoom + ' cap room'].join(' · ')))
    gameDay()
    if (club) practiceForm()
    if (!club && !view.complete) fixtures('Next up · Day ' + view.nextDay, view.nextGames)
  }

  function boxScore() {
    const game = clubGame(view.games, view.myClub)
    fixtures('Box score · Day ' + game.day, [game])
    const grid = node('div')
    grid.className = 'hub-grid'
    view.box.forEach(({ batters, pitchers }, side) => {
      const column = node('div')
      column.append(node('h2', teams.get(side ? game.home : game.away).name),
        table(['Batter', 'AB', 'R', 'H', 'HR', 'RBI'], batters.map((p) => ({
          values: [p.slot + '. ' + p.name + ' · ' + p.position, p.ab, p.r, p.h, p.hr, p.rbi],
        }))),
        table(['Pitcher', 'IP', 'H', 'R', 'BB', 'K'], pitchers.map((p) => ({
          values: [p.name, Math.floor(p.outs / 3) + '.' + p.outs % 3, p.h, p.r, p.bb, p.k],
        }))))
      grid.append(column)
    })
    content.append(grid)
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
    if (club) gameDay()
  }

  function emptyNote(text) {
    const el = node('div', text)
    el.className = 'hub-empty'
    return el
  }

  function caption(text) {
    const el = node('div', text)
    el.className = 'hub-note'
    return el
  }

  function newsScreen() {
    content.append(node('h2', 'News'))
    const options = newsOptions(view)
    const bar = node('div')
    bar.className = 'news-filters'
    const scopes = node('div')
    scopes.className = 'news-scopes'
    scopes.setAttribute('role', 'group')
    scopes.setAttribute('aria-label', 'Filter news by')
    const targetWrap = node('div')
    const results = node('div')

    function resolvedFilter() {
      const league = options.leagues.includes(newsFilter.league)
        ? newsFilter.league
        : club?.league ?? options.leagues[0] ?? null
      const division = options.divisions.includes(newsFilter.division)
        ? newsFilter.division
        : clubDivision(club) ?? options.divisions[0] ?? null
      const clubId = options.clubs.some((c) => c.id === newsFilter.clubId)
        ? newsFilter.clubId
        : club?.id ?? options.clubs[0]?.id ?? null
      return { scope: newsFilter.scope, league, division, clubId }
    }

    function renderResults() {
      const active = resolvedFilter()
      for (const btn of scopes.querySelectorAll('button')) {
        btn.setAttribute('aria-pressed', String(btn.dataset.scope === active.scope))
      }
      targetWrap.replaceChildren()
      if (active.scope === 'league' && options.leagues.length) {
        const select = node('select')
        for (const name of options.leagues) {
          select.add(new Option(name, name, false, name === active.league))
        }
        select.onchange = () => {
          newsFilter.league = select.value
          renderResults()
        }
        const pair = node('label', 'League')
        pair.append(select)
        targetWrap.append(pair)
      } else if (active.scope === 'division' && options.divisions.length) {
        const select = node('select')
        for (const name of options.divisions) {
          select.add(new Option(name, name, false, name === active.division))
        }
        select.onchange = () => {
          newsFilter.division = select.value
          renderResults()
        }
        const pair = node('label', 'Division')
        pair.append(select)
        targetWrap.append(pair)
      } else if (active.scope === 'club' && options.clubs.length) {
        const select = node('select')
        for (const entry of options.clubs) {
          const label = entry.id === view.myClub ? entry.name + ' (My club)' : entry.name
          select.add(new Option(label, entry.id, false, entry.id === active.clubId))
        }
        select.onchange = () => {
          newsFilter.clubId = Number(select.value)
          renderResults()
        }
        const pair = node('label', 'Club')
        pair.append(select)
        targetWrap.append(pair)
      }

      results.replaceChildren()
      const allNews = view.news ?? []
      const filtered = filterNews(allNews, active, view)
      if (!filtered.length) {
        results.append(emptyNote(
          allNews.length
            ? 'No news matches this filter.'
            : 'No league news yet. Trades, champions, awards, and Hall of Fame inductions will appear here.',
        ))
        return
      }
      results.append(tableWrap(
        ['When', 'Type', 'Story'],
        filtered.map((item) => ({
          mine: view.myClub != null && Array.isArray(item.clubIds) && item.clubIds.includes(view.myClub),
          values: [formatWhen(item.season, item.day), newsKindLabel(item.kind), item.text],
        })),
        [0, 1, 2],
      ))
    }

    for (const [scope, label] of [['all', 'All'], ['league', 'League'], ['division', 'Division'], ['club', 'Club']]) {
      const btn = button(label, () => {
        newsFilter.scope = scope
        renderResults()
      })
      btn.dataset.scope = scope
      scopes.append(btn)
    }
    bar.append(scopes, targetWrap)
    content.append(bar, results)
    renderResults()
  }

  function historyScreen() {
    const history = view.history ?? {}
    content.append(node('h2', 'Transactions · Season ' + view.season))
    const txRows = transactionRows(view)
    if (txRows.length) content.append(tableWrap(['When', 'Clubs', 'Terms', 'Roster moves'], txRows, [0, 1, 2, 3]))
    else content.append(emptyNote('No trades yet this season.'))

    content.append(node('h2', 'Champions'))
    const champRows = championRows(history.champions, view.myClub)
    if (champRows.length) content.append(tableWrap(['Season', 'Champion', 'Record', 'Games'], champRows, [0, 1]))
    else content.append(emptyNote('No completed seasons yet. Champions appear after each offseason.'))

    content.append(node('h2', 'Awards'))
    const awards = awardRows(history.awards, view.myClub)
    if (awards.length) {
      content.append(
        caption('Runs above a replacement player (for Gold Gloves, fielding runs above position average).'),
        tableWrap(['Season', 'League', 'Award', 'Player', 'Club', 'Runs'], awards, [1, 2, 3, 4]),
      )
    } else content.append(emptyNote('No awards yet. Season awards are decided each offseason.'))

    content.append(node('h2', 'Records'))
    const records = recordRows(history.records)
    if (records.length) content.append(tableWrap(['Record', 'Scope', 'Player', 'Season', 'Value'], records, [0, 1, 2]))
    else content.append(emptyNote('No season or career records yet. Records appear after the first offseason.'))

    const leaders = leaderRows(history.leaders)
    if (leaders.length) {
      content.append(
        node('h2', 'Current leaders · Season ' + view.season),
        tableWrap(['Statistic', 'Player', 'Club', 'Value'], leaders, [0, 1, 2]),
      )
    }

    content.append(node('h2', 'Hall of Fame'))
    if (history.hallBar != null) {
      content.append(caption('Bar: ' + formatStatValue(history.hallBar, 1) + ' career runs above a replacement player.'))
    }
    const hall = hallRows(history.hallOfFame, view.myClub)
    if (hall.length) content.append(tableWrap(['Player', 'Pos', 'Inducted', 'Seasons', 'Club', 'Score'], hall, [0, 1, 4]))
    else content.append(emptyNote('No Hall of Fame inductees yet.'))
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
      const screens = ['Hub', 'Standings', 'Schedule', 'My club', 'Lineups', 'Stats', 'News', 'History']
      if (view.box) screens.push('Box score')
      for (const title of [...screens, 'Leagues']) {
        const tab = button(title, () => title === 'Leagues' ? load('list', {}, title) : show(title))
        if (title === screen) tab.setAttribute('aria-current', 'page')
        tabs.append(tab)
      }
      tabs.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    if (screen === 'Leagues') return library()
    if (screen === 'Hub') return summary()
    if (screen === 'My club') return myClub()
    if (screen === 'Box score') return boxScore()
    if (screen === 'News') return newsScreen()
    if (screen === 'History') return historyScreen()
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
