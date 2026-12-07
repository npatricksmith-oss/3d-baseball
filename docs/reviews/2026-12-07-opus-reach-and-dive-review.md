# Review: fielders' reach, stretch and dive sourced; the dive takes 0.5 s (2026-12-07)

Reviewer: Opus, high effort. I wrote none of this change. Branch `claude/project-thread-ri54w4`, head `5f19ba3` (the brief named `708b3db`; the author then restored a test fixture), against main `edeb66a`. Brief: `REVIEW-reach-and-dive.md`.

## Result

No P1. The change is safe to merge for game results: runs and dives move as the author says, and the tests pass at `5f19ba3`. Four P2 findings:

1. The goalkeeper source fits only about one dive in four. Most dives in the game are by a fielder who runs at 5–6 m/s, at a ball nearly straight ahead of him. For these dives, the source does not apply, and the spec's sentence "the running model carries that motion, so the lunge is only the dive's own extension" is not correct (P2-1).
2. The Unreal client still draws the fall in 0.3 s. Its comments say "the sim's lunge takes 0.3 s" (P2-2).
3. The Statcast catch-grid check does not test the dive or the lunge. Also, on line drives, the distance to the catch point and the distance to the landing point differ by 5–13 ft, not by "3 ft at most". Thus the quick-ball rows do not show that the running is the cause (P2-3).
4. Pre-existing, asked in the brief: when the ball is 1 cm past his arm's reach, the glove error almost doubles. His clean-catch chance falls from 99% to 77%. This is not physical (P2-4).

## Findings

### P2-1. The goalkeeper's lunge applies to a dive from a stand to the side. Most dives in the game are forward dives on the run.

**What the source measures.** Monteiro et al. 2022 (PMC9630263) measure the centre of mass from its **lowest point to its highest point**. This is the rising part of a dive at a ball that hangs still in the **upper corner** of the goal (1.6 m up, 3.5 m out). The keepers start from a set stance on the goal line. The paper does not give the time to ball contact or the push duration. The 0.51–0.53 s comes from displacement divided by average speed, and that arithmetic is correct (1.44/2.836 = 0.508 s; 1.679/3.179 = 0.528 s). The text gives the mediolateral means as 1.36 and 1.536 m (by rule) and 1.399 and 1.497 m (by side). The note's "1.30–1.58" does not appear in the text. It can come from the figures; please say so.

The window starts **after** the countermovement, so it does not include time that the sim already counts (reaction, the 0.1 s read holds). It also does not include the keeper's preparatory sink. The sim's lunge clock starts at the first held "must dive" read. Thus, for a set fielder, 0.5 s is at the short end of decision-to-full-layout. The sim also grows the extension linearly from that read (`ext_at`: 3 m/s from the first instant). A body that starts at rest accelerates through the push, so the linear ramp gives too much extension to short, late dives. These two errors go in opposite directions. The size of each is not known. For a dive from a stand to the side, I find the carry fair.

**What the game's dives are.** I wrote a probe (not committed). For each dive, it records the fielder's speed over the last 0.1 s and the angle between his running direction and the line to the ball. Seeds 1000–1299, branch head:

| Who | Dives | Running > 4 m/s, ball within 30° of his run | within 30–45° | Median speed |
|---|---|---|---|---|
| Outfielders | 136 | 72 (53%) | 17 | 6.4 m/s |
| Infielders and pitcher | 472 | 319 (68%) | 88 | 5.7 m/s |

At main the shares are the same (OF 81 of 153; IF 337 of 508). Thus about two dives in three are a fielder who runs at full speed, at a ball almost straight ahead. For these dives:

- The sim runs him at full speed, with steering, up to the capture. On top of that, it gives him up to 1.5 m of extension (mean 0.73 m). A real diver in the air moves ballistically at about his running speed, and his push adds little forward speed. Ficklin et al. 2016 Table 1 (the author's own reach source; PMC6188574) shows this: in a head-first slide the hand is **0.96 m** ahead of the centre of mass, the same as the standing reach. The centre of mass is *slower* than when he runs through (7.63 vs 8.42 m/s). Thus a forward dive on the run gives a low reach and no braking. It does not give 1.5 m more.
- The 0.5 s from a set stance is not the time this dive needs. A running dive starts within about one stride.

This is not new with this change, and the games do not move (see Verification). But the spec and the note now say that the source covers the dive. They should say that it covers only a dive from a stand, or to the side.

**Recommendation.** Keep 0.5 s if the owner agrees. Change the sentence in agent-models §5.3, the note §2 "Limits" and the `DIVE_LUNGE_S` doc: the source covers a dive from a set stance to the side, and most dives in the game are forward dives on the run, where it does not apply. Add a task: model the dive relative to his motion. For example, the extension past his run comes from the push across his line of motion. Along his line of motion, he gets only the laid-out reach (Ficklin 0.96 m) at low height.

### P2-2. The client still draws the dive as a 0.3 s fall.

`client/Source/BaseballClient/BbDirector.h:315,323` (`DiveFallS = 0.3f`, comment "the sim's lunge takes 0.3 s") and `BbPose.h:271` (`DiveFallS = 0.3f`). The sim's body now travels for 0.5 s after the dive starts. Thus the drawn figure is flat on the turf and then slides for about 0.2 s. AGENTS.md says that animation follows the physical track (D4), and that text the change makes untrue must be fixed in the same change. Make both constants follow `DIVE_LUNGE_S` (or fix the comments and log a client task), and check with `-BbDiveShots` (client-check skill). I did not build the client.

Related (not new): the timeline starts the lunge at the capture instant (`out.dives.push((self.t, …))`; `fielder_step` lunges from `t0` = capture). Thus the glove meets the ball while the body is still up to 2.5 m away, and the body arrives 0.5 s later (it was 0.3 s). The longer lunge makes this easier to see.

### P2-3. The Statcast check measures the reach and the running, not the dive. The catch-point-versus-landing gap is larger than the note says.

- **It cannot see this change.** At 600 games, the before and after columns differ by ≤0.5 ft in every row, which is inside the ±2 ft noise. I ran 300 games (seeds 0–299) at the branch head. In the rings within 10 ft of MLB's 50% line, the sim's 377 catches are 313 standing, 44 stretches and 20 dives. Thus the grid checks the standing reach and the running. It does not check `DIVE` or `DIVE_LUNGE_S`. The note's §1 claim "Checked against MLB ... the distance at which half the balls are caught within about 1 m" should not be listed as a check of the dive.
- **Catch point versus landing.** The note says the two definitions "differ by about 3 ft at most" ("comes down the last 1.7 m in less than 0.1 s, about 1 m along the ground"). That is true for high flies, but not for line drives. I used the project's oracle (`analysis/oracle/bbphys.py`, standard air, 2000 rpm backspin, launched at 1 m). The ball is at 1.5 m on its way down this far before its landing point: EV 95 mph/LA 12° (hang 3.0 s, 22° down) **13 ft**; 100/15° 9.6 ft; 95/18° 8.2 ft; 90/22° 6.9 ft; 100/25° 5.4 ft; 100/35° 3.8 ft. The short-time rows (3.2–3.6 s) are liners. There, the definitions differ by more than the sim's −3 to −4 ft offset (my 300-game run: −5.9, −3.2, −3.8). The MLB glossary says that "distance needed" is along the best route to the ball. It does not say where on the ball's path. Thus the sign change with time is not clear evidence that the running is the cause. The jump comparison (29.6 vs 33.6 ft) is the better evidence, and it stands alone.
- **Bins.** Labels as bin centres are correct. Pooled over all times, the counts at 5, 10, 15, 20, 25 ft are 3253, 6377, 9419, 12554, 15619, which is 1 : 1.96 : 2.90 : 3.86 : 4.80. Centres give 1:2:3:4:5. Lower edges give 1:1.67:2.33. Upper edges give 1:3:5. Opportunity time from the release is correct (MLB: "the clock starts at the pitcher's release"). The probe takes the first sample of the pitch flight.
- **Infielders' catches** inflate the sim's rates past the line (+10..+40 ft: 4.5–13.7% vs 0.1–1.2%). This goes in the opposite direction from the short-time shortfall, so it hides some of that shortfall. If Savant excludes these balls, the probe should count only catches by outfielders (catcher 7–9).
- **Jump** is close to like for like (projection toward the landing spot at release + 3 s, plays ≤90% by MLB's cell rate). Statcast measures toward the catch point. On liners this is the same issue as above.

### P2-4. The glove error has a step at the edge of the reach (pre-existing; brief Q3).

`glove_sigma_mult` adds k_dive = 1.0 as soon as he is "extending", and the stretch on his feet counts as extending. For a ball he has watched for some time, with average hands (σ 0.0165 m, pocket 0.06 m), the clean-catch chance is:

| Glove from body | σ mult | Clean catch |
|---|---|---|
| 0.99 m (standing) | 1.12 | 99.5% |
| 1.01 m (stretch) | 2.13 | 77% |
| 1.40 m (full stretch) | 2.57 | 63% |
| 2.50 m (full dive) | 3.80 | 37% |

A lean of 1 cm should not drop him from almost certain to three in four. A continuous term (the extension fraction alone, starting at the reach) is the physical form. Schmidt et al. 1979, which the author cites, gives end-point scatter as a function of the movement's average speed. That law also says that the new, slower lunge (1.5 m in 0.5 s, not 0.3 s) has *less* scatter at full layout, but `K_EXTEND` is not changed. I did not find a source that gives coefficients for a whole-body lunge, so I agree that the terms are unsourced. One more point on the SIS check: position for position, the sim's right fielders catch 68% of the flies they dive for, and SIS's average right fielder catches 54%. The 60%-vs-54% comparison in the doc mixes all outfielders with right fielders. With about 30 right-fielder fly dives in 300 games, the 14 points are about 1.5 standard errors. Say this, and do not call it a match.

### P3

- **P3-1. A fixture slip (fixed at `5f19ba3`).** At `708b3db` the `down_after_dive` ball started at −11 m (meant for `grounder_past_cf`). `a_fielder_down_from_a_dive_grabs_…` failed, and `a_fielder_down_from_a_dive_does_not_dive_again` passed only because the ball never came near him. At `5f19ba3` both pass for the right reason, and the start is back at −3 m. I checked this.
- **P3-2. The stretch's source** is a forward lean with the feet fixed, the arm at shoulder height. An independent check agrees: young adults' forward reach is 0.2076 of height (Age 2015, PMC4312309), which is 0.39 m at 1.86 m. A stretch in the game is often to the side. In one study of young adults with the same method, the side lean is about 0.8 of the forward lean (lateral 19.8 cm vs forward 25 cm, Med Sci Monit 2019, PMC6686713). Also, a moving fielder can take a lunge step, which the test does not allow. Write both limits in the note. No change to the value is necessary.
- **P3-3. The new constant test** (`the_dive_lays_out_as_far_and_as_fast_as_measured_goalkeepers`) checks two constants against the paper's ranges. It is independent of the code (the numbers come from the source), so it is not a tautology. But it does not test behaviour. `a_dive_needs_its_lunge_time` does that. Keep it as a source pin, but call it one in its comment. Its 1.30–1.58 range should match the text means (1.36–1.54) or name the figure.
- **P3-4. The pitcher's chopper test** now passes only with the ball 10% slower. The re-pin is honest, and it is explained. I agree with the author that `PITCHER_RECOVER_S` 0.7 s (unsourced) is the next lead: the lunge clock cannot start before 0.7 s after contact. Pitcher dives: 23 → 19 in 300 games (caught 65 → 68%). Log the recovery time in TASKS.md.
- **P3-5. The outfield ground-ball layout test** passes with 12 of 20 against a threshold of 10, which is a thin margin. If a later change takes it below 10, check first whether the cause is the read hold, not the lunge.
- **P3-6.** The note says "outfielders' dives at flies 58 → 60%". My probe counts "in the air" as before the first bounce (it also counts a ball that a glove touched first) and gets 55 → 60%. The difference is only the definition.

## Verification

- **Tests.** Full workspace at `708b3db` (`cargo test --workspace --no-default-features --no-fail-fast`, debug): 643 passed, 1 failed (`a_fielder_down_from_a_dive_grabs_a_ball_in_reach_and_gets_up_on_time`), 4 ignored. This matches the author's report. At `5f19ba3` (one test-only line changed; source touched): the dive, lunge and grounder-layout tests (9 matched by name, including both `down_after_dive` tests) pass. The ffi frames test and the pitcher chopper test passed in the `708b3db` full run.
- **Dives** (`dive_probe` and my probe, seeds 1000–1299, release): main 661 dives (2.20 a game, 51% caught) → head 608 (2.03, 53%). Infield dives at ground balls 1.54 → 1.43 a game (caught 51 → 52%). Outfielders 0.51 → 0.45 a game. Outfield dives in the air before the bounce 0.217 → 0.200 a game (caught 55 → 60%). Pitcher 0.077 → 0.063. These match the author's figures. I did not check outfield assists after a dive.
- **Catch grid** (`catch_grid`, seeds 0–299, head): the half-caught distance at 3.8–4.2 s is within 1 ft of MLB. At 3.2–3.6 s it is −5.9/−3.2/−3.8 ft. At 4.4–5.0 s it is +2.3 to +4.5 ft. The ring rates match MLB inside the line. The author's 600-game table is reproduced within its ±2 ft noise.
- **Standard run:** not rerun. The author's runs 3.83 → 3.84 [3.81 → 3.83] are within noise, and the dive counts I reproduced agree with the author's.
- **Invariants.** The change edits constants, docs and tests. It adds a diagnostic example and a script. No new randomness, no new RNG purpose, no `HashMap` iteration, no transcendental calls outside `m::`. No agent code reads world state (the probe reads the game's output, as the other probes do). Determinism is not affected.
- **Sources checked.** Monteiro 2022 (window, means, static high ball, from the paper's text), Ficklin 2016 Table 1 (d_REACH HF 0.96 ± 0.09 m, v_COM), Duncan 1990 norm (42.49 cm for men 20–40, through a clinical handout as the author says; independent agreement: PMC4312309), MLB glossary on opportunity time and distance needed. ANSUR II half span: not recomputed.

## Resolution

Author thread, 2026-12-07, on main `edeb66a` → branch with main merged.

- **P2-1 fixed (wording).** `DIVE_LUNGE_S` and `DIVE` docs, agent-models §5.3 and the note §2 now say the goalkeeper source covers a dive from a set stance to the side only; about two dives in three are forward on the run, where it does not apply (with the reviewer's counts and Ficklin's 0.96 m). 0.5 s kept. Modelling the dive relative to his motion is open (note §5).
- **P2-2 deferred.** The cloud cannot build the client (docs/cloud.md). `DiveFallS` 0.3 → `DIVE_LUNGE_S` in `BbDirector.h` and `BbPose.h`, checked with `-BbDiveShots`, is a laptop task (note §5).
- **P2-3 fixed (wording).** Note §1, §3 and agent-models: the Statcast check is a check of the standing reach and the running, not of the dive; liners' catch-point and landing-point distances differ by 5–13 ft, so the short-time rows do not show the cause; the jump is the evidence. Counting only outfielders' catches is open (note §5).
- **P2-4 fixed after the merge (owner chose it, 2026-12-07).** A stretch on his feet now takes the off-balance cost in step with how far he leans past his reach; dives unchanged; new test; note §6. Earlier text: **P2-4 deferred to the owner.** The step at the reach is pre-existing and its fix moves games; asked as a decision. The SIS comparison is now right fielder to right fielder (68% vs 54%, about 1.5 standard errors), not called a match.
- **P3-1** already fixed at `5f19ba3`. **P3-2** limits added to the note §2. **P3-3** the test's comment calls it a source pin; range now the text's means 1.36–1.54 m. **P3-4** recorded in the note §4–§5 (TASKS.md is at its size cap; the leads are in the note §5). **P3-5, P3-6** noted; no change.
