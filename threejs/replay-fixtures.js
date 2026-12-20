import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'

// Read the same export as the launcher without overwriting the default reel.
// Some tests edit their copy to exercise older or contradictory recordings.
const exportsByArgs = new Map()
export function exportReplay(seed, inning, park) {
  const args = [String(seed)]
  if (park != null) args.push('--park', String(park))
  if (inning != null) args.push('--inning', String(inning))
  const key = args.join(' ')
  if (!exportsByArgs.has(key)) {
    exportsByArgs.set(key, execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', '../sim/Cargo.toml',
      '-p', 'bb_game', '--example', 'three_replay', '--', '--stdout', ...args,
    ], { maxBuffer: 64 * 1024 * 1024 }))
  }
  return JSON.parse(exportsByArgs.get(key))
}

// Main's throwing changes altered these tag times and the two running feeds.
export const savedPlays = JSON.parse(brotliDecompressSync(readFileSync('fixtures/plays-6fe9851c.json.br')))
