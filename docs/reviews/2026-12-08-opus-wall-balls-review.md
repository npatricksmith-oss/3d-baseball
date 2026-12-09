# Review: balls at the wall (wall contact with grip and spin; rolling balls carom)

Reviewer: Opus 5.5, high effort, cloud thread "Review outfielders' wall-ball fix", 2026-12-08. I wrote none of this change.
Branch `claude/project-thread-26212h`, head `e758220`, from main `d3af1b0`. Brief: [REVIEW-wall-balls.md](REVIEW-wall-balls.md).
Probes (not committed; in the project files): `scripts/wall-balls-review/` (`wall_review.rs`, `wall_stress.rs`, `one.rs`, `an.py`, `foresee_trial.patch`).

## Result first

The wall physics is right where I checked it (signs, rolling spin, the 2/7 lift, no ball at rest outside the field), and the tests and the standard run agree with the claims. But **most of the extra doubles (about 60%) come from the fielder's read, not from the ball**, and that read is not one blind spot a real player has: only one of the fielder's several reads of a rolling ball forgets the carom. The others (his read before the ball starts to roll, his snapshot read, the shared order of who has the ball, and the runners' read) foresee the exact carom. I recommend fixing that (P1-1) before the doubles, the slow tail or the runner rates are judged.

## P1

**P1-1. The "fielder does not foresee the carom" is only one read path, and it carries most of the doubles rise.**

What the code does. `fly_estimate` in the `Roll` phase (live.rs ~4689) calls `roll_from` alone, so a fielder with a track on a ball that is **rolling** believes the ball stops dead at the wall. Every other read of the same ball goes through `batted_path_dt`, which now includes `roll_into_wall` and the carom:
- the same fielder's read while the ball is still in the air or on a hop (`fly_estimate`, ~4704): he foresees the later roll's carom, and forgets it the moment the ball starts to roll;
- the snapshot read of a fielder with no track (`read_prediction`, ~3670): this is how outfielders read most ground balls through the infield (agent-models §5.1, "A fielder with no track at the first bounce");
- `public_path` (~6124), the shared order of who goes for the ball;
- the runners' read (`project`, ~639).

So the runners and the shared call know exactly how the ball comes off the wall, while the tracked fielder's own read flips from "carom" to "stops dead" when the ball begins to roll. That is not a mistake a real outfielder makes. A real one does not forget what he expected a second earlier. Also, a ball that meets the wall at a shallow angle while rolling (seed 0 play 126: 12.9 m/s, 25° to the wall) clearly goes on along the wall to anyone watching.

How much it matters. I made a trial (`foresee_trial.patch`): the `Roll` branch of `fly_estimate` also caroms its predicted roll off the wall with the same solver (the thread's removed `roll_path` did the same). 300 games, seeds 0-299, average fielders:

| | main `d3af1b0` | branch `e758220` | branch + fielder foresees the rolling carom |
|---|---:|---:|---:|
| Doubles (scorer) | 846 | 1015 | 913 |
| Singles | 3019 | 2939 | 3045 |
| Triples | 18 | 26 | 29 |
| Doubles and triples fielded by an outfielder 70 m+: share secured at 6.0 s or later | 17.5% (144/823) | 26.8% (268/1000) | 11.4% (103/901) |

Of the +169 doubles, about 100 go away when the fielder foresees the rolling carom. The other ~70 come from the ball physics (balls reach the wall at their own speed, and come off it). Game-to-game noise on these counts is about ±30.

Where the slow pickups come from on the branch (doubles and triples, outfielder 70 m+, wall touched before the pickup, secured at 6.0 s or later / all):

| Ball at the wall | branch | branch + foresight |
|---|---:|---:|
| Rolling, glancing (under 20° to the wall) | 23/42 (55%) | 1/26 |
| Rolling, 20-45° | 47/111 | 3/85 |
| Rolling, 45-90° | 160/454 | 64/415 |
| In the air, any angle | 5/235 | 6/231 |
| Rolling and arriving at 17 m/s or more | 102/147 (69%) | 6/93 |

So the slow tail is almost all rolling balls the fielder ran to as if they would stop. Typical play (seed 126 play 15): a grounder arrives at the right-field wall at 32 m/s rolling, climbs 4.4 m off the wall, and comes back 17 m over the right fielder, who ran to the wall point. He then chases it for 4.2 s after the wall touch. The seed 0 play 126 trailing in the brief is the same thing on a glancing ball: the fielder ran to where he thought it would stop, then had to turn and speed up again. With 1.0 s acceleration time he reaches only 7 m/s about 2 s later. After the wrong read, his running is consistent with his speed and acceleration. **The fault is the read, not the chase.**

Recommendation: make the fielder's rolling read the same as his other reads (carom included), so that he has one belief of how the ball comes off. If the owner wants the slow tail from real uncertainty, put it where it is real: what he cannot know about the padding and the exact angle where it meets the wall. Treat it like his bounce law, with noise on e_n, μ and the wall normal, carried in his doubt. Do not make one read path forget the wall. Then measure again. With exact foresight the thread got the runner from first scoring on a double at 19.7% (main 20.6%). So the runner-rate gain claimed for the branch (26%) mostly depends on this read flaw.

## P2

**P2-1. A ball that runs along the curved fence caroms many times within milliseconds; after 40 events the path ends at the wall, still moving.** `wall_stress` (rolling balls from a grid of points in all directions, plus 9,696 batted balls): rolls at 10 m/s that reach a wall have 5+ wall touches in 10% of cases (160/1601), and 50 paths never end (the 40-step loop in `batted_path_dt` runs out and the last segment ends `Wall`, not `Rest`). At 20 m/s the figures are 794/6277 and 512. Example: `one -- -63 60 70 35`, a ball rolling into the right-centre fence: one touch at 4.21 s, then 37 touches from 5.466 s to 5.562 s, 3 ms apart. Each time it is stepped back 1 cm and the curve catches it again. The path then ends at z = 0.06 m moving 10.6 m/s. The cause is sustained contact handled as a series of events (the normal speed after each carom is about 0.4 m/s). In 300 games of batted balls this did not happen (branch: at most 3 wall touches on a path, every path ends at rest or out of play). On main, games had 40 paths with 5 or more touches, up to 30. So games are better than before, but the case is open for throws, deflections and foul rollers along the side walls. Fix suggestion: when the normal speed after a carom is below a small value, keep the ball sliding or rolling along the wall (constrained), or remove the normal part and carry on; or at least end the loop at rest where it is.

**P2-2. Rolling balls reach the wall very fast, and there is no warning track.** Rolling arrivals at the wall before an outfielder's pickup (branch, 300 games, n = 700): deciles 10/25/50/75/90/99% = 7.0 / 8.4 / 10.3 / 17.3 / 23.3 / 29.7 m/s. The no-slip lift is 2/7 of the speed into the wall, whatever μ is above 0.21 (μ(1+e) > 2/7). So a quarter of these balls jump 0.4-2.5 m off the wall and come back 6-10 m/s. This lift is robust in the model, and the clips in note §3 say a ball that rolls into the wall "comes off it only a little" (Torres, Turner, Arraez). Before this change the crawl hid the arrival speed. Now the grass rolling law out to the wall, and the missing warning track (about 16 ft of dirt, physics-spec §9.1 placeholder), decide it. I did not find a source for arrival speeds. Recommend: before the slow tail is tuned, check the arrival speeds of balls rolling to the wall against video or a rolling measure on a track surface, or build the warning track. Note §6 lists the track as open; it should also say that the hard caroms depend on it.

**P2-3. The video tail claim (MLB 21% at 6.0 s or later vs sim 5%) is weak.** Of the four MLB clips at 6.0 s or later, three are exactly 6.0 s (Bell "≥ 6.0", a lower bound; Romo 6.0; Benintendi 6.0 "time uncertain"), timed by eye ±0.15 s. The fourth (Williams 7.1) is marked "carom-misplayed" in the timings file. With the cut at 6.1 s, MLB has 1-2 of 19 (5-11%). If the true share were the main sim's 5%, 4 or more of 19 would happen 1.3% of the time, but 2 or more 24% of the time. Also, only 19 of 42 clips with a clear bat crack showed the pickup, and highlights of RBI doubles favour slow pickups. The clips do support "the median pickup matches" and "MLB has some slow carom plays". They do not support a 21% tail strongly enough to tune to, and a branch figure of 23% is not "a match". Report the tail as compatible with anything from about 5% to about 25%.

## P3

- **P3-1. Re-pin of seed 5 play 60 (Q5).** The re-pin is described openly, but it hides an old weakness of the deep-ball rule while the ball is up: `deep_ball` returns true for any fielding point past `RELAY_DEEP_M` (80 m) before the first touch (`first_down_pt()` None). The ground-ball branch of the same rule already says "A ground single fielded in front of him is not deep, however deep he plays". In the air it does not check this. The centre fielder plays about 98 m deep, so a liner he fields at 87-89 m in front of his spot counts as deep while it is up. The fielder's new read moved his point from just under to just over the line, and the second baseman goes out for 0.3 s. Effect is small. Suggest a line in TASKS: while up, compare the fielding point with the outfielder's pre-pitch spot, as the ground-ball branch does, and then put the original 105 mph fixture back.
- **P3-2.** `wall_contact` uses `BallParams::default()` for mass and inertia, not the play's `env.ball`. Today they are the same. A park or ball with other values would carom with the wrong ball. Pass the env's ball or note the limit.
- **P3-3.** A ball rolling at 35 m/s into the left-field taper near the pole climbs, flies along the taper and goes over the fence fair (`one -- -63 70 260 35`: a home run from a ground ball). 160 such "out over a wall after a rolling touch" in the stress grid, all at 20-35 m/s, none in 300 games. It comes from the same lift as P2-2.
- **P3-4.** Stale text: note §5 still has the placeholder `RESULTS_TABLE`, and gives the runner-from-first rate only for the trial build before the cleanup (26.0%). The final build's 600-game rate is below (Verification). agent-models §5.1 *Rolling* says that he does not foresee the carom. That is true only of the tracked rolling read (P1-1), and the text should say which reads do.
- **P3-5.** Test changes are honest and explained. `a_wrong_rolling_estimate...` now allows 1% of ticks past 3σ and none past 4σ (6 of 4,500 past 3σ: 0.13%, under a Gaussian's 0.27%). `an_outfielder_gathers...` drops its lower time bound only for plays with a wall touch. The middle-infielder fixture was moved from (6, 48, −3) to (5, 44, −5) m/s to keep its premise. All three are reasonable. The two new physics tests are worked by hand from the rolling-sphere impulse and the rolling law, not from the solver: not tautological.

## Answers to the brief's questions

1. **Doubles +19%: physics or fielder?** Both, mostly the fielder. Doubles 846 → 1015 (300 games). With the fielder foreseeing the rolling carom, 913. About 100 of the +169 come from the tracked fielder's stop-dead read (P1-1), about 70 from the ball. The slow pickups (6.0 s or later) are almost all rolling balls: glancing ones (55% slow) and hard ones (69% slow at 17 m/s or more). With foresight both nearly vanish. The chase itself (seed 0 play 126) is consistent with his speed (8.2 m/s) and 1.0 s acceleration after a turn. He trails because he ran to a wrong spot, not because the chase logic is slow.
2. **The removed crawl and the infield.** No fault found. The standard run gives GB hit .250 → .252 [.254 → .255]. Balls secured by an infielder within 45 m: hit share .068 → .071 (7,349 vs 7,362 plays). The re-aimed middle-infielder fixture keeps its premise (P3-5). The crawl was not physics, and its removal is right.
3. **Asymmetry rolling vs air.** As built it is not a consistent human limit but one read path (P1-1). The middle ground is one read for all phases that includes the carom, with honest doubt about the padding and the wall angle where it meets the wall (noise on e_n, μ and the normal, carried like the bounce law's tilt). No source measures how well outfielders foresee caroms, and the note's clips do not show what each fielder expected.
4. **Wall contact physics.** Signs are correct. The contact point `n * -r` is the ball's surface toward the wall (n points into the field). Rolling spin ω = ẑ×v/R gives zero speed at the ground contact. At the wall that contact moves down, so friction lifts the ball: 2/7 for no-slip, checked by hand. A backspinning fly meets the wall with its contact moving up and is pushed down: right. `Err(_)` (already leaving) keeps the state. No ball came to rest outside the field in 58,476 stress paths. Open: sustained contact along the curved fence (P2-1), corner lift over a wall at extreme speed (P3-3). Throws use the same `batted_path_dt`, so P2-1 applies to them too. I did not test throws on their own.
5. **Relay re-pin.** Honest in its words, but it hides a rule gap that existed before (P3-1). Small effect.
6. **Video.** The median claim is supported. The 21% tail is not, as stated (P2-3).
7. **Invariants.** No new random draws (no outcome rolls). Agents still reach the wall only through `bb_physics` functions on their own estimates, and the field is known to them. No new crate dependence. Determinism: the full suite (which has the digest and replay tests) passes, and my two runs of the probes gave the same files where the code was the same. Stale text: P3-4.

## Verification

- `cargo test --workspace --no-fail-fast` on `e758220` (cloud, 4 CPUs): **655 passed, 0 failed, 4 ignored**.
- Standard run on `e758220` (sim-cli built without Rerun): seed 0 runs 3.47, GB .252, LD .637, FB .079; seed 1000 runs 3.56, GB .255, LD .622, FB .082; no rules warnings. **Equal to the claimed numbers.**
- `wall_review` (300 games, seeds 0-299) on main, branch, and branch + foresight trial; `wall_stress` on main and branch; `wall_trace` on seed 0 play 126 and seed 126 play 15.
- `extra_base_rates` on the branch, seeds 0-599 (four runs of 150): singles/doubles/triples/home runs 5853 / 1897 / 48 / 1040. Runner from first scores on a double **156/601 = 26.0%** (main 105/509 = 20.6%, MLB 38.1%). First to third on a single 474/2266 = 20.9%. Second to home on a single 625/1152 = 54.3%. No rules warnings. So the final build equals the note's trial build (1896 doubles, 48 triples, 26.0%). Doubles +19% against main's 1596.

## Resolution

Fixed by the builder 2026-12-09 on `claude/project-thread-26212h` (no re-review: the fixes follow the review's own suggestions and are covered by the tests and the reviewer's probes).

- **P1-1 fixed.** The fielder's rolling read (`fly_estimate`, Roll) now goes through `ground::roll_path`: the roll to the wall and its carom by the world's law, the same belief as his in-air read, the snapshot read and the runners'. Result (600 games): doubles 1897 → 1750 (main 1596), triples 58, runner from first on a double 19.6% (main 20.6%, first build 26.0%). So, as the review found, most of the first build's gain was the fielder's wrong read; the wall is not the cause of the runner-from-first gap. Standard run: runs 3.42 [3.39] (main 3.32 [3.41]). Corner/gap pickups at 6.0 s or later 3.6%.
- **P2-1 fixed.** A ball that meets a wall again within `WALL_HOLD_S` 0.05 s [E] of its last carom is held there (level velocity and spin to zero). `wall_stress`: 58,476 paths, 0 left moving, 0 run out of steps, max 25 touches (pinball round the foul walls, each a separate carom); `one -- -63 60 70 35` now ends at rest after 3 touches.
- **P2-2 noted** in the note §6 and physics-spec §9.5: hard caroms depend on the missing warning track and on rolling speeds. Not built.
- **P2-3 done.** The note now says the 19 clips fit a tail of about 5-25%; no tuning to it.
- **P3-1 deferred** as a lead in the note §6 (TASKS.md is at its size cap): compare with the outfielder's pre-pitch spot while the ball is up, then restore the 105 mph fixture.
- **P3-2 fixed.** `wall_contact` takes the play's `BallParams`.
- **P3-3 noted** in the note §6 and physics-spec §9.5 (stress probe only; none in games).
- **P3-4 fixed.** Note §4-5 updated with first-build and after-review columns; agent-models §5.1 says every read now foresees the carom.
- Tests: 655, all pass. One test changed: `an_outfielder_gathers_a_ball_rolling_into_the_corner` now needs at least one gathered ball, not two (with the carom foreseen he meets most wall balls coming back toward him, where there is nothing to gather; the doc comment already said "at least one").
