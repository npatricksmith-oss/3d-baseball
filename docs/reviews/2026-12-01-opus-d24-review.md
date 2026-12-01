# Review: owner rulings Q76–Q80 (PLAN D24) and Q84 (PLAN D25)

Reviewer: independent cloud thread (Opus, high effort). I wrote none of this change.
Branch `claude/project-thread-bjpn7f`, `6baafeb..403e0ba`. Brief: `REVIEW-d24.md`.

## Findings

### P1-1. Nine `bb_game` tests fail on the branch head. All nine pass on `6baafeb`.

Workspace on the head: 585 passed, **9 failed**, 4 ignored: 5 in the `bb_game` unit tests, 4 in `bb_game/tests/throw_choices.rs`. The same tests on `6baafeb` (own worktree): all pass (the 5 unit tests; `throw_choices` 40 of 40). So the change causes all nine. The branch is not ready to merge.

| Test | Message | Cause |
|---|---|---|
| `a_close_early_catch_sends_the_standard_moving_lead_back_immediately` | `6.160 m off` | Q80. The fixture check restates the old 4.8 m lead (`live.rs:17161`). |
| `with_two_out_a_runner_does_not_wait_on_a_fly` | `third 3.20 s after contact` | Q80. The hand-worked 3.00 s uses the old big lead (6.4 m). The lead is now 1.7 m shorter: about 0.2 s more. Work the number again from the new lead; do not only widen the bound. |
| `a_retired_cutoff_man_with_no_job_stops` | `case 0: a straight throw to second` | Q76. The right fielder now throws to the first baseman (cutoff to home) with no play. Case 0 must be re-made for the new rule. |
| `carrying_the_ball_to_the_bag_waits_for_no_throw_set_up` | `set_up_for(2, base_pos(1)).set_s` is not 0.77 | Q77 flip. A first baseman 5 m from his bag with the batter forced now gets the flip set-up for a throw to first. Decide if the test still checks the carry (it must), and replace the 0.77 s figure. |
| `the_typical_spin_belief_follows_the_contact_model` | `LA 15°, 105 mph (n 61): backspin median 527 rpm (99% interval 237 to 757), belief 758` | Indirect. The test samples 24 full games; the change alters the games, and the 15° row misses its interval by 1 rpm. The contact model did not change. The test is fragile at this cell; do not tune the belief table. Say in the Resolution how this is settled (for example, more games in the sample). |

Saved-play tests in `throw_choices.rs` (the replayed plays now go another way; I did not find which ruling moves each):

| Test | Message |
|---|---|
| `a_throw_that_goes_by_the_double_cut_sends_the_first_baseman_back_to_first` | `the premise: a throw` (`:1178`) |
| `runner_on_first_the_shortstop_holds_second_while_the_second_baseman_fields_it` | `the premise: the second baseman fields it` (`:470`) |
| `seed_13_play_140_takes_a_sure_lead_force_instead_of_automatic_first` | lead force home chosen, but 0.248 s in hand against the 0.25 s screen (`:126`) |
| `seed_65147_play_10_an_outfielder_takes_a_grounder_through_the_hole_both_left_to_the_other` | `fielder 388 secured it first at (15.1, 45.7)` (`:175`) |

For each, find which ruling changed the play and say if the new play is right. Where the premise is gone, find a new play that holds it; do not drop the check.

### P1-2. Q84: a new one-sided lean. Corner outfielders always lean toward the foul line, away from where they expect the ball.

`jump_from_reads` (`live.rs:3013–3027`) keeps the zone gate on `off` (the estimate against his own line) but takes the side and size of the lean from `evidence` (the estimate against the batter's average, −1.23° for a right-hander). A fielder whose zone lies wholly on one side of the average can then lean only one way. The left fielder's line is −30° and his zone ±25°: every estimate in his zone is pulled more than the average, so `evidence < 0` always, and he always leans toward the left-field line. The right fielder is the mirror image. Each time, the expected ball is on the other side of him (the estimate is between his line and centre).

The branch's own test shows it: right-handed batter, bat read alone, the left fielder expects the ball 17.4° toward centre from his line. Before, he leaned +0.644 toward centre; now −0.419 toward the line (`expect_r[6]`).

I counted leans in 40 games (seed 77) with a trace line in a copy of the code (lean over 0.05 of his speed; "toward the ball" = the same side as `off`):

| Fielder | Before Q84: toward 2nd or centre / away | Before: toward the expected ball | Head: toward 2nd or centre / away | Head: toward the expected ball |
|---|---|---|---|---|
| 2B | 2575 / 0 | 2575 of 2575 | 362 / 724 | 367 of 1086 |
| SS | 2608 / 1 | 2609 of 2609 | 445 / 716 | 459 of 1161 |
| LF | 164 / 0 | 164 of 164 | 0 / 172 | **0 of 172** |
| RF | 173 / 0 | 173 of 173 | 0 / 147 | **0 of 147** |
| CF | 738 / 787 (to RF / to LF) | 1525 of 1525 | 737 / 698 | 1435 of 1435 |

(3B and 1B leaned in 2 plays of 40 games in both builds: the 20° zone about their lines seldom holds the estimate.)

So the play-86 bias (middle infielders toward second on almost every ball) is gone, but a new one comes in: the middle infielders lean away from second 2 times in 3 and away from the ball they expect 2 times in 3, and the corner outfielders lean only toward the line, never toward the ball they expect. A real outfielder who reads "this ball goes toward centre of me" does not step toward the line. This is the "would a real player do this?" test (AGENTS.md), and it is what the brief's question 5 asked about.

The owner's ruling words ("by how far his reads move the expected direction from the batter's average") are met literally. But the owner did not see this consequence. I recommend that the Coordinator puts it to him as a question: what the left fielder does now, and options. For example: (a) as now; (b) the side from `off` (toward the expected ball) and the size from `|evidence|` (no lean with no evidence); (c) lean only when `evidence` and `off` agree. Option (b) removes both biases in this table by construction, but count it again before you claim that.

Arithmetic: correct. I checked the hand-worked numbers independently: (−12.5675 + 1.23) / 27.0518 = −0.4191; prior alone (−1.83 + 1.23) / 41.0 = −0.0146; lead alone (−12.4464 + 1.23) / 27.2486 = −0.4116. `analysis/oracle/anticipation_jumps.py` gives the same values. `MEAN_PULL_DEG` (1.23°, the measured mean of balls in play) is the right "average" for the ruling as written.

### P2-1. No metrics-ledger row.

AGENTS.md: every sim change adds a row to `docs/metrics-ledger.md` (before and after, cause of each movement). The branch has no change to the ledger, although the brief names "the ledger row". Add it with the measured split below.

### P2-2. The run drop is not "mostly the leads". Q80 is about half.

Standard run (2 × 300 games, built without Rerun), my own builds:

| Build | Runs per team-game, seed 0 [1000] | Mean | K% | HR/PA | Rules warnings |
|---|---|---|---|---|---|
| `6baafeb` (ledger; `6206f6f` gave the same, docs/cloud.md) | 4.24 [4.24] | 4.24 | 22.0 [22.0] | 2.99% [2.43%] | none |
| Head | 3.91 [4.04] | 3.98 | 22.2 [22.2] | 2.70% [2.66%] | none |
| Head, Q80 leads put back (4.8/5.8/3.8 m) | 4.10 [4.15] | 4.13 | 21.9 [22.1] | 2.79% [2.59%] | none |
| Head, Q84 put back (lean on `off`) | 4.06 [4.00] | 4.03 | 22.1 [22.3] | 2.81% [2.59%] | none |

So of the 0.26 drop, Q80 is about 0.15, Q84 about 0.05, and about 0.06–0.11 is left for Q76/Q77/Q78/Q79 together. The two seeds of one build differ by up to 0.13, so the smaller parts are near the noise. The ledger row must say this, not "most of it is the leads". I did not find a planner or movement bug behind the drop (no play timeouts in 1,200 games; see P1-2 for the one behaviour fault). Q80's cut makes the runner advance calibration (Q27 fit, agent-models §6.1 "so the advance calibration still holds") no longer true: the spec line was changed, but say in the ledger that the advance rates were not checked again.

### P3-1. Q80: leads off second and third have no source.

Off first, the source is real ([Grantland, Lindbergh, 2015-09-22](https://grantland.com/the-triangle/2015-mlb-statcast-baserunning-data-ichiro-suzuki/): average primary lead 10.20 ft). The 4.1 m and 2.1 m off second and third are the old values less the same 1.7 m. 2.1 m (7 ft) off third is short. The spec says so honestly. Add a TASKS.md line to find a source.

### P3-2. Q77 gate: code and spec say different things.

Spec (§5.6) and the `PIVOT_MIN_P` comment: "no runner from second or third is still **running**". `dp_turn_risk_free` asks only that no such runner is out or has scored. A runner from third who held at third (standing) blocks the low gate. This is safe (the gate stays at 0.3), but the words must agree with the code. Also not covered: a runner from first who beat the feed to second can take third on a missed throw to first. Small; a line in the spec is enough.

### P3-3. Q77 flip: small differences between the estimate and the executed throw.

- `throw_race`'s `direct_time` uses the table built with a release at 1.8 m. The flip leaves at 0.9 m. At 15 m/s over at most 12 m this changes the flight by a few hundredths of a second.
- `flip_throw` compares the flip with the snap throw at `set_s`, not at the earliest (hurried) release. A hurried snap can be quicker than the flip that is chosen.
- A man who trots (Q79) and then throws uses `catch_vel` from the catch, not his trot speed, for `momentum_gain_mps`. This was true before for a man standing.

None of these changes a choice in a way I could see. Note them in TASKS.md.

## Checked and found correct

- **Q79, end of the play.** `settled` needs the holder inside the dirt, the runners calm and `t ≥ ready_at`. The trot goes to the mound, inside the dirt, so the play ends. No `play_timeout` warning in 1,200 games of the head (it is a rules warning, and every report shows `{}`). `jog_in` is cleared at the top of every `holder_act` and in `throw_to`; a held ball leaves the hand only through `throw_to` (the only `Ball::Held` → other change), so no man keeps trotting without the ball. A runner who breaks is played: options are read again each tick, and `best` comes before the trot branch. The trot ends a pivot wait first (`end_pivot_wait`) and gives up a carry (`abandon_carry`). The catcher is left out, as the spec says.
- **Q76, rule.** `no_play_cutoff` needs > 10 m from him, > 10 m nearer home and nearer him than second: each throw goes at least 10 m nearer home, so a chain of relay men cannot loop. With a runner still moving, the throw is at full effort (`no_play_effort`) and the scorer fact says no out was tried. The relay man who gets the ball is an infielder and has his own choice: a play if a runner goes, else the trot. A batter-runner who keeps going is played by the relay man.
- **Q77 flip, the force feed only.** `flip_throw` needs a base point as target, a force pending there, ≤ 12 m, and not a pivot, relay or dive. `set_up_for`, `throw_speed` and `throw_to` all use the same test, so the estimate (`throw_race`, `force_continuation`) and the executed throw agree. The throw is aimed by `solve_throw` from 0.9 m to the catch height, so it arrives at chest height, not at the feet. `SetUp::pivot` (no early release) fits a flip; `PIVOT_SLIDE_DELAY_S` is 0, so `flip_throw`'s own timing matches.
- **Q77 gate, feeder and pivot agree.** The feeder's continuation (`holder.rs`) and the pivot (`holder_act`) both use `dp_turn_risk_free`. A force at third or home always has a live runner from second or third at the feed, so the low gate cannot apply there.
- **Q78.** Table order is as the spec's table. Pitcher chasing or covering first: not free, so the catcher (free only with the bases empty; with runners on he covers home), else the right fielder. A ball to the right side: the far-side man is the left fielder. An outfielder going for an infield ball removes the "behind the fielder" job only.
- **Invariants.** No outcome roll. No new RNG draw (the flip uses the existing throw stream, same draw order). `jump_from_reads` uses `wrap_pi` and no new transcendental math outside `bb_math::m` (`to_radians` is a multiply). No `HashMap`. New [E] values are named constants. `bb_agents` gets only a constant and a test.
- **Tests added.** The five new D24 tests pass and check against things outside the code (plays 58, 73, 89, 97; Statcast lead), not restating it.

## Verification

All on a 4-CPU cloud machine, 2026-12-01.

- `cargo test --workspace` at head `403e0ba`: `bb_game` lib 315 passed, 5 failed, 4 ignored; cargo stopped there. Then `cargo test --workspace --no-fail-fast --exclude bb_game` and `cargo test -p bb_game --tests --no-fail-fast`: 585 passed, 9 failed, 4 ignored in all (P1-1). Every other crate passes.
- At `6baafeb` (own worktree, `CARGO_TARGET_DIR=sim/target/review-probes/basetest`): the five unit tests pass; `--test throw_choices` 40 passed.
- `python3 -m unittest analysis/oracle/test_oracle.py`: OK. `python3 analysis/oracle/anticipation_jumps.py`: values as in P1-2.
- `python3 bin/check-docs.py`: clean except the missing path of this file, which this file fixes.
- Standard runs: three builds (`sim-cli --no-default-features`, `CARGO_TARGET_DIR=sim/target/review-probes/<build>`), seeds 0 and 1000, 300 games each. Two were patched copies of the head in their own worktrees (Q80 leads put back; Q84 put back). Base numbers from the ledger and docs/cloud.md.
- Lean count: copies of the head and of the "Q84 put back" build with one `eprintln!` in `jump_from_reads` behind `BB_JUMP_TRACE`, `sim-cli games --n 40 --seed 77`.
- Edits to source: none in the repository. Probes lived only in throw-away worktrees outside it.

## Resolution

By the author thread, 2026-12-01. Reviewer: Opus, high effort, a separate cloud thread.

- **P1-1, fixed (`024b7f4`).** Unit tests: the early-catch and two-out fly tests are worked again from the tracked leads (the two-out runner's 2.963 s from the 4.7 m big lead and 20.42 m to run, not a wider bound); the retired-cutoff test's case 0 now expects Q76's throw to the cutoff man; the carry test asserts that a 5 m feed to first is a flip and keeps its carry check; the typical-spin test samples 48 games (was 24) with a family-wise bound over its 16 cells (the contact model did not change; the 15°/105 cell is listed for its refit in TASKS.md). Saved plays, each traced in a worktree with one ruling put back:
  - seed 13 play 140 (Q80): the shorter lead off third makes the runner reach home 0.21 s later, so the first baseman now throws home for the force, the go-ahead run (his read p 0.98, 0.248 s in hand; with the old leads second, 0.58 s). A right play; the lead-force check stays, its margin bound is 0.2 s with the reason in the test.
  - The double cut (Q84): the shortstop now knocks the grounder down 56 m out; turned toward left the centre fielder throws to the relay man for third. The premise is now seed 13 play 224 turned 3° (a double cut, the throw to second); it passes on main `6206f6f` too.
  - Shortstop holds second (Q84): at 3° the second baseman no longer reaches the ball; at 4° he fields it 51 m out as before.
  - Through the hole (Q84): the second baseman, no longer leaning toward second, gets to the ball 46 m out, a play a real one makes. Turned 1° toward first it goes through and the right fielder takes it.
  The full suite then passed on the final code (see the merge commit).
- **P1-2, put to the owner as Q85** (options: keep as built, recommended; lean toward where the reads put the ball; lean only when the two agree). The owner answered 2026-12-01: keep as built (every fielder leans the way his reads say, the corner outfielders toward the line on a "pulled" read). No change.
- **P2-1, fixed:** the ledger row of 2026-12-01.
- **P2-2, fixed:** the ledger row and §1 update now give the split (Q80 about 0.15, Q84 about 0.05, Q76–Q79 about 0.06–0.11, near the noise) and say the advance fit no longer holds, with the advance rates measured on the final commit.
- **P3-2, fixed:** spec §5.6 and the code comments now say "still on the bases (out or scored)" and name the runner from first's extra base.
- **P3-1, P3-3, deferred** to TASKS.md (the runner's start; D24 review leftovers).
