// The pool of games that the motion tests search for rare plays: a relay at second, a man hit
// by a pitch, a long stretch at first. The seeds in those tests were picked for what happens in
// these games, whose players are all average, so the pool keeps those players. A new test
// should take its games from replay-fixtures.js instead, which plays them as Nathan sees them.
import { gamesWith } from './replay-fixtures.js'

export * from './replay-fixtures.js'
export const { exportReplay, wholeGame, wholeGames } = gamesWith('--average-players')

// The default reel, as public/replay.json holds it for the exhibitions people watch.
export const reel = () => exportReplay(1)

export function inning(seed, number = 1) {
  return exportReplay(seed, number).plays
}
