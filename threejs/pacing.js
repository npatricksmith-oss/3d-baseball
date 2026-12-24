// Which pitches to show, and how far a skip goes (PLAN §10.2). Every choice shows the same game:
// the pitches that nobody watches are played by the same simulator and stay in the pitch list.
import { homeChance, inningText } from './highlights.js'
import { isPitchingChange } from './pitching-change.js'

// What a plate appearance can bring, with its share of all of them (about MLB 2024) and the state
// after it. `on` holds the runner on each base, so 1 stands for the batter.
const RESULTS = [
  [0.68, (s) => ({ ...s, outs: s.outs + 1 })],
  [0.09, (s, [a, b, c]) => {
    const forced = a == null ? [1, b, c] : b == null ? [1, a, c] : [1, a, b]
    return scores({ ...s, bases: forced }, Number(a != null && b != null && c != null))
  }],
  [0.15, (s, [a, b, c]) => scores({ ...s, bases: [1, a, null] }, men(b, c))],
  [0.05, (s, [a, b, c]) => scores({ ...s, bases: [null, 1, a] }, men(b, c))],
  [0.03, (s, [a, b, c]) => scores({ ...s, bases: [null, null, null] }, 1 + men(a, b, c))],
]
// How much one plate appearance moves the chance to win, on average over 40 games.
const USUAL_SWING = 0.0327
// A big moment moves it at least twice as much as usual, the common line for "high leverage"
// (library.fangraphs.com/misc/li).
const BIG = 2

const men = (...bases) => bases.filter((b) => b != null).length

function scores(state, runs) {
  const score = [...state.score]
  score[state.top ? 0 : 1] += runs
  return { ...state, score }
}

// How much the game hangs on this plate appearance. 1 is an ordinary one.
export function pressure(before) {
  const now = homeChance(before)
  return RESULTS.reduce((sum, [share, result]) =>
    sum + share * Math.abs(homeChance(result(before, before.bases)) - now), 0) / USUAL_SWING
}

export const bigMoment = (before) => pressure(before) >= BIG

// Is there more to see than a ball, a strike or a foul? A ball in play, a hit batter, a run, a
// runner who goes or is out, and the last out of a half, so that each change of sides is seen.
function happens({ call, hitBatter, before, after, lineScore }) {
  const moved = before.bases.some((b, i) => (b == null) !== (after.bases[i] == null))
  return !!lineScore || call === 'InPlay' || !!hitBatter ||
    before.score.some((runs, side) => runs !== after.score[side]) ||
    after.outs > before.outs + 1 || moved && call !== 'Ball' ||
    call === 'Ball' && (after.outs > before.outs || moved && after.balls > 0)
}

export const worthWatching = ({ pitch }) => happens(pitch) || bigMoment(pitch.before)

// The next play to show after play i, or undefined if none is recorded yet. `every` shows them all.
// The last pitch before a new pitcher is always one of them, because he comes in right after it.
export function nextShown(plays, i, every) {
  const next = plays.findIndex((p, j) => j > i && (every || worthWatching(p) || isPitchingChange(p, plays[j + 1])))
  return next < 0 ? undefined : next
}

// The half-inning of the pitch after this one.
export function halfAfter({ pitch: { after, lineScore } }) {
  const { inning, top } = after
  if (!lineScore) return { inning, top }
  return top ? { inning, top: false } : { inning: inning + 1, top: true }
}

const order = ({ inning, top }) => inning * 2 + Number(!top)

// How far to skip from this half-inning: the next half, the innings after it, or the end.
// A half that may never be played says so, so that the list does not give the game away.
export function skipChoices(now) {
  const next = now.top ? { inning: now.inning, top: false } : { inning: now.inning + 1, top: true }
  const sure = order(next) <= order({ inning: 9, top: true })
  const later = Array.from({ length: Math.max(0, 9 - next.inning) }, (_, n) => ({ inning: next.inning + 1 + n, top: true }))
  return [
    { to: next, text: inningText(next) + (sure ? '' : ', if needed') },
    ...later.map((to) => ({ to, text: 'Inning ' + to.inning })),
    { to: null, text: 'End of the game' },
  ]
}

// Is this half at or after the one to skip to? Nothing but the end of the game reaches `null`.
export const reached = (half, to) => !!to && order(half) >= order(to)

// Where a skip lands among the plays recorded so far: the first pitch of the half, the last play
// if the game ends before it, or -1 if the game has not come that far.
export function landing(plays, i, to) {
  const at = plays.findIndex((p, j) => j > i && reached(p.pitch.before, to))
  return at < 0 && plays.at(-1).pitch.lineScore?.final ? plays.length - 1 : at
}
