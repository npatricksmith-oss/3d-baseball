import assert from 'node:assert/strict'
import test from 'node:test'
import { between } from './crew-look.js'
import { activeBenchCrew, dugoutPose, dugoutRoster, turningPoint } from './dugouts.js'
import { easeDown } from './ease-down.js'
import { angle } from './motion.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playStart } from './swing.js'
import { clapsAt, coachPose, firstCoach, thirdCoach } from './third-coach.js'
import { ballAt, poseAt } from './tracks.js'
import { umpirePose, umpireSignals, umpires } from './umpires.js'

const { park, plays: recorded } = wholeGame(1)
const base = park.base
const plays = recorded.map((p, i) => {
  const play = easeDown(p, park, recorded[i + 1])
  const { events } = review(play)
  return { play, events, signals: umpireSignals(play, events, base) }
})
const coaches = [firstCoach, thirdCoach]

// Every pose the viewer can draw for one play, at sixty frames a second.
function sweep({ play }, pose, visit) {
  const dt = 1 / 60
  let last = null
  for (let t = playStart(play); t <= play.duration; t += dt) {
    const p = pose(t)
    if (last) {
      visit({
        t,
        hand: Math.max(...p.arms.map((a, i) => a.hand.distanceTo(last.arms[i].hand))) / dt,
        head: Math.abs(between(last.head, p.head)) / dt,
      })
    }
    last = p
  }
}

test('coaches, base umpires and the bench never jump from one pose to another', () => {
  const roster = dugoutRoster(recorded)
  let checked = 0
  for (const x of plays) {
    const { play, events, signals } = x
    const crew = coaches.map((c) => [c.name, (t) => coachPose(play, c(play), t, base, events, signals)])
    for (const u of umpires().slice(1)) crew.push([u.umpireName, (t) => umpirePose(play, u, t, events, base)])
    const seen = new Set()
    for (const m of activeBenchCrew(roster, play, park)) {
      const kind = [m.team, m.manager ? 'manager' : 'bench ' + m.variant].join(' ')
      if (seen.has(kind)) continue
      seen.add(kind)
      crew.push([kind, (t) => dugoutPose(play, m, t, events, signals)])
    }
    for (const [who, pose] of crew) {
      sweep(x, pose, ({ t, hand, head }) => {
        const where = `${who}, play ${plays.indexOf(x)} at ${t.toFixed(2)} s`
        // A snap moves a hand at 30 to 60 m/s and a head at 2000 to 9000 deg/s.
        assert.ok(hand < 20, `hand moves at ${hand.toFixed(1)} m/s: ${where}`)
        assert.ok(head < 17.5, `head turns at ${(head * 180 / Math.PI).toFixed(0)} deg/s: ${where}`)
      })
      checked++
    }
  }
  assert.ok(checked > plays.length * 5)
})

test('both coaches watch the ball in play when no sign is up', () => {
  let checked = 0
  for (const { play, events, signals } of plays) {
    if (play.pitch?.call !== 'InPlay' || play.homeDecisions?.length || play.firstSign) continue
    const end = play.ball.at(-1)[0]
    const t = Math.min(end, play.pitch.contact + 1)
    for (const c of coaches) {
      const p = coachPose(play, c(play), t, base, events, signals)
      const ball = angle(ballAt(play.ball, t).sub(p.pelvis))
      // The neck stops short of a ball behind him.
      if (Math.abs(between(p.hips, ball)) > 1.2) continue
      assert.ok(Math.abs(between(p.head, ball)) < 0.6, `${c.name} looks ${between(p.head, ball).toFixed(2)} rad off the ball: ${play.summary}`)
      checked++
    }
  }
  assert.ok(checked > 10, `${checked} looks checked`)
})

test('a new sign takes over from the old one without dropping the arms', () => {
  const d = base / Math.SQRT2
  const runner = { id: 1, fielding: false, track: [[0, [0, 2 * d, 0], 0], [4, [-d, d, 0], 0], [8, [0, 0, 0], 0]] }
  const signs = [{ at: 3, runner: 1, go: false }, { at: 3.6, runner: 1, go: true }]
  const play = { actors: [runner], batter: 1, bat: [], homeDecisions: signs }
  const pose = (t) => coachPose(play, thirdCoach(play), t, base)
  const [before, after] = [pose(3.599), pose(3.601)]
  assert.ok(before.arms.every((a, i) => a.hand.distanceTo(after.arms[i].hand) < 0.05))
  assert.ok(pose(3.68).arms[0].hand.z > pose(2).arms[0].hand.z + 0.3)
})

test('coaches clap for their own club, once a runner is at their base', () => {
  const d = base / Math.SQRT2
  let clapped = 0
  for (const { play, events, signals } of plays) {
    const good = turningPoint(play, (play.batter >> 8) & 1, events, signals)
    for (const c of coaches) {
      const coach = c(play)
      const at = clapsAt(play, coach.coachBase, base, events, signals)
      if (at == null) continue
      assert.ok(good && good.kind !== 'deflate' && at > good.at, play.summary)
      if (play.pitch?.call === 'InPlay' && !/home run/i.test(play.summary)) {
        const x = coach.coachBase === 1 ? d : -d
        const near = play.actors.some((a) => !a.fielding && a.track.some(([t]) =>
          t <= at && Math.hypot(poseAt(a.track, t).position.x - x, poseAt(a.track, t).position.y - d) < 1.2))
        assert.ok(near, `no runner had reached him: ${play.summary}`)
      }
      if (at + 0.4 > play.duration) continue
      const p = coachPose(play, coach, at + 0.35, base, events, signals)
      if (coach.coachBase === 3 && play.homeDecisions?.some((s) => s.at < at + 0.4 && s.at + 1.5 > at)) continue
      assert.ok(p.arms[0].hand.distanceTo(p.arms[1].hand) < 0.45, `hands apart: ${play.summary}`)
      clapped++
    }
  }
  assert.ok(clapped > 3, `${clapped} coaches clapped`)
})
