import { Vector3 as V } from 'three'
import { HEAD_FIRST_UP_S, slideIn } from './field-slide.js'
import { across } from './motion.js'
import { profile } from './profiles.js'
import { poseAt } from './tracks.js'

// How each runner goes into his base on a ball in play. The recording has when
// he leaves his feet, touches the base and stops, not which end of him gets
// there first. His own habit gives that (profiles.js). Only the viewer's copy
// of the slide changes. A steal has its own choice in the recording.
const QUICK_S = 1.2 // he moves on sooner than this: he pops up off his feet
const MOVED_M = 0.2
const AT_BASE_M = 2.5
const BALL_S = 0.35 // a man there who gets the ball this soon after the touch is a tag to get round
const BESIDE_M = 0.1

// When he sets off again after the slide, if he does.
function movesOn({ track }, end) {
  const rest = poseAt(track, end + 0.1).position
  return track.find(([t, at]) => t > end + 0.1 && rest.distanceTo(new V(...at)) > MOVED_M)?.[0] ?? Infinity
}

// The side to go by on: away from the man who has the ball at the base, or is
// about to. 1 is to the runner's own right, 0 straight in.
function awayFrom(play, slide, heading, spot) {
  for (const { id, at, throwAt, tags } of play.catches ?? []) {
    const his = tags?.some((tag) => tag.runner === slide.runner && tag.at > slide.start && tag.at < slide.at + BALL_S)
    if (!his && (at > slide.at + BALL_S || (throwAt ?? Infinity) < slide.at - 0.1)) continue
    const man = play.actors.find((a) => a.id === id)
    if (!man) continue
    const from = poseAt(man.track, slide.at).position.sub(spot).setZ(0)
    if (from.length() > AT_BASE_M) continue
    const beside = from.dot(across(heading))
    // With him right on the line, the open side is the one away from the infield.
    return beside > BESIDE_M ? -1 : 1
  }
  return 0
}

export function chooseSlides(play) {
  if (!play.slides?.length) return play
  let changed = false
  const slides = play.slides.map((slide) => {
    const actor = play.actors.find((a) => !a.fielding && a.id === slide.runner)
    if (slide.at == null || !actor || !profile(actor).sliding.headFirst(slide.base)) return slide
    const drawn = slideIn(actor, slide)
    const next = movesOn(actor, slide.end)
    if (!drawn || slide.at - slide.start < 0.3 || next < slide.end + QUICK_S) return slide
    changed = true
    return { ...slide, headFirst: true, up: Math.min(slide.end + HEAD_FIRST_UP_S, next),
      away: awayFrom(play, slide, drawn.heading, drawn.spot) }
  })
  return changed ? { ...play, slides } : play
}
