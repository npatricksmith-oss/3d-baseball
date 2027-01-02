import { evidence, physicalAt } from './physical-play.js'
import { outfieldAt } from './outfield-play.js'
import { betweenPitches } from './between-pitches.js'
import { atEase } from './at-ease.js'
import { leaveRoom, roomFound, useRoom } from './bag-room.js'
import { taggedLast } from './body-tag.js'
import { dirtBallAt } from './catcher.js'
import { hitterIntoBase, playerPose } from './defense.js'
import { maskPlan, takeMaskOff } from './mask.js'
import { moundHeight } from './mound.js'
import { fromTheMound } from './on-the-mound.js'
import { belowDugoutLip, deadBallAt, easeDown, keepRunning } from './ease-down.js'
import { hopThrows } from './crow-hop.js'
import { hbpBallAt, hbpBallPlan } from './hbp.js'
import { readFouls } from './foul-read.js'
import { foulWait, stepAside, strikeoutWalk } from './hitter-walk.js'
import { roundHitter } from './loose-pitch.js'
import { hitterReset, returnAt, returnThrow } from './return-throw.js'
import { leaveAfterFly } from './fly-out-walk.js'
import { finishRunners } from './runner-finish.js'
import { roundBases } from './bag-turn.js'
import { finishScorers } from './scorer-finish.js'
import { finishSteals, tossAt } from './steal-finish.js'
import { stopOnBases } from './base-stop.js'
import { chooseSlides, slidesOut } from './slide-choice.js'
import { review } from './review.js'
import { swingPose } from './swing.js'
import { leaveLane } from './tag-room.js'
import { fieldingAt, prepareTransfers } from './tags.js'
import { backToBase } from './back-to-base.js'
import { ballAt, pitchEnd } from './tracks.js'
import { passBehind } from './pass-behind.js'
import { offTheWall } from './wall-room.js'
import { goToThrows } from './wide-throw.js'

// Where the ball and the players are at one moment of a play, without
// anything of the page or the graphics card. scene.js draws it, and
// recorded-positions.test.js compares it with the game's own reading (#215).

// Finding room beside a runner who dived back can take a quarter of a second. The
// viewer has it done beforehand, away from the page (room-ahead.js).
const rooms = new WeakMap()
export const knowRoom = (recorded, next, room) => rooms.set(recorded, { next, room })
export function findRoom(recorded, park, next = null) {
  const ready = getReady(recorded, park, next)
  return roomFound(ready, makeRoom(ready, recorded, park))
}

const posesIn = (park) => (play) => {
  const info = review(play)
  return (t) => momentAt(play, t, info, park).poseOf
}
// What the fielders do for the ball and for each other from there.
const meetOthers = (play, park) => passBehind(goToThrows(play, park), park)
const makeRoom = (ready, recorded, park) => leaveRoom(ready, park, recorded, (play) => {
  const moved = meetOthers(play, park)
  return [moved, posesIn(park)(moved)]
})
function getReady(recorded, park, next) {
  const onCurves = roundBases(chooseSlides(readFouls(hopThrows(keepRunning(roundHitter(recorded), park.base)))), park.base)
  const finished = finishRunners(stopOnBases(onCurves, park.base), park.base)
  return leaveAfterFly(finishScorers(slidesOut(backToBase(easeDown(finished, park, next), park.base)), park, next), park, next)
}

// The recording as the viewer shows it. After a man's own recording ends he
// slows down, walks off or gets the ball back. On a clear foul the hitter stays
// at the plate and the runners go back. An outfielder hops into his throw.
// A man goes to a throw that is off line. A man in the way of a teammate goes
// round him. A runner goes round a base on a curve
// and comes to a stop on one over a few steps. `next` is the pitch after this one, if there is one.
export function stagedPlay(recorded, park, next = null, plays = null) {
  const ready = getReady(recorded, park, next)
  const known = rooms.get(recorded)
  const roomy = meetOthers(known && known.next === next ? useRoom(ready, known.room) : makeRoom(ready, recorded, park), park)
  const clear = leaveLane(finishSteals(roomy, park, next), posesIn(park))
  const thrown = returnThrow(clear, next)
  const staged = betweenPitches(thrown, next, {
    recorded, plays, base: park.base,
    bodyAt: (actor, at) => momentAt(thrown, at, review(thrown), park).poseOf(actor),
  })
  // Legacy duration is float32. Preserve the full pitch clock if the
  // final contact falls just beyond that rounded end of play.
  const last = evidence(recorded)?.frames.at(-1).t
  if (last > staged.duration) return { ...staged, duration: last, source: recorded }
  // The bench is looked up by the play as it was recorded.
  return staged === recorded ? recorded : { ...staged, source: recorded }
}

// `info` is review(play). `changing` is true while the teams change sides.
export function momentAt(play, t, { timing, batting, ballEnd, fieldEnd, events }, park, changing = false, running = false, withMask = true) {
  const physical = !changing && physicalAt(play, t)
  // Rust's own figure of an outfielder under a fly, and the ball it measured
  // with him. The ball and his glove are drawn from the same evidence.
  const outfield = changing || physical ? null : outfieldAt(play, t)
  const playTime = Math.min(t, play.duration)
  // The catcher holds the pitch for a moment after a short recording ends.
  const mittTime = changing ? play.duration : t
  const fieldTime = Math.min(playTime, fieldEnd)
  const contact = timing?.contact ?? pitchEnd(play, events) ?? Math.min(ballEnd, play.ball.at(-1)[0])
  const received = events[0]?.receive
  // So does the man with the last tag, until he has shown the glove.
  const tagged = taggedLast(events)
  const holds = received || tagged.size ? mittTime : playTime
  let fielding = changing ? null : fieldingAt(play, events, holds, contact, park.base, park)
  const mound = changing ? null : fromTheMound(play, events, contact, park)
  if (running && !changing) prepareTransfers(play, events, holds, contact, park, mound)
  if (mound && fielding?.actor === mound.actor) {
    fielding = fieldingAt(mound.play, mound.events, holds, contact, park.base, park)
    // He holds the ball as high as the mound holds him.
    if (fielding?.ball) {
      const { x, y } = fielding.pose.pelvis
      const ball = fielding.ball.clone()
      ball.z += moundHeight(x, y, park)
      fielding = { ...fielding, ball }
    }
  }
  // With the play over he stands up, and the ball goes down with his glove.
  if (fielding) {
    const pose = atEase(play, fielding.actor, fielding.pose, t, events)
    if (pose !== fielding.pose) fielding = { ...fielding, pose, ball: fielding.ball && pose.arms[pose.gloveArm].hand.clone().setZ(
      pose.arms[pose.gloveArm].hand.z + fielding.ball.z - fielding.pose.arms[fielding.pose.gloveArm].hand.z) }
  }
  const dirtBall = changing || events.length ? null : dirtBallAt(play, null, contact, mittTime)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const hbpBall = !changing && hbpBallPlan(play, hitter, ballEnd)
  const deflecting = Boolean(hbpBall && !hbpBall.recorded && playTime > hbpBall.at)
  // A foul ball goes on after the recording lets go of it.
  const dead = changing ? null : deadBallAt(play, playTime)
  // The catcher's throw back to the pitcher after a pitch nobody hit, or the
  // throw back from the base after a steal.
  const back = changing ? null
    : play.toss ? tossAt(play, playTime, park.base, park) : returnAt(play, playTime, park.base, park)
  const ball = physical?.ball ?? outfield?.ball ?? back?.ball ?? dead ?? fielding?.ball ?? dirtBall ?? (deflecting
    ? hbpBallAt(hbpBall, playTime)
    : ballAt(play.ball, Math.min(playTime, hbpBall?.recorded ? hbpBall.end : ballEnd)))
  const belowLip = ball === dead && dead && belowDugoutLip(play.dropIntoPit, dead, playTime)
  const ballVisible = !!physical || !changing && !belowLip && playTime >= play.ball[0][0] &&
    (Boolean(back) || Boolean(hbpBall) || Boolean(fielding?.pose.received) || Boolean(dead) || playTime <= ballEnd)
  // A runner returning to a base can outlast a stationary hitter's bat track.
  // A hitter who held up his swing is still bringing the bat back.
  const waits = play.pitch && hitter.track.length === 1 && batting && !batting.checked
  // On a loose ball stepAside owns the hitter's exit. Its first pose is
  // the held finish, not a swing already rewound for the next pitch.
  const resets = Boolean(waits && !play.pitch.loose && (play.returnThrow || play.reset) && playTime > batting.finish)
  const hitterTime = resets ? hitterReset(batting, playTime, play.reset ? play.duration - 0.05 : 0) : waits ? Math.min(playTime, batting.finish) : playTime

  // The body of one of the play's own actors.
  const mask = withMask ? maskPlan(play, events, contact) : null
  function poseOf(actor) {
    if (actor === hitter && play.waitingHitter) return play.waitingHitter(playTime)
    const body = actor === fielding?.actor ? bodyOf(actor) : atEase(play, actor, bodyOf(actor), t, events)
    return actor === mask?.catcher ? withoutMask(body) : play.reset?.(actor, body, playTime) ?? body
  }
  // He takes his mask off under a pop-up, and it stays where it falls.
  const withoutMask = (pose) =>
    takeMaskOff(pose, mask, t, (at) => playerPose(play, mask.catcher, at, contact, events, park.base))
  // A man who struck out walks off with his bat, for as long as the picture runs.
  // One who has hit a clear foul waits at the plate with it.
  const struck = changing ? null : strikeoutWalk(play, park) ?? foulWait(play, park.base) ?? stepAside(play, park.base)
  function bodyOf(actor) {
    if (struck && actor.id === struck.actor.id && t > struck.from) return struck.pose(t)
    if (back?.poses.has(actor.id) && actor.fielding) return back.poses.get(actor.id)
    // A man who has scored walks on while the others wait for the next pitch.
    const goesOn = actor.scoredAt != null || actor.leavesAt != null || tagged.has(actor.id) && t > play.duration
    if (batting && actor === hitter) {
      const at = goesOn ? t : hitterTime
      const running = (when) => swingPose(play, actor, when, batting, park.base, resets && !goesOn)
      return hitterIntoBase(running(at), play, actor, at, running)
    }
    if (actor === fielding?.actor) return fielding.pose
    const role = actor.fielding ? actor.id & 127 : 0
    const clock = goesOn ? t : role === 1 ? playTime : role === 2 && dirtBall ? mittTime : fieldTime
    if (actor === mound?.actor) return playerPose(mound.play, actor, clock, contact, mound.events, park.base)
    return offTheWall(playerPose(play, actor, clock, contact, events, park.base), actor, clock, park, events, play, contact)
  }
  return { physical, outfield, ball, ballVisible, playTime, fieldTime, hitter, hitterTime, deflecting, dirtBall, walksOff: Boolean(struck && t > struck.from), poseOf, mask, withoutMask }
}
