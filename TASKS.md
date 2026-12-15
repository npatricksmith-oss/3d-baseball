# Task List

**Last updated:** 2026-12-15

[Design](PLAN.md) · [Owner’s checklist](observations.md) · [Metrics](docs/metrics-ledger.md) · [Archived handoffs](docs/archive/TASKS-history-2026-11.md)

Replace “Resume here” at handoff. Remove completed tasks and record results in commits, the ledger and the owner’s checklist. Keep this file under 30 KB.

Status: `[ ]` not started · `[~]` partly done · `[?]` needs an owner decision

---

## Resume here (2026-12-12)

**Branding exploration.** [Test the two shortlisted names separately from the cover art](docs/research/branding.md). No title chosen.

**State.** Carrier double plays (7855/141, dp-cover P2-2): the fielder now plants and turns after touching second without a phantom 0.80 s transfer. Runs 3.33 [3.42], GB .253 [.253], LD .603 [.602], FB .059 [.062]. See [observations](observations.md) for the other 12-12 fixes.

**Next, in order.** First the owner's items below (next sim items: 7855/113 infield slide/break-up, 83 coach's stop/go, 44 throw to third). Then: refit outfielder read noise / air-ball catch excess if desired, and batting discipline (still swings halfway 4.5 cm nearer the plate than MLB; chases 18% vs 28, K 3 low, BB 3.5 high; [note §40](docs/calibration/2026-12-01-plate-discipline-remeasure.md)).
- **Delivery:** The lifted knee coils toward second, the elbow no longer flips and the hand moves through release. Seed 7 delivery strip passed. Owner requested merge with independent review still pending (no herdr or hc here). Owner to watch. 67906/31 knee fixed, watch late bend (review P3s).
- Swing motion ([Neon review](docs/reviews/2026-12-12-hitter-styles-review.md) resolved). Owner to watch `bin/swing-viewer.sh 7` and the comparison sheets from `bin/swing-viewer.sh 7 --lineup`. Seed 7 play 169 now stays loaded through 300 ms.

**Open (ledger §5):** DP 11.9% (MLB 9.8%); P 1st+2nd to 3rd 65%, MLB 4%: parked 12-08. c5rcl8 P3-2,5 open.

---

## League build (owner priority, 2026-12-14)

Branch `claude/project-thread-wjke6j`, not merged: Astra and Neon review first. State, limits and what waits for PLAN M6: [league-spec §12.1](docs/league-spec.md#121-build-state). B0 is built; B1 to B5 are built in part (`sim-cli league startup | gate | more | schedule | season | new | advance | status | verify`).

- [?] Owner to confirm the build choices in league-spec §5.6 (40 start classes, selection by role) and §2.2 (rival rule, four series in a row).
- [ ] B0 gate: runs 3.37 a team game is under the 3.5 floor, as the average-player game is (3.30); not a league fault ([note](docs/calibration/2026-12-14-league-b0-gate.md)).
- [ ] B1 left: parks (the game takes only the reference park), load hand-off and the 26-man game (M6), physical leaderboards.
- [ ] B2 left: live-game checkpoint (needs the game's `SaveState`), migrations, restore points, crash test, export commands.
- [ ] B3 left: O1 refit of Value weights and awards; six separate offseason phases; long tests with games (a full season is about 30 minutes here). Interim rules in §12.1: every rostered player grows as a full-time player; no money; one GM rule.
- [ ] B3 open: rostered players settle one year younger than at startup (the startup history keeps by Value now, clubs keep by worth). Use the clubs' rule in the startup history, or accept.
- [ ] B4 left: load and fatigue across days, bullpen roles (both M6), the CPU GM's daily call-up job, roster moves in the day digest. Built: farm schedule, farm games, real playing time for hitters, call-ups with the ten-day rule.
- [ ] B5 left: O1 refit of the Value weights; moves inside a season (cuts, pool signings, daily call-ups, deadline mode); Nathan's own re-sign and free-agent turns; `transaction` table; 50 seasons with games. Built: money rules, cap, dead money, rookie clock, asks by rank, startup contracts, CPU general managers (3 modes, 8 personalities), re-sign, five-round free agency with traits, cut-down under the cap, save tables.
- [?] B5 build rules for the owner to confirm (league-spec §12.1 B5): rank by Value above the role's level; the cap check keeps room for every free place at the least salary; each general manager keeps $1.5M free; one third of a league are Contenders and one third Rebuilders; personalities drawn with equal chance.
- [ ] B5 open: rostered players are about 1.5 years younger than at startup (same cause as the B3 open item).
- [ ] B6 left: the 10-season greedy-trader test and the 50-season all-CPU test with games; the mode pick at the deadline; the winter trade window; one offer a week to Nathan. Built: trade rules, worth, the other club's answer with a reason, "What would it take?", "Shop Player", weekly CPU trades, save. A greedy trader without games gains $0 (30 clubs) and $0.8M (12 clubs).
- [?] B6 build rules for the owner to confirm (league-spec §12.1 B6): displacement in place of the -40%; mode and liking at half strength in a trade; a club never loses more than 10% of the true worth it sends; a club's own cut is not a gain of a trade; uneven trades cut down or sign at once.
- [ ] B6 open: CPU clubs trade seldom (3 trades in 30 clubs before opening day, then none). More trades need looser rules, and then a greedy trader gains more.
- [ ] B7 left: the automatic lineup, the active 26 and the startup draft still read true values; difficulty as scouting quality; report screens (B9). Built: reports (exact measured values, ranges, potential, fixed error by club), playing time, own draft boards, general managers read reports only (source-scan test), fog off as a league option, fog pricing in trades, save, `sim-cli league scout`.
- [?] B7 build rules for the owner to confirm (league-spec §12.1 B7): a club prices a player of its own at the high end of its range (the spec has only the low end for a player it buys); playing time of the players of a new league.
- [x] B7 trades between CPU clubs with the fog on (league-spec §12.1 B7 item 5): owner's choices of 2026-12-14, "Look for a better rule first" and then "Make CPU clubs trade more". Between two CPU clubs each club uses 0.15 of the fog care; offers from Nathan get full care as before.
- [x] Review of B0 to B4 (GitHub issues #8 and #11): corrected 2026-12-14, list in league-spec §12.1 "Review of B0 to B4". Second review by Astra and Neon to follow.
- [x] Build rules from the review, ruled by the owner 2026-12-14 (same list, items 4, 5 and 7): the gap at 18 is capped by the room above the physical limit (confirmed); a club that the pool cannot fill signs undrafted players of the class (confirmed); a club keeps its schedule slot for life (refused: the pattern came back every five seasons). Built in its place: fixed venue slots (parks reverse each year) and plan slots drawn again for each cycle of five seasons.
- [ ] B8 left: a transaction list on the history page, the `news` and `human_settings` tables, farm-league awards, draft-pick trades (L11). Built: season score from the logs, MVP, Pitcher, Rookie and nine Gold Gloves a league, career lines, record book, Hall of Fame, news, `sim-cli league history`.
- [?] B8 formulas for the owner to settle (league-spec §13 item 8, §12.1 B8): the linear weights, 20 runs a 600 plate appearances for a replacement hitter, a replacement pitcher a quarter worse than the league, 0.75 runs a fielding play, the rookie limit, the Hall of Fame bar of 500 runs.
- [ ] Next: B9 screens (Unreal), and the long tests with games of §7.6.

## Statistics engine (owner's ask, 2026-12-14)

Branch `claude/stats-engine` (from `claude/league-into-main`), not merged. Spec, build state and what is left: [stats-engine-spec](docs/stats-engine-spec.md) §11. Viewers: `sim-cli stats box | games | leaders | team | league | player | value`.

- [x] Built 2026-12-15: batting, pitching and fielding lines from the event logs with splits (home/away, month, vs left/right, bases empty, men on, scoring position, loaded, late and close); three levels (regular season, playoffs, farm); AVG/OBP/SLG/OPS, OPS+, ISO, BABIP, wOBA, wRAA, wRC+, ERA, FIP, ERA+, WHIP, range runs, WAR, with constants computed from the league itself; a cache in the save that `verify` checks against the logs (save layout version unchanged); queries and CLI viewers; the offseason's general managers read results through the fog when they price players.
- [x] Review fixes 2026-12-15 (Neon, Astra; spec §10.1): each club holds results against its own scouting view; opening a save checks every cached season (checksum) and rebuilds from logs otherwise; GIDP is the scorer's ruling; ERA+ and no-innings edges; OPS+ park factor; pitching splits have outs; walk-off halves left out whole; career rates season by season; `verify` names rows and finds orphans; viewer fixes.
- [ ] From those reviews, deferred (spec §11 items 2, 12, 13, 14): who a relief pitcher is in the log (M6); a retired player's age (needs a birth year in a sealed table); a traded player's statistics through a real save; a fixed-seed record of several offseasons; the best weight when the league's fit is weak.
- [?] Owner: how much should results count in what clubs pay? Today only as far as the fog hides a player (weights of 2% to 6%; the largest change after a 24-game season was 0.7 Value runs). `model_sd` raises it; recommend setting it from a measured full season (spec §12 item 1).
- [?] Owner: positional adjustments and replacement level are MLB's published numbers; the awards use other placeholders (spec §12 items 3 and 4).
- [ ] Left: putouts, assists and errors (the game must write them; changes every game digest); saves, holds and inherited runners (M6); statistics in trades and in-season moves and awards on WAR (after the league bug fixes of issue 23); manager use (lineups, platoons, bullpen, pinch hitting: designed in spec §8.3, needs M6); park factors; extra bases taken; a player's game log; `bb_ffi` views for the Unreal screens; a 162-game season's numbers against MLB (spec §9 has a 96-game league).

---

## Owner's items first (2026-12-11)

- [ ] **Delete two old branches on GitHub** (owner, 2026-12-14; the cloud proxy refuses branch deletes): `claude/project-thread-2mtnkd` (two-out force at second, f67927cb) and `claude/project-thread-tuicd7` (grounder and pull face-lead trial, e2feaa06). Not merged; owner chose to drop them.
- [ ] **Owner's saved plays** (observations.md). 7855: sim 113 infield; 83 coach's stop/go; 44, 91, 92, 3, 198. Bat drop follow-up: hit-by-pitch reaction, reset cleanup, malformed finish poses (bat-drop review).
- Built 2026-12-06, not yet watched: wall catch (25424/106), ball shadow, the stretch, bat to the plate, home run camera. Left: thrower and runners time a force to the bag, not the stretch (0.06 s); nobody on deck; [wall-catch](docs/reviews/2026-12-06-codex-wall-catch-review.md) and [stretch](docs/reviews/2026-12-06-codex-stretch-review.md) review P3s.

---

## Open sim work, in order

One `sim/crates/bb_game/src/live.rs` job at a time. Each job gets a ledger row and a review.

### 1. Runners (agent-models §6.3–§6.4; [decision-model note](docs/calibration/2026-11-15-runner-decision-model.md))

- [~] **The runner's start (Q27; agent-models §6.1).** He chooses a close, normal or big lead before the pitch and shuffles from the leg lift on every pitch (3 m/s at 0.40 s), the same whether or not it is hit; a take stops him and walks him back. Leads since Q80: 3.1/4.1/2.1 m (2015 tracking off first; second and third unsourced, review P3-1); second to home 58.7% after Q86 (MLB 61.7%). No jump noise; pickoffs next. Early bounces respect the read clock. Runners brake for partway holds and returns, and the rules judge the retouch.
  - Double-offs on 25–50° flies: 0 per 300 games (MLB about 4; fresh relook noise; [fly-read review](docs/reviews/2026-11-19-opus-fly-read-review.md) P3-5). Long liners read 20–40 m off late ([note](docs/calibration/2026-11-19-fly-read.md#open)).
  - Open, diagnosed 2026-11-23 ([note](docs/calibration/2026-11-23-runner-start-open.md)): two-out sends: Q38 (merged). Dive back: Q39 (merged, below). Late-flight read and tag-up relook merged ([note](docs/calibration/2026-11-23-late-catch-read.md); open: its §6): second to home, 0–1 out, 43.1% → 46.0% (MLB 49.1%).
  - Deferred P3s left (runner-start note §5): runner-timing P3-1, P3-2.
- [~] **R2 grounders** ([runner-race note](docs/calibration/2026-12-07-runner-race.md) §9–10): exchange 0.93 s (Q117). Open: 2-out force at 2nd 6% vs 24% (Q115); `TYPICAL_TRANSFER` unsourced.
- [ ] Base relook (§6.4; ledger row 2026-11-23): his look at a throw 0.5 s in misplaces it along his line of sight (σ capped only by the distance flown; the one out in 600 games). `RELAY_READ_S` 0.6 s vs the 0.28–0.47 s rushed return. Held runners start from rest.
- [ ] Infield arms vs Statcast's top 5%/1% (note §9; measure their competitive share first). LF now under SS (review P3-2).
- [ ] OF full effort on 58% of throws, MLB ≤20% (review P3-3).
- [ ] **Q88 race (parked).** [Note §11–14](docs/calibration/2026-12-03-first-to-third-by-spray.md): 1st→3rd 28% (MLB 34). Skid review P3-6/7 open.
- [ ] Runner 7 m past second turns back on a throw and is tagged (note §7).
- [ ] The batter-runner's turn: none on a ball in the air (if it drops he has run through). [Review](docs/reviews/2026-12-01-opus-batter-turn-review.md) P3-1: "ball down" lacks the call reaction time.
- [ ] **The runner's read at third of a charging outfielder's throw home is ~0.2 s slow** ([note §2a](docs/calibration/2026-11-23-two-out-send.md#2a-the-runners-read-of-the-throw-home-review-p2-1)): he times it from the fielder's spot at his look (he lets go 2–3 m nearer) to the plate. If fixed, refit `send_two_out_z`. `runner_timing`'s benchmark is 0.28 s slow. All 7 corner outs at right.
- [ ] Retouch belief pessimistic: 8/600 games thought lost won diving (note §6).
- [~] **R2** ([note](docs/calibration/2026-12-06-caught-runners.md) §5): holds too often on balls to 1B/2B/P.
- [ ] The coach's read and send for a ball behind the runner (Q10 a). Model early departures on caught flies, slides round tags, a turn before the bag, an overrun redirected after an overthrow.
- [~] **Rundown (Q11)** merged 880683f ([note §5](docs/calibration/2026-12-06-rundown.md#5-open)). Left: trailing runners never advance (MLB 21/43); 2 points of a review.
- [~] The client brakes a runner into an uncontested stop, carries a scorer through home and finishes close force slides. The sim still stops the runner at the base. Model the braking distance and slide during the play, including tags short of the bag.
- [~] First home on a double: wrong mix of doubles, OF pickup 0.45 s early (Q122: OF thread; note §4 on branch gnvdcd).
- [ ] **Pop-up spin flip** (glove-muffs P3-1): 7 m short.
- [ ] Owner's saved plays 65, 67, 68, 156 and "round first on a throw to the cutoff" (observations.md): going halfway on a fly, running through first, rounding first.
- Waiting for ratings: per-runner caution and speed; τ refit to Statcast 90-ft splits (top speed 8.2 m/s); the left/right home-to-first gap (0.17 s against 0.09 s).

### 2. Fielding

- [ ] Ground-ball hits: the .308 gap was stale; on main 29372529 they are .241 vs MLB .245 (Neon, [note](docs/calibration/2026-12-14-ground-ball-hits.md)). Left: too many infield hits (8.9% vs ~5-6%; first baseman leaves the bag early, `receiver_reads` ignores `bag_stretch`), too few grounders pulled (31.6% vs 52%), too few through the infield. Fixing only the first base read would drop it to ~.220.
- [ ] **Approach follow-ups** ([approach note](docs/calibration/2026-11-20-approach.md) §7; [review](docs/reviews/2026-11-20-opus-approach-review.md)): outfield pickup-to-release 1.05 → 1.12 s from the honest braked take (can he brake at full reach when the planned speed is well above a stop?); first to third on singles 36.4% against 31.7% (Q32's across charge; the crow hop in the plan and the angle from contact did not move it); the pop-up hit rise is untraced; `outfield_round_base` ignores the runner's direction and the tag time (review P3-2); two tests partly restate their formula (P3-5); the typical-spin test's comment quotes stale probe medians (refit the 15°/105 mph cell first).
- [x] A fielder who misses a catch stands still beside the dead ball for about a second before picking it up (approach review P3-7; seed 207 play 66; on main before the approach too; maybe the once-a-second recall). *Done 2026-12-15:* not the recall; he was down from a missed dive, lying still until the get-up ended with the ball just past arm's reach. He now scrambles to it on hands and knees from the end of his lunge (`SCRAMBLE_MPS`, agent-models §5.3).
- [ ] Revisit the geometric routine-play gate using catch-probability bins (calibration-targets §4.6).
- [ ] **Depth read follow-ups** ([note](docs/calibration/2026-11-24-depth-read.md) §7): the cue in the track's looks, the call's doubt, the runners' reads, a ball off a wall in the air; eye-height bob.
- [ ] **Bounce-track review, deferred** ([review](docs/reviews/2026-11-21-opus-bounce-track-review.md)). P3-1: `BOUNCE_SPIN_RPM` 1,000 rpm is unsourced and small for mis-hits (topspin read as backspin); source it from the contact model's spin spread about the typical-spin table (`examples/batted_spin.rs`), then recount the hop let-gos. P3-3: outfielders' error²/σ² about 1.4–1.6 after the bounce (the in-flight read's own over-confidence), and over 40% of their errors grow just after the bounce though the RMS falls. P3-4: roll drift on both level axes (review). Pre-existing: a read of a ball at rest on the wall can put it beyond the wall.
- [ ] **The misplay on a ball still in the air** ([Fable review](docs/reviews/2026-11-17-fable-of-grounder-backup-review.md) P2-1). The outfield grounder rule (`outfielder_to_reconsider`) is shut while the ball is up and is looked at only when a call changes. In seed 43 play 74, all three outfielders leave a low fly that lands at (18, 57) and the second baseman goes; right field goes only at the 2.47 s recall and fields it at the wall. Suggested: open the gate for a ball in the air whose public first bounce is beyond `INFIELD_BREAK_R`, and look at it again when the ball comes down.
- [ ] A fixture test for that rule's positive case (review P3-3): a hard grounder through the hole; exactly one outfielder (the first by `publicly_before`) chases.
- [ ] **"Seen him break"** (owner approved 2026-11-14; not built). A fielder sees a teammate start to move sooner than he hears his call. Move it in agent-models §5.7 from Proposed to decided; the time to notice is a named [E] parameter sourced from motion-onset data. Test case: seed 91689 play 5, where the centre and right fielders each pull up and the ball drops between them (`BB_DEBUG_COMM=1`, `cargo run -p bb_game --example trace_play -- 91689 5`).
- [ ] Dives not taken on routine fly misses (`OF_DIVE_MIN_P`); recount first.
- [ ] From the track-bias review: the shortstop's liner velocity is still overconfident (error²/var 3.9); very short grounders are read conservatively ([tracking note §6](docs/calibration/2026-11-17-track-bias.md#6-what-is-still-off)).
- [ ] No lost-ball state. Fly-hit deficit vs catch-probability bins. An on-time caller displaced by a later one.
- [ ] **Sim causes, plays 83, 89** ([note](docs/calibration/2026-11-30-fielder-anim.md)): early under a fly he catches at the 2.4 m ceiling; first steps loop 1.5 s; a 10 m feed goes 37 m/s from 1.8 m.
- [ ] Owner's seed-58186 play 9: an outfielder at the wall pulls up, hits it, feels for it with a hand or jumps (observations.md). Plays 58, 73, 89, 97: built (D24); 83, 86: open items above.
- [ ] Owner's seed-5593 plays (observations.md): 52, fielders stop too quickly converging on a fly; 56, the third baseman neither tags nor throws to second, then throws to first.
- [ ] Owner's saved plays on throws and covering (observations.md): 56, 107, 142, 32 (set before throwing when there is time; trace how hurried each throw was before changing anything), 19, 52, 63, 159, 26, 68, 147.

### 3. Throws and judgment (owner, 2026-11-15)

- [ ] **Who goes out as relay man depends on the outfielder's arm** (catch-throw re-review P3-2, agent-models §5.7): the relay man goes out past a fixed 80 m (grade 50's crossover); for a strong arm the throw through the cutoff man would be 0.1–0.2 s quicker. Decide from the arm (known by scouting) with the crossover tables. Also (re-review P3-3): the cutoff man, sent when the ball is down, is still on his way at the release on quick plays.
- [ ] **A base receiver's catch-and-throw is unsourced** (relay review P3-3): 0.7 × `Transfer`, hurried 0.40 s; Statcast's catcher exchange (mean 0.73 s, elite 0.64 s) is the nearest analogue; use it to replace `RELAY_TRANSFER_FRAC`.
- [ ] **The cut call after Q76** (Q32, §5.5): the cutoff man lets some no-play throws go through to second (seed 2 play 116).
- [ ] `outfield_round_base` has no tag at any base (home-tag review P3-5).
- [ ] **D24 review leftovers** ([review](docs/reviews/2026-12-01-opus-d24-review.md) P3-3): the flip's estimate assumes a 1.8 m release and a set snap throw; a trotter's throw uses his catch's momentum. Client: no flip motion yet (observations 89).
- [?] **Infielder stops dead as the ball goes past his dive** (play 86, note §5): proposal, dive anyway.
- [ ] **Double plays after `work/dp-cover`: what the review left** ([review](docs/reviews/2026-11-21-opus-dp-cover-review.md); [dp-cover note](docs/calibration/2026-11-21-dp-cover.md) §4). (b) P3-3: the cover's pivot clock starts at the catch, not the touch. (c) First-baseman-started double plays 35.9% (MLB 21.5%): the 3-6-3 pivot costs nothing; no slide (A6).
- [ ] **Middle infielders with no job while a ground single is loose** ([note](docs/calibration/2026-11-21-mid-infield-jobs.md) §3). (a) A ball in the air not taken for a single (deep, or catchable by their estimate): no job the first call's 0.3 s ([liner note](docs/calibration/2026-11-21-liner-single-jobs.md) §5). (b) A ball another infielder could field: the ball-side man waits. (c) No job at the call on a chopper (51001/168). (f) Comebackers, nobody on: both middle infielders away 0.1–0.2 s (5 in 120 games; on 2 the 2B leaves second for the cutoff, 24/54, 32/107).
- [ ] **Double-cut leftovers** ([note §6–§7](docs/calibration/2026-11-22-double-cut.md#7-review-fixes-2026-11-22)): the relay man flips between middle infielders up the middle (10/38, 71/185); a man a throw passes heads for a base taken <0.3 s before the release, two on it till the catch (9 in 120 games). Deferred ([Opus](docs/reviews/2026-11-22-opus-double-cut-review.md), [Codex](docs/reviews/2026-11-22-codex-double-cut-review.md)): a relay throw landing short ends the first baseman's job (O P3-3); the convention counts a relay man his stale intercept vetoes (C P3-1, constructed); `relay_base` takes the outfielder's thresholds for all (matters once per-player).
- [ ] **A single with a runner on third** (relay hand-overs note §5): the runner from third scores, so the standard throw goes to third (runner on first, shortstop cutting) or second; the game lines up for home until he scores.
- [ ] **Relay leftovers** (relay hand-overs note §5): two men on one bag >0.5 s on 3 plays from item 6's gate (39/145, 95/176, 111/74); a corner man out before any infielder goes for the ball (117/38); the pitcher follows the third baseman between the cutoff home and third (93/183).
- [ ] **Do fielders or runners start moving before contact on screen?** The camera cuts after contact (saved play 112); nobody checked the timeline's fielders and runners against `contact_s` (sim side).
- [ ] **Infield judgment on the double play:** when to go for two, by score, inning, outs, runner speed and set-up (agent-models §5). Third basemen convert 48% of DP grounders (real 38%). Play 89: since Q77 the pivot man throws down to p 0.1 when nothing else can run; double plays 12.0% (MLB 9.8%).

### 4. Batting and scoring

- Runs low. Official error rulings (A17), steals and wild pitches remain open.
- [ ] **Foul share: the spray experiment** (owner 2026-11-13; **unparked, Q95 A: next**, [note §6, §9](docs/calibration/2026-12-01-plate-discipline-remeasure.md)). 31% of contact (MLB 51%). Collision ≈ lab (§6.6). Read [the foul-share note, sections 5–8](docs/calibration/2026-11-13-foul-measures.md#5-what-this-means) and its Codex reviews first.
  - Ruled out or weak then: well-timed steep contact; the fair/foul call; mid-swing correction (23.7 → 26.1% even with no limits); bat angle alone.
  - The open hypothesis then: the swing holds the ball's spray too close to its attack direction (MLB contact at attack direction 12–20° fouls 54%, the sim's 8–12%). This is close to the direction gap in item 4 above.
  - Second question: on-time topped balls stay fair (MLB fouls 62% of well-timed contact below −30°); needs evidence before any Tier A change.
  - Tools: `foul_diag`, `foul_in_games`, `sim-cli cage-map`.
- [ ] **The direction gap (known, unexplained;** physics-spec §8.2.1, ledger §5): spray minus attack direction sits about 12° toward the opposite field at every launch angle. Not yet compared band by band with the real figures in the [collision-targets note](docs/calibration/2026-11-14-collision-targets.md).
- [ ] Batters are 17 ms early on outside pitches and 2 ms on inside ones (perception). Swing v2's attack-angle slope against direction is 0.53 (Statcast 0.41).
- [ ] Not started: the tracking limit ([run-environment diagnosis](docs/calibration/2026-11-14-run-environment-diagnosis.md), rank 5).
- Waiting for batter ratings (owner's idea, 2026-11-15): swing timing as part of the sweet spot, and per-batter timing, extension, plane and stance (agent-models §3.6).
- **Driveline OpenBiomechanics data is not to be used** (licence excludes commercial use).

### 5. Review findings still open

- [ ] A structured `foul` flag in `BbPlayInfo` (`bb_ffi`, sim side) to replace the client's match on the summary text "Foul" (`BbBaseMap::IsFoul`, used by the base map and the umpire's foul signal). Sonnet base-map review P2-2.
- [ ] `-BbBaseMapCheck` fails on main (seed 7, plays 156 and 183). Not looked at.
- [ ] [Codex live-play review](docs/reviews/2026-11-14-codex-live-play-review.md), P2s: a caromed throw can stay live past dead territory; a dive clipped at the wall catches beyond it; the carry continuation charges a pivot carriers no longer pay; two wall contacts can reuse `SurfaceBounce` streams; "first play" is "first throw with no recorded out"; the tag allowance uses the start's force; a pivot can choose 80% effort; walk-off awards drop the batter's minimum advance. P3s: gates gain a tick from the clock origin; the continuation test no longer shows a changed choice.
- [ ] [Infield review](docs/reviews/2026-12-04-opus-rulebook-infield-review.md) P3-2/3/6/7; spin-belief test near its limit.
- Deferred in their Resolutions: tag geometry (the world tags 1 m short of the bag; a carry adds 0.25 s twice); the restored counterfactual in the 3/140 fixture; a runner oversliding a base (scorer P1-5 part 1); captions from the log; the client's dugout roof at 2.4 m against the sim's 4 ft; six older test gaps ([test-gaps review](docs/reviews/2026-11-14-codex-test-gaps-review.md)); the infield review's P3-4; three P3s of the [foul-at-the-bag review](docs/reviews/2026-11-16-agy-hydrogen-foul-at-bag-review.md).

### 6. Queued by owner rulings

- [ ] **Q13:** the sim's ground gets the mound's height, with the fielding work (it changes comebackers).
- [ ] **Q14:** the sim's dirt takes the drawn layout (skin, infield grass, warning track).
- [ ] **Q5 c,** with fielder ratings: each fielder judges the wall from his own sense of where he is, with a wall-awareness trait. Write it into agent-models as planned.
- [ ] Pitcher glove reach: he and teammates still plan as if he can glove a ball he cannot ([review](docs/reviews/2026-12-06-opus-pitcher-ground-balls-review.md) P2-1, P3-4).

### 7. Older open items (from 2026-10-31 to 11-12; spot-checked against the code 2026-11-23)

Check the code again before starting one.

- [ ] Composure (leverage-scaled noise, agent-models §1.5): `sim/crates/bb_agents/src/motor.rs` takes the factor; nothing feeds it game state.
- [ ] Hit-by-pitch evasion (agent-models §3.7): let the batter move the body capsule away from the pitch.
- [ ] SpinCapacity has no effect; SpinRecognition is weak; QuickHands is flat between 30 and 50 ([M3 report, adaptation and sensitivity addendum](docs/calibration/2026-10-31-m3-interim.md#addendum-in-game-adaptation-and-sensitivity-later-the-same-night)).
- [ ] `criterion` benchmarks for the per-pitch budget (not in any `Cargo.toml`; the timing harness is `sim/crates/bb_game/examples/perf.rs`).
- [ ] Rules corpus: 146 scenarios, toward 150 (rules-spec §12.3). Implement interference (rules-spec §5.7); time retouches on a deflected fly from the first touch (`Touch::Fielder`, sent since 2026-12-06). Missed-base appeals and passing during awards are open (rules-spec §5.5–§5.6).
- [ ] Live play: deliberate one-hop throws (the double cut is built, 2026-11-22).
- [ ] **R8:** Check Savant `spin_axis` and `pfx_x` signs on real right- and left-handed four-seamers (data-formats §9.2–§9.3).
- [ ] **R9:** Source angular perception error, velocity Weber fraction and the near-plate blanking distance from interception and time-to-contact studies (agent-models §3.2–§3.3).
- [ ] **R10:** Refresh the calibration spec’s league reference values against the latest complete season and record the sources.
- [ ] **R11:** Audit OBR citations and interpretations, including three-batter minimum at inning boundaries, mound visits, the infielder definition on throw awards and walk-off base credit.
- [ ] Compare the flight coefficients to the current Trajectory Calculator spreadsheet, including total vs transverse spin in drag (physics-spec §4.2).
- [ ] Source the wood-bat COR by contact station and impact speed, baseball inertia factor, and turf/dirt bounce and rolling parameters (physics-spec §2, §8.2, §9.1).
- [ ] Validate the existing A10 undercut spin sweep against published measurements over its offset range (physics-spec §14.2).
- [ ] Add lighter/longer and heavier/end-loaded stock bats and revisit the typical 34-inch bat mass (physics-spec §6).
- [ ] Revisit tangential restitution between 34 and 65 m/s if direct measurements become available (physics-spec §8.2.1).
- [ ] Fit correlated release and swing execution noise if supported by measurements (release elevation with speed and swing timing with plane).
- [ ] Refit provisional agent estimates and elasticity gates as mechanisms and player ratings land (agent-models §10 and calibration-targets §7.2, §11).
- [ ] When fielding errors land (A17), audit ordinary-effort thresholds and the reference-fielder model against watched plays (rules-spec §10.1).
- [ ] Check first-base attempt and passed-infielder geometric thresholds against replay cases when their rulings are available (rules-spec §5.5, §5.7).
- [ ] Log runner passing with its own event/out kind so the scorer can show the actual ruling (rules-spec §5.5). Complete the schema-backed log producers for timeout detail, liveness and umpire signals, and deciding evidence for batted-ball rulings (rules-spec §15).
- [ ] Add infield fly and check the declaration time against runners’ hold behavior (rules-spec §13).
- [ ] Finish catcher receiving/blocking, uncaught third strikes, and caught foul tips (agent-models §4, rules-spec §4.4), plus bunts and balks (rules-spec §8, §13).
- [ ] Validate the dead-ball cut on a throw into the seats and a ground-rule double (physics-spec §9.5).
- [ ] Fill in depth anticipation and cut-off throws to hold a trailing runner when those models are specified (agent-models §5.10, §6.4).
- [ ] Add the real-sample Savant export and schema compatibility fixtures; wire up the machine-readable calibration bands, regression reports and gate runs (data-formats §8, §9.4 and calibration-targets §12).

---

## Owner backlog

[observations.md](observations.md) is the list and its boxes are the status. Only detail that is not there is kept here. His priorities are A, B, C; `[W..]` are the old wishlist numbers.

**Not seen moving by the owner yet** (built and checked in stills only): the delivery and the catcher, the swing, catches and throws in the field, the slide and the dive, the umpires, coaches and benches, and the HUD's panels. His first watch is the check on how they flow.

**His to overrule if he likes** (each is recorded in [park-visuals](docs/park-visuals.md), [player-visuals](docs/player-visuals.md) or [hud](docs/hud.md)): the clubs and park names, uniform cuts and colours, wall padding and seat colours, attendance, the delivery from the stretch on every pitch, the stride at every pitch, slides only with a play on the runner and always feet-first, the umpires' pale blue. Ball size is settled at 11.7 cm (`BallDrawnScale`); do not add an on-screen size floor back without asking.

### Priority A, not done

- [~] **A4. Throw choices from the outs and the runners.** Built with review fixes; more cases are items 2 and 3 above.
- [~] **A5. Dives.** Rate and motion are in. Left: every dive is head-first straight at the ball.
- [~] **A6. Slides.** Feet-first slides, dive-backs and braking steps are visible in the client. The sim still needs to account for a slide into a tag or a force and how the pivot man responds (agent-models §6.2, 7855/113).
- [~] **A7. Windup and stretch** [W2]. The client uses a windup with empty bases and the stretch with runners. Both plant on the rubber. The sim still has one delivery time. Account for the shorter delivery when modelling steals (agent-models §2.6).
- [~] **A8. Leads; pickoffs.** Leads chosen before each pitch and the shuffle on every pitch are in (2026-11-30, agent-models §6.1). Missing: the pickoff and the steal (the next job; the seams are `OnThePitch` and `pickoff_belief`), the jump's noise.
- [ ] **A9. Stolen bases** [W13]. Needs A7, A8, A6 and the catcher's throw (agent-models §4).
- [ ] **A11. Wind and weather.** The flight model takes a wind vector (always zero) and an air density. Rain must act through physical causes (D1): a wet ball, wet ground; never a mistake rate.
- [~] **A17. Fielding errors** [W10]. Glove deflections, bad throws and runners reacting to loose balls are in. The scorer still needs ordinary-effort evidence and attribution (rules-spec §10). Do not use read noise to simulate errors (D1, owner 2026-11-15).
- [ ] Owner's throwing notes A–D in observations.md: plant before a throw on the run, a penalty across the body, how far outfield throws scatter (unchecked against real throws).

**Agreed order for what is left** (owner, 2026-11-13): A17 errors; then A8 → A7 → A6 → A9 (leads and pickoffs, the stretch, slides, steals); then A11, wind first.

### Priority B and C

- [ ] B1. Leagues, divisions, teams with rosters [W5]. M7. (Two invented clubs exist for the look only.) Use roster height and build for the client figures when ratings arrive (Q18).
- [ ] B2. Lineups by pitcher hand (a manager lever, M6).
- [ ] B3. Game settings screen, with team selection [W6].
- [~] B4. Player and team statistics [W11]: box score and batting lines exist; no statistics screens.
- [ ] B5. "Fielder's choice" is used too freely (`classify_bip` in `sim/crates/bb_game/src/game.rs`, after OBR 9.05). Audit a few hundred such plays, fix with the errors work, and make the text say what happened.
- [ ] C1. Better crowds: today's sits still. C2. Player development and aging [W7], M7; [research](docs/research/franchise-and-player-development.md). C3. Post-game highlights (disk retention of timelines, D9).

### Looks, later

- [ ] Names that follow nationality; a tag shown being made; the first baseman's "I got it" (159); a runner's athletic stance (65).
- [ ] Park polish: night lighting, per-team colours, moving flags, aisle/front railings, pole-end gaps, lattice towers, turf grain and sharper distant shadows, more detailed trees/sign lettering, and crowd standing, concourse motion and reactions.
- [x] Figure and kit polish. Added the shirt hem, separate fingers, glove shapes, catcher’s cage and mitt, first-base mitt, batting gloves, shin guard and cleat detail. See [player visuals](docs/player-visuals.md).
- [ ] Pitch/batting staging: pitcher’s target and signs, catcher’s return from the crouch, foot placement after motions, carrying and dropping the bat, grip, swing recovery, and distinct check-swing and bunt poses.
- [x] Running throws, crow hops, exchanges after a pickup, the first baseman’s stretch, cleat contact, braking steps and close force slides. See [player visuals](docs/player-visuals.md) for the replay checks.
- [ ] Remaining fielding and running visuals include matching jump and catch heights, relay-ready poses, receiving footwork at other bags, head-first slide variants, recovery, dive variants and head turns. Tags have tasks above.
- [ ] Crew polish: coach and bench transitions and reactions, umpire movement, fair/time/infield-fly/home-run and third-strike signals, safe-call coverage and matching the result card’s timing. Recheck crew cost with frame-rate measurements if the figure budget changes.
- [ ] Score displays: an "X" for the unplayed home half, errors in the line score, and full pitching lines via read-only exports.
- [ ] Packaged client materials need cooking and validation (park-visuals §2).

---

## Later milestones

- [ ] **M5** Deepen the field (much of it is under way above)
- [ ] **M6** Live management (the primary experience)
- [ ] M6 policy and calibration: manager personalities, full tactic set, fatigue and bullpen use bands; define elapsed-time gaps for warm-up and fatigue (data-formats §2.2).
- [ ] M6 explanations and replay: implement belief snapshots and explanation facts, then settle highlight retention and fact importance (data-formats §5.1, §5.5–§5.6).
- [ ] **M7** League and season. Generate more parks and add a run-factor check (0.85–1.15) for each.
- [ ] **M8** Presentation polish, sound (Q123 ruled). RAM upgrade first.

Exit gates: [PLAN.md §14](PLAN.md#14-roadmap).

---

## Parked (decided "later")

- Injuries, physically grounded (D18), after M8.
- Optional later models: perceived leverage errors, strict ABS parity if requested, and DH-loss substitutions and two-way players (rules-spec §9.4, §13).
