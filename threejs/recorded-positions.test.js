import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { tmpdir } from 'node:os'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { keepRunning } from './ease-down.js'
import { momentAt, stagedPlay } from './moment.js'
import { review } from './review.js'
import { scoreFrame } from './park-board.js'
import { readTimeline, savedPlayRecording } from './saved-play.js'
import { ballAt, poseAt } from './tracks.js'
import { umpireSignals } from './umpires.js'

// Every saved play against the game's own reading of the same file: what the
// Rust functions bb_timeline_info and bb_timeline_sample answer (#215).
const NEAR_M = 0.01
// The numbers of BbPlayInfo.pitch_call.
const CALLS = [null, 'Ball', 'CalledStrike', 'SwingingStrike', 'Foul', 'FoulTip', 'InPlay', 'HitByPitch']
const FOLDER = new URL('../saved-plays/', import.meta.url)
const saves = fs.readdirSync(FOLDER).filter((file) => file.endsWith('.timeline')).sort().map((file) => {
  const name = file.slice(0, -'.timeline'.length)
  const bytes = new Uint8Array(fs.readFileSync(new URL(file, FOLDER)))
  const toml = fs.readFileSync(new URL(name + '.toml', FOLDER), 'utf8')
  const open = () => {
    const { park, plays: [recorded] } = savedPlayRecording(toml, bytes)
    const play = stagedPlay(recorded, park)
    return { park, recorded, play, info: review(play) }
  }
  return { name, path: fileURLToPath(new URL(file, FOLDER)), line: readTimeline(bytes), open, ...open() }
})

// Ten times a second, and just before, at and just after each key moment.
function times({ line }) {
  const all = new Set()
  for (let i = -10; i <= line.duration * 10; i++) all.add(i / 10)
  const keys = [...line.markers.map((m) => m.t), ...line.ball.flatMap(({ knots }) => [knots[0]?.[0], knots.at(-1)?.[0]])]
  for (const key of keys)
    for (const off of [-0.05, -0.001, 0, 0.001, 0.05]) if (key != null) all.add(key + off)
  // The game reads its clock as a 32-bit number.
  return [...new Set([...all].map(Math.fround))].filter((t) => t <= line.duration).sort((a, b) => a - b)
}

// Read them with a small C program on the game's library, as any other client would.
function readGame(asked) {
  const sim = fileURLToPath(new URL('../sim/', import.meta.url))
  const built = sim + 'target/release'
  execFileSync('cargo', ['build', '--quiet', '--locked', '--release', '--manifest-path', sim + 'Cargo.toml', '-p', 'bb_ffi', '--lib'])
  const folder = fs.mkdtempSync(tmpdir() + '/timeline-reading-')
  try {
    const program = folder + '/timeline-reading'
    execFileSync(process.env.CC ?? 'cc', ['timeline-reading.c', '-I', sim + 'crates/bb_ffi/include',
      '-L', built, '-lbb_ffi', '-Wl,-rpath,' + built, '-o', program])
    const input = asked.map(({ path, at }) => `${path}\n${at.length} ${at.join(' ')}\n`).join('')
    return JSON.parse(execFileSync(program, { input, maxBuffer: 256 * 1024 * 1024 }))
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}

const readings = readGame(saves.map((save) => ({ path: save.path, at: times(save) })))
const apart = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]))
const flat = ([x, y]) => [x, y]

test('the ball and every player are read within 1 cm of the game', () => {
  let count = 0
  saves.forEach(({ name, recorded }, i) => {
    for (const { t, ball, actors } of readings[i].frames) {
      const at = `${name} at ${t}`
      assert.ok(apart(ballAt(recorded.ball, t).toArray(), ball) < NEAR_M, `${at}: the ball`)
      assert.deepEqual(recorded.actors.map((a) => a.id), actors.map(([id]) => id), `${at}: the same men`)
      actors.forEach(([id, place], n) =>
        assert.ok(apart(poseAt(recorded.actors[n].track, t).position.toArray(), place) < NEAR_M, `${at}: man ${id}`))
      count++
    }
  })
  assert.ok(count > 100, 'there are readings to compare')
})

test('the call, the outs and the score are the same as in the game', () => {
  let outs = 0
  saves.forEach(({ name, recorded, play, info, park }, i) => {
    const game = readings[i]
    const { before, after, call, contact } = recorded.pitch
    assert.deepEqual([recorded.index, recorded.batter, recorded.summary], [game.index, game.batter, game.summary], name)
    assert.equal(contact ?? -1, Math.fround(game.contact), name)
    // The game calls a hit ball fair or foul from where it comes down; the ruling is in its words.
    if (contact == null) assert.equal(call, CALLS[game.pitchCall], name)
    const { bases, ...board } = game.after
    const signals = umpireSignals(play, info.events, park.base)
    const shown = scoreFrame(play, true, play.duration, signals)
    assert.deepEqual(shown.score, board.score, name)
    if (board.inning === before.inning && board.top === before.top) {
      assert.deepEqual({ ...shown, bases: shown.bases.reduce((bits, id, n) => bits | (id == null ? 0 : 1 << n), 0) },
        { ...board, bases }, name)
      assert.equal(shown.outs - before.outs, game.calls, `${name}: one call for each out`)
    } else assert.equal(shown.outs, 3, `${name}: the half is over`)
    outs += game.calls
    assert.equal(after.outs, shown.outs, name)
  })
  assert.ok(outs, 'the saves have outs')
})

// The viewer lets a runner brake onto a base over a few steps (#204), walks a man who has scored
// off the field, gives the pivot man a step away from the slide and has a fielder leave the bag to
// the runner who is on it (#240, bag-room.test.js) and the lane to one he tags (#244, body-tag.test.js). A man on the run goes on past the last sample of a
// recording that ends between two others (#247, ease-down.test.js). On a clear foul the hitter and
// the runners stop when they see it, and the fielders go round him (#248, foul-read.test.js). An
// outfielder who hops into his throw goes on toward his target (#251, crow-hop.test.js). A man
// goes to a throw that is off line (#252, wide-throw.test.js) and round a teammate who is in his way
// (#255, pass-behind.test.js). The rest stay on their paths.
function movedOnPurpose({ recorded, play, park }, actor, t) {
  const own = recorded.actors.find((a) => a.id === actor.id).track
  if (t > own.at(-1)[0] && own.length > 1) return 'done'
  if (actor.scoredAt != null && t > actor.scoredAt) return 'scored'
  if (play.pivotSlide?.fielder === actor.id && t > play.pivotSlide.at) return 'pivot'
  if (actor.beside) return 'beside'
  if (actor.own && play.catches?.some((c) => c.hop && c.id === actor.id && t > c.at)) return 'hops'
  if (actor.toThrow?.some((move) => t > move.from && t < move.home)) return 'to a throw'
  if (actor.passes?.some((move) => t > move.from && t < move.home)) return 'round a teammate'
  if (play.foulStay != null && actor.fielding && t > play.pitch.contact) return 'goes round'
  if (play.foulSeen != null && !actor.fielding && (actor.id === play.foulStay || t > play.foulSeen)) return 'foul'
  const cut = keepRunning(recorded, park.base).actors.find((a) => a.id === actor.id).track
  if (cut !== own && t > cut.at(-1)[0]) return 'runs on'
  if (t > actor.asideFrom) return 'aside'
  return actor.fielding || actor.track === own ? null : 'runner'
}

test('the ball and the players on the screen are where the game has them', () => {
  const seen = { flying: 0, held: 0, onPath: 0, runner: 0 }
  saves.forEach((save, i) => {
    const { name, line, play, info, park } = save
    const receives = info.events[0]?.receive ? info.events[0].at : Infinity
    // An older recording can let go of the ball up to one sample before its flight starts.
    // An outfielder who hops lets it go a little farther along its flight.
    const late = info.events.filter((e) => e.throwAt != null).map((e) => ({ leaves: e.throwAt, by: e.hop ? 0.08 : 0.02 }))
    for (const { t, ball, holder, actors } of readings[i].frames) {
      const at = `${name} at ${t}`
      const moment = momentAt(play, t, info, park)
      const free = holder < 0 && t >= play.ball[0][0] && t <= Math.min(info.ballEnd, play.ball.at(-1)[0]) && t < receives
      if (free && !late.some(({ leaves, by }) => t < leaves && leaves - t < by)) {
        assert.ok(moment.ballVisible, `${at}: the ball is shown`)
        assert.ok(apart(moment.ball.toArray(), ball) < NEAR_M, `${at}: the ball in the air`)
        seen.flying++
      }
      actors.forEach(([id, place]) => {
        const actor = play.actors.find((a) => a.id === id)
        const why = movedOnPurpose(save, actor, t)
        const off = apart(flat(poseAt(actor.track, t).position.toArray()), flat(place))
        if (!why) {
          assert.ok(off < NEAR_M, `${at}: the path of ${id} is ${off} m away`)
          // His hips can lead his feet: a pitcher's stride is the longest.
          const { pelvis, mirror } = moment.poseOf(actor)
          assert.ok(apart([pelvis.x * mirror, pelvis.y], flat(place)) < 1.5, `${at}: the body of ${id}`)
          seen.onPath++
        } else if (why === 'runner') {
          assert.ok(off < 2, `${at}: runner ${id} is ${off} m away`)
          seen.runner++
        } else if (why === 'runs on') assert.ok(off < 1, `${at}: ${id} is ${off} m ahead of the last sample`)
        else if (why === 'hops') assert.ok(off < 2, `${at}: ${id} is ${off} m from his path`)
        else if (why === 'to a throw') assert.ok(off < 1.05, `${at}: ${id} is ${off} m from his path`)
        else if (why === 'goes round') assert.ok(off < 1, `${at}: ${id} is ${off} m from his path`)
        // He has the ball in his hand or glove, in reach of where the game has him.
        if (id === holder && line.duration > t && !why) {
          assert.ok(moment.ballVisible && apart(moment.ball.toArray(), place) < 2.6, `${at}: ${id} has the ball`)
          seen.held++
        }
      })
    }
  })
  assert.ok(Object.values(seen).every(Boolean), JSON.stringify(seen))
})

test('a rewind and another speed show the same moment', () => {
  const drawn = ({ play, info, park }, t) => {
    const moment = momentAt(play, t, info, park)
    return { ball: moment.ball.toArray(), shown: moment.ballVisible, men: play.actors.map((a) => structuredClone(moment.poseOf(a))) }
  }
  // The four recordings of the first demo and others like them: one play for each kind of call.
  const kinds = new Map(saves.map((save) => [`${save.play.pitch.call} ${save.info.events.length}`, save]))
  assert.ok(kinds.size > 3)
  for (const save of kinds.values()) {
    const { name, line, open } = save
    const keys = [0, ...line.markers.map((m) => m.t)].flatMap((t) => [t - 0.001, t + 0.001]).filter((t) => t <= line.duration)
    // Opened again for each way of getting there, so that nothing is kept from the last one.
    const straight = open()
    const expected = keys.map((t) => drawn(straight, t))
    for (const step of [1 / 60, 1 / 6]) {
      const played = open()
      for (let t = -1; t < played.play.duration; t += step) drawn(played, t)
      for (let k = keys.length - 1; k >= 0; k--)
        assert.deepEqual(drawn(played, keys[k]), expected[k], `${name}: back at ${keys[k]}`)
    }
  }
})
