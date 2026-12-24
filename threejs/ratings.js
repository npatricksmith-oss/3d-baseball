// The players' ratings in an exhibition game, shown or hidden with the Ratings button.
// The simulator sends every man's true abilities on the 20 to 80 scouting scale, where 50 is
// an average big leaguer. League recordings have none: a club only knows what its scouts say
// (scouting.js), and its cards use the same names for the skills.

export const GROUPS = [
  ['pitching', 'Pitching', {
    ArmSpeed: 'Velocity', Command: 'Control', SpinCapacity: 'Spin', Extension: 'Reach toward home',
    DeliveryTime: 'Quick to the plate', Stamina: 'Stamina',
  }],
  ['batting', 'Batting', {
    BatSpeed: 'Bat speed', BatControl: 'Contact', Timing: 'Timing', QuickHands: 'Quick swing',
    Adjustability: 'Adjusts mid-swing', Vision: 'Eyesight', SpinRecognition: 'Reads spin',
    Discipline: 'Strike judgment',
  }],
  ['running', 'Running', { Speed: 'Speed', Acceleration: 'Acceleration', JumpRead: 'Reads the pitcher' }],
  ['fielding', 'Fielding', {
    Reaction: 'First step', Anticipation: 'Anticipation', ReadSkill: 'Reads fly balls', Agility: 'Agility',
    Hands: 'Hands', ArmStrength: 'Arm strength', ArmAccuracy: 'Arm accuracy', Transfer: 'Quick release',
  }],
]

const PITCHES = {
  FF: 'four-seamer', SI: 'sinker', FC: 'cutter', SL: 'slider', ST: 'sweeper', SV: 'slurve',
  CU: 'curve', KC: 'knuckle curve', CH: 'changeup', FS: 'splitter',
}

export const STORAGE_KEY = '3d-baseball.ratings.v1'
const MPS_TO_MPH = 2.23694

// 6'2" 215 lb
export function bodyLine({ heightM, massKg }) {
  if (!(heightM > 0) || !(massKg > 0)) return ''
  const inches = Math.round(heightM / 0.0254)
  return `${Math.floor(inches / 12)}'${inches % 12}" ${Math.round(massKg * 2.20462)} lb`
}

// One man's ratings by group, in the order and words shown. `only` picks some of the groups.
export function ratingGroups(player, only = null) {
  return GROUPS.filter(([key]) => player[key] && (!only || only.includes(key))).map(([key, title, names]) => ({
    title,
    rows: Object.entries(names)
      .filter(([name]) => Number.isFinite(player[key][name]))
      .map(([name, label]) => ({
        label: name === 'ArmSpeed' && player.fastballMps
          ? `${label} (${Math.round(player.fastballMps * MPS_TO_MPH)} mph)` : label,
        grade: player[key][name],
      })),
  }))
}

// The men to show for a play: the fielder the close-up is on, then the pitcher and the batter.
export function menOf(play, byId, closeup = null) {
  const man = (agent) => {
    const actor = play.actors.find((a) => a.id === agent)
    return byId.get(actor?.playerId) ?? null
  }
  const fielder = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  const pitcher = fielder ? man(fielder.id) : null
  const role = Number(/^fielder-(\d)$/.exec(closeup ?? '')?.[1] ?? 0)
  const close = fielder && role > 1 ? man((fielder.id & ~127) | role) : null
  const batter = man(play.batter)
  return [
    close && { job: 'In the field', player: close, only: ['fielding', 'running'] },
    pitcher && { job: 'Pitching', player: pitcher, only: ['pitching'] },
    batter && { job: 'At bat', player: batter, only: ['batting', 'running'] },
  ].filter(Boolean)
}

function stored() {
  try {
    return globalThis.localStorage?.getItem(STORAGE_KEY) === 'on'
  } catch {
    return false
  }
}

function store(on) {
  try {
    globalThis.localStorage?.setItem(STORAGE_KEY, on ? 'on' : 'off')
  } catch {
    // Private windows may refuse. The button still works for this visit.
  }
}

function node(tag, text = '', className = '') {
  const el = document.createElement(tag)
  el.textContent = text
  if (className) el.className = className
  return el
}

function manCard({ job, player, only }) {
  const section = node('section')
  const facts = [player.position, '#' + player.number, bodyLine(player), player.age && 'age ' + player.age]
  section.append(node('small', [job, player.country].filter(Boolean).join(' · ')), node('h3', player.name), node('small', facts.filter(Boolean).join(' · ')))
  if (player.pitches?.length && (!only || only.includes('pitching')))
    section.append(node('small', player.pitches.map((code) => PITCHES[code] ?? code).join(', ')))
  for (const { title, rows } of ratingGroups(player, only)) {
    const table = node('dl')
    for (const { label, grade } of rows) {
      const tone = grade >= 60 ? 'good' : grade <= 40 ? 'poor' : ''
      const bar = node('span', '', 'bar ' + tone)
      bar.style.setProperty('--grade', (100 * (grade - 20)) / 60 + '%')
      bar.setAttribute('aria-hidden', 'true')
      table.append(node('dt', label), bar, node('dd', String(grade), tone))
    }
    section.append(node('h4', title), table)
  }
  return section
}

export function ratingsPanel(root, button) {
  let byId = null
  let on = stored()
  let tab = 'play'
  let picked = null
  let drawn = ''
  let men = []
  const tabs = node('nav')
  tabs.setAttribute('aria-label', 'Whose ratings')
  const body = node('div', '', 'ratings-body')
  for (const [key, label] of [['play', 'This at-bat'], ['0', 'Away'], ['1', 'Home']]) {
    const choice = node('button', label)
    choice.type = 'button'
    choice.dataset.tab = key
    choice.onclick = () => {
      tab = key
      picked = null
      draw()
    }
    tabs.append(choice)
  }
  root.replaceChildren(tabs, body)

  function draw() {
    root.hidden = !on || !byId
    button.setAttribute('aria-pressed', String(on))
    if (root.hidden) {
      drawn = ''
      return
    }
    // Redraw only when someone new is shown, so the list keeps its place while the game plays.
    const key = [tab, picked, ...(tab === 'play' ? men.map((m) => m.job + m.player.id) : [])].join('/')
    if (key === drawn) return
    drawn = key
    for (const choice of tabs.children) {
      if (choice.dataset.tab === tab) choice.setAttribute('aria-current', 'true')
      else choice.removeAttribute('aria-current')
    }
    body.scrollTop = 0
    if (tab === 'play') return body.replaceChildren(...men.map(manCard))
    const back = (id) => {
      picked = id
      draw()
    }
    if (picked != null) {
      const list = node('button', '‹ Whole team', 'man')
      list.type = 'button'
      list.onclick = () => back(null)
      return body.replaceChildren(list, manCard({ job: tab === '0' ? 'Away' : 'Home', player: byId.get(picked) }))
    }
    body.replaceChildren(...[...byId.values()].filter((p) => String(p.side) === tab).map((p) => {
      const row = node('button', '', 'man')
      row.type = 'button'
      row.append(node('b', p.position), node('span', p.name), node('small', bodyLine(p)))
      row.onclick = () => back(p.id)
      return row
    }))
  }

  function toggle() {
    on = !on
    store(on)
    draw()
  }
  button.onclick = toggle

  return {
    get available() {
      return !!byId
    },
    toggle,
    // The players of the recording now open, or nothing for one without ratings.
    load(players) {
      byId = Array.isArray(players) && players.length ? new Map(players.map((p) => [p.id, p])) : null
      button.hidden = !byId
      tab = 'play'
      picked = null
      men = []
      drawn = ''
      draw()
    },
    follow(play, closeup) {
      if (!byId) return
      men = menOf(play, byId, closeup)
      draw()
    },
  }
}
