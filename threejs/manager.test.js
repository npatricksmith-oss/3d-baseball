import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fielderLine, liveGame, managerMoment, managerPanel, newPitcher, nextWait, penLine, pitcherLine, playerLine } from './manager.js'

const state = (at, name, over = false) => ({ at, over, pitcher: { name } })

test('each order names the pitch it was made for', async () => {
  const sent = []
  const answers = [
    { play: { n: 2 }, state: state(2, 'Starter') },
    { state: state(2, 'Reliever') },
    { play: { n: 3 }, state: state(3, 'Reliever', true) },
  ]
  const game = liveGame(async (action, fields) => {
    sent.push([action, fields])
    return answers.shift()
  }, 'key', state(0, 'Starter'), state(1, 'Starter'))
  assert.deepEqual(await game.next(), { n: 2 })
  await game.order('pitcher', { player: 7 })
  assert.equal(game.state.pitcher.name, 'Reliever')
  assert.equal(game.over, false)
  await game.next()
  assert.equal(game.over, true)
  assert.deepEqual(sent, [
    ['next', { token: 'key', at: 1 }],
    ['pitcher', { token: 'key', at: 2, player: 7 }],
    ['next', { token: 'key', at: 2 }],
  ])
  assert.equal(game.before(0).at, 0)
  // During play 2 the manager still sees what he knew before it.
  assert.deepEqual([0, 1, 2].map((i) => game.before(i).pitcher.name), ['Starter', 'Starter', 'Reliever'])
})

test('an order before the pitch takes it back once, and a refused one leaves it', async () => {
  const sent = []
  const answers = [
    new Error('Your pitcher must stay in.'),
    { state: state(0, 'Reliever') },
    { state: state(0, 'Closer') },
    { play: { n: 1 }, state: state(1, 'Closer') },
  ]
  const game = liveGame(async (action, { at, takeBack }) => {
    sent.push([action, at, takeBack])
    const answer = answers.shift()
    if (answer instanceof Error) throw answer
    return answer
  }, 'key', state(0, 'Starter'), state(1, 'Starter', true))
  game.early = true
  assert.equal(game.state.at, 0)
  await assert.rejects(game.order('pitcher', { player: 7 }), /must stay in/)
  assert.deepEqual([game.takenBack, game.over, game.state.at], [false, true, 0])
  await game.order('pitcher', { player: 8 })
  assert.deepEqual([game.takenBack, game.over, game.state.pitcher.name], [true, false, 'Reliever'])
  await game.order('pitcher', { player: 9 })
  game.early = false
  assert.deepEqual(await game.next(), { n: 1 })
  assert.equal(game.takenBack, false)
  assert.deepEqual([0, 1].map((i) => game.before(i).pitcher.name), ['Closer', 'Closer'])
  assert.deepEqual(sent, [['pitcher', 0, true], ['pitcher', 0, true], ['pitcher', 0, undefined], ['next', 0, undefined]])
})

test('the manager may act whenever the ball is not in play', () => {
  const play = { ball: [[0, [0, 1, 0]]], duration: 5 }
  assert.deepEqual([-Infinity, -0.01, 0, 4.9, 5].map((t) => managerMoment(play, t)),
    ['before', 'before', null, null, 'after'])
})

test('a refused order changes nothing and the game can go on', async () => {
  const game = liveGame(async () => { throw new Error('Your pitcher must stay in.') }, 'key', state(0, 'Starter'), state(1, 'Starter'))
  await assert.rejects(game.order('pitcher', { player: 7 }), /must stay in/)
  assert.equal(game.state.pitcher.name, 'Starter')
  assert.equal(game.busy, false)
})

test('leaving ends the game once', () => {
  const sent = []
  const game = liveGame(async (action) => { sent.push(action) }, 'key', state(0, 'Starter'), state(1, 'Starter'))
  game.end()
  game.end()
  assert.deepEqual(sent, ['end'])
})

test('a new pitcher is compared with the last one on his own side', () => {
  const play = (top, pitcher) => ({ pitch: { pitcher, before: { top } } })
  const plays = [play(true, 'Home A'), play(false, 'Away A')]
  assert.equal(newPitcher(plays), null)
  assert.equal(newPitcher([...plays, play(true, 'Home A')]), null)
  assert.equal(newPitcher([...plays, play(true, 'Home B')]), 'Home B')
})

test('there is more time before a new batter, and the words fit one or many', () => {
  const play = (balls, strikes, lineScore) => ({ pitch: { after: { balls, strikes }, lineScore } })
  assert.ok(nextWait(play(0, 0)) > nextWait(play(1, 0)))
  assert.equal(nextWait(play(1, 2, {})), nextWait(play(0, 0)))
  assert.equal(pitcherLine({ name: 'A', pitches: 1, condition: 'Fresh' }), 'A · 1 pitch · Fresh')
  assert.equal(penLine({ role: 'Long', throws: 'L', condition: 'Working', yesterday: 12 }),
    'Long · Left-handed · Working · threw 12 pitches yesterday')
  assert.equal(playerLine({ position: 'CF', bats: 'S', bat: 'Quick bat', speed: 'Fast' }),
    'CF · Switch hitter · Quick bat · Fast')
})

test('the game stops once for each important moment, and always when the computer hands it back', async () => {
  const at = (n, auto, ...keys) => ({ state: { at: n, over: false, auto, stops: keys.map((key) => ({ key, text: key + '.' })) } })
  const answers = [at(2, 'off', 'half:2:0', 'tired:7'), at(3, 'off', 'half:2:0'), at(3, 'inning'), at(4, 'inning'), at(5, 'off', 'half:3:0')]
  const game = liveGame(async () => answers.shift(), 'key', at(0, 'off').state, at(1, 'off').state)
  assert.equal(game.stop(), null)
  await game.next()
  assert.equal(game.stop(), 'half:2:0. tired:7.')
  assert.equal(game.stop(false), null)
  game.managed()
  assert.equal(game.stop(), null)
  await game.next()
  assert.equal(game.stop(), null, 'the same half-inning')
  await game.order('auto', { until: 'inning' })
  await game.next()
  assert.equal(game.stop(), null)
  await game.next()
  assert.equal(game.stop(false), 'You manage your club again.')
  assert.equal(game.stop(), 'You manage your club again. half:3:0.')
  game.managed()
  assert.equal(game.stop(), null)
})

test('a fielder away from his own position says so', () => {
  const about = { position: 'SS', glove: 'Good range', speed: 'Fast' }
  assert.equal(fielderLine({ at: 6, ...about }), 'Good range · Fast')
  assert.equal(fielderLine({ at: 4, ...about }), 'Usually SS · Good range · Fast')
  assert.equal(fielderLine(about), 'Good range · Fast')
})

function fakeNode(tag) {
  const el = {
    tagName: tag.toUpperCase(),
    className: '',
    textContent: '',
    hidden: false,
    attrs: {},
    children: [],
    append(...nodes) { this.children.push(...nodes) },
    replaceChildren(...nodes) { this.children = [...nodes] },
    setAttribute(name, value) { this.attrs[name] = String(value) },
    focus() { el.focused = true },
    querySelector(selector) {
      const match = (node) => {
        if (typeof node !== 'object' || !node) return false
        if (selector.startsWith('#')) return node.id === selector.slice(1)
        if (selector.startsWith('.')) return node.className.split(/\s+/).includes(selector.slice(1))
        const attr = selector.match(/^\[([^=]+)="([^"]*)"\]$/)
        if (attr) return node[attr[1]] === attr[2] || node.attrs[attr[1]] === attr[2]
        return node.tagName === selector.toUpperCase()
      }
      const walk = (nodes) => {
        for (const child of nodes) {
          if (match(child)) return child
          if (child?.children) {
            const found = walk(child.children)
            if (found) return found
          }
        }
        return null
      }
      return walk(this.children)
    },
  }
  return el
}

test('managerPanel keeps controls and Play ball in a separate footer outside the scrolling body (#732)', () => {
  const previousDocument = globalThis.document
  globalThis.document = { createElement: fakeNode }
  try {
    const root = fakeNode('aside')
    const line = Object.assign(fakeNode('div'), { id: 'manager-line' })
    const openBtn = Object.assign(fakeNode('button'), { id: 'manager-open' })
    const panel = Object.assign(fakeNode('div'), { id: 'manager-panel', hidden: true })
    root.append(line, openBtn, panel)

    const sampleState = {
      at: 0,
      over: false,
      auto: 'off',
      fielding: true,
      pitcher: { id: 1, name: 'Starter', pitches: 0, condition: 'Fresh', batters: 0, runs: 0 },
      batter: { id: 2, name: 'Hitter', position: '1B', bats: 'L', bat: 'Quick bat', speed: 'Average speed' },
      runners: [],
      pen: [
        { id: 3, name: 'Reliever A', role: 'Closer', throws: 'R', condition: 'Fresh', yesterday: 0 },
        { id: 4, name: 'Reliever B', role: 'Setup', throws: 'L', condition: 'Fresh', yesterday: 0 },
      ],
      field: [
        { id: 5, at: 2, name: 'Catcher', position: 'C', glove: 'Steady glove', speed: 'Slow' },
        { id: 6, at: 6, name: 'Shortstop', position: 'SS', glove: 'Plus range', speed: 'Fast' },
      ],
      bench: [
        { id: 7, name: 'Reserve', position: 'IF', bats: 'R', bat: 'Contact bat', glove: 'Good range', speed: 'Fast' },
      ],
      stays: 'Your pitcher must stay in.',
      noWalk: null,
      advice: null,
      stops: [],
    }

    const ui = managerPanel(root, { open: () => true, play: () => {} })
    const checkStructure = (label, expectFooterSettings = true) => {
      assert.equal(panel.children.length, 3, `${label}: expected heading, body, footer`)
      const [heading, body, footer] = panel.children
      assert.equal(heading.tagName, 'H2', `${label}: first child is heading`)
      assert.equal(body.className, 'manager-body', `${label}: second child is scrolling body`)
      assert.equal(footer.className, 'manager-footer', `${label}: third child is pinned footer`)
      assert.ok(footer.querySelector('.primary'), `${label}: Play ball sits inside footer`)
      assert.equal(body.querySelector('.primary'), null, `${label}: Play ball is not inside scrolling body`)
      if (expectFooterSettings) {
        assert.ok(body.children.some((c) => c.className === 'pen'), `${label}: .pen is a direct child of .manager-body`)
        assert.ok(footer.querySelector('.computer'), `${label}: computer controls sit in footer`)
        assert.ok(footer.querySelector('.settings'), `${label}: checkboxes sit in footer`)
        assert.ok(footer.querySelector('[name="stops"]'), `${label}: stops checkbox in footer`)
        assert.ok(footer.querySelector('[name="coach"]'), `${label}: coach checkbox in footer`)
        assert.equal(body.querySelector('.settings'), null, `${label}: checkboxes are not inside scrolling body`)
      }
    }

    // 1. Pitchers tab
    const pitchingGame = liveGame(async () => ({ state: sampleState }), 'tok', sampleState, sampleState)
    ui.show(pitchingGame)
    ui.open(false)
    checkStructure('pitchers tab')

    // 2. Fielders tab
    const fieldersBtn = panel.children[1].querySelector('.signs').children[1]
    fieldersBtn.onclick()
    checkStructure('fielders tab')

    // 3. Fielders -> Change subview (.pen still direct child of .manager-body)
    const changeBtn = panel.children[1].querySelector('.pen').children[0].querySelector('.pen-actions').children[0]
    changeBtn.onclick()
    checkStructure('fielders change subview')

    // 4. Batting view
    const battingState = { ...sampleState, fielding: false, sign: 'free', noSteal: null }
    const battingGame = liveGame(async () => ({ state: battingState }), 'tok', battingState, battingState)
    ui.show(battingGame)
    ui.open(false)
    checkStructure('batting view')

    // 5. Computer-managed view
    const autoState = { ...sampleState, auto: 'inning' }
    const autoGame = liveGame(async () => ({ state: autoState }), 'tok', autoState, autoState)
    ui.show(autoGame)
    ui.open(false)
    checkStructure('computer-managed view', false)
  } finally {
    globalThis.document = previousDocument
  }
})

test('manager panel CSS pins footer via flex layout instead of sticky overlay (#732)', () => {
  const css = readFileSync(new URL('./style.css', import.meta.url), 'utf8')
  const block = (selector) => {
    const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    const match = css.match(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`))
    assert.ok(match, `missing CSS rule for ${selector}`)
    return match[1]
  }
  assert.doesNotMatch(block('#manager .primary'), /position\s*:\s*sticky/, 'Play ball must not use sticky overlay')
  assert.doesNotMatch(block('#manager-panel'), /overflow-y\s*:\s*auto/, 'panel container must not scroll over footer')
  assert.match(block('#manager .manager-body'), /overflow-y\s*:\s*auto/, 'manager-body owns scrolling')
  assert.match(block('#manager .manager-footer'), /flex\s*:\s*none/, 'manager-footer stays pinned')
})
