# Three.js work list

**GitHub Issues is the source of truth for open tasks** ([`threejs` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Athreejs) · [milestones](https://github.com/npatricksmith-oss/3d-baseball/milestones) · [play reports](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Aplay-report)).

**Last updated:** 2026-12-20

Three.js is the game's client for now. The owner paused Unreal on December 18. Use the [older plan](PLAN.md#12-presentation-unreal-engine-5) for the look we want. Work on the browser version here, leaving `client/` alone.

This file is a slim index linking each task to its GitHub issue. Simulation and league tasks are the [`sim` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Asim) and the [`league` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Aleague).

`[~]` partly done (remaining work is on the issue) · `[ ]` not started

[Owner's review](#owners-review-2026-12-19-do-these-first) · [Viewer](#viewer-and-replay) · [Cameras](#cameras-and-ball-visibility) · [Players](#player-models-uniforms-and-movement) · [At the plate](#pitching-catching-and-batting) · [Runners](#running-slides-and-tags) · [Fielding](#fielding-and-throwing) · [Crew](#umpires-coaches-and-benches) · [Parks](#fields-parks-and-crowds) · [Scores](#hud-and-scoreboards) · [Launcher](#launcher-and-settings) · [Managing](#managing-a-game-and-the-league) · [Sound](#sound) · [Checks](#watching-and-checking-the-game) · [Later](#later-after-the-presentation-work) · [Game dependencies](#what-the-view-needs-from-the-game)

## Owner's review, 2026-12-19 (do these first)

The owner watched a whole game (seed 1) in the browser on December 19. All five are high priority. Each is a separate job.

- [ ] [#202](https://github.com/npatricksmith-oss/3d-baseball/issues/202) Owner review 1: Comment on a play so an agent can inspect and fix it later (`owner-first`, `threejs`)
- [~] [#203](https://github.com/npatricksmith-oss/3d-baseball/issues/203) Owner review 2: Feet push the ground (eliminate gliding/sliding legs) (`owner-first`, `threejs`)
- [~] [#204](https://github.com/npatricksmith-oss/3d-baseball/issues/204) Owner review 3: Momentum (driving starts, leaning strides, braking steps) (`owner-first`, `threejs`)
- [ ] [#205](https://github.com/npatricksmith-oss/3d-baseball/issues/205) Owner review 4: Show the ball's spin (seams/rotation) and readable bounces (`owner-first`, `threejs`)
- [ ] [#206](https://github.com/npatricksmith-oss/3d-baseball/issues/206) Owner review 5: Improve flat shading and textures on players and field (`owner-first`, `threejs`)

## Recently done in Three.js

- [x] [#71](https://github.com/npatricksmith-oss/3d-baseball/pull/71) follows the pitch through the swing, pickup, throw and relay. You can stop at each handoff.
- [x] [#72](https://github.com/npatricksmith-oss/3d-baseball/pull/72) plays either half or both halves of an inning, with a score display and jumps by pitch or batter.
- [x] [#73](https://github.com/npatricksmith-oss/3d-baseball/pull/73) starts a reel, inning or whole game from the laptop menu. Save it with a note, reopen it as saved or play the seed again with today's game.
- [x] [#77](https://github.com/npatricksmith-oss/3d-baseball/pull/77) brought in players with individual faces, builds and moving joints. Game view follows high flies and throws to a bag. You can stop on a tag, including in a rundown.

See [how to watch](threejs/README.md) and [how to launch and save](docs/threejs-launcher.md).

## Viewer and replay

- [ ] [#207](https://github.com/npatricksmith-oss/3d-baseball/issues/207) C3. Offer post-game highlights. Choose the key plays and keep the actual recordings on… (`priority-C`, `threejs`)
- [~] [#208](https://github.com/npatricksmith-oss/3d-baseball/issues/208) You can choose a pitch in an exported game (`threejs`)
- [ ] [#209](https://github.com/npatricksmith-oss/3d-baseball/issues/209) Check that the play numbers and checksums match and the recording is intact, supported and… (`threejs`)
- [ ] [#210](https://github.com/npatricksmith-oss/3d-baseball/issues/210) Save just the play on screen with a comment, even during the walk back or in a league game (`threejs`)
- [~] [#211](https://github.com/npatricksmith-oss/3d-baseball/issues/211) Pause, rewind, slow motion, frame steps and replay work (`threejs`)
- [~] [#212](https://github.com/npatricksmith-oss/3d-baseball/issues/212) Whole games play from a recording (`threejs`)
- [ ] [#213](https://github.com/npatricksmith-oss/3d-baseball/issues/213) Decide how to run live games on the laptop (`threejs`)
- [ ] [#214](https://github.com/npatricksmith-oss/3d-baseball/issues/214) Check the four original recordings from 10701 (`threejs`)
- [ ] [#215](https://github.com/npatricksmith-oss/3d-baseball/issues/215) On those plays compare positions with the game's readings just before and after each key… (`threejs`)

## Cameras and ball visibility

- [~] [#216](https://github.com/npatricksmith-oss/3d-baseball/issues/216) Broadcast and Game view already follow the play (`threejs`)
- [ ] [#217](https://github.com/npatricksmith-oss/3d-baseball/issues/217) On 7855/44, hold both outfielders and the rolling ball in view, then ease in on the center… (`threejs`)
- [~] [#218](https://github.com/npatricksmith-oss/3d-baseball/issues/218) High flies and catches have tracking views (`threejs`)
- [ ] [#219](https://github.com/npatricksmith-oss/3d-baseball/issues/219) Follow a home run to its landing, linger two to three seconds past the wall, then show the… (`threejs`)
- [~] [#220](https://github.com/npatricksmith-oss/3d-baseball/issues/220) The ball is already 7.4 cm across (`threejs`)
- [~] [#221](https://github.com/npatricksmith-oss/3d-baseball/issues/221) The infield and close views work (`threejs`)

## Player models, uniforms and movement

- [~] [#222](https://github.com/npatricksmith-oss/3d-baseball/issues/222) A. Faces, skin tones and builds vary. Use each player's actual roster height, build… (`priority-A`, `threejs`)
- [~] [#223](https://github.com/npatricksmith-oss/3d-baseball/issues/223) B1. League games use each club’s home or road colours and each player’s number. Add club… (`league`, `priority-B`, `threejs`)
- [ ] [#224](https://github.com/npatricksmith-oss/3d-baseball/issues/224) Keep each player's own look and throwing hand through substitutions, walk-offs, a change… (`threejs`)
- [ ] [#225](https://github.com/npatricksmith-oss/3d-baseball/issues/225) The current MakeHuman model has 53 moving bones (`threejs`)
- [~] [#226](https://github.com/npatricksmith-oss/3d-baseball/issues/226) Hands already follow the bat and ball (`threejs`)
- [~] [#227](https://github.com/npatricksmith-oss/3d-baseball/issues/227) Walking, running and turning follow the recorded path (`threejs`)
- [~] [#228](https://github.com/npatricksmith-oss/3d-baseball/issues/228) The legs have frame-by-frame checks (`threejs`)

## Pitching, catching and batting

- [~] [#229](https://github.com/npatricksmith-oss/3d-baseball/issues/229) A7. Rocker, high set and stretch deliveries are in. Check the foot against the rubber and… (`priority-A`, `threejs`)
- [~] [#230](https://github.com/npatricksmith-oss/3d-baseball/issues/230) A. Watch left- and right-handed pitchers in motion. The hips lead and the back shoe rises.… (`priority-A`, `threejs`)
- [~] [#231](https://github.com/npatricksmith-oss/3d-baseball/issues/231) A. The batters have distinct stances and swings. Watch a lineup against the Griffin and… (`priority-A`, `threejs`)
- [~] [#232](https://github.com/npatricksmith-oss/3d-baseball/issues/232) There are three delivery styles (`threejs`)
- [~] [#233](https://github.com/npatricksmith-oss/3d-baseball/issues/233) The catcher shows a target and receives pitches (`threejs`)
- [ ] [#234](https://github.com/npatricksmith-oss/3d-baseball/issues/234) On a routine pitch let the catcher rise and throw back while the pitcher steps back, the… (`threejs`)
- [ ] [#235](https://github.com/npatricksmith-oss/3d-baseball/issues/235) Bring the next hitter from the on-deck circle with the bat in hand (`threejs`)
- [ ] [#236](https://github.com/npatricksmith-oss/3d-baseball/issues/236) The bat currently disappears (`threejs`)
- [ ] [#237](https://github.com/npatricksmith-oss/3d-baseball/issues/237) Give a checked swing, bunt and recovery their own poses (`threejs`)
- [~] [#238](https://github.com/npatricksmith-oss/3d-baseball/issues/238) On a hit batter the ball disappears at his body (`threejs`)

## Running, slides and tags

- [~] [#239](https://github.com/npatricksmith-oss/3d-baseball/issues/239) A6. Close forces at second now show a feet-first slide, the clearing step and recovery.… (`priority-A`, `threejs`)
- [ ] [#240](https://github.com/npatricksmith-oss/3d-baseball/issues/240) A6. On a close return dive back headfirst, touch with the hand at the recorded instant or… (`priority-A`, `threejs`)
- [~] [#241](https://github.com/npatricksmith-oss/3d-baseball/issues/241) A8. Runners shuffle sideways. Check that leads wait for the pitcher to set, vary by runner… (`priority-A`, `threejs`)
- [ ] [#242](https://github.com/npatricksmith-oss/3d-baseball/issues/242) A8. Show the first baseman holding a threat on the bag, ready to take a pickoff, and the… (`priority-A`, `threejs`)
- [~] [#243](https://github.com/npatricksmith-oss/3d-baseball/issues/243) A9. Steals already show the catcher's exchange, throw and tag. Check the jump, slide, safe… (`priority-A`, `threejs`)
- [~] [#244](https://github.com/npatricksmith-oss/3d-baseball/issues/244) Tags and rundown reaches are visible (`threejs`)
- [ ] [#245](https://github.com/npatricksmith-oss/3d-baseball/issues/245) Show a ready crouch while waiting, then stop partway on a fly, watch the fielder and go… (`threejs`)
- [~] [#246](https://github.com/npatricksmith-oss/3d-baseball/issues/246) Runners can round or run through first (`threejs`)
- [~] [#247](https://github.com/npatricksmith-oss/3d-baseball/issues/247) Braking is visible (`threejs`)
- [~] [#248](https://github.com/npatricksmith-oss/3d-baseball/issues/248) First steps follow the foul ruling (`threejs`)

## Fielding and throwing

- [~] [#249](https://github.com/npatricksmith-oss/3d-baseball/issues/249) A5. Fielders dive and rise. Vary the direction and landing, show a knockdown or miss and… (`priority-A`, `threejs`)
- [~] [#250](https://github.com/npatricksmith-oss/3d-baseball/issues/250) A. Fielders step into throws. Show a plant when there is time and a hurried feed when… (`priority-A`, `threejs`)
- [~] [#251](https://github.com/npatricksmith-oss/3d-baseball/issues/251) A. On the throw home, show the outfielder coming through the catch or stopping and… (`priority-A`, `threejs`)
- [ ] [#252](https://github.com/npatricksmith-oss/3d-baseball/issues/252) D. Watch deep throws that bounce, go wide or pull the receiver off the bag. Show him move… (`threejs`)
- [ ] [#253](https://github.com/npatricksmith-oss/3d-baseball/issues/253) At a fair or foul wall, show the outfielder pulling up, colliding if too fast, feeling for… (`threejs`)
- [~] [#254](https://github.com/npatricksmith-oss/3d-baseball/issues/254) Catches follow the recorded height (`threejs`)
- [ ] [#255](https://github.com/npatricksmith-oss/3d-baseball/issues/255) Show fielders slowing as they converge (5593/52), the man called off peeling away to back… (`threejs`)
- [~] [#256](https://github.com/npatricksmith-oss/3d-baseball/issues/256) Low feeds already turn the palm up (`threejs`)
- [~] [#257](https://github.com/npatricksmith-oss/3d-baseball/issues/257) First basemen stretch (`threejs`)
- [ ] [#258](https://github.com/npatricksmith-oss/3d-baseball/issues/258) On a quick comebacker show the pitcher taking several steps toward first and tossing… (`threejs`)
- [ ] [#259](https://github.com/npatricksmith-oss/3d-baseball/issues/259) Step through 51001/112 at contact (`threejs`)

## Umpires, coaches and benches

- [ ] [#260](https://github.com/npatricksmith-oss/3d-baseball/issues/260) Put four umpires in position (`threejs`)
- [ ] [#261](https://github.com/npatricksmith-oss/3d-baseball/issues/261) Add time, infield fly, home run, strike three and a caught foul tip followed by the out… (`threejs`)
- [~] [#262](https://github.com/npatricksmith-oss/3d-baseball/issues/262) The third-base coach signals stop or go and the viewer shows the runner’s choice even on a… (`threejs`)
- [ ] [#263](https://github.com/npatricksmith-oss/3d-baseball/issues/263) Show reserves and managers in the dugouts (`threejs`)

## Fields, parks and crowds

- [ ] [#264](https://github.com/npatricksmith-oss/3d-baseball/issues/264) A11. Show rain on the field when recorded and move flags with the actual wind. Keep the… (`priority-A`, `priority-C`, `threejs`)
- [~] [#265](https://github.com/npatricksmith-oss/3d-baseball/issues/265) C1. The stands have a still crowd. Vary attendance, have people stand and react to the… (`priority-C`, `threejs`)
- [~] [#266](https://github.com/npatricksmith-oss/3d-baseball/issues/266) The field uses recorded dimensions (`league`, `priority-C`, `threejs`)
- [~] [#267](https://github.com/npatricksmith-oss/3d-baseball/issues/267) Grass, chalk and dirt are in (`priority-C`, `threejs`)
- [ ] [#268](https://github.com/npatricksmith-oss/3d-baseball/issues/268) Finish the backstop, nets, dugouts, bullpens and dark backdrop behind center (`priority-C`, `threejs`)
- [ ] [#269](https://github.com/npatricksmith-oss/3d-baseball/issues/269) Add aisle and front railings, close gaps by the poles, finish the roof and press box, and… (`priority-C`, `threejs`)
- [~] [#270](https://github.com/npatricksmith-oss/3d-baseball/issues/270) Daylight and shadows work (`priority-C`, `threejs`)
- [~] [#271](https://github.com/npatricksmith-oss/3d-baseball/issues/271) There is a tree line (`priority-C`, `threejs`)
- [ ] [#272](https://github.com/npatricksmith-oss/3d-baseball/issues/272) Show the right skyline automatically for each of the 30 home clubs (`priority-C`, `threejs`)

## HUD and scoreboards

- [ ] [#273](https://github.com/npatricksmith-oss/3d-baseball/issues/273) A11. Below the score show temperature, wind as seen from home, rain and high elevation.… (`priority-A`, `threejs`)
- [ ] [#274](https://github.com/npatricksmith-oss/3d-baseball/issues/274) B4. Open player and team statistics without leaving the game. Show the box during play and… (`priority-B`, `threejs`)
- [~] [#275](https://github.com/npatricksmith-oss/3d-baseball/issues/275) B5. A play caption exists. Say who did what on a fielder's choice, a runner passing… (`priority-B`, `threejs`)
- [~] [#276](https://github.com/npatricksmith-oss/3d-baseball/issues/276) The score, count, bases and matchup are in (`threejs`)
- [~] [#277](https://github.com/npatricksmith-oss/3d-baseball/issues/277) The corner display changes after a pitch (`threejs`)
- [~] [#278](https://github.com/npatricksmith-oss/3d-baseball/issues/278) Occupied bases show as text (`threejs`)
- [~] [#279](https://github.com/npatricksmith-oss/3d-baseball/issues/279) Speed is visible. Wait until the plate or contact for speed and pitch type, then show exit… (`threejs`)
- [ ] [#280](https://github.com/npatricksmith-oss/3d-baseball/issues/280) Add a switchable strike zone from the pitcher's side, sized to the hitter (`threejs`)
- [ ] [#281](https://github.com/npatricksmith-oss/3d-baseball/issues/281) Show a line score between halves with extra innings, runs, hits, errors and an X for an… (`threejs`)
- [ ] [#282](https://github.com/npatricksmith-oss/3d-baseball/issues/282) Offer a Statcast-style view of pitch movement, spin axes, where pitches look alike before… (`threejs`)
- [ ] [#283](https://github.com/npatricksmith-oss/3d-baseball/issues/283) Explain key plays in plain words using what players thought at the time (`threejs`)

## Launcher and settings

- [ ] [#284](https://github.com/npatricksmith-oss/3d-baseball/issues/284) B3. Add a game settings screen with team selection. Include playback speed, the break… (`priority-B`, `threejs`)
- [~] [#285](https://github.com/npatricksmith-oss/3d-baseball/issues/285) The laptop launcher opens exhibitions and saved games (`threejs`)
- [ ] [#286](https://github.com/npatricksmith-oss/3d-baseball/issues/286) Test Baseball by Inches and Living Diamond Baseball apart from the cover pictures (`threejs`)
- [ ] [#287](https://github.com/npatricksmith-oss/3d-baseball/issues/287) Choose the logo, title screen, menu and possible tagline (`threejs`)

## Managing a game and the league

- [x] **In-game league menu.** A [new launcher game](docs/threejs-launcher.md#league-menu) opens the Hub, standings, schedule, My club, lineups and stats, and returns to the same paused replay. *Owner, 2026-12-18.*
- [~] [#288](https://github.com/npatricksmith-oss/3d-baseball/issues/288) B1. In a new launcher game, create or resume a league, change My club with confirmation… (`league`, `priority-B`, `threejs`)
- [ ] [#289](https://github.com/npatricksmith-oss/3d-baseball/issues/289) B2. Set lineups against lefties and righties, starters, rotation, alignment, bench and… (`league`, `priority-B`, `threejs`)
- [ ] [#290](https://github.com/npatricksmith-oss/3d-baseball/issues/290) B4. Browse sortable batting, pitching, fielding, club and advanced tables, leaders and… (`league`, `priority-B`, `threejs`)
- [ ] [#291](https://github.com/npatricksmith-oss/3d-baseball/issues/291) Show scouting ranges, measured skills and development on player cards (`league`, `threejs`)
- [ ] [#292](https://github.com/npatricksmith-oss/3d-baseball/issues/292) Show contracts, cap room and the general manager’s style (`league`, `threejs`)
- [ ] [#293](https://github.com/npatricksmith-oss/3d-baseball/issues/293) Filter news by club, division or league (`league`, `threejs`)
- [ ] [#294](https://github.com/npatricksmith-oss/3d-baseball/issues/294) Start with one legal decision between pitches (`league`, `threejs`)
- [ ] [#295](https://github.com/npatricksmith-oss/3d-baseball/issues/295) As the game supports them, add pitching and hitting instructions, shifts, steals, coach… (`league`, `threejs`)
- [ ] [#296](https://github.com/npatricksmith-oss/3d-baseball/issues/296) Choose every pitch, balls in play and big moments, or skip to the next half, a chosen… (`league`, `threejs`)

## Sound

- [ ] [#297](https://github.com/npatricksmith-oss/3d-baseball/issues/297) Use the recorded bat and glove kit where available (`threejs`)
- [ ] [#298](https://github.com/npatricksmith-oss/3d-baseball/issues/298) Add a missed swing's whoosh, a backstop hit, broken bat, warning-track bounce and… (`threejs`)
- [ ] [#299](https://github.com/npatricksmith-oss/3d-baseball/issues/299) Add optional umpire calls and fielders calling each other off (`threejs`)
- [ ] [#300](https://github.com/npatricksmith-oss/3d-baseball/issues/300) Give the park a steady crowd sound that swells for big moments and follows the play.… (`threejs`)
- [ ] [#301](https://github.com/npatricksmith-oss/3d-baseball/issues/301) Listen on the laptop (`threejs`)

## Watching and checking the game

- [ ] [#302](https://github.com/npatricksmith-oss/3d-baseball/issues/302) Rewrite tests that pick a play by seed, play number or player name so they find plays by… (`threejs`)
- [ ] [#303](https://github.com/npatricksmith-oss/3d-baseball/issues/303) Capture repeatable pictures and short moving clips from the same moments at 720p and 1080p (`threejs`)
- [~] [#304](https://github.com/npatricksmith-oss/3d-baseball/issues/304) Distant players already use a simpler model (`priority-C`, `threejs`)
- [ ] [#305](https://github.com/npatricksmith-oss/3d-baseball/issues/305) Watch a game at normal speed with the owner (`threejs`)

## Later, after the presentation work

- [ ] [#306](https://github.com/npatricksmith-oss/3d-baseball/issues/306) When those game options exist, show catchers framing pitches for human umpires, changing… (`later`, `threejs`)
- [ ] [#307](https://github.com/npatricksmith-oss/3d-baseball/issues/307) For a future online game between two people, play the same recorded pitches from the host… (`later`, `threejs`)

## What the view needs from the game

These are [`sim` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Asim). The browser follows the recorded play, even when a saved example exposes a game problem.

- A4 and throwing notes A–D ([#179](https://github.com/npatricksmith-oss/3d-baseball/issues/179), [#183](https://github.com/npatricksmith-oss/3d-baseball/issues/183)) — Throw choices, individual arms, time to set, across-body penalties and deep-throw accuracy.
- A5–A9 ([#180](https://github.com/npatricksmith-oss/3d-baseball/issues/180), [#181](https://github.com/npatricksmith-oss/3d-baseball/issues/181)) — Dive and slide timing, pivot avoidance, delivery length, leads, pickoffs and steal jumps.
- A17 and B5 ([#182](https://github.com/npatricksmith-oss/3d-baseball/issues/182), [#187](https://github.com/npatricksmith-oss/3d-baseball/issues/187)) — Error rulings, putouts, assists and a check of fielder's choice before displaying the totals.
- B1, B2 and C2 ([#184](https://github.com/npatricksmith-oss/3d-baseball/issues/184), [#185](https://github.com/npatricksmith-oss/3d-baseball/issues/185), [#188](https://github.com/npatricksmith-oss/3d-baseball/issues/188)) — Roster measurements, name and country pools, orders by pitcher hand, development and aging.
- Runners ([#122](https://github.com/npatricksmith-oss/3d-baseball/issues/122) to [#138](https://github.com/npatricksmith-oss/3d-baseball/issues/138)) — Fly reads, retouches, braking, rounding first, extra bases, rundown advances and the coach's send on 7855/83.
- Fielding ([#139](https://github.com/npatricksmith-oss/3d-baseball/issues/139) to [#152](https://github.com/npatricksmith-oss/3d-baseball/issues/152)) — Follow a loose ball, pick a route and catch height, judge walls and dives, and decide who chases and who covers.
- Throws ([#153](https://github.com/npatricksmith-oss/3d-baseball/issues/153) to [#165](https://github.com/npatricksmith-oss/3d-baseball/issues/165)) — Cut calls, relay assignments, tags, transfer times, double-play choices and throws behind runners.
- Saved decisions ([#121](https://github.com/npatricksmith-oss/3d-baseball/issues/121), [#152](https://github.com/npatricksmith-oss/3d-baseball/issues/152)) — Check doubling off a runner (3647/26 and 68), feeding the pitcher (47638/0), tagging or throwing to second (5593/56) and throwing to third (7855/44).
- [December 17 reports](observations.md#added-2026-12-17) — Cancel steals on a hit batter (219, first inning, pitch index 16) and allow time after a tag before throwing (32/13 and 30/7).
- [ ] [#308](https://github.com/npatricksmith-oss/3d-baseball/issues/308) Sim bug: Fielders arrive at full run on grounders and stand still to throw (`owner-first`, `sim`)
- [ ] [#309](https://github.com/npatricksmith-oss/3d-baseball/issues/309) Sim bug: Recorded path can jump a standing runner sideways/back to jog speed (`owner-first`, `sim`)
- Review findings ([#170](https://github.com/npatricksmith-oss/3d-baseball/issues/170) to [#174](https://github.com/npatricksmith-oss/3d-baseball/issues/174)) — Give the view actual calls, captions, base touches and dead-ball boundaries.
- Owner rulings ([#175](https://github.com/npatricksmith-oss/3d-baseball/issues/175) to [#178](https://github.com/npatricksmith-oss/3d-baseball/issues/178)) — Match mound, dirt and warning track to the field and account for wall awareness. Sound also needs ground and wall contacts.
- [Older items](docs/simulation-backlog.md) — Evasion and deflections, catcher blocks, foul tips, bunts, balks, interference, appeals and umpire signals.
- M6 ([#196](https://github.com/npatricksmith-oss/3d-baseball/issues/196) to [#199](https://github.com/npatricksmith-oss/3d-baseball/issues/199)) — Supply legal choices, elapsed time, warm-ups, fatigue, substitutions, what each player saw and why a play made the highlights.
- M7 and league build ([#200](https://github.com/npatricksmith-oss/3d-baseball/issues/200), [#117](https://github.com/npatricksmith-oss/3d-baseball/issues/117), [league work](docs/league-tasks.md)) — Supply club parks and weather, scouting reports, league saves and transactions, player histories and complete relief and fielding lines.
