// What My club's scouts report (#291): the ratings on a player's card, the tables of the
// Scouting screen and the draft board. A skill is one number when it is measured, and
// [best guess, low, high] when it is not. The simulator sends no true ratings.
import { GROUPS } from './ratings.js'

const DASH = '—'
export const BOARD_SIZE = 15

const NAMES = Object.assign({}, ...GROUPS.map(([, , names]) => names))

// "BatControl" as "Contact". A skill without a name of its own keeps its words: "BaserunningIQ"
// as "Baserunning IQ".
export function skillName(name) {
  if (NAMES[name]) return NAMES[name]
  const words = name.split(/(?<=[a-z])(?=[A-Z])/)
  return [words[0], ...words.slice(1).map((w) => (w === w.toUpperCase() ? w : w.toLowerCase()))].join(' ')
}

// "55 (51–59)", or "62" for a measured skill.
export function grade(range) {
  if (!range) return DASH
  const [center, low = center, high = center] = range
  return low === high ? String(center) : center + ' (' + low + '–' + high + ')'
}

// The skills of a report by group: the group's name, then a row for each skill.
export function reportGroups({ skills }) {
  return GROUPS.map(([, title, names]) => [title, Object.keys(names).filter((name) => skills[name])
    .map((name) => [names[name], grade(skills[name][0]), grade(skills[name][1])])])
    .filter(([, rows]) => rows.length)
}

export function winterRows(winters) {
  return winters.map(({ season, playing, changes }) => ({
    values: ['Before season ' + season, Math.round(100 * playing) + '%', skillChanges(changes) || 'No change'],
  }))
}

export function skillChanges(changes) {
  return changes.map((c) => skillName(c.skill) + ' ' + (c.points > 0 ? '+' : '−') + Math.abs(c.points)).join(', ')
}

// ---- The tables ----

const HITTER = ['BatSpeed', 'BatControl', 'Vision', 'Discipline', 'Speed', 'Reaction', 'Hands', 'ArmStrength']
const PITCHER = ['ArmSpeed', 'Command', 'SpinCapacity', 'Stamina', 'DeliveryTime']
export const KINDS = { Hitters: { pitcher: false, skills: HITTER }, Pitchers: { pitcher: true, skills: PITCHER } }
export const AGES = [['Any age', null], ['21 or younger', 21], ['24 or younger', 24], ['27 or younger', 27], ['30 or younger', 30]]
export const LEVELS = ['Active', 'Farm', 'Free agent']

// `kind`: Hitters or Pitchers, or null for both.
export function pickPlayers(rows, { kind = null, club = null, position = null, level = null, age = null } = {}) {
  return rows.filter((row) => (!kind || row.pitcher === KINDS[kind].pitcher) &&
    (club == null || row.clubs.includes(club)) && (position == null || row.position === position) &&
    (level == null || row.level === level) && (age == null || row.age <= age))
}

const text = (value) => [value, value, value]
const range = (value) => [grade(value), value?.[0] ?? null, value ? grade(value) : '']
const skills = (kind) => kind ? KINDS[kind].skills : []

function scoutTable(lead, kind, rows, cells, start) {
  const names = skills(kind)
  const left = lead.map(([, , isText], i) => isText ? i : -1).filter((i) => i >= 0)
  return {
    headers: [...lead.map(([label]) => label), 'Overall', 'Potential', ...names.map(skillName)],
    titles: [...lead.map(([, title]) => title), 'The skills that win games, in one grade', 'How good he can become. A dash: he is as good as he will get', ...names.map(() => '')],
    leftCols: left,
    defaultDirs: [...lead.map(() => 'asc'), 'desc', 'desc', ...names.map(() => 'desc')],
    start,
    rows: rows.map((row) => {
      const all = [...cells(row), range(row.overall), range(row.potential), ...names.map((name) => range(row.skills[name]?.[0]))]
      return { values: all.map((c) => c[0]), sortValues: all.map((c) => c[1]), exportValues: all.map((c) => c[2]), playerKey: { id: row.id, name: row.name } }
    }),
  }
}

export function playerTable(kind, rows, myClub) {
  const lead = [['Player', '', true], ['Club', '', true], ['Pos', '', true], ['Level', '', true], ['Age', '', false]]
  const table = scoutTable(lead, kind, rows, (row) => [row.name, row.club, row.position, row.level, row.age].map(text), lead.length)
  table.rows.forEach((row, i) => { row.mine = rows[i].clubs.includes(myClub) })
  return table
}

// `mark` makes the cell that puts a prospect on the board. `prospects` is the whole class in the
// order of the scouts.
export function prospectTable(kind, rows, prospects, board, mark) {
  const lead = [['Player', '', true], ['Scouts’ rank', 'The order in which your scouts would draft them', false],
    ['Your board', 'Your own order comes first in the draft', true], ['Pos', '', true], ['Age', 'His age next season', false]]
  const rank = new Map(prospects.map((p, i) => [p.id, i + 1]))
  return scoutTable(lead, kind, rows, (row) => {
    const place = board.indexOf(row.id) + 1 || null
    return [text(row.name), text(rank.get(row.id)), [mark(row, place), place, place ?? ''], text(row.position), text(row.age)]
  }, 1)
}

// ---- The draft board ----

export function toggleProspect(board, id) {
  if (board.includes(id)) return board.filter((other) => other !== id)
  return board.length < BOARD_SIZE ? [...board, id] : board
}

export function moveProspect(board, index, step) {
  const next = [...board]
  ;[next[index], next[index + step]] = [next[index + step], next[index]]
  return next
}

// 1st, 2nd, 12th.
export function ordinal(n) {
  return n + (n % 100 > 10 && n % 100 < 14 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] ?? 'th')
}

// "Your club picks 12th in each of the 5 rounds.", or pick by pick after a trade of picks. Each
// pick: its round, its turn in the round, and the club that it came from (null: his own).
export function pickLine({ picks, rounds }) {
  if (!picks.length) return 'You traded all your picks.'
  if (picks.length === rounds && picks.every(([, , from]) => from == null)) {
    return 'Your club picks ' + ordinal(picks[0][1]) + ' in each of the ' + rounds + ' rounds.'
  }
  return 'Your picks: ' + picks.map(([round, turn, from]) =>
    'round ' + round + ', ' + ordinal(turn) + (from == null ? '' : ' (from the ' + from + ')')).join('; ') + '.'
}
