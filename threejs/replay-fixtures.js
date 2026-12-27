import { execFile, execFileSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { brotliDecompressSync } from 'node:zlib'

// Read the same export as the launcher without overwriting the default reel.
// Some tests edit their copy to exercise older or contradictory recordings.
const maxBuffer = 64 * 1024 * 1024
const cargo = [
  'run', '--quiet', '--locked', '--release', '--manifest-path', '../sim/Cargo.toml',
  '-p', 'bb_game', '--example', 'three_replay', '--', '--stdout',
]

// CI supplies a fresh directory after building the exporter. Node runs each
// test file in its own process. Publish complete bytes in one rename so two
// workers can request the same game at once. Always parse a fresh object.
const directory = process.env.BB_TEST_REPLAYS
function cachedExport(args, run) {
  if (!directory) return run()
  const path = join(directory, createHash('sha256').update(JSON.stringify(args)).digest('hex'))
  try {
    return readFileSync(path)
  } catch (error) {
    if (error.code !== 'ENOENT') throw error
  }
  function publish(bytes) {
    const temp = path + '.' + randomUUID()
    writeFileSync(temp, bytes)
    renameSync(temp, path)
    return bytes
  }
  const result = run()
  return result instanceof Promise ? result.then(publish) : publish(result)
}

// The games of one kind: `flags` go to the exporter before the seed.
export function gamesWith(...flags) {
  const exportsByArgs = new Map()
  function exportReplay(seed, inning, park, whole = false) {
    const args = [...flags, String(seed)]
    if (park != null) args.push('--park', String(park))
    if (inning != null) args.push('--inning', String(inning))
    if (whole) args.push('--whole-game')
    const key = JSON.stringify(args)
    if (!exportsByArgs.has(key)) {
      exportsByArgs.set(key, cachedExport(args, () =>
        execFileSync('cargo', [...cargo, ...args], { maxBuffer })))
    }
    return JSON.parse(exportsByArgs.get(key))
  }
  return {
    exportReplay,
    // Every pitch of one game, as the launcher's whole-game choice exports it.
    wholeGame: (seed) => exportReplay(seed, null, null, true),
    // Several whole games played side by side, for a check that has to search
    // many of them for a rare play. Keep these out of the in-memory map.
    wholeGames: (seeds) => Promise.all(seeds.map(async (seed) => {
      const args = [...flags, String(seed), '--whole-game']
      const bytes = await cachedExport(args, async () => {
        const { stdout } = await promisify(execFile)('cargo', [...cargo, ...args], { maxBuffer })
        return stdout
      })
      return JSON.parse(bytes)
    })),
  }
}

// Exhibitions as the launcher plays them.
export const { exportReplay, wholeGame, wholeGames } = gamesWith()

// Main's throwing changes altered these tag times and the two running feeds.
export const savedPlays = JSON.parse(brotliDecompressSync(readFileSync('fixtures/plays-6fe9851c.json.br')))

// A hitter starts his swing and holds up about once every other game, and
// is given first base on one about once in nine. These eight are kept so
// the checks do not depend on which games still have one: every tenth
// pitch of a seeded game can change with the game. They come from whole
// games 8, 10, 13, 20, 21, 29 and 35 at `ffaa28ec`, keyed by seed.
export const checkedSwings = Object.values(
  JSON.parse(brotliDecompressSync(readFileSync('fixtures/checked-swings-ffaa28ec.json.br'))),
).flat()

// All relay tags by the catcher, return tags by the first baseman and
// third-base cuts from the inning and camera pools before the new terrain.
// Retain rare actions alongside live exports when the ground changes a game.
export const fieldPlays = JSON.parse(brotliDecompressSync(readFileSync('fixtures/field-d3b82f6d.json.br')))

// A long tag on a runner (inning 1 of game 7) and a diving catch with a
// slide that ends the play (inning 1 of game 223), from `c63d705d`. About ten
// whole games in a row can go by without one.
export const rareFielding = JSON.parse(brotliDecompressSync(readFileSync('fixtures/rare-fielding-c63d705d.json.br')))

// A runner diving back to first who is tagged before he gets there, from whole
// game 44 at `284a710d`. More than eighty games in a row can go by without one.
export const pickedOff = JSON.parse(brotliDecompressSync(readFileSync('fixtures/picked-off-284a710d.json.br')))

// A center fielder lays out flat for a fly 1.9 m from him, from whole game 22
// of average players at `741956f1`. Forty-eight games in a row can go by without one.
export const fullDive = JSON.parse(brotliDecompressSync(readFileSync('fixtures/full-dive-741956f1.json.br')))

// Four throws that a cutoff man lets go by him while he stays where he is, from
// whole games 13, 25, 29 and 57 at `8d763f2e`. Now that he steps to the ball (#155)
// more than a hundred games in a row can go by without one.
export const letBy = JSON.parse(brotliDecompressSync(readFileSync('fixtures/let-by-8d763f2e.json.br')))

// Fourteen bunts from whole games 1 to 46 at `d3b920c7`, one of each kind: for each side of the
// plate, to move a runner and for a hit, in play, foul, missed and pulled back. About one game
// in two has a bunt in play.
export const bunts = JSON.parse(brotliDecompressSync(readFileSync('fixtures/bunts-d3b920c7.json.br')))
