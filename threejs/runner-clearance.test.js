import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { Euler, Group, Matrix4, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { playerRig } from './rig.js'
import { setupStart } from './swing.js'

// The same exported tracks drive both versions. A comparison checkout is
// optional so npm test also works in a source archive without Git history.
async function viewer(dir) {
  const load = (name) => import(pathToFileURL(resolve(dir, name)))
  const { review } = await load('review.js')
  const { swingPose } = await load('swing.js')
  const { playerPose } = await load('defense.js')
  const { fitToBase } = await load('motion.js')
  return { review, swingPose, playerPose, fitToBase }
}

const current = await viewer('.')
const main = process.env.RUNNER_BASELINE && (await viewer(process.env.RUNNER_BASELINE))
const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)

// retarget.js maps each ball joint's local axes to -across, up, forward.
// Apply just the two shoe matrices instead of posing all 53 bones every
// frame. Reflection preserves distances and exchanges first and third.
const balls = ['ball_l', 'ball_r'].map((name) => {
  const { x, y, z } = scene.getObjectByName(name).position
  return new V(-z, -x, y)
})
const shoes = [new Matrix4(), new Matrix4()]
const rotation = new Euler()
const vertex = new V()
let vertices

// Vertical penetration of the actual cleat vertices into field.js's
// 46 x 46 x 9 cm bag, including its 26 mm rounded shoulder.
function bagOverlap(ankle, d, matrix) {
  if (ankle.z > 0.34) return -Infinity
  const x = ankle.y > 1.5 * d ? 0 : Math.sign(ankle.x) * d
  const y = x ? d : 2 * d
  if (Math.hypot(ankle.x - x, ankle.y - y) > 0.58) return -Infinity
  let depth = -Infinity
  for (let j = 0; j < vertices.count; j++) {
    const v = vertex.fromBufferAttribute(vertices, j).applyMatrix4(matrix)
    if (v.z >= 0.09 - depth) continue
    const dx = v.x - x
    const dy = v.y - y
    const u = Math.max(0, Math.abs(dx + dy) / Math.SQRT2 - 0.204)
    const w = Math.max(0, Math.abs(dx - dy) / Math.SQRT2 - 0.204)
    const r2 = 0.026 ** 2 - u * u - w * w
    if (r2 > 0) depth = Math.max(depth, 0.064 + Math.sqrt(r2) - v.z)
  }
  return depth
}

// A toe can hit the opposite heel even with well-separated forefeet.
// Project the vertices onto the line between the two shoe centres.
// Disjoint intervals prove the meshes cannot intersect.
function shoesApart() {
  const center = (m) => new V(-0.05, 0, -0.04).applyMatrix4(m)
  const axis = center(shoes[0]).sub(center(shoes[1]))
  let left = Infinity
  let right = -Infinity
  for (let j = 0; j < vertices.count; j++) {
    left = Math.min(left, vertex.fromBufferAttribute(vertices, j).applyMatrix4(shoes[0]).dot(axis))
    right = Math.max(right, vertex.fromBufferAttribute(vertices, j).applyMatrix4(shoes[1]).dot(axis))
  }
  return left > right
}

function measure(view, play, actor, base) {
  const { batting, timing, events, ballEnd, fieldEnd } = view.review(play)
  const contact = timing?.contact ?? events[0]?.at ?? Math.min(ballEnd, play.ball.at(-1)[0])
  const batter = actor.id === play.batter
  const d = base / Math.SQRT2
  const toes = [new V(), new V()]
  const result = summary()
  // Compare all frames at the viewer's 60 Hz. From the approach to a
  // raised bag, also check the meshes halfway between frames. This
  // catches the short heel passes in 2 / 268 and 7 / 152.
  const approach = actor.track.find(([, [x, y]]) =>
    Math.min(Math.hypot(Math.abs(x) - d, y - d), Math.hypot(x, y - 2 * d)) < 0.6,
  )
  const dense = view === current && approach ? Math.floor((approach[0] - 0.4) * 120) : Infinity
  for (let frame = Math.round(setupStart * 120); frame <= 2 * Math.ceil(play.duration * 60); frame++) {
    const t = Math.min(frame / 120, play.duration)
    if (frame % 2 && (frame < dense || t === play.duration)) continue
    const pose = batter
      ? view.swingPose(play, actor, t, batting, base)
      : view.playerPose(play, actor, Math.min(t, fieldEnd), contact, events, base)
    for (const [i, leg] of pose.legs.entries()) {
      view.fitToBase(leg, base)
      const { ankle, bank, heel, toe } = leg
      const matrix = shoes[i]
      matrix.makeRotationFromEuler(rotation.set(bank, -heel, -toe, 'ZYX')).setPosition(ankle)
      toes[i].copy(balls[i]).applyMatrix4(matrix)
      const overlap = bagOverlap(ankle, d, matrix)
      result.depth = Math.max(result.depth, overlap)
      const x = ankle.x * pose.mirror
      if (i === 0 && Math.hypot(x - d, ankle.y - d) < 0.15 && Math.abs(ankle.z - 0.182) < 1e-6)
        result.leftOnFirst = true
      if (t === 17.05 && x < -d / 2 && Math.abs(overlap) < 0.001)
        result.third = true
    }
    const ankles = pose.legs[0].ankle.distanceTo(pose.legs[1].ankle)
    // Each cleat fits inside a 24 cm radius about its ankle.
    if (frame >= dense && ankles < 0.48)
      assert.ok(shoesApart(), `play ${play.index} actor ${actor.id} at ${t}s: check toe against heel`)
    if (frame % 2) continue
    const forefeet = toes[0].distanceTo(toes[1])
    result.ankles = Math.min(result.ankles, ankles)
    result.forefeet = Math.min(result.forefeet, forefeet)
    if (play.pitch.fair && (!batter || t >= batting.finish + 0.31)) {
      result.runningAnkles = Math.min(result.runningAnkles, ankles)
      result.runningForefeet = Math.min(result.runningForefeet, forefeet)
    }
    result.frames++
  }
  return result
}

function summary() {
  return {
    frames: 0,
    ankles: Infinity,
    forefeet: Infinity,
    runningAnkles: Infinity,
    runningForefeet: Infinity,
    depth: 0,
  }
}

const gaps = ['ankles', 'forefeet', 'runningAnkles', 'runningForefeet']
function include(total, result) {
  total.frames += result.frames
  total.depth = Math.max(total.depth, result.depth)
  for (const key of gaps) total[key] = Math.min(total[key], result[key])
}

for (const seed of [1, 2, 3, 4, 5, 6, 7, 8, 9, 16, 23, 35]) {
  test(`runner cleats clear each other and the bags on every frame in game ${seed}`, (t) => {
    const game = JSON.parse(execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', '../sim/Cargo.toml',
      '-p', 'bb_game', '--example', 'three_replay', '--', '--stdout', String(seed), '--whole-game',
    ], { maxBuffer: 64 * 1024 * 1024 }))
    const total = summary()
    const baseline = summary()
    let plays = 0
    let runners = 0
    let checked = false
    for (const play of game.plays) {
      const moving = play.actors.filter((a) => !a.fielding && a.track.length > 1)
      if (!moving.length) continue
      plays++
      for (const actor of moving) {
        runners++
        if (!vertices) {
          const world = new Group()
          playerRig(world, { scene, maps: {} }, actor, 1)
          vertices = world.getObjectByName('cleat').geometry.attributes.position
        }
        const label = `game ${seed} play ${play.index} runner ${actor.id}`
        const now = measure(current, play, actor, game.park.base)
        include(total, now)
        assert.ok(now.ankles >= 0.14 && now.forefeet >= 0.14, `${label} spacing ${JSON.stringify(now)}`)
        assert.ok(now.depth <= 1e-6, `${label} bag penetration ${now.depth} m`)
        if (main) {
          const before = measure(main, play, actor, game.park.base)
          include(baseline, before)
          for (const key of gaps)
            assert.ok(now[key] >= before[key] - 1e-6, `${label} ${key} ${now[key]} vs ${before[key]} m`)
          assert.ok(now.depth <= before.depth + 1e-6, `${label} bag ${now.depth} vs ${before.depth} m`)
        }
        if (actor.id !== play.batter) continue
        if (seed === 23 && play.index === 254) {
          checked = true
          assert.ok(now.leftOnFirst, 'Torres must plant his inside foot on first')
          assert.ok(now.runningForefeet >= 0.172, 'Torres must clear the later pivot')
        }
        if (seed === 35 && play.index === 171) {
          checked = true
          assert.ok(now.runningForefeet >= 0.232, 'Scott must clear the turn back to first')
        }
        if (seed === 3 && play.index === 232) {
          checked = true
          assert.ok(now.third, 'Morgan must plant on third at 17.05 s')
        }
      }
    }
    assert.ok(plays > 0)
    if ([3, 23, 35].includes(seed)) assert.ok(checked, `missing regression play in game ${seed}`)
    t.diagnostic(JSON.stringify({ seed, plays, runners, total, main: main && baseline }))
  })
}
