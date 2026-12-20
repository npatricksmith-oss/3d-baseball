import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'

// Fixed inputs for the frame-specific footwork tests. A new lead or
// pickoff can change every later play in a seeded game.
const saved = JSON.parse(brotliDecompressSync(readFileSync('fixtures/running-15ea38e1.json.br')))
export const runningReel = saved.reel
export const savedRunningPlays = Object.entries(saved)
  .filter(([key]) => key !== 'reel')
  .flatMap(([, plays]) => plays)
export const runningPlays = (seed) => saved[seed] ?? []
