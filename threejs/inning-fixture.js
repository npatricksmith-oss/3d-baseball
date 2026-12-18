import { exportReplay } from './replay-fixtures.js'

export function inning(seed, number = 1) {
  return exportReplay(seed, number).plays
}
