import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

export function inning(seed, number = 1) {
  const cwd = mkdtempSync(join(tmpdir(), 'three-inning-'))
  try {
    execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', resolve('../sim/Cargo.toml'),
      '-p', 'bb_game', '--example', 'three_replay', '--', String(seed), '--inning', String(number),
    ], { cwd })
    return JSON.parse(readFileSync(join(cwd, 'public/replay.json'))).plays
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
}
