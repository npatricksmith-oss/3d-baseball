// Manage a live game, for practice or in the league (PLAN §10): pitchers, pinch players, fielders, walks, steal signs
// and other tactics, automatic stops, and time when the computer manages.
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
// `status`, and the simulator may have done what it was asked or not. A game that goes on after a
// stop brings what he knew before its `earlier` plays.
export function liveGame(ask, token, before, first, earlier = [], pitch, watching = false) {
  // states[i] is what the manager knows before play i, so the last one is about a play to come.
  const states = pitch?.takenBack && !first.at ? [first] : [...earlier, before, first]
  const latest = () => states.at(-1)
  // The answer to the last call for a pitch was lost, so that pitch may be waiting there, unseen.
  let pitchLost = false, orderLost = false, releasing, publishing
  let ended = null
  // The stops he has had already, by key.
  const seen = new Set()
  // The computer has just finished its inning, so the game is his again.
  const handedBack = () => states.length > 1 && latest().auto === 'off' && states.at(-2).auto === 'inning'
    ? [{ key: 'back:' + latest().at, text: 'You manage your club again.' }] : []
  async function send(action, fields = {}) {
    game.busy = true
    try {
      if (watching) throw new Error('Take control first.')
      const reply = await ask(action, { token, ...fields })
      if (reply.pitch) pitch = reply.pitch
      return reply
    } finally {
      game.busy = false
    }
  }
  const game = {
    watching,
    get pitch() { return pitch },
    busy: watching,
    timeCalled: false,
    // The menu is open before the newest pitch, which is computed but not seen yet.
    early: false,
    // An order took that pitch back. The next one replaces it.
    takenBack: pitch?.takenBack ?? false,
    // Playback must wait both for lost decisions and for permission to
    // show this delivery. An order in the setup does not publish the pitch.
    get unsure() { return orderLost || !!pitch && (watching ? !pitch.shown : pitch.canTakeBack) },
    get over() {
      return pitch?.over ?? latest().over
    },
    get state() {
      return game.early && !game.takenBack && (pitch?.canTakeBack ?? true) ? states.at(-2) : latest()
    },
    // Why the game should stop here for him, or null. `all` also gives the important moments.
    stop(all = true) {
      if (watching || game.over) return null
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
      await game.checkOrder()
      if (game.unsure && !watching) {
        releasing ??= send('release', { at: pitch.at, stamp: pitch.stamp })
          .finally(() => { releasing = null })
        await releasing
      }
    },
    // Do not stall play for the spectator update or let a late acknowledgement
    // overwrite the next pitch. Release already made this pitch irrevocable.
    shown() {
      if (!pitch || watching || pitch.shown || pitch.takenBack || publishing === pitch.stamp) return
      const { at, stamp } = pitch
      publishing = stamp
      return ask('show', { token, at, stamp }).then(reply => {
        if (pitch.stamp === stamp) pitch = reply.pitch
      }).catch(() => { if (publishing === stamp) publishing = null })
    },
    async checkOrder() {
      if (!orderLost) return
      const { state } = await send('look', { at: latest().at })
      if (state.at === latest().at - 1) {
        states.pop()
        game.takenBack = true
      }
      // One pitch ahead is a pitch whose answer was lost. `next` still gets it.
      if (state.at === latest().at) states[states.length - 1] = state
      orderLost = false
    },
    async next() {
      await game.checkOrder()
      const { play, state } = await send('next', { at: latest().at }).catch((error) => {
        pitchLost = !error.status
        throw error
      })
      pitchLost = false
      game.takenBack = false
      game.release = play?.ball?.[0][0]
      states.push(state)
      return play
    },
    // An order: 'pitcher', 'hitter', 'runner', 'fielder', 'switch', 'walk', 'sign', 'tactic', 'throw',
    // 'warm', 'sit', 'visit' or 'auto'. A refused one changes nothing.
    async order(action, fields) {
      let state, early
      try {
        await game.checkOrder()
        early = game.early && !game.takenBack && (pitch?.canTakeBack ?? true)
        const takeBack = early || pitchLost
        ;({ state } = await send(action, { at: early ? game.state.at : latest().at, ...fields, ...(takeBack && { takeBack }) }))
      } catch (error) {
        if (error.status) throw error
        orderLost = true
        await game.checkOrder().catch(() => {})
        throw new Error(orderLost ? 'No answer from the game. Try again.'
          : 'The answer to your order was lost. This menu shows the game as it is now.')
      }
      pitchLost = false
      if (early) {
        states.pop()
        game.takenBack = true
      }
      states[states.length - 1] = state
    },
    // Dropping a view (including a failed replay check) never tells the
    // simulator to quit. Only a confirmed exit via Back to Hub does that.
    end(leave = false) {
      if (!leave) return
      return ended ??= ask('end', { token }).catch(() => ask('end', { token })).then(
        () => true,
        () => { ended = null; return false },
      )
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

// How a reliever's warm-up stands. `wait` is the pitches of the game until he is ready.
export function warmLine({ throwing, wait }) {
  return throwing ? 'Ready in about ' + count(wait, 'pitch') : wait ? 'Not warm' : 'Ready'
}

// Who is ready or warming up, for the line on the field.
export function warmNames(pen) {
  const names = (found) => pen.filter(found).map(({ name }) => name).join(' and ')
  const ready = names((p) => !p.wait), throwing = names((p) => p.throwing)
  return [ready && 'Ready: ' + ready, throwing && 'Warming up: ' + throwing].filter(Boolean).join(' · ')
}

// Who is warming up or ready for the other club, by the hand he throws with: that is what
// anyone in the park can see. `pen` is missing in a game that an older simulator plays.
export function theirPenLine(pen) {
  const names = (hands) => ['L', 'R'].flatMap((hand) => {
    const n = hands.filter((h) => h === hand).length, one = hand === 'L' ? 'lefty' : 'righty'
    return n ? [n === 1 ? 'a ' + one : (n === 2 ? 'two ' : n + ' ') + one.slice(0, -1) + 'ies'] : []
  }).join(' and ')
  return [['Warming up for them: ', pen?.warming], ['Ready for them: ', pen?.ready]]
    .filter(([, hands]) => hands?.length).map(([text, hands]) => text + names(hands)).join(' · ')
}

export function penLine({ role, throws, condition, yesterday, ...warmth }) {
  return [warmLine(warmth), role, throws === 'L' ? 'Left-handed' : 'Right-handed', condition]
    .concat(yesterday ? 'threw ' + count(yesterday, 'pitch') + ' yesterday' : []).join(' · ')
}

const positions = ['P', 'C', '1B', '2B', '3B', 'SS', 'LF', 'CF', 'RF']

// A fielder in the menu. He may play away from his own position.
export function fielderLine({ at, position, glove, speed }) {
  return (at && positions[at - 1] !== position ? ['Usually ' + position] : []).concat(glove, speed).join(' · ')
}

const baseName = ['', 'first', 'second', 'third'], shortBase = ['', '1st', '2nd', '3rd']

export function playerLine({ position, bats, bat, speed }) {
  const side = { L: 'Bats left', R: 'Bats right', S: 'Switch hitter' }[bats]
  return [position, side, bat, speed].join(' · ')
}

export function managerPanel(root, { open, play, conditions, onHitter }) {
  const find = (id) => root.querySelector('#' + id)
  const line = find('manager-line'), button = find('manager-open'), panel = find('manager-panel')
  let live = null, notice = null, shown
  // Stops the skip that is on its way, while there is one.
  let stopSkip = null
  // The open list: tactics, and pitchers or fielders in the field, or the bench at bat. Then
  // the position that gets a new fielder.
  let tab = null, changing = null
  const NO_PEN = 'No pitchers are left in the bullpen.'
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
    const options = panel.querySelector('details')
    if (options) options.open = false
    if (live) live.timeCalled = live.early = false
    label()
  }
  // Send an order, then show the new state with `done`, or say why it was refused.
  async function send(action, fields, done, then = draw) {
    const game = live
    panel.inert = true
    panel.setAttribute('aria-busy', 'true')
    try {
      await game.order(action, fields)
      changing = null
      if (live === game) {
        if (action === 'hitter' && game.takenBack) onHitter?.(game.state.batter)
        then(done)
      }
    } catch (error) {
      if (live === game) draw(error.message, true)
    } finally {
      panel.inert = false
      panel.setAttribute('aria-busy', 'false')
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
  function named(label, title, click, question) {
    const el = action(label, question ? () => {
      if (confirm(question)) click()
    } : click)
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
    if (name === 'List') el.className += ' manager-tabs'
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
  const show = (next) => () => {
    tab = next
    changing = null
    draw()
    panel.querySelector('.manager-tabs')?.querySelector('[aria-pressed="true"]')?.focus()
  }
  // What My club can be told to do, as [word, button, what the menu then says].
  const TOLD = {
    pitching: ['Pitching', [
      ['normal', 'Normal', 'Your pitcher decides how to pitch to him.'],
      ['attack', 'Throw strikes', 'Your pitcher throws more strikes to this batter. A walk is less likely, but the pitches are easier to hit.'],
      ['around', 'Pitch around', 'Your pitcher gives this batter little to hit. A walk is likely.'],
    ]],
    infield: ['Infield', [
      ['normal', 'Normal', 'Your infield plays its usual positions.'],
      ['in', 'In', 'Your infield plays in for this half-inning, to throw a runner out at home. More ground balls get through.'],
      ['corners', 'Corners', 'Your first and third basemen play in for this half-inning.'],
      ['bunt', 'For a bunt', 'Your first and third basemen play close in for this half-inning, for a bunt. Hard ground balls get past them.'],
      ['lines', 'Lines', 'Your first and third basemen guard the lines for this half-inning, against a double.'],
      ['shift', 'Shift', 'Three infielders play on the side where each batter pulls the ball, for this half-inning.'],
    ]],
    outfield: ['Outfield', [
      ['normal', 'Normal', 'Your outfield plays at its usual depth.'],
      ['shallow', 'Shallow', 'Your outfield plays shallow for this half-inning. More balls can go over it.'],
      ['deep', 'Deep', 'Your outfield plays deep for this half-inning. More short hits can fall in front of it.'],
    ]],
    batting: ['Batter', [
      ['normal', 'Normal', 'The batter decides when to swing.'],
      ['take', 'Take', 'The batter does not swing at the next pitch.'],
      ['patient', 'Be patient', 'The batter swings only at good pitches in this at-bat.'],
      ['protect', 'Protect', 'The batter also swings at close pitches in this at-bat, so as not to strike out looking.'],
      ['sacrifice', 'Sacrifice bunt', 'The batter bunts at strikes in this at-bat to move the runners. A foul bunt with two strikes is an out.'],
      ['bunt', 'Bunt for a hit', 'The batter bunts at strikes in this at-bat and tries to beat the throw. A foul bunt with two strikes is an out.'],
    ]],
    running: ['On a hit', [
      ['normal', 'Normal', 'Your runners take an extra base when it looks safe.'],
      ['careful', 'Careful', 'Your runners take fewer chances until you change this.'],
      ['bold', 'Bold', 'Your runners take more chances until you change this.'],
    ]],
  }
  // One thing to decide, with a button for each answer.
  function ask(text, entries, on) {
    const el = node('div', null, 'tactic')
    el.append(node('small', text), choices(text, entries, on))
    // Touch users cannot hover over disabled signs to find out why.
    const reasons = new Set(entries.map(([, , , reason]) => reason).filter(Boolean))
    for (const reason of reasons) el.append(node('small', reason, 'unavailable'))
    return el
  }
  function tell(about, now) {
    const [text, entries] = TOLD[about]
    return ask(text, entries.map(([value, name, done]) =>
      [value, name, () => send('tactic', { about, tell: value }, done)]), now[about])
  }
  function fieldTactics({ tactics, throws, throwTo }) {
    const to = (base, text, done, no) => [base, text, () => send('throw', { base }, done), no]
    const before = throws.length ? [ask('Throw', [
      to(0, 'Normal', 'Your pitcher decides when to throw to a base.'),
      ...throws.map(({ base, no }) => to(base, shortBase[base],
        'Your pitcher throws to ' + baseName[base] + ' before he pitches.', no)),
    ], throwTo)] : []
    return stack(tell('pitching', tactics), ...before, tell('infield', tactics), tell('outfield', tactics))
  }
  function stack(...parts) {
    const el = node('div', null, 'tactics')
    el.append(...parts)
    return el
  }
  function fielders({ field, bench }) {
    if (changing == null) return [list(field.map((p) => row(positions[p.at - 1] + ' · ' + p.name, fielderLine(p),
      named('Change', 'Change ' + p.name + ' at ' + positions[p.at - 1], () => {
        changing = p.at
        draw()
        panel.querySelector('.manager-tabs')?.querySelector('[aria-pressed="true"]')?.focus()
      }))))]
    const out = field.find((p) => p.at === changing), place = positions[changing - 1]
    const el = list([
      ...bench.map((p) => row(p.name, ['Bench', p.position, fielderLine(p)].join(' · '),
        named('Bring in', 'Bring in ' + p.name + ' at ' + place, () =>
          send('fielder', { player: p.id, position: out.at }, p.name + ' takes over at ' + place + '.'),
          'Replace ' + out.name + ' with ' + p.name + ' at ' + place + '?'))),
      ...field.filter((p) => p !== out).map((p) => row(p.name, ['Now ' + positions[p.at - 1], fielderLine(p)].join(' · '),
        named('Swap', 'Swap ' + p.name + ' and ' + out.name, () =>
          send('switch', { player: p.id, position: out.at }, p.name + ' and ' + out.name + ' change places.')))),
    ])
    const head = row('Who plays ' + place + ' for ' + out.name + '?', fielderLine(out), action('Back', () => {
      changing = null
      draw()
    }))
    return [head, el]
  }
  function fieldingOrders(state) {
    const { pitcher, pen, stays, batter, noWalk, visits, noVisit } = state
    const rows = pen.map((p) => {
      const bring = named('Bring in', 'Bring in ' + p.name, () =>
        send('pitcher', { player: p.id }, p.name + ' is the new pitcher.' +
          (p.wait ? ' He is not fully warm, so he may be wild at first.' : '')),
        'Replace ' + pitcher.name + ' with ' + p.name + '?' + (p.wait ? ' He is not fully warm.' : ''))
      bring.disabled = !!stays
      return row(p.name, penLine(p), ...warmUp(p), bring)
    })
    const visit = named('Mound visit', 'Visit the mound, ' + count(visits, 'visit') + ' left', () =>
      send('visit', {}, 'Your coach visits the mound. The bullpen gets half a minute more. ' +
        count(visits - 1, 'visit') + ' left.'))
    visit.disabled = !!noVisit
    visit.title = noVisit ?? 'Gives your bullpen half a minute more. ' + count(visits, 'visit') + ' left'
    const walk = named('Walk him', 'Walk ' + batter.name + ' on purpose', () =>
      send('walk', { batter: batter.id }, batter.name + ' goes to first on an intentional walk.'),
      'Send ' + batter.name + ' to first on an intentional walk?')
    walk.disabled = !!noWalk
    walk.title = noWalk ?? 'Give him first base without a pitch'
    return [
      choices('List', [['pitchers', 'Pitchers', show('pitchers')], ['fielders', 'Fielders', show('fielders')],
        ['tactics', 'Tactics', show('tactics')]], tab),
      tab === 'tactics' ? node('div', 'Pitching now: ' + pitcherLine(pitcher))
        : row('Pitching now: ' + pitcher.name, [count(pitcher.pitches, 'pitch'), pitcher.condition,
          count(pitcher.batters, 'batter') + ' faced', count(pitcher.runs, 'run')].join(' · '), visit),
      noVisit && tab !== 'tactics' ? node('small', noVisit, 'unavailable') : '',
      row('At bat: ' + batter.name, playerLine(batter), walk),
      noWalk ? node('small', noWalk, 'unavailable') : '',
      ...(tab === 'fielders' ? fielders(state) : [tab === 'tactics' ? fieldTactics(state) : list(rows, NO_PEN)]),
    ]
  }
  function warmUp(p) {
    if (p.throwing) return [named('Stop', 'Stop the warm-up of ' + p.name, () =>
      send('sit', { player: p.id }, p.name + ' sits down.'))]
    return p.wait ? [named('Warm up', 'Warm up ' + p.name, () =>
      send('warm', { player: p.id }, p.name + ' starts to throw. He is ready in about ' + count(p.wait, 'pitch') + '.'))] : []
  }
  function battingOrders({ batter, runners, bench, sign, noSteal, tactics, pen }) {
    const give = (value, text, done, off) => [value, text, () => send('sign', { sign: value }, done), off]
    const signs = ask('Steal', [
      give('free', 'Normal', 'Your runners decide when to steal.'),
      give('steal', 'Steal', 'Your runners go on the next pitch.', noSteal),
      give('hitrun', 'Hit and run', 'Your runners go on the next pitch, and the batter swings at it.', noSteal),
      give('hold', 'Hold', 'Your runners do not steal until you change the sign.'),
    ], sign)
    const rows = bench.map((p) => row(p.name, playerLine(p),
      named('Bat', p.name + ' bats for ' + batter.name, () =>
        send('hitter', { player: p.id }, p.name + ' bats for ' + batter.name + '.'),
        'Send ' + p.name + ' to bat for ' + batter.name + '?'),
      ...runners.map((r) => named('Run ' + shortBase[r.base], p.name + ' runs for ' + r.name, () =>
        send('runner', { player: p.id, base: r.base }, p.name + ' runs for ' + r.name + '.'),
        'Send ' + p.name + ' to run for ' + r.name + '?'))))
    return [
      choices('List', [['tactics', 'Tactics', show('tactics')], ['bench', 'Bench', show('bench')],
        ['pitchers', 'Pitchers', show('pitchers')]], tab),
      node('div', 'At bat: ' + batter.name),
      node('small', playerLine(batter)),
      tab === 'bench' ? list(rows, 'No players are left on your bench.')
        : tab === 'pitchers' ? list(pen.map((p) => row(p.name, penLine(p), ...warmUp(p))), NO_PEN)
        : stack(signs, tell('batting', tactics), tell('running', tactics)),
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
  function draw(message, failed = false) {
    const { state } = live
    if (!(state.fielding ? ['pitchers', 'fielders', 'tactics'] : ['tactics', 'bench', 'pitchers']).includes(tab)) {
      tab = state.fielding ? 'pitchers' : 'tactics'
    }
    const restriction = state.fielding && tab === 'pitchers' && state.auto === 'off' ? state.stays : null
    const status = node('p', [message, restriction].filter(Boolean).join(' '), 'manager-status')
    status.setAttribute('role', failed ? 'alert' : 'status')
    const heading = node('h2', 'Manager')
    heading.append(node('small', state.auto !== 'off' ? 'Computer managing' : state.fielding ? 'Defense' : 'Offense'))
    const weather = conditions?.()
    if (weather) heading.append(node('span', weather, 'manager-conditions'))
    const settings = node('div', null, 'settings')
    settings.append(setting('stops', 'Stop at important moments'), setting('coach', 'Bench coach'))
    const parts = []
    const footer = node('div', null, 'manager-footer')
    if (state.auto !== 'off') {
      parts.push(node('div', 'The computer manages your club ' + (state.auto === 'end' ? 'to the end of the game.' : 'for this inning.')),
        status, action('Take over', () => send('auto', { until: 'off' }, 'You manage your club again.')))
    } else {
      const [tabs, now, about, ...orders] = (state.fielding ? fieldingOrders : battingOrders)(state)
      const summary = node('div', null, 'manager-summary')
      const theirs = theirPenLine(state.theirPen)
      summary.append(now, about, ...onBase(state))
      if (!state.fielding && state.pitcher) summary.append(node('small', 'Your pitcher: ' + pitcherLine(state.pitcher)))
      if (theirs) summary.append(node('small', theirs))
      const coach = wants.coach && state.advice ? [node('p', 'Bench coach: ' + state.advice, 'coach')] : []
      parts.push(tabs, status, summary, ...coach, ...orders)
      const options = node('details')
      options.open = !!panel.querySelector('details')?.open
      options.append(node('summary', 'Coach & auto'), computer(), settings)
      footer.append(options)
    }
    footer.append(action('Play ball', () => {
      close()
      play()
    }, 'primary'))
    const body = node('div', null, 'manager-body')
    body.append(...parts)
    panel.replaceChildren(heading, body, footer)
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
      live.early = early && (live.pitch?.canTakeBack ?? true)
      tab = null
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
      if (!live || live.watching || button.hidden && panel.hidden) return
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
      button.toggleAttribute('data-skipping', !!stop)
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
      if (live.watching) return live.follow(done)
      // Only the end of the last play gives away that the game is over.
      button.hidden = !panel.hidden || (live.over && done)
      const state = live.before(index)
      // Only changes and actionable notices belong beside the Manager button.
      const text = notice?.index === index ? 'Now pitching: ' + notice.name
        : [state.auto !== 'off' && 'The computer manages', warmNames(state.pen), theirPenLine(state.theirPen)]
            .filter(Boolean).join(' · ')
      if (text !== shown) line.textContent = shown = text
    },
  }
  button.onclick = () => api.toggle()
  return api
}
