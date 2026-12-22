// Manage a live practice game (PLAN §10, first version: pitching changes).
// The simulator decides what is legal. This file sends orders and shows its answers.

// How long the game waits after a pitch before the next one, in seconds. It is
// the manager's chance to call time: longer when the next batter comes up.
export function nextWait(play) {
  const after = play.pitch?.after
  const sameBatter = after && (after.balls > 0 || after.strikes > 0) && !play.pitch.lineScore
  return sameBatter ? 0.8 : 2.4
}

// One live game. `ask` posts an action to the launcher. Every order names the
// number of plays seen, so a repeated one can never land on another pitch.
export function liveGame(ask, token, first) {
  // states[i] is what the manager knows after play i.
  const states = [first]
  // The game opens with its first pitch already played. Nobody had thrown one before it.
  const opening = { ...first, pitcher: { ...first.pitcher, pitches: 0, batters: 0, runs: 0 } }
  const latest = () => states.at(-1)
  let ended = false
  async function send(action, fields = {}) {
    game.busy = true
    try {
      return await ask(action, { token, at: latest().at, ...fields })
    } finally {
      game.busy = false
    }
  }
  const game = {
    busy: false,
    timeCalled: false,
    get over() {
      return latest().over
    },
    get state() {
      return latest()
    },
    // What he knew before play i began, so that nothing gives the play away.
    before: (i) => (i < 1 ? opening : states[Math.min(i, states.length) - 1]),
    async next() {
      const { play, state } = await send('next')
      states.push(state)
      return play
    },
    async changePitcher(player) {
      states[states.length - 1] = (await send('pitcher', { player })).state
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

export function managerPanel(root, { waiting, play, stop }) {
  const find = (id) => root.querySelector('#' + id)
  const line = find('manager-line'), button = find('call-time'), panel = find('manager-panel')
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
  function label() {
    button.textContent = live?.timeCalled ? 'Time after this pitch · Cancel' : 'Call time'
    button.hidden = !live || !panel.hidden
  }
  function close() {
    panel.hidden = true
    if (live) live.timeCalled = false
    label()
  }
  function draw(message) {
    const { pitcher, pen, stays, fielding } = live.state
    const status = node('p', message ?? stays ?? '', 'manager-status')
    status.setAttribute('role', 'status')
    const rows = pen.map((p) => {
      const row = node('div', null, 'pen-row')
      const text = node('div')
      text.append(node('strong', p.name), node('small', penLine(p)))
      const bring = action('Bring in', async () => {
        const game = live
        panel.inert = true
        try {
          await game.changePitcher(p.id)
          if (live === game) draw(p.name + ' is the new pitcher.')
        } catch (error) {
          if (live === game) draw(error.message)
        } finally {
          panel.inert = false
        }
      })
      bring.setAttribute('aria-label', 'Bring in ' + p.name)
      bring.disabled = !!stays
      row.append(text, bring)
      return row
    })
    const list = node('div', null, 'pen')
    list.append(...(rows.length ? rows : [node('div', 'No pitchers are left in the bullpen.')]))
    panel.replaceChildren(
      node('h2', 'Time'),
      node('div', (fielding ? 'Pitching now: ' : 'Your club is at bat. Your pitcher: ') + pitcherLine(pitcher)),
      node('small', count(pitcher.batters, 'batter') + ' faced · ' + count(pitcher.runs, 'run') + ' while he pitched'),
      status, list, action('Play ball', () => {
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
    open() {
      panel.hidden = false
      label()
      draw()
      panel.querySelector('.primary').focus()
    },
    // Play from anywhere else also ends the time-out.
    resume() {
      if (live && !panel.hidden) close()
    },
    toggle() {
      if (!live || button.hidden && panel.hidden) return
      if (!panel.hidden) {
        close()
        play()
      } else if (waiting() && !live.busy) {
        live.timeCalled = true
        stop()
        api.open()
      } else {
        live.timeCalled = !live.timeCalled
        label()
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
