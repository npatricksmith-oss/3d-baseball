// The check of the runners' shoes against each other, the bags and main's viewer.
// runner-clearance.test.js runs it on saved plays and runner-games/ on whole games.
import test, { after } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { Euler, Group, Matrix4, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { bagPenetration } from './cleat.js'
import { stealSlide } from './field-slide.js'
import { playerRig } from './rig.js'
import { wholeGame } from './replay-fixtures.js'
import { playStart } from './swing.js'
import { pitchEnd } from './tracks.js'

// Run both viewers on the very same tracks. A supplied snapshot also
// works in an archive or shallow checkout without origin/main.
function baselineDir() {
  if (process.env.RUNNER_BASELINE) return process.env.RUNNER_BASELINE
  const dir = mkdtempSync('node_modules/runner-main-')
  after(() => rmSync(dir, { recursive: true, force: true }))
  const archive = execFileSync('git', [
    '-C', '..', 'archive', 'origin/main:threejs', '--', '*.js', 'package.json',
  ], { maxBuffer: 8 * 1024 * 1024 })
  execFileSync('tar', ['-x', '-C', dir], { input: archive })
  return dir
}

async function viewer(dir) {
  const load = (name) => import(pathToFileURL(resolve(dir, name)))
  const { review } = await load('review.js')
  const { swingPose } = await load('swing.js')
  const { playerPose } = await load('defense.js')
  const { fitToBase } = await load('motion.js')
  return { review, swingPose, playerPose, fitToBase }
}

const current = await viewer('.')
const main = await viewer(baselineDir())
export const tolerance = 1e-6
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
const shoeCenter = new V(-0.05, 0, -0.04)
let mesh, vertices

// Vertical penetration of the actual cleat triangles into field.js's
// 46 x 46 x 9 cm bag, including its 26 mm rounded shoulder.
function bagOverlap(ankle, d, matrix) {
  if (ankle.z > 0.34) return -Infinity
  const x = ankle.y > 1.5 * d ? 0 : Math.sign(ankle.x) * d
  const y = x ? d : 2 * d
  if (Math.hypot(ankle.x - x, ankle.y - y) > 0.58) return -Infinity
  return bagPenetration(mesh, matrix, x, y)
}

// How far apart the shoes are along one direction. Disjoint intervals
// prove the meshes cannot intersect.
function gapAlong(axis) {
  let left = Infinity
  let right = -Infinity
  for (let j = 0; j < vertices.count; j++) {
    left = Math.min(left, vertex.fromBufferAttribute(vertices, j).applyMatrix4(shoes[0]).dot(axis))
    right = Math.max(right, vertex.fromBufferAttribute(vertices, j).applyMatrix4(shoes[1]).dot(axis))
  }
  return left - right
}

// A toe can hit the opposite heel even with well-separated forefeet.
// Project the vertices onto the line between the two shoe centres.
function shoeGap(closest) {
  const center = (m) => shoeCenter.clone().applyMatrix4(m)
  const axis = center(shoes[0]).sub(center(shoes[1]))
  // Both shoes fit in 16 cm spheres about these centres. Use their
  // gap to skip frames that cannot set a new minimum.
  const distance = axis.length()
  if (distance - 0.32 >= closest) return closest
  const gap = gapAlong(axis.clone().normalize())
  if (gap > floors.shoeGap) return gap
  // Two shoes side by side at an angle can overlap along that line and
  // still stand clear. Look along the length and width of each as well.
  const sides = shoes.flatMap((m) => [0, 1].map((i) => new V().setFromMatrixColumn(m, i)))
  return Math.max(gap, ...sides.map((side) => gapAlong(side.multiplyScalar(Math.sign(side.dot(axis))))))
}

const bagAt = (bag, base) => {
  const d = base / Math.SQRT2
  return [[d, d], [0, 2 * d], [-d, d]][bag - 1]
}

// Whether his recorded path goes over the middle of a bag.
function passes(actor, bx, by) {
  for (let j = 1; j < actor.track.length; j++) {
    const [, [x, y]] = actor.track[j - 1]
    const [, [u, v]] = actor.track[j]
    const dx = u - x, dy = v - y
    const projection = ((bx - x) * dx + (by - y) * dy) / (dx * dx + dy * dy || 1)
    const t = Math.min(1, Math.max(0, projection))
    if (Math.hypot(x + t * dx - bx, y + t * dy - by) <= 0.28) return true
  }
  return false
}

// Whether the recording goes on for a step after he is over that bag.
const goesPast = (actor, bx, by) => {
  const [, [x, y]] = actor.track.at(-1)
  return passes(actor, bx, by) && Math.hypot(x - bx, y - by) > 0.6
}

// Scoreboard advances require every intervening bag, even if both
// viewers used to miss it. Include scoring runs, returns and crossings
// before an out (the next half's scoreboard can already be empty).
function requiredBags(play, actor, base) {
  const { before, after, fair } = play.pitch
  const start = before.bases.indexOf(actor.id) + 1
  const [x, y] = actor.track.at(-1)[1]
  const scores = /home run/i.test(play.summary) || Math.hypot(x, y) < 0.28
  const end = scores ? 4 : after.bases.indexOf(actor.id) + 1
  const required = new Set()
  for (let bag = start + 1; bag <= Math.min(end, 3); bag++) required.add(bag)
  const d = base / Math.SQRT2
  for (const [i, [bx, by]] of [[d, d], [0, 2 * d], [-d, d]].entries()) {
    if (actor.id === play.batter && !fair) continue
    if (passes(actor, bx, by)) required.add(i + 1)
  }
  return required
}

// The saved tracks exercise particular movements even after the simulation
// changes. Derive their timing and identity from the runner's route.
function movement(play, actor, base) {
  const d = base / Math.SQRT2
  const { before, after } = play.pitch
  const from = before.bases.indexOf(actor.id) + 1
  const to = after.bases.indexOf(actor.id) + 1
  const [finish, [x, y]] = actor.track.at(-1)
  const batter = actor.id === play.batter
  const homer = /home run/i.test(play.summary)
  const fly = play.catches?.find((c) => c.caughtInAir)
  const longLead = from === 1 && actor.track.some(([, [x, y]]) => Math.hypot(x - d, y - d) > 4)
  const toThird = ([, [x, y]]) => Math.hypot(x + d, y - d)
  const [third] = actor.track.reduce((a, b) => toThird(a) < toThird(b) ? a : b)
  return {
    homer,
    solo: homer && before.bases.every((id) => id == null),
    third,
    // A catch sends a runner with a long lead back to first at a walk.
    returnAt: longLead && to === 1 && !play.dive && fly ? finish : null,
    tagUp: from === 3 && Math.hypot(x, y) < 0.28 ? fly?.at : null,
    pastSecond: from === 1 && actor.track.some(([, [x]]) => x < -1),
    wideDouble: batter && to === 2 && Math.hypot(x, y - 2 * d) > 0.28,
    overrun: batter && to === 1 && actor.track.some(([, [x, y]]) => x > d + 1 && y > d + 1),
  }
}

// A man who goes in head first touches the bag with his hand, not a shoe.
// The open hand is laid on top of the 9 cm bag, inside its edge. Tagged out
// just short of it, he touches nothing.
// The game says when his hand meets the bag (`at`). Then he slides on past it, up to half a
// metre by the end of the slide, so look at that moment and just after it.
function handTouch(play, actor, base) {
  const own = play.slides?.find((s) => s.runner === actor.id && s.headFirst && s.at != null && s.base < 4)
  if (own) {
    const on = [0, 0.03, 0.06].some((late) => handOn(play, actor, base, { ...own, end: own.at + late }))
    return { bag: own.base, on }
  }
  const slide = stealSlide(play, actor)
  if (!slide?.headFirst) return null
  const bag = slide.from ? 3 : 2
  if (!slide.touched) return { bag, on: !play.pitch.after.bases.includes(actor.id) }
  return { bag, on: handOn(play, actor, base, slide) }
}

function handOn(play, actor, base, { base: bag, from, end }) {
  const { timing, events } = current.review(play)
  const { arms } = current.playerPose(play, actor, Math.min(end, play.duration), timing?.contact ?? pitchEnd(play, events), events, base)
  const d = base / Math.SQRT2
  const [x, y] = (bag ?? (from ? 3 : 2)) === 3 ? [-d, d] : [0, 2 * d]
  return arms.some(({ hand }) => Math.hypot(hand.x - x, hand.y - y) < 0.23 && hand.z < 0.16)
}

function measure(view, play, actor, base, route) {
  // Older viewers expect a bat track on every pitch. Share the pickoff's
  // clock with them while still measuring each viewer's own footwork.
  const clock = play.pitch.call === 'Pickoff' ? current : view
  const { batting, timing, events, ballEnd, fieldEnd } = clock.review(play)
  const contact = timing?.contact ?? pitchEnd(play, events) ?? Math.min(ballEnd, play.ball.at(-1)[0])
  const batter = actor.id === play.batter
  const d = base / Math.SQRT2
  const toes = [new V(), new V()]
  const result = summary()
  const poseAt = (t) =>
    batter
      ? view.swingPose(play, actor, t, batting, base)
      : view.playerPose(play, actor, Math.min(t, fieldEnd), contact, events, base)
  function footAt(t, i) {
    const leg = poseAt(t).legs[i]
    const dirt = leg.ankle.z
    view.fitToBase(leg, base)
    const { ankle, bank, heel, toe } = leg
    const foot = balls[i].clone().applyEuler(rotation.set(bank, -heel, -toe, 'ZYX')).add(ankle)
    return { t, ankle, foot, lifted: ankle.z > dirt + tolerance }
  }
  // A frame can straddle the instant the last stud clears a shoulder.
  // Bracket that transition to within 0.1 ms to distinguish a snap from
  // ordinary travel during a fast stride.
  function transition(a, b, i) {
    while (b.t - a.t > 0.0001 + 1e-12) {
      const middle = footAt((a.t + b.t) / 2, i)
      if (a.lifted === middle.lifted) a = middle
      else b = middle
    }
    result.jump = Math.max(result.jump, a.ankle.distanceTo(b.ankle), a.foot.distanceTo(b.foot))
  }
  const previous = []
  // A recording can move a runner faster than anyone runs: two metres
  // sideways in a tenth of a second, say. No leg can follow that. A foot
  // kept to the length of its leg hangs behind and then drops onto its
  // print, so the speed of a foot is not judged around such a jump.
  const jumps = []
  for (let k = 1; k < actor.track.length; k++) {
    const [t0, [x0, y0]] = actor.track[k - 1]
    const [t1, [x1, y1]] = actor.track[k]
    if (t1 > t0 && Math.hypot(x1 - x0, y1 - y0) / (t1 - t0) > 11) jumps.push((t0 + t1) / 2)
  }
  result.jumps = jumps.length
  // On a tag-up a momentary snap off the shoulder of third can fall
  // entirely between frames. Check the first quarter second after the catch.
  if (route?.tagUp != null) {
    for (const i of [0, 1]) {
      let prev = footAt(route.tagUp, i)
      for (let j = 1; j <= 2500; j++) {
        const next = footAt(route.tagUp + j / 10000, i)
        transition(prev, next, i)
        prev = next
      }
    }
  }
  result.bags = new Set()
  result.bags60 = new Set()
  result.settled = new Set()
  result.returnClearance = []
  result.contactGap = [Infinity, Infinity, Infinity]
  // Compare all frames at the viewer's 60 Hz. From the approach to a
  // raised bag, also check the meshes halfway between frames. This
  // catches short heel passes between frames.
  const approach = actor.track.find(([, [x, y]]) =>
    Math.min(Math.hypot(Math.abs(x) - d, y - d), Math.hypot(x, y - 2 * d)) < 0.6,
  )
  const dense = approach ? Math.floor((approach[0] - 0.4) * 120) : Infinity
  // With a runner on, the recorded setup starts before the default
  // windup. Include the original touch before he takes his lead.
  const start = Math.floor((playStart(play)) * 120)
  for (let frame = start; frame <= 2 * Math.ceil(play.duration * 60); frame++) {
    const t = Math.min(frame / 120, play.duration)
    if (frame % 2 && (frame < dense || t === play.duration)) continue
    const pose = poseAt(t)
    // Check the last walking step before the cleat reaches first. After that
    // the foot on the bag can hold him.
    const remaining = (route?.returnAt ?? Infinity) - t
    const returning = remaining >= 0.28 && remaining <= 0.43
    let lowest = Infinity
    for (const [i, leg] of pose.legs.entries()) {
      const dirt = leg.ankle.z
      view.fitToBase(leg, base)
      const { ankle, bank, heel, toe } = leg
      const matrix = shoes[i]
      matrix.makeRotationFromEuler(rotation.set(bank, -heel, -toe, 'ZYX')).setPosition(ankle)
      toes[i].copy(balls[i]).applyMatrix4(matrix)
      if (view === current && frame >= dense) {
        const last = previous[i]
        const lifted = ankle.z > dirt + tolerance
        const foot = toes[i].clone()
        const now = { t, ankle, foot, lifted }
        if (last) {
          if (!jumps.some((at) => Math.abs(t - at) < 0.25))
            result.vertical = Math.max(
              result.vertical,
              Math.abs(ankle.z - last.ankle.z),
              Math.abs(foot.z - last.foot.z),
            )
          if (lifted !== last.lifted) transition(last, now, i)
        }
        previous[i] = now
      }
      const overlap = bagOverlap(ankle, d, matrix)
      result.depth = Math.max(result.depth, overlap)
      const x = ankle.x * pose.mirror
      // Count even a penetrating touch on main as an obligation. A
      // successful touch here must clear the surface as well as reach it.
      const bag = ankle.y > 1.5 * d ? 2 : x > 0 ? 1 : 3
      result.contactGap[bag - 1] = Math.min(result.contactGap[bag - 1], Math.abs(overlap))
      if (overlap >= -(view === main ? 0.001 : tolerance)) {
        result.bags.add(bag)
        if (!(frame % 2)) result.bags60.add(bag)
        if (t < play.duration) result.settled.add(bag)
      }
      // Compare with this very shoe before fitting, so ordinary flight,
      // heel roll and banking never count as lift supplied by the bag.
      if (overlap === -Infinity) result.offBag = Math.max(result.offBag, ankle.z - dirt)
      if (overlap < -tolerance) result.unsupported = Math.max(result.unsupported, ankle.z - dirt)
      if (returning) {
        for (let j = 0; j < vertices.count; j++)
          lowest = Math.min(lowest, vertex.fromBufferAttribute(vertices, j).applyMatrix4(matrix).z)
      }
      if (i === 0 && Math.hypot(x - d, ankle.y - d) < 0.15 && Math.abs(ankle.z - 0.182) < 1e-6)
        result.leftOnFirst = true
      if (route && Math.abs(t - route.third) < 0.09 && bag === 3 && Math.abs(overlap) < 0.001)
        result.third = true
    }
    const ankles = pose.legs[0].ankle.distanceTo(pose.legs[1].ankle)
    if (returning) result.returnClearance.push(lowest)
    const gap = shoeGap(result.shoeGap)
    if (gap < result.shoeGap) {
      result.shoeGap = gap
      result.closestAt = t
    }
    result.samples++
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
    samples: 0,
    touches: 0,
    required: 0,
    jump: 0,
    vertical: 0,
    shoeGap: Infinity,
    unsupported: 0,
    offBag: 0,
    worstTouch: 0,
    jumps: 0,
    ankles: Infinity,
    forefeet: Infinity,
    runningAnkles: Infinity,
    runningForefeet: Infinity,
    depth: 0,
  }
}

const gaps = ['shoeGap', 'ankles', 'forefeet', 'runningAnkles', 'runningForefeet']
// Metres. A little under the least of each over every runner in games
// 1–35 with the open stride: 0.006, 0.182, 0.157, 0.247 and 0.173.
// (The push-off stride before it measured 0.006, 0.182, 0.181, 0.253 and
// 0.181, and the one before that 0.010, 0.195, 0.193, 0.263 and 0.193.)
// Shoes on two lines as close as a real runner's pass nearer to each other.
// The gap between the soles still says whether they touch.
// A shoe is 11 cm wide, so forefeet 14 cm apart are 3 cm clear of each other. The saved plays
// below have the same floor.
const floors = { shoeGap: 0.001, ankles: 0.14, forefeet: 0.14, runningAnkles: 0.14, runningForefeet: 0.14 }
function include(total, result) {
  total.frames += result.frames
  total.samples += result.samples
  total.touches += result.bags.size
  for (const bag of result.bags)
    total.worstTouch = Math.max(total.worstTouch, result.contactGap[bag - 1])
  total.jumps += result.jumps ?? 0
  total.offBag = Math.max(total.offBag, result.offBag)
  total.unsupported = Math.max(total.unsupported, result.unsupported)
  total.jump = Math.max(total.jump, result.jump)
  total.vertical = Math.max(total.vertical, result.vertical)
  total.depth = Math.max(total.depth, result.depth)
  for (const key of gaps) total[key] = Math.min(total[key], result[key])
}

function checkMovement(checked, route, batter, now, label) {
  if (route.returnAt != null) {
    checked.add('return to first')
    assert.ok(now.returnClearance.length >= 17, label)
    assert.ok(Math.max(...now.returnClearance) < 0.001, `${label} needs a supporting cleat on the dirt`)
  }
  if (route.tagUp != null) checked.add('tag up from third')
  if (route.pastSecond) {
    checked.add('first through second')
    assert.ok(now.bags60.has(2), `${label} must plant on second before leaving`)
  }
  if (!batter) return
  if (route.solo) checked.add('solo home run')
  if (route.homer) assert.ok(now.third, `${label} missed third during the turn`)
  if (route.wideDouble) {
    checked.add('wide double')
    assert.ok(now.leftOnFirst, `${label} must plant the inside foot on first`)
    assert.ok(now.runningForefeet >= 0.172, `${label} must clear the later pivot`)
  }
  if (route.overrun) {
    checked.add('overrun')
    assert.ok(now.runningForefeet >= 0.172, `${label} must clear the turn back to first`)
  }
}

export function checkClips(t, source, clips, base, checked) {
  const total = summary()
  const baseline = summary()
  let plays = 0
  let runners = 0
  for (const play of clips) {
    const moving = play.actors.filter(
      (a) => !a.fielding && (a.id !== play.batter || a.track.length > 1),
    )
    const homer = /home run/i.test(play.summary)
    if (homer) assert.ok(moving.some((a) => a.id === play.batter), 'missing home run trot')
    if (!moving.length) continue
    plays++
    for (const actor of moving) {
      runners++
      if (!vertices) {
        const world = new Group()
        playerRig(world, { scene, maps: {} }, actor, 1)
        mesh = world.getObjectByName('cleat').geometry
        vertices = mesh.attributes.position
        for (let j = 0; j < vertices.count; j++)
          assert.ok(vertex.fromBufferAttribute(vertices, j).distanceTo(shoeCenter) < 0.16)
      }
      const label = `${source} play ${play.index} runner ${actor.id}`
      const route = checked && movement(play, actor, base)
      const now = measure(current, play, actor, base, route)
      const before = measure(main, play, actor, base)
      include(total, now)
      include(baseline, before)
      const required = requiredBags(play, actor, base)
      total.required += required.size
      const hand = handTouch(play, actor, base)
      if (hand) assert.ok(hand.on, `${label} has no hand on base ${hand.bag}`)
      for (const bag of required) if (bag !== hand?.bag)
        assert.ok(now.bags60.has(bag), `${label} missed required base ${bag}`)
      // In a ten-thousandth of a second. A shoe that slips down the round side of a bag as he
      // steps off it goes a little farther than one in a fast stride.
      assert.ok(now.jump < 0.004, `${label} ankle/foot jump ${now.jump} m`)
      // The fastest a foot rises or falls in one 120 Hz frame. A sprinter's
      // heel comes up toward his seat at 8 to 9 m/s straight after the
      // push (MOTION-REFERENCES.md, Running at full speed), about 7.5 cm
      // a frame and 8 cm for the quickest men, a little more with the heel as high as on film. Anything quicker than this is a
      // foot jumping, not running.
      assert.ok(now.vertical < 0.09, `${label} vertical step ${now.vertical} m`)
      for (const key of ['bags60', 'bags'])
        for (const bag of before[key]) {
          if (bag === hand?.bag) continue
          // A hitter who runs out a foul can be a stride short of first when the
          // recording stops, or just over it. Which foot is down by then is chance.
          if (!required.has(bag) && !goesPast(actor, ...bagAt(bag, base))) continue
          // A recording can stop with a foot still coming down onto a bag
          // the runner does not have to touch: a hitter running out a foul,
          // say. Whether the studs have met it on that very last frame is
          // chance. Ask only that they are about to.
          if (!before.settled.has(bag) && !required.has(bag)) {
            const gap = now.contactGap[bag - 1]
            assert.ok(gap < 0.005, `${label} stops ${gap} m from base ${bag}`)
            continue
          }
          assert.ok(now[key].has(bag), `${label} missed base ${bag} (${key})`)
        }
      assert.ok(now.offBag <= tolerance, `${label} lift beyond bag ${now.offBag} m`)
      assert.ok(now.unsupported <= tolerance, `${label} unsupported lift ${now.unsupported} m`)
      assert.ok(now.shoeGap > 0, `${label} check toe against heel at ${now.closestAt} s`)
      assert.ok(now.depth <= tolerance, `${label} bag penetration ${now.depth} m`)
      assert.ok(now.ankles >= 0.14 && now.forefeet >= 0.14, `${label} spacing ${JSON.stringify(now)}`)
      // A change of stride moves every footprint, so a runner's shoes
      // may pass closer than they did on main for that same run. They
      // may not pass closer than the limits above, unless main was
      // already tighter there.
      for (const key of gaps) {
        const least = Math.min(before[key], floors[key])
        assert.ok(now[key] >= least - tolerance, `${label} ${key} ${now[key]} vs ${least} m`)
      }
      if (actor.id === play.batter && homer)
        assert.deepEqual(now.bags60, new Set([1, 2, 3]), `${label} must touch all three bags`)
      if (checked) checkMovement(checked, route, actor.id === play.batter, now, label)
    }
  }
  assert.ok(plays > 0)
  t.diagnostic(JSON.stringify({ source, plays, runners, total, main: baseline }))
}

// Every play of whole games `first` to `last`. A game takes about a minute, so
// runner-games/ gives each file three of them and the files run side by side.
export function checkGames(first, last) {
  for (let seed = first; seed <= last; seed++) {
    test(`runner cleats clear each other and the bags on every frame in game ${seed}`, (t) => {
      const game = wholeGame(seed)
      checkClips(t, 'game ' + seed, game.plays, game.park.base)
    })
  }
}
