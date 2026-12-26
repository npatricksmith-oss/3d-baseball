// The Tracking panel (#282): the measurements of the play on screen, each from the moment it is
// known, with a chart of how the pitcher's pitches move. The lines on the field are in tracking-lines.js.
import { formatPitchType } from './scoreboard.js'
import {
  FEET, INCHES, clockText, hitNumbers, pitchBefore, pitchNumbers, pitchPath, pitchesSoFar,
  routeNumbers, runnerSpeeds, swingNumbers, throwNumbers, tunnel,
} from './tracking.js'

export const STORAGE_KEY = '3d-baseball.tracking.v1'
const POSITIONS = ['', 'P', 'C', '1B', '2B', '3B', 'SS', 'LF', 'CF', 'RF']

const inches = (metres) => Math.round(metres * INCHES)

// "16 in up · 8 in toward third"
export function movementText({ up, across }) {
  const rise = inches(up), side = inches(across)
  return [
    rise ? `${Math.abs(rise)} in ${rise > 0 ? 'up' : 'down'}` : 'No rise or drop',
    side ? `${Math.abs(side)} in toward ${side > 0 ? 'first' : 'third'}` : 'straight',
  ].join(' · ')
}

const typeName = (type) => formatPitchType(type) || 'Pitch'

// A man by his name in the box score, or by his position in an older recording.
export function nameOf(play, id) {
  const actor = play.actors.find((a) => a.id === id)
  const men = (play.pitch?.box?.teams ?? []).flatMap((t) => [...t.batters, ...t.pitchers])
  const name = men.find((man) => man.id === actor?.playerId)?.name
  const position = actor?.fielding ? POSITIONS[id & 127] : ''
  return [position, name ?? (position ? '' : 'Runner')].filter(Boolean).join(' ')
}

// What is known at `t`, as sections of [label, value] rows, the newest first so that it is on top.
// `plays[index]` is `play` as recorded.
export function trackingAt(plays, index, play, t) {
  const pitch = pitchNumbers(play)
  if (!pitch || t < pitch.at) return null
  const seen = tunnel(play, pitchBefore(plays, index))
  const swing = swingNumbers(play)
  const hit = hitNumbers(play)
  const route = routeNumbers(play)
  const done = t >= Math.min(play.recordedEnd ?? play.duration, play.duration)
  const thrown = [{
    key: 'pitch',
    title: `${Math.round(pitch.mph)} mph ${typeName(pitch.type)}`,
    rows: [
      ['At the plate', `${Math.round(pitch.plateMph)} mph`],
      ...(pitch.spin ? [
        ['Spin', `${Math.round(pitch.spin.rpm)} rpm`],
        ['Active spin', `${Math.round(100 * pitch.spin.active)}%`],
        ['Spin axis', clockText(pitch.spin.tilt)],
      ] : []),
    ],
    spin: pitch.spin, move: pitch.move,
  }]
  if (seen) thrown.push({
    key: 'last',
    title: 'Against the last pitch',
    rows: [
      ['Looked the same for', `${Math.round((pitchPath(play).point(0).y - seen.split.y) * FEET)} ft`],
      ['Apart when he decides', `${inches(seen.decide)} in`],
      ['Apart at the plate', `${inches(seen.plate)} in`],
    ],
  })
  const sections = []
  if (swing && t >= swing.at) sections.push({
    key: 'swing',
    title: swing.missed ? 'Swing and miss' : 'Swing',
    rows: [
      ['Bat speed', `${Math.round(swing.mph)} mph`],
      ['Swing angle', angleText(swing.attack)],
      ['Bat head traveled', `${swing.feet.toFixed(1)} ft`],
    ],
  })
  if (hit && t >= hit.at) sections.unshift({
    key: 'hit',
    title: 'Off the bat',
    rows: [
      ['Exit speed', `${Math.round(hit.mph)} mph`],
      ['Launch angle', `${Math.round(hit.angle) || 0}°`],
      ...(t >= hit.landed && hit.hang >= 0.5 ? [
        [hit.caught ? 'Caught' : 'Came down', `${Math.round(hit.feet)} ft away`],
        ['Highest point', `${Math.round(hit.up)} ft`],
        ['In the air', `${hit.hang.toFixed(1)} s`],
      ] : []),
    ],
  })
  // One man can have two lines. His name is on the first.
  const field = []
  let last = route?.id
  if (route && t >= route.at && route.feet >= 3) field.push([nameOf(play, route.id), [
    `${Math.round(route.feet)} ft run`,
    route.direct && `${Math.round(100 * route.direct)}% straight`,
    route.speed >= 10 && `${route.speed.toFixed(1)} ft/s`,
  ].filter(Boolean).join(' · ')])
  if (hit) for (const { id, at, end, mph, feet } of throwNumbers(play)) {
    if (t < at) break
    const far = feet != null && t >= end ? ` · ${Math.round(feet)} ft` : ''
    field.push([field.length && id === last ? '' : nameOf(play, id), `throws ${Math.round(mph)} mph${far}`])
    last = id
  }
  if (field.length) sections.unshift({ key: 'field', title: 'In the field', rows: field })
  if (hit && done) {
    const runners = runnerSpeeds(play, t)
    if (runners.length) sections.unshift({
      key: 'runners', title: 'Top speed on the bases',
      rows: runners.map(({ id, speed }) => [nameOf(play, id), `${speed.toFixed(1)} ft/s`]),
    })
  }
  return [...sections, ...thrown]
}

function angleText(degrees) {
  const whole = Math.round(degrees)
  return whole ? `${Math.abs(whole)}° ${whole > 0 ? 'up' : 'down'}` : 'Level'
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

const SVG = 'http://www.w3.org/2000/svg'
function shape(tag, attributes = {}, ...children) {
  const el = document.createElementNS(SVG, tag)
  for (const [name, value] of Object.entries(attributes)) el.setAttribute(name, value)
  el.append(...children)
  return el
}
function figure(name, box, ...children) {
  return shape('svg', { viewBox: box, class: name, role: 'img' }, ...children)
}
const note = (text) => shape('title', {}, text)

// The ball as the pitcher sees it, with the line it turns around. The arrow shows where the spin
// pushes it: straight up at 12 o'clock.
function spinFigure({ tilt, active }) {
  const angle = tilt * 30
  const el = figure('track-spin', '-30 -30 60 60',
    note(`Spin axis ${clockText(tilt)} on a clock, as the pitcher sees it. The arrow shows where the spin pushes the ball. ${Math.round(100 * active)}% of the spin moves it.`),
    ...Array.from({ length: 12 }, (_, hour) =>
      shape('line', { x1: 0, y1: -28, x2: 0, y2: hour % 3 ? -26 : -24, transform: `rotate(${30 * hour})`, class: 'grid' })),
    shape('g', { transform: `rotate(${angle})` },
      shape('line', { x1: -21, y1: 0, x2: 21, y2: 0, class: 'axis' }),
      shape('circle', { r: 13, class: 'ball' }),
      shape('path', { d: 'M-8 -10.2Q0 -3 8 -10.2M-8 10.2Q0 3 8 10.2', class: 'seam' }),
      shape('path', { d: 'M0 -13V-20M-3.4 -18 0 -24 3.4 -18z', class: 'push' })))
  return el
}

// Every pitch he has thrown so far by how far its spin moved it, as the catcher sees it.
const REACH = 24 // in
function movementFigure(pitches) {
  const place = ({ move }) => [move.across, -move.up].map((m) => Math.max(-REACH, Math.min(REACH, m * INCHES)))
  const now = pitches.at(-1)
  const [x, y] = place(now)
  const el = figure('track-move', '-27 -27 54 54',
    ...[10, 20].map((r) => shape('circle', { r, class: 'grid' })),
    shape('path', { d: 'M-24 0H24M0 -24V24', class: 'grid' }),
    shape('text', { x: 0, y: 24, 'text-anchor': 'middle' }, '20 in'),
    shape('text', { x: -25, y: -0.8 }, '3B'),
    shape('text', { x: 25, y: -0.8, 'text-anchor': 'end' }, '1B'),
    ...pitches.slice(0, -1).map((pitch) => {
      const [cx, cy] = place(pitch)
      return shape('circle', { cx, cy, r: 1.3, class: 'other' },
        note(`${Math.round(pitch.mph)} mph ${typeName(pitch.type)}: ${movementText(pitch.move)}`))
    }),
    shape('circle', { cx: x, cy: y, r: 2, class: 'now' }, note(`This pitch: ${movementText(now.move)}`)))
  // One name for each kind of pitch, at the middle of its dots, where there is room for it.
  const kinds = Map.groupBy(pitches.filter((p) => p.type != null), (p) => p.type)
  const used = []
  // The name of this pitch goes first.
  for (const [type, some] of [...kinds].sort((a, b) => (b[0] === now.type) - (a[0] === now.type) || b[1].length - a[1].length)) {
    const middle = some.map(place).reduce(([a, b], [c, d]) => [a + c / some.length, b + d / some.length], [0, 0])
    const [cx, cy] = [Math.max(-17, Math.min(17, middle[0])), Math.max(-23, middle[1] - 3.4)]
    if (used.some(([a, b]) => Math.abs(a - cx) < 19 && Math.abs(b - cy) < 5)) continue
    used.push([cx, cy])
    el.append(shape('text', { x: cx, y: cy, 'text-anchor': 'middle', class: 'kind' }, typeName(type)))
  }
  return el
}

function node(tag, className, ...children) {
  const el = document.createElement(tag)
  if (className) el.className = className
  el.append(...children)
  return el
}

function draw({ key, title, rows, spin, move }, pitches) {
  const table = node('dl', '', ...rows.flatMap(([label, value]) => [node('dt', '', label), node('dd', '', value)]))
  const section = node('section', key, node('h3', '', title))
  if (spin) section.append(node('div', 'side', table, spinFigure(spin)))
  else section.append(table)
  if (move) section.append(
    node('h4', '', 'Moved by its spin'), node('p', '', movementText(move)), movementFigure(pitches))
  // The colors of the two lines on the field.
  if (key === 'last') section.append(
    node('p', 'legend', node('span', 'now', 'This pitch'), node('span', 'before', 'Last pitch')))
  return section
}

export function trackingPanel(root, button, changed) {
  let on = stored()
  let drawn = ''
  const show = () => {
    root.hidden = !on || !drawn
    button.setAttribute('aria-pressed', String(on))
  }
  return {
    get on() {
      return on
    },
    set(to) {
      if (on === to) return
      on = to
      store(on)
      show()
      changed(on)
    },
    toggle() {
      this.set(!on)
    },
    // Call every frame. `play` is plays[index] as it is staged.
    follow(plays, index, play, t) {
      if (!on || !play.pitch) {
        drawn = ''
        return show()
      }
      let at = index
      let sections = trackingAt(plays, index, play, t)
      // The numbers of the pitch before stay up until this one gets to the plate.
      if (!sections && index) {
        at = index - 1
        const last = plays[at]
        sections = trackingAt(plays, at, last, last.duration)
      }
      // Draw again only when a number comes up, so the panel stays where it was scrolled to.
      const key = [at, ...(sections ?? []).map((s) => [s.key, s.title, ...s.rows].join())].join('|')
      if (key === drawn) return
      const same = drawn.split('|')[0] === String(at)
      drawn = key
      const heading = node('h2', '', sections ? at === index ? 'This pitch' : 'Last pitch' : 'Tracking')
      const { scrollTop } = root
      root.replaceChildren(heading, ...(sections
        ? sections.map((s) => draw(s, s.move && pitchesSoFar(plays, at)))
        : [node('p', '', 'The numbers appear as the pitch gets to the plate.')]))
      root.scrollTop = same ? scrollTop : 0
      show()
    },
  }
}
