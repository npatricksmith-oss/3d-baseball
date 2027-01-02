import { firstBasePanel } from './physical-panel.js'
import { attendance, reaction } from './crowd.js'
import { lastCallEnd } from './fan-reactions.js'
import { stadiumSound } from './sound.js'
import { breakSound } from './break-sound.js'
import { stagedPlay } from './moment.js'
import { findRoomAhead } from './room-ahead.js'
import { scorersDone } from './scorer-finish.js'
import { tagsShown } from './body-tag.js'
import { flagMenu, parseFlagLink, playRecording } from './flag.js'
import { AFTER_S, BEFORE_S, CLOSE_VIEW, REPLAY_RATE, closeAngles, closePlay } from './close-play.js'
import { closePlayShows, closeupToggles, highlightsOpen, ratingsToggles, settingsOpens, spaceToggles, statsOpens, trackingToggles, zoneToggles } from './keys.js'
import { createSettingsStore } from './settings.js'
import { connectViewerSettings, discoverExhibitionTeams, exhibitionSession, halfBreakAction, openWindow, resumeGame } from './settings-bridge.js'
import { leagueMenu, savedUniforms } from './league.js'
import { reportsMenu } from './reports.js'
import { loadAthlete } from './athlete.js'
import { advancePitch, inningControls } from './inning.js'
import { FIRST_PITCH_MIN, bannerFor, changeBanner, elapsedGameTime, pitcherBanner, timeOfDay } from './change-banner.js'
import { betweenHitters, walkUpCard, walkUpIndex } from './walk-up-card.js'
import './walk-up-card.css'
import { homeRunCard, homeRunFor } from './home-run-card.js'
import { managerMoment, managerPanel, nextWait } from './manager.js'
import { halfAfter, landing, nextShown, reached, skipChoices, worthWatching } from './pacing.js'
import { catcherDone } from './catcher.js'
import { cardFor, lineScoreCard, nextAfterCard } from './linescore.js'
import { gameWeather } from './weather.js'
import { clubText, isReplay, pendingHitter, pitchReadout, scoreboard } from './scoreboard.js'
import { resolveView } from './camera.js'
import { FIELDER_VIEW, START_ORBIT, orbitBy } from './fielder-camera.js'
import { createViewer } from './scene.js'
import { statsScreen } from './stats.js'
import { HIGHLIGHT_GAP_S, highlightRecording, highlightsMenu, inningText, pickHighlights, wholeGame } from './highlights.js'
import { computeBoxScore } from './box-score.js'
import { firstSignText, signAt } from './third-coach.js'
import { UMPIRE_TITLES, activeCall, umpireSignals } from './umpires.js'
import { isSideChange } from './side-change.js'
import { onDeck } from './hitter-walk.js'
import { breakAfter, isPitchingChange } from './pitching-change.js'
import { review } from './review.js'
import { ratingsPanel } from './ratings.js'
import { trackingPanel } from './tracking-panel.js'
import { pitchBefore } from './tracking.js'
import { playStart } from './swing.js'
import { batterChanged, entersToHit, firstTrip } from './batter-pa.js'
import { kits as exhibitionKits } from './uniform.js'
import { parseReplayText, validateReplay } from './validate.js'
import { showSpeed, speedForKey } from './playback-speed.js'
import { dateText, readPlayFiles, savedPlaysMenu } from './saved-plays.js'

const byId = (id) => document.getElementById(id)
const list = byId('plays'),
  time = byId('time'),
  toggle = byId('toggle')
const speed = byId('speed'),
  view = byId('view'),
  show = byId('show'),
  skip = byId('skip'),
  zoneToggle = byId('zone-toggle'),
  fielderToggle = byId('fielder-toggle'),
  fielderPick = byId('fielder-pick'),
  clock = byId('clock')
const status = byId('replay-alert'),
  alertTitle = byId('replay-alert-title'),
  alertDetails = byId('replay-alert-details'),
  alertActions = byId('replay-alert-actions'),
  fileInput = byId('replay-file'),
  pickButton = byId('replay-pick'),
  retryButton = byId('replay-retry'),
  dismissAlertButton = byId('replay-dismiss'),
  warningBar = byId('save-warning'),
  warningText = byId('save-warning-text'),
  warningDismiss = byId('save-warning-dismiss')

function showLoading(message = 'Loading replay…') {
  status.hidden = false
  status.classList.remove('is-error')
  alertTitle.textContent = message
  alertDetails.hidden = true
  alertDetails.replaceChildren()
  alertActions.hidden = true
  dismissAlertButton.hidden = true
}

function showError(title, details = [], { canDismiss = false } = {}) {
  status.hidden = false
  status.classList.add('is-error')
  alertTitle.textContent = title
  alertDetails.replaceChildren(
    ...details.map((text) => {
      const li = document.createElement('li')
      li.textContent = text
      return li
    }),
  )
  alertDetails.hidden = details.length === 0
  alertActions.hidden = false
  dismissAlertButton.hidden = !canDismiss
}

function hideAlert() {
  status.hidden = true
  status.classList.remove('is-error')
  alertDetails.replaceChildren()
  alertDetails.hidden = true
  alertActions.hidden = true
  dismissAlertButton.hidden = true
}

function showWarnings(warnings = []) {
  if (!warnings.length) {
    warningBar.hidden = true
    warningText.textContent = ''
    return
  }
  warningText.textContent = warnings.join(' ')
  warningBar.hidden = false
}

warningDismiss.onclick = () => {
  warningBar.hidden = true
}
dismissAlertButton.onclick = () => hideAlert()
pickButton.onclick = () => {
  fileInput.value = ''
  fileInput.click()
}

let onPickedRecording = null
let onRetryLoad = null
let viewerReady = false

retryButton.onclick = () => onRetryLoad?.()
fileInput.onchange = async () => {
  const files = [...fileInput.files ?? []]
  const name = files[0]?.name
  if (!name) return
  showLoading(`Checking ${name}…`)
  try {
    const result = await readPlayFiles(files)
    if (!result.ok) {
      showError(`Could not open "${name}".`, result.errors, { canDismiss: viewerReady })
      return
    }
    hideAlert()
    onPickedRecording?.(result.data, result.warnings)
  } catch {
    showError(
      `Could not read "${name}".`,
      ['The file could not be read from disk. Try choosing another recording.'],
      { canDismiss: viewerReady },
    )
  }
}

async function loadReplay() {
  let response
  try {
    response = await fetch('./replay.json', { signal: AbortSignal.timeout(60000) })
  } catch {
    const error = new Error('Could not reach the replay file.')
    error.details = ['Check that the viewer is running, retry, or choose a recording file from disk.']
    throw error
  }
  if (!response.ok) {
    const error = new Error('The replay file is missing or unreadable.')
    error.details = [`Server returned status ${response.status} for replay.json. Run npm run export, retry, or choose another recording.`]
    throw error
  }
  const session = JSON.parse(response.headers?.get('X-Baseball-Session') ?? 'null')
  const text = await response.text()
  const result = await parseReplayText(text)
  if (!result.ok) {
    const error = new Error('This replay recording cannot be played.')
    error.details = result.errors
    throw error
  }
  return { ...result, session }
}

// Drag to turn around the fielder, scroll to zoom and double-click to start over.
function orbitControls(canvas, on, change) {
  canvas.addEventListener('pointerdown', (event) => {
    if (on() && event.isPrimary && event.button === 0) canvas.setPointerCapture(event.pointerId)
  })
  canvas.addEventListener('pointermove', (event) => {
    if (!on() || !canvas.hasPointerCapture(event.pointerId)) return
    change({ across: -event.movementX * 0.008, up: event.movementY * 0.006 })
  })
  canvas.addEventListener('wheel', (event) => {
    if (!on()) return
    event.preventDefault()
    change({ closer: Math.exp(-wheelPixels(event) * 0.0015) })
  }, { passive: false })
  canvas.addEventListener('dblclick', () => on() && change(null))
}

// A mouse wheel can report lines instead of pixels.
function wheelPixels(event) {
  const pixels = event.deltaMode === 1 ? event.deltaY * 33 : event.deltaY
  return Math.max(-300, Math.min(300, pixels))
}

async function start(initial = null) {
  showLoading('Loading replay…')
  const [loaded, athlete] = await Promise.all([
    initial ? Promise.resolve(initial) : loadReplay(),
    loadAthlete(),
  ])
  const { data: exhibition, warnings: exhibitionWarnings, session } = loaded
  const gameId = session?.game?.id
  if (gameId) resumeGame(gameId)
  const startGame = session?.ticket && await exhibitionSession(session, () =>
    live || leagueBusy?.() || reportPending?.(), hold, () => run(true))
  const sound = stadiumSound(byId('mute'), byId('volume'), byId('kit'), byId('kit-files'), byId('music-volume'))
  const firstBase = firstBasePanel({
    select: i => { list.selectedIndex = i; select() }, seek, schedule, now: () => t,
  })
  const loadScene = createViewer(document.querySelector('canvas'), athlete)
  let render
  viewerReady = true
  const card = lineScoreCard(byId('line-score'))
  const banner = changeBanner(byId('change-banner'))
  const hitterCard = walkUpCard()
  const homeRun = homeRunCard(byId('home-run'))
  // The play whose card has been shown (and dismissed) on this pass.
  let cardDone = -1
  const manager = managerPanel(byId('manager'), {
    open: openManager,
    onHitter(hitter) {
      const preview = pendingHitter(data.plays, hitter)
      list.options[preview.length - 1].textContent = playTitle(preview.at(-1), pitchTotal())
      setBoard(preview)
      schedule()
    },
    conditions: () => {
      // Same game clock as the change-of-sides banner. A visual lighting
      // override does not change the recorded start time or weather.
      const now = elapsedGameTime(data.plays, list.selectedIndex, t)
      const clock = now == null || weather?.firstPitch == null ? '' : timeOfDay(now, weather.firstPitch)
      return [clock, weather?.label].filter(Boolean).join(' · ')
    },
    play: () => run(true),
  })
  const tracking = trackingPanel(byId('tracking'), byId('tracking-toggle'), schedule)
  const trackingToggle = byId('tracking-toggle')
  trackingToggle.onclick = () => tracking.toggle()
  const ratings = ratingsPanel(byId('ratings'), byId('ratings-toggle'))
  // The box score as far as the replay has shown it, and in a league game the season before it.
  const stats = statsScreen(byId('stats-dialog'), {
    read: () => ({
      box: computeBoxScore(data.plays, list.selectedIndex, playShown(), gameNames ?? gameCodes, { live: !!live }),
      season: data.seasonStats,
      colors: clubColors,
      over: ended && !reel && picks.length > 0,
      inLeague: !!pausedExhibition && !visiting,
    }),
    pause: hold,
    resume: () => run(true),
    highlights: () => startReel(0),
    hub: () => byId('league').click(),
  })
  byId('stats').onclick = () => stats.open()
  // The key plays of the game on screen (`picks`), whether its last play has been seen (`ended`)
  // and the pass through them (`reel`): the highlight on screen and the moment to go back to.
  let picks = []
  let ended = false
  let reel = null
  // The game to go back to while an earlier game's highlights or a saved play are on screen.
  let visiting = null
  const highlights = highlightsMenu(byId('highlights-dialog'), {
    current: () => ({
      picks, ended, game: data, names: gameNames ?? gameCodes,
      title: visiting ? data.title : '',
      // Only a game watched here is kept, and an earlier one already is.
      recording: visiting ? null : () => highlightRecording(data, picks, {
        codes: gameCodes, names: gameNames, title: gameTitle(),
      }),
    }),
    play: startReel,
    open: visit,
    pause: hold,
    resume: () => run(true),
  })
  byId('highlights').onclick = () => highlights.open()
  const savedPlays = savedPlaysMenu(byId('saved-plays-dialog'), {
    open: visitSaved,
    spare: () => exhibition.park,
    pause: hold,
    resume: () => run(true),
  })
  byId('saved-plays').onclick = () => savedPlays.open()
  byId('reel-previous').onclick = () => showHighlight(reel.at - 1)
  byId('reel-next').onclick = () => showHighlight(reel.at + 1)
  byId('reel-end').onclick = () => leaveReel()
  const lighting = byId('lighting')
  lighting.onchange = () => {
    readBanner()
    schedule()
  }
  let skyStarts
  let zoneOn = true
  function setZone(on) {
    zoneOn = on
    zoneToggle.setAttribute('aria-pressed', String(zoneOn))
    schedule()
  }
  // The fielder close-up takes over from the Camera menu while it is on.
  let fielderOn = false
  let orbit = START_ORBIT
  // A close play shown again: the angle on screen, how many there are and the moment to go back to.
  let again = null
  const camera = () => (again ? `close-${again.angle}` : fielderOn ? fielderPick.value : view.value)
  function setFielder(on) {
    fielderOn = on
    fielderToggle.setAttribute('aria-pressed', String(on))
    fielderPick.hidden = !on
    document.querySelector('canvas').classList.toggle('orbits', on)
    schedule()
  }
  let data, weather, inning, board, controls, pausedExhibition, uniforms, gameCodes, gameNames, clubColors
  // A live game (`live`) grows by one play at a time; a recording has them all.
  let live = null
  // The game whose next pitch is on its way. The menu waits until it is here.
  let fetching = null
  // The latest moment of the newest live play that has been on screen.
  let seen = -Infinity
  function playTitle({ pitch }, number, total) {
    const action = pitch.call === 'Pickoff' ? 'Pickoff attempt' : `Pitch ${number}${total ? '/' + total : ''}`
    return `Inning ${pitch.before?.inning ?? '?'} · ${action} · ${pitch.batter || 'Batter'}`
  }
  const savedTitle = ({ pitch }) => `Inning ${pitch.before?.inning ?? '?'} · Saved play · ${pitch.batter || 'Batter'}`
  const pitchTotal = () => data.plays.filter((p) => p.pitch.call !== 'Pickoff').length
  const gameTitle = () =>
    data.title ?? (data.practice ? 'Practice game' : gameCodes && data.day != null ? 'League game · Day ' + data.day : data.saved ? 'Saved play' : 'Exhibition game')
  function setBoard(display = data.plays) {
    const [visitors, hosts] = uniforms ?? exhibitionKits
    // A home uniform is white: its club color is on the numerals.
    clubColors = [visitors.primary, hosts.numeral ?? hosts.primary]
    board = scoreboard(display, byId('scoreboard'), gameCodes, data.park.base, {
      strip: byId('game-info'),
      title: gameTitle(),
      colors: clubColors,
      // The last play of a live game or of a saved play is not the end of the game.
      live: !!live || !!data.saved,
      batting: data.batting,
      thrown: data.thrown,
    })
    controls = inningControls(data.plays, jump)
  }
  function loadGame(recording, codes, kits, names, warnings = [], game = null) {
    reel = visiting = null
    live = game
    seen = -Infinity
    manager.show(live)
    // Only an exhibition carries ratings. A league's true ratings stay with its scouts.
    ratings.load(recording.players)
    card.hide()
    uniforms = kits ?? savedUniforms(recording.kits)
    gameCodes = codes
    gameNames = names
    render = loadScene(recording)
    data = recording
    firstBase.reset(data)
    findRoomAhead(data)
    byId('seed').title = data.park.name ?? ''
    let seconds = 0
    skyStarts = data.plays.map(p => {
      const start = seconds
      seconds += p.duration
      return start
    })
    showWarnings(warnings)
    weather = gameWeather(data.park)
    // The light a game was played in. A game with no start time keeps the last choice.
    if (weather?.firstPitch != null) lighting.value = weather.night ? 'night' : 'day'
    const row = byId('weather')
    row.textContent = !live && weather ? [
      weather.label, weather.firstPitch == null ? '' : 'First pitch ' + timeOfDay(0, weather.firstPitch),
    ].filter(Boolean).join(' · ') : ''
    row.hidden = !row.textContent
    list.replaceChildren()
    byId('seed').textContent = data.saved
      ? 'Saved play · ' + (codes ? codes.join(' @ ') : 'Seed ' + data.seed)
      : data.practice
      ? 'Practice · ' + codes.join(' @ ')
      : codes && data.day != null
      ? 'Day ' + data.day + ' · ' + codes.join(' @ ')
      : codes
      ? codes.join(' @ ') + (data.seed != null ? ' · Seed ' + data.seed : '')
      : data.seed != null ? 'Seed ' + data.seed : 'Saved replay'
    inning = !!data.plays[0].pitch
    findHighlights()
    byId('scoreboard').hidden = byId('steps').hidden = !inning
    byId('game-info').hidden = !inning
    trackingToggle.hidden = !inning
    // One play has no box score.
    byId('stats').hidden = !inning || !!data.saved
    showNote()
    if (inning) {
      setBoard()
      list.setAttribute('aria-label', 'Choose a play')
      const total = live ? 0 : pitchTotal()
      let pitches = 0
      data.plays.forEach((p, i) => {
        if (p.pitch.call !== 'Pickoff') pitches++
        list.add(new Option(data.saved ? savedTitle(p) : playTitle(p, pitches, total), i))
      })
    } else data.plays.forEach((p, i) => list.add(new Option('#' + p.index + ' · ' + (p.summary || 'Play'), i)))
    if (data.saved) showOnly(0)
    const example = data.plays.findIndex((p) => Number(data.seed) === 1 && p.index === 9)
    if (!inning && example >= 0) list.selectedIndex = example
  }
  // The note that was kept with a saved play.
  function showNote() {
    const { saved } = data
    byId('saved-note').hidden = !saved
    byId('saved-moment').hidden = true
    if (!saved) return
    byId('saved-about').textContent = [saved.about, dateText(saved.when)].filter(Boolean).join(' · ')
    byId('saved-words').textContent = saved.note || 'No note was written.'
    byId('saved-warning').textContent = saved.warning ?? ''
  }
  // A live game has none until it is over.
  function findHighlights() {
    picks = !inning || data.saved ? [] : data.highlights ?? pickHighlights(data.plays)
    ended = !!data.highlights
    // The launcher can show earlier games over any recording.
    byId('highlights').hidden = !picks.length && !highlights.launcher
  }
  // Pause, and say whether the replay was running.
  function hold() {
    const on = running
    run(false)
    return on
  }
  function startReel(n) {
    reel ??= { back: { index: list.selectedIndex, t } }
    showHighlight(n)
    run(true)
  }
  function showHighlight(n) {
    if (!picks[n]) return
    reel.at = n
    jump(picks[n].at)
  }
  // Go back to the moment before the highlights, or to the game before the earlier one.
  function leaveReel() {
    if (visiting) return leaveVisit()
    const { back } = reel
    reel = null
    list.selectedIndex = back.index
    select()
    seek(back.t)
  }
  // Show the highlights of an earlier game, or a saved play. Returns the reason if that is not possible.
  async function visit(recording, at = 0) {
    if (live) return 'Leave your game first.'
    const check = await validateReplay(recording)
    if (!check.ok) return `${recording.highlights ? 'These highlights' : recording.saved ? 'This play' : 'This recording'} cannot be played. ${check.errors[0]}`
    const from = visiting ?? {
      data, gameCodes, uniforms, gameNames, ended, back: reel?.back ?? { index: list.selectedIndex, t },
      view: { camera: view.value, fielder: fielderOn, pick: fielderPick.value, orbit, speed: speed.value },
    }
    loadGame(recording, recording.codes, undefined, recording.names, check.warnings)
    visiting = from
    savedPlays.left()
    if (recording.highlights)
      byId('seed').textContent = 'Highlights' + (recording.codes ? ' · ' + recording.codes.join(' @ ') : ' · Seed ' + recording.seed)
    byId('flag').disabled = true
    list.selectedIndex = at
    select()
    return null
  }
  // The recording that this page was opened with. The launcher can open it with one saved play.
  function loadOwn(recording, warnings) {
    loadGame(recording, recording.codes, undefined, recording.names, warnings)
  }
  // A saved play starts with the usual cameras and speed. `moment` is where Nathan flagged it.
  async function visitSaved(recording, at, moment) {
    const problem = await visit(recording, at)
    if (problem) return problem
    setView({ camera: 'broadcast', fielder: false, orbit: START_ORBIT, speed: '1' })
    if (recording.saved) showOnly(at)
    const button = byId('saved-moment')
    button.hidden = !moment
    button.onclick = () => goTo({ ...moment, play: at })
    return null
  }
  // The other plays of a saved play are there only for the way it ends.
  function showOnly(at) {
    for (const option of list.options) option.hidden = option.disabled = option.index !== at
  }
  function setView(to) {
    view.value = to.camera
    orbit = to.orbit
    setSpeed(to.speed)
    if (to.pick) fielderPick.value = to.pick
    setFielder(to.fielder)
  }
  function leaveVisit() {
    const from = visiting
    loadGame(from.data, from.gameCodes, from.uniforms, from.gameNames)
    ended = from.ended
    savedPlays.left()
    setView(from.view)
    byId('flag').disabled = false
    list.selectedIndex = from.back.index
    select()
    seek(from.back.t)
  }
  // The close play that was on screen last, as far as the replay has shown it. In the highlights and
  // in a saved play only the play on screen counts.
  const LOOK_BACK = 40
  const closeBefore = new WeakMap()
  // Getting a play ready can take a while when a man has to find room beside a
  // runner (bag-room.js), so do it once.
  const stagedPlays = new WeakMap()
  function stage(raw, next) {
    const known = stagedPlays.get(raw)
    if (known && known.next === next) return known.play
    const staged = stagedPlay(raw, data.park, next, data.plays)
    stagedPlays.set(raw, { next, play: staged })
    return staged
  }
  function wasClose(index) {
    const raw = data.plays[index]
    if (!raw.pitch || !raw.catches?.length) return false
    if (!closeBefore.has(raw)) {
      const staged = stage(raw, data.plays[index + 1])
      closeBefore.set(raw, !!closePlay(staged, review(staged).events, data.park.base))
    }
    return closeBefore.get(raw)
  }
  let earlierClose = null
  function findEarlierClose() {
    earlierClose = null
    if (!inning || reel || data.saved) return
    const from = list.selectedIndex
    for (let i = from - 1; i >= Math.max(0, from - LOOK_BACK) && earlierClose == null; i--) if (wasClose(i)) earlierClose = i
  }
  function lastClose() {
    if (!inning) return null
    const here = closePlay(play, info.events, data.park.base)
    return here && t >= here.at + AFTER_S / 2 ? list.selectedIndex : earlierClose
  }
  // Show it slowly from the best angle, then from the second one, and go back.
  function showAgain() {
    const index = lastClose()
    if (index == null || fetching || again) return
    startAgain(index, 1, { index: list.selectedIndex, t, running })
    if (again) run(true)
  }
  function startAgain(index, angle, back = null) {
    const { index: from, t: moment } = { index: list.selectedIndex, t }
    if (index !== list.selectedIndex) {
      list.selectedIndex = index
      select()
    }
    const angles = closeAngles(play, info, data.park).length
    if (!angles) {
      list.selectedIndex = from
      select()
      seek(moment)
      return
    }
    const { at, title } = closePlay(play, info.events, data.park.base)
    again = { angle: Math.min(angle, angles), angles, title, from: Math.max(startTime, at - BEFORE_S), to: Math.min(maxTime, at + AFTER_S), back }
    seek(again.from)
    drawAgain()
  }
  function showAngle(angle) {
    const on = running
    again.angle = angle
    seek(again.from)
    drawAgain()
    if (on) run(true)
  }
  function endAgain() {
    const { back } = again
    again = null
    if (back) {
      if (back.index !== list.selectedIndex) {
        list.selectedIndex = back.index
        select()
      }
      seek(back.t)
    }
    drawAgain()
    run(!!back?.running)
  }
  function drawAgain() {
    byId('again').hidden = !again
    drawReel()
    if (!again) return
    const pitch = play.pitch
    byId('again-where').textContent =
      `${again.title} · Inning ${pitch.before?.inning ?? '?'} · ${pitch.batter || 'Batter'}` +
      (again.angles > 1 ? ` · Angle ${again.angle} of ${again.angles}` : '')
    byId('again-angle').hidden = again.angles < 2
  }
  byId('close-play').onclick = showAgain
  byId('again-angle').onclick = () => showAngle(again.angle === 1 ? 2 : 1)
  byId('again-end').onclick = endAgain
  function drawReel() {
    byId('reel').hidden = !!again || (!reel && !visiting)
    byId('steps').hidden = !!again || !inning || !!reel || !!data.saved
    byId('reel-end').textContent = visiting ? 'Back to your game' : 'Leave highlights'
    byId('reel-previous').hidden = byId('reel-next').hidden = !reel
    if (!reel) {
      byId('reel-where').textContent = data.saved ? 'Saved play' : data.highlights ? 'Earlier game' : 'Recording'
      return
    }
    const pick = picks[reel.at]
    byId('reel-where').textContent = `Highlight ${reel.at + 1} of ${picks.length} · ${inningText(pick)}`
    byId('reel-previous').disabled = !reel.at
    byId('reel-next').disabled = reel.at === picks.length - 1
  }
  let play,
    startTime,
    maxTime,
    sideChange = null,
    breakRealS = 0,
    // The live play that is still on while the first pitch of the next half is known.
    goingIn = null,
    deck = null,
    breakBanner = null,
    homer = null,
    info,
    signals = [],
    t,
    elapsed,
    last,
    running,
    pending = true,
    rate = Number(speed.value)
  function schedule() {
    if (pending) return
    pending = true
    requestAnimationFrame(frame)
  }
  const more = byId('hud-more')
  const toolList = byId('controls')
  // Only the panel below the field is a display choice. A phone's sheet
  // covers the field, so it starts closed and never changes that choice.
  const playbackKey = '3d-baseball.playback.v1'
  let keepOpen = false
  try {
    keepOpen = localStorage.getItem(playbackKey) === 'on'
  } catch { /* Storage may be unavailable. */ }
  const isSheet = () => getComputedStyle(toolList).getPropertyValue('--playback-sheet') === '1'
  let sheet = isSheet()
  function showTools(open) {
    more.setAttribute('aria-expanded', String(open))
    if (!open) {
      byId('extra-tools').open = false
      if (toolList.contains(document.activeElement) && !document.activeElement.getClientRects().length) more.focus()
    }
    schedule() // Resizing the field needs a fresh frame even while paused.
  }
  function chooseTools(open) {
    showTools(open)
    if (sheet) return
    keepOpen = open
    try {
      localStorage.setItem(playbackKey, open ? 'on' : 'off')
    } catch { /* Keep the choice for this visit. */ }
  }
  function dismissTools() {
    if (sheet && more.getAttribute('aria-expanded') === 'true') showTools(false)
  }
  if (!sheet && keepOpen) showTools(true)
  more.onclick = () => {
    const opening = more.getAttribute('aria-expanded') === 'false'
    if (opening) run(false)
    chooseTools(opening)
    if (opening) {
      toolList.scrollTop = 0
      byId('play-tools').scrollTop = 0
      time.focus({ preventScroll: true })
    }
  }
  // Dismiss the sheet when another screen, frame or camera needs the picture.
  toolList.addEventListener('click', (event) => {
    if (event.target.closest('[aria-haspopup="dialog"], #tracking-toggle, #ratings-toggle')) dismissTools()
  })
  byId('play-tools').addEventListener('click', (event) => {
    if (event.target.closest('#steps button, #cues button')) dismissTools()
  })
  toolList.addEventListener('change', (event) => {
    if (event.target.matches('#view, #fielder-pick, #skip, #plays')) dismissTools()
  })
  window.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || more.getAttribute('aria-expanded') !== 'true' || document.querySelector('dialog[open]')) return
    chooseTools(false)
    more.focus()
  })
  // A slow draw can span an entire phrase. Sync pending music and PA
  // on the control gesture, including when resuming during a break.
  function syncSound(dt = 0) {
    if (running && !card.visible)
      sound.update(!firstBase.blind && rate <= 2, 0, attendance(data), elapsed, rate, dt)
  }
  function run(on) {
    if (on) dismissTools()
    running = on
    if (on) {
      sound.enable()
      syncSound()
    } else sound.update(false, 0, 0, elapsed)
    toggle.textContent = on ? 'Pause' : atEnd() ? 'Replay' : 'Play'
    toggle.dataset.state = on ? 'playing' : 'paused'
    last = performance.now()
    schedule()
  }
  // The result of the play on screen is known.
  function playShown() {
    return t >= Math.min(info.ballEnd, play.duration)
  }
  function atEnd() {
    return !again && t >= maxTime && (!inning || !!data.saved || list.selectedIndex === data.plays.length - 1) && !atLiveEnd()
  }
  // The newest pitch of a live game that goes on: what comes next is not decided yet.
  function atLiveEnd() {
    return !!live && !live.over && list.selectedIndex === data.plays.length - 1
  }
  const everyPitch = () => show.value === 'every'
  // Keep the graphic and the announcement on the same plan when
  // skipping pitches or replacing a hitter during a break.
  let entrance
  function planEntrance() {
    entrance = breakSound(data.plays, list.selectedIndex, sideChange, everyPitch())
    return entrance
  }
  // Open the Manager menu now if the ball is not in play. Returns false if it is, or 'soon'
  // while the simulator still works on the next pitch.
  function openManager() {
    if (fetching || live.busy) return 'soon'
    if (card.visible) return false
    const newest = data.plays.length - 1
    const moment = live.takenBack ? 'before' : managerMoment(data.plays[newest], seen)
    if (!moment || (moment === 'after' && live.over)) return false
    // Show the moment he manages: the setup of the pitch, the change of sides before it or the end of the play.
    const changing = moment === 'before' && list.selectedIndex === newest - 1 && sideChange && (t >= play.duration || goingIn === play)
    if (list.selectedIndex !== newest && !changing) {
      list.selectedIndex = newest
      select()
    }
    if (moment === 'after') elapsed = t = play.duration
    run(false)
    dismissTools()
    manager.open(moment === 'before')
    return true
  }
  // Work with the live game, one task at a time. A task ends early when another game is on screen.
  async function withGame(task) {
    const game = live
    if (game.busy || fetching === game) return
    fetching = game
    try {
      await task(game)
    } catch (error) {
      if (live !== game) return
      gameGrew()
      run(false)
      showError('The game stopped.', [error.message], { canDismiss: true })
    } finally {
      if (fetching === game) fetching = null
    }
  }
  // Ask the simulator for one more pitch. After an order that took the newest pitch back, the new
  // one replaces it. Returns false when another game is on screen by now.
  async function addPitch(game) {
    const replaces = game.takenBack
    const next = await game.next()
    // The play is checked like any recording before it is shown.
    const check = await validateReplay({ ...data, plays: [next] })
    if (live !== game) return false
    if (!check.ok) throw new Error('This pitch cannot be shown.')
    seen = -Infinity
    if (replaces) {
      data.plays = [...data.plays.slice(0, -1), next]
      list.options[data.plays.length - 1].textContent = playTitle(next, pitchTotal())
    } else {
      skyStarts.push(skyStarts.at(-1) + data.plays.at(-1).duration)
      data.plays = [...data.plays, next]
      list.add(new Option(playTitle(next, pitchTotal()), data.plays.length - 1))
    }
    return true
  }
  // The live game has new plays.
  function gameGrew() {
    setBoard()
    findHighlights()
    manager.arrived(data.plays)
    controls(list.selectedIndex)
  }
  // Show the end of the newest pitch and open the Manager menu there.
  function stopAtNewest() {
    list.selectedIndex = data.plays.length - 1
    select()
    elapsed = t = seen = play.duration
    live.timeCalled = true
  }
  // Play on to the next pitch to show, and show it. The manager's own stops still hold.
  function nextLivePitch(automatic = false) {
    return withGame(async (game) => {
      if (game.unsure) {
        await game.settle()
        // The order did not count: the newest pitch stands and can be shown.
        if (!game.takenBack) return
      }
      const from = list.selectedIndex
      // The pitch that an order took back. The next one replaces it.
      const replaced = game.takenBack ? data.plays.at(-1) : null
      // Is it the one on screen? If not, the pitch before it is, perhaps with a new pitcher on his way.
      const onScreen = replaced && from === data.plays.length - 1
      let halfStarts, relieved, watched
      do {
        if (!await addPitch(game)) return
        const [before, after] = data.plays.slice(-2)
        halfStarts = isSideChange(before, after)
        // A new pitcher comes in. If the pitch taken back had him too, he has come in already.
        relieved = isPitchingChange(before, after) &&
          !(onScreen && data.plays.length - 1 === from && !isPitchingChange(replaced, after))
        watched = everyPitch() || worthWatching(after)
      } while (!halfStarts && !relieved && !watched && !manager.stops())
      gameGrew()
      // He looks at another pitch by now.
      if (list.selectedIndex !== from) return
      const newest = data.plays.length - 1
      if (!halfStarts && !relieved && !watched) return stopAtNewest()
      // Go back to the pitch before the new pitcher to see him come in. After an order that took a
      // pitch back, that one has been seen, so only its end is shown.
      if (relieved && (onScreen || from !== newest - 1)) {
        const on = running
        list.selectedIndex = newest - 1
        select()
        if (from === newest) elapsed = t = play.duration
        if (on) run(true)
        return
      }
      const substitute = !!replaced && replaced.index === data.plays[newest].index && batterChanged(replaced, data.plays[newest])
      // A tactical order can replace a pitch without replacing either player.
      // Leave an introduction in progress alone in that case.
      if (replaced && sideChange && !substitute && !relieved && from === newest - 1 &&
          replaced.actors.every(a => data.plays[newest].actors.some(b => a.id === b.id && a.playerId === b.playerId))) return
      // The next hitter sets off from here. The others start with their break.
      const now = t - play.duration
      sideChange = from === newest - 1
        ? breakAfter(data.plays, from, play, data.park, { hitters: everyPitch(), since: Math.max(0, now), now }) : null
      if (!sideChange) {
        const on = running
        list.selectedIndex = newest
        select({ substitute, takenBack: !!replaced, continuous: automatic && on && !replaced && newest === from + 1 })
        if (on) run(true)
        return
      }
      // The half is over or a new pitcher comes in: the players move behind the banner.
      readBanner()
      // In a live game the viewer learns about this break only now.
      sound.planMusic(play, data.plays[newest], planEntrance(), data.seed, {
        pinch: substitute || entersToHit(data.plays, newest), first: firstTrip(data.plays, newest),
      })
      if (now < 0) goingIn = play
      maxTime = play.duration + sideChange.duration
      time.max = maxTime
      if (sideChange.walkUp && !sideChange.pitchers) elapsed = t
      // An order during the break does not start it again, unless it brought in another pitcher.
      else if (!replaced || relieved && isPitchingChange(replaced, data.plays[newest])) elapsed = t = Math.min(t, play.duration)
      // A late order during a side change needs just the entrance again.
      else if (substitute) elapsed = t = Math.min(t, maxTime - 7.9)
      last = performance.now()
      schedule()
    })
  }
  // Go on from play `index` to the next one to show.
  function goOn(index, automatic = false) {
    const next = nextShown(data.plays, index, everyPitch())
    if (next != null) jump(next, automatic && next === index + 1)
    else if (!live) jump(data.plays.length - 1)
    else if (manager.stops()) stopAtNewest()
    else nextLivePitch(automatic)
  }
  // The half-inning on screen. After the last out of a live half it is the one to come.
  function halfNow() {
    if (live?.takenBack || !atLiveEnd() || t < play.duration) return data.plays[list.selectedIndex].pitch.before
    return halfAfter(play)
  }
  // The list of what to skip to. It changes only with the half-inning, so an open list stays open.
  let skipFrom = null, choices = []
  function drawSkip() {
    skip.hidden = !inning || !(live || wholeGame(data.plays))
    if (skip.hidden) return
    const now = halfNow()
    skip.disabled = skipping || (!live || live.over) && t >= play.duration && list.selectedIndex === data.plays.length - 1
    if (inningText(now) === skipFrom) return
    skipFrom = inningText(now)
    choices = skipChoices(now)
    skip.replaceChildren(new Option('Skip to…', ''), ...choices.map(({ text }, i) => new Option(text, i)))
  }
  let skipping = false
  // The skip he asked for while the simulator was at work. It starts when that is done.
  let skipAsked = null
  skip.onchange = () => {
    const { to, text } = choices[skip.value]
    skip.value = ''
    // The focus goes back to the page, so that the keys work again.
    skip.blur()
    const at = landing(data.plays, list.selectedIndex, to)
    if (at >= 0) {
      manager.resume()
      jump(at)
      run(true)
    } else if (live) {
      skipAsked = { game: live, to, text }
      schedule()
    } else jump(data.plays.length - 1)
  }
  // Play a live game on without showing it, while the computer manages. Then the club is his again.
  function startSkip() {
    const { game, to, text } = skipAsked
    if (live === game && (fetching === game || game.busy)) return schedule()
    skipAsked = null
    if (live === game) skipLive(to, text)
  }
  function skipLive(to, text) {
    return withGame(async (game) => {
      let stopped = false
      const half = () => game.takenBack ? data.plays.at(-1).pitch.before : halfAfter(data.plays.at(-1))
      const progress = () => {
        const { score } = data.plays.at(-1).pitch.after
        manager.skipping(`Skipping to: ${text} · Now ${inningText(half())}, ${score.join('–')}`, () => { stopped = true })
      }
      manager.resume()
      run(false)
      skipping = true
      progress()
      try {
        // He may have given the club to the computer for the whole game already.
        await game.settle()
        const mine = game.state.auto !== 'end'
        if (mine) await game.order('auto', { until: 'end', skip: true })
        // A pitch that was taken back has to be played again before he can stop.
        while (live === game && !game.over && (game.takenBack || !stopped && !reached(half(), to))) {
          if (!await addPitch(game)) return
          progress()
        }
        if (live !== game) return
        gameGrew()
        if (mine && !game.over) await game.order('auto', { until: 'off' })
        if (live !== game) return
        if (mine && !game.over) return stopAtNewest()
        list.selectedIndex = data.plays.length - 1
        select()
        run(true)
      } finally {
        skipping = false
        if (live === game) manager.skipping(null)
        schedule()
      }
    })
  }
  function jump(index, continuous = false) {
    const resume = running
    list.selectedIndex = index
    select({ continuous: continuous && resume })
    if (resume) run(true)
  }
  function seek(at) {
    card.hide()
    cardDone = -1
    breakRealS = 0
    // A pitch that was taken back is never shown.
    const end = (live?.takenBack || live?.unsure) && list.selectedIndex === data.plays.length - 1 ? play.ball[0][0] - 0.001 : maxTime
    t = Math.max(startTime, Math.min(end, at))
    elapsed = t
    run(false)
  }
  const breakName = (sides) => sideChange.pitchers ? 'New pitcher' : sideChange.walkUp ? 'Next hitter' : sides
  function setRange() {
    maxTime = sideChange ? play.duration + sideChange.duration
      : Math.max(play.duration, catcherDone(play, info.events[0]), scorersDone(play), tagsShown(info.events))
    // A final strike can leave only a fraction of a second after the call.
    if (inning && !data.saved && !reel && play.pitch?.lineScore?.final) {
      maxTime = Math.max(maxTime, lastCallEnd(play, signals))
      sound.finalCardAt(maxTime)
    }
    time.max = maxTime
  }
  function cueItems() {
    return sideChange
      ? [...info.cues, { name: breakName('Change sides'), t: play.duration + 0.01 }]
      : info.cues
  }
  function cueButton({ name, t }) {
    const button = document.createElement('button')
    button.textContent = name
    if (name === 'Contact') button.id = 'contact'
    button.title = 'Pause at ' + t.toFixed(3) + ' s'
    button.onclick = () => seek(t)
    return button
  }
  let opening
  show.onchange = () => {
    const index = list.selectedIndex + 1
    if (!inning || reel || data.saved || !data.plays[index]) return
    const before = sideChange
    const previous = breakSound(data.plays, index - 1, before, !everyPitch())
    // Reconsider an ordinary entrance while the play is still on screen.
    // Never rewind a walk that has started or shorten a change of sides.
    if (t <= play.duration && (!before || before.walkUp && !before.pitchers)) {
      sideChange = everyPitch() ? breakAfter(data.plays, index - 1, play, data.park, { hitters: true, now: t - play.duration }) : null
      if (before !== sideChange) {
        readBanner()
        setRange()
        byId('cues').replaceChildren(...cueItems().map(cueButton))
      }
    }
    const planned = planEntrance()
    if (previous === planned) return
    // Leave the current pitch, its sounds and the running clock alone.
    sound.planMusic(play, data.plays[index], planned, data.seed, {
      opening, pinch: entersToHit(data.plays, index), first: firstTrip(data.plays, index),
    })
    schedule()
  }
  function readBanner() {
    const at = Number(list.value)
    breakBanner = sideChange?.pitchers
      ? pitcherBanner(data.plays[at], data.plays[at + 1], sideChange.pitchers, gameNames ?? gameCodes)
      : sideChange && !sideChange.walkUp ? bannerFor(data.plays, at, gameNames, weather?.firstPitch ?? FIRST_PITCH_MIN[lighting.value === 'night' ? 'night' : 'day'], data.batting) : null
  }
  function select({ substitute = false, takenBack = false, continuous = false } = {}) {
    goingIn = null
    card.hide()
    cardDone = -1
    breakRealS = 0
    // Another play, chosen by hand, ends the highlights.
    if (reel && picks[reel.at].at !== list.selectedIndex) reel = null
    again = null
    drawAgain()
    findEarlierClose()
    const nextPlay = inning ? data.plays[Number(list.value) + 1] : null
    play = stage(data.plays[list.value], nextPlay)
    firstBase.changed(play, list.selectedIndex)
    // The next highlight follows at once, so nobody changes sides or walks off in between.
    sideChange = nextPlay && !reel ? breakAfter(data.plays, list.selectedIndex, play, data.park, { hitters: everyPitch() }) : null
    deck = inning ? onDeck(data.plays, list.selectedIndex, play, data.park) : null
    readBanner()
    info = review(play)
    homer = homeRunFor(play, data)
    signals = umpireSignals(play, info.events, data.park.base)
    startTime = playStart(play)
    const prev = data.plays[list.selectedIndex - 1]
    const legacy = prev && !isSideChange(prev, play) && batterChanged(prev, play) &&
      !play.actors.some(a => !a.fielding && a.id === play.batter && a.playerId != null)
    opening = null
    if (substitute || !takenBack && inning && !reel && everyPitch() && (!prev || legacy)) {
      // The opening hitter and old recordings have no entrance to speak
      // over. Leave time for the order and the name before the delivery.
      startTime = Math.min(startTime, -4.95)
      opening = { at: startTime, substitute, first: firstTrip(data.plays, list.selectedIndex) }
    }
    const index = list.selectedIndex + 1
    sound.select(play, info, data.park, nextPlay, data.seed, sideChange, {
      continuous,
      opening, pinch: sideChange && entersToHit(data.plays, index), first: sideChange && firstTrip(data.plays, index),
    })
    const planned = planEntrance()
    if (planned !== sideChange) sound.planMusic(play, nextPlay, planned, data.seed, { opening })
    time.min = startTime
    if (inning) controls(list.selectedIndex)
    byId('play-detail').textContent = ''
    setRange()
    byId('cues').replaceChildren(
      ...cueItems().map(cueButton),
    )
    // A seek pauses the mixer. Let a call finish across an automatic pitch
    // change, even when the next setup starts on a negative clock.
    if (continuous) elapsed = t = startTime
    else seek(startTime)
  }
  function advance(now) {
    const dt = Math.max(0, now - last)
    last = now
    // The line score holds the replay still for five real seconds, whatever the speed.
    // A change of sides shows its banner instead and never stops the replay.
    if (again) {
      if (running) {
        elapsed += (dt * Math.min(rate, REPLAY_RATE)) / 1000
        t = Math.min(again.to, elapsed)
        if (elapsed >= again.to) {
          if (again.angle < again.angles) showAngle(again.angle + 1)
          else endAgain()
        }
      }
    } else if (card.visible) {
      if (card.tick(dt, running)) endCard()
    } else if (running && (live?.takenBack || live?.unsure)) {
      nextLivePitch()
    } else if (running) {
      elapsed += (dt * rate) / 1000
      t = Math.min(maxTime, elapsed)
      if (reel) {
        if (elapsed >= maxTime + HIGHLIGHT_GAP_S) {
          if (picks[reel.at + 1]) showHighlight(reel.at + 1)
          else {
            run(false)
            highlights.open()
          }
        }
      } else if (inning) {
        const index = list.selectedIndex
        if (data.saved) {
          if (atEnd()) run(false)
        } else if (atLiveEnd()) {
          // One slow frame may reach the end of the play and of the wait after it.
          seen = Math.max(seen, t)
          const end = play.recordedEnd ?? play.duration
          // After the last out the fielders go in at once, and the man with the ball does not
          // stand there. The viewer needs the first pitch of the next half for that.
          const done = play.pitch?.after?.outs === 3 && !manager.stops() ? end
            : Math.max(play.duration, end + nextWait(play))
          if (elapsed >= done && !(manager.stops() && openManager())) nextLivePitch(true)
        } else if (sideChange) {
          const check = halfBreakAction({
            sideChange, elapsed, playDuration: play.duration, maxTime,
            holdSeconds: settings.holdSeconds(), breakRealS, dtMs: dt, running,
          })
          breakRealS = check.breakRealS
          if (check.done) goOn(index, true)
        } else {
          let action = advancePitch(data.plays, index, elapsed)
          // Let a man who won the game walk away from the plate before the replay stops.
          if (action === 'stop' && t < maxTime) action = 'play'
          // The next pitch waits until the pitcher has the ball back and the runners are on their bases.
          if (action !== 'play' && elapsed < Math.max(play.returnThrow?.end ?? 0, play.walkedBack ?? 0)) action = 'play'
          if (action !== 'play' && cardFor(data.plays, index) && cardDone !== index) {
            const holdS = settings.holdSeconds()
            if (holdS <= 0) {
              if (cardFor(data.plays, index).final) {
                endCard(false)
                run(false)
                return dt
              }
              cardDone = index
            } else {
              card.show(play, gameNames, running, holdS)
              return dt
            }
          }
          // The card has taken the place of the usual pause before the next batter.
          if (action === 'hold' && cardDone === index) action = 'next'
          if (action === 'next') goOn(index, true)
          if (action === 'stop') run(false)
        }
      } else if (atEnd()) run(false)
    }
    return dt
  }
  // Close the card (time up or Enter) and let the replay go on to the next half.
  // Enter goes there at once, playing, even if the card was paused; the final card just closes.
  function endCard(enter) {
    const index = list.selectedIndex
    cardDone = index
    card.hide()
    last = performance.now()
    const next = enter && inning ? nextAfterCard(data.plays, index) : null
    if (next != null) {
      goOn(index)
      run(true)
    } else schedule()
    // The full box score follows the final line score.
    if (cardFor(data.plays, index)?.final) stats.open()
  }
  function highlightCue() {
    const list = byId('cues')
    const index = cueItems().findLastIndex((c) => t >= c.t - 1e-7)
    const active = list.children[index]
    if (!active || active.getAttribute('aria-current') === 'step') return
    list.querySelector('[aria-current]')?.removeAttribute('aria-current')
    active.setAttribute('aria-current', 'step')
    // Follow the current moment without scrolling Picture & sound out of view.
    if (list.scrollWidth > list.clientWidth) {
      active.scrollIntoView({ block: 'nearest', inline: 'nearest', container: 'nearest' })
    }
  }
  // For the lines on the field: the last pitch to the same hitter goes beside this one.
  function trackedPitch() {
    return inning && tracking.on ? { previous: pitchBefore(data.plays, list.selectedIndex) } : null
  }
  const replayTag = byId('scoreboard').querySelector('.bug-replay')
  let boardFrame
  function updateBoards(boardTime) {
    boardFrame = inning && board(list.selectedIndex, playShown(), boardTime, info, signals)
  }
  function frame(now) {
    pending = false
    // A seek and a slow frame can both cross release in one step. Keep
    // the setup on screen until the launcher has accepted that delivery.
    if (live && !live.released && !live.takenBack && !live.unsure &&
        list.selectedIndex === data.plays.length - 1 &&
        (running ? elapsed + (now - last) * rate / 1000 : t) >= play.ball[0][0]) {
      if (fetching || live.busy) return schedule()
      return withGame(async game => {
        try {
          await game.release()
          schedule()
        } catch (error) {
          if (live === game) seek(startTime)
          throw error
        }
      })
    }
    const dt = advance(now)
    time.value = t
    clock.textContent = t.toFixed(3) + ' s'
    time.style.setProperty(
      '--progress',
      (100 * (t - startTime)) / (maxTime - startTime) + '%',
    )
    const changing = Boolean(sideChange && t > play.duration)
    const sign = changing ? null : signAt(play, t)
    const firstSign = changing ? null : firstSignText(play, t)
    const call = changing ? null : activeCall(signals, t)
    const clubs = clubColors?.map((color) => ({ color, text: clubText(color) }))
    const incoming = !inning || again || reel || data.saved || card.visible ? null
      : walkUpIndex(data.plays, list.selectedIndex, t, play.duration, opening, entrance, rate)
    document.body.classList.toggle('between-hitters', !!inning && !data.saved && !again && !reel &&
      betweenHitters(play, data.plays[list.selectedIndex + 1], t))
    hitterCard.show(data, incoming, gameCodes, clubs)
    banner.show(changing && incoming == null ? breakBanner : null, clubs)
    homeRun.show(homer && t >= homer.at && !changing && !card.visible ? homer : null, clubs)
    // Keeps its place while the banner is up: on phones the field would change size without it.
    if (inning) byId('scoreboard').style.visibility = changing && !!breakBanner && !sideChange.pitchers ? 'hidden' : ''
    byId('phase').textContent = changing
      ? breakName('Changing sides') + (data.saved ? '' : ' · Enter to skip')
      : sign
        ? `Coach ${sign.go ? 'sends' : 'stops'} · Runner ${sign.runnerGo ? 'goes' : 'holds'}`
        : call
          ? `${UMPIRE_TITLES[call.umpire]} · ${call.label}`
          : firstSign ?? (t < 0 ? 'Animated setup' : 'Rust replay')
    const boardTime = Math.min(t, play.duration)
    const readout = pitchReadout(play, boardTime, info)
    // Full games have the pitch in the score box. Plays without a box
    // still need their speed, and exit measurements belong in Playback.
    byId('play-detail').textContent = (inning ? readout.exitText : readout.text) ||
      (play.pitch?.call === 'Pickoff' || play.speed == null ? 'Pickoff' : '')
    updateBoards(boardTime)
    replayTag.hidden = !isReplay({
      again, reel, live, t, seen, end: play.duration, index: list.selectedIndex, newest: goingIn === play ? list.selectedIndex : data.plays.length - 1,
    })
    const cheering = reaction(play, t, info, signals)
    sound.update(!firstBase.blind && running && !card.visible && rate <= 2, cheering, attendance(data), elapsed, rate, dt)
    highlightCue()
    byId('close-play').disabled = !!fetching || lastClose() == null
    if (live && !live.takenBack && list.selectedIndex === data.plays.length - 1) {
      seen = Math.max(seen, t)
      // Someone moved on to the pitch itself: it is too late to manage it.
      if (live.early && managerMoment(play, seen) !== 'before') manager.resume()
    }
    // The end of the game: from now on its highlights are no secret, and the launcher keeps them.
    if (inning && !ended && picks.length && list.selectedIndex === data.plays.length - 1 && playShown()) {
      ended = true
      highlights.keep()
    }
    if (skipAsked) startSkip()
    if (live?.timeCalled) openManager()
    manager.follow(list.selectedIndex, t >= play.duration && list.selectedIndex === data.plays.length - 1)
    drawSkip()
    ratings.follow(play, fielderOn ? fielderPick.value : null)
    tracking.follow(data.plays, list.selectedIndex, play, t)
    render(play, t, camera(), info, running, dt, uniforms, weather, zoneOn && !card.visible, {
      plays: data.plays, previous: data.plays[list.selectedIndex - 1], boardFrame, reaction: cheering,
      night: lighting.value === 'night', spinCloseup: rate === 1 / 16,
      elapsed: skyStarts[list.selectedIndex],
      sideChange, deck, orbit, tracking: trackedPitch(), inspect: firstBase.options(),
    })
    if (running) schedule()
  }
  list.onchange = select
  toggle.onclick = () => {
    if (!running) manager.resume()
    if (atEnd() && !card.visible) {
      if (reel) showHighlight(0)
      else if (inning && !data.saved) jump(0)
      else seek(startTime)
    }
    run(!running)
  }
  function setSpeed(to) {
    rate = Number(to)
    showSpeed(speed, rate)
  }
  function changeSpeed(to) {
    // The time that has passed was at the old speed.
    const dt = advance(performance.now())
    syncSound(dt)
    setSpeed(to)
    syncSound()
    schedule()
  }
  speed.onchange = () => changeSpeed(speed.value)
  time.onpointerdown = () => run(false)
  // The slider rounds its value, so its right end can fall just short of the end of the play.
  time.oninput = () => seek(time.valueAsNumber > maxTime - 1e-6 ? maxTime : time.valueAsNumber)
  // Another camera, chosen by hand, stays on the moment on screen.
  const leaveAngle = () => {
    firstBase.ordinaryCamera()
    again = null
    drawAgain()
  }
  view.onchange = () => {
    leaveAngle()
    setFielder(false)
  }
  fielderToggle.onclick = () => {
    leaveAngle()
    setFielder(!fielderOn)
  }
  fielderPick.onchange = schedule
  orbitControls(document.querySelector('canvas'), () => fielderOn, (change) => {
    orbit = change ? orbitBy(orbit, change) : START_ORBIT
    schedule()
  })
  zoneToggle.onclick = () => setZone(!zoneOn)
  window.addEventListener('resize', () => {
    const next = isSheet()
    if (next !== sheet) {
      sheet = next
      showTools(!sheet && keepOpen)
    }
    schedule()
  })
  // Keep one renderer, one frame loop and one set of controls for both
  // recordings. The exhibition always comes back to its paused frame.
  async function watch(recording, codes, kits, names, game = null) {
    const check = await validateReplay(recording)
    if (!check.ok) {
      showError('This league recording cannot be played.', check.errors, { canDismiss: true })
      return false
    }
    hideAlert()
    if (visiting) leaveVisit()
    pausedExhibition = { index: list.selectedIndex, t, camera: view.value, speed: speed.value }
    loadGame(recording, codes, kits, names, check.warnings, game)
    // A game that goes on after a stop shows the pitch he left it at.
    if (game) list.selectedIndex = data.plays.length - 1
    view.value = 'broadcast'
    select()
    if (game?.released) elapsed = t = seen = play.duration
    return true
  }
  function backToExhibition() {
    if (!pausedExhibition) return
    loadOwn(exhibition, exhibitionWarnings)
    list.selectedIndex = pausedExhibition.index
    view.value = pausedExhibition.camera
    setSpeed(pausedExhibition.speed)
    select()
    seek(pausedExhibition.t)
    pausedExhibition = null
  }
  onPickedRecording = (recording, warnings) => {
    run(false)
    pausedExhibition = null
    loadOwn(recording, warnings)
    select()
  }
  window.addEventListener('keydown', (event) => {
    if (document.querySelector('dialog[open]')) return
    if (card.visible && event.key === 'Enter') {
      endCard(true)
      event.preventDefault()
      return
    }
    // Enter skips the change of sides, of pitchers or of hitters, unless it is pressing a focused button.
    const pressing = event.target.closest?.('button, select, input, a, textarea')
    if (sideChange && !data.saved && t > play.duration && event.key === 'Enter' && !pressing) {
      goOn(list.selectedIndex)
      run(true)
      event.preventDefault()
      return
    }
    // Ctrl+Left / Ctrl+Right step to the previous / next play (#367; Alt+Left is the browser's Back).
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (event.ctrlKey && step && !event.altKey && !event.metaKey && !event.shiftKey) {
      if (event.target.tagName === 'TEXTAREA') return
      const index = list.selectedIndex + step
      if (index >= 0 && index < list.options.length && !data.saved) jump(index)
      event.preventDefault()
      return
    }
    if (closePlayShows(event) && event.target.tagName !== 'SELECT') {
      if (!event.repeat) {
        if (again) endAgain()
        else showAgain()
      }
      event.preventDefault()
      return
    }
    // Space plays and pauses even when a button or the camera list has focus (#432).
    if (spaceToggles(event)) {
      if (!event.repeat) toggle.click()
      event.preventDefault()
      return
    }
    // A speed key works on a focused list too: there it would only jump to an entry with that number.
    const to = speedForKey(event, rate)
    if (to != null) {
      if (to !== rate) {
        changeSpeed(to)
        settings.syncSpeed(rate)
      }
      event.preventDefault()
      return
    }
    if (event.target.tagName !== 'SELECT' && closeupToggles(event)) {
      if (!event.repeat) {
        dismissTools()
        fielderToggle.click()
      }
      event.preventDefault()
      return
    }
    if (zoneToggles(event)) {
      if (!event.repeat) setZone(!zoneOn)
      event.preventDefault()
      return
    }
    if (inning && event.target.tagName !== 'SELECT' && trackingToggles(event)) {
      if (!event.repeat) {
        dismissTools()
        tracking.toggle()
      }
      event.preventDefault()
      return
    }
    if (event.target.tagName !== 'SELECT' && ratings.available && ratingsToggles(event)) {
      if (!event.repeat) byId('ratings-toggle').click()
      event.preventDefault()
      return
    }
    if (!byId('highlights').hidden && event.target.tagName !== 'SELECT' && highlightsOpen(event)) {
      if (!event.repeat) byId('highlights').click()
      event.preventDefault()
      return
    }
    if (!byId('stats').hidden && event.target.tagName !== 'SELECT' && statsOpens(event)) {
      if (!event.repeat) byId('stats').click()
      event.preventDefault()
      return
    }
    if (event.target.tagName !== 'SELECT' && settingsOpens(event)) {
      if (!event.repeat) byId('settings').click()
      event.preventDefault()
      return
    }
    if (event.altKey || event.metaKey || event.ctrlKey || event.target.tagName === 'SELECT') return
    if (live && event.code === 'KeyT') {
      if (!event.repeat) manager.toggle()
      event.preventDefault()
      return
    }
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      seek(t + (event.key === 'ArrowLeft' ? -1 : 1) * (event.shiftKey ? 0.1 : 1 / 60))
    } else return
    event.preventDefault()
  })
  // A focused button clicks itself when Space comes back up. Stop that, as Space has already played or paused.
  window.addEventListener('keyup', (event) => {
    if (document.querySelector('dialog[open]')) return
    if (spaceToggles(event)) event.preventDefault()
  })
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) run(false)
  })
  const settings = connectViewerSettings({
    dialog: byId('settings-dialog'),
    button: byId('settings'),
    store: createSettingsStore(),
    sound,
    muteButton: byId('mute'),
    volumeSlider: byId('volume'),
    speedSelect: speed,
    setSpeed,
    changeSpeed,
    pause: hold,
    resume: () => run(true),
    onStartGame: startGame,
    teamNote: startGame ? 'Pick two clubs and start a full exhibition game at the home team’s ballpark.'
      : 'Team choices are saved here. Open the game from the Three.js launcher to start a new exhibition with custom teams.',
  })
  loadOwn(exhibition, exhibitionWarnings)
  select()
  // Go to a moment named by a play report (#play=12&t=1.250&view=game).
  // With `label`, only when that play in this game has the same name.
  function goTo(link, label) {
    if (!link || link.play >= data.plays.length) return false
    if (label && list.options[link.play]?.textContent !== label) return false
    run(false)
    list.selectedIndex = link.play
    select()
    const targetView = link.camera && resolveView(link.camera)
    const angle = CLOSE_VIEW.exec(targetView ?? '')
    if (angle) startAgain(link.play, Number(angle[1]))
    const closeup = !!targetView && FIELDER_VIEW.test(targetView)
    if (targetView) setFielder(closeup)
    if (closeup) fielderPick.value = targetView
    else if (targetView && [...view.options].some((o) => o.value === targetView && !o.disabled))
      view.value = targetView
    if (link.t != null) seek(link.t)
    return true
  }
  // A JPEG of the current view, drawn now so the picture is complete.
  function snapshot(maxWidth = 1600) {
    const canvas = document.querySelector('canvas')
    updateBoards(Math.min(t, play.duration))
    render(play, t, camera(), info, false, 0, uniforms, weather, zoneOn && !card.visible, {
      plays: data.plays, previous: data.plays[list.selectedIndex - 1], boardFrame, reaction: reaction(play, t, info, signals),
      night: lighting.value === 'night', spinCloseup: rate === 1 / 16,
      elapsed: skyStarts[list.selectedIndex],
      sideChange, deck, orbit, tracking: trackedPitch(), inspect: firstBase.options(),
    })
    const scale = Math.min(1, maxWidth / canvas.width)
    const copy = document.createElement('canvas')
    copy.width = Math.round(canvas.width * scale)
    copy.height = Math.round(canvas.height * scale)
    copy.getContext('2d').drawImage(canvas, 0, 0, copy.width, copy.height)
    return copy.toDataURL('image/jpeg', 0.85)
  }
  goTo(parseFlagLink(location.hash))
  if (startGame) discoverExhibitionTeams().then(clubs => { if (clubs) settings.setTeams(clubs) })
  const leagueBusy = leagueMenu(() => run(false), watch, backToExhibition, (clubs) => settings.setTeams(clubs), gameId)
  const reportPending = flagMenu(
    // An earlier game is not the one that the launcher would save with the report.
    () => {
      if (visiting) return null
      const isLeagueGame = Boolean(gameCodes && (data.practice || data.day != null))
      return {
        play: list.selectedIndex,
        label: list.selectedOptions[0]?.textContent || '',
        t,
        camera: camera(),
        speed: speed.value,
        league: isLeagueGame
          ? { teams: gameCodes.join(' @ '), ...(data.practice ? { practice: true } : { day: data.day }) }
          : undefined,
        ...(gameCodes ? playRecording(data, list.selectedIndex, gameCodes, gameNames)
          : { fallback: playRecording(data, list.selectedIndex, [], gameNames) }),
      }
    },
    () => run(false),
    snapshot,
    session ?? undefined,
  )
  reportsMenu({
    game: () => ({ seed: String(data.seed), away: data.away, home: data.home,
      league: Boolean(gameCodes && (data.practice || data.day != null)) || !!visiting }),
    goTo,
    snapshot,
    pause: () => run(false),
  })
  // Drawing the first frame can block the launcher replies on a slow graphics card.
  return () => {
    hideAlert()
    pending = false
    schedule()
  }
}

function boot(initial = null) {
  openWindow(() => start(initial)).then(draw => draw?.()).catch((error) => {
    showError(error.message || 'Could not load replay.', error.details ?? [], { canDismiss: false })
  })
}

onRetryLoad = () => boot()
onPickedRecording = (recording, warnings) => boot({ ok: true, data: recording, warnings })
boot()
