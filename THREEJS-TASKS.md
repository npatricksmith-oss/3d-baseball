# Three.js work list

**Last updated:** 2026-12-19

Three.js is the game's client for now. The owner paused Unreal on December 18. Use the [older plan](PLAN.md#12-presentation-unreal-engine-5) for the look we want. This decision replaces its choice of engine (D6). Work on the browser version here, leaving `client/` alone.

`[x]` done · `[~]` partly done (the note says what is left) · `[ ]` not started

The letters are the owner's priorities within each topic. Items without a letter follow. A number like **7855/44** means game seed 7855, play 44 in [observations.md](observations.md). Use the actual recording when available. Playing the seed again today can give a different play.

The boxes here describe **Three.js**. A check on an old play means “look for this in the browser,” even if the earlier client already passed it. The game decides what happens. [TASKS.md](TASKS.md) keeps the work on those decisions and the league.

[Owner's review](#owners-review-2026-12-19-do-these-first) · [Viewer](#viewer-and-replay) · [Cameras](#cameras-and-ball-visibility) · [Players](#player-models-uniforms-and-movement) · [At the plate](#pitching-catching-and-batting) · [Runners](#running-slides-and-tags) · [Fielding](#fielding-and-throwing) · [Crew](#umpires-coaches-and-benches) · [Parks](#fields-parks-and-crowds) · [Scores](#hud-and-scoreboards) · [Launcher](#launcher-and-settings) · [Managing](#managing-a-game-and-the-league) · [Sound](#sound) · [Checks](#watching-and-checking-the-game) · [Later](#later-after-the-presentation-work) · [Game dependencies](#what-the-view-needs-from-the-game)

## Owner's review, 2026-12-19 (do these first)

The owner watched a whole game (seed 1) in the browser on December 19. All five are high priority. Each is a separate job.

- [ ] **1. Comment on a play, so an agent can fix it later.** While watching, let me attach a comment to the play on screen. Keep the comment with the recording of that play, the moment on the clock and the camera I was using, so it still plays the same after the game code changes. Give agents one command that lists the open comments and replays each play at that moment, with pictures from the same camera, so they see what I saw before they change anything. Today the launcher can only save a whole game with one note. *Owner, 2026-12-19. See “Save just the play on screen with a comment” under [Viewer and replay](#viewer-and-replay), [threejs-launcher.md](docs/threejs-launcher.md) Saving and reopening.*
- [~] **2. Feet push the ground.** Players look as if they slide over the field: the legs go up and down while the body glides. A runner’s legs have to push him along. Each foot stays planted while the body moves over and past it, the leg drives out behind him, and he leans into the push. The same goes for a throw: the fielder pushes off the back foot and braces on the front one. The swing already looks decent. Study real baseball and MLB The Show footage first and record what you used in [MOTION-REFERENCES.md](threejs/MOTION-REFERENCES.md). *Owner, 2026-12-19. First pass in [#93](https://github.com/npatricksmith-oss/3d-baseball/pull/93): a longer push-off with the heel up, no shoe dragged through a lead or a scoop, and a shift of weight from the back leg to the front on a set throw. On December 20 the owner said the legs still do not extend far enough behind and the players look stiff. Second pass in [#99](https://github.com/npatricksmith-oss/3d-baseball/pull/99), modelled on the hitters in his list of clips: the foot stays down until the leg is nearly straight behind the runner, the heel kicks up toward the seat, the arms swing from hip to chin, and the chest turns and dips with each stride. Waiting for the owner to watch it.*
  - [ ] Left after #93: a fielder getting up from a dive still sweeps a foot one to two metres along the ground (seed 1, plays 33 and 86).
  - [ ] Left after #93: a fielder who throws from the foot of the fence has part of his body inside the wall (seed 1, plays 38 and 86). The pose code does not know where the fence is.
  - [ ] Left after #93: an outfielder slowing to a stop still slides one shoe about 7 cm (seed 1, play 27, left fielder).
  - [ ] Left after #93: a pitcher's leg is still drawn up to 12% too long after he lets the ball go (seed 1, play 102), and a first baseman's up to 16% as he stretches for a throw (seed 1, play 9). Runners' and batters' legs are now held to their own length; these two motions are not.
  - [ ] Left after #93: a runner leading off first takes very wide shuffle steps, with his feet up to 1.3 m apart (seed 1, play 7 before the pitch). His legs no longer grow to do it, but a real lead uses shorter, quicker shuffles.
- [~] **3. Momentum.** Players gain speed, hold it and lose it. The recorded game already speeds runners and fielders up over about three seconds and brakes fielders smoothly. Make the body show it: a low driving start, a forward-leaning stride at full speed and braking steps into a stop. One thing is missing in the game itself: a runner who stops at a base goes from a sprint to standing in a tenth of a second (see [TASKS.md](TASKS.md#owners-review-2026-12-19)). *Owner, 2026-12-19. First pass in [#93](https://github.com/npatricksmith-oss/3d-baseball/pull/93): a player gaining speed lands each foot under his hips and pushes longer, and one slowing down lands ahead of them, by an amount that follows the recording. The dead stop at a base and the two game items below still show as recorded. On December 20 the owner said the change from hitting to running is still off. [#99](https://github.com/npatricksmith-oss/3d-baseball/pull/99): the hitter's back foot crosses over toward first while the front foot stays down and pushes, and his chest tips toward first steadily, without standing up first. The owner then said he gets into his crouch before he starts to move and his knees chop up and down, and ruled that the bat's finish goes with the hitter. [#101](https://github.com/npatricksmith-oss/3d-baseball/pull/101): he bends and his hips sink with the ground he has covered, his first steps stay low, and in the recording the bat travels with him from the moment he leaves the box.*
  - [x] A pitch the hitter takes left his front foot in the air and his body in a crouch, and ball four played a swing's finish and a hard start out of the box, then a run at 6 m/s (owner's recording, December 20). A take now ends in his stance with both feet down, and a hitter given first base stands up and jogs there at an easy pace that builds from standing. *[motion notes](threejs/MOTION-REFERENCES.md#a-pitch-he-takes-and-first-base-on-balls)*
  - [ ] Left after #99: hitters carry the bat a step or two in the bottom hand and drop it behind them. The viewer's bat disappears when the swing ends (see the bat-drop item under [At the plate](#pitching-catching-and-batting)).
  - [x] The recording started the hitter's body toward first 0.2 s after contact and left the bat finishing in place over the plate for another 0.14 s. The owner ruled on December 20 that the bat's finish goes with the hitter. Done in the game's recording in #101: the bat moves as far as he has, 12 to 19 cm by the end of the swing.
- [ ] **4. Show the ball’s spin and bounces.** The game already works out spin: it bends pitches, carries or sinks fly balls, comes off the bat with the contact, and changes how the ball hops, skids and rolls on grass and dirt. The recorded path follows all of that. The picture hides it, because the ball is a plain white sphere and the browser recording leaves the spin out. Add the spin to the recording (`three_replay`), draw the seams and turn the ball at its real rate and axis. Make bounces read: dust on dirt, a visible skid before the roll, a truer hop off the wall. Then watch a curveball, a backspun fly, a topspin grounder and a bad hop to check that the picture and the path agree. *Owner, 2026-12-19; [physics-spec.md](docs/physics-spec.md) §§4, 8 and 9.*
- [ ] **5. Players and field look flat.** Give the players real shading: cloth that shows folds and weave, skin and leather that catch the light, and a shadow that holds up in the wide views. Give the ground texture: grass blades and mowing grain, raked dirt with cleat marks, chalk with an edge, a padded wall. Check it at normal speed in Broadcast and Game view, where the figures are small and the viewer lowers its quality to keep up. That is what the owner sees, not the paused close-up. *Owner, 2026-12-19; [Fields, parks and crowds](#fields-parks-and-crowds), [player-visuals.md](docs/player-visuals.md), [park-visuals.md](docs/park-visuals.md) §§6–7.*

## Recently done in Three.js

- [x] [#71](https://github.com/npatricksmith-oss/3d-baseball/pull/71) follows the pitch through the swing, pickup, throw and relay. You can stop at each handoff.
- [x] [#72](https://github.com/npatricksmith-oss/3d-baseball/pull/72) plays either half or both halves of an inning, with a score display and jumps by pitch or batter.
- [x] [#73](https://github.com/npatricksmith-oss/3d-baseball/pull/73) starts a reel, inning or whole game from the laptop menu. Save it with a note, reopen it as saved or play the seed again with today's game.
- [x] [#77](https://github.com/npatricksmith-oss/3d-baseball/pull/77) brought in players with individual faces, builds and moving joints. Game view follows high flies and throws to a bag. You can stop on a tag, including in a rundown.

See [how to watch](threejs/README.md) and [how to launch and save](docs/threejs-launcher.md).

## Viewer and replay

- [ ] **C3.** Offer post-game highlights. Choose the key plays and keep the actual recordings on disk so the game can show them again. Settle which to keep and for how long. *TASKS.md C3 and M6 explanations, PLAN.md D9.*
- [~] You can choose a pitch in an exported game. Add a picker for individual saved plays, including the older paired `.toml` and `.timeline` files. Load their own park, teams, board, notes and motion. Clear the last play's players, view and score when switching. *[threejs-spec.md](docs/threejs-spec.md) steps 1–3 and Input.*
- [ ] Check that the play numbers and checksums match and the recording is intact, supported and playable. Explain a missing or broken file and let me pick again. Warn when an older save needs substitute names or scenery. *threejs-spec.md Input, [data-formats.md](docs/data-formats.md) §5.1.*
- [ ] Save just the play on screen with a comment, even during the walk back or in a league game. Keep the game version, matchup, day, players and substitutions. Reopen it without the league file. *PLAN.md D9, data-formats.md §5.1, [hud.md](docs/hud.md) Saved-play viewer.*
- [~] Pause, rewind, slow motion, frame steps and replay work. Add a visible restart from any point and the 1–5 speed keys up to 10× with quarter-speed adjustments. Keep the same picture and calls at each time. *threejs-spec.md Playback design, hud.md step 2.*
- [~] Whole games play from a recording. Let the browser ask the game for one live pitch at a time. Keep recent pitches for instant replay. Returning to live play or retrying a request must never play the next pitch twice. Compare a full game's order and final box with the same game run without graphics. *threejs-spec.md step 4 and Decisions before live play, PLAN.md §2.*
- [ ] Decide how to run live games on the laptop. Try the proposed local game service first. If offline browser play matters, compare startup, memory and results with running the same game inside the browser. *threejs-spec.md Decisions before live play.*
- [ ] Check the four original recordings from **10701**. On **24**, watch Hall from center field, cut high behind home at contact and follow the single to right. Show “Hall: Single to right” and the visitors’ first hit, still 0–0. On **15**, see the glove and second out in left. On **27**, see the stretch, 2–0 count and lead off first. On **40**, award first on the hit batter without a hit or field camera cut. *threejs-spec.md First demo and How we will check it.*
- [ ] On those plays compare positions with the game's readings just before and after each key moment, including after a rewind. Aim for agreement within 1 cm and exact players, calls and scores. Compare matching stills and a short clip with existing reference footage. *threejs-spec.md steps 1–2 and How we will check it.*

## Cameras and ball visibility

- [~] Broadcast and Game view already follow the play. On a hit to the outfield with runners on, switch quickly to their action. Open the view just enough for the throw and lead runner, including after changing cameras. *observations.md Dec 16, 67906/23, PLAN.md §12.*
- [ ] On **7855/44**, hold both outfielders and the rolling ball in view, then ease in on the center fielder. Check the return throw separately from the decision to throw to third. *observations.md 7855/44 A and B.*
- [~] High flies and catches have tracking views. Check the cut at contact, smooth zoom in and quick pull back on deep throws. Keep the plate and runners in the wide shot and move back for a ball past the catcher. *observations.md Dec 5, 7855/42, [camera review](docs/reviews/2026-12-05-sonnet-camera-review.md) P2 behind the plate.*
- [ ] Follow a home run to its landing, linger two to three seconds past the wall, then show the trot. Check a current flight alongside **29344/9**, whose old recording stops at the wall. Check the wall deflection on **25424/106** too. *TASKS.md Owner's items first, observations.md Dec 5.*
- [~] The ball is already 7.4 cm across. Keep it visible against white shirts and grass, check the soft shadow on low hits, and turn the trail off throughout Broadcast. Elsewhere leave a short fading trail on hits and throws only. *TASKS.md Owner backlog, observations.md Dec 16, [player-visuals.md](docs/player-visuals.md) §10 The ball.*
- [~] The infield and close views work. Add a straight overhead view for checking routes and a replay that picks the best angles for close plays. Make the lead off third easy to see on **58186/78**. *threejs-spec.md steps 1 and 3, PLAN.md §12 Cameras, observations.md 58186/78.*

## Player models, uniforms and movement

- [~] **A.** Faces, skin tones and builds vary. Use each player's actual roster height, build, number and identity in place of stand-ins. Show country on the player card. Settle how appearance should vary across the league's backgrounds. *observations.md General, TASKS.md B1 and Looks, player-visuals.md Q18.*
- [~] **B1.** League games use each club’s home or road colours and each player’s number. Add club lettering, cuts and gear. Keep them readable on left-handers and in old recordings. *TASKS.md B1, player-visuals.md League uniforms.*
- [ ] Keep each player's own look and throwing hand through substitutions, walk-offs, a change of sides and saved replays. Show the outgoing pitcher and his replacement separately. Never put the same man on the bench and field at once. *player-visuals.md League uniforms and lineup smoke test 1.*
- [ ] The current MakeHuman model has 53 moving bones. Check permission to distribute the BASE 05 pitcher and whether its skeleton works in the browser’s 3D model format (glTF). Compare the grip, seams and distant view, and check for a pause on the first pitch. Treat it as a comparison until reviewed. *threejs-spec.md Look and movement, [current model](threejs/ASSETS.md), player-visuals.md lineup smoke test, [pitcher look check](docs/reviews/2026-12-14-pr7-look-check.md) items 2–6.*
- [~] Hands already follow the bat and ball. Check finger and thumb wrap, wrists, glove pockets and the handoff on both throwing sides. Check the first baseman's mitt, catcher's cage and pads, helmet, batting gloves and lead shin guard from close up. *player-visuals.md Hands on the bat, §§4, 7 and lineup checks 2–5.*
- [~] Walking, running and turning follow the recorded path. Match each step to speed and direction through starts, stops and recoveries. Keep planted cleats down and turn heads toward the play. Fit any later filmed or authored moves to the recorded release, contact and catch. *PLAN.md §12 M8 characters, TASKS.md Looks, player-visuals.md §§8–11.*
- [~] The legs have frame-by-frame checks. Extend them to shoulders, elbows, hands and trunk, especially the top arm twisting too far late in the swing. Look for stretched arms, joints bending too far and hands passing through clothing. *threejs/README.md Reproduce the checks, player-visuals.md §10 joint limits.*

## Pitching, catching and batting

- [~] **A7.** Rocker, high set and stretch deliveries are in. Check the foot against the rubber and a quicker stretch with runners already aboard, even on an inning-ending pitch (**67906/31**). Match the game's delivery times when available. *observations.md Pitching, TASKS.md A7, player-visuals.md §8.*
- [~] **A.** Watch left- and right-handed pitchers in motion. The hips lead and the back shoe rises. Compare stride length, front foot passing the back leg, late knee bend, arm swing and back-foot landing with the four videos. Check the ball clears the rear thigh and the forearm clears the body. *observations.md Dec 1, TASKS.md Delivery, player-visuals.md §§8, 10, [pitcher check](docs/reviews/2026-12-14-pr7-look-check.md) item 7.*
- [~] **A.** The batters have distinct stances and swings. Watch a lineup against the Griffin and Betts clips. Check the load, stride width, hips turning before the shoulders, firm front leg, eyes down through contact and finish on a miss. Keep the elbows bent until the bat comes through. Keep takes and swings alike until the decision. *observations.md Hitting Nov 30, TASKS.md Swing motion, PLAN.md D22–23, [swing-handoff.md](docs/swing-handoff.md) §3.*
- [~] There are three delivery styles. Give individual pitchers their own timing and motion while still meeting the recorded release. *observations.md The pitching motion Dec 1, threejs/README.md Three deliveries.*
- [~] The catcher shows a target and receives pitches. Add signs and the pitcher's response, show blocks in the dirt, a dropped third strike, a caught foul tip and the mask coming off for a pop-up. *TASKS.md Looks and §7, player-visuals.md §8 and lineup check 4.*
- [ ] On a routine pitch let the catcher rise and throw back while the pitcher steps back, the batter resets and the runner finishes his shuffle. Return naturally to the crouch without a pause or cut. *TASKS.md Looks, player-visuals.md §10 Between pitches, 67906/25 and 7855/9.*
- [ ] Bring the next hitter from the on-deck circle with the bat in hand. Let him settle his feet and grip without sweeping through his thigh or the catcher. Walk back slowly with the bat after a strikeout. *TASKS.md Owner's items first and Looks, [stretch review](docs/reviews/2026-12-06-codex-stretch-review.md) P3, observations.md Dec 16.*
- [ ] The bat currently disappears. Show the fingers letting go and the bat landing by the box after a hit or toward the dugout on a walk. Handle a hit batter, uncaught third strike, bad finish pose and cleanup before the next batter. *TASKS.md bat drop, [bat-drop review](docs/reviews/2026-12-11-sonnet-bat-drop-review.md) items 1–4, 7855/6 and 58.*
- [ ] Give a checked swing, bunt and recovery their own poses. Check that the bat stops with the body and the feet finish naturally, especially on **7/169**. *TASKS.md Swing motion and Looks, player-visuals.md §9.*
- [~] On a hit batter the ball disappears at his body. Show him flinch, turn away and react where he was struck. Show the ball glance off or drop as recorded. *observations.md Dec 16 hit by pitch, TASKS.md §7 evasion.*

## Running, slides and tags

- [~] **A6.** Close forces at second now show a feet-first slide, the clearing step and recovery. Extend to other close plays at second, third and home. Vary the lead leg, add headfirst slides and reaches around a tag, then get up. Use **7855/113** to review the close out. *TASKS.md A6 and §1, player-visuals.md §11.*
- [ ] **A6.** On a close return dive back headfirst, touch with the hand at the recorded instant or stop short if tagged. Keep the covering fielder clear of the runner as he gets up. *observations.md General Q39, player-visuals.md §11 Not fixed.*
- [~] **A8.** Runners shuffle sideways. Check that leads wait for the pitcher to set, vary by runner and grow once he goes home. Keep third in foul ground without a premature break. Compare hits and takes on **58186/78** and **7855/91–92**. *observations.md General and saved plays, TASKS.md A8.*
- [ ] **A8.** Show the first baseman holding a threat on the bag, ready to take a pickoff, and the pitcher's look, step-off or throw when recorded. *observations.md Dec 16 holding runners, TASKS.md A8.*
- [~] **A9.** Steals already show the catcher's exchange, throw and tag. Check the jump, slide, safe or out call and return to the next pitch together. A hit batter kills the play even on strike three. *TASKS.md A9, observations.md Dec 17 seed 219, threejs/README.md Watch an inning.*
- [~] Tags and rundown reaches are visible. Check glove contact on non-forces, the sweep at home, repeated changes of direction and the next throw. Follow trailing runners when the game sends them. *observations.md Rules, Running, 51001/90 and Dec 17, TASKS.md §1 Q11, PLAN.md D26.*
- [ ] Show a ready crouch while waiting, then stop partway on a fly, watch the fielder and go back to tag or break if it drops. *observations.md 3647/65, 67 and 68, TASKS.md §1.*
- [~] Runners can round or run through first. Check **3647/156** even on an out, and the turn beyond first when the throw goes to a cutoff or another base. Follow a return, a misplay or a late drop without snapping back. *observations.md Running, TASKS.md §1 batter-runner's turn.*
- [~] Braking is visible. Check the foot stays on second or third on an easy stop (**51001/112**) and the runner slows beyond home (**7855/44**). Let everyone finish moving after the third out (**7855/198**). *TASKS.md §1, player-visuals.md §11, observations.md saved plays.*
- [~] First steps follow the foul ruling. On an obvious foul grounder, keep the batter and runners from racing on. On a foul pop, show runners returning to tag up. On **7855/3** let the ball continue for three seconds as everyone slows and the umpire keeps his arms up. *observations.md Dec 16 and 7855/3.*

## Fielding and throwing

- [~] **A5.** Fielders dive and rise. Vary the direction and landing, show a knockdown or miss and the effort to reach the loose ball and get up before throwing. Check the near miss on **51001/71**. *observations.md Fielding, TASKS.md A5, player-visuals.md §11.*
- [~] **A.** Fielders step into throws. Show a plant when there is time and a hurried feed when there isn't. Check **3647/56, 107, 142 and 32** against **98 and 99**. Keep the knee steady and chest moving over the front leg on **67906/31**. *observations.md Fielding and throwing A, TASKS.md §2 and Delivery.*
- [~] **A.** On the throw home, show the outfielder coming through the catch or stopping and turning, then a balanced crow hop. Check the rear knee stays springy. Show a ready relay man, the low throw through the cutoff, the catcher's call and any redirect. *observations.md Fielding Q32–33, [baseball-throw.md](docs/baseball-throw.md), player-visuals.md §10.*
- [ ] **D.** Watch deep throws that bounce, go wide or pull the receiver off the bag. Show him move to the ball. Measuring how often throws miss stays with the game. *observations.md Fielding and throwing D, TASKS.md throwing notes.*
- [ ] At a fair or foul wall, show the outfielder pulling up, colliding if too fast, feeling for it with his free hand or jumping when needed. *observations.md 58186/9, TASKS.md §2.*
- [~] Catches follow the recorded height. On **58186/83** turn on the feet without spinning or circling. Take an easy fly near the chest when recorded, rise on the toes for a little extra reach and jump only when necessary. *TASKS.md §2, player-visuals.md §10, observations.md both 83 notes.*
- [ ] Show fielders slowing as they converge (**5593/52**), the man called off peeling away to back up (**3647/147**) and the infielder following through when the ball gets by (**58186/86**). *observations.md saved plays, TASKS.md §§2–3.*
- [~] Low feeds already turn the palm up. Check a quick scoop and flip on the run against the high feed on **58186/89** and low one on **58186/28**. Watch the front knee and heel just after release. *TASKS.md D24, player-visuals.md §10 Still wrong.*
- [~] First basemen stretch. Check a planted foot through the catch, a step toward the thrower afterward and a smooth glove exchange on **67906/31**. Match the actual catch point and check footwork and pivots at the other bags too. *TASKS.md Looks, player-visuals.md §10, stretch review P3.*
- [ ] On a quick comebacker show the pitcher taking several steps toward first and tossing underhand as the receiver arrives. On a grounder to first show the feed to the covering pitcher or the first baseman waving him off. *observations.md Dec 16, 47638/0, 3647/19 and 159, TASKS.md Looks.*
- [ ] Step through **51001/112** at contact. Check fielders and runners react to what they can see, with no early break or camera cut that gives away the hit. *TASKS.md §3 Do fielders or runners start moving before contact?*

## Umpires, coaches and benches

- [ ] Put four umpires in position. Have them move with the play, turn to the call and signal strike, foul, fair near the line, out and safe. Match the voice and result card, including the instant the runner is safe at home on **7855/83**. *TASKS.md Crew polish, player-visuals.md §12, observations.md 51001/89 and 146.*
- [ ] Add time, infield fly, home run, strike three and a caught foul tip followed by the out when appropriate. Use the game's actual rulings. **7855/86** was a plain miss. *TASKS.md Crew polish and §7, observations.md 7855/86.*
- [~] The third-base coach signals stop or go and the viewer shows the runner’s choice even on a disagreement. See **7855/83** for a send. The first-base coach is still open. *observations.md 7855/83, TASKS.md §1 Q10, player-visuals.md §12.*
- [ ] Show reserves and managers in the dugouts. Have both benches follow and react to the play. Walk players and coaches through a change of sides without duplicating the leadoff hitter or catcher. *TASKS.md Crew polish, player-visuals.md §§10, 12.*

## Fields, parks and crowds

- [ ] **A11.** Show rain on the field when recorded and move flags with the actual wind. Keep the direction consistent with the weather display. *TASKS.md Looks, hud.md Weather, [park-visuals.md](docs/park-visuals.md) §10.*
- [~] **C1.** The stands have a still crowd. Vary attendance, have people stand and react to the play, and show movement on the concourse. Keep the action easy to see. *observations.md General, TASKS.md C1 and Looks, park-visuals.md §11.*
- [~] The field uses recorded dimensions. Draw each club's own park as available, including foul ground, fence heights, distance markers, colours, padding and the yellow home-run line. *TASKS.md M7, PLAN.md §§6.4 and 11, [league-tasks.md](docs/league-tasks.md) B1.*
- [~] Grass, chalk and dirt are in. Refine turf grain, the mound slope, grass cutouts and warning track. Check shoes and low balls against the surface while the game catches up. *TASKS.md Looks and Q13–14, park-visuals.md §§6–7.*
- [ ] Finish the backstop, nets, dugouts, bullpens and dark backdrop behind center. Match the dugout roof to where the game takes a ball out of play. *TASKS.md §5 deferred roof, park-visuals.md §8.*
- [ ] Add aisle and front railings, close gaps by the poles, finish the roof and press box, and give the light towers open steel frames. *TASKS.md Park polish, park-visuals.md §9.*
- [~] Daylight and shadows work. Sharpen distant shadows and light the field for night games. Check ball visibility from both ends. *TASKS.md Park polish, park-visuals.md Q5 and §7.*
- [~] There is a tree line. Add detail to trees, hills, park names and sponsor lettering. Keep the batter's backdrop clear. *TASKS.md Park polish, park-visuals.md §10.*
- [ ] Show the right skyline automatically for each of the 30 home clubs. Check landmarks from behind home and keep them clear of the scoreboard. *park-visuals.md City skylines, [city notes](docs/research/city-skylines/README.md).*

## HUD and scoreboards

- [ ] **A11.** Below the score show temperature, wind as seen from home, rain and high elevation. Leave the row off recordings without weather. *hud.md Weather, observations.md General weather.*
- [ ] **B4.** Open player and team statistics without leaving the game. Show the box during play and at the end with every batter, substitute and full pitching line. *TASKS.md B4 and Score displays, hud.md step 4.*
- [~] **B5.** A play caption exists. Say who did what on a fielder's choice, a runner passing another runner or an error, using the scorer's ruling. Show a close out and a home run with the hitter, distance and exit speed at the call. *TASKS.md B5, §§5 and 7, hud.md step 1.*
- [~] The score, count, bases and matchup are in. Add club colours, numbers, positions, pitch count at release, the batter's day and who's due up. Show saved comments and replay labels. Keep panels off the ball's path. *threejs-spec.md step 3, hud.md steps 1–2, data-formats.md §7.2.*
- [~] The corner display changes after a pitch. Add a live outfield scoreboard. On both, update outs as called and hits, runs and result only when known. Hide them again on rewind and never count a replay twice. *threejs-spec.md What the viewer knows, park-visuals.md §10.*
- [~] Occupied bases show as text. Add moving dots on a little diamond for leads, turns, returns, outs and scores. Follow the actual foul ruling, clear on the third out and check **7/156 and 183**. *hud.md step 1 Base map, TASKS.md §5.*
- [~] Speed is visible. Wait until the plate or contact for speed and pitch type, then show exit speed and launch angle on contact. *threejs-spec.md step 3, hud.md step 2.*
- [ ] Add a switchable strike zone from the pitcher's side, sized to the hitter. Number the pitches so far and ring the latest. Use blue for balls, red for strikes, gold for fouls, green for balls in play and grey for hit batters. *hud.md step 3.*
- [ ] Show a line score between halves with extra innings, runs, hits, errors and an X for an unplayed last home half. Allow five real seconds, pause or Enter to continue. *TASKS.md Score displays, hud.md step 4.*
- [ ] Offer a Statcast-style view of pitch movement, spin axes, where pitches look alike before separating, the swing path, fielder routes, speeds and distances. *PLAN.md §12 Overlays, data-formats.md §§5.7 and 9.*
- [ ] Explain key plays in plain words using what players thought at the time. For example, show how a first step in cost an outfielder the catch. Include why the throw went to third on **7855/44** when the evidence is available. *PLAN.md §10.3, TASKS.md M6 explanations, data-formats.md §§5.5–5.6.*

## Launcher and settings

- [ ] **B3.** Add a game settings screen with team selection. Include playback speed, the break between halves and sound controls. *observations.md General, TASKS.md B3, hud.md step 4, [sound.md](docs/sound.md) §2.*
- [~] The laptop launcher opens exhibitions and saved games. New games include the league Hub and My club. Add individual saved plays alongside them. Keep the update check, progress and errors easy to follow. *observations.md Dec 16 launcher, [threejs-launcher.md](docs/threejs-launcher.md) Daily use, threejs-spec.md step 3.*
- [ ] Test **Baseball by Inches** and **Living Diamond Baseball** apart from the cover pictures. Check recall, whether people expect to manage, small lettering and possible name conflicts before choosing. *TASKS.md Branding exploration, [research/branding.md](docs/research/branding.md) name test.*
- [ ] Choose the logo, title screen, menu and possible tagline. Try the flight arc and enamel sign with the ballpark behind the menu. *[branding.md](docs/branding.md) §§2–4.*

## Managing a game and the league

- [x] **In-game league menu.** A [new launcher game](docs/threejs-launcher.md#league-menu) opens the Hub, standings, schedule, My club, lineups and stats, and returns to the same paused replay. *Owner, 2026-12-18.*
- [~] **B1.** In a new launcher game, create or resume a league, change My club with confirmation, see divisions and recent scores, and play and save one day. Watch My club’s scheduled game, return to the Hub and reopen the latest day’s replay and box score. Still needed are copying, the full calendar, alerts, older boxes and advancing by week or season. *TASKS.md B1, B9 and M7, [league-spec.md](docs/league-spec.md) §11, [league screens](docs/media/league-screens/README.md).*
- [ ] **B2.** Set lineups against lefties and righties, starters, rotation, alignment, bench and bullpen roles. Manage the active roster, farm and call-ups. *TASKS.md B2 and M6, PLAN.md §10.1, league-tasks.md B4.*
- [ ] **B4.** Browse sortable batting, pitching, fielding, club and advanced tables, leaders and player cards. Include seasons, career, splits, game logs, streaks, retired ages and export. Add sprint speed, arm strength and pitch movement as supplied. *TASKS.md B4, [stats-engine-spec.md](docs/stats-engine-spec.md) §§7 and 11.*
- [ ] Show scouting ranges, measured skills and development on player cards. Let me filter, rank prospects, set draft priorities, change scouting difficulty and hand individual jobs to my assistant. Keep hidden ratings hidden. *TASKS.md League build, league-spec.md §§8 and 11, league-tasks.md B7 and B9.*
- [ ] Show contracts, cap room and the general manager’s style. Let me shop a player, ask what a deal would take, see an offer and reason, confirm trades, renew contracts and sign free agents myself. *league-spec.md §§7 and 11, league-tasks.md B5, B6 and B9.*
- [ ] Filter news by club, division or league. Show transactions, champions, awards, records and the Hall of Fame. *league-spec.md §11, league-tasks.md B8–9.*
- [ ] Start with one legal decision between pitches. Show when it takes effect, why it was refused and which orders still apply. Keep replay from sending the same instruction twice. *threejs-spec.md step 5, TASKS.md M6, data-formats.md §§6 and 7.2.*
- [ ] As the game supports them, add pitching and hitting instructions, shifts, steals, coach aggressiveness, pickoffs and mound visits. Show fatigue in broad terms, bullpen warm-ups and readiness, pitching changes, pinch hitters, pinch runners and double switches. *PLAN.md §10.1, data-formats.md §6.3.*
- [ ] Choose every pitch, balls in play and big moments, or skip to the next half, a chosen inning or the end. Let the computer manage while I skip. Return to the Hub after the game. *PLAN.md §§10.2 and 14 M6–7, data-formats.md §6.3.*

## Sound

- [ ] Use the recorded bat and glove kit where available. Let speed and contact decide the crack, dull hit, foul-tip tick or mitt pop. Make missing effects from the play, including grass and dirt bounces, wall thumps and slides. *observations.md Dec 9 Q123, sound.md §§1–1.1, PLAN.md §12.*
- [ ] Add a missed swing's whoosh, a backstop hit, broken bat, warning-track bounce and catcher's return. Use recorded ground and wall contacts for timing when supplied. *sound.md §4.*
- [ ] Add optional umpire calls and fielders calling each other off. Include pitch location, ball four, strike three, hit batter and safe, out and foul calls. Keep voice and crowd clips outside the public repo. Missing voices stay quiet. *observations.md Dec 9, sound.md §§2–3.*
- [ ] Give the park a steady crowd sound that swells for big moments and follows the play. *sound.md §4, PLAN.md §12.*
- [ ] Listen on the laptop. Match sound to picture, replay the same takes, silence pauses, jumps and speeds above 2×, and check mute and volume. *observations.md Dec 9, sound.md §2 and [sound review](docs/reviews/2026-12-09-sonnet-sound-review.md) P3-5.*

## Watching and checking the game

- [ ] Rewrite tests that pick a play by seed, play number or player name so they find plays by what happens in them (AGENTS.md rule 9). PR #80 fixed five such tests that broke after PR #74; runner-clearance.test.js still assumes game 2 has exactly one solo home run.
- [ ] Capture repeatable pictures and short moving clips from the same moments at 720p and 1080p. Compare both hands, the lineup, close plays and wide views. Check joints, lettering and gear across camera cuts. Take before and after shots from the fixed park views, including overhead. *PLAN.md §§3.4 and 16, player-visuals.md §4, park-visuals.md §4, threejs-spec.md How we will check it.*
- [~] Distant players already use a simpler model. Measure smoothness on the laptop at 1080p, aiming for 60 frames a second. Record the hardware, memory use and time per frame, then check again with crew, crowd and full stands. *threejs-spec.md How we will check it, TASKS.md Crew polish.*
- [ ] Watch a game at normal speed with the owner. Check the pitch and catch, swing, fielding, slides, dives, officials, dugouts and score panels. Review the proposed colours, names, attendance, motion and camera choices together. *TASKS.md Owner backlog and Owner's items first, PLAN.md §14 M4 and M8.*

## Later, after the presentation work

- [ ] When those game options exist, show catchers framing pitches for human umpires, changing mechanics over a career and the visible effects of injuries. *PLAN.md §14 Deferred past M8, D18.*
- [ ] For a future online game between two people, play the same recorded pitches from the host on both screens. *PLAN.md §14 Deferred past M8.*

## What the view needs from the game

These stay in [TASKS.md](TASKS.md). The browser follows the recorded play, even when a saved example exposes a game problem.

- [A4 and throwing notes A–D](TASKS.md#priority-a-not-done) — Throw choices, individual arms, time to set, across-body penalties and deep-throw accuracy.
- [A5–A9](TASKS.md#priority-a-not-done) — Dive and slide timing, pivot avoidance, delivery length, leads, pickoffs and steal jumps.
- [A17 and B5](TASKS.md#owner-backlog) — Error rulings, putouts, assists and a check of fielder's choice before displaying the totals.
- [B1, B2 and C2](TASKS.md#priority-b-and-c) — Roster measurements, name and country pools, orders by pitcher hand, development and aging.
- [Runners §1](TASKS.md#open-sim-work-in-order) — Fly reads, retouches, braking, rounding first, extra bases, rundown advances and the coach's send on 7855/83.
- [Fielding §2](TASKS.md#2-fielding) — Follow a loose ball, pick a route and catch height, judge walls and dives, and decide who chases and who covers.
- [Throws §3](TASKS.md#3-throws-and-judgment-owner-2026-11-15) — Cut calls, relay assignments, tags, transfer times, double-play choices and throws behind runners.
- [Saved decisions](TASKS.md#owners-items-first-2026-12-11) — Check doubling off a runner (3647/26 and 68), feeding the pitcher (47638/0), tagging or throwing to second (5593/56) and throwing to third (7855/44).
- [December 17 reports](TASKS.md#owners-items-first-2026-12-11) — Cancel steals on a hit batter (219, first inning, pitch index 16) and allow time after a tag before throwing (32/13 and 30/7).
- Found on 2026-12-19 while working on the owner's review, not yet in TASKS.md (it is at its size cap): **fielders reach a ground ball at a full run and are standing still when they throw** (0 m/s at release on 24 of 33 throws in seed 1). A real fielder slows into the ball and throws with what momentum he has left.
- Found the same day, not yet in TASKS.md: **a recorded path can jump a standing runner sideways or backward and straight to jogging speed.** A forced runner after a hit batter (seed 22, play 93) and the hitter's home run trot (seed 15, play 123; seed 17, play 146; seed 3, play 232) move up to 0.9 m off their spot in a tenth of a second. The viewer cannot show legs doing that. The worst found so far is on a triple (seed 24, play 267): between second and third the hitter is moved 2.1 m sideways in a tenth of a second, at 10.85 to 10.95 s.
- [Reviews §5](TASKS.md#5-review-findings-still-open) — Give the view actual calls, captions, base touches and dead-ball boundaries.
- [Owner rulings §6](TASKS.md#6-queued-by-owner-rulings) — Match mound, dirt and warning track to the field and account for wall awareness. Sound also needs ground and wall contacts.
- [Older items §7](TASKS.md#open-sim-work-in-order) — Evasion and deflections, catcher blocks, foul tips, bunts, balks, interference, appeals and umpire signals.
- [M6](TASKS.md#later-milestones) — Supply legal choices, elapsed time, warm-ups, fatigue, substitutions, what each player saw and why a play made the highlights.
- [M7 and league build](TASKS.md#league-build) — Supply club parks and weather, scouting reports, league saves and transactions, player histories and complete relief and fielding lines.
