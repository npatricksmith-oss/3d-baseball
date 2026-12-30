import { cuts } from './uniform.js'
import { liveGame } from './manager.js'
import * as stats from './league-stats.js'
import { anyPaper, drawPage, drawShelves, isNews, makingHistory } from './chronicle.js'
import * as scouting from './scouting.js'
import { frontOffice } from './front-office.js'
import { control, rememberPage, post } from './launcher-link.js'

// Only fresh launcher pages can access league files. A replay saved with
// a copy of the viewer and the static Vite build are still self-contained.
export async function request(action, fields = {}, signal) {
  if (['end', 'release', 'show'].includes(action)) signal ??= AbortSignal.timeout(10000)
  const response = await post('/league', { action, ...fields }, signal)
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
export async function discoverLeagues(wait = (ms) => new Promise((done) => setTimeout(done, ms)), signal) {
  let delay = 500
  for (;;) {
    try {
      return await request('list', {}, signal)
    } catch (error) {
      if (error.status !== 409 || signal?.aborted) return null
      await wait(delay)
      delay = Math.min(5000, delay * 2)
    }
  }
}

export function clubGame(games, club) {
  return games.find((g) => g.away === club || g.home === club)
}

// League day 1 is April 1, and the days run on without a gap (the simulator's month splits agree).
export function leagueDate(day) {
  const date = new Date(Date.UTC(2001, 3, day))
  return {
    month: date.toLocaleString('en-US', { month: 'long', timeZone: 'UTC' }),
    date: date.getUTCDate(),
  }
}

// Where a league stood when it kept a copy of itself.
export function pointText({ season, end }) {
  return end ? 'the end of season ' + season : 'the start of season ' + season
}

// One club's season by month: every day, with the club's game on it or null.
export function clubCalendar(view, club) {
  const games = new Map()
  for (const g of [...view.schedule, ...view.nextGames])
    if (g.away === club || g.home === club) games.set(g.day, g)
  const last = Math.max(0, ...view.schedule.map((g) => g.day), ...view.nextGames.map((g) => g.day))
  const months = []
  for (let day = 1; day <= last; day++) {
    const { month, date } = leagueDate(day)
    if (months.at(-1)?.month !== month) months.push({ month, days: [] })
    months.at(-1).days.push({ day, date, game: games.get(day) ?? null })
  }
  return months
}

// A game as one club sees it: who and where, and the score with its own runs first.
export function clubLine(game, club, code) {
  const home = game.home === club
  const against = (home ? 'vs ' : 'at ') + code(home ? game.away : game.home)
  if (!game.runs) return { against, score: '' }
  const [own, other] = home ? game.runs.toReversed() : game.runs
  return { against, score: (own > other ? 'W ' : 'L ') + own + '–' + other }
}

// Playing ahead goes one saved day at a time, until a day number, the 'playoffs' or the end of
// the 'season'.
export function aheadDone(view, until) {
  if (view.complete) return true
  if (until === 'playoffs') return view.nextGames.some((g) => g.playoff)
  return until !== 'season' && view.nextDay > until
}

// How long the rest of the regular season's games will take, going by the ones played so far.
export function timeLeft(view, until, played, elapsed) {
  const left = view.schedule.filter((g) => !g.runs && !(g.day > until)).length
  if (!left || !played) return ''
  const minutes = Math.max(1, Math.round(left * elapsed / played / 60000))
  if (minutes >= 90) return 'about ' + Math.round(minutes / 60) + ' hours left'
  return 'about ' + minutes + (minutes > 1 ? ' minutes left' : ' minute left')
}

export function matchesResult(recording, game) {
  const score = recording.plays?.at(-1)?.pitch?.after?.score
  return game && recording.game === game.id && recording.day === game.day &&
    recording.away === game.away && recording.home === game.home &&
    score?.length === 2 && score.every((runs, i) => runs === game.runs[i])
}

// The save holds each color as a number. The picture and the score box use CSS colors.
// Visitors wear the city on a shirt in the club color. The home club wears its nickname on
// a light shirt. A recording made before clubs had names and cuts here keeps its colors alone.
export function uniformsFor(kits) {
  const css = (color) => '#' + color.toString(16).padStart(6, '0')
  const text = (value) => typeof value === 'string' && value.trim() ? value.trim() : undefined
  return kits.map((kit, home) => {
    const club = css(kit.primary), accent = css(kit.accent), light = css(kit.home)
    const cut = cuts.includes(kit.cut) ? kit.cut : undefined
    const primary = home ? light : club
    return {
      primary, trim: accent, dark: home ? club : '#18202c', pants: home ? light : '#dadfe2',
      numeral: home ? club : light, light,
      cap: club, bill: accent, gear: club, cut,
      sleeve: cut === 'yoke' || cut === 'raglan' && !home ? accent : cut === 'raglan' ? club : primary,
      word: text(home ? kit.nickname : kit.city), initial: text(kit.city)?.[0],
    }
  })
}

// A saved league play carries its clubs' colors. An exhibition, or a damaged list, has none.
export function savedUniforms(kits) {
  const usable = Array.isArray(kits) && kits.length === 2 &&
    kits.every((kit) => ['primary', 'accent', 'home'].every((name) => Number.isInteger(kit?.[name])))
  return usable ? uniformsFor(kits) : undefined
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

function isSortMissing(value) {
  return value == null || value === '' || value === '—' || (typeof value === 'number' && !Number.isFinite(value))
}

function isNumericText(value) {
  return typeof value === 'string' && /^[+-]?(?:\d+\.?\d*|\.\d+)$/.test(value.trim())
}

// Toggle column sorting deterministically: first click picks `defaultDir`, repeat clicks flip asc/desc.
export function nextSortState(current, col, defaultDir = 'asc') {
  if (current?.col !== col) return { col, dir: defaultDir }
  return { col, dir: current.dir === 'asc' ? 'desc' : 'asc' }
}

// Non-mutating stable table sort: numeric where values are numbers/numeric strings,
// case-insensitive text otherwise, and null/empty/'—' always sorted last.
export function sortRows(rows, col, dir = 'asc') {
  if (!Array.isArray(rows) || col == null || col < 0) return Array.isArray(rows) ? rows.slice() : []
  const factor = dir === 'desc' ? -1 : 1
  return rows
    .map((row, index) => ({ row, index, key: row?.sortValues?.[col] ?? row?.values?.[col] }))
    .sort((a, b) => {
      const aMiss = isSortMissing(a.key)
      const bMiss = isSortMissing(b.key)
      if (aMiss && bMiss) return a.index - b.index
      if (aMiss) return 1
      if (bMiss) return -1
      let cmp
      if (typeof a.key === 'number' && typeof b.key === 'number') {
        cmp = a.key - b.key
      } else if (isNumericText(a.key) && isNumericText(b.key)) {
        cmp = Number(a.key) - Number(b.key)
      } else {
        cmp = String(a.key).localeCompare(String(b.key), undefined, { numeric: true, sensitivity: 'base' })
      }
      return cmp !== 0 ? cmp * factor : a.index - b.index
    })
    .map((entry) => entry.row)
}

function csvCell(value) {
  if (value == null) return ''
  if (typeof value === 'number') return Number.isFinite(value) ? String(value) : ''
  let text = String(value)
  if (/^[=+\-@\t\r]/.test(text)) text = "'" + text
  return /[",\r\n]/.test(text) ? '"' + text.replaceAll('"', '""') + '"' : text
}

// RFC-4180 CSV serializer with formula-injection neutralization on text cells only.
// Raw negative numeric values (e.g. run differential -5) stay numeric without a quote prefix.
export function toCsv(headers, rows) {
  const lines = [headers.map(csvCell).join(',')]
  for (const row of rows ?? []) {
    const cells = Array.isArray(row) ? row : row?.exportValues ?? row?.values ?? []
    lines.push(cells.map(csvCell).join(','))
  }
  return lines.join('\r\n')
}

function downloadCsv(filename, headers, rows) {
  if (typeof Blob !== 'function' || typeof URL?.createObjectURL !== 'function' || !globalThis.document?.createElement) {
    return false
  }
  const blob = new Blob([toCsv(headers, rows)], { type: 'text/csv;charset=utf-8' })
  const href = URL.createObjectURL(blob)
  const link = node('a')
  link.href = href
  link.download = filename
  link.hidden = true
  document.body?.append?.(link)
  link.click?.()
  link.remove?.()
  URL.revokeObjectURL?.(href)
  return true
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
      cell.append(value ?? '')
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

export function standingsRows(clubs, myClub = null) {
  return (clubs ?? []).map((c) => {
    const games = (c.w ?? 0) + (c.l ?? 0)
    const pct = games > 0 ? c.w / games : null
    const diff = (c.rs ?? 0) - (c.ra ?? 0)
    return {
      mine: myClub != null && c.id === myClub,
      values: [
        c.name,
        c.w,
        c.l,
        pct == null ? '—' : pct.toFixed(3).replace(/^0/, ''),
        c.rs,
        c.ra,
        diff > 0 ? '+' + diff : String(diff),
      ],
      sortValues: [c.name, c.w, c.l, pct, c.rs, c.ra, diff],
      exportValues: [c.name, c.w, c.l, pct == null ? '' : Number(pct.toFixed(3)), c.rs, c.ra, diff],
    }
  })
}

export function playerCardData(view, playerRef) {
  if (!view || playerRef == null) return null
  const wantId = typeof playerRef === 'object' ? (playerRef.id ?? null) : (typeof playerRef === 'number' ? playerRef : null)
  const wantName = typeof playerRef === 'object' ? (playerRef.name ?? null) : (typeof playerRef === 'string' ? playerRef : null)
  if (wantId == null && !wantName) return null

  const byId = new Map((view.clubs ?? []).map((c) => [c.id, c]))
  const lineupEntries = [
    ...(view.lineup?.vsRight ?? []),
    ...(view.lineup?.vsLeft ?? []),
  ]
  const lineupMatch = lineupEntries.find((p) =>
    (wantId != null && p.id === wantId) || (wantId == null && wantName && p.name === wantName),
  ) ?? null
  const resolvedId = wantId ?? lineupMatch?.id ?? null
  let resolvedName = wantName ?? lineupMatch?.name ?? null

  const matchesIdOrName = (id, name) => {
    if (resolvedId != null && id != null) return id === resolvedId
    return Boolean(resolvedName && name === resolvedName)
  }

  const history = view.history ?? {}
  const hall = (history.hallOfFame ?? []).find((h) => matchesIdOrName(h.playerId, h.player)) ?? null
  if (!resolvedName && hall?.player) resolvedName = hall.player

  const awards = (history.awards ?? []).filter((a) => matchesIdOrName(a.playerId, a.player))
  if (!resolvedName && awards[0]?.player) resolvedName = awards[0].player

  const leaders = (history.leaders ?? []).filter((l) => matchesIdOrName(l.playerId, l.player))
  if (!resolvedName && leaders[0]?.player) resolvedName = leaders[0].player

  const records = resolvedName
    ? (history.records ?? []).filter((r) => r.player === resolvedName)
    : []

  const transactions = []
  for (const tx of view.transactions ?? []) {
    const involves = (list) => (list ?? []).some((p) => matchesIdOrName(p.id, p.name))
    const roles = []
    if (involves(tx.aGives)) roles.push('Sent by ' + (tx.clubAName ?? 'club A'))
    if (involves(tx.bGives)) roles.push('Sent by ' + (tx.clubBName ?? 'club B'))
    for (const move of tx.cut ?? []) {
      if (matchesIdOrName(move.id, move.name)) roles.push('Cut by ' + (move.clubName ?? 'club'))
    }
    for (const move of tx.signed ?? []) {
      if (matchesIdOrName(move.id, move.name)) roles.push('Signed by ' + (move.clubName ?? 'club'))
    }
    if (roles.length) {
      transactions.push({ when: formatWhen(tx.season, tx.day), summary: roles.join('; ') })
      if (!resolvedName) {
        const hit = [...(tx.aGives ?? []), ...(tx.bGives ?? []), ...(tx.cut ?? []), ...(tx.signed ?? [])]
          .find((p) => matchesIdOrName(p.id, p.name))
        if (hit?.name) resolvedName = hit.name
      }
    }
  }

  for (const move of view.callUps ?? []) {
    for (const [player, what] of [[move.up, 'Called up by '], [move.down, 'Sent down by ']]) {
      if (!matchesIdOrName(player.id, player.name)) continue
      transactions.push({ when: formatWhen(move.season, move.day), summary: what + move.clubName })
      if (!resolvedName) resolvedName = player.name
    }
  }

  for (const move of view.contractMoves ?? []) {
    if (!matchesIdOrName(move.player.id, move.player.name)) continue
    const what = { signed: 'Signed by ', released: 'Released by ', kept: 'New contract with ',
      'let go': 'Let go by ', drafted: 'Drafted by ' }[move.kind] ?? move.kind + ' · '
    const summary = what + move.clubName + (move.terms ? ' (' + move.terms + ')' : '')
    transactions.push({ when: formatWhen(move.season, move.day), summary })
    if (!resolvedName) resolvedName = move.player.name
  }

  if (!lineupMatch && !hall && !awards.length && !leaders.length && !records.length && !transactions.length) {
    return null
  }

  const club = lineupMatch
    ? byId.get(view.myClub)?.name ?? null
    : awards[0]?.club ?? hall?.lastClub ?? leaders[0]?.team ?? null

  return {
    id: resolvedId ?? hall?.playerId ?? awards[0]?.playerId ?? leaders[0]?.playerId ?? null,
    name: resolvedName ?? 'Player',
    club,
    position: lineupMatch?.position ?? hall?.position ?? awards[0]?.position ?? null,
    bats: lineupMatch?.bats ?? null,
    batting: lineupMatch
      ? {
          ab: lineupMatch.ab,
          h: lineupMatch.h,
          hr: lineupMatch.hr,
          rbi: lineupMatch.rbi,
          avg: lineupMatch.avg ?? null,
        }
      : null,
    awards: awards.map((a) => ({
      season: a.season,
      league: a.league ?? null,
      title: a.title,
      club: a.club ?? null,
      score: a.score ?? null,
    })),
    records: records.map((r) => ({
      title: r.title,
      scope: r.scope,
      season: r.season ?? null,
      value: r.value,
      digits: r.digits ?? 0,
    })),
    leaders: leaders.map((l) => ({
      title: l.title ?? l.key,
      season: l.season,
      team: l.team ?? null,
      value: l.value,
      digits: l.digits ?? 0,
    })),
    hallOfFame: hall
      ? {
          position: hall.position || null,
          inducted: hall.inducted,
          seasons: hall.seasons,
          score: hall.score ?? null,
          lastClub: hall.lastClub ?? null,
        }
      : null,
    transactions,
  }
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

// Is this piece of news newer than the last one that he read?
export function isNew(item, view) {
  return item.stamp > (view?.newsRead ?? 0)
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
  if (kind === 'manager') return 'Manager'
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
        tx.afterSeason ? 'Season ' + tx.season + ' · After the playoffs' : formatWhen(tx.season, tx.day),
        (tx.clubAName ?? labelA) + ' ↔ ' + (tx.clubBName ?? labelB),
        labelA + ' sends ' + formatTradePlayers(tx.aGives) + ' for ' + formatTradePlayers(tx.bGives),
        moves.length ? moves.join('; ') : '—',
      ],
    }
  })
}

export function callUpRows(view) {
  return (view?.callUps ?? []).map((move) => ({
    mine: view.myClub != null && move.club === view.myClub,
    values: [formatWhen(move.season, move.day), move.clubName, move.up.name, move.down.name],
  }))
}

const CONTRACT_MOVES = {
  signed: 'Signed', released: 'Released', kept: 'New contract', 'let go': 'Let go', drafted: 'Drafted',
}

export function contractMoveRows(view) {
  return (view?.contractMoves ?? []).map((move) => ({
    mine: view.myClub != null && move.club === view.myClub,
    values: [
      formatWhen(move.season, move.day), move.clubName,
      CONTRACT_MOVES[move.kind] ?? move.kind, move.player.name, move.terms || '—',
    ],
  }))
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

// Headline, series summary, and clinching game for the Hub's "Season complete" card.
export function seasonCompleteSummary(view) {
  const next = (view?.season ?? 0) + 1
  const champ = view?.champion ?? null
  if (!champ?.club) {
    return {
      kicker: 'Season complete',
      heading: 'On to season ' + next,
      detail: null,
      clincher: null,
      clincherTitle: null,
    }
  }
  const series = champ.series ?? null
  const parts = []
  if (series?.runnerUp && series.wins != null && series.losses != null) {
    const label = series.name || 'Championship'
    parts.push('Defeated ' + series.runnerUp + ' ' + series.wins + '–' + series.losses + ' in the ' + label + '.')
  }
  if (champ.w != null && champ.l != null) {
    parts.push('Regular season: ' + champ.w + '–' + champ.l + '.')
  }
  const clincher = series?.game ?? (view.games?.length === 1 ? view.games[0] : null)
  const clincherTitle = clincher
    ? (series?.name || 'Championship') + ' · Day ' + clincher.day
    : null
  return {
    kicker: 'Season ' + view.season + ' complete',
    heading: champ.club + ' win the Season ' + view.season + ' championship',
    detail: parts.length ? parts.join(' ') : null,
    clincher,
    clincherTitle,
  }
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

// Last winter's report for My club, as the simulator ordered it (most improved first).
export function developmentRows(development) {
  return (development ?? []).map((p) => ({
    // The list is long for a young player: the five biggest here, all of them in the CSV file.
    values: [p.name, p.position, p.age, Math.round(100 * p.playing) + '%', scouting.skillChanges(p.changes.slice(0, 5)) || 'No change'],
    sortValues: [p.name, p.position, p.age, p.playing, p.changes.reduce((sum, c) => sum + c.points, 0)],
    exportValues: [p.name, p.position, p.age, p.playing, scouting.skillChanges(p.changes)],
    playerKey: { id: p.id, name: p.name },
  }))
}

const SCALE = 'From 20 to 80, and 50 is an average big leaguer. Your scouts give their best guess and the range where the truth is. The more a player plays, the narrower the range. One number alone is measured.'

export const POSITIONS = ['C', '1B', '2B', '3B', 'SS', 'LF', 'CF', 'RF', 'DH']

// A lineup being edited: who plays each of POSITIONS, and the batting order for each hand, by player id.
export function lineupDraft(lineup) {
  const ids = (players) => players.map((p) => p.id)
  return {
    defense: POSITIONS.map((position) => lineup.vsRight.find((p) => p.position === position).id),
    vsRight: ids(lineup.vsRight),
    vsLeft: ids(lineup.vsLeft),
  }
}

// Put a player at a position. A starter changes places with the man there. A bench player
// takes that man's place in both batting orders too.
export function placePlayer(draft, index, id) {
  const out = draft.defense[index]
  const swap = (ids) => ids.map((other) => other === out ? id : other === id ? out : other)
  const starts = draft.defense.includes(id)
  return {
    defense: swap(draft.defense),
    vsRight: starts ? draft.vsRight : swap(draft.vsRight),
    vsLeft: starts ? draft.vsLeft : swap(draft.vsLeft),
  }
}

// Move one batter up (-1) or down (+1) in the order against one hand.
export function moveBatter(draft, hand, index, step) {
  const order = [...draft[hand]]
  const [player] = order.splice(index, 1)
  order.splice(index + step, 0, player)
  return { ...draft, [hand]: order }
}

// The jobs in the bullpen besides the closer's.
export const PEN_ROLES = ['Setup', 'Middle', 'Long']

// A pitching staff being edited: the rotation in order, and each other pitcher with his role.
export function pitchingDraft(pitching) {
  return {
    rotation: pitching.rotation.map((p) => p.id),
    bullpen: pitching.bullpen.map((p) => [p.id, p.role]),
  }
}

// Two pitchers trade jobs.
export function swapPitchers(draft, a, b) {
  const swap = (id) => id === a ? b : id === b ? a : id
  return { rotation: draft.rotation.map(swap), bullpen: draft.bullpen.map(([id, role]) => [swap(id), role]) }
}

export function setPenRole(draft, id, role) {
  return { ...draft, bullpen: draft.bullpen.map((job) => job[0] === id ? [id, role] : job) }
}

// Who starts the next game: the man whose turn it is, or the first rested man after him. If no
// one is rested, the man whose turn it is.
export function nextStarter(pitching, rotation) {
  const rested = new Map([...pitching.rotation, ...pitching.bullpen].map((p) => [p.id, p.rested]))
  const turns = rotation.map((_, k) => rotation[(pitching.turn + k) % rotation.length])
  return turns.find((id) => rested.get(id)) ?? turns[0]
}

const innings = (outs) => Math.floor(outs / 3) + '.' + outs % 3
const rate = (value, digits) => value == null ? '—' : value.toFixed(digits).replace(/^0/, digits === 3 ? '' : '0')

function statRow(first, stats) {
  const all = [...first.map((value) => [value, value]), ...stats]
  return { values: all.map(([shown]) => shown), sortValues: all.map(([, value]) => value), exportValues: all.map(([, value]) => value ?? '') }
}

export const PITCHER_STATS = ['G', 'GS', 'W', 'L', 'SV', 'IP', 'K', 'BB', 'ERA']

// A table row for one pitcher: these first cells, then his season so far.
export function pitcherRow(first, season) {
  const s = season ?? { g: 0, gs: 0, w: 0, l: 0, sv: 0, outs: 0, k: 0, bb: 0, era: null }
  return statRow(first, [
    ...[s.g, s.gs, s.w, s.l, s.sv].map((n) => [n, n]), [innings(s.outs), s.outs / 3], [s.k, s.k], [s.bb, s.bb],
    [rate(s.era, 2), s.era],
  ])
}

export const HITTER_STATS = ['G', 'AB', 'H', 'HR', 'RBI', 'AVG', 'OPS']

export function hitterRow(first, season) {
  const s = season ?? { g: 0, ab: 0, h: 0, hr: 0, rbi: 0, avg: null, ops: null }
  return statRow(first, [
    ...[s.g, s.ab, s.h, s.hr, s.rbi].map((n) => [n, n]), [rate(s.avg, 3), s.avg], [rate(s.ops, 3), s.ops],
  ])
}

// Why the league would refuse this call-up, or nothing. The simulator has the last word.
export function moveProblem(roster, up, down) {
  if (!up || !down) return 'Choose a player to call up and a player to send down.'
  if (up.back) return up.name + ' was sent down and can come back on day ' + up.back + '.'
  if (up.pitcher === down.pitcher) return ''
  const count = (players, pitcher) => players.filter((p) => p.pitcher === pitcher).length
  const kind = (pitcher) => pitcher ? 'pitchers' : 'hitters'
  if (count(roster.active, up.pitcher) >= 15) return 'You can have at most 15 active ' + kind(up.pitcher) + '.'
  if (count(roster.active, down.pitcher) <= 11) return 'You need at least 11 active ' + kind(down.pitcher) + '.'
  if (count(roster.farm, up.pitcher) <= 8) return 'Your farm club needs at least eight ' + kind(up.pitcher) + '.'
  return ''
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

// One set of destinations for the desktop rail and the phone menu.
export function leagueSections(hasBox) {
  return [
    ['League', ['Hub', 'Schedule', ...(hasBox ? ['Box score'] : []), 'Standings', 'Stats', 'News', 'History']],
    ['Team', ['My club', 'Roster', 'Lineups', 'Pitching', 'Scouting', 'Front office']],
    ['Saves', ['Leagues']],
  ]
}

// What changes a league. All of it waits while a game that he manages is in progress.
const CHANGES = ['day', 'watch', 'season', 'club', 'lineup', 'pitching', 'move', 'automatic', 'office', 'manager',
  'trade', 'answer', 'contract', 'choose', 'history']

export function leagueMenu(pause, watch, backToExhibition, onTeams = null, gameId = null) {
  const el = (id) => document.getElementById(id)
  const dialog = el('hub')
  const tabs = el('hub-tabs')
  const menu = el('hub-menu')
  function menuOpen(open) {
    menu.setAttribute('aria-expanded', String(open))
    menu.textContent = open ? 'Close menu' : 'Menu'
    if (open) tabs.querySelector('[aria-current]')?.focus()
    else menu.focus()
  }
  menu.onclick = () => {
    if (!tabs.inert) menuOpen(menu.getAttribute('aria-expanded') !== 'true')
  }
  const content = el('hub-content')
  const status = el('hub-status')
  const launch = el('league')
  let view, club, teams, saves, histories = [], points = [], pending = false
  let watching = false
  let managed = null // The live game on screen: a practice game or My club's league game.
  let newsFilter = { scope: 'all', league: null, division: null, clubId: null }
  let tableSorts = new Map()
  let rosterGroup = ''
  let openPlayer = null, playerOrigin = null
  let draft = null
  let screen = 'Leagues'
  let sheet = null // An older box score, opened from the calendar.
  let ahead = null // Set while the league plays several days.
  let calendar = {} // The club, month and day picked in the calendar.
  let books = {} // The statistics read from the league so far, by season and level.
  let picked = {} // What the Stats screen shows: the table, the season, the level and the filters.
  let page = null // The open player's page, read from the league.
  let past = { trail: [] } // The open page of the history or of the newspapers, and the pages before it.
  let reports = null // What My club's scouts say of everyone, and the revision it was read from.
  let search = {} // What the Scouting screen shows: the list and its filters.
  const front = frontOffice({
    node, button, caption, emptyNote, sortableTable, table, openCard, read, content,
    view: () => view,
    busy: () => Boolean(ahead),
    saving: () => pending,
    file: (part) => safeFilePart(view.name) + '-s' + view.season + '-' + part + '.csv',
    say: (text) => { status.textContent = text },
    startSeason,
    load: (action, fields) => load(action, { ...saved(), ...fields }, 'Front office'),
    redraw: (focus) => again('Front office', focus),
    // An answer came. The player may have opened another screen since.
    arrived(keepStatus, focus) {
      if (screen === 'Front office') again(screen, focus, keepStatus)
    },
  })
  if (control.archived || location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  const time = el('time')
  const toggle = el('toggle')
  // Playing waits in liveGame.settle. Seeking directly to a result needs
  // the same permission, including a seek to a named moment.
  async function seekAfterRelease(event) {
    const game = managed
    if (!game?.unsure || game.watching || game.takenBack ||
        el('plays').selectedIndex !== game.pitch.at - 1) return
    const target = event.target
    const at = time.value
    if (target === time ? Number(at) < game.release : target.tagName !== 'BUTTON') return
    event.stopImmediatePropagation()
    pause()
    try {
      await game.settle()
      if (managed !== game || game.takenBack) return
      if (target === time) {
        time.value = at
        time.oninput()
      } else target.click()
    } catch {
      control.retry()
    }
  }
  time.addEventListener('input', seekAfterRelease, true)
  el('cues').addEventListener('click', seekAfterRelease, true)
  control.live = () => managed
  control.loading = () => pending && !managed
  function leaveView() {
    managed = watching = null
    toggle.disabled = false
    backToExhibition()
    launch.textContent = 'League'
  }
  // During takeover a failed request is a failed handoff, even on the first tab.
  async function follow(initial = false) {
    const library = await discoverLeagues(undefined, initial ? undefined : AbortSignal.timeout(30000))
    pending = false
    if (library?.relaunch) {
      const notice = el('league-upgrade')
      notice.hidden = false
      notice.querySelector('button').onclick = () => { notice.hidden = true }
      return
    }
    if (!Array.isArray(library?.saves)) throw new Error('Could not open the league.')
    launch.hidden = false
    if (library.live) return live('resume', { name: library.live }, 'Opening game…')
    if (managed) leaveView()
    if (!initial) return
    const resume = history.state?.league
    if (resume && library.saves.includes(resume.name)) {
      pause()
      dialog.showModal()
      // Reloads can only read. Recover even if a save finished while
      // the browser was waiting for a response from the launcher.
      load('open', { name: resume.name }, 'Hub', { game: resume.game })
    }
  }
  control.follow = async () => {
    if (pending) throw new Error('Still loading the league.')
    launch.disabled = true
    try {
      await follow()
    } finally {
      launch.disabled = false
    }
  }
  control.observe = async pitch => {
    if (pending || !managed && !pitch) return
    if (!pitch) return leaveView()
    if (!managed) return control.follow()
    // A whole delivery may have passed between checks. Catch up even
    // when the following pitch is already waiting to be thrown.
    const last = managed.pitch
    if (last.stamp !== pitch.stamp || pitch.shown && !last.shown)
      await live('resume', { name: view.name }, 'Opening game…')
  }
  if (control.owner) {
    pending = !!history.state?.league
    follow(true).catch(() => control.retry?.())
  }

  launch.onclick = async () => {
    pause()
    if (watching === 'practice' && !managed.over && !confirm('Leave the practice game? It is not saved.')) return
    if (watching) {
      // The simulator lets go of the save before the Hub reads it.
      if (managed && !managed.watching && !await managed.end(true)) {
        alert('Could not leave the game. Try Back to Hub again.')
        return
      }
      leaveView()
    }
    dialog.showModal()
    if (view) load('open', { name: view.name })
    else load('list', {}, 'Leagues')
  }
  // The lineup or pitching staff on screen is only in the page until it is saved.
  function unsaved() {
    if (!draft) return false
    if (draft.board) return String(draft.board) !== String(view.office.board)
    const now = draft.rotation ? pitchingDraft(view.pitching) : lineupDraft(view.lineup)
    return JSON.stringify(draft) !== JSON.stringify(now)
  }
  function mayLeave() {
    if (unsaved() && !confirm('Leave without saving your changes?')) return false
    draft = null
    return true
  }
  el('hub-close').onclick = () => { if (mayLeave()) dialog.close() }
  dialog.oncancel = (event) => {
    if (menu.getAttribute('aria-expanded') === 'true' && menu.offsetWidth) {
      event.preventDefault()
      menuOpen(false)
    } else if (!mayLeave()) event.preventDefault()
  }
  dialog.onclose = () => {
    if (menu.getAttribute('aria-expanded') === 'true') menuOpen(false)
    if (!watching) rememberPage({ gameId })
  }

  function saved() {
    return { name: view.name, revision: view.revision }
  }

  function accept(next, orders = false) {
    const previous = view
    view = next
    draft = sheet = null
    if (previous?.name !== view.name) {
      newsFilter = { scope: 'all', league: null, division: null, clubId: null }
      tableSorts = new Map()
      openPlayer = page = null
      picked = {}
      past = { trail: [] }
      search = {}
    }
    if (isNews(past.key)) past.old = true // Another day can add to it.
    if (previous?.name !== view.name || previous.myClub !== view.myClub) {
      rosterGroup = ''
      front.reset()
    }
    // New orders for the front office change no player and no result, so what was read still holds.
    // Another level of scouting changes every report.
    if (orders && previous.office.scouting === view.office.scouting)
      for (const kept of [books, reports, page]) if (kept?.revision === previous.revision) kept.revision = view.revision
    if (previous?.name !== view.name || previous.season !== view.season || previous.myClub !== view.myClub) calendar = {}
    else if (previous.day !== view.day && !ahead) calendar = { club: calendar.club } // Open at the new day.
    points = view.points ?? points
    teams = new Map(view.clubs.map((team) => [team.id, team]))
    club = teams.get(view.myClub)
    onTeams?.(view.clubs.map(({ id, name }) => ({ id, name })))
  }

  // A lost response may still mean a successful commit. Offer a read
  // of the saved day so the player can recover without a second write.
  function failed(error, name) {
    status.setAttribute('role', 'alert')
    status.textContent = error.message + ' '
    if (name) status.append(button('Reopen league', () => load('open', { name })))
    else status.append(button('Retry', () => load('list', {}, 'Leagues')))
  }

  // Play and save one day after another. Stopping, closing the page or an error keeps every
  // day that was saved. The other screens can be read in the meantime.
  async function playAhead(until) {
    if (pending) return
    const goal = until === 'season' ? 'the rest of the season' : until === 'playoffs'
      ? 'every day up to the playoffs' : 'every day through day ' + until
    if (!confirm('Play ' + goal + ' for the whole league and save each day? You can stop after any day.' +
      (typeof until === 'number' ? '' : ' This can take hours.'))) return
    pending = true
    const run = ahead = { stop: false }
    const before = club && [club.w, club.l]
    const start = performance.now()
    let played = 0
    try {
      while (!run.stop && !aheadDone(view, until)) {
        const focused = tabs.contains(document.activeElement)
        const scroll = content.scrollTop
        show(screen === 'Box score' && !view.box ? 'Hub' : screen)
        content.scrollTop = scroll
        if (focused) tabs.querySelector('[aria-current]')?.focus()
        const time = timeLeft(view, until, played, performance.now() - start)
        status.textContent = 'Playing day ' + view.nextDay + (typeof until === 'number' ? ' (through day ' + until + ')' : '') +
          (time ? ' · ' + time : '') + '. Each day is saved. '
        const stop = button('Stop after this day', () => {
          run.stop = true
          status.textContent = 'Stopping after day ' + view.nextDay + '…'
        })
        status.append(stop)
        const next = await request('day', { ...saved(), day: view.nextDay })
        played += next.games.length
        accept(next)
      }
      ahead = null
      calendar = { club: calendar.club }
      show('Hub')
      const [w, l] = club ? [club.w - before[0], club.l - before[1]] : [0, 0]
      status.textContent = 'Saved through day ' + view.day + '.' +
        (w + l ? ' ' + club.name + ' went ' + w + '–' + l + '.' : '')
    } catch (error) {
      ahead = null
      show('Hub')
      failed(error, view.name)
    } finally {
      pending = false
      content.inert = false
    }
  }

  // Read something without changing the screen. Null if the league did not answer.
  async function read(action, fields, text) {
    if (pending) return null
    pending = true
    status.setAttribute('role', 'status')
    // Making the card inert can move focus to the document while its
    // statistics load. Keep the active control unless the user moved on.
    const focus = document.activeElement
    content.inert = tabs.inert = true
    status.textContent = text
    try {
      const answer = await request(action, { ...saved(), ...fields })
      status.textContent = ''
      return answer
    } catch (error) {
      failed(error, view.name)
      return null
    } finally {
      pending = false
      content.inert = tabs.inert = false
      if (dialog.open && content.contains(focus) && [dialog, document.body].includes(document.activeElement))
        focus.focus({ preventScroll: true })
    }
  }

  async function load(action, fields, next = 'Hub', { game = fields.game, done = '' } = {}) {
    if (pending) return
    if (view?.live && fields.name === view.name && CHANGES.includes(action)) {
      status.textContent = 'Your game in progress comes first. Go on with it on the Hub, or let the computer finish it.'
      return
    }
    pending = true
    status.setAttribute('role', 'status')
    content.inert = tabs.inert = true
    const advancing = action === 'day' || action === 'watch' || action === 'finish'
    status.textContent = ['lineup', 'pitching', 'move', 'automatic', 'office', 'trade', 'answer', 'contract', 'manager'].includes(action) ? 'Saving your club…'
      : action === 'choose' ? 'Saving your choices…' : advancing
      ? 'Playing day ' + view.nextDay + ' and saving the results. This can take a few minutes…'
      : action === 'season' ? 'Running the off-season and saving season ' + fields.season + '…'
      : action === 'box' ? 'Opening the box score…'
      : action === 'copy' ? 'Copying the league…'
      : action === 'restore' ? 'Going back to ' + pointText(fields) + '…'
      : 'Opening league… The first build can take a few minutes.'
    try {
      if (['list', 'copy', 'restore'].includes(action)) {
        ({ saves, histories = [], points = [] } = await request(action, fields))
        if (action === 'restore') accept(await request('open', { name: fields.to }))
      } else if (action === 'box') {
        const { teams: box } = await request(action, fields)
        sheet = { game: view.schedule.find((g) => g.id === fields.game), box }
      } else if (action !== 'replay') {
        accept(await request(action, fields), action === 'office')
        // His game is over, so its day can be finished.
        if (action === 'open' && view.live?.over) {
          status.textContent = 'Your game is over. Playing the other games of day ' + view.nextDay + ' and saving the results…'
          accept(await request('finish', { ...saved(), game: view.live.game }))
          if (!view.live) done = 'Saved day ' + view.day + ' with your game.'
        }
      }
      if (dialog.open && view) rememberPage({ gameId, league: { name: view.name } })
      const result = view && clubGame(view.games, view.myClub)
      if (dialog.open && action !== 'box' && game && result?.id === game) {
        status.textContent = 'Day saved. Preparing the full game in 3D…'
        const recording = await request('replay', { ...saved(), game })
        if (!matchesResult(recording, result)) throw new Error('Replay does not match the saved game.')
        if (dialog.open) {
          const { codes, names } = gameLabels(teams, result)
          watch(recording, codes, uniformsFor(recording.kits), names)
          watching = true
          launch.textContent = 'Back to Hub'
          rememberPage({ gameId, league: { name: view.name, game } })
          dialog.close()
        }
      }
      if (view?.years && (action === 'create' || action === 'history')) {
        showMaking(view.years)
        delete view.years
      } else show(next)
      status.textContent = done
    } catch (error) {
      if (action === 'copy' || action === 'restore') show('Leagues')
      else if (view) show(draft || ['move', 'automatic', 'office', 'trade', 'answer', 'contract', 'choose', 'manager'].includes(action) ? screen : action === 'box' ? 'Schedule' : 'Hub')
      failed(error, fields.name)
    } finally {
      pending = false
      content.inert = tabs.inert = false
    }
  }

  // A practice game reads the league and never changes it. A league game counts, and the
  // simulator saves it after each pitch.
  const practice = (opponent, place) =>
    live('practice', { opponent, place }, 'Preparing the practice game… The first build can take a few minutes.')
  const manage = (game) => live('manage', { game }, 'Preparing your game… The first build can take a few minutes.')
  async function live(action, fields, text) {
    if (pending) return
    pending = true
    status.setAttribute('role', 'status')
    content.inert = tabs.inert = true
    status.textContent = text
    try {
      if (action === 'resume' && (!managed || view.name !== fields.name)) accept(await request('open', fields, AbortSignal.timeout(30000)))
      const { recording, earlier, before, state, token, changed, pitch } = await request(action, { ...saved(), ...fields },
        action === 'resume' ? AbortSignal.timeout(30000) : undefined)
      status.textContent = ''
      if (changed) {
        view.live.changed = true
        show('Hub')
        return
      }
      const { codes, names } = gameLabels(teams, recording)
      const game = liveGame(request, token, before, state, earlier, pitch, !control.owner)
      if (managed) leaveView()
      if (!await watch(recording, codes, uniformsFor(recording.kits), names, game))
        throw new Error('Could not open the game.')
      watching = game.watching ? 'snapshot' : recording.practice ? 'practice' : 'managed'
      managed = game
      game.release = recording.plays.at(-1).ball[0][0]
      if (game.watching) {
        const waiting = !pitch.shown
        game.follow = done => {
          toggle.disabled = waiting || done && !pitch.over
          if (!toggle.disabled) return
          if (toggle.dataset.state === 'playing') pause()
          toggle.textContent = waiting ? 'Waiting for pitch' : 'Latest pitch'
        }
        game.follow(false)
      }
      if (pitch.shown) {
        time.value = time.max
        time.oninput()
      }
      launch.textContent = 'Back to Hub'
      dialog.close()
    } catch (error) {
      if (action === 'resume') throw error
      if (!dialog.open && control.owner) dialog.showModal()
      status.textContent = error.message
    } finally {
      pending = false
      content.inert = tabs.inert = false
    }
  }

  function practiceForm() {
    const form = node('form')
    form.className = 'practice-form'
    form.append(node('h2', 'Manage a practice game'),
      node('div', 'You manage ' + club.name + ': pitchers, pinch hitters and runners, fielders, steals and tactics. The game does not count and is not saved.'))
    const select = field(form, 'Opponent', node('select'))
    for (const c of view.clubs) if (c.id !== view.myClub) select.add(new Option(c.name, c.id))
    const place = field(form, 'Where', node('select'))
    place.add(new Option('At home', 'home'))
    place.add(new Option('Away', 'away'))
    submit(form, 'Manage in 3D', () => practice(Number(select.value), place.value))
    content.append(form)
  }

  // Which hundred years a league starts from.
  function historyChoice(form) {
    const select = field(form, 'History before Season 1', node('select'))
    select.add(new Option('Make a new 100 years', 'new'))
    for (const name of histories) select.add(new Option('Saved history: ' + name, 'saved:' + name))
    return select
  }

  function chosen({ value }) {
    return value.startsWith('saved:') ? { history: 'saved', from: value.slice(6) } : { history: value }
  }

  function showMaking(years) {
    show('History')
    content.replaceChildren()
    makingHistory(years, content, { read: () => show('History'), leave: () => show('Hub') })
  }

  function library() {
    const grid = node('div')
    grid.className = 'hub-grid league-library'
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
    const before = historyChoice(create)
    before.add(new Option('No history', 'none'))
    submit(create, 'Create league', () => load('create', { name: name.value.trim(), seed: seed.value, ...chosen(before) }))
    grid.append(open, create)
    if (saves.length) {
      const copy = node('form')
      copy.append(node('h2', 'Copy a league'), node('div', 'The copy starts from the last saved day. The two leagues then go their own ways.'))
      const from = field(copy, 'League', node('select'))
      for (const name of saves) from.add(new Option(name, name, false, name === view?.name))
      const to = field(copy, 'Name of the copy', node('input'))
      to.maxLength = 40
      to.required = true
      const suggest = () => { to.value = from.value.slice(0, 35).trim() + ' copy' }
      from.onchange = suggest
      suggest()
      submit(copy, 'Save a copy', () => load('copy', { name: from.value, to: to.value.trim() }, 'Leagues',
        { done: 'Saved a copy as ' + to.value.trim() + '.' }))
      grid.append(copy)
    }
    if (points.length) goBack(grid)
    content.append(grid)
  }

  // Every league keeps a copy of itself at the start and at the end of its last seasons.
  function goBack(grid) {
    const form = node('form')
    form.append(node('h2', 'Go back in a league'), node('div', 'A league keeps a copy of itself when a season starts and when it ends, the last three. Going back makes a new league from that day. The league you have now stays as it is.'))
    const from = field(form, 'Go back to', node('select'))
    for (const [i, point] of points.entries()) {
      const mine = point.name === view?.name && !points.slice(0, i).some((p) => p.name === point.name)
      // The season first: a long line is cut at its end.
      from.add(new Option('Season ' + point.season + (point.end ? ' end · ' : ' start · ') + point.name, i, false, mine))
    }
    const to = field(form, 'Name of the new league', node('input'))
    to.maxLength = 40
    to.required = true
    const suggest = () => {
      const { name, season, end } = points[from.value]
      to.value = name.slice(0, 25).trim() + ' season ' + season + (end ? ' end' : '')
    }
    from.onchange = suggest
    suggest()
    submit(form, 'Go back', () => {
      const point = points[from.value], name = to.value.trim()
      load('restore', { ...point, to: name }, 'Hub', { done: 'You are at ' + pointText(point) + ' again, in the new league ' + name + '.' })
    })
    grid.append(form)
  }

  function fixtures(title, games) {
    content.append(node('h2', title))
    if (!games.length) return content.append(node('div', 'No games scheduled.'))
    content.append(tableWrap(['Away', 'Score', 'Home'], games.map((g) => ({
      mine: g.home === view.myClub || g.away === view.myClub,
      values: [teams.get(g.away).name, g.runs?.join(' – ') ?? 'vs', teams.get(g.home).name],
    }))))
  }

  // One club's season by month, and every game of the day picked in it.
  function schedule() {
    const id = calendar.club ?? view.myClub ?? view.clubs[0].id
    const months = clubCalendar(view, id)
    const day = calendar.day ?? (view.day || view.nextDay)
    const at = calendar.month ?? Math.max(0, months.findIndex((m) => m.days.some((d) => d.day === day)))
    const pick = (change, focus) => {
      calendar = { ...calendar, ...change }
      const scroll = content.scrollTop
      show('Schedule', true)
      content.scrollTop = scroll
      content.querySelector('[data-control="' + focus + '"]')?.focus()
    }
    const bar = node('div')
    bar.className = 'hub-bar calendar-bar'
    const select = node('select')
    select.setAttribute('aria-label', 'Club')
    select.dataset.control = 'club'
    for (const c of view.clubs) select.add(new Option(c.name, c.id, false, c.id === id))
    select.onchange = () => pick({ club: Number(select.value) }, 'club')
    const turn = (step, arrow, label) => {
      const move = button(arrow, () => pick({ month: at + step }, label))
      move.setAttribute('aria-label', label)
      move.dataset.control = label
      move.disabled = !months[at + step]
      return move
    }
    bar.append(select, turn(-1, '◀', 'Month before'), node('h2', months[at].month), turn(1, '▶', 'Month after'))
    const grid = node('div')
    grid.className = 'calendar'
    for (const { day: number, date, game } of months[at].days) {
      const line = game && clubLine(game, id, (other) => teams.get(other).code)
      const cell = button('', () => pick({ day: number, month: at }, 'day' + number))
      cell.dataset.control = 'day' + number
      cell.append(node('small', date), node('b', line?.against ?? 'Off'), node('span', line?.score ?? ''))
      cell.setAttribute('aria-pressed', String(number === day))
      cell.classList.toggle('won', Boolean(line?.score.startsWith('W')))
      cell.classList.toggle('off', !game)
      grid.append(cell)
    }
    const games = [...view.schedule, ...(view.nextGames[0]?.playoff ? view.nextGames : [])].filter((g) => g.day === day)
    const { month, date } = leagueDate(day)
    content.append(bar, grid, node('h2', 'Day ' + day + ' · ' + month + ' ' + date))
    if (!view.complete && !view.live && day >= view.nextDay) {
      const actions = node('div')
      actions.className = 'hub-actions'
      const play = button('Play through day ' + day, () => playAhead(day))
      play.disabled = Boolean(ahead)
      actions.append(play)
      content.append(actions)
    }
    if (!games.length) return content.append(node('div', 'No games on this day.'))
    content.append(tableWrap(['Away', 'Score', 'Home', ''], games.map((g) => {
      const box = g.runs && button('Box score', () => load('box', { ...saved(), game: g.id }, 'Box score'))
      if (box) box.disabled = Boolean(ahead)
      return {
        mine: g.home === view.myClub || g.away === view.myClub,
        values: [teams.get(g.away).name, g.runs?.join(' – ') ?? 'vs', teams.get(g.home).name, box],
      }
    })))
  }

  // `step` is how far you came in the off-season on the Front office screen.
  function startSeason(step = 0) {
    const next = view.season + 1
    const draft = view.office?.board.length && !view.office.autoDraft ? 'The draft follows your board first. Your front office' : 'Your front office makes the draft picks. It'
    const rest = step > 5 ? '' : step ? ' Your front office makes the rest of the signings.'
      : ' ' + draft + ' handles the contracts and signings.'
    if (!confirm((step ? 'Start season ' : 'Run the off-season and start season ') + next + '?' + rest)) return
    load('season', { ...saved(), season: next })
  }

  function matchup(game) {
    const heading = node('h2')
    heading.className = 'matchup'
    for (const id of [game.away, game.home]) {
      const team = teams.get(id)
      const side = node('span')
      side.append(node('small', team.code + ' · ' + team.w + '–' + team.l), node('b', team.name))
      if (id === game.home) heading.append(node('em', 'at'))
      heading.append(side)
    }
    return heading
  }

  // My club's league game that he began to manage and has not finished.
  function gameInProgress() {
    const { game: id, inning, top, score, over, changed } = view.live
    const { away, home } = clubGame(view.nextGames, view.myClub)
    const names = [away, home].map((id) => teams.get(id).name)
    const card = node('section')
    card.className = 'game-day'
    card.append(node('small', 'Your game in progress · Day ' + view.nextDay), matchup({ away, home }),
      node('div', [over ? 'Final' : (top ? 'Top ' : 'Bottom ') + inning, names.map((name, i) => name + ' ' + score[i]).join(', ')].join(' · ')))
    const actions = node('div')
    actions.className = 'hub-actions'
    const finish = () => load('finish', { ...saved(), game: id })
    if (changed) card.append(node('div', 'The simulator was updated after you began this game, and it now plays it in another way. This game cannot go on. You can start it again from the first pitch.'))
    else if (over) actions.append(button('Save the day', finish))
    else actions.append(button('Go on in 3D', () => manage(id)), button('Let the computer finish it', () => {
      if (confirm('Let the computer manage your club to the end of this game, and play the rest of day ' + view.nextDay + '?')) finish()
    }))
    if (!over || changed) actions.append(button('Start over', () => {
      if (confirm('Forget this game and your orders? It then starts again from the first pitch.')) load('abandon', { ...saved(), game: id })
    }))
    actions.firstElementChild.className = 'primary'
    card.append(actions, node('div', changed ? '' : 'The game is saved after each pitch. Your club and the league wait until it is over.'))
    content.append(card)
  }

  function gameDay() {
    if (view.live) return gameInProgress()
    const upcoming = clubGame(view.nextGames, view.myClub)
    const result = clubGame(view.games, view.myClub)
    const complete = view.complete ? seasonCompleteSummary(view) : null
    if (complete) {
      const card = node('section')
      card.className = 'game-day'
      const next = view.season + 1
      const start = button('Start season ' + next, () => startSeason())
      start.className = 'primary'
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(start)
      card.append(node('small', complete.kicker), node('h2', complete.heading))
      if (complete.detail) card.append(node('div', complete.detail))
      if (club) actions.append(button('Run my off-season myself', () => {
        front.open('Off-season')
        show('Front office')
      }))
      card.append(actions,
        node('div', 'Over the winter players age and develop, veterans retire, and clubs re-sign, draft and sign players.'))
      content.append(card)
    } else {
      const card = node('section')
      card.className = 'game-day'
      card.append(node('small', (upcoming?.playoff ? 'Playoffs' : 'Next up') + ' · Day ' + view.nextDay))
      const title = upcoming
        ? teams.get(upcoming.away).name + ' at ' + teams.get(upcoming.home).name
        : club ? 'No game for ' + club.name : 'Follow a club to watch its games in 3D'
      card.append(upcoming ? matchup(upcoming) : node('h2', title))
      const actions = node('div')
      actions.className = 'hub-actions'
      function advance(watch) {
        const prompt = 'Play day ' + view.nextDay + ' for the whole league and save the results?'
        if (!confirm(prompt + (watch ? ' Then watch ' + title + ' in 3D.' : ''))) return
        if (watch) load('watch', { ...saved(), game: upcoming.id })
        else load('day', { ...saved(), day: view.nextDay })
      }
      if (upcoming) actions.append(button('Manage this game', () => manage(upcoming.id)), button('Watch in 3D', () => advance(true)))
      actions.append(button('Play day ' + view.nextDay, () => advance(false)))
      actions.firstElementChild.className = 'primary'
      const further = node('div')
      further.className = 'hub-actions play-ahead'
      further.append(node('strong', 'Play ahead'))
      further.append(button('Play a week', () => playAhead(view.day + 7)))
      if (!view.nextGames.some((g) => g.playoff)) further.append(button('Play to the playoffs', () => playAhead('playoffs')))
      further.append(button('Play to the end of the season', () => playAhead('season')))
      card.append(actions, node('div', 'Each day saves automatically. Replays won’t change your record.' +
        (upcoming ? ' A game that you manage counts, and you can stop and go on later.' : '')), further)
      content.append(card)
    }
    if (result) {
      fixtures((result.playoff ? 'Playoffs' : 'Final') + ' · Day ' + result.day, [result])
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(button('Replay in 3D', () => load('replay', { ...saved(), game: result.id })),
        button('Box score', () => show('Box score')))
      content.append(actions)
    } else if (complete?.clincher) {
      fixtures(complete.clincherTitle, [complete.clincher])
    } else if (!club && view.day) fixtures('Results · Day ' + view.day, view.games)
  }

  function summary() {
    const bar = node('div')
    bar.className = 'hub-bar hub-club'
    bar.append(node('h2', club ? club.name + ' · ' + club.w + '–' + club.l : 'Choose a club to follow'))
    bar.append(button(club ? 'Change club' : 'Choose My club', () => {
      show('My club')
      const picker = content.querySelector('.club-choice')
      if (picker) picker.open = true
      content.querySelector('form select')?.focus()
    }))
    content.append(bar)
    if (club) content.append(node('div', [club.league, club.division, view.capRoom + ' cap room'].join(' · ')))
    if (view.alerts.length) {
      const alerts = node('ul')
      alerts.className = 'hub-alerts'
      alerts.append(...view.alerts.map((text) => node('li', text)))
      content.append(alerts)
    }
    gameDay()
    if (club) practiceForm()
    if (!club && !view.complete) fixtures('Next up · Day ' + view.nextDay, view.nextGames)
  }

  function boxScore() {
    const { game, box } = sheet ?? { game: clubGame(view.games, view.myClub), box: view.box }
    if (sheet) {
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(button('Back to the schedule', () => show('Schedule')))
      content.append(actions)
    }
    fixtures('Box score · Day ' + game.day, [game])
    const grid = node('div')
    grid.className = 'hub-grid'
    box.forEach(({ batters, pitchers }, side) => {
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

  function openCard() {
    const card = renderPlayerCard()
    if (card) content.append(card)
  }

  // A name that opens the player's card. `text` may say more than the name.
  const nameButton = ({ id, name }, text = name) => button(text, () => showPlayer({ id, name }))

  // Read the team from the saved orders. Opening a player or a section
  // never submits the separate form for switching clubs.
  function teamOverview() {
    const section = node('section')
    section.className = 'team-overview'
    const label = node('small', club.league + ' · ' + club.division)
    section.append(label, node('h2', club.name))
    const ledger = node('dl')
    for (const [title, value] of [
      ['Record', club.w + '–' + club.l], ['Cap room', view.capRoom],
      ['Active', view.roster.active.length], ['Farm', view.roster.farm.length],
    ]) {
      const stat = node('div')
      stat.append(node('dt', title), node('dd', value))
      ledger.append(stat)
    }
    section.append(ledger)
    const { rotation, bullpen } = view.pitching
    const next = nextStarter(view.pitching, rotation.map((p) => p.id))
    const staff = node('div')
    staff.className = 'team-staff'
    for (const [title, player] of [
      ['Next starter', !view.complete && rotation.find((p) => p.id === next)],
      ['Closer', bullpen.find((p) => p.role === 'Closer')],
    ]) {
      if (!player) continue
      const row = node('div')
      row.append(node('small', title), nameButton(player), node('span', conditionOf(player)))
      staff.append(row)
    }
    section.append(staff)
    content.append(section)
  }

  function myClub() {
    openCard()
    const form = node('form')
    if (!club) form.append(node('h2', 'Pick your club'))
    const select = field(form, 'My club', node('select'))
    for (const c of view.clubs) select.add(new Option(c.name, c.id, false, c.id === view.myClub))
    submit(form, 'Save club', () => {
      const id = Number(select.value)
      if (confirm('Make ' + teams.get(id).name + ' your club in ' + view.name + '?'))
        load('club', { name: view.name, revision: view.revision, club: id })
    })
    if (!club) return content.append(form)
    teamOverview()
    const change = node('details')
    change.className = 'club-choice'
    change.append(node('summary', 'Change club'), form)
    content.append(change)
    gameDay()
    winter()
  }

  function winter() {
    const drafted = Object.values(view.roster).flat().filter((p) => p.drafted)
    if (drafted.length) {
      const names = node('div')
      names.className = 'hub-actions'
      names.append(...drafted.map((p) => nameButton(p, p.name + ' (' + p.usual + ', ' + p.age + ')')))
      content.append(node('h2', 'New from the draft'), names)
    }
    const rows = developmentRows(view.development)
    if (!rows.length) return
    content.append(node('h2', 'Player development · Winter before season ' + view.season),
      caption('Changes are in scouting points (50 is an average big leaguer, 10 is a big step). Playing time is the share of a regular’s season. Through age 25, a player who sits grows less.'),
      sortableTable({
        key: 'club:development',
        headers: ['Player', 'Pos', 'Age', 'Playing time', 'Biggest changes'],
        rows,
        leftCols: [0, 1, 4],
        defaultDirs: ['asc', 'asc', 'asc', 'desc', 'desc'],
        csvName: safeFilePart(view.name) + '-s' + view.season + '-development.csv',
        playerCol: 0,
      }))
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
    // What is new keeps its mark while this screen is open. Then he has read it.
    const fresh = new Set((view.news ?? []).filter((item) => isNew(item, view)))
    if (fresh.size) {
      view.newsRead = Math.max(...[...fresh].map((item) => item.stamp))
      request('seen', { name: view.name, seed: view.seed, stamp: view.newsRead }).catch(() => {}) // It is then new once more.
    }
    if (!ahead) {
      const papers = node('div')
      papers.className = 'hub-actions'
      papers.append(button('Read the newspapers', () => {
        past = { key: 'news', old: true, trail: past.key ? [...past.trail, past.key] : [] }
        show('History')
      }))
      content.append(papers)
    }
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
          values: [(fresh.has(item) ? 'New · ' : '') + formatWhen(item.season, item.day), newsKindLabel(item.kind), item.text],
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

  function renderPlayerCard() {
    // A card closes when the league it was read from has changed.
    const prospect = openPlayer?.prospect && (ahead || reports?.revision === view.revision)
      ? reports?.prospects.find((p) => p.id === openPlayer.id) : null
    if (openPlayer?.prospect ? !prospect : page && page.revision !== view.revision && !ahead) openPlayer = page = null
    if (!openPlayer) return null
    const data = !prospect && playerCardData(view, openPlayer) ||
      { name: page?.name ?? openPlayer.name ?? 'Player', awards: [], records: [], leaders: [], transactions: [] }
    const card = node('section')
    card.className = 'game-day player-card'
    card.dataset.playerCard = 'true'
    const bar = node('div')
    bar.className = 'hub-bar'
    const head = node('div')
    head.append(node('small', 'Player card'), node('h2', data.name))
    bar.append(head, button('Close', () => {
      openPlayer = page = null
      card.remove()
      if (playerOrigin?.button.isConnected) {
        content.scrollTop = playerOrigin.scroll
        playerOrigin.button.focus({ preventScroll: true })
      }
      playerOrigin = null
    }))
    card.append(bar)
    const meta = prospect ? ['Draft prospect', ...stats.playerFacts({ ...prospect, club: null, retired: null })].filter((fact) => fact !== 'Free agent')
      : page ? stats.playerFacts(page) : [data.club, data.position, data.bats ? 'Bats ' + data.bats : null].filter(Boolean)
    if (meta.length) card.append(node('div', meta.join(' · ')))
    if (prospect) {
      card.append(caption(stats.measuredFacts(prospect.measured).join(' · ')))
      scoutingReport(card, prospect)
    } else if (page) playerPage(card)
    else if (ahead) card.append(caption('More statistics open when the run of days stops.'))
    if (data.batting && !page) {
      card.append(
        node('h2', 'Season ' + view.season + ' batting'),
        tableWrap(
          ['AB', 'H', 'HR', 'RBI', 'AVG'],
          [{
            values: [
              data.batting.ab,
              data.batting.h,
              data.batting.hr,
              data.batting.rbi,
              formatStatValue(data.batting.avg, 3),
            ],
          }],
          [],
        ),
      )
    }
    if (data.hallOfFame) {
      const h = data.hallOfFame
      card.append(caption(
        'Hall of Fame · Inducted Season ' + h.inducted + ' · ' + h.seasons + ' seasons · ' + formatSignedRuns(h.score) + ' runs',
      ))
    }
    if (data.awards.length) {
      card.append(
        node('h2', 'Awards'),
        tableWrap(
          ['Season', 'Award', 'Club', 'Runs'],
          data.awards.map((a) => ({
            values: [a.season, a.title, a.club ?? '—', formatSignedRuns(a.score)],
          })),
          [1, 2],
        ),
      )
    }
    if (data.records.length) {
      card.append(
        node('h2', 'Records'),
        tableWrap(
          ['Record', 'Scope', 'Season', 'Value'],
          data.records.map((r) => ({
            values: [r.title, r.scope === 'career' ? 'Career' : 'Season', r.season ?? '—', formatStatValue(r.value, r.digits)],
          })),
          [0, 1],
        ),
      )
    }
    if (data.leaders.length) {
      card.append(
        node('h2', 'Current leaders'),
        tableWrap(
          ['Statistic', 'Club', 'Value'],
          data.leaders.map((l) => ({
            values: [l.title, l.team ?? '—', formatStatValue(l.value, l.digits)],
          })),
          [0, 1],
        ),
      )
    }
    if (data.transactions.length) {
      card.append(
        node('h2', 'Transactions'),
        tableWrap(
          ['When', 'Move'],
          data.transactions.map((t) => ({ values: [t.when, t.summary] })),
          [0, 1],
        ),
      )
    }
    return card
  }

  const shortDate = (day) => {
    const { month, date } = leagueDate(day)
    return month.slice(0, 3) + ' ' + date
  }

  // What My club's scouts say of a player.
  function scoutingReport(card, report) {
    const sum = node('div')
    sum.className = 'scout-sum'
    for (const [label, range] of [['Overall', report.overall], ['Potential', report.potential]]) {
      if (!range) continue
      const box = node('div')
      box.append(node('small', label), node('b', scouting.grade(range)))
      sum.append(box)
    }
    const grid = node('div')
    grid.className = 'hub-grid scout-report'
    for (const [title, rows] of scouting.reportGroups(report)) {
      const group = node('div')
      const labels = [title, 'Now', ...(report.potential ? ['Potential'] : [])]
      group.append(table(labels, rows.map((values) => ({ values: values.slice(0, labels.length) }))))
      grid.append(group)
    }
    card.append(node('h2', 'Scouting report'), sum, grid, caption(SCALE))
  }

  // A player's seasons, and one of them in detail.
  function playerPage(card) {
    const file = safeFilePart(page.name)
    const section = (title, table) => card.append(node('h2', title), sortableTable({
      ...table, key: 'card:' + title, csvName: file + '-' + safeFilePart(title) + '.csv',
    }))
    const facts = stats.measuredFacts(page.measured)
    if (facts.length) card.append(caption(facts.join(' · ')))
    if (page.scouting) scoutingReport(card, page.scouting)
    if (page.winters.length)
      card.append(node('h2', 'Winters at your club'), tableWrap(['Winter', 'Playing time', 'Changes'], scouting.winterRows(page.winters), [0, 2]))
    for (const [title, table] of stats.seasonTables(page)) section(title, table)
    const { detail } = page
    if (!detail) return card.append(emptyNote('No league games yet.'))
    const label = ({ season, level }) => 'Season ' + season + ' · ' + stats.LEVELS[level]
    const seasons = new Map(page.seasons.map((row) => [label(row), row]))
    const select = node('select')
    select.dataset.control = 'detail'
    for (const name of [...seasons.keys()].reverse()) select.add(new Option(name, name, false, name === label(detail)))
    select.disabled = Boolean(ahead)
    select.onchange = async () => {
      const { season, level } = seasons.get(select.value)
      await readPlayer(season, level)
      const again = content.querySelector('[data-control="detail"]')
      again?.scrollIntoView({ block: 'center' })
      again?.focus()
    }
    const bar = node('div')
    bar.className = 'news-filters'
    const pair = node('label', 'Splits and games from')
    pair.append(select)
    bar.append(pair)
    card.append(bar)
    const streaks = stats.streakFacts(detail, shortDate)
    if (streaks.length) card.append(node('div', streaks.join(' · ')))
    if (detail.pitches.length) section('Pitches', stats.pitchTable(detail))
    for (const [title, table] of stats.splitTables(detail)) section(title, table)
    for (const [title, table] of stats.gameLogs(detail, shortDate)) section(title, table)
  }

  function drawPlayer() {
    const existing = content.querySelector('[data-player-card]')
    const card = renderPlayerCard()
    if (!card) existing?.remove()
    else if (existing) {
      const hadFocus = existing.contains(document.activeElement)
      existing.replaceWith(card)
      if (hadFocus) card.querySelector('button').focus({ preventScroll: true })
    } else {
      content.prepend(card)
      card.querySelector('button').focus({ preventScroll: true })
    }
  }

  async function readPlayer(season, level) {
    const ref = openPlayer
    const ask = (when) => read('player', { player: ref.id, season: when.season, level: when.level }, 'Reading ' + (ref.name ?? 'the player') + '’s statistics…')
    let next = await ask({ season, level })
    // Someone who did not play then. Show the last season that he did.
    const last = next && !next.detail && next.seasons.toSorted((a, b) => b.season - a.season || a.level - b.level)[0]
    if (last) next = await ask(last)
    if (!next || openPlayer !== ref) return
    page = { ...next, revision: view.revision }
    drawPlayer()
  }

  function showPlayer(ref) {
    if (!content.querySelector('[data-player-card]')) {
      playerOrigin = { button: document.activeElement, scroll: content.scrollTop }
    }
    openPlayer = ref
    page = null
    drawPlayer()
    content.scrollTop = 0
    if (ref.id == null || ref.prospect || ahead) return
    const { season, level } = screen === 'Stats' ? picked : { season: statSeason(), level: 0 }
    readPlayer(season, level)
  }

  // `titles` says what each heading stands for, `start` is the column that sorts at first, and
  // the `foot` rows stay last.
  function sortableTable({ key, headers, titles = [], rows, foot = [], leftCols = [0], defaultDirs = [], start = null, csvName, playerCol = null }) {
    const left = new Set(leftCols)
    const section = node('div')
    const controls = node('div')
    controls.className = 'hub-actions'
    const wrap = node('div')
    wrap.className = 'hub-table-wrap'
    const tbl = node('table')
    const headRow = tbl.createTHead().insertRow()
    const body = tbl.createTBody()

    const sorting = () => tableSorts.get(key) ?? (start == null ? null : { col: start, dir: defaultDirs[start] })
    const sorted = () => {
      const sort = sorting()
      return [...(sort ? sortRows(rows, sort.col, sort.dir) : rows), ...foot]
    }

    function renderBody() {
      const sort = sorting()
      headRow.replaceChildren()
      headers.forEach((label, col) => {
        const th = node('th')
        if (left.has(col)) th.className = 'left'
        const isCurrent = sort?.col === col
        th.setAttribute('aria-sort', isCurrent ? (sort.dir === 'asc' ? 'ascending' : 'descending') : 'none')
        const arrow = isCurrent ? (sort.dir === 'asc' ? ' ▲' : ' ▼') : ''
        const btn = button(label + arrow, () => {
          tableSorts.set(key, nextSortState(sorting(), col, defaultDirs[col] ?? (left.has(col) ? 'asc' : 'desc')))
          renderBody()
          headRow.children[col].firstChild.focus()
        })
        if (titles[col]) btn.title = titles[col]
        th.append(btn)
        headRow.append(th)
      })
      body.replaceChildren()
      for (const row of sorted()) {
        const tr = body.insertRow()
        if (row.mine) tr.className = 'mine'
        if (foot.includes(row)) tr.className = 'total'
        row.values.forEach((value, col) => {
          const td = tr.insertCell()
          if (left.has(col)) td.className = 'left'
          if (value instanceof Node) td.append(value)
          else if (playerCol === col && row.playerKey != null) {
            td.append(button(String(value), () => showPlayer(row.playerKey)))
          } else {
            td.textContent = value
          }
        })
      }
    }

    if (csvName) {
      controls.append(button('Export CSV', () => downloadCsv(csvName, headers, sorted())))
      section.append(controls)
    }
    wrap.append(tbl)
    section.append(wrap)
    section.className = 'stat-table'
    renderBody()
    return section
  }

  // The orders to the front office as they are saved.
  function orders() {
    const { board, autoDraft, autoTrades, autoMoves, offers, autoContracts, autoSignings, autoCuts } = view.office
    return { board, autoDraft, autoTrades, autoMoves, offers, autoContracts, autoSignings, autoCuts, scouting: null }
  }

  // What the clubs do on their own, and how well all scouts see.
  function assistant() {
    const { office } = view
    const form = node('form')
    form.append(node('h2', 'Your assistant'))
    const pick = (label, options, value, note) => {
      const select = field(form, label, node('select'))
      for (const [text, option] of options) select.add(new Option(text, option, false, option === value))
      form.append(caption(note))
      return select
    }
    const draft = pick('Draft', [['Follow my board first, then my scouts', 'no'], ['My assistant makes every pick', 'yes']],
      office.autoDraft ? 'yes' : 'no', 'When your board is empty or used up, your scouts’ list decides.')
    const trades = pick('Trades', [['My front office trades for me', 'yes'], ['I trade, and other clubs send me offers', 'offers'], ['I trade, and I want no offers', 'no']],
      office.autoTrades ? 'yes' : office.offers ? 'offers' : 'no', 'If you choose offers, at most one comes each week. You answer it in Front office, Trades.')
    const moves = pick('Call-ups', [['I call up and send down players', 'no'], ['My assistant does it each day', 'yes']],
      office.autoMoves ? 'yes' : 'no', 'He calls up a farm player who is clearly better, and he fills a hole after a trade.')
    // The three jobs of the off-season, in the order of its steps.
    form.append(node('h2', 'Your off-season'))
    const winter = [['Contracts that end', 'autoContracts', 'He keeps the players who are worth what they ask, and lets the others go.'],
      ['Free agents', 'autoSignings', 'He makes the offers in the five rounds of free agency. During the season you sign free agents yourself.'],
      ['Last cuts', 'autoCuts', 'He gets the club down to 46 players and fills the open places.']]
      .map(([label, job, note]) => [job, pick(label, [['I choose in Front office, Off-season', 'no'], ['My assistant does it', 'yes']], office[job] ? 'yes' : 'no', note)])
    form.append(node('h2', 'Difficulty'))
    const levels = [['Easy: ranges half as wide', 'Easy'], ['Normal', 'Normal'], ['Hard: ranges half as wide again', 'Hard']]
    const level = pick('Scouting difficulty', office.scouting ? levels : [['As this league was made', ''], ...levels], office.scouting ?? '',
      'This changes what the scouts of every club see, not how good the players are.')
    submit(form, 'Save', () => load('office', {
      ...saved(), ...orders(), ...Object.fromEntries(winter.map(([job, select]) => [job, select.value === 'yes'])), autoDraft: draft.value === 'yes', autoTrades: trades.value === 'yes',
      autoMoves: moves.value === 'yes', offers: trades.value === 'offers' || trades.value === 'yes' && office.offers, scouting: level.value || null,
    }, 'Scouting', { done: 'Saved.' }))
    const rest = node('section')
    rest.append(node('h2', 'Lineups and pitching'),
      node('div', 'The computer sets your lineups, rotation and bullpen roles until you change them in Lineups or Pitching. This gives those jobs back to it.'))
    if (!view.complete) {
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(automatic())
      rest.append(actions)
    }
    rest.append(caption('If you start the next season from the Hub without going through your off-season, your assistant does all of these winter jobs.'))
    content.append(form, rest)
  }

  function draftBoard(redraw) {
    const { office } = view
    const board = draft?.board ?? office.board
    const names = new Map(reports.prospects.map((p) => [p.id, p]))
    const section = node('section')
    section.append(node('h2', 'Your draft board'), caption((office.autoDraft
      ? 'Your assistant makes every pick now, so this board waits. You can change that in Assistant and difficulty. '
      : 'Your club picks from this board first, in this order, then from your scouts’ list. ') +
      'The draft is in the off-season. ' + (view.day ? 'With the standings of today: ' + scouting.pickLine(office) : '')))
    if (board.length) {
      const list = node('ol')
      list.className = 'lineup-order'
      board.forEach((id, index) => {
        const p = names.get(id)
        const row = node('li')
        row.append(node('div', (index + 1) + '. ' + p.name + ' · ' + p.position + ' · ' + p.age))
        const act = (text, word, next, disabled = false) => {
          const control = button(text, () => redraw(next(), 'board' + id + word))
          control.dataset.control = 'board' + id + word
          control.setAttribute('aria-label', (word === 'off' ? 'Take ' + p.name + ' off the board' : 'Move ' + p.name + ' ' + word))
          control.disabled = disabled
          row.append(control)
        }
        act('▲', 'up', () => scouting.moveProspect(board, index, -1), !index)
        act('▼', 'down', () => scouting.moveProspect(board, index, 1), index === board.length - 1)
        act('✕', 'off', () => scouting.toggleProspect(board, id))
        list.append(row)
      })
      section.append(list)
    } else section.append(emptyNote('Nobody yet. Press Add beside a prospect. The board holds ' + scouting.BOARD_SIZE + '.'))
    if (unsaved()) {
      const actions = node('div')
      actions.className = 'hub-actions'
      const save = button('Save draft board', () => load('office', {
        ...saved(), ...orders(), board,
      }, 'Scouting', { done: 'Saved your draft board.' }))
      save.className = 'primary'
      actions.append(save, button('Undo changes', () => { draft = null; redraw() }))
      section.append(actions)
    }
    return section
  }

  function scoutingScreen() {
    if (reports?.revision !== view.revision && !ahead) reports = null
    search = { list: 'Hitters', ...search }
    const { list } = search

    // Draw again with something else picked, and keep the keyboard and the place on the page.
    function pick(change, focus = null) {
      search = { ...search, ...change, fault: false }
      const scroll = content.scrollTop
      show('Scouting')
      content.scrollTop = scroll
      if (focus) content.querySelector('[data-control="' + focus + '"]:not(:disabled)')?.focus()
    }

    const kinds = node('div')
    kinds.className = 'news-scopes'
    kinds.setAttribute('role', 'group')
    kinds.setAttribute('aria-label', 'List')
    for (const name of ['Hitters', 'Pitchers', 'Draft prospects', 'Assistant and difficulty']) {
      const kind = button(name, () => {
        if (name.startsWith('Assistant') && !mayLeave()) return
        pick({ list: name, position: null }, name)
      })
      kind.dataset.control = name
      kind.setAttribute('aria-pressed', String(name === list))
      kinds.append(kind)
    }
    if (list.startsWith('Assistant')) {
      content.append(kinds)
      return assistant()
    }
    if (!reports) {
      content.append(node('h2', 'Scouting'))
      if (ahead) return content.append(emptyNote('This opens when the run of days stops.'))
      if (search.fault) return content.append(emptyNote('The reports could not be read.'), button('Try again', () => pick({})))
      read('scouting', { season: view.season, level: 0 }, 'Reading your scouts’ reports… Late in a season the first look takes a while.').then((answer) => {
        if (answer) reports = { ...answer, revision: view.revision }
        else search.fault = true
        if (screen === 'Scouting') show('Scouting', !answer)
      })
      return
    }
    openCard()
    content.append(kinds)

    const prospects = list === 'Draft prospects'
    const redraw = (board, focus) => {
      if (board) draft = { board }
      pick({}, focus)
    }
    if (prospects) content.append(draftBoard(redraw))
    const filters = node('div')
    filters.className = 'news-filters'
    const choice = (label, name, options, number = false) => {
      const select = node('select')
      select.dataset.control = name
      for (const [text, option] of options) select.add(new Option(text, option ?? '', false, option === (search[name] ?? null)))
      select.onchange = () => pick({ [name]: select.value === '' ? null : number ? Number(select.value) : select.value, ...(name === 'kind' ? { position: null } : {}) }, name)
      const pair = node('label', label)
      pair.append(select)
      filters.append(pair)
    }
    if (prospects) choice('Players', 'kind', [['Everyone', null], ['Hitters', 'Hitters'], ['Pitchers', 'Pitchers']])
    else {
      choice('Club', 'club', [['All clubs', null], ...view.clubs.map((c) => [c.name, c.id])], true)
      choice('Level', 'level', [['All', null], ...scouting.LEVELS.map((name) => [name, name])])
    }
    const kind = prospects ? search.kind ?? null : list
    const all = scouting.pickPlayers(prospects ? reports.prospects : reports.players, { kind })
    const places = stats.positionsIn(all)
    if (places.length > 1) choice('Position', 'position', [['All', null], ...places.map((p) => [p, p])])
    choice('Age', 'age', scouting.AGES, true)
    const { club: team = null, level = null, position = null, age = null } = search
    const rows = scouting.pickPlayers(all, prospects ? { position, age } : { club: team, level, position, age })
    content.append(filters, caption(SCALE))
    if (!rows.length) return content.append(emptyNote('No one to show.'))
    const board = draft?.board ?? view.office.board
    const mark = (p, place) => {
      const control = button(place ? place + ' ✕' : 'Add', () => redraw(scouting.toggleProspect(board, p.id), 'mark' + p.id))
      control.dataset.control = 'mark' + p.id
      control.setAttribute('aria-label', place ? 'Take ' + p.name + ' off your board' : 'Add ' + p.name + ' to your board')
      control.disabled = !place && board.length >= scouting.BOARD_SIZE
      return control
    }
    const table = prospects ? scouting.prospectTable(kind, rows, reports.prospects, board, mark)
      : scouting.playerTable(kind, rows, view.myClub)
    if (prospects) for (const row of table.rows) row.playerKey.prospect = true
    const shown = sortableTable({
      ...table,
      key: 'scouting:' + list + (kind ?? ''),
      csvName: [view.name, 's' + view.season, 'day' + view.day, list].map(safeFilePart).join('-') + '.csv',
      playerCol: 0,
    })
    shown.className = 'stat-table'
    content.append(shown)
  }

  // The season with the latest games: before opening day, the one that ended.
  const statSeason = () => view.day || view.season === 1 ? view.season : view.season - 1

  function statsScreen() {
    if (books.revision !== view.revision && !ahead) books = { revision: view.revision, stats: new Map(), logs: new Map() }
    picked = { table: 'Leaders', season: statSeason(), level: 0, club: null, position: null, everyone: false, ...picked }
    const { table } = picked
    const at = picked.season + '/' + picked.level
    const logs = Boolean(stats.TABLES[table]?.logs)
    const data = books.stats?.get(at)
    const deep = books.logs?.get(at)

    // Draw again with something else picked, and keep the keyboard on the control that did it.
    function pick(change, focus = null) {
      picked = { ...picked, ...change, focus, fault: false }
      show('Stats')
    }

    const missing = !data ? 'stats' : logs && !deep && data.games ? 'logs' : null
    if (missing && !ahead && !picked.fault) {
      content.append(node('h2', 'Statistics'))
      read(missing, { season: picked.season, level: picked.level }, missing === 'logs'
        ? 'Reading every game of the season… Late in a season this takes a few seconds.'
        : 'Reading the statistics… Late in a season the first look takes a while.').then((answer) => {
        if (answer) books[missing].set(at, answer)
        else picked.fault = true
        if (screen === 'Stats') show('Stats', !answer)
      })
      return
    }
    const closed = () => ahead ? [emptyNote('This opens when the run of days stops.')]
      : [emptyNote('The statistics could not be read.'), button('Try again', () => pick({}))]
    if (!data) return content.append(node('h2', 'Statistics'), ...closed())

    function choice(label, name, options, value, choose) {
      const select = node('select')
      select.dataset.control = name
      for (const [text, option] of options) select.add(new Option(text, option ?? '', false, option === value))
      select.onchange = () => pick(choose(select.value), name)
      const pair = node('label', label)
      pair.append(select)
      return pair
    }

    const card = renderPlayerCard()
    if (card) content.append(card)
    const kinds = node('div')
    kinds.className = 'news-scopes'
    kinds.setAttribute('role', 'group')
    kinds.setAttribute('aria-label', 'Table')
    for (const name of ['Leaders', ...Object.keys(stats.TABLES), 'League']) {
      const kind = button(name, () => pick({ table: name }, name))
      kind.dataset.control = name
      kind.setAttribute('aria-pressed', String(name === table))
      kinds.append(kind)
    }

    const filters = node('div')
    filters.className = 'news-filters'
    const from = stats.TABLES[table]?.from
    const all = (logs ? deep : data)?.[from] ?? []
    const today = table === 'Measurements' // These do not belong to a season.
    if (!today) {
      const levels = data.seasons.find((s) => s.season === picked.season)?.levels ?? []
      filters.append(
        choice('Season', 'season', data.seasons.map((s) => [s.season, s.season]), picked.season,
          (value) => ({ season: Number(value), level: 0 })),
        choice('Games', 'level', stats.LEVELS.map((name, i) => [name, i]).filter(([, i]) => !i || levels[i]), picked.level,
          (value) => ({ level: Number(value) })))
    }
    if (!['Clubs', 'League'].includes(table))
      filters.append(choice('Club', 'club', [['All clubs', null], ...view.clubs.map((c) => [c.name, c.id])], picked.club,
        (value) => ({ club: value === '' ? null : Number(value) })))
    const places = stats.positionsIn(all)
    const position = places.includes(picked.position) ? picked.position : null
    if (places.length > 1)
      filters.append(choice('Position', 'position', [['All', null], ...places.map((p) => [p, p])], position,
        (value) => ({ position: value || null })))
    const ranked = from === 'batting' || from === 'pitching'
    if (ranked)
      filters.append(choice('Players', 'everyone', [['Qualified', false], ['Everyone', true]], picked.everyone,
        (value) => ({ everyone: value === 'true' })))
    content.append(kinds, filters)
    if (ahead) content.append(caption('Through day ' + data.day + '. The new days show when the run stops.'))

    const notes = {
      Leaders: 'A rate needs 3.1 plate appearances or one inning pitched for each game of the player’s club.',
      Fielding: 'A play is a ball in play that he was the first to field and that became an out. A season with games from before the game recorded putouts, assists and errors shows no figure for them.',
      'Pitch movement': 'Movement is what the spin adds: inches from where the same pitch would arrive with no spin.',
      Measurements: 'What a stopwatch, a radar gun and a scale show today, for every player in the league.',
      Clubs: 'Park is the scoring in the club’s own park, where an average park is 100. Luck is large in one season, so the number stays near 100 until there are more games.',
      League: 'Recent MLB seasons are there to compare with, where there is a figure.',
    }
    const note = ranked ? 'Qualified: 3.1 plate appearances or one inning pitched for each game of his club.' : notes[table]
    if (note) content.append(caption(note))
    const rows = stats.pickRows(all, { club: table === 'Clubs' ? null : picked.club, position, everyone: picked.everyone || !ranked })
    if (!data.games && !today) content.append(emptyNote('No games yet.'))
    else if (logs && !deep) content.append(...closed())
    else if (table === 'Leaders') leaderBoards(data)
    else if (table === 'League') content.append(tableWrap(['The league', 'This league', 'MLB'], stats.overviewRows(data.league)))
    else if (!rows.length) content.append(emptyNote(ranked && !picked.everyone ? 'No one here has enough playing time. Choose Everyone.' : 'No one to show.'))
    else {
      const when = today ? ['today'] : ['s' + picked.season, ...(picked.level ? [stats.LEVELS[picked.level]] : [])]
      const shown = sortableTable({
        ...stats.statTable(table, rows, view.myClub),
        key: 'stats:' + table,
        csvName: [view.name, ...when, table].map(safeFilePart).join('-') + '.csv',
        playerCol: table === 'Clubs' ? null : 0,
      })
      shown.className = 'stat-table'
      content.append(shown)
    }
    if (picked.focus) content.querySelector('[data-control="' + picked.focus + '"]')?.focus()
    picked.focus = null
  }

  function leaderBoards(data) {
    const grid = node('div')
    grid.className = 'leader-boards'
    for (const { title, places } of stats.leaderBoards(data, { club: picked.club })) {
      if (!places.length) continue
      const board = node('section')
      const list = table(['', '', '', ''], places.map(({ place, row, value }) => ({
        mine: view.myClub != null && row.clubs.includes(view.myClub),
        values: [place + '.', button(row.name, () => showPlayer({ id: row.id, name: row.name })), row.club, value],
      })), [0, 1, 2])
      list.tHead.remove()
      board.append(node('h2', title), list)
      grid.append(board)
    }
    content.append(grid.children.length ? grid : emptyNote('No one to show.'))
  }

  function editLineups() {
    const players = new Map([...view.lineup.vsRight, ...view.lineup.bench].map((p) => [p.id, p]))
    const actions = node('div')
    actions.className = 'hub-actions hub-save'
    const save = button('Save lineups', () => {
      if (unsaved()) return load('lineup', { ...saved(), ...draft }, 'Lineups')
      draft = null
      show('Lineups')
    })
    save.className = 'primary'
    actions.append(save, button('Cancel', () => { if (mayLeave()) show('Lineups') }))
    const grid = node('div')
    grid.className = 'hub-grid'
    content.append(
      node('h2', 'Edit ' + club.name + ' lineups'),
      caption('Pick who plays each position. A bench player takes the batting place of the man he replaces. In brackets: his usual position, and the side he bats from (L, R or S for both).'),
      actions, grid,
    )

    // Redraw after each change, and keep the keyboard on the control that made it.
    function change(next, focus) {
      draft = next
      draw()
      grid.querySelector('[data-control="' + focus + '"]:not(:disabled)')?.focus()
    }

    function draw() {
      const defense = node('div')
      defense.append(node('h2', 'Positions'))
      POSITIONS.forEach((position, index) => {
        const select = node('select')
        select.dataset.control = position
        select.setAttribute('aria-label', position)
        for (const p of players.values()) {
          const at = draft.defense.indexOf(p.id)
          const text = p.name + ' (' + p.usual + ', ' + p.bats + ')' +
            (at < 0 ? ' · bench' : at === index ? '' : ' · now ' + POSITIONS[at])
          select.add(new Option(text, p.id, false, at === index))
        }
        select.onchange = () => change(placePlayer(draft, index, Number(select.value)), position)
        const pair = node('label')
        pair.append(node('b', position))
        pair.className = 'lineup-place'
        pair.append(select)
        defense.append(pair)
      })
      grid.replaceChildren(defense)
      for (const [hand, title] of [['vsRight', 'Order vs right-handers'], ['vsLeft', 'Order vs left-handers']]) {
        const column = node('div')
        const list = node('ol')
        list.className = 'lineup-order'
        draft[hand].forEach((id, index) => {
          const p = players.get(id)
          const row = node('li')
          row.append(node('div', (index + 1) + '. ' + p.name + ' · ' +
            POSITIONS[draft.defense.indexOf(id)] + ' · ' + p.bats))
          for (const [step, arrow, word] of [[-1, '▲', 'up'], [1, '▼', 'down']]) {
            const move = button(arrow, () => change(moveBatter(draft, hand, index, step), hand + id + word))
            move.dataset.control = hand + id + word
            move.setAttribute('aria-label', 'Move ' + p.name + ' ' + word + ' ' + title.replace('Order ', ''))
            move.disabled = index + step < 0 || index + step >= draft[hand].length
            row.append(move)
          }
          list.append(row)
        })
        column.append(node('h2', title), list)
        grid.append(column)
      }
    }
    draw()
  }

  // Lineups, rotation and bullpen roles go back to the computer's choice together.
  function automatic() {
    return button('Use automatic choices', () => {
      if (confirm('Let the computer set your lineups, rotation and bullpen roles again? This replaces the ones you saved.'))
        load('automatic', saved(), screen, { done: 'The computer set your lineups, rotation and bullpen roles.' })
    })
  }

  const pitcherName = (p) => p.name + ' (' + p.usual + ', ' + p.throws + ')'
  const conditionOf = (p) => p.condition + (p.yesterday ? ' · ' + p.yesterday + ' pitches yesterday' : '')

  function pitchingStaff() {
    openCard()
    const { rotation, bullpen } = view.pitching
    const starts = nextStarter(view.pitching, rotation.map((p) => p.id))
    if (!view.complete) {
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(button('Edit pitching staff', () => {
        draft = pitchingDraft(view.pitching)
        show('Pitching')
      }), automatic())
      content.append(actions)
    }
    content.append(node('h2', club.code + ' rotation'),
      tableWrap(['Starter', 'Throws', 'Condition', ...PITCHER_STATS], rotation.map((p, i) => ({
        ...pitcherRow([nameButton(p, (i + 1) + '. ' + p.name), p.throws, conditionOf(p)], p.season),
        mine: !view.complete && p.id === starts,
      })), [0, 1, 2]))
    if (!view.complete)
      content.append(caption(rotation.find((p) => p.id === starts).name + ' starts your next game. A starter who pitched in the last three days is skipped.'))
    content.append(node('h2', 'Bullpen'),
      tableWrap(['Reliever', 'Role', 'Throws', 'Condition', ...PITCHER_STATS], ['Closer', ...PEN_ROLES].flatMap((role) =>
        bullpen.filter((p) => p.role === role).map((p) => pitcherRow([nameButton(p), role, p.throws, conditionOf(p)], p.season))), [0, 1, 2, 3]))
  }

  function editPitching() {
    const players = new Map([...view.pitching.rotation, ...view.pitching.bullpen].map((p) => [p.id, p]))
    const actions = node('div')
    actions.className = 'hub-actions hub-save'
    const save = button('Save pitching staff', () => {
      if (unsaved()) return load('pitching', { ...saved(), ...draft }, 'Pitching')
      draft = null
      show('Pitching')
    })
    save.className = 'primary'
    actions.append(save, button('Cancel', () => { if (mayLeave()) show('Pitching') }))
    const grid = node('div')
    grid.className = 'hub-grid'
    content.append(
      node('h2', 'Edit ' + club.name + ' pitching staff'),
      caption('Pick the five starters in order and the closer. When you pick a man, he and the man he replaces trade jobs. In brackets: his usual job and his throwing hand.'),
      actions, grid,
    )

    // Redraw after each change, and keep the keyboard on the control that made it.
    function change(next, focus) {
      draft = next
      draw()
      grid.querySelector('[data-control="' + focus + '"]')?.focus()
    }

    function place(column, label, control, select) {
      select.dataset.control = control
      select.setAttribute('aria-label', label)
      const pair = node('label')
      pair.className = 'lineup-place pitching-place'
      pair.append(node('b', label), select)
      column.append(pair)
    }

    function draw() {
      const jobs = new Map([...draft.rotation.map((id, i) => [id, 'starter ' + (i + 1)]),
        ...draft.bullpen.map(([id, role]) => [id, role.toLowerCase()])])
      const pick = (id, control) => {
        const select = node('select')
        for (const p of players.values())
          select.add(new Option(pitcherName(p) + (p.id === id ? '' : ' · ' + jobs.get(p.id)), p.id, false, p.id === id))
        select.onchange = () => change(swapPitchers(draft, id, Number(select.value)), control)
        return select
      }
      const starters = node('div'), relievers = node('div')
      starters.append(node('h2', 'Rotation'))
      draft.rotation.forEach((id, i) => place(starters, 'Starter ' + (i + 1), 'starter' + i, pick(id, 'starter' + i)))
      starters.append(caption(players.get(nextStarter(view.pitching, draft.rotation)).name + ' starts your next game.'))
      relievers.append(node('h2', 'Bullpen'))
      const closer = draft.bullpen.find(([, role]) => role === 'Closer')[0]
      place(relievers, 'Closer', 'closer', pick(closer, 'closer'))
      for (const [id, role] of draft.bullpen.filter(([, role]) => role !== 'Closer')) {
        const select = node('select')
        for (const name of PEN_ROLES) select.add(new Option(name, name, false, name === role))
        select.onchange = () => change(setPenRole(draft, id, select.value), 'role' + id)
        place(relievers, pitcherName(players.get(id)), 'role' + id, select)
      }
      relievers.append(caption('Closer: the last inning of a close game that you lead. Setup: close games from the seventh inning. Middle: other innings from the sixth. Long: several innings when a starter leaves early. If nobody with the right role is rested, another man pitches.'))
      grid.replaceChildren(starters, relievers)
    }
    draw()
  }

  function roster() {
    openCard()
    const { active, farm } = view.roster
    const toolbar = node('div')
    toolbar.className = 'hub-actions roster-filter'
    const filter = field(toolbar, 'Show players', node('select'))
    filter.add(new Option('All groups', ''))
    content.append(toolbar)
    let moveForm
    const jobs = new Map([
      ...view.lineup.bench.map((p) => [p.id, 'Bench']), ...view.lineup.vsRight.map((p) => [p.id, p.position]),
      ...view.pitching.rotation.map((p, i) => [p.id, 'Starter ' + (i + 1)]), ...view.pitching.bullpen.map((p) => [p.id, p.role]),
    ])
    const about = (p) => p.name + ' (' + p.usual + ', ' + p.age + ')'
    if (!view.complete) {
      const form = node('form')
      const choose = (label, players, note) => {
        const select = field(form, label, node('select'))
        select.add(new Option('Choose a player', ''))
        for (const p of players) select.add(new Option(about(p) + note(p), p.id))
        return () => players.find((p) => p.id === Number(select.value))
      }
      form.append(node('h2', 'Call up a player'))
      const up = choose('Call up from the farm', farm, (p) => p.back ? ' · from day ' + p.back : '')
      const down = choose('Send down to the farm', active, (p) => ' · ' + jobs.get(p.id))
      const note = caption('')
      note.setAttribute('role', 'status')
      form.append(note)
      submit(form, 'Make the move', () => {
        const [a, b] = [up(), down()]
        load('move', { ...saved(), up: a.id, down: b.id }, 'Roster',
          { done: a.name + ' is on the active roster. ' + b.name + ' is on the farm.' })
      })
      const move = form.querySelector('button')
      form.onchange = () => {
        const [a, b] = [up(), down()]
        const problem = moveProblem(view.roster, a, b)
        move.disabled = Boolean(problem)
        note.textContent = problem || (a.pitcher === b.pitcher
          ? a.name + ' takes the job of ' + b.name + ' (' + jobs.get(b.id) + ').'
          : 'Look at your lineups and pitching staff after this move. The computer fills a place that is left open.') +
          ' ' + b.name + ' must stay on the farm until day ' + (view.day + 11) + '.' +
          (a.rookie ? ' The first contract of ' + a.name + ' starts with the first big-league game day.' : '')
      }
      form.onchange()
      moveForm = form
      moveForm.className = 'club-move'
      toolbar.append(button('Call up a player', () => {
        moveForm.scrollIntoView({ block: 'nearest' })
        moveForm.querySelector('select').focus()
      }))
    }
    const groups = [
      ['Active hitters', active, false], ['Active pitchers', active, true],
      ['Farm hitters', farm, false], ['Farm pitchers', farm, true],
    ]
    for (const [title, all, pitcher] of groups) {
      const players = all.filter((p) => p.pitcher === pitcher)
      const job = (p) => all === active ? jobs.get(p.id) : p.back ? 'Back from day ' + p.back : 'Ready'
      const stats = pitcher ? PITCHER_STATS : HITTER_STATS
      const grades = (p) => [p.overall, p.potential]
      const shown = sortableTable({
        key: 'roster:' + title,
        headers: ['Player', 'Pos', 'Age', all === active ? 'Job' : 'Call-up', 'Overall', 'Potential', ...stats],
        rows: players.map((p) => {
          const row = (pitcher ? pitcherRow : hitterRow)([p.name, p.usual, p.age, job(p), ...grades(p).map(scouting.grade)], p.season)
          grades(p).forEach((range, i) => { row.sortValues[4 + i] = range?.[0] ?? null })
          return { ...row, playerKey: { id: p.id, name: p.name } }
        }),
        playerCol: 0,
        leftCols: [0, 1, 3],
        defaultDirs: ['asc', 'asc', 'asc', 'asc', 'desc', 'desc', ...stats.map((name) => name === 'ERA' ? 'asc' : 'desc')],
        csvName: safeFilePart(view.name) + '-s' + view.season + '-' + safeFilePart(title) + '.csv',
      })
      filter.add(new Option(title, title, false, title === rosterGroup))
      const group = node('section')
      group.dataset.roster = title
      group.hidden = !!rosterGroup && rosterGroup !== title
      group.append(node('h2', title + ' (' + players.length + ')'), shown)
      content.append(group)
    }
    filter.onchange = () => {
      rosterGroup = filter.value
      for (const group of content.querySelectorAll('[data-roster]')) {
        group.hidden = !!rosterGroup && rosterGroup !== group.dataset.roster
      }
    }
    content.append(caption('The statistics are this season’s, at the level where the player is now. Overall and Potential are your scouts’ grades: 50 is an average big leaguer, and the range is where the truth is. Press a name for the whole report.'))
    if (moveForm) content.append(moveForm)
  }

  function safeFilePart(value) {
    return String(value ?? 'league').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'league'
  }

  // Open a page of the history or of the newspapers. `surprise` goes on to one of its front pages.
  async function openPast(key, { surprise = false, back = false, words } = {}) {
    const player = /^card(\d+)$/.exec(key)
    if (player) return showPlayer({ id: Number(player[1]), name: words })
    openPlayer = null
    if (key === 'since') {
      past = { ...past, since: true }
      return show('History')
    }
    if (past.since && past.key === key && !surprise && !past.old) {
      past = { ...past, since: false }
      return show('History')
    }
    let answer = await read('past', { page: key }, 'Opening the history…')
    const paper = surprise && answer && anyPaper(answer)
    if (paper) answer = await read('past', { page: key = paper }, 'Opening the history…')
    if (!answer) return
    const trail = back || !past.key || past.key === key ? past.trail : [...past.trail, past.key].slice(-50)
    past = { key, page: answer, trail }
    if (screen === 'History') show('History')
  }

  function pastScreen() {
    if (!past.key || past.old) {
      content.append(caption('Opening the history…'))
      openPast(past.key ?? 'home')
      return
    }
    const back = past.trail.length && (() => {
      const key = past.trail.at(-1)
      past = { ...past, trail: past.trail.slice(0, -1) }
      openPast(key, { back: true })
    })
    content.append(drawShelves(past.key, openPast, back, past.page, view.past))
    const card = renderPlayerCard()
    if (card) content.append(card)
    content.append(drawPage(past.page, openPast, showPlayer))
    if (past.key === 'home') content.append(keepForm())
  }

  // Keep this history in a file of its own, for other leagues.
  function keepForm() {
    const form = node('form')
    form.append(node('h2', 'Use this history again'),
      node('div', 'Save the hundred years under a name. You can then choose them when you start another league.'))
    const to = field(form, 'Name of the history', node('input'))
    to.maxLength = 40
    to.required = true
    to.value = view.name
    submit(form, 'Save this history', async () => {
      const name = to.value.trim()
      const answer = await read('keep', { to: name }, 'Saving the history…')
      if (!answer) return
      histories = answer.histories
      status.textContent = 'Saved the history as ' + name + '. Choose it under Leagues when you start a season.'
    })
    return form
  }

  function historyForm() {
    const form = node('form')
    form.append(node('h2', 'Give this league a past'),
      node('div', 'A hundred years of champions, feuds, curses, newspapers and interviews. The players, the results and the records of your league do not change.'))
    const select = historyChoice(form)
    submit(form, 'Make the history', () => load('history', { ...saved(), ...chosen(select) }, 'History'))
    return form
  }

  function historyScreen() {
    if ((view.past || past.key) && !past.since && !ahead) return pastScreen()
    if (!ahead) content.append(drawShelves('since', openPast, null, null, view.past))
    const history = view.history ?? {}
    const prefix = safeFilePart(view.name) + '-s' + view.season
    const card = renderPlayerCard()
    if (card) content.append(card)
    if (!view.past && !ahead) content.append(historyForm())

    content.append(node('h2', 'Transactions · Season ' + view.season))
    const txRaw = view.transactions ?? []
    const txRows = transactionRows(view).map((row, i) => ({
      ...row,
      sortValues: [txRaw[i]?.day ?? null, row.values[1], row.values[2], row.values[3]],
    }))
    if (txRows.length) {
      content.append(sortableTable({
        key: 'history:transactions',
        headers: ['When', 'Clubs', 'Terms', 'Roster moves'],
        rows: txRows,
        leftCols: [0, 1, 2, 3],
        defaultDirs: ['desc', 'asc', 'asc', 'asc'],
        csvName: prefix + '-transactions.csv',
      }))
    } else content.append(emptyNote('No trades yet this season.'))

    content.append(node('h2', 'Call-ups · Season ' + view.season))
    const callUps = callUpRows(view).map((row, i) => ({
      ...row,
      sortValues: [view.callUps[i].day, ...row.values.slice(1)],
    }))
    if (callUps.length) {
      content.append(sortableTable({
        key: 'history:call-ups',
        headers: ['When', 'Club', 'Called up', 'Sent down'],
        rows: callUps,
        leftCols: [0, 1, 2, 3],
        defaultDirs: ['desc', 'asc', 'asc', 'asc'],
        csvName: prefix + '-call-ups.csv',
      }))
    } else content.append(emptyNote('No call-ups yet this season.'))

    content.append(node('h2', 'Signings and releases · Season ' + view.season))
    const contractMoves = contractMoveRows(view).map((row, i) => ({
      ...row,
      sortValues: [view.contractMoves[i].day, ...row.values.slice(1)],
    }))
    if (contractMoves.length) {
      // A winter has several hundred moves, so his own club comes first.
      const whose = field(content, 'Clubs', node('select'))
      if (view.myClub != null) whose.append(new Option('My club', 'mine'))
      whose.append(new Option('All clubs', 'all'))
      const shown = node('div')
      const draw = () => {
        const rows = contractMoves.filter((row) => whose.value === 'all' || row.mine)
        shown.replaceChildren(rows.length ? sortableTable({
          key: 'history:contract-moves',
          headers: ['When', 'Club', 'Move', 'Player', 'Terms'],
          rows,
          leftCols: [0, 1, 2, 3, 4],
          defaultDirs: ['desc', 'asc', 'asc', 'asc', 'asc'],
          csvName: prefix + '-signings.csv',
        }) : emptyNote('No signings or releases by your club yet this season.'))
      }
      whose.onchange = draw
      draw()
      content.append(shown)
    } else content.append(emptyNote('No signings or releases yet this season.'))

    content.append(node('h2', 'Champions'))
    const champRaw = history.champions ?? []
    const champRows = championRows(champRaw, view.myClub).map((row, i) => ({
      ...row,
      sortValues: [champRaw[i]?.season ?? null, row.values[1], champRaw[i]?.w ?? null, champRaw[i]?.games ?? null],
    }))
    if (champRows.length) {
      content.append(sortableTable({
        key: 'history:champions',
        headers: ['Season', 'Champion', 'Record', 'League games'],
        rows: champRows,
        leftCols: [0, 1],
        defaultDirs: ['desc', 'asc', 'desc', 'desc'],
        csvName: prefix + '-champions.csv',
      }))
    } else content.append(emptyNote('No completed seasons yet. Champions appear once a season finishes.'))

    content.append(node('h2', 'Awards'))
    const awardsRaw = history.awards ?? []
    const awards = awardRows(awardsRaw, view.myClub).map((row, i) => ({
      ...row,
      sortValues: [awardsRaw[i]?.season ?? null, row.values[1], row.values[2], row.values[3], row.values[4], awardsRaw[i]?.score ?? null],
      exportValues: [...row.values.slice(0, 5), awardsRaw[i]?.score ?? ''],
      playerKey: { id: awardsRaw[i]?.playerId ?? null, name: awardsRaw[i]?.player ?? null },
    }))
    if (awards.length) {
      content.append(
        caption('Runs above a replacement player: the WAR of the Stats screen, counted in runs. For Gold Gloves, range runs.'),
        sortableTable({
          key: 'history:awards',
          headers: ['Season', 'League', 'Award', 'Player', 'Club', 'Runs'],
          rows: awards,
          leftCols: [1, 2, 3, 4],
          defaultDirs: ['desc', 'asc', 'asc', 'asc', 'asc', 'desc'],
          csvName: prefix + '-awards.csv',
          playerCol: 3,
        }),
      )
    } else content.append(emptyNote('No awards yet. Season awards are decided each offseason.'))

    content.append(node('h2', 'Records'))
    const recordsRaw = history.records ?? []
    const records = recordRows(recordsRaw).map((row, i) => ({
      ...row,
      sortValues: [row.values[0], row.values[1], row.values[2], recordsRaw[i]?.season ?? null, recordsRaw[i]?.value ?? null],
      exportValues: [...row.values.slice(0, 4), recordsRaw[i]?.value ?? ''],
      playerKey: recordsRaw[i]?.player ?? null,
    }))
    if (records.length) {
      content.append(sortableTable({
        key: 'history:records',
        headers: ['Record', 'Scope', 'Player', 'Season', 'Value'],
        rows: records,
        leftCols: [0, 1, 2],
        defaultDirs: ['asc', 'asc', 'asc', 'desc', 'desc'],
        csvName: prefix + '-records.csv',
        playerCol: 2,
      }))
    } else content.append(emptyNote('No season or career records yet. Records appear after the first offseason.'))

    const leadersRaw = history.leaders ?? []
    const leaders = leaderRows(leadersRaw).map((row, i) => ({
      ...row,
      sortValues: [row.values[0], row.values[1], row.values[2], leadersRaw[i]?.value ?? null],
      exportValues: [...row.values.slice(0, 3), leadersRaw[i]?.value ?? ''],
      playerKey: { id: leadersRaw[i]?.playerId ?? null, name: leadersRaw[i]?.player ?? null },
    }))
    if (leaders.length) {
      content.append(
        node('h2', 'Current leaders · Season ' + view.season),
        sortableTable({
          key: 'history:leaders',
          headers: ['Statistic', 'Player', 'Club', 'Value'],
          rows: leaders,
          leftCols: [0, 1, 2],
          defaultDirs: ['asc', 'asc', 'asc', 'desc'],
          csvName: prefix + '-leaders.csv',
          playerCol: 1,
        }),
      )
    }

    content.append(node('h2', 'Hall of Fame'))
    if (history.hallBar != null) {
      content.append(caption('Bar: ' + formatStatValue(history.hallBar, 1) + ' career runs above a replacement player.'))
    }
    const hallRaw = history.hallOfFame ?? []
    const hall = hallRows(hallRaw, view.myClub).map((row, i) => ({
      ...row,
      sortValues: [row.values[0], row.values[1], hallRaw[i]?.inducted ?? null, hallRaw[i]?.seasons ?? null, row.values[4], hallRaw[i]?.score ?? null],
      exportValues: [...row.values.slice(0, 5), hallRaw[i]?.score ?? ''],
      playerKey: { id: hallRaw[i]?.playerId ?? null, name: hallRaw[i]?.player ?? null },
    }))
    if (hall.length) {
      content.append(sortableTable({
        key: 'history:hall',
        headers: ['Player', 'Pos', 'Inducted', 'Seasons', 'Club', 'Score'],
        rows: hall,
        leftCols: [0, 1, 4],
        defaultDirs: ['asc', 'asc', 'desc', 'desc', 'asc', 'desc'],
        csvName: prefix + '-hall-of-fame.csv',
        playerCol: 0,
      }))
    } else content.append(emptyNote('No Hall of Fame inductees yet.'))
  }

  // Draw the screen again at the same place, with the keyboard on one control.
  function again(name, focus, keepStatus) {
    const scroll = content.scrollTop
    show(name, keepStatus)
    content.scrollTop = scroll
    if (focus) content.querySelector('[data-control="' + focus + '"]:not(:disabled)')?.focus()
  }

  function show(next, keepStatus = false) {
    screen = next
    // An older box score lasts until another screen opens. Its tab goes with it.
    if (screen !== 'Box score') sheet = null
    if (!keepStatus && !ahead) status.textContent = ''
    // While days play, these screens can start something that has to wait.
    content.inert = pending && !(ahead && ['Standings', 'Schedule', 'Stats', 'News', 'History', 'Box score'].includes(screen))
    content.replaceChildren()
    tabs.replaceChildren()
    content.scrollTop = 0
    content.dataset.screen = screen
    el('hub-title').textContent = screen
    el('hub-season').textContent = screen === 'Leagues' ? '3D Baseball'
      : [view.name, 'Season ' + view.season, view.day ? 'Day ' + view.day : 'Opening day', club?.code].filter(Boolean).join(' · ')
    menu.hidden = !view
    if (view) {
      for (const [group, screens] of leagueSections(view.box || sheet)) {
        const section = node('div')
        section.setAttribute('role', 'group')
        section.setAttribute('aria-label', group)
        section.append(node('strong', group))
        for (const title of screens) {
          const unread = title === 'News' && title !== screen ? (view.news ?? []).filter((item) => isNew(item, view)).length : 0
          const tab = button(title + (unread ? ' (' + unread + ' new)' : ''), async () => {
            if (title !== screen && !mayLeave()) return
            if (menu.getAttribute('aria-expanded') === 'true') menuOpen(false)
            if (title === 'Leagues') await load('list', {}, title)
            else show(title)
            if (!menu.offsetWidth) tabs.querySelector('[aria-current]')?.focus()
          })
          tab.disabled = title === 'Leagues' && Boolean(ahead)
          if (title === screen) tab.setAttribute('aria-current', 'page')
          section.append(tab)
        }
        tabs.append(section)
      }
      tabs.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    if (screen === 'Leagues') return library()
    if (screen === 'Hub') return summary()
    if (screen === 'My club') return myClub()
    if (screen === 'Box score') return boxScore()
    if (screen === 'News') return newsScreen()
    if (screen === 'History') return historyScreen()
    if (screen === 'Schedule') return schedule()
    if (screen === 'Stats') return statsScreen()
    if (screen === 'Standings') {
      const prefix = safeFilePart(view.name) + '-s' + view.season
      for (const [division, clubs] of divisions(view)) {
        const group = node('section')
        group.className = 'standings-group'
        group.append(
          node('h2', division),
          sortableTable({
            key: 'standings:' + division,
            headers: ['Club', 'W', 'L', 'Win%', 'Runs', 'Allowed', 'Diff'],
            rows: standingsRows(clubs, view.myClub),
            leftCols: [0],
            defaultDirs: ['asc', 'desc', 'asc', 'desc', 'desc', 'asc', 'desc'],
            csvName: prefix + '-' + safeFilePart(division) + '.csv',
          }),
        )
        content.append(group)
      }
      return
    }
    if (!club) return content.append(button('Choose My club', () => show('My club')))
    if (screen === 'Pitching') return draft ? editPitching() : pitchingStaff()
    if (screen === 'Roster') return roster()
    if (screen === 'Front office') return front.draw()
    if (screen === 'Scouting') return scoutingScreen()
    if (draft) return editLineups()
    openCard()
    if (!view.complete) {
      const actions = node('div')
      actions.className = 'hub-actions'
      actions.append(button('Edit lineups', () => {
        draft = lineupDraft(view.lineup)
        show('Lineups')
      }), automatic())
      content.append(actions)
    }
    for (const [key, opponent] of [['vsRight', 'right-handers'], ['vsLeft', 'left-handers']]) {
      const wrap = node('div')
      wrap.className = 'hub-table-wrap'
      const tbl = node('table')
      const head = tbl.createTHead().insertRow()
      ;['Batter', 'Position', 'Bats'].forEach((label, col) => {
        const th = node('th', label)
        if (col < 2) th.className = 'left'
        head.append(th)
      })
      const body = tbl.createTBody()
      view.lineup[key].forEach((p, i) => {
        const tr = body.insertRow()
        const nameCell = tr.insertCell()
        nameCell.className = 'left'
        nameCell.append(button((i + 1) + '. ' + p.name, () => showPlayer({ id: p.id, name: p.name })))
        const posCell = tr.insertCell()
        posCell.className = 'left'
        posCell.textContent = p.position
        tr.insertCell().textContent = p.bats
      })
      wrap.append(tbl)
      content.append(node('h2', club.code + ' vs ' + opponent), wrap)
    }
    const bench = view.lineup.bench.map((p) => ({ values: [nameButton(p), p.usual, p.bats] }))
    if (bench.length) content.append(node('h2', 'Bench'), tableWrap(['Batter', 'Usual position', 'Bats'], bench, [0, 1]))
  }

  return () => pending
}
