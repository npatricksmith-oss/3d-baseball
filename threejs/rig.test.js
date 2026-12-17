import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Vector3 } from 'three'
import { playerRig } from './rig.js'
import { swingPose, swingTiming } from './swing.js'

const { plays, park } = JSON.parse(readFileSync('public/replay.json'))

// Exercise the actual rendered cloth, including the reflected box and both
// cuff lengths. The skeleton must update on a seek without rendering a frame
// in between, even when the player moves well outside the initial bounds.
test('both trouser legs keep their shape at the knee across a run and reverse seek', () => {
  for (const play of plays.filter((p) => [13, 31, 38].includes(p.index))) {
    const actor = play.actors.find((a) => a.id === play.batter)
    const pose = (t) => swingPose(play, actor, t, swingTiming(play), park.base)
    const world = new Group()
    world.rotation.x = -Math.PI / 2
    const move = playerRig(world, actor, pose(0).mirror)
    const panels = []
    world.traverse((m) => {
      if (!m.isSkinnedMesh) return
      const { position } = m.geometry.attributes
      const ring = []
      for (let i = 0; i < position.count; i++) if (Math.abs(position.getZ(i)) < 0.002) ring.push(i)
      if (ring.length) panels.push({ m, ring })
    })
    assert.equal(panels.length, 2)
    function check(t) {
      const p = pose(t)
      move(p, t)
      world.updateMatrixWorld()
      return panels.map(({ m, ring }, side) =>
        ring.map((i) => {
          const v = m.getVertexPosition(i, new Vector3())
          const radius = v.distanceTo(p.legs[side].knee)
          assert.ok(radius > 0.052 && radius < 0.12)
          return v
        }),
      )
    }
    const initial = check(-1.24)
    for (const t of [0.36, 1.56, 3.2, play.duration]) check(t)
    assert.deepEqual(check(-1.24), initial)
  }
})
