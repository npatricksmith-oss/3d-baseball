import assert from 'node:assert/strict'
import test from 'node:test'
import { Vector3 as V } from 'three'
import { backCurve, pelvisPitch } from './spine.js'

const DEG = 180 / Math.PI

// A man at the origin who faces -X, with his neck `lean` radians from upright.
function man(lean, more = {}) {
  const pelvis = new V(0, 0, 1)
  const neck = new V(-Math.sin(lean), 0, Math.cos(lean)).multiplyScalar(0.55).add(pelvis)
  const side = (y) => ({ hip: new V(0, y, 0.95) })
  return { pelvis, neck, hips: 0, chest: 0, legs: [side(-0.09), side(0.09)], ...more }
}
const samples = (p) => {
  const at = backCurve(p)
  return Array.from({ length: 21 }, (_, i) => at(i / 20))
}
const angle = (a, b) => a.angleTo(b) * DEG

test('the back starts at the belt and ends at the neck', () => {
  for (const lean of [-0.4, 0, 0.5, 1.2, 1.9]) {
    const p = man(lean)
    const s = samples(p)
    assert.ok(s[0].point.distanceTo(p.pelvis) < 1e-9)
    assert.ok(s.at(-1).point.distanceTo(p.neck) < 1e-9)
  }
})

test('a bend is spread over the hips and the back, with no sharp fold', () => {
  for (const lean of [0.4, 0.8, 1.2, 1.6, 1.9]) {
    const p = man(lean)
    const part = pelvisPitch(p) / lean
    assert.ok(part > 0.35 && part < 0.65, `the pelvis has ${part.toFixed(2)} of a lean of ${lean}`)
    const s = samples(p)
    const steps = s.slice(1).map((q, i) => angle(s[i].up, q.up))
    const bend = angle(s[0].up, s.at(-1).up)
    assert.ok(bend > 0.4 * lean * DEG, `the back bends ${bend.toFixed(0)} degrees in a lean of ${lean}`)
    assert.ok(Math.max(...steps) < 0.2 * bend, `one twentieth of the back has ${Math.max(...steps).toFixed(1)} of ${bend.toFixed(1)} degrees`)
  }
})

test('leaning back he arches a little, and the pelvis has the rest', () => {
  for (const lean of [-0.3, -0.6, -1]) {
    const back = -lean + pelvisPitch(man(lean))
    assert.ok(back > 0 && back <= 0.381, `the back arches ${back.toFixed(2)} in a lean of ${lean}`)
  }
})

test('the ribs turn over the hips step by step', () => {
  const s = samples(man(0.3, { chest: 0.7 }))
  assert.ok(angle(s[0].right, s.at(-1).right) > 30)
  s.slice(1).forEach((q, i) => assert.ok(angle(s[i].right, q.right) < 6, `step ${i}`))
  for (const q of s) assert.ok(Math.abs(q.up.dot(q.right)) < 1e-9 && Math.abs(q.back.length() - 1) < 1e-9)
})
