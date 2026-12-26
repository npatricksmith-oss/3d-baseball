// The League Hub's statistics (#290): the season tables, the leaders and a player's page. Every
// figure is the league statistics engine's (docs/stats-engine-spec.md); this file picks the
// columns and writes the numbers.
import { formatInnings } from './box-score.js'

const DASH = '—'
const known = (value) => typeof value === 'number' && Number.isFinite(value)

// How a number is written: whole, with a fixed number of decimals, as an average (.284, but
// 1.024) or as innings (22 outs is 7.1).
const whole = { show: (v) => String(Math.round(v)), file: (v) => v }
const fixed = (digits) => ({
  show: (v) => v.toFixed(digits).replace(/^-(?=[0.]+$)/, ''),
  file: (v) => Number(v.toFixed(digits)),
})
const average = { show: (v) => v.toFixed(3).replace(/^0/, ''), file: (v) => Number(v.toFixed(3)) }
const innings = { show: formatInnings, file: formatInnings }

// A column: its heading, the figure it shows, how, and what the heading stands for. `low`: the
// best is the lowest. `rate`: a leader needs enough playing time.
const col = (label, key, format, title, more = {}) => ({ label, key, format, title, ...more })
const low = { low: true }
const rate = { rate: true }

export const BATTING = [
  col('G', 'g', whole, 'Games'),
  col('PA', 'pa', whole, 'Plate appearances'),
  col('AB', 'ab', whole, 'At-bats'),
  col('R', 'r', whole, 'Runs'),
  col('H', 'h', whole, 'Hits'),
  col('2B', 'doubles', whole, 'Doubles'),
  col('3B', 'triples', whole, 'Triples'),
  col('HR', 'hr', whole, 'Home runs'),
  col('RBI', 'rbi', whole, 'Runs batted in'),
  col('BB', 'bb', whole, 'Walks'),
  col('K', 'k', whole, 'Strikeouts', low),
  col('HBP', 'hbp', whole, 'Hit by a pitch'),
  col('SB', 'sb', whole, 'Stolen bases'),
  col('CS', 'cs', whole, 'Caught stealing', low),
  col('AVG', 'avg', average, 'Batting average', rate),
  col('OBP', 'obp', average, 'On-base percentage', rate),
  col('SLG', 'slg', average, 'Slugging percentage', rate),
  col('OPS', 'ops', average, 'On-base plus slugging', rate),
]
export const ADVANCED_BATTING = [
  col('PA', 'pa', whole, 'Plate appearances'),
  col('WAR', 'war', fixed(1), 'Wins above replacement'),
  col('OPS+', 'opsPlus', whole, 'OPS against the league, in his parks: 100 is average', rate),
  col('wRC+', 'wrcPlus', whole, 'Runs created against the league, in his parks: 100 is average', rate),
  col('wOBA', 'woba', average, 'Weighted on-base average', rate),
  col('ISO', 'iso', average, 'Isolated power: slugging less average', rate),
  col('BABIP', 'babip', average, 'Average on balls in play', rate),
  col('K%', 'kPct', fixed(1), 'Strikeouts, % of plate appearances', { ...low, ...rate }),
  col('BB%', 'bbPct', fixed(1), 'Walks, % of plate appearances', rate),
  col('wRAA', 'wraa', fixed(1), 'Batting runs above average'),
  col('XBT', 'xb', whole, 'Extra bases taken on hits: first to third or home, second to home'),
  col('XBT%', 'xbtPct', fixed(0), 'Extra bases taken, % of his chances', rate),
  col('OOB', 'oob', whole, 'Outs on the bases: not force outs, steals or pickoffs', low),
  col('BsR', 'bsr', fixed(1), 'Runs from his baserunning and stolen bases'),
  col('EV', 'ev', fixed(1), 'Average exit speed, mph', rate),
  col('Hard%', 'hardPct', fixed(1), 'Balls hit 95 mph or harder, %', rate),
  col('GB%', 'gbPct', fixed(1), 'Ground balls, % of balls in play'),
  col('LD%', 'ldPct', fixed(1), 'Line drives, % of balls in play'),
  col('FB%', 'fbPct', fixed(1), 'Fly balls, % of balls in play'),
  col('Chase%', 'chasePct', fixed(1), 'Swings at pitches outside the zone, %', { ...low, ...rate }),
  col('Whiff%', 'whiffPct', fixed(1), 'Swings that missed, %', { ...low, ...rate }),
]
export const PITCHING = [
  col('G', 'g', whole, 'Games'),
  col('GS', 'gs', whole, 'Games started'),
  col('W', 'w', whole, 'Wins'),
  col('L', 'l', whole, 'Losses', low),
  col('SV', 'sv', whole, 'Saves'),
  col('HLD', 'hld', whole, 'Holds'),
  col('IP', 'outs', innings, 'Innings pitched'),
  col('H', 'h', whole, 'Hits allowed', low),
  col('R', 'r', whole, 'Runs allowed', low),
  col('ER', 'er', whole, 'Earned runs', low),
  col('HR', 'hr', whole, 'Home runs allowed', low),
  col('BB', 'bb', whole, 'Walks', low),
  col('K', 'k', whole, 'Strikeouts'),
  col('ERA', 'era', fixed(2), 'Earned run average', { ...low, ...rate }),
  col('WHIP', 'whip', fixed(2), 'Walks and hits per inning', { ...low, ...rate }),
]
export const ADVANCED_PITCHING = [
  col('IP', 'outs', innings, 'Innings pitched'),
  col('WAR', 'war', fixed(1), 'Wins above replacement, from runs allowed'),
  col('fWAR', 'fwar', fixed(1), 'Wins above replacement, from FIP'),
  col('ERA+', 'eraPlus', whole, 'ERA against the league, in his parks: 100 is average, more is better', rate),
  col('FIP', 'fip', fixed(2), 'Fielding-independent pitching', { ...low, ...rate }),
  col('K/9', 'k9', fixed(1), 'Strikeouts per nine innings', rate),
  col('BB/9', 'bb9', fixed(1), 'Walks per nine innings', { ...low, ...rate }),
  col('HR/9', 'hr9', fixed(2), 'Home runs per nine innings', { ...low, ...rate }),
  col('K%', 'kPct', fixed(1), 'Strikeouts, % of batters', rate),
  col('BB%', 'bbPct', fixed(1), 'Walks, % of batters', { ...low, ...rate }),
  col('AVG', 'oavg', average, 'Batting average against him', { ...low, ...rate }),
  col('Velo', 'velo', fixed(1), 'Average fastball, mph', rate),
  col('Whiff%', 'whiffPct', fixed(1), 'Swings that missed, %', rate),
  col('GB%', 'gbPct', fixed(1), 'Ground balls, % of balls in play'),
  col('Hard%', 'hardPct', fixed(1), 'Balls hit 95 mph or harder, %', { ...low, ...rate }),
]
export const FIELDING = [
  col('G', 'g', whole, 'Games'),
  col('GS', 'gs', whole, 'Games started'),
  col('Inn', 'outs', innings, 'Innings in the field'),
  col('Balls', 'bip', whole, 'Balls in play while he was in the field'),
  col('Plays', 'plays', whole, 'Balls he was the first to field that became an out'),
  col('Range', 'range', fixed(1), 'Runs saved against the average fielder at his position'),
  col('PO', 'putouts', whole, 'Putouts'),
  col('A', 'assists', whole, 'Assists'),
  col('E', 'errors', whole, 'Errors', low),
  col('FPCT', 'fieldingPct', average, 'Fielding percentage: putouts and assists for each chance'),
  col('SB', 'sbAgainst', whole, 'Bases stolen against him as catcher', low),
  col('CS', 'caught', whole, 'Runners caught stealing while he was the catcher'),
]
const PITCHES = [
  col('Thrown', 'n', whole, 'Pitches thrown'),
  col('Share', 'share', fixed(1), 'Share of his pitches, %'),
  col('Speed', 'mph', fixed(1), 'Average speed at release, mph'),
  col('Spin', 'rpm', whole, 'Average spin, turns a minute'),
  col('Rise', 'rise', fixed(1), 'Inches the spin lifts it. Below zero, it pushes the ball down'),
  col('Run', 'run', fixed(1), 'Inches the spin moves it toward his throwing-arm side. Below zero, it moves to the other side'),
  col('Whiff%', 'whiffPct', fixed(1), 'Swings that missed, %'),
]
const MEASURED = [
  col('Age', 'age', whole, 'Age this season'),
  col('Height', 'height', { show: (v) => feet(v), file: (v) => Math.round(v) }, 'Height'),
  col('Weight', 'weight', whole, 'Pounds'),
  col('Sprint', 'sprint', fixed(1), 'Sprint speed, feet a second'),
  col('Arm', 'arm', fixed(1), 'Hardest throw from the field, mph'),
  col('Bat', 'bat', fixed(1), 'Bat speed, mph'),
  col('Fastball', 'fastball', fixed(1), 'Fastball speed, mph'),
  col('Extension', 'extension', fixed(1), 'How far in front of the rubber he lets go, feet'),
]
const CLUBS = [
  col('G', 'g', whole, 'Games'),
  col('W', 'w', whole, 'Wins'),
  col('L', 'l', whole, 'Losses', low),
  col('R', 'batting.r', whole, 'Runs scored'),
  col('HR', 'batting.hr', whole, 'Home runs hit'),
  col('SB', 'batting.sb', whole, 'Stolen bases'),
  col('AVG', 'batting.avg', average, 'Batting average'),
  col('OBP', 'batting.obp', average, 'On-base percentage'),
  col('SLG', 'batting.slg', average, 'Slugging percentage'),
  col('wRC+', 'batting.wrcPlus', whole, 'Runs created against the league, in its parks: 100 is average'),
  col('XBT%', 'batting.xbtPct', fixed(0), 'Extra bases that its runners took on hits, % of their chances'),
  col('OOB', 'batting.oob', whole, 'Outs that its runners made on the bases', low),
  col('RA', 'pitching.r', whole, 'Runs allowed', low),
  col('ERA', 'pitching.era', fixed(2), 'Earned run average', low),
  col('FIP', 'pitching.fip', fixed(2), 'Fielding-independent pitching', low),
  col('WHIP', 'pitching.whip', fixed(2), 'Walks and hits allowed per inning', low),
  col('K', 'pitching.k', whole, 'Strikeouts by its pitchers'),
  col('BB', 'pitching.bb', whole, 'Walks by its pitchers', low),
  col('DER', 'der', fixed(1), 'Balls in play that its fielders turned into outs, %'),
  col('Park', 'parkRuns', whole, 'Scoring in its park: 100 is an average park. One season is a small sample, so this stays near 100'),
  col('Park HR', 'parkHr', whole, 'Home runs in its park: 100 is an average park'),
]
const streak = (label, name, title) => [
  col(label + ' now', name + '.now', whole, title + ', still going'),
  col(label + ' best', name + '.best', whole, title + ', his longest this season'),
]
const STREAKS = [
  ...streak('Hit', 'hitting', 'Games in a row with a hit'),
  ...streak('On base', 'onBase', 'Games in a row on base by a hit, a walk or a hit batter'),
  ...streak('Scoreless', 'scoreless', 'Pitching appearances in a row with no run'),
]

const PITCH_NAMES = {
  FF: 'Four-seam', SI: 'Sinker', FC: 'Cutter', SL: 'Slider', ST: 'Sweeper', SV: 'Slurve',
  CU: 'Curveball', KC: 'Knuckle curve', CH: 'Changeup', FS: 'Splitter',
}
export const LEVELS = ['Regular season', 'Playoffs', 'Farm league']

function feet(inches) {
  const all = Math.round(inches)
  return Math.floor(all / 12) + '′' + (all % 12) + '″'
}

const figure = (row, key) => key.split('.').reduce((at, part) => at?.[part], row)
const words = (text) => [text, text, text]
const number = (row, { key, format }) => {
  const value = figure(row, key)
  return known(value) ? [format.show(value), value, format.file(value)] : [DASH, null, '']
}

// A row for the Hub's sortable table: what it shows, what it sorts by and what the file gets.
function tableRow(cells, more) {
  return { values: cells.map((c) => c[0]), sortValues: cells.map((c) => c[1]), exportValues: cells.map((c) => c[2]), ...more }
}

const player = (row) => ({ playerKey: { id: row.id, name: row.name } })
const position = (row) => words(row.position)

// The tables of the Stats screen: where the rows are, the text columns after the name, the
// figures, and the column that sorts them at first.
export const TABLES = {
  Batting: { from: 'batting', text: [['Pos', position]], columns: BATTING, first: 'OPS' },
  'Advanced batting': { from: 'batting', text: [['Pos', position]], columns: ADVANCED_BATTING, first: 'WAR' },
  Pitching: { from: 'pitching', text: [['Role', position]], columns: PITCHING, first: 'ERA' },
  'Advanced pitching': { from: 'pitching', text: [['Role', position]], columns: ADVANCED_PITCHING, first: 'WAR' },
  Fielding: { from: 'fielding', text: [['Pos', position]], columns: FIELDING, first: 'Range' },
  Clubs: { from: 'clubs', columns: CLUBS, first: 'R' },
  'Pitch movement': { from: 'pitches', text: [['Role', position], ['Pitch', (row) => words(PITCH_NAMES[row.pitch] ?? DASH)]], columns: PITCHES, first: 'Speed', logs: true },
  Streaks: { from: 'streaks', text: [['Pos', position]], columns: STREAKS, first: 'Hit best', logs: true },
  Measurements: { from: 'measured', text: [['Pos', position], ['Level', (row) => words(row.level)]], columns: MEASURED, first: 'Sprint' },
}

const POSITIONS = ['C', '1B', '2B', '3B', 'SS', 'LF', 'CF', 'RF', 'DH', 'P', 'SP', 'RP']

export function positionsIn(rows) {
  const seen = new Set(rows.map((row) => row.position))
  return POSITIONS.filter((p) => seen.has(p))
}

// `everyone`: also the players without enough playing time for a rate to mean much.
export function pickRows(rows, { club = null, position = null, everyone = true } = {}) {
  return rows.filter((row) => (club == null || (row.clubs ?? [row.id]).includes(club)) &&
    (position == null || row.position === position) && (everyone || row.qualified !== false))
}

export function statTable(name, rows, myClub = null) {
  const { text = [], columns, first } = TABLES[name]
  const clubs = name === 'Clubs'
  const lead = clubs ? ['Club'] : ['Player', 'Club', ...text.map(([label]) => label)]
  return {
    headers: [...lead, ...columns.map((c) => c.label)],
    titles: [...lead.map(() => ''), ...columns.map((c) => c.title)],
    leftCols: lead.map((_, i) => i),
    defaultDirs: [...lead.map(() => 'asc'), ...columns.map((c) => c.low ? 'asc' : 'desc')],
    start: lead.length + columns.findIndex((c) => c.label === first),
    rows: rows.map((row) => tableRow(
      [words(row.name), ...(clubs ? [] : [words(row.club), ...text.map(([, cell]) => cell(row))]), ...columns.map((c) => number(row, c))],
      { mine: myClub != null && (row.clubs ?? [row.id]).includes(myClub), ...(clubs ? {} : player(row)) },
    )),
  }
}

const LEADERS = [
  ['batting', BATTING, ['AVG', 'HR', 'RBI', 'R', 'H', 'SB', 'OPS']], ['batting', ADVANCED_BATTING, ['WAR']],
  ['pitching', PITCHING, ['ERA', 'W', 'SV', 'K', 'WHIP']], ['pitching', ADVANCED_PITCHING, ['WAR']],
  ['fielding', FIELDING, ['Range']],
]

// The best few in each statistic. A rate counts only for a qualified player, and a count only
// when he has any. Equal figures share a place, and a tie for the last place is cut by name.
export function leaderBoards(data, pick = {}, top = 5) {
  return LEADERS.flatMap(([from, columns, labels]) => labels.map((label) => {
    const column = columns.find((c) => c.label === label)
    const best = pickRows(data[from], pick)
      .filter((row) => known(row[column.key]) && (column.rate ? row.qualified : row[column.key] > 0))
      .sort((a, b) => (a[column.key] - b[column.key]) * (column.low ? 1 : -1) || a.name.localeCompare(b.name))
    const places = best.slice(0, top).map((row) => {
      const shown = column.format.show(row[column.key])
      const place = best.findIndex((other) => column.format.show(other[column.key]) === shown) + 1
      return { place, row, value: shown }
    })
    const side = from === 'pitching' && label === 'WAR' ? ', pitchers' : from === 'batting' && label === 'WAR' ? ', hitters' : ''
    return { title: column.title.split(',')[0] + side, places }
  }))
}

export function overviewRows(rows) {
  return rows.map(({ title, value, digits, mlb }) => {
    const show = (v) => known(v) ? digits === 3 ? average.show(v) : fixed(digits).show(v) : DASH
    return { values: [title, show(value), show(mlb)] }
  })
}

// ---- One player ----

const homeland = (country) => (['United States', 'Dominican Republic'].includes(country) ? 'the ' : '') + country

export function playerFacts(page) {
  const facts = [page.club ? page.club + (page.farm ? ' (farm)' : '') : page.retired ? null : 'Free agent', page.position]
  if (page.bats) facts.push('Bats ' + page.bats, 'Throws ' + page.throws)
  if (page.country) facts.push('From ' + homeland(page.country))
  if (page.retired) facts.push('Retired after season ' + page.retired)
  if (page.age != null) facts.push((page.retired ? 'Now ' : 'Age ') + page.age)
  return facts.filter(Boolean)
}

export function measuredFacts(measured) {
  if (!measured) return []
  const unit = { sprint: ' ft/s', arm: ' mph', bat: ' mph', fastball: ' mph', extension: ' ft', weight: ' lb' }
  const name = { sprint: 'Sprint speed', arm: 'Arm', bat: 'Bat speed', fastball: 'Fastball' }
  return MEASURED.filter(({ key }) => known(measured[key]))
    .map(({ key, label, format }) => (name[key] ?? label) + ' ' + format.show(measured[key]) + (unit[key] ?? ''))
}

const cardTable = (lead, columns, rows, foot = []) => ({
  headers: [...lead, ...columns.map((c) => c.label)],
  titles: [...lead.map(() => ''), ...columns.map((c) => c.title)],
  leftCols: lead.map((_, i) => i),
  defaultDirs: [...lead.map(() => 'asc'), ...columns.map((c) => c.low ? 'asc' : 'desc')],
  rows, foot,
})

// His seasons with a line for his career at each level under them.
export function seasonTables(page) {
  const lead = ['Season', 'Level', 'Club', 'Age']
  const cells = (row, first) => [first, words(LEVELS[row.level]), words(row.club), row.age == null ? [DASH, null, ''] : words(row.age)]
  const table = (kind, columns) => {
    const make = (rows, first) => rows.filter((row) => row[kind]).map((row) =>
      tableRow([...cells(row, first(row)), ...columns.map((c) => number(row[kind], c))]))
    // A career of one season says nothing new.
    const seasons = (level) => new Set(page.seasons.filter((r) => r.level === level && r[kind]).map((r) => r.season)).size
    return cardTable(lead, columns, make(page.seasons, (row) => words(row.season)),
      make(page.career.filter((row) => seasons(row.level) > 1).map((row) => ({ ...row, age: null })), () => words('Career')))
  }
  const extra = (columns, labels) => columns.filter((c) => labels.includes(c.label))
  const fielding = page.seasons.flatMap((row) => row.fielding.map((line) =>
    tableRow([...cells(row, words(row.season)), words(line.position), ...FIELDING.map((c) => number(line, c))])))
  return [
    ['Batting by season', table('batting', [...BATTING, ...extra(ADVANCED_BATTING, ['OPS+', 'wRC+', 'WAR'])])],
    ['Pitching by season', table('pitching', [...PITCHING, ...extra(ADVANCED_PITCHING, ['ERA+', 'FIP', 'WAR'])])],
    ['Fielding by season', cardTable([...lead, 'Pos'], FIELDING, fielding)],
  ].filter(([, { rows }]) => rows.length)
}

export function splitTables({ splits }) {
  const pick = (columns, labels) => labels.map((label) => columns.find((c) => c.label === label))
  const name = (split) => split.name[0].toUpperCase() + split.name.slice(1)
  const table = (kind, columns) => cardTable(['Split'], columns, splits.filter((s) => s[kind]).map((s) =>
    tableRow([words(name(s)), ...columns.map((c) => number(s[kind], c))])))
  return [
    ['Batting splits', table('batting', pick(BATTING, ['PA', 'AB', 'H', '2B', '3B', 'HR', 'RBI', 'BB', 'K', 'AVG', 'OBP', 'SLG', 'OPS']))],
    ['Pitching splits', table('pitching', [col('BF', 'bf', whole, 'Batters faced'), ...pick(PITCHING, ['IP', 'H', 'HR', 'BB', 'K', 'ERA', 'WHIP']), ...pick(ADVANCED_PITCHING, ['AVG'])])],
  ].filter(([, { rows }]) => rows.length)
}

// His games, the latest first. `date` names a league day.
export function gameLogs({ log }, date) {
  const decision = (p) => ['w', 'l', 'sv', 'hld'].filter((key) => p[key]).map((key) => key.toUpperCase()).join(', ')
  const cells = (g) => [
    [date(g.day), g.day, date(g.day)], words((g.home ? 'vs ' : 'at ') + g.against),
    words((g.runs[0] > g.runs[1] ? 'W ' : 'L ') + g.runs.join('–')),
  ]
  const lead = ['Day', 'Against', 'Score']
  const pick = (columns, labels) => columns.filter((c) => labels.includes(c.label))
  const bat = pick(BATTING, ['PA', 'AB', 'R', 'H', '2B', '3B', 'HR', 'RBI', 'BB', 'K', 'SB', 'CS'])
  const pit = [...pick(PITCHING, ['IP', 'H', 'R', 'ER', 'HR', 'BB', 'K']), col('Pitches', 'pitches', whole, 'Pitches thrown')]
  const games = [...log].reverse()
  return [
    ['Batting, game by game', cardTable(lead, bat, games.filter((g) => g.batting).map((g) =>
      tableRow([...cells(g), ...bat.map((c) => number(g.batting, c))])))],
    ['Pitching, game by game', cardTable([...lead, 'Decision'], pit, games.filter((g) => g.pitching).map((g) =>
      tableRow([...cells(g), words(decision(g.pitching)), ...pit.map((c) => number(g.pitching, c))])))],
  ].filter(([, { rows }]) => rows.length)
}

export function pitchTable({ pitches }) {
  return cardTable(['Pitch'], PITCHES, pitches.map((row) =>
    tableRow([words(PITCH_NAMES[row.pitch] ?? DASH), ...PITCHES.map((c) => number(row, c))])))
}

export function streakFacts({ streaks, log }, date) {
  const line = (name, { now, best, from, to }, unit) => best
    ? name + ': ' + now + (now === 1 ? unit : unit + 's') + ' now, longest ' + best +
      (best > 1 ? ' (' + date(from) + ' to ' + date(to) + ')' : '')
    : null
  const batted = log.some((g) => g.batting)
  const pitched = log.some((g) => g.pitching)
  return [
    batted && line('Hitting streak', streaks.hitting, ' game'),
    batted && line('On-base streak', streaks.onBase, ' game'),
    pitched && line('Scoreless streak', streaks.scoreless, ' appearance'),
  ].filter(Boolean)
}
