// Validate the export with the viewer's reader before the launcher switches games.
import { readFileSync } from 'node:fs'
import { parseReplayText } from '../threejs/validate.js'

const { ok, data, errors } = await parseReplayText(readFileSync(0, 'utf8'))
if (!ok) {
  console.error(errors[0])
  process.exit(1)
}
const { seed, away, home, codes } = data
console.log(JSON.stringify({ seed, away, home, codes }))
