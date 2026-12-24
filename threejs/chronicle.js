// The league's hundred years before Season 1, and the newspapers since then (docs/league-history.md).
// The simulator writes every page and all the text. This file only draws the blocks of a page and
// follows its links.

const FIRST = 1927, LAST = 2026

// What the reader can open from anywhere: the button and the key of its page.
export const SHELVES = [
  ['The story', 'home'], ['Newspapers', 'papers' + FIRST], ['Interviews', 'talks'], ['Hall of Fame', 'hall'],
  ['Tall tales', 'legends'], ['Seasons', 'seasons'], ['Clubs', 'clubs'], ['People', 'people'], ['Records', 'records'],
  ['Latest news', 'news'], ['Since Season 1', 'since'],
]

// A page about the seasons that the league plays. It is there without a history too, and the next
// day can change it.
export function isNews(key) {
  return /^(news|issue|chat|winter|guest)/.test(key ?? '')
}

// The button that a page belongs to.
export function shelfOf(key) {
  if (isNews(key)) return 'Latest news'
  if (/^paper/.test(key)) return 'Newspapers'
  if (/^talk/.test(key)) return 'Interviews'
  if (/^(p\d|people|find:)/.test(key)) return 'People'
  if (/^(y\d|seasons)/.test(key)) return 'Seasons'
  if (/^(c\d|clubs)/.test(key)) return 'Clubs'
  if (/^(a\d|r\d|legends)/.test(key)) return 'Tall tales'
  return SHELVES.find(([, page]) => page === key)?.[0] ?? 'The story'
}

// "He beat [[c3|the Stevedores]]." as pieces: text alone, or text with the page that it opens.
export function pieces(text) {
  const out = []
  let at = 0
  for (const link of text.matchAll(/\[\[([^|\]]+)\|([^\]]*)\]\]/g)) {
    if (link.index > at) out.push({ text: text.slice(at, link.index) })
    out.push({ text: link[2], page: link[1] })
    at = link.index + link[0].length
  }
  if (at < text.length) out.push({ text: text.slice(at) })
  return out
}

function node(tag, text, className) {
  const el = document.createElement(tag)
  if (text != null) el.textContent = text
  if (className) el.className = className
  return el
}

function button(label, click) {
  const el = node('button', label)
  el.type = 'button'
  el.onclick = click
  return el
}

// Text with its links. `go` opens a page, or the card of a player who is in the league now.
function write(el, text, go) {
  for (const { text: words, page } of pieces(text)) {
    if (!page) {
      el.append(words)
      continue
    }
    const link = node('a', words)
    link.href = '#' + page
    link.onclick = (event) => {
      event.preventDefault()
      go(page, { words })
    }
    el.append(link)
  }
  return el
}

function list(items, go) {
  const wide = items.some(({ when }) => when.length > 14)
  const el = node('ul', null, wide ? 'past-list past-wide' : 'past-list')
  for (const { when, text, open } of items) {
    const row = node('li')
    const words = write(node('div'), text, go)
    if (/^papere/.test(open ?? '') && !text.includes('[[' + open)) {
      const read = node('a', 'Read the front page', 'past-read')
      read.href = '#' + open
      read.onclick = (event) => {
        event.preventDefault()
        go(open)
      }
      words.append(' ', read)
    }
    row.append(write(node('b'), when, go), words)
    el.append(row)
  }
  return el
}

function grid({ left, head, rows }, go) {
  const wrap = node('div', null, 'hub-table-wrap')
  const table = node('table')
  const names = table.createTHead().insertRow()
  const name = /\[\[[^\]]*[a-z]{2}/i // A name reads from the left, also in a later column.
  head.forEach((label, i) => names.append(node('th', label, i < left || rows.some((row) => name.test(row[i])) ? 'left' : '')))
  const body = table.createTBody()
  for (const row of rows) {
    const tr = body.insertRow()
    if (row[0] === 'Career') tr.className = 'total'
    row.forEach((value, i) => {
      const cell = tr.insertCell()
      if (i < left || name.test(value)) cell.className = 'left'
      write(cell, value, go)
    })
  }
  wrap.append(table)
  return wrap
}

function newspaper(paper, go) {
  const year = Number(paper.date.slice(-4))
  const el = node('article', null, 'paper ' + (year < 1950 ? 'paper-old' : year < 1985 ? 'paper-mid' : 'paper-new'))
  const line = node('div', null, 'paper-line')
  line.append(node('span', paper.date), node('span', paper.weather), node('span', paper.price))
  const story = node('div', null, 'paper-story')
  story.append(write(node('p', null, 'paper-by'), 'By ' + paper.by, go))
  for (const text of paper.body) story.append(write(node('p'), text, go))
  if (paper.scores.length) {
    const box = node('ol', null, 'paper-scores')
    for (const text of paper.scores) box.append(node('li', text))
    story.append(box)
  }
  const more = node('div', null, 'paper-more')
  for (const [head, text] of paper.side) {
    const box = node('section')
    box.append(node('h4', head), write(node('p'), text, go))
    more.append(box)
  }
  const letter = node('section')
  letter.append(node('h4', 'Letters to the Editor'), node('p', paper.letter))
  more.append(letter)
  el.append(node('div', paper.name, 'paper-name'), line, node('h2', paper.head), node('h3', paper.deck), story, more,
    node('div', paper.ad, 'paper-ad'))
  return el
}

function interview(talk, go) {
  const el = node('article', null, 'past-talk')
  el.append(node('p', talk.from, 'hub-note'), node('p', talk.scene, 'past-scene'))
  for (const [question, answer] of talk.lines) {
    el.append(write(node('p', null, 'past-question'), question, go), write(node('p'), answer, go))
  }
  return el
}

// One page of the history. `player` opens the card of a player who is in the league now.
export function drawPage(page, go, player) {
  const el = node('div', null, 'past-page')
  if (!page.blocks.some((b) => b.t === 'paper')) {
    el.append(node('div', page.kicker, 'past-kicker'), node('h2', page.title))
  }
  if (page.player != null) {
    // The title of an interview is no name. The card finds it.
    const name = page.blocks.some((b) => b.t === 'interview') ? null : page.title.replace(/“[^”]*” /, '')
    const row = node('div', null, 'hub-actions')
    row.append(button('Open the player card', () => player({ id: page.player, name })))
    el.append(row)
  }
  for (const block of page.blocks) {
    if (block.t === 'head') el.append(node('h3', block.text))
    else if (block.t === 'text') el.append(write(node('p'), block.text, go))
    else if (block.t === 'list') el.append(list(block.items, go))
    else if (block.t === 'table') el.append(grid(block, go))
    else if (block.t === 'paper') el.append(newspaper(block.paper, go))
    else if (block.t === 'interview') el.append(interview(block.talk, go))
    else if (block.t === 'row') {
      const row = node('div', null, 'hub-actions')
      for (const [key, label] of block.items) row.append(button(label, () => go(key)))
      el.append(row)
    }
  }
  return el
}

// The shelves on top, and what helps to find a page on this one.
export function drawShelves(key, go, back, page, history = true) {
  const el = node('div', null, 'past-shelves')
  const bar = node('div', null, 'news-scopes')
  for (const [label, page] of SHELVES.filter(([, page]) => history || page === 'news' || page === 'since')) {
    const tab = button(label, () => go(page))
    tab.setAttribute('aria-pressed', String(shelfOf(key) === label))
    bar.append(tab)
  }
  if (back) bar.append(button('Back', back))
  el.append(bar)
  const shelf = shelfOf(key)
  if (shelf === 'Newspapers') {
    const date = page?.blocks.find((b) => b.t === 'paper')?.paper.date
    const year = Number((date ?? key).slice(-4))
    const row = node('div', null, 'hub-actions')
    const pick = node('select')
    pick.setAttribute('aria-label', 'Year of the newspapers')
    for (let y = FIRST; y <= LAST; y++) pick.add(new Option(y, y, false, y === year))
    pick.onchange = () => go('papers' + pick.value)
    row.append(pick, button('Surprise me', () => go('papers' + (FIRST + Math.floor(Math.random() * (LAST - FIRST + 1))), { surprise: true })))
    el.append(row)
  }
  if (shelf === 'People') {
    const form = node('form', null, 'past-find')
    const name = node('input')
    name.type = 'search'
    name.maxLength = 40
    name.placeholder = 'Find a person by name'
    name.setAttribute('aria-label', 'Name of the person')
    name.value = key.startsWith('find:') ? key.slice(5) : ''
    form.append(name, node('button', 'Find'))
    form.onsubmit = (event) => {
      event.preventDefault()
      go(name.value.trim() ? 'find:' + name.value.trim() : 'people')
    }
    el.append(form)
  }
  return el
}

// One of the front pages in a year's list, for "Surprise me".
export function anyPaper(page, random = Math.random) {
  const papers = page.blocks.flatMap((b) => b.items ?? []).map((i) => i.open).filter((key) => /^papere/.test(key ?? ''))
  return papers[Math.floor(random() * papers.length)]
}

// A new history goes by, year after year. It is made already, so the reader can stop at any time.
export function makingHistory(years, root, { read, leave }, wait = (ms) => new Promise((next) => setTimeout(next, ms))) {
  const el = node('div', null, 'past-making')
  const count = node('div', String(FIRST), 'past-year')
  const log = node('ol', null, 'past-log')
  const finish = button('Skip', () => end(read))
  finish.className = 'primary'
  const actions = node('div', null, 'hub-actions')
  actions.append(finish, button('Go to the Hub', () => end(leave)))
  el.append(node('div', 'Making a hundred years of history', 'past-kicker'), count, log, actions)
  root.append(el)
  finish.focus()
  let over = false
  function end(next) {
    over = true
    next()
  }
  async function run() {
    const still = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches
    for (const [year, text] of years) {
      if (over || !el.isConnected) return
      count.textContent = year
      const row = node('li')
      row.append(node('b', year), node('span', text || 'A quiet year.'))
      log.prepend(row)
      while (log.children.length > 40) log.lastElementChild.remove()
      if (!still) await wait(90)
    }
    finish.textContent = 'Read the history'
  }
  return run()
}
