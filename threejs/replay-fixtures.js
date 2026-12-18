import { execFileSync } from 'node:child_process'

// Read the same export as the launcher without overwriting the default reel.
// Some tests edit their copy to exercise older or contradictory recordings.
const exportsByArgs = new Map()
export function exportReplay(seed, inning) {
  const args = [String(seed)]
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

// The default reel has no relay. Include a real 5-4-3 in pose and camera checks.
export function relayPlay() {
  return exportReplay(97).plays.find((p) => p.index === 27)
}
