# Review: the pitcher's glove starts at his chest after his delivery (pitchers on ground balls)

Reviewer: Opus 5.5, high effort, a separate cloud thread that wrote none of this change. Brief: `REVIEW-pitcher-ground-balls.md`. Branch `claude/project-thread-sqr1ae` at `14382d8`, against main `b3995a6`. Nothing in the branch was edited. All probes ran in scratch worktrees (`git worktree add`) that are not pushed.

## Verdict

The change is correct and it is the right kind of fix. The pitcher no longer gloves hard comebackers that go by MLB pitchers. I found no P1.

- I played every ball in play of 300 games twice, with and without the limit, on the same ball. The plays that the limit removes are hard balls (median 97 mph) at about half a second, mostly at the ground near his feet. A real pitcher plainly does not make most of these plays.
- The change alters nothing else. On every ball where the first fielder is the same with and without the limit, the result is the same (outs and runs, 0 differences in 7,883 ground balls). So it cannot make side grounders into hits. The side-grounder excess that the note reports is real and is older than this change.
- The MLB comparison is fair. Statcast's `hit_location` is the first fielder to touch, deflections included (checked in the play text). I fetched four 2024 weeks and got the author's figures again (pitcher first fielder 7.1% against the author's 6.9% for the season).
- Tests: `cargo test -p bb_game` passes (420 passed, 0 failed, 4 ignored). The same games come out twice.

Two P2s: (1) the pitcher, and his teammates, still plan as if he can glove the ball. He goes for 715 of the 718 balls he now lets by, and sometimes a middle infielder holds back for him. (2) The glove's start point comes from the pitcher's posture at ball release. Contact is about 0.4 s later, so the posture at contact still needs a source. Also, the result moves by about 1.5 points of pitcher share over the plausible range of the two numbers.

## Findings

### P2-1. The pitcher and his teammates do not know that he cannot get his glove there

`pitcher_glove_reaches` is a world-side gate in `try_captures` only. The pitcher's own intercept plan (`intercept_scan` / `scan_from`) and his teammates' estimate of him (`seen_intercept`, `public_rank`) still use his old reach. So he goes for a ball that he cannot glove, and a teammate who judges that the pitcher gets there first can stop.

Measured (scratch, 300 games, seeds 0–299, every ball played three times on the same input: A no limit, B the branch, C the branch with the teammates ignoring the pitcher in `seen_intercept`):

| On the 718 ground balls the pitcher gloved in A and not in B | A | B (branch) | C |
|---|---:|---:|---:|
| Outs per ball | 1.125 | 0.669 | 0.747 |
| Through to an outfielder | 0 | 235 | 185 |
| Pitcher going for it | 715 | 715 | 715 |

Over all 7,883 ground balls: outs per ball 0.833 (A) → 0.792 (B) → 0.798 (C); runs on the play 0.070 → 0.076 → 0.075. C is an upper bound, because there the teammates also ignore him on balls he can field (his share stays 10.0% → 9.9%). So the cost is at most about 50 balls in 300 games that go through to the outfield and about 0.08 outs a team-game. That is small next to the change itself (−0.04 outs per ground ball), but it is a mismatch between the world and the plan.

The fix is legitimate on the agent side: his own glove's limit is his own body, not world state. Put the same chest-start limit into the pitcher's intercept scan (his own plan and his teammates' public estimate of him): a point counts only if his glove can get there by then. Then he does not "own" a ball that he cannot glove, and the middle infielder's general rule (`first_by_own_estimate`) no longer stops for him. It is also fair to defer this with a line in TASKS.md, because the effect is small.

### P2-2. The glove's start point is a posture at release, used at contact

The code and spec say "he is finishing his delivery when the ball is hit". The trunk-angle sources are for other moments: Oi et al. 2019 at maximum internal rotation (a few hundredths of a second after release) and Christoffer et al. 2019 at release and in the follow-through. Contact comes about 0.40–0.45 s after release for a 90–95 mph pitch, and the follow-through ends about 0.35 s after release (the author's own memory note quotes a 1985 film study; not read). So at contact many pitchers are already coming up out of the follow-through. Their glove may be higher than 1.1 m (an upright pitcher's chest is about 0.72 × 1.88 = 1.35 m), or lower if he finishes in a fielding crouch. The step from angles to 1.1 m is the author's own geometry, and I checked it (hip 0.53 H less knee flex, plus 0.19 H of trunk at 45° gives about 1.15 m). It is correct for the release posture.

How much it matters (scratch, seeds 0–99, pitcher first fielder on ground balls, branch values give 9.8%; sim directions, not reweighted):

| Setting | Pitcher first | 0–70 mph | 70–85 | 85–95 | 95+ | Outs per ground ball |
|---|---:|---:|---:|---:|---:|---:|
| No limit | 19.0% | | | | | 0.829–0.832 |
| Branch: 1.1 m, 2.3 m/s | 9.8% | 29.5 | 12.4 | 7.9 | 4.6 | 0.791 |
| 1.0 m | 10.3% | 30.3 | 13.3 | 8.3 | 4.9 | 0.793 |
| 1.3 m | 8.8% | 27.3 | 11.0 | 7.0 | 3.9 | 0.790 |
| 2.0 m/s | 8.8% | 27.6 | 11.0 | 7.0 | 4.0 | 0.789 |
| 3.0 m/s | 11.8% | 30.6 | 15.6 | 10.2 | 5.9 | 0.799 |

So the direction of the result holds over the whole range: the pitcher's share always about halves. The hand speed moves it more than the height does. Two requests: (a) say in the note and the spec that the posture is the release posture and that the posture at contact is not sourced, or measure the glove height at contact from video (the project's video access works in the cloud); (b) put this sensitivity table, or the one the author makes, in the note.

On the hand speed: I could not read Mazyn et al. 2006 here (the open copy at core.ac.uk returns 403, and PubMed asks for cookies). I could confirm only the citation (Motor Control 10(2):143–159, nine catchers, balls at 8.5–19.7 m/s). The arithmetic is consistent: 0.75 m up and 0.21 m forward give a 0.78 m straight line, and 0.78 / 0.335 = 2.3 m/s. The straight-line (chord) speed is the right thing to compare, because the sim measures a straight line. Two reasons why 2.3 m/s is more likely low than high for this use. First, in that study the hand is lifted against gravity, while the pitcher brings his glove down with gravity and with a bend of the trunk and knees. Second, at the fastest balls the catchers were limited by the time left (57% caught); the study did not measure the fastest move a hand can make. The note already says that the down-reach is not sourced. I agree, and the table above shows what a faster hand would do.

### P3-1. The new test does not guard against too much blocking

`a_hard_ground_ball_at_his_feet_gets_by_the_pitcher_finishing_his_delivery` checks that a ball at his feet at 0.5 s gets by, that the shortstop takes it, and that the pitcher takes it at 0.9 s. A wrong limit that blocks the pitcher for every ball until about 0.85 s (for example, a sign error or a wrong start height) passes all three. Add a ball that comes near his glove early, for example at chest height about 0.3 m from him at 0.45 s, which he must take. Otherwise the test is independent enough: its 0.7 s comes from the source's arithmetic, not from the code. With the limit removed it fails, as the author says.

### P3-2. The spec now has two hand speeds

agent-models §5.4 still says "The glove moves toward the predicted ball position at capture time, limited by a hand speed of 6 m/s [E]". The new paragraph says "The hand-speed limit above is built for the pitcher only", but it uses 2.3 m/s. Say that the 6 m/s line is not built (no fielder's hand is limited except the pitcher's) and that it is unsourced. Then the lab's 2.3 m/s is the only figure that has a source.

### P3-3. The limit measures to the centre of the ball, from one point, on both sides

The gate compares the distance from the glove start to the centre of the ball with the hand's travel. It does not count the pocket (the ball only has to come within the rim) or the glove's length beyond the wrist (Mazyn measured the wrist). Both make the limit a little stricter than the source. A ball to his glove side (forehand) and one to his throwing-arm side (backhand, across the body) have the same limit. Each effect is a few tenths of a metre, smaller than the uncertainty in P2-2. Mention it in the spec paragraph; no change needed now.

### P3-4. The limit applies to line drives too

`receiver.is_none()` covers every batted ball, so a liner at his face at 0.4 s is now out of his reach (chest to face about 0.5 m needs 0.47 s). This changes almost nothing today, because the sim pitcher almost never takes a ball in the air: 9 of 13,783 balls launched at 10° or more in A, 8 in B. That near-zero is older than this change. MLB pitchers do snag liners at them. Worth a backlog line to compare the pitcher's share of line drives with Statcast (`bb_type=line_drive`, `hit_location=1`). Lyu et al. 2025's 85% of self-defence with 0.25–0.35 s of movement is a check for this.

### P3-5. The two re-pinned saved-play tests

- `seed_12_play_105_the_pitchers_feed_is_taken_by_the_covering_second_baseman` at 0.7 of the ball's speed still guards its rule. I changed the release rule in scratch: a release at once fails the test, and a release 0.2 s earlier (`at − 0.1` in place of `at + RECEIVE_MARGIN_S`) fails it too. On the branch the test passes.
- `a_comebacker_sends_nobody_out_and_leaves_second_covered` was a regression guard only before (its docstring says that it passes on the first build too). At 0.7 it is the same kind of guard. That is acceptable.

Both docstrings say why the speed was cut and quote the MLB share. That is good.

### P3-6. Smaller points

- The answer to brief question 4 (side grounders): with the author's probe on the branch (seeds 0–149) against the four MLB weeks, ground balls 8–20° off centre hit .265 / .291 in the sim against MLB .169 / .230, and up the middle .330 against .390. The 100+ mph ground balls hit .510 against MLB .441. The note's claim holds, and per ball this change does not touch those balls (above). The run rise (3.56 → 3.85) is the lost pitcher outs (outs per ground ball −0.04, about 0.5 outs a team-game), not the sides.
- After the change the slower balls are still taken by the pitcher more often than in MLB (70–85 mph, MLB-weighted, 9.4% against 5.6% in my rerun). The note says so in §5. The pitcher's start spot (60 ft, not his 54 ft after the stride) and his body's drift to the glove side are not modelled. Both are older than this change.
- `GLOVE_SPEED_MPS` says "a fielder's hand" but is used for the pitcher only. That is fine while P3-2 is fixed in the spec.

## Answers to the brief's questions

1. **Mechanism.** Right, and it is most of the gap at 85+ mph. The removed plays: 718 in 300 games; the ball median 97 mph (10th–90th percentile 81–107); the glove at 0.52 s after contact (0.42–0.68); the ball 0.10 m high (0.04–1.02); 0.72 m to his side (0.20–1.31); the glove short by about 0.24 s (0.06–0.43; from the side distance at his body). Of these, 575 were at or under 0.5 m high. 143 were higher (waist to chest, 0.47 s, 0.8 m to the side): those are the most arguable ones, and a faster hand (3.0 m/s) gives back some of them. The straight line from a point over his centre is a fair first reading (P3-3). The planner gap is P2-1.
2. **Sources.** Arithmetic correct; the paper not readable here; posture timing P2-2; sensitivity in P2-2.
3. **MLB comparison.** Fair. `hit_location` is "Position of first fielder to touch the ball" (Savant CSV docs). In four 2024 weeks, all 23 plays with "deflected by pitcher" have `hit_location` 1; one blank `hit_location` in 6,888 balls. The bunt filter removes 150 of 7,038; all 71 sacrifices have "bunt" in the text. 97% of the MLB ground balls are launched under 10°, the sim's definition. Direction from `hc_x`/`hc_y` is where the ball was fielded, which is near the launch direction for a ground ball. The reweighting by MLB's direction mix is the right comparison because the sim sends twice MLB's share up the middle.
4. **Ground-ball hits .271.** The cause is as the note says (P3-6). The change adds hits only through the lost pitcher plays, 94% of which are within 8° of centre (42 of 718 are wider).
5. **Invariants.** World-side only: `pitcher_glove_reaches` is called only in `try_captures`; no agent code reads it. No new randomness: the gate is a distance test before the glove-placement draw, so the draws keep their order on the balls he still tries (the draw index is `fd.attempts`, which counts only attempts made). The same three games came out the same twice (probe output equal byte for byte). Throws: `receiver.is_none()` lets every throw to the pitcher (a 3-1 feed covering first) through, by construction. A comebacker off another glove is a free ball again, but by then more than about 0.8 s has passed, and the hand can travel 1.3 m or more, so in practice the gate does not bind.
6. **Tests.** P3-1 and P3-5.

## Verification

- Scratch worktree of `14382d8`, built with `CARGO_TARGET_DIR=sim/target/review-probes` (cloud, 4 CPUs, Rust 1.99.1).
- `cargo test -p bb_game`: 420 passed, 0 failed, 4 ignored (unit tests 342 in 451 s; `throw_choices` 40 passed). I did not run the other crates; the branch touches only `bb_game`.
- Determinism: `examples/pitcher_gb_probe 0 3` run twice, outputs equal byte for byte.
- Counterfactual probe (scratch only, not pushed): a thread-local switch in `simulate_live` plays each live ball first with the limit off (A), then with the teammates blind to the pitcher (C), then as the branch (B, which the game goes on with). Each is run on a clone of the rules state, and the probe prints the first fielder, the time, outs, runs, who chased, and the pitcher's first glove attempt (time, height, side distance). Seeds 0–299: 23,926 balls in play, 7,883 ground balls (launch under 10°, within 45° of centre). The pitcher was first fielder on 19.1% (A) and 10.0% (B), the same as the note's 19.6 → 10.8% within the difference in ground-ball definition.
- Sensitivity: the same probe with the start height and hand speed set to 1.0 / 1.3 m and 2.0 / 3.0 m/s, seeds 0–99.
- Mutation of the release rule for `seed_12_play_105…` (scratch): fails with a release at once and with a release 0.2 s earlier; passes as built.
- MLB: four 2024 weeks of Savant ground balls (Apr 15–21, Jun 1–7, Jul 15–21, Sep 1–7; 7,038 balls, 323 games), the author's script run on them with the author's probe output from the branch (seeds 0–149).
- Sources checked: Savant CSV docs ([baseballsavant.mlb.com/csv-docs](https://baseballsavant.mlb.com/csv-docs)) for `hit_location`. Mazyn et al. 2006: citation only (core.ac.uk 403, PubMed blocked).
- Not run: the full workspace test, and the standard run (the note's before/after reports were not rerun; the per-ball probe shows the cause of the change directly).

## Resolution

Fixed or deferred by the author thread (details in the note §6):

- P2-1: deferred with a TASKS line (the pitcher's own scan and his teammates' estimate of him to use the same glove limit). Cost at most about 0.08 outs a team-game; a pitcher going for a ball he cannot glove is realistic, a teammate holding back for him is not.
- P2-2: spec §5.4 and the note now say the posture is at release, the glove height at contact is unsourced, and 2.3 m/s is more likely low; the sensitivity table is in the note §6. The author read Mazyn et al. 2006 in full (Table 2: movement time 335 ± 25 ms at 19.7 m/s, catch 11.4/20; set-up arms relaxed at the side, ball 15 cm above the shoulder).
- P3-1: the test adds a chest-height ball 0.3 m from him at 0.45 s, which he must take.
- P3-2, P3-3: spec text.
- P3-4: TASKS backlog line (pitcher's share of liners vs Statcast).
- P3-5, P3-6: no change needed.

No re-review: the fixes are a test and text; no game changes.
