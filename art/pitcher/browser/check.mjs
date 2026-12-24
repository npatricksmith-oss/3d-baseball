// The browser's retarget against the client's own, joint by joint, over both deliveries.
//   node art/pitcher/browser/check.mjs     after ../sample.py and ../mirror_test.py
import { existsSync, readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { registerHooks } from 'node:module'

const here = dirname(fileURLToPath(import.meta.url))
const out = resolve(here, '../../../out/pitcher')
const three = 'file://' + resolve(here, '../../../threejs/node_modules/three/build/three.module.js')
registerHooks({ resolve: (id, context, next) => (id === 'three' ? { url: three, shortCircuit: true } : next(id, context)) })
const { Quaternion: Q, Vector3: V } = await import('three')
const { mirrored, retarget } = await import('./base-rig.js')

const numbers = (name) => {
  const raw = readFileSync(resolve(out, name))
  return new Float64Array(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.length))
}
if (!existsSync(resolve(out, 'wind.rh.bin'))) throw new Error('Run sample.py and mirror_test.py first.')
const bind = readFileSync(resolve(out, 'bind.txt'), 'utf8').trim().split('\n').map((l) => new V(...l.split(' ').map(Number)))
const probe = [new V(10, 0, 0), new V(0, 10, 0), new V(0, 0, 10)]
let worst = 0
let poses = 0
for (const name of ['wind', 'set']) {
  const input = numbers(name + '.pose')
  const known = { rh: numbers(name + '.rh.bin'), lh: numbers(name + '.lh.bin') }
  for (let n = 0; n < input.length / 59; n++, poses++) {
    let i = n * 59
    const v = () => new V(input[i++], input[i++], input[i++])
    const q = () => new Q(input[i++], input[i++], input[i++], input[i++])
    const two = (read) => [read(), read()]
    const number = () => input[i++]
    const pose = {
      pelvis: v(), hip: q(), chest: q(), head: q(),
      shoulder: two(v), elbow: two(v), wrist: two(v), knee: two(v), ankle: two(v),
      foot: two(q), grip: two(number), roll: two(number), flex: two(number),
    }
    const right = retarget(bind, pose)
    for (const [side, joints] of [['rh', right], ['lh', mirrored(right)]])
      joints.forEach(({ p, q: turn }, j) => {
        const at = (n * 34 + j) * 7
        const [x, y, z, qx, qy, qz, qw] = known[side].subarray(at, at + 7)
        const theirs = new Q(qx, qy, qz, qw)
        worst = Math.max(worst, p.distanceTo(new V(x, y, z)),
          ...probe.map((a) => a.clone().applyQuaternion(turn).distanceTo(a.clone().applyQuaternion(theirs))))
      })
  }
}
const good = poses > 0 && worst < 1e-3
console.log(`${good ? 'PASS' : 'FAIL'}: ${poses} poses, both hands, 34 joints, worst ${worst.toExponential(2)} cm`)
process.exit(good ? 0 : 1)
