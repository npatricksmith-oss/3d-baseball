// The Front office screen (#292): contracts and cap room, the other general managers, trades,
// signing a free agent during the season, and your own choices in the off-season. The simulator
// makes every decision of the other clubs and has the last word on every rule. Money arrives in
// units of $10,000.
import { grade, ordinal } from './scouting.js'

const DASH = '—'
export const SIDE = 3 // The most that one club may give in a trade: players and picks.

export const STYLES = {
  Balanced: 'Has no strong taste.',
  'Big spender': 'Uses the whole cap and offers free agents more than they ask.',
  Cheapskate: 'Keeps the payroll under 80% of the cap and never offers more than the ask.',
  'Youth builder': 'Wants young players who will get better.',
  'Veteran builder': 'Wants players who help now, and pays less for players under 25.',
  'Pitching first': 'Pays more for pitchers.',
  'Speed first': 'Pays more for fast hitters.',
  'Power first': 'Pays more for hitters with a fast bat.',
}
// The managers, who run the games (#198).
export const MANAGERS = {
  Balanced: 'Does what most managers do.',
  'Quick hook': 'Takes his starter out early and gives the bullpen more work.',
  'Trusts his starters': 'Leaves his starter in longer, also when he gives up runs.',
  'Uses his bench': 'Sends up many more pinch hitters late in a close game.',
  'Bold on the bases': 'His runners take more chances, on hits and on steals. Calls the hit and run now and then.',
  'By the numbers': 'Goes to the bullpen before his starter tires. Never walks a batter on purpose.',
  'Old school': 'Leaves his starter and his regulars in, walks dangerous hitters and brings the infield in early. Calls the hit and run now and then.',
}
// How well a club teaches its young players, from best to worst (#966).
export const TEACHING = { 2: 'Improve fastest', 1: 'Improve faster', 0: 'Average', [-1]: 'Improve slower', [-2]: 'Improve slowest' }
export const MODES = { Contender: 'Wants to win now', Balanced: 'Now and later alike', Rebuilder: 'Builds for later' }

// "$12.3M", or "$0.25M" for half of an uneven salary.
export function money(units) {
  return (units < 0 ? '−$' : '$') + (Math.abs(units) / 100).toFixed(units % 10 ? 2 : 1) + 'M'
}

export function seasons(count) {
  return count + (count === 1 ? ' season' : ' seasons')
}

// How long a player's contract still runs.
export function term(player) {
  return player.last == null ? 'Renews until his debut' : 'Through season ' + player.last
}

const text = (value) => [value, value, value]
const cash = (value) => value == null ? [DASH, null, ''] : [money(value), value, value / 100]
const range = (value) => [grade(value), value?.[0] ?? null, value ? grade(value) : '']

// Rows for the Hub's sortable table. Each column: heading, how to make the cell (what it shows,
// what it sorts by, what the CSV file holds), and if it is text.
export function playerTable(columns, players) {
  return {
    headers: columns.map(([label]) => label),
    leftCols: columns.flatMap(([, , isText], i) => isText ? [i] : []),
    defaultDirs: columns.map(([, , isText]) => isText ? 'asc' : 'desc'),
    rows: players.map((player) => {
      const cells = columns.map(([, cell]) => cell(player))
      return {
        values: cells.map((c) => c[0]), sortValues: cells.map((c) => c[1]), exportValues: cells.map((c) => c[2]),
        playerKey: player.new ? null : { id: player.id, name: player.name },
      }
    }),
  }
}

export const WHO = [
  ['Player', (p) => text(p.name), true], ['Pos', (p) => text(p.position), true], ['Age', (p) => text(p.age)],
  ['Overall', (p) => range(p.overall)], ['Potential', (p) => range(p.potential)],
]
const TITLES = {
  Released: 'What the club still pays players that it released', Overall: 'All skills together, from 20 to 80, as your scouts see them',
  Potential: 'What he can grow into, as your scouts see it', Advice: 'Whom your front office would release',
  'If released': 'What stays on your cap in each season of his contract', Asks: 'The least salary that he signs for, each season',
}
const CONTRACT = [
  ['Salary', (p) => cash(p.salary)],
  ['Contract', (p) => [term(p) + (p.rookie ? ' · rookie deal' : ''), p.last, term(p)], true],
]

export function contractTable(players, extra = []) {
  return { ...playerTable([...WHO, ...CONTRACT, ...extra], players), start: WHO.length }
}

// Leagues from before 2026-12-28 have clubs that all teach alike.
const teaching = (market) => market.clubs.some((c) => c.teaching)

export function clubTable(market, clubs, myClub) {
  const table = playerTable([
    ['Club', (c) => text(c.name), true], ['General manager', (c) => text(c.style), true], ['Plan', (c) => text(MODES[c.mode] ?? c.mode), true],
    ...teaching(market) ? [['Young players', (c) => [TEACHING[c.teaching], c.teaching, TEACHING[c.teaching]], true]] : [],
    ['Payroll', (c) => cash(c.payroll[0])], ['Released', (c) => cash(c.dead[0])],
    ['Cap room', (c) => cash(market.cap - c.payroll[0])], ['Room season ' + (market.season + 1), (c) => cash(market.cap - c.payroll[1])],
  ], market.clubs.map((c) => ({ ...c, name: clubs.get(c.id).name })))
  table.rows.forEach((row, i) => { row.mine = market.clubs[i].id === myClub })
  return { ...table, start: table.headers.length - 2 }
}

const winShare = (m) => m.w + m.l ? m.w / (m.w + m.l) : null
const SKIPPER = [
  ['Manager', (m) => text(m.name), true], ['Style', (m) => text(m.style), true], ['Age', (m) => text(m.age)],
  ['Record', (m) => [m.w + '\u2013' + m.l, winShare(m), m.w + '-' + m.l]],
]
const DOES = ['What he does', (m) => text(MANAGERS[m.style] ?? ''), true]

export function managerTable(market, clubs, myClub) {
  const table = playerTable([
    ['Club', (c) => text(c.club), true], ...SKIPPER, ['With the club since', (c) => ['Season ' + c.since, c.since, c.since]], DOES,
  ], market.clubs.map((c) => ({ ...c.skipper, club: clubs.get(c.id).name })))
  table.rows.forEach((row, i) => { row.mine = market.clubs[i].id === myClub })
  return { ...table, start: 4 }
}

// The managers who have no club.
export function freeManagerTable(men, extra = []) {
  return { ...playerTable([...SKIPPER, ['Last season', (m) => text(m.since)], ...extra, DOES], men), start: 3 }
}

// What a club may still spend, season by season.
export function capRows(first, cap, { payroll, dead }) {
  return payroll.map((paid, i) => ({ values: ['Season ' + (first + i), money(paid - dead[i]), money(dead[i]), money(cap - paid)] }))
}

// A player, or a pick of the next draft with its turn in the round.
export function describe(player) {
  if (player.turn) return player.name + ' · ' + (player.known ? '' : 'about ') + ordinal(player.turn)
  return [player.name, player.position, player.age, grade(player.overall?.slice(0, 1)), money(player.salary),
    player.last == null ? 'not debuted' : 'to season ' + player.last].join(' · ')
}

// ---- Trades ----

// Put a player or a pick on one side of the deal, or take it off.
export function toggle(side, id) {
  if (side.includes(id)) return side.filter((other) => other !== id)
  return side.length < SIDE ? [...side, id] : side
}

// What the other general manager said, in sentences.
export function verdict({ answer, reason, add }, giving) {
  if (answer === 'yes') return ['Yes. We have a deal.']
  const first = answer === 'close' ? 'Close. ' : 'No. '
  const more = add ? 'They would say yes if you add ' + add.name + '.'
    : giving >= SIDE ? 'You give three already, so you cannot add one.'
    : 'Nothing more from your club would make this a yes.'
  return [first + reason, more]
}

// What else a trade does to one club.
export function consequences({ cut, signed, payroll }, cap, mine) {
  const names = (players) => players.map((p) => p.name).join(', ')
  const lines = []
  if (cut.length) lines.push((mine ? 'You release ' : 'They release ') + names(cut) + ' to stay at 46 contracts. Half of the contract stays on the cap.')
  if (signed.length) lines.push((mine ? 'You sign ' : 'They sign ') + names(signed) + ' from the free agents to fill the open place.')
  lines.push((mine ? 'Your cap room after the trade: ' : 'Their cap room after the trade: ') + money(cap - payroll[0]) + '.')
  return lines
}

// The men who can go to another club: after the season, not those whose contracts are over.
export function tradable(players, season) {
  return players.filter((p) => p.last == null || p.last >= season)
}

// ---- The off-season ----

export const STEPS = ['Contracts that ended', ...[1, 2, 3, 4, 5].map((n) => 'Free agents, round ' + n), 'Last cuts', 'Your club for next season']

// Money left for each of the next seasons after these contracts, above the least salary that
// every open place keeps. `picks`: { salary, years }.
export function roomLeft({ room, least }, picks) {
  return room.map((most, k) => most - least - picks.reduce((sum, p) => sum + (p.years > k ? p.salary - least : 0), 0))
}

// Why the league would refuse these contracts, or nothing. The simulator checks them again.
export function pickProblem(winter, picks) {
  for (const pick of picks) {
    if (!Number.isInteger(pick.salary) || pick.salary % 10) return 'Write the salary of ' + pick.name + ' in steps of $0.1M.'
    if (pick.salary < pick.ask) return pick.name + ' asks ' + money(pick.ask) + ' a season.'
    if (pick.salary > winter.most) return 'No contract pays more than ' + money(winter.most) + ' a season.'
  }
  const short = roomLeft(winter, picks).findIndex((left, k) => left < 0 && picks.some((p) => p.years > k))
  if (short >= 0) return 'You do not have the cap room for all of these in season ' + (winter.season + short) + '.'
  if (winter.roster.length + picks.length > winter.places) return 'You can hold at most ' + winter.places + ' contracts now.'
  for (const [pitcher, kind] of [[true, 'pitchers'], [false, 'hitters']]) {
    const count = [...winter.roster, ...picks].filter((p) => p.pitcher === pitcher).length
    if (count > winter.maxKind && picks.some((p) => p.pitcher === pitcher)) return 'You can hold at most ' + winter.maxKind + ' ' + kind + '.'
  }
  return ''
}

// The last cuts: how many players must still go, and why the league would refuse these cuts, or
// nothing. The simulator checks them again.
export function cutProblem({ roster, places, maxKind, minKind }, cuts) {
  const stay = roster.filter((p) => !cuts.has(p.id))
  for (const [pitcher, kind] of [[true, 'pitchers'], [false, 'hitters']]) {
    const count = stay.filter((p) => p.pitcher === pitcher).length
    if (count > maxKind) return 'You can hold at most ' + maxKind + ' ' + kind + '. Release ' + (count - maxKind) + ' more.'
    if (count < minKind && roster.some((p) => p.pitcher === pitcher && cuts.has(p.id))) return 'You must keep at least ' + minKind + ' ' + kind + '.'
  }
  return stay.length > places ? 'You can hold at most ' + places + ' contracts. Release ' + (stay.length - places) + ' more.' : ''
}

// How the offers of the rounds so far ended, the last round first.
export function offerRows({ offers, signings }, myClub) {
  const signed = new Map(signings.map((s) => [s.id, s]))
  return offers.toReversed().map((offer) => {
    const got = signed.get(offer.id)
    const terms = got?.salary == null ? '' : ' for ' + money(got.salary) + ' and ' + seasons(got.years)
    const end = !got ? 'Nobody signed him' : got.club === myClub ? 'He signed with you' : got.round === offer.round
      ? 'Signed with ' + got.clubName + terms : 'Signed with ' + got.clubName + ' in round ' + got.round
    return { mine: got?.club === myClub, values: [offer.round, offer.name, money(offer.salary) + ' · ' + seasons(offer.years), end] }
  })
}

// What the status line says when a step has been saved.
export function stepDone({ step, rounds, assistant }, last) {
  const cuts = assistant.cuts ? 'Your club for next season is ready.' : 'The last cuts are next.'
  if (step > rounds) return 'Your club for next season is ready.'
  if (step && !last && step < rounds) return 'Round ' + step + ' is over.'
  if (step) return 'Free agency is over. ' + cuts
  return 'The draft is over. ' + (assistant.signings ? 'Your assistant made the offers to free agents. ' + cuts : 'Free agency starts.')
}

// ---- The screen ----

// `hub` lends the Hub's own pieces: how to draw, how to ask the league and how to save.
export function frontOffice(hub) {
  const { node, button, caption, emptyNote, sortableTable, table } = hub
  let list = null // The part of the screen that is open.
  let market = null
  let winter = null
  let fault = false
  let news = '' // What the last save did, to tell when the new state has been read.
  let club = null // Whose contracts are shown.
  let deal = null // The trade on the table: { club, give, get, answer, offers }.
  let signing = null // The free agent to sign: { player, cut, terms }.
  let picks = new Map() // The choices of this step of the off-season, by player.
  let filter = null

  const el = (tag, className, ...children) => {
    const made = node(tag)
    made.className = className
    made.append(...children)
    return made
  }
  const actions = (...controls) => el('div', 'hub-actions', ...controls)
  const primary = (label, click) => {
    const control = button(label, click)
    control.className = 'primary'
    return control
  }
  const fact = (label, value) => el('div', '', node('small', label), node('b', value))

  function reset() {
    list = market = winter = club = deal = signing = filter = null
    picks = new Map()
    fault = false
  }

  const byId = () => new Map([...market.players, ...market.free, ...market.picks].map((p) => [p.id, p]))
  const own = () => market.players.filter((p) => p.club === hub.view().myClub).sort((a, b) => b.salary - a.salary)

  const redraw = (focus) => hub.redraw(focus)

  function open(name) {
    list = name
    signing = null
    filter = null
    redraw(name)
    hub.content.scrollTop = 0
  }

  function marked(control, name) {
    control.dataset.control = name
    return control
  }

  function choose(label, name, options, value, change) {
    const select = marked(node('select'), name)
    for (const [shown, option] of options) select.add(new Option(shown, option ?? '', false, option === value))
    select.onchange = () => change(select.value)
    const pair = node('label', label)
    pair.append(select)
    return pair
  }

  function draw() {
    const view = hub.view()
    const revision = view.revision
    if (market?.revision !== revision && !hub.busy()) {
      // The league has changed, so the terms that were shown may be old.
      market = signing = null
      if (deal) deal = { ...deal, answer: null, offers: null }
    }
    if (winter?.revision !== revision) {
      winter = null
      picks = new Map()
    }
    const lists = view.complete ? ['Off-season', 'Contracts', 'General managers', 'Managers', 'Trades']
      : ['Contracts', 'General managers', 'Managers', 'Trades', 'Free agents']
    if (!lists.includes(list)) list = lists[0]
    const kinds = el('div', 'news-scopes', ...lists.map((name) => {
      const kind = marked(button(name, () => open(name)), name)
      kind.setAttribute('aria-pressed', String(name === list))
      return kind
    }))
    kinds.setAttribute('role', 'group')
    kinds.setAttribute('aria-label', 'Front office')
    hub.content.append(kinds)
    const question = list === 'Off-season' ? 'winter' : 'market'
    if (!(question === 'winter' ? winter : market)) {
      if (hub.saving()) return // The screen is drawn again after it.
      if (hub.busy()) return hub.content.append(emptyNote('This opens when the run of days stops.'))
      if (fault) return hub.content.append(emptyNote('The front office could not be read.'), button('Try again', () => { fault = false; redraw() }))
      hub.read(question, {}, question === 'winter' ? 'Running the off-season up to your next choice…'
        : 'Reading the contracts… Late in a season the first look takes a while.').then((answer) => {
        if (!answer) fault = true
        else if (question === 'winter') winter = { ...answer, revision }
        else market = { ...answer, revision }
        hub.arrived(!answer)
        if (answer) hub.say(news)
        news = ''
      })
      return
    }
    hub.openCard()
    if (list === 'Contracts') contracts()
    else if (list === 'General managers') generalManagers()
    else if (list === 'Managers') managers()
    else if (list === 'Trades') trades()
    else if (list === 'Free agents') freeAgents()
    else offSeason()
  }

  // Save a decision, and then show what it changed.
  async function commit(action, fields, done) {
    const { revision } = hub.view()
    await hub.load(action, fields)
    if (hub.view().revision !== revision) news = done
    hub.arrived(true)
  }

  function tableOf(key, made, csv) {
    const shown = sortableTable({ ...made, titles: made.headers.map((label) => TITLES[label]), key: 'front:' + key, csvName: csv && hub.file(csv), playerCol: 0 })
    shown.className = 'stat-table'
    return shown
  }

  // ---- Contracts ----

  function contracts() {
    const view = hub.view()
    const id = club ?? view.myClub
    const team = market.clubs.find((c) => c.id === id)
    const bar = el('div', 'news-filters', choose('Club', 'club', view.clubs.map((c) => [c.name, c.id]), id, (value) => {
      club = Number(value)
      redraw('club')
    }))
    const facts = el('div', 'scout-sum', fact('Cap room', money(market.cap - team.payroll[0])), fact('Payroll', money(team.payroll[0])),
      fact('Salary cap', money(market.cap)), fact(id === view.myClub ? 'Your assistant' : 'General manager', team.style))
    const players = market.players.filter((p) => p.club === id)
    const shop = id === view.myClub && market.tradeOpen ? [['Trade', (p) => {
      const control = marked(button('Shop', () => { open('Trades'); shopPlayer(p.id) }), 'shop' + p.id)
      control.setAttribute('aria-label', 'Shop ' + p.name)
      return [control, null, '']
    }, true]] : []
    const byYear = el('div', 'hub-table-wrap', table(['', 'Contracts', 'Released players', 'Cap room'], capRows(market.season, market.cap, team)))
    hub.content.append(bar, facts, caption(STYLES[team.style] ?? ''), tableOf('contracts', contractTable(players, shop), 'contracts-' + view.clubs.find((c) => c.id === id).code),
      node('h2', 'The seasons ahead'), byYear,
      caption('Contracts are guaranteed. A salary counts in full for the club that holds the player. When a club releases a player, half of what he is still owed stays on its cap.'))
  }

  function generalManagers() {
    const view = hub.view()
    const clubs = new Map(view.clubs.map((c) => [c.id, c]))
    const made = clubTable(market, clubs, view.myClub)
    made.rows.forEach((row, i) => {
      const { id } = market.clubs[i]
      row.values[0] = button(clubs.get(id).name, () => {
        club = id
        open('Contracts')
      })
      delete row.playerKey
    })
    const styles = el('ul', 'hub-note', ...Object.entries(STYLES).map(([name, says]) => {
      const item = node('li')
      item.append(node('b', name + ': '), says)
      return item
    }))
    hub.content.append(tableOf('managers', made, 'general-managers'))
    if (teaching(market)) hub.content.append(caption('Young players improve faster at some clubs than at others, and this never changes. Your own club is average.'))
    hub.content.append(node('h2', 'What the styles mean'), styles)
  }

  function managers() {
    const view = hub.view()
    const clubs = new Map(view.clubs.map((c) => [c.id, c]))
    const { manager: mine, skipper } = market.clubs.find((c) => c.id === view.myClub)
    const made = managerTable(market, clubs, view.myClub)
    made.rows.forEach((row) => { delete row.playerKey })
    hub.content.append(
      el('div', 'news-filters', choose('Your manager', 'manager', Object.keys(MANAGERS).map((name) => [name, name]), mine, (style) =>
        commit('manager', { style }, 'Your club has a new manager: ' + style + '.'))),
      caption(skipper.name + ': ' + MANAGERS[mine] + ' He runs your games when you do not, and he is your bench coach when you do. Another style gets you the best free manager of that style, or a new man.'))
    if (market.skippers.length) freeManagers()
    hub.content.append(node('h2', 'All managers'), tableOf('field-managers', made, 'managers'),
      caption('In the winter a club can let its manager go, most often after a bad season. Yours stays until you choose another.'))
  }

  function freeManagers() {
    const free = freeManagerTable(market.skippers, [['Hire', (m) => {
      const control = marked(button('Hire', () => commit('manager', { man: m.id }, 'Your club has a new manager: ' + m.name + '.')), 'hire' + m.id)
      control.setAttribute('aria-label', 'Hire ' + m.name)
      return [control, null, '']
    }, true]])
    free.rows.forEach((row) => { delete row.playerKey })
    hub.content.append(node('h2', 'Managers without a club'), tableOf('free-managers', free, 'free-managers'))
  }

  // ---- Trades ----

  function newDeal(change) {
    deal = { club: hub.view().clubs.find((c) => c.id !== hub.view().myClub).id, give: [], get: [], ...deal, answer: null, ...change }
  }

  async function shopPlayer(id) {
    newDeal({ shop: id, offers: null })
    const answer = await hub.read('shop', { player: id }, 'Calling the other clubs…')
    if (answer) deal.offers = answer.offers
    hub.arrived(!answer, 'shop')
  }

  async function ask() {
    const answer = await hub.read('deal', { deal: [deal.club, deal.give, deal.get] }, 'Asking the other general manager…')
    if (answer) deal.answer = answer
    hub.arrived(!answer, 'ask')
    hub.content.querySelector('.front-answer')?.scrollIntoView({ block: 'center' })
  }

  function side(title, key, players) {
    const box = el('section', '')
    const chosen = deal[key].map((id) => players.find((p) => p.id === id))
    const rows = el('ol', 'lineup-order', ...chosen.map((p) => {
      const off = button('✕', () => { newDeal({ [key]: toggle(deal[key], p.id) }); redraw(key) })
      off.setAttribute('aria-label', 'Take ' + p.name + ' out of the trade')
      return el('li', '', node('div', describe(p)), off)
    }))
    const free = players.filter((p) => !deal[key].includes(p.id))
    const add = choose(title, key, [[chosen.length < SIDE ? 'Add a player or a pick' : 'Three is the most', null], ...free.map((p) => [describe(p), p.id])], null, (value) => {
      newDeal({ [key]: toggle(deal[key], free.find((p) => String(p.id) === value).id) })
      redraw(key)
    })
    add.querySelector('select').disabled = chosen.length >= SIDE
    box.append(add, rows)
    return box
  }

  // The trade that another club offers me.
  function offered(name) {
    const { club: other, get, give, advice, mine, theirs } = market.offer
    const players = byId()
    const line = (ids) => ids.map((id) => describe(players.get(id))).join(', ')
    const reply = (yes) => {
      if (yes && !confirm('Trade ' + give.map((id) => players.get(id).name).join(', ') + ' to ' + name(other) + ' for ' + get.map((id) => players.get(id).name).join(', ') + '?')) return
      commit('answer', { yes }, yes ? 'Trade made with ' + name(other) + '.' : 'You refused the offer of ' + name(other) + '.')
    }
    return el('section', 'front-box front-offer', node('h2', 'The ' + name(other) + ' offer you a trade'), node('div', 'You get: ' + line(get)),
      node('div', 'You give: ' + line(give)), node('b', advice),
      el('ul', '', ...[...consequences(mine, market.cap, true), ...consequences(theirs, market.cap, false)].map((text) => node('li', text))),
      actions(primary('Take the trade', () => reply(true)), button('Refuse', () => reply(false))))
  }

  function trades() {
    const view = hub.view()
    if (!market.tradeOpen) {
      return hub.content.append(emptyNote(view.complete ? 'The trade window is closed in the off-season. It opens again before the next season.'
        : 'The trade window is closed. It opens again after the playoffs.'))
    }
    const players = byId()
    const name = (id) => view.clubs.find((c) => c.id === id).name
    if (!deal) newDeal()
    // A player may have left since.
    const on = (id, team) => players.get(id)?.club === team
    if (!deal.give.every((id) => on(id, view.myClub)) || !deal.get.every((id) => on(id, deal.club))) newDeal({ give: [], get: [] })
    if (deal.shop && !on(deal.shop, view.myClub)) newDeal({ shop: null, offers: null })

    const mine = tradable(own(), market.season)
    const picksOf = (team) => market.picks.filter((p) => p.club === team)
    if (market.offer) hub.content.append(offered(name))
    const shop = el('section', 'front-box', node('h2', 'Shop a player'),
      choose('Which of your players would you trade? The other clubs then make their offers.', 'shop',
        [['Choose a player', null], ...mine.map((p) => [describe(p), p.id])], deal.shop ?? null, (value) => value && shopPlayer(Number(value))))
    if (deal.offers) {
      const { shop: id } = deal
      if (deal.offers.length) shop.append(actions(...deal.offers.map((offer) => button(
        name(offer.club) + ': ' + offer.get.map((g) => describe(players.get(g))).join(', '), () => {
          newDeal({ club: offer.club, give: [id], get: offer.get })
          ask()
        }))))
      else shop.append(emptyNote('No club offers anything for ' + players.get(id).name + ' alone. A high salary can be the reason.'))
    }

    const form = el('section', 'front-box', node('h2', 'Offer a trade'), choose('The other club', 'partner',
      view.clubs.filter((c) => c.id !== view.myClub).map((c) => {
        const gm = market.clubs.find((m) => m.id === c.id)
        return [c.name + ' · ' + gm.style + ' · ' + (MODES[gm.mode] ?? gm.mode).toLowerCase(), c.id]
      }), deal.club, (value) => {
        newDeal({ club: Number(value), get: [] })
        redraw('partner')
      }))
    const theirs = tradable(market.players.filter((p) => p.club === deal.club), market.season).sort((a, b) => b.salary - a.salary)
    form.append(el('div', 'hub-grid', side('You give', 'give', [...mine, ...picksOf(view.myClub)]), side('You get', 'get', [...theirs, ...picksOf(deal.club)])))
    const send = marked(primary('Ask their general manager', ask), 'ask')
    send.disabled = !deal.give.length && !deal.get.length || Boolean(deal.answer)
    form.append(actions(send))
    if (deal.answer) form.append(answered(name))
    hub.content.append(shop, form, caption((view.complete ? 'Trades are open until your off-season starts. A player whose contract is over cannot be traded. ' : 'Trades are open through day ' + market.deadline + '. ') +
      (view.office.autoTrades ? 'Your front office answers the other clubs for you. To get their offers yourself, change Trades under Scouting. ' : '') + 'Your scouts see their players less clearly than your own, and their general manager sees yours less clearly. The first number after a player’s age is his Overall. The picks are for the next draft, and each shows its turn in the round' + (view.complete ? '.' : ' as things stand.')))
  }

  function answered(name) {
    const { answer, give, get, club: other } = deal
    const box = el('div', 'front-answer ' + answer.answer)
    box.setAttribute('role', 'status')
    const [first, more] = verdict(answer, give.length)
    box.append(node('b', first))
    if (more) box.append(node('div', more))
    if (answer.add) box.append(actions(button('Add ' + answer.add.name + ' and ask again', () => {
      newDeal({ give: toggle(give, answer.add.id) })
      ask()
    })))
    if (answer.answer !== 'yes') return box
    const lines = [...consequences(answer.mine, market.cap, true), ...consequences(answer.theirs, market.cap, false)]
    box.append(el('ul', '', ...lines.map((line) => node('li', line))), actions(primary('Make the trade', () => {
      const players = byId()
      const names = (ids) => ids.map((id) => players.get(id).name).join(', ') || 'nothing'
      if (!confirm('Trade ' + names(give) + ' to ' + name(other) + ' for ' + names(get) + '?' + (hub.view().complete ? '' : ' Your lineups and pitching staff go back to automatic.'))) return
      const done = 'Trade made with ' + name(other) + '.' + (hub.view().complete ? '' : ' Look at your lineups and pitching staff.')
      commit('trade', { deal: [other, give, get] }, done)
    })))
    return box
  }

  // ---- Free agents during the season ----

  function positionFilter(players) {
    const places = [...new Set(players.map((p) => p.position))].sort()
    return el('div', 'news-filters', choose('Position', 'position', [['All', null], ...places.map((p) => [p, p])], filter, (value) => {
      filter = value || null
      redraw('position')
    }))
  }

  function freeAgents() {
    if (signing) signForm()
    const rows = market.free.filter((p) => !filter || p.position === filter)
    const made = playerTable([...WHO, ['Asks', (p) => cash(p.ask)], ['', (p) => {
      const control = marked(button('Sign', () => { signing = { player: p, cut: null, terms: null }; redraw('cut') }), 'sign' + p.id)
      control.setAttribute('aria-label', 'Sign ' + p.name)
      return [control, null, '']
    }, true]], rows)
    hub.content.append(node('h2', 'Free agents'), positionFilter(market.free), tableOf('free', { ...made, start: 3 }, 'free-agents'),
      caption('These players have no club. One signs at once for what he asks, for the rest of this season. You hold 46 contracts, so you release a player in his place. The best free agents come in the off-season.'))
  }

  function signForm() {
    const { player, cut, terms } = signing
    const box = el('section', 'front-box', node('h2', 'Sign ' + player.name + ' (' + player.position + ', ' + player.age + ')'))
    box.append(choose('Release in his place', 'cut', [['Choose a player', null], ...own().toReversed().map((p) => [describe(p) + (p.active ? ' · active' : ' · farm'), p.id])], cut, async (value) => {
      signing = { player, cut: Number(value) || null, terms: null }
      if (!signing.cut) return redraw('cut')
      const answer = await hub.read('signing', { players: [player.id, signing.cut] }, 'Checking the rules…')
      if (answer && signing) signing.terms = answer
      hub.arrived(!answer, 'cut')
    }))
    if (terms) {
      const out = byId().get(cut)
      const again = terms.active && out.pitcher === player.pitcher ? ' and takes the job of ' + out.name : ''
      box.append(node('div', player.name + ' gets ' + money(terms.salary) + ' this season and goes to ' + (terms.active ? 'the active roster' : 'the farm') + again + '. ' +
        money(terms.deadMoney) + ' of the contract of ' + out.name + ' stays on your cap. Your cap room: ' + money(market.cap - terms.payroll[0]) + '.'))
    }
    const sign = primary('Sign him', () => {
      const out = byId().get(cut)
      if (!confirm('Sign ' + player.name + ' and release ' + out.name + '? ' + out.name + ' becomes a free agent.')) return
      commit('contract', { players: [player.id, cut] }, 'Signed ' + player.name + '. Released ' + out.name + '.')
    })
    sign.disabled = !terms
    box.append(actions(sign, button('Cancel', () => { signing = null; redraw() })))
    hub.content.append(box)
  }

  // ---- The off-season ----

  // The contracts picked on this step, as the rules look at them.
  function picked() {
    if (winter.step > winter.rounds) return winter.roster.filter((p) => picks.has(p.id)).map((p) => ({ ...p, salary: 0, years: 1 }))
    return winter.asks.filter((p) => picks.has(p.id)).map((p) => ({ ...p, ...picks.get(p.id) }))
  }

  async function save(last = false) {
    const chosen = picked()
    const choice = [winter.step, chosen.map((p) => [p.id, p.salary, p.years]), last]
    const answer = await hub.read('check', { choice }, 'Checking the rules…')
    if (!answer) return
    if (answer.refused.length) return hub.say('The rules do not allow this: ' + answer.refused.map((p) => p.name).join(', ') + '.')
    const names = chosen.map((p) => p.name).join(', ')
    const cuts = winter.step > winter.rounds
    const question = !winter.step && winter.assistant.contracts ? 'Go on with the choices of your assistant?' : cuts ? (names ? 'Release ' + names + '?' : 'Release nobody?') : winter.step ? (names ? 'Send your offers to ' + names + '?' : 'Make no offer in this round?') + (last ? ' You make no offers in the rounds after it.' : '')
      : names ? 'Keep ' + names + '? The others become free agents.' : 'Let all of these players go?'
    if (!confirm(question + ' You cannot change this later.')) return
    commit('choose', { choice }, stepDone(winter, last))
  }

  function offSeason() {
    const { step } = winter
    const done = step > winter.rounds + 1
    const steps = el('ol', 'front-steps', ...STEPS.map((label, i) => {
      const item = node('li', label)
      if (i === step) item.setAttribute('aria-current', 'step')
      item.classList.toggle('over', i < step)
      return item
    }))
    hub.content.append(steps)
    if (!step) hub.content.append(caption('Players have aged and the old ones have retired. ' + (winter.assistant.contracts ? '' : 'Now you choose who stays and whom you sign. ') + 'If you do not want to choose, your front office does it all, or the rest of it. To leave one of these jobs to your assistant every winter, use Scouting, Assistant and difficulty.'))
    results()
    if (done) hub.content.append(node('h2', 'Your club for season ' + winter.season))
    else if (step > winter.rounds) lastCuts()
    else if (!step && winter.assistant.contracts) assistantKeeps()
    else offers()
    const { charges, roster } = winter
    hub.content.append(node('h2', done ? 'Contracts' : 'Under contract for season ' + winter.season + ' · ' + roster.length + ' players'),
      ...(step === winter.rounds + 1 ? [] : [tableOf('winter-roster', contractTable(roster))]),
      el('div', 'hub-table-wrap', table(['', 'Contracts', 'Released players', 'Cap room'], capRows(winter.season, winter.cap, charges))))
    const start = button(done ? 'Start season ' + winter.season : 'Let my front office do the rest and start season ' + winter.season, () => hub.startSeason(step))
    if (done) start.className = 'primary'
    hub.content.append(actions(start))
  }

  // What has happened so far.
  function results() {
    const { step, kept, left, retired, drafted, cut, filled, signings, offers } = winter
    const signed = signings.filter((s) => s.club === hub.view().myClub)
    const lines = [['Retired', retired], ...(step ? [['Kept', kept], ['Became free agents', left], ['Drafted', drafted], ['Signed as free agents', signed]] : []),
      ['Released to get down to 46 contracts', cut], ['Signed for the open places', filled]]
      .filter(([, players]) => players.length)
    if (lines.length) hub.content.append(el('ul', 'hub-alerts', ...lines.map(([label, players]) => node('li', label + ': ' + players.map((p) => p.name).join(', ') + '.'))))
    if (offers.length) hub.content.append(node('h2', 'Your offers'),
      el('div', 'hub-table-wrap', table(['Round', 'Player', 'Your offer', 'Result'], offerRows(winter, hub.view().myClub), [0, 1, 2, 3])))
    const all = winter.assistant.signings // He has seen none of the rounds.
    const others = step > winter.rounds + 1 ? [] : signings.filter((s) => (all || s.round === step - 1) && s.club !== hub.view().myClub)
    if (others.length) hub.content.append(node('h2', 'Signed by other clubs' + (all ? '' : ' in round ' + (step - 1))),
      tableOf('signings', { ...playerTable([['Player', (s) => text(s.name), true], ['Pos', (s) => text(s.position), true], ['Club', (s) => text(s.clubName), true],
        ['Salary', (s) => cash(s.salary)], ['Seasons', (s) => text(s.years ?? DASH)]], others), start: 3 }))
  }

  // The contracts that ended are his assistant's job: who stays, and a button to go on.
  function assistantKeeps() {
    hub.content.append(node('h2', STEPS[0]), caption('You gave this job to your assistant. These are his choices. You can take the job back under Scouting, Assistant and difficulty, until you go on.'))
    const made = playerTable([...WHO, ['Was paid', (p) => cash(p.was)], ['Asks', (p) => cash(p.ask)], ['His choice', (p) => p.advice ? ['Stays', 0, 'Stays'] : ['Goes to the free agents', 1, 'Goes'], true]], winter.asks)
    if (winter.asks.length) hub.content.append(tableOf('assistant-keeps', { ...made, start: made.headers.indexOf('Asks') }))
    else hub.content.append(emptyNote('None of your contracts ended.'))
    hub.content.append(actions(marked(primary('Go on', () => save()), 'send')))
  }

  // Who goes when the club holds too many players.
  function lastCuts() {
    const { roster, places, maxKind, minKind } = winter
    const over = Math.max(0, roster.length - places)
    const advised = roster.filter((p) => p.advice)
    const problem = cutProblem(winter, picks)
    hub.content.append(node('h2', 'Last cuts'), caption((over ? 'You hold ' + roster.length + ' players and may keep ' + places + '. Release at least ' + over + '. ' : 'You may keep ' + places + ' players and hold ' + roster.length + '. You do not have to release anybody. ') +
      'Half of the salary of a released player stays on your cap in each season of his contract. Your front office then fills the open places from the free agents. It does not sign back a player whom you release here.'))
    const box = (p) => {
      const input = marked(node('input'), 'cut' + p.id)
      input.type = 'checkbox'
      input.checked = picks.has(p.id)
      input.setAttribute('aria-label', 'Release ' + p.name)
      input.onchange = () => {
        if (input.checked) picks.set(p.id, {})
        else picks.delete(p.id)
        redraw('cut' + p.id)
      }
      return [input, Number(picks.has(p.id)), picks.has(p.id) ? 'Release' : '']
    }
    const columns = [WHO[0], ['Release', box, true], ['Advice', (p) => p.advice ? ['Release', 0, 'Release'] : ['', 1, ''], true], ...WHO.slice(1), CONTRACT[0],
      ['If released', (p) => cash(Math.floor(p.salary / 2))], CONTRACT[1]]
    const made = playerTable(columns, roster)
    hub.content.append(tableOf('cuts', { ...made, start: made.headers.indexOf('Advice') }))
    const count = (pitcher) => roster.filter((p) => p.pitcher === pitcher && !picks.has(p.id)).length
    const note = node('div', problem)
    note.className = 'front-problem'
    note.setAttribute('role', 'status')
    const send = marked(primary(picks.size ? 'Release these players' : 'Release nobody', () => save()), 'send')
    send.disabled = Boolean(problem)
    const controls = [send]
    if (advised.length) controls.push(marked(button('Choose as my front office would', () => {
      picks = new Map(advised.map((p) => [p.id, {}]))
      redraw('advice')
    }), 'advice'))
    hub.content.append(el('section', 'front-box', node('h2', 'Your cuts'),
      el('div', 'scout-sum', fact('Contracts', roster.length - picks.size + ' of ' + places), fact('Pitchers (' + minKind + ' to ' + maxKind + ')', count(true)), fact('Hitters (' + minKind + ' to ' + maxKind + ')', count(false))),
      note, actions(...controls)))
  }

  // The players to choose from on this step, and what the choices cost.
  function offers() {
    const round = winter.step
    const chosen = picked()
    const problem = pickProblem(winter, chosen)
    hub.content.append(node('h2', STEPS[round]), caption(round
      ? 'Every club makes its offers at the same time. A player takes the most total money: salary times seasons. Nobody signs for less than he asks. A player whom nobody signs asks 10% less in the next round.'
      : 'These contracts have ended. A player stays for the salary he asks and the seasons that you choose. The others go to the free agents, where you can still make offers.'))
    const offer = (p) => {
      const select = marked(node('select'), 'years' + p.id)
      select.setAttribute('aria-label', (round ? 'Offer to ' : 'Contract for ') + p.name)
      select.add(new Option(round ? 'No offer' : 'Let him go', 0))
      for (let n = 1; n <= p.years; n++) select.add(new Option(seasons(n), n))
      select.value = picks.get(p.id)?.years ?? 0
      select.onchange = () => {
        const years = Number(select.value)
        if (years) picks.set(p.id, { salary: p.ask, ...picks.get(p.id), years })
        else picks.delete(p.id)
        redraw('years' + p.id)
      }
      return [select, picks.get(p.id)?.years ?? 0, picks.get(p.id)?.years ?? '']
    }
    const last = (p) => {
      const s = p.season
      if (!s) return [DASH, null, '']
      const line = p.pitcher ? s.g + ' G, ' + (s.era == null ? DASH : s.era.toFixed(2)) + ' ERA'
        : s.g + ' G, ' + (s.avg == null ? DASH : s.avg.toFixed(3).replace(/^0/, '')) + ', ' + s.hr + ' HR'
      return [line, s.g, line]
    }
    const rows = winter.asks.filter((p) => !filter || p.position === filter || picks.has(p.id))
    const made = playerTable([...WHO, ['Last season', last, true], ...(round ? [['From', (p) => text(p.from ?? DASH), true]] : []), ['Was paid', (p) => cash(p.was)], ['Asks', (p) => cash(p.ask)],
      [round ? 'Your offer' : 'Your choice', offer, true]], rows)
    if (round) hub.content.append(positionFilter(winter.asks))
    if (rows.length) hub.content.append(tableOf('asks' + Math.min(round, 1), { ...made, start: made.headers.indexOf('Asks') }))
    else hub.content.append(emptyNote(round ? 'No free agents here.' : 'None of your contracts ended.'))

    const box = el('section', 'front-box', node('h2', round ? 'Offers for round ' + round : 'Your choices'))
    if (round) for (const p of chosen) {
      const input = marked(node('input'), 'salary' + p.id)
      Object.assign(input, { type: 'number', step: '0.1', min: p.ask / 100, max: winter.most / 100, value: p.salary / 100 })
      input.onchange = () => {
        picks.set(p.id, { ...picks.get(p.id), salary: Math.round(Number(input.value) * 100) })
        redraw('salary' + p.id)
      }
      const pair = node('label', p.name + ' (' + p.position + ', ' + seasons(p.years) + '): salary for one season in millions. He asks ' + money(p.ask) + '.')
      pair.append(input)
      box.append(pair)
    }
    const left = roomLeft(winter, chosen)
    const count = (pitcher) => [...winter.roster, ...chosen].filter((p) => p.pitcher === pitcher).length
    box.append(el('div', 'scout-sum', fact('Left for season ' + winter.season, money(left[0])), fact('Left for season ' + (winter.season + 1), money(left[1])),
      fact('Contracts', winter.roster.length + chosen.length + ' of ' + winter.places), fact('Pitchers', count(true) + ' of ' + winter.maxKind), fact('Hitters', count(false) + ' of ' + winter.maxKind)),
    caption('What is left keeps the least salary (' + money(winter.least) + ') for each open place, and $1.5M for the last cuts.' +
      (round ? ' You must be able to pay all of your offers.' : '')))
    const note = node('div', problem)
    note.className = 'front-problem'
    note.setAttribute('role', 'status')
    const send = marked(primary(!round ? 'Save my choices' : chosen.length ? 'Make these offers' : 'Make no offer this round', () => save()), 'send')
    send.disabled = Boolean(problem)
    const controls = [send]
    if (round && round < winter.rounds) {
      const end = button(chosen.length ? 'Make these offers and no more after them' : 'Make no more offers', () => save(true))
      end.disabled = Boolean(problem)
      controls.push(end)
    }
    box.append(note, actions(...controls))
    hub.content.append(box)
  }

  return { draw, reset, open: (name) => { list = name } }
}
