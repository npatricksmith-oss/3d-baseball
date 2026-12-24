// Manage a live practice game (PLAN §10): pitchers, pinch players, fielders, walks and steal
// signs, automatic stops, and time when the computer manages.
// The simulator decides what is legal. This file sends orders and shows its answers.

import { FOUL_BREAK_S } from './inning.js'

// How long the game waits after a pitch before the next one, in seconds. It is
// the manager's chance to think: longer when the next batter comes up.
export function nextWait(play) {
  if (play.pitch?.call === 'Foul' && play.pitch.contact != null) return FOUL_BREAK_S
  const after = play.pitch?.after
  const sameBatter = after && (after.balls > 0 || after.strikes > 0) && !play.pitch.lineScore
  return sameBatter ? 0.8 : 2.4
}

// When the newest play lets the manager act, given the latest moment of it anyone has seen:
// 'before' the pitch or throw leaves the hand, 'after' the play, or null while the ball is in play.
export function managerMoment(play, seen) {
  if (seen < play.ball[0][0]) return 'before'
  return seen >= play.duration ? 'after' : null
}

// One live game. `ask` posts an action to the launcher. Every order names the
// number of plays seen, so a repeated one can never land on another pitch. An answer can get
// lost on the way back (a call to a game on another laptop, say). `ask` then fails without a
// `status`, and the simulator may have done what it was asked or not.
export function liveGame(ask, token, before, first) {
  // states[i] is what the manager knows before play i, so the last one is about a play to come.
  const states = [before, first]
  const latest = () => states.at(-1)
  // The answer to the last call for a pitch was lost, so that pitch may be waiting there, unseen.
  let pitchLost = false
  let ended = false
  // The stops he has had already, by key.
  const seen = new Set()
  // The computer has just finished its inning, so the game is his again.
  const handedBack = () => states.length > 1 && latest().auto === 'off' && states.at(-2).auto === 'inning'
    ? [{ key: 'back:' + latest().at, text: 'You manage your club again.' }] : []
  async function send(action, fields = {}) {
    game.busy = true
    try {
      return await ask(action, { token, ...fields })
    } finally {
      game.busy = false
    }
  }
  const game = {
    busy: false,
    timeCalled: false,
    // The menu is open before the newest pitch, which is computed but not seen yet.
    early: false,
    // An order took that pitch back. The next one replaces it.
    takenBack: false,
    // The answer to an order was lost, so nobody here knows whether it counts. Until `settle` has
    // asked, the newest pitch may have been taken back.
    unsure: false,
    get over() {
      return latest().over
    },
    get state() {
      return game.early && !game.takenBack ? states.at(-2) : latest()
    },
    // Why the game should stop here for him, or null. `all` also gives the important moments.
    stop(all = true) {
      if (latest().over) return null
      const due = [...handedBack(), ...(all ? latest().stops ?? [] : [])].filter(({ key }) => !seen.has(key))
      return due.length ? due.map(({ text }) => text).join(' ') : null
    },
    // He has managed at this moment. Do not stop for it again.
    managed() {
      for (const { key } of [...handedBack(), ...(game.state.stops ?? [])]) seen.add(key)
    },
    // What he knew before play i began, so that nothing gives the play away.
    before: (i) => states[Math.min(i, states.length - 1)],
    // See what the simulator made of an order whose answer was lost.
    async settle() {
      if (!game.unsure) return
      const { state } = await send('look', { at: latest().at })
      if (state.at === latest().at - 1) {
        states.pop()
        game.takenBack = true
      }
      // One pitch ahead is a pitch whose answer was lost. `next` still gets it.
      if (state.at === latest().at) states[states.length - 1] = state
      game.unsure = false
    },
    async next() {
      await game.settle()
      const { play, state } = await send('next', { at: latest().at }).catch((error) => {
        pitchLost = !error.status
        throw error
      })
      pitchLost = false
      game.takenBack = false
      states.push(state)
      return play
    },
    // An order: 'pitcher', 'hitter', 'runner', 'fielder', 'switch', 'walk', 'sign' or 'auto'. A refused one changes nothing.
    async order(action, fields) {
      let state, early
      try {
        await game.settle()
        early = game.early && !game.takenBack
        const takeBack = early || pitchLost
        ;({ state } = await send(action, { at: game.state.at, ...fields, ...(takeBack && { takeBack }) }))
      } catch (error) {
        if (error.status) throw error
        game.unsure = true
        await game.settle().catch(() => {})
        throw new Error(game.unsure ? 'No answer from the game. Try again.'
          : 'The answer to your order was lost. This menu shows the game as it is now.')
      }
      pitchLost = false
      if (early) {
        states.pop()
        game.takenBack = true
      }
      states[states.length - 1] = state
    },
    end() {
      if (ended) return
      ended = true
      ask('end', { token }).catch(() => {}) // The launcher ends it on close anyway.
    },
  }
  return game
}

// The name of a pitcher who took over from another on the same side, if one just did.
export function newPitcher(plays) {
  const { pitcher, before } = plays.at(-1).pitch
  const last = plays.slice(0, -1).findLast((p) => p.pitch.before.top === before.top)
  return last && last.pitch.pitcher !== pitcher ? pitcher : null
}

const count = (n, one) => n + ' ' + one + (n === 1 ? '' : one.endsWith('h') ? 'es' : 's')

export function pitcherLine({ name, pitches, condition }) {
  return name + ' · ' + count(pitches, 'pitch') + ' · ' + condition
}

export function penLine({ role, throws, condition, yesterday }) {
  return [role, throws === 'L' ? 'Left-handed' : 'Right-handed', condition]
    .concat(yesterday ? 'threw ' + count(yesterday, 'pitch') + ' yesterday' : []).join(' · ')
}

const positions = ['P', 'C', '1B', '2B', '3B', 'SS', 'LF', 'CF', 'RF']

// A fielder in the menu. He may play away from his own position.
export function fielderLine({ at, position, glove, speed }) {
  return (at && positions[at - 1] !== position ? ['Usually ' + position] : []).concat(glove, speed).join(' · ')
}

const baseName = ['', 'first', 'second', 'third']

export function playerLine({ position, bats, bat, speed }) {
  const side = { L: 'Bats left', R: 'Bats right', S: 'Switch hitter' }[bats]
  return [position, side, bat, speed].join(' · ')
}

export function managerPanel(root, { open, play }) {
  const find = (id) => root.querySelector('#' + id)
  const line = find('manager-line'), button = find('manager-open'), panel = find('manager-panel')
  let live = null, notice = null, shown
  // Stops the skip that is on its way, while there is one.
  let stopSkip = null
  // The open list of the side in the field: pitchers, fielders, or who takes one position.
  let tab = 'pitchers', changing = null
  const wants = { stops: true, coach: true }

  function node(tag, text, className) {
    const el = document.createElement(tag)
    if (text != null) el.textContent = text
    if (className) el.className = className
    return el
  }
  function action(label, click, className) {
    const el = node('button', label, className)
    el.type = 'button'
    el.onclick = click
    return el
  }
  function label(soon) {
    button.textContent = stopSkip ? 'Stop here' : !live?.timeCalled ? 'Manager' : soon ? 'Opening the menu…' : 'Opens after this play · Cancel'
    button.hidden = !live || !panel.hidden
  }
  function close() {
    if (live && !panel.hidden) live.managed()
    panel.hidden = true
    if (live) live.timeCalled = live.early = false
    label()
  }
  // Send an order, then show the new state with `done`, or say why it was refused.
  async function send(action, fields, done, then = draw) {
    const game = live
    panel.inert = true
    try {
      await game.order(action, fields)
      changing = null
      if (live === game) then(done)
    } catch (error) {
      if (live === game) draw(error.message)
    } finally {
      panel.inert = false
      // The pressed button is gone. Keep the keyboard in the panel.
      if (live === game && !panel.hidden) panel.querySelector('.primary')?.focus()
    }
  }
  function row(name, about, ...buttons) {
    const el = node('div', null, 'pen-row')
    const text = node('div')
    text.append(node('strong', name), node('small', about))
    const actions = node('div', null, 'pen-actions')
    actions.append(...buttons)
    el.append(text, actions)
    return el
  }
  function named(label, title, click) {
    const el = action(label, click)
    el.setAttribute('aria-label', title)
    return el
  }
  function list(rows, empty) {
    const el = node('div', null, 'pen')
    el.append(...(rows.length ? rows : [node('div', empty)]))
    return el
  }
  function onBase({ runners }) {
    return runners.map((r) => node('small', 'On ' + baseName[r.base] + ': ' + r.name + ' · ' + r.speed))
  }
  // Buttons of which one is on.
  function choices(name, entries, on) {
    const el = node('div', null, 'signs')
    el.setAttribute('role', 'group')
    el.setAttribute('aria-label', name)
    el.append(...entries.map(([value, text, click, off]) => {
      const button = action(text, click)
      button.setAttribute('aria-pressed', on === value)
      button.disabled = !!off
      if (off) button.title = off
      return button
    }))
    return el
  }
  function fielders({ field, bench }) {
    if (changing == null) return list(field.map((p) => row(positions[p.at - 1] + ' · ' + p.name, fielderLine(p),
      named('Change', 'Change ' + p.name + ' at ' + positions[p.at - 1], () => {
        changing = p.at
        draw()
      }))))
    const out = field.find((p) => p.at === changing), place = positions[changing - 1]
    const el = list([
      ...bench.map((p) => row(p.name, ['Bench', p.position, fielderLine(p)].join(' · '),
        named('Bring in', 'Bring in ' + p.name + ' at ' + place, () =>
          send('fielder', { player: p.id, position: out.at }, p.name + ' takes over at ' + place + '.')))),
      ...field.filter((p) => p !== out).map((p) => row(p.name, ['Now ' + positions[p.at - 1], fielderLine(p)].join(' · '),
        named('Swap', 'Swap ' + p.name + ' and ' + out.name, () =>
          send('switch', { player: p.id, position: out.at }, p.name + ' and ' + out.name + ' change places.')))),
    ])
    const head = row('Who plays ' + place + ' for ' + out.name + '?', fielderLine(out), action('Back', () => {
      changing = null
      draw()
    }))
    const both = node('div')
    both.append(head, el)
    return both
  }
  function fieldingOrders(state) {
    const { pitcher, pen, stays, batter, noWalk } = state
    const show = (next) => () => {
      tab = next
      changing = null
      draw()
    }
    const rows = pen.map((p) => {
      const bring = named('Bring in', 'Bring in ' + p.name, () =>
        send('pitcher', { player: p.id }, p.name + ' is the new pitcher.'))
      bring.disabled = !!stays
      return row(p.name, penLine(p), bring)
    })
    const walk = named('Walk him', 'Walk ' + batter.name + ' on purpose', () =>
      send('walk', { batter: batter.id }, batter.name + ' goes to first on an intentional walk.'))
    walk.disabled = !!noWalk
    walk.title = noWalk ?? 'Give him first base without a pitch'
    return [
      node('div', 'Pitching now: ' + pitcherLine(pitcher)),
      node('small', count(pitcher.batters, 'batter') + ' faced · ' + count(pitcher.runs, 'run') + ' while he pitched'),
      row('At bat: ' + batter.name, playerLine(batter), walk),
      choices('List', [['pitchers', 'Pitchers', show('pitchers')], ['fielders', 'Fielders', show('fielders')]], tab),
      tab === 'fielders' ? fielders(state) : list(rows, 'No pitchers are left in the bullpen.'),
    ]
  }
  function battingOrders({ batter, runners, bench, sign, noSteal }) {
    const give = (value, text, done, off) => [value, text, () => send('sign', { sign: value }, done), off]
    const signs = choices('Steal sign', [
      give('free', 'Runners decide', 'Your runners decide when to steal.'),
      give('steal', 'Steal', 'Your runners go on the next pitch.', noSteal),
      give('hold', 'Hold', 'Your runners do not steal until you change the sign.'),
    ], sign)
    const rows = bench.map((p) => row(p.name, playerLine(p),
      named('Bat', p.name + ' bats for ' + batter.name, () =>
        send('hitter', { player: p.id }, p.name + ' bats for ' + batter.name + '.')),
      ...runners.map((r) => named('Run ' + ['', '1st', '2nd', '3rd'][r.base], p.name + ' runs for ' + r.name, () =>
        send('runner', { player: p.id, base: r.base }, p.name + ' runs for ' + r.name + '.')))))
    return [
      node('div', 'At bat: ' + batter.name),
      node('small', playerLine(batter)),
      signs,
      list(rows, 'No players are left on your bench.'),
    ]
  }
  // The computer manages for a time. The menu closes and the game goes on.
  function computer() {
    const go = () => {
      close()
      play()
    }
    const el = node('div', null, 'computer')
    el.append(node('small', 'Computer manages'),
      choices('Let the computer manage', [
        ['inning', 'This inning', () => send('auto', { until: 'inning' }, '', go)],
        ['end', 'To the end', () => send('auto', { until: 'end' }, '', go)],
      ]))
    return el
  }
  function setting(key, text) {
    const el = node('label'), box = node('input')
    box.type = 'checkbox'
    box.checked = wants[key]
    box.onchange = () => {
      wants[key] = box.checked
      draw()
      panel.querySelector(`[name="${key}"]`).focus()
    }
    box.name = key
    el.append(box, text)
    return el
  }
  function draw(message) {
    const { state } = live
    const status = node('p', message ?? (state.fielding && tab === 'pitchers' ? state.stays : null) ?? '', 'manager-status')
    status.setAttribute('role', 'status')
    const settings = node('div', null, 'settings')
    settings.append(setting('stops', 'Stop at important moments'), setting('coach', 'Bench coach'))
    const parts = []
    if (state.auto !== 'off') {
      parts.push(node('div', 'The computer manages your club ' + (state.auto === 'end' ? 'to the end of the game.' : 'for this inning.')),
        status, action('Take over', () => send('auto', { until: 'off' }, 'You manage your club again.')))
    } else {
      const [now, about, ...orders] = (state.fielding ? fieldingOrders : battingOrders)(state)
      const coach = wants.coach && state.advice ? [node('p', 'Bench coach: ' + state.advice, 'coach')] : []
      parts.push(now, about, ...onBase(state), status, ...coach, ...orders, computer(), settings)
    }
    panel.replaceChildren(node('h2', 'Manager'), ...parts, action('Play ball', () => {
      close()
      play()
    }, 'primary'))
    shown = null
  }

  const api = {
    show(game) {
      live = game
      notice = shown = stopSkip = null
      root.hidden = !live
      close()
    },
    // Open the menu for the pitch to come, or `early` for the newest one, not thrown yet.
    open(early) {
      live.timeCalled = false
      live.early = early
      tab = 'pitchers'
      changing = null
      const why = early ? null : live.stop()
      panel.hidden = false
      label()
      draw(why ?? undefined)
      panel.querySelector('.primary').focus()
    },
    // The game should stop here for him.
    stops: () => !!live?.stop(wants.stops),
    // Play from anywhere else also closes the menu.
    resume() {
      if (live && !panel.hidden) close()
    },
    toggle() {
      if (stopSkip) return stopSkip()
      if (!live || button.hidden && panel.hidden) return
      if (!panel.hidden) {
        close()
        play()
      } else {
        const opened = open()
        if (opened === true) return
        // The ball is in play: the menu opens when the play is over.
        live.timeCalled = !live.timeCalled
        label(opened === 'soon')
      }
    },
    // The game plays on unseen. `text` says how far it is, and null that it is there.
    skipping(text, stop = null) {
      stopSkip = stop
      if (text) line.textContent = text
      shown = null
      label()
    },
    // A new play is here. Say who took the mound.
    arrived(plays) {
      const name = newPitcher(plays)
      notice = name && { index: plays.length - 1, name }
      label()
    },
    follow(index, done) {
      if (!live || stopSkip) return
      // Only the end of the last play gives away that the game is over.
      button.hidden = !panel.hidden || (live.over && done)
      const text = notice?.index === index ? 'Now pitching: ' + notice.name
        : (live.before(index).auto === 'off' ? '' : 'The computer manages · ') +
          'Your pitcher: ' + pitcherLine(live.before(index).pitcher)
      if (text !== shown) line.textContent = shown = text
    },
  }
  button.onclick = () => api.toggle()
  return api
}
