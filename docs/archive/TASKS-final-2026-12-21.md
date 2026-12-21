# Task List

> **Archived 2026-12-21.** This was the project's top-level task list. It was removed because [GitHub Issues](https://github.com/npatricksmith-oss/3d-baseball/issues) holds every task in it. Kept so that older notes and their links still work. Do not update it.

**GitHub Issues is the source of truth for open tasks** ([browse all open issues](https://github.com/npatricksmith-oss/3d-baseball/issues) · [milestones](https://github.com/npatricksmith-oss/3d-baseball/milestones) · [WIP board #21](https://github.com/npatricksmith-oss/3d-baseball/issues/21)).

Unreal is paused (owner, 2026-12-18); Three.js is the game's client for now. Three.js work is tracked in [THREEJS-TASKS.md](../../THREEJS-TASKS.md).

**Last updated:** 2026-12-20

[Design](../../PLAN.md) · [Owner’s checklist](../../observations.md) · [Metrics](../metrics-ledger.md) · [Archived handoffs](TASKS-history-2026-11.md)

This file is a slim index linking each task to its GitHub issue. Manage status, discussion, and sub-items on GitHub, and close tasks with `Fixes #<N>` in your PR. Keep this file under 30 KB.

Status: `[ ]` not started · `[~]` partly done · `[?]` needs an owner decision

---

## Resume here (2026-12-19)

The [league menu](../../THREEJS-TASKS.md#managing-a-game-and-the-league) is the next major Three.js milestone. Keep Unreal paused. For the simulation, start with the [owner’s saved plays](#owners-items-first-2026-12-11), then revisit outfielder reads and [plate discipline](../calibration/2026-12-01-plate-discipline-remeasure.md).

See the [December 12 handoff](TASKS-history-2026-12.md) for the double-play measurements, pending motion reviews and branding shortlist.

---

## League build

- [~] [#117](https://github.com/npatricksmith-oss/3d-baseball/issues/117) League 2-season test findings: scoring, reliever usage, stats & rotation (`league`, `sim`)
- [~] [#118](https://github.com/npatricksmith-oss/3d-baseball/issues/118) Unreal (paused): B9 Unreal screens (Unreal — paused) (`sim`, `unreal-paused`)
- League inputs for the view include player height and build, name and country pools, scouting reports (Dec 16 in observations.md), saved games, transactions and player histories. See [league work](../league-tasks.md).

---

## Owner's review (2026-12-19)

The owner watched a whole game in the browser. His five items are at the top of [THREEJS-TASKS.md](../../THREEJS-TASKS.md#owners-review-2026-12-19-do-these-first). Two need the game itself:

- [ ] [#119](https://github.com/npatricksmith-oss/3d-baseball/issues/119) Owner review (sim): Runner stops dead at a base instead of braking or sliding (`owner-first`, `sim`)
- [ ] [#120](https://github.com/npatricksmith-oss/3d-baseball/issues/120) Owner review (sim): Write ball spin (spin_radps) to three_replay recording (`owner-first`, `sim`)

---

## Owner's items first (2026-12-11)

- [ ] [#121](https://github.com/npatricksmith-oss/3d-baseball/issues/121) Owner's saved plays (7855/44, 91, 92, 3, 198) and bat-drop follow-ups (`owner-first`, `sim`)
- See [the owner's reports](../../observations.md#added-2026-12-17) for the tag-to-throw timing problem. PR #67 fixed steals on a hit batter.
- Other throw decisions to check in observations.md include 3647/26 and 68, 47638/0 and 5593/56.
- Built 2026-12-06, not yet watched: wall catch (25424/106), ball shadow, the stretch, bat to the plate, home run camera. Left: thrower and runners time a force to the bag, not the stretch (0.06 s); nobody on deck; [wall-catch](../reviews/2026-12-06-codex-wall-catch-review.md) and [stretch](../reviews/2026-12-06-codex-stretch-review.md) review P3s. → THREEJS-TASKS.md

---

## Open sim work, in order

One `sim/crates/bb_game/src/live.rs` job at a time. Each job gets a ledger row and a review.

### 1. Runners (agent-models §6.3–§6.4; [decision-model note](../calibration/2026-11-15-runner-decision-model.md))

- [~] [#122](https://github.com/npatricksmith-oss/3d-baseball/issues/122) The runner's start (Q27; agent-models §6.1) (`sim`)
- [~] [#123](https://github.com/npatricksmith-oss/3d-baseball/issues/123) R2 grounders (runner-race note §9–10): exchange 0.93 s (Q117) (`sim`)
- [ ] [#124](https://github.com/npatricksmith-oss/3d-baseball/issues/124) Base relook (§6.4; ledger row 2026-11-23): his look at a throw 0.5 s in misplaces it along… (`sim`)
- [ ] [#125](https://github.com/npatricksmith-oss/3d-baseball/issues/125) Infield arms vs Statcast's top 5%/1% (note §9; measure their competitive share first) (`sim`)
- [ ] [#126](https://github.com/npatricksmith-oss/3d-baseball/issues/126) OF full effort on 58% of throws, MLB ≤20% (review P3-3) (`sim`)
- [ ] [#127](https://github.com/npatricksmith-oss/3d-baseball/issues/127) Q88 race (parked) (`sim`)
- [ ] [#128](https://github.com/npatricksmith-oss/3d-baseball/issues/128) Runner 7 m past second turns back on a throw and is tagged (note §7) (`sim`)
- [ ] [#129](https://github.com/npatricksmith-oss/3d-baseball/issues/129) The batter-runner's turn: none on a ball in the air (if it drops he has run through) (`sim`)
- [ ] [#130](https://github.com/npatricksmith-oss/3d-baseball/issues/130) The runner's read at third of a charging outfielder's throw home is ~0.2 s slow (note… (`sim`)
- [ ] [#131](https://github.com/npatricksmith-oss/3d-baseball/issues/131) Retouch belief pessimistic: 8/600 games thought lost won diving (note §6) (`sim`)
- [~] [#132](https://github.com/npatricksmith-oss/3d-baseball/issues/132) R2 (note §5): holds too often on balls to 1B/2B/P (`sim`)
- [~] [#133](https://github.com/npatricksmith-oss/3d-baseball/issues/133) The coach signals on discretionary decisions going home and the runner can wave him off… (`sim`)
- [~] [#134](https://github.com/npatricksmith-oss/3d-baseball/issues/134) Rundown (Q11) merged 880683f (note §5) (`sim`)
- [~] [#135](https://github.com/npatricksmith-oss/3d-baseball/issues/135) The client brakes a runner into an uncontested stop, carries a scorer through home and… (`sim`)
- [~] [#136](https://github.com/npatricksmith-oss/3d-baseball/issues/136) First home on a double: wrong mix of doubles, OF pickup 0.45 s early (Q122: OF thread… (`sim`)
- [ ] [#137](https://github.com/npatricksmith-oss/3d-baseball/issues/137) Pop-up spin flip (glove-muffs P3-1): 7 m short (`sim`)
- [ ] [#138](https://github.com/npatricksmith-oss/3d-baseball/issues/138) Owner's saved plays 65, 67, 68, 156 and "round first on a throw to the cutoff"… (`owner-first`, `sim`)
- Waiting for ratings: per-runner caution and speed; τ refit to Statcast 90-ft splits (top speed 8.2 m/s); the left/right home-to-first gap (0.17 s against 0.09 s).

### 2. Fielding

- [ ] [#139](https://github.com/npatricksmith-oss/3d-baseball/issues/139) Ground-ball hits. First-base stretch read cut late or missing touches from 328 to 182 in… (`sim`)
- [ ] [#140](https://github.com/npatricksmith-oss/3d-baseball/issues/140) Approach follow-ups (approach note §7; review): outfield pickup-to-release 1.05 → 1.12 s… (`sim`)
- [ ] [#141](https://github.com/npatricksmith-oss/3d-baseball/issues/141) Revisit the geometric routine-play gate using catch-probability bins (calibration-targets… (`sim`)
- [ ] [#142](https://github.com/npatricksmith-oss/3d-baseball/issues/142) Depth read follow-ups (note §7): the cue in the track's looks, the call's doubt, the… (`sim`)
- [ ] [#143](https://github.com/npatricksmith-oss/3d-baseball/issues/143) Bounce-track review, deferred (review) (`sim`)
- [ ] [#144](https://github.com/npatricksmith-oss/3d-baseball/issues/144) The misplay on a ball still in the air (Fable review P2-1) (`sim`)
- [ ] [#145](https://github.com/npatricksmith-oss/3d-baseball/issues/145) A fixture test for that rule's positive case (review P3-3): a hard grounder through the… (`sim`)
- [ ] [#146](https://github.com/npatricksmith-oss/3d-baseball/issues/146) Dives not taken on routine fly misses (OF_DIVE_MIN_P); recount first (`sim`)
- [ ] [#147](https://github.com/npatricksmith-oss/3d-baseball/issues/147) From the track-bias review: the shortstop's liner velocity is still overconfident… (`sim`)
- [ ] [#148](https://github.com/npatricksmith-oss/3d-baseball/issues/148) No lost-ball state (`sim`)
- [ ] [#149](https://github.com/npatricksmith-oss/3d-baseball/issues/149) Sim causes, plays 83, 89 (note): early under a fly he catches at the 2.4 m ceiling; first… (`sim`)
- [ ] [#150](https://github.com/npatricksmith-oss/3d-baseball/issues/150) Owner's seed-58186 play 9: an outfielder at the wall pulls up, hits it, feels for it with… (`owner-first`, `sim`)
- [ ] [#151](https://github.com/npatricksmith-oss/3d-baseball/issues/151) Owner's seed-5593 plays (observations.md): 52, fielders stop too quickly converging on a… (`owner-first`, `sim`)
- [ ] [#152](https://github.com/npatricksmith-oss/3d-baseball/issues/152) Owner's saved plays on throws and covering (observations.md): 56, 107, 142, 32 (set before… (`owner-first`, `sim`)

### 3. Throws and judgment (owner, 2026-11-15)

- [ ] [#153](https://github.com/npatricksmith-oss/3d-baseball/issues/153) Who goes out as relay man depends on the outfielder's arm (catch-throw re-review P3-2… (`sim`)
- [ ] [#154](https://github.com/npatricksmith-oss/3d-baseball/issues/154) A base receiver's catch-and-throw is unsourced (relay review P3-3): 0.7 × Transfer… (`sim`)
- [ ] [#155](https://github.com/npatricksmith-oss/3d-baseball/issues/155) The cut call after Q76 (Q32, §5.5): the cutoff man lets some no-play throws go through to… (`sim`)
- [ ] [#156](https://github.com/npatricksmith-oss/3d-baseball/issues/156) outfield_round_base has no tag at any base (home-tag review P3-5) (`sim`)
- [ ] [#157](https://github.com/npatricksmith-oss/3d-baseball/issues/157) Unreal (paused): D24 review leftovers (review P3-3): the flip's estimate assumes a 1.8 m… (`sim`, `unreal-paused`)
- [?] [#158](https://github.com/npatricksmith-oss/3d-baseball/issues/158) Infielder stops dead as the ball goes past his dive (play 86, note §5): proposal, dive… (`sim`)
- [ ] [#159](https://github.com/npatricksmith-oss/3d-baseball/issues/159) Double plays after work/dp-cover: what the review left (review; dp-cover note §4). (b)… (`sim`)
- [ ] [#160](https://github.com/npatricksmith-oss/3d-baseball/issues/160) Middle infielders with no job while a ground single is loose (note §3). (a) A ball in the… (`sim`)
- [ ] [#161](https://github.com/npatricksmith-oss/3d-baseball/issues/161) Double-cut leftovers (note §6–§7): the relay man flips between middle infielders up the… (`sim`)
- [ ] [#162](https://github.com/npatricksmith-oss/3d-baseball/issues/162) A single with a runner on third (relay hand-overs note §5): the runner from third scores… (`sim`)
- [ ] [#163](https://github.com/npatricksmith-oss/3d-baseball/issues/163) Relay leftovers (relay hand-overs note §5): two men on one bag >0.5 s on 3 plays from item… (`sim`)
- [ ] [#164](https://github.com/npatricksmith-oss/3d-baseball/issues/164) Do fielders or runners start moving before contact on screen? (`sim`)
- [ ] [#165](https://github.com/npatricksmith-oss/3d-baseball/issues/165) Infield judgment on the double play: when to go for two, by score, inning, outs, runner… (`sim`)

### 4. Batting and scoring

- Runs low. Official error rulings (A17), steals and wild pitches remain open.
- [ ] [#166](https://github.com/npatricksmith-oss/3d-baseball/issues/166) Foul share: the spray experiment (owner 2026-11-13; unparked, Q95 A: next, note §6, §9) (`sim`)
- [ ] [#167](https://github.com/npatricksmith-oss/3d-baseball/issues/167) The direction gap (known, unexplained; physics-spec §8.2.1, ledger §5): spray minus attack… (`sim`)
- [ ] [#168](https://github.com/npatricksmith-oss/3d-baseball/issues/168) Batters are 17 ms early on outside pitches and 2 ms on inside ones (perception) (`sim`)
- [ ] [#169](https://github.com/npatricksmith-oss/3d-baseball/issues/169) Not started: the tracking limit (run-environment diagnosis, rank 5) (`sim`)
- Waiting for batter ratings (owner's idea, 2026-11-15): swing timing as part of the sweet spot, and per-batter timing, extension, plane and stance (agent-models §3.6).
- **Driveline OpenBiomechanics data is not to be used** (licence excludes commercial use).

### 5. Review findings still open

- [~] [#170](https://github.com/npatricksmith-oss/3d-baseball/issues/170) Rewrite Rust sim tests that pick a play by seed, play number or player name so they find… (`sim`)
- [ ] [#171](https://github.com/npatricksmith-oss/3d-baseball/issues/171) Unreal (paused): A structured foul flag in BbPlayInfo (bb_ffi, sim side) to replace the… (`sim`, `unreal-paused`)
- [ ] [#172](https://github.com/npatricksmith-oss/3d-baseball/issues/172) Unreal (paused): -BbBaseMapCheck fails on main (seed 7, plays 156 and 183) (`sim`, `unreal-paused`)
- [ ] [#173](https://github.com/npatricksmith-oss/3d-baseball/issues/173) Codex live-play review, P2s: a caromed throw can stay live past dead territory; a dive… (`sim`)
- [ ] [#174](https://github.com/npatricksmith-oss/3d-baseball/issues/174) Infield review P3-2/3/6/7; spin-belief test near its limit (`sim`)
- Deferred in their Resolutions: tag geometry (the world tags 1 m short of the bag; a carry adds 0.25 s twice); the restored counterfactual in the 3/140 fixture; a runner oversliding a base (scorer P1-5 part 1); captions from the log; the client's dugout roof at 2.4 m against the sim's 4 ft (Unreal — paused); six older test gaps ([test-gaps review](../reviews/2026-11-14-codex-test-gaps-review.md)); the infield review's P3-4; three P3s of the [foul-at-the-bag review](../reviews/2026-11-16-agy-hydrogen-foul-at-bag-review.md). → THREEJS-TASKS.md

### 6. Queued by owner rulings

- [ ] [#175](https://github.com/npatricksmith-oss/3d-baseball/issues/175) Q13: the sim's ground gets the mound's height, with the fielding work (it changes… (`sim`)
- [ ] [#176](https://github.com/npatricksmith-oss/3d-baseball/issues/176) Q14: the sim's dirt takes the drawn layout (skin, infield grass, warning track) (`sim`)
- [ ] [#177](https://github.com/npatricksmith-oss/3d-baseball/issues/177) Q5 c, with fielder ratings: each fielder judges the wall from his own sense of where he… (`sim`)
- [ ] [#178](https://github.com/npatricksmith-oss/3d-baseball/issues/178) Pitcher glove reach: he and teammates still plan as if he can glove a ball he cannot… (`sim`)

### 7. Older open items (from 2026-10-31 to 11-12; spot-checked against the code 2026-11-23)

[Older simulation work](../simulation-backlog.md) lists the remaining rules, player models, research and calibration checks.

---

## Owner backlog

[observations.md](../../observations.md) is the list and its boxes are the status. Only detail that is not there is kept here. His priorities are A, B, C; `[W..]` are the old wishlist numbers.

**Not seen moving by the owner yet** (built and checked in stills only): the delivery and the catcher, the swing, catches and throws in the field, the slide and the dive, the umpires, coaches and benches, and the HUD's panels. His first watch is the check on how they flow. → THREEJS-TASKS.md

**His to overrule if he likes** (each is recorded in [park-visuals](../park-visuals.md), [player-visuals](../player-visuals.md) or [hud](../hud.md)): the clubs and park names, uniform cuts and colours, wall padding and seat colours, attendance, the delivery from the stretch on every pitch, the stride at every pitch, slides only with a play on the runner and always feet-first, the umpires' pale blue. Ball size (Nathan, 2026-12-15, replacing the earlier 11.7 cm `BallDrawnScale`): the ball is drawn at its real size, 7.4 cm across (`BallDiameterM` in `BbDirector.h`, no enlargement). To keep it readable it has a thin white motion trail while it is in play after contact and on throws (none on the pitch); do not add an on-screen size floor or an enlargement back without asking. → THREEJS-TASKS.md

### Priority A, not done

- [~] [#179](https://github.com/npatricksmith-oss/3d-baseball/issues/179) A4. Throw choices from the outs and the runners. Built with review fixes; more cases are… (`priority-A`, `sim`)
- [~] [#180](https://github.com/npatricksmith-oss/3d-baseball/issues/180) A5: Diversify dive directions beyond head-first straight at the ball (`priority-A`, `sim`)
- [~] [#181](https://github.com/npatricksmith-oss/3d-baseball/issues/181) A6: Close force slides done; slides into tags still open (`priority-A`, `sim`)
- [~] [#182](https://github.com/npatricksmith-oss/3d-baseball/issues/182) A17: Fielding errors — ordinary-effort evidence and attribution (`priority-A`, `sim`)
- [ ] [#183](https://github.com/npatricksmith-oss/3d-baseball/issues/183) Throwing notes A–D: plant, across-body penalty, outfield scatter (`priority-A`, `sim`)

**Agreed order for what is left** (owner, 2026-11-13): A17 errors; then A8 → A7 → A6 → A9 (leads and pickoffs, the stretch, slides, steals); then A11, wind first.

### Priority B and C

- [ ] [#184](https://github.com/npatricksmith-oss/3d-baseball/issues/184) B1: Leagues, divisions, teams with rosters and player measurements (`league`, `priority-B`, `sim`)
- [~] [#185](https://github.com/npatricksmith-oss/3d-baseball/issues/185) B2: Lineups by pitcher hand (edit lineups in Three.js) (`league`, `priority-B`, `sim`)
- [ ] [#284](https://github.com/npatricksmith-oss/3d-baseball/issues/284) B3. Add a game settings screen with team selection. Include playback speed, the break… (`priority-B`, `threejs`)
- [~] [#186](https://github.com/npatricksmith-oss/3d-baseball/issues/186) B4: Player and team statistics screen in the play flow (`league`, `priority-B`, `sim`)
- [ ] [#187](https://github.com/npatricksmith-oss/3d-baseball/issues/187) B5: Audit and fix fielder's choice classification (OBR 9.05) (`priority-B`, `sim`)
- [ ] [#188](https://github.com/npatricksmith-oss/3d-baseball/issues/188) C2: Player development and aging (see also C1 crowds & C3 highlights) (`league`, `priority-C`, `sim`)

### Looks, later

- [ ] [#189](https://github.com/npatricksmith-oss/3d-baseball/issues/189) Names that follow nationality; a tag shown being made; the first baseman's "I got it"… (`later`, `threejs`)
- [ ] [#190](https://github.com/npatricksmith-oss/3d-baseball/issues/190) Park polish: night lighting, per-team colours, moving flags, aisle/front railings… (`later`, `threejs`)
- [ ] [#191](https://github.com/npatricksmith-oss/3d-baseball/issues/191) Pitch/batting staging: pitcher’s target and signs, catcher’s return from the crouch, foot… (`later`, `threejs`)
- [ ] [#192](https://github.com/npatricksmith-oss/3d-baseball/issues/192) Remaining fielding and running visuals include matching jump and catch heights… (`later`, `threejs`)
- [ ] [#193](https://github.com/npatricksmith-oss/3d-baseball/issues/193) Crew polish: coach and bench transitions and reactions, umpire movement… (`later`, `threejs`)
- [ ] [#281](https://github.com/npatricksmith-oss/3d-baseball/issues/281) Show a line score between halves with extra innings, runs, hits, errors and an X for an… (`threejs`)
- [ ] [#194](https://github.com/npatricksmith-oss/3d-baseball/issues/194) Unreal (paused): Packaged client materials need cooking and validation (park-visuals §2).… (`sim`, `unreal-paused`)

---

## Later milestones

- [ ] [#195](https://github.com/npatricksmith-oss/3d-baseball/issues/195) M5 milestone: Deepen the field (see Simulation Depth items) (`sim`)
- [ ] [#196](https://github.com/npatricksmith-oss/3d-baseball/issues/196) M6 milestone: Live management (primary experience) (`sim`)
- [~] [#197](https://github.com/npatricksmith-oss/3d-baseball/issues/197) M6 sim side: command API, mound visits, warm-ups, double switches, saves/holds (`sim`)
- [ ] [#198](https://github.com/npatricksmith-oss/3d-baseball/issues/198) M6 policy and calibration: manager personalities, full tactic set, fatigue and bullpen use… (`sim`)
- [ ] [#199](https://github.com/npatricksmith-oss/3d-baseball/issues/199) M6 explanations and replay: implement belief snapshots and explanation facts, then settle… (`sim`)
- [ ] [#200](https://github.com/npatricksmith-oss/3d-baseball/issues/200) M7 milestone: League and season (more parks and run-factor check 0.85–1.15) (`league`, `sim`)
- [ ] [#201](https://github.com/npatricksmith-oss/3d-baseball/issues/201) M8 milestone: Presentation polish and sound (Q123 ruled) (`later`, `threejs`)

Exit gates: [PLAN.md §14](../../PLAN.md#14-roadmap).

---

## Parked (decided "later")

- Injuries, physically grounded (D18), after M8.
- Optional later models: perceived leverage errors, strict ABS parity if requested, and DH-loss substitutions and two-way players (rules-spec §9.4, §13).
