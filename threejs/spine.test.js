import assert from 'node:assert/strict'
import test from 'node:test'
import { Group, Vector3 as V } from 'three'
import { garment } from './shapes.js'
import { backCurve, chestTop, pelvisPitch, resting } from './spine.js'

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
    assert.ok(part > 0.25 && part < 0.55, `the pelvis has ${part.toFixed(2)} of a lean of ${lean}`)
    const s = samples(p)
    const steps = s.slice(1).map((q, i) => angle(s[i].up, q.up))
    const bend = angle(s[0].up, s.at(-1).up)
    assert.ok(bend > 0.4 * lean * DEG, `the back bends ${bend.toFixed(0)} degrees in a lean of ${lean}`)
    assert.ok(Math.max(...steps) < 0.2 * bend, `one twentieth of the back has ${Math.max(...steps).toFixed(1)} of ${bend.toFixed(1)} degrees`)
  }
})

// How far the back goes out behind the straight line from belt to neck, as a share of it, and where.
function bulge(p) {
  const line = p.neck.clone().sub(p.pelvis)
  const length = line.length()
  line.normalize()
  return samples(p).map(({ point, back }, i) => {
    const off = point.clone().sub(p.pelvis)
    off.addScaledVector(line, -off.dot(line))
    return [off.dot(back) / length, i / 20]
  }).sort((a, b) => b[0] - a[0])[0]
}

test('the back is round between the shoulder blades, standing and bent', () => {
  assert.ok(Math.abs(resting(1).behind) < 1e-9, 'the curve still ends at the neck')
  const standing = bulge(man(0))
  assert.ok(standing[0] > 0.01 && standing[1] > 0.6, `standing: ${standing}`)
  let last = standing[0]
  for (const lean of [0.4, 0.8, 1.2, 1.6]) {
    const [out, at] = bulge(man(lean))
    assert.ok(out > last && at >= 0.45, `lean ${lean}: ${out.toFixed(3)} at ${at}`)
    last = out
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

test('each point of the clothes hangs on its bones with a whole weight', () => {
  // Far from the middle of the field, a weight that adds up to 1.01 moves a point by a hand's width.
  const parent = new Group()
  garment(parent, ({ loft }) => loft('#fff', [[0, 0.1, 0.1], [0.5, 0.1, 0.1]]), 6, () => [0.4, 0.3, 0.2, 0.1, 0.06, 0])
  const { skinWeight } = parent.children[0].geometry.attributes
  for (let i = 0; i < skinWeight.count; i++) {
    const sum = [0, 1, 2, 3].reduce((all, k) => all + skinWeight.getComponent(i, k), 0)
    assert.ok(Math.abs(sum - 1) < 1e-6, `point ${i}: ${sum}`)
  }
})

test('the chest and the collar lean to the side with a high shoulder, and not on a man who stands', () => {
  for (const lean of [0, 0.5]) {
    const p = man(lean)
    const curve = backCurve(p)
    const top = curve(1)
    const caps = (rise) => [-1, 1].map((side) => p.neck.clone().addScaledVector(top.right, 0.2 * side).addScaledVector(top.up, 0.2 * side * Math.tan(rise) - 0.07))
    // Level shoulders, and the small tilt of a man who stands: no change.
    for (const rise of [0, 0.03, -0.03]) assert.ok(chestTop(curve, caps(rise)).up.distanceTo(top.up) < 1e-9, `tilt ${rise}`)
    for (const rise of [0.38, -0.38]) {
      const rolled = chestTop(curve, caps(rise))
      // Toward the high shoulder, by a part of the tilt, about the line from chest to back.
      const turned = Math.asin(rolled.right.dot(top.up))
      assert.ok(Math.sign(turned) === Math.sign(rise) && Math.abs(turned) > 0.4 * Math.abs(rise) && Math.abs(turned) < 0.8 * Math.abs(rise), `turned ${turned} for ${rise}`)
      assert.ok(Math.abs(rolled.up.dot(rolled.right)) < 1e-9 && rolled.back.distanceTo(top.back) < 1e-9)
      assert.ok(rolled.point.distanceTo(top.point) < 1e-9)
    }
    // The most that the ribs lean.
    assert.ok(Math.abs(Math.asin(chestTop(curve, caps(1.1)).right.dot(top.up))) <= 0.3 + 1e-9)
  }
})
