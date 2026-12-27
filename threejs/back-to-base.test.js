import test from 'node:test'
import assert from 'node:assert/strict'
import { backToBase } from './back-to-base.js'
import { playerPose } from './defense.js'
import { angle } from './motion.js'
import { stagedPlay } from './moment.js'
import { wholeGame } from './pool-games.js'
import { review } from './review.js'
import { pitchEnd, poseAt } from './tracks.js'

// Nathan, 2026-12-27: after a pitch the runner shuffled part of the way, crouched and
// stopped, and stood on first when the next pitch began.
const games = [1, 2, 3].map(wholeGame)
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a))
const walks = games.flatMap(({ plays, park }) => {
  const d = park.base / Math.SQRT2
  const bags = [[d, d], [0, 2 * d], [-d, d]]
  return plays.flatMap((raw, i) => {
    const { pitch } = raw
    if (!pitch?.before || pitch.contact != null || !['Ball', 'CalledStrike', 'SwingingStrike'].includes(pitch.call)) return []
    if (pitch.after.outs >= 3) return []
    const play = stagedPlay(raw, park, plays[i + 1])
    return pitch.before.bases.flatMap((id, at) => {
      if (id == null || pitch.after.bases[at] !== id) return []
      const actor = play.actors.find((a) => a.id === id)
      return actor ? [{ raw, play, next: plays[i + 1], actor, bag: bags[at], park, name: `play ${i} (${raw.summary}), runner ${id}` }] : []
    })
  })
})
const away = ({ bag }, p) => Math.hypot(p.x - bag[0], p.y - bag[1])

test('after a pitch that nobody hits, every runner is back on his base before the next one', () => {
  for (const w of walks) {
    assert.ok(away(w, poseAt(w.actor.track, w.play.duration).position) < 0.6, `${w.name}: he is not back`)
    if (w.actor.turnsBack != null) assert.ok(w.play.walkedBack <= w.play.duration + 1e-6, w.name)
  }
  assert.ok(walks.filter((w) => w.actor.turnsBack != null).length > 50)
})

test('he turns for his base, walks to it upright and turns to the infield on it', () => {
  for (const w of walks.filter((x) => x.actor.turnsBack != null)) {
    const { actor, play, park } = w
    const { events, timing, ballEnd } = review(play)
    const contact = timing?.contact ?? pitchEnd(play, events) ?? Math.min(ballEnd, play.ball.at(-1)[0])
    const pose = (t) => playerPose(play, actor, t, contact, events, park.base)
    const lead = pose(0)
    for (let t = actor.turnsBack + 0.5; t < actor.backOn - 0.4; t += 0.2) {
      const p = poseAt(actor.track, t).position
      const q = poseAt(actor.track, t + 0.05).position
      const s = pose(t)
      assert.ok(Math.abs(wrap(s.hips - angle(q.sub(p)))) < 0.9, `${w.name}: he goes back sideways at ${t.toFixed(2)}`)
      assert.ok(s.pelvis.z > lead.pelvis.z + 0.02, `${w.name}: he still crouches at ${t.toFixed(2)}`)
    }
    const last = pose(play.duration)
    const home = angle({ x: -w.bag[0], y: -w.bag[1] })
    assert.ok(Math.abs(wrap(last.chest - home)) < 1.2, `${w.name}: he does not face the infield`)
  }
})

test('he does not walk through anyone, and the recording stays as it was', () => {
  for (const w of walks.filter((x) => x.actor.turnsBack != null)) {
    for (let t = w.actor.turnsBack; t < w.actor.backOn; t += 0.05) {
      const p = poseAt(w.actor.track, t).position
      for (const other of w.play.actors) if (other.id !== w.actor.id) {
        const q = poseAt(other.track, t).position
        assert.ok(Math.hypot(p.x - q.x, p.y - q.y) > 0.75, `${w.name}: into ${other.id} at ${t.toFixed(2)}`)
      }
    }
    assert.equal(w.raw.walkedBack, undefined)
    assert.equal(backToBase({ ...w.raw, pitch: { ...w.raw.pitch, contact: 0.4 } }, w.park.base).walkedBack, undefined)
  }
})
