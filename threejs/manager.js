// Manage a live practice game (PLAN §10): pitchers, pinch players, walks and steal signs.
// The simulator decides what is legal. This file sends orders and shows its answers.

// How long the game waits after a pitch before the next one, in seconds. It is
// the manager's chance to think: longer when the next batter comes up.
export function nextWait(play) {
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
// number of plays seen, so a repeated one can never land on another pitch.
export function liveGame(ask, token, before, first) {
  // states[i] is what the manager knows before play i, so the last one is about a play to come.
  const states = [before, first]
  const latest = () => states.at(-1)
  let ended = false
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
    get over() {
      return latest().over
    },
    get state() {
      return game.early && !game.takenBack ? states.at(-2) : latest()
    },
    // What he knew before play i began, so that nothing gives the play away.
    before: (i) => states[Math.min(i, states.length - 1)],
    async next() {
      const { play, state } = await send('next', { at: latest().at })
      game.takenBack = false
      states.push(state)
      return play
    },
    // An order: 'pitcher', 'hitter', 'runner', 'walk' or 'sign'. A refused one changes nothing.
    async order(action, fields) {
      const takeBack = game.early && !game.takenBack
      const { state } = await send(action, { at: game.state.at, ...fields, ...(takeBack && { takeBack }) })
      if (takeBack) {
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

const baseName = ['', 'first', 'second', 'third']

export function playerLine({ position, bats, bat, speed }) {
  const side = { L: 'Bats left', R: 'Bats right', S: 'Switch hitter' }[bats]
  return [position, side, bat, speed].join(' · ')
}

export function managerPanel(root, { open, play }) {
  const find = (id) => root.querySelector('#' + id)
  const line = find('manager-line'), button = find('manager-open'), panel = find('manager-panel')
  let live = null, notice = null, shown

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
    button.textContent = !live?.timeCalled ? 'Manager' : soon ? 'Opening the menu…' : 'Opens after this play · Cancel'
    button.hidden = !live || !panel.hidden
  }
  function close() {
    panel.hidden = true
    if (live) live.timeCalled = live.early = false
    label()
  }
  // Send an order, then show the new state with `done`, or say why it was refused.
  async function send(action, fields, done) {
    const game = live
    panel.inert = true
    try {
      await game.order(action, fields)
      if (live === game) draw(done)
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
  function fieldingOrders({ pitcher, pen, stays, batter, noWalk }) {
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
      list(rows, 'No pitchers are left in the bullpen.'),
    ]
  }
  function battingOrders({ batter, runners, bench, sign, noSteal }) {
    const signs = node('div', null, 'signs')
    signs.setAttribute('role', 'group')
    signs.setAttribute('aria-label', 'Steal sign')
    for (const [value, text, done] of [
      ['free', 'Runners decide', 'Your runners decide when to steal.'],
      ['steal', 'Steal', 'Your runners go on the next pitch.'],
      ['hold', 'Hold', 'Your runners do not steal until you change the sign.'],
    ]) {
      const button = action(text, () => send('sign', { sign: value }, done))
      button.setAttribute('aria-pressed', sign === value)
      if (value === 'steal') {
        button.disabled = !!noSteal
        button.title = noSteal ?? 'Go on the next pitch'
      }
      signs.append(button)
    }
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
  function draw(message) {
    const { state } = live
    const status = node('p', message ?? (state.fielding ? state.stays : null) ?? '', 'manager-status')
    status.setAttribute('role', 'status')
    const [now, about, ...orders] = (state.fielding ? fieldingOrders : battingOrders)(state)
    panel.replaceChildren(node('h2', 'Manager'), now, about, ...onBase(state), status, ...orders,
      action('Play ball', () => {
        close()
        play()
      }, 'primary'))
    shown = null
  }

  const api = {
    show(game) {
      live = game
      notice = shown = null
      root.hidden = !live
      close()
    },
    // Open the menu for the pitch to come, or `early` for the newest one, not thrown yet.
    open(early) {
      live.timeCalled = false
      live.early = early
      panel.hidden = false
      label()
      draw()
      panel.querySelector('.primary').focus()
    },
    // Play from anywhere else also closes the menu.
    resume() {
      if (live && !panel.hidden) close()
    },
    toggle() {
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
    // A new play is here. Say who took the mound.
    arrived(plays) {
      const name = newPitcher(plays)
      notice = name && { index: plays.length - 1, name }
      label()
    },
    follow(index, done) {
      if (!live) return
      // Only the end of the last play gives away that the game is over.
      button.hidden = !panel.hidden || (live.over && done)
      const text = notice?.index === index ? 'Now pitching: ' + notice.name
        : 'Your pitcher: ' + pitcherLine(live.before(index).pitcher)
      if (text !== shown) line.textContent = shown = text
    },
  }
  button.onclick = () => api.toggle()
  return api
}
