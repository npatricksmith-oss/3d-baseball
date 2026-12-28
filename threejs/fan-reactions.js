// One timeline drives the seats and the mix. The game state sets expectations.
// Each result joins the timeline at the moment a spectator can see it.
import { ease } from './axes.js'
import { poseAt } from './tracks.js'

const plans = new WeakMap()
const unit = x => Math.max(0, Math.min(1, x))

// Leave the last call and first reaction audible before the final card.
// Existing runner walks and longer endings still set their own duration.
export function lastCallEnd(play, calls) {
  if (!play.pitch?.lineScore?.final || play.pitch.after?.outs !== 3) return 0
  const last = calls.findLast(s => s.kind === 'out' || s.strikeThree)
  return last ? last.at + 3.4 : 0
}

function situation(before) {
  const { inning = 1, top, outs = 0, balls = 0, strikes = 0, score = [0, 0], bases = [] } = before ?? {}
  const runners = bases.filter(id => id != null).length
  const inRange = bases[1] != null || bases[2] != null
  const behind = top ? score[1] - score[0] : score[0] - score[1]
  const tyingRunUp = behind >= 0 && behind <= runners + 1
  const late = ease(inning, 4, 9)
  const close = Math.max(tyingRunUp ? .85 : 0, 1 - ease(Math.abs(behind), 1, 5))
  const danger = .08 * runners + (inRange ? .13 : 0) + (runners === 3 ? .13 : 0)
  const stakes = unit(close * (.09 + .49 * late + danger + (inRange && outs === 2 ? .13 : 0)))
  // Two strikes on the visitors bring the home section to its feet.
  // When batting, the fans build more on a full count and men in scoring position.
  const count = (balls + strikes) * .027 + (strikes === 2 ? (top ? .26 : .07) : 0) +
    (balls === 3 ? .12 : 0) + (balls === 3 && strikes === 2 ? .12 : 0)
  const walkOffChance = !top && inning >= 9 && tyingRunUp
  const lastOut = top && inning >= 9 && outs === 2 && behind > 0
  const pressure = .44 * late * close + danger * (.22 + .78 * close) +
    (walkOffChance ? .14 : 0) + (lastOut ? .16 : 0) +
    count * (.21 + .79 * close) + (tyingRunUp && outs === 2 ? .055 : 0)
  // Even a 0–2 count in the ninth leaves room to grow on a full count.
  const tension = top == null ? 0 : unit(Math.min(pressure, .52 + .34 * pressure))
  return { top, outs, behind, runners, inRange, stakes, tension }
}

// A section of home fans can start a chant only from information on the
// scoreboard before the pitch. Leave several pitches between attempts, and
// give a new batter's introduction the first pitch to itself.
const chants = ["Let's go!", 'Bring him home!', 'One more!', 'Strike him out!']
export function crowdLead(play) {
  const before = play.pitch?.before
  if (!before?.score || before.top == null || !Number.isInteger(play.index)) return null
  const { top, balls, strikes, inning, outs, score, bases = [] } = before
  if (!balls && !strikes) return null
  const runners = bases.filter(id => id != null).length
  const margin = score[1] - score[0]
  const close = Math.abs(margin) <= 2
  const lastStrike = top && inning >= 9 && outs === 2 && strikes === 2 &&
    (margin > 0 ? close || margin <= runners + 1 : margin === 0 && balls === 3 && runners > 0)
  const chance = margin < 0 && -margin <= runners + 1
  if (!lastStrike && !close && !(chance && !top)) return null
  if (top && strikes !== 2) return null
  // One shared rhythm keeps the organ and the section from talking over
  // each other. Leave a whole pitch between responses and five pitches
  // between chant starts, even if he keeps fouling off the payoff pitch.
  // Use the recorded index so a seek or a live append gives the same turn.
  const turn = play.index % 15
  const inRange = bases[1] != null || bases[2] != null
  const pressure = inning >= 7 || balls === 3 || (top ? outs === 2 || inRange : runners > 0)
  if (turn === 8 || (pressure && (turn === 3 || turn === 13))) {
    // With a runner taking his lead there's time for an organ response
    // while the pitcher looks in. Save the other turns for the hands.
    if (!top && runners && (turn === 8 || (inRange && turn === 3)))
      return { kind: 'organ', at: -4.74 }
    return { kind: 'rallyClap', at: -2.84 }
  }
  if (turn % 5 !== 0 || (turn === 5 && !pressure)) return null
  const needOne = inning >= 7 && outs === 2
  const phrase = top ? (needOne ? 2 : 3) : (inRange ? 1 : 0)
  // While the pitcher checks the runner, there's room for a second call.
  return { kind: 'chant', at: runners ? -4.74 : -2.84, phrase: chants[phrase] }
}

function leadSection(cues, lead, index, tension) {
  const { at, phrase } = lead
  const volume = .21 + .13 * tension
  let hand = index
  function clap(at, level) {
    cues.push({ kind: 'rallyClap', at, level: level * volume * .65, take: hand++, coordinated: true })
  }
  if (lead.kind === 'organ') {
    // Two handclaps answer even the longest (3.14 s) organ phrase.
    clap(-1.48, 1.25)
    clap(-1.16, 1.45)
  } else if (phrase) {
    const call = chants.indexOf(phrase) * 2
    const repeats = at < -4 ? 2 : 1
    for (let i = 0; i < repeats; i++) {
      const t = at + 2.15 * i
      cues.push({ kind: 'chant', at: t, take: call + (repeats === 1 ? Math.floor(index / 5) % 2 : i),
        level: volume * (i ? 1.1 : .93), coordinated: true })
      clap(t + 1.30, 1.25)
      clap(t + 1.60, 1.45)
    }
  } else {
    // One row sets a pulse. Other rows join and speed it up as he sets.
    for (const [i, beat] of [0, .48, .93, 1.32, 1.65, 1.92].entries())
      clap(at + beat, .96 + i * .12)
  }
}

// A high drive gains interest as it carries. A catch, bounce or foul
// ends that rise. No fair/foul or home-run flag enters the calculation.
function flightOf(play, contact, events) {
  const rise = []
  if (contact == null) return () => 0
  const fielded = events.find(e => !e.reachOnly && !e.missed)?.at ?? Infinity
  let end = contact
  for (const [at, [x, y, z]] of play.ball ?? []) {
    if (at <= contact) continue
    end = Math.min(fielded, at)
    if (at >= fielded || z < .16) break
    const level = unit((Math.hypot(x, y) - 12) / 88) * unit(z / 8)
    if (level > (rise.at(-1)?.level ?? 0)) rise.push({ at, level })
  }
  return t => (rise.findLast(r => r.at <= t)?.level ?? 0) * Math.exp(-Math.max(0, t - end) / .65)
}

// A fair ball that has bounced through the infield is visible to the
// stands well before a throw back. Don't predict how many bases it earns.
function throughInfield(play, info) {
  const fielded = info.events?.find(e => !e.missed && !e.reachOnly)?.at ?? Infinity
  const infield = play.actors?.filter(a => a.fielding && a.track?.length && (a.id & 127) <= 6) ?? []
  let down = false
  for (const [at, [x, y, z]] of play.ball ?? []) {
    if (at <= play.pitch.contact) continue
    if (at >= fielded) break
    if (z < .18) down = true
    const distance = Math.hypot(x, y)
    if (!down || y <= Math.abs(x) || distance <= 40) continue
    // A deep shortstop can still be in front of a 40 m grounder. Wait
    // for the ball to pass the infielders, using only their positions now.
    const inReach = infield.some(a => {
      const p = poseAt(a.track, at).position
      return Math.hypot(p.x, p.y) + 2 >= distance
    })
    if (!inReach) return at
  }
}

// Never infer a run solely from someone passing the plate on a third out,
// or play a second score when a home run reaches the plate.
function moments(play, info, calls, top) {
  const action = calls.filter(s => s.kind === 'out' || s.kind === 'strike' || s.kind === 'foul' ||
    s.kind === 'safe' || s.kind === 'homeRun')
  const { before, after, call } = play.pitch ?? {}
  if (action.some(s => s.kind === 'homeRun') || !before || !after) return action
  const end = play.recordedEnd ?? play.duration
  const side = top ? 0 : 1
  const runs = after.score?.[side] - before.score?.[side]
  if (runs > 0) {
    const times = (play.actors ?? []).map(a => a.scoredAt).filter(Number.isFinite).sort((a, b) => a - b)
    for (let i = 0; i < runs; i++) action.push({ kind: 'run', at: times[i] ?? end })
  }
  if (call === 'Ball' && before.balls === 3) {
    const receive = info.events?.find(e => e.receive)?.at ?? play.ball?.at(-1)?.[0] ?? end
    action.push({ kind: 'walk', at: Math.min(receive + .18, end) })
  } else if (call === 'InPlay') {
    const through = throughInfield(play, info)
    if (through != null) action.push({ kind: 'hit', at: through })
    else if (!action.length && after.bases?.includes(play.batter)) {
      // On a clean infield hit the first baseman may never get a throw.
      const hitter = play.actors?.find(a => a.id === play.batter)
      const at = hitter?.track?.find(([, [x, y]]) => (x + y) / Math.SQRT2 >= 27)?.[0]
      action.push({ kind: 'hit', at: at ?? end })
    }
  }
  return action.sort((a, b) => a.at - b.at)
}

function responses(play, info, calls, state) {
  const { top, outs, behind, runners, stakes, inRange } = state
  const action = moments(play, info, calls, top)
  let retired = 0, runs = 0
  return action.map(({ kind, at, base, strikeThree }) => {
    const out = kind === 'out' || strikeThree
    const homer = kind === 'homeRun'
    const scoring = homer || kind === 'run'
    const home = out || kind === 'strike' ? !!top : !top
    const previous = runs
    if (out) retired++
    if (scoring) runs += homer ? runners + 1 : 1
    const tying = scoring && previous < behind && runs === behind
    const ahead = scoring && previous <= behind && runs > behind
    const escape = out && outs + retired === 3 && inRange
    const final = play.pitch?.lineScore?.final
    const win = final && home && (ahead || (out && outs + retired === 3))
    const loss = final && !top && out && outs + retired === 3
    const great = out && (base === 4 || retired > 1 ||
      info.events?.some(e => e.at <= at && e.diving && !e.missed))
    let size
    if (loss) size = .63 + .36 * stakes
    else if (scoring) size = .38 + .34 * stakes + (tying || ahead ? .24 : 0) + (homer ? .15 : 0)
    else if (out) size = .17 + .22 * stakes + (strikeThree ? .13 : 0) +
      (outs + retired === 3 ? .11 : 0) + (escape ? .24 * stakes : 0) + (great ? .28 : 0)
    else if (kind === 'safe') size = .32 + .32 * stakes + (base === 4 ? .25 : 0)
    else if (kind === 'hit') size = .31 + .22 * stakes
    else if (kind === 'walk') size = .16 + .24 * stakes + (runners === 2 ? .14 : 0)
    else if (kind === 'foul') size = play.pitch?.before?.strikes === 2 ? .06 + .24 * stakes : 0
    else size = .035 + .07 * stakes
    return { kind, at, home, homer, win, loss, strikeThree, scoring, size: win ? (out ? .64 + .36 * stakes : 1) : unit(size) }
  })
}

// Each pitch has a repeatable local rhythm. Space out close-up sounds
// so the same row doesn't whistle or break into applause on every pitch.
function accents(action, tension, index, lead) {
  const cues = []
  const pan = index % 2 ? -.58 : .57
  const shift = Math.sin(index * 4.71) * .35
  const add = (kind, at, level, pan = 0) => cues.push({ kind, at, level, pan })
  if (lead) leadSection(cues, lead, index, tension)
  else if (tension > .47 && index % 3 !== 0) add('clapping', -2.58 + shift, .09 + tension * .11, pan)
  let last = -Infinity
  for (const { at, home, size, scoring, homer, win, loss, strikeThree } of action) {
    if (!win && at - last < 2.4) continue
    const delay = strikeThree ? .78 : .22
    if (!home) {
      if (scoring || size > .51) {
        add('groan', at + (strikeThree ? .45 : .07), .072 + .207 * size)
        if (scoring || loss) add('whoop', at + (loss ? 1.07 : .36), .084, -.6)
      } else continue
    } else {
      if (homer) add('eruption', at, .54 * size)
      else if (size >= .64) add('surge', at + delay, .32 * size)
      if (size > .53) add('whoop', at + delay + .29, .18 * size, pan)
      if (size > .72 && (index % 3 || win)) add('whistle', at + delay + 1.19, .12 * size, -pan)
      if (size > .28 && index % 2) add('clapping', at + delay + .5, .14, -pan)
      if (win) {
        add('clapping', at + 6.2, .19, pan)
        add('whoop', at + 10.3, .16, -pan)
      }
    }
    if (size > .51 || scoring) last = at
  }
  return cues
}

function responsePlan(play, info, calls) {
  const state = situation(play.pitch?.before)
  const { runners, tension, stakes } = state
  const action = responses(play, info, calls, state)
  // A runner reaching another bag after the winning run crosses the
  // plate cannot start a smaller reaction over the celebration.
  const winner = action.findIndex(s => s.win)
  if (winner >= 0) action.length = winner + 1
  const contact = play.pitch?.contact ?? info.timing?.contact
  const flight = flightOf(play, contact, info.events ?? [])
  const index = play.index ?? 0
  const lead = crowdLead(play)
  // An out can leave only a few seconds for the home win. Keep the
  // longer celebration for walk-offs with time left before the fade.
  const end = play.pitch?.lineScore?.final && play.duration != null
    ? Math.max(play.duration, lastCallEnd(play, calls), ...(play.actors ?? [])
      .filter(a => a.scoredAt != null).map(a => a.track?.at(-1)?.[0] ?? 0)) - .65
    : Infinity
  const reactions = accents(action, tension, index, lead).filter(cue => cue.at < end)
  const after = play.pitch?.after
  // Keep the crowd in a long at-bat engaged between pitches. The next
  // count becomes audible only after the ball arrives or is ruled foul.
  const sameHitter = play.pitch?.call !== 'InPlay' && (after?.strikes || after?.balls) && after.outs < 3
  const settledAt = calls.find(s => s.kind === 'foul' || s.kind === 'strike')?.at ??
    info.events?.find(e => e.receive)?.at ?? play.recordedEnd ?? play.duration
  // The new count is public before the result of a steal. Use only
  // that count and the situation as it was before the pitch.
  const between = sameHitter ? situation({ ...play.pitch.before, strikes: after.strikes, balls: after.balls }).tension : 0
  const wait = t => {
    const pressing = ease(t, -4.7, -.48)
    const gather = .5 + .5 * Math.sin(index * 2.34 + t * 2.8)
    // A collective intake of breath while the ball is coming home.
    if (t >= settledAt) return between * (.36 + .12 * gather) * ease(t - settledAt, .08, .91)
    return tension * (.39 + .52 * pressing + .09 * gather) * (1 - .91 * ease(t, -.35, .18))
      * (1 - ease(t, .4, .72))
  }
  function at(t) {
    const call = action.findLast(s => s.at <= t)
    const release = call ? 1 - ease(t - call.at, 0, .56) : 1
    const drive = release * flight(t)
    const anticipation = wait(t)
    const impact = contact != null && t >= contact
      ? release * .23 * ease(t - contact, .08, .38) * Math.exp(-Math.max(0, t - contact - .8) / 1.2) : 0
    let cheer = 0, hush = 0
    // A routine safe signal shouldn't interrupt a cheer for the tying
    // run. A throw that cuts down the next runner can change the mood.
    for (const event of action) {
      const age = t - event.at
      if (age < 0) break
      const { home, size, homer, win, loss, scoring, strikeThree } = event
      const rise = ease(age, .05, strikeThree ? .94 : .49)
      const hold = homer ? 3 + runners * .6 : .7 + size
      const length = homer ? 10 + runners * 2 : 2 + 7 * size
      const tail = win ? 1 - .21 * ease(age, 4, 15) : 1 - ease(age, hold, hold + length)
      if (home) {
        cheer = Math.max(cheer, size * rise * tail)
        hush *= 1 - rise
      } else {
        hush = Math.max(hush, size * rise * (loss ? 1 : 1 - ease(age, 1.2, scoring ? 8 : 4)))
        cheer *= 1 - rise
      }
    }
    // Fans quiet down for the pitch, but stay on their feet to see it.
    const standing = tension * .46 * ease(t, -4.7, -.48) * (1 - ease(t, .45, 1.45))
    const section = lead ? (.20 + .17 * tension) * ease(t - lead.at, 0, .8) * (1 - ease(t, 0, .9)) : 0
    const energy = Math.max(standing, section, .48 * anticipation, .78 * drive, impact, cheer, .08 * hush)
    return { anticipation, drive, impact, cheer, hush, energy }
  }
  return { at, reactions, stakes, tension, lead }
}

// Umpire signals are already cached per play. Drawing and listening
// share that array, even when replaying the same moment after a seek.
export function crowdResponse(play, info, calls) {
  if (!calls) return responsePlan(play, info, [])
  let plan = plans.get(calls)
  if (!plan || plan.play !== play) {
    plan = { play, ...responsePlan(play, info, calls) }
    plans.set(calls, plan)
  }
  return plan
}
