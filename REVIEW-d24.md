# Review brief: owner rulings Q76–Q80 (PLAN D24) and Q84 (PLAN D25)

You are the independent reviewer (Opus, high effort). You wrote none of this. Read CLAUDE.md, AGENTS.md and docs/cloud.md first. You are in a cloud session: no job queue; run long commands in the background (docs/cloud.md has the times: the full test suite is about 20 min with its build; the standard run under 5 min).

**Branch** `claude/project-thread-bjpn7f`, commits from `6baafeb` (main) to its head. Files: `sim/crates/bb_game/src/live.rs`, `sim/crates/bb_game/src/live/holder.rs`, `sim/crates/bb_agents/src/running.rs`, `analysis/oracle/anticipation_jumps.py`, `docs/agent-models.md` (§5.5 flip, §5.6 pivot gate and no play, §5.7 backups table, §5.10 the jump, §6.1 leads), PLAN D24/D25, observations.md, the ledger row.

## What changed (the rulings are in PLAN.md D24, D25)

1. **Q76** `Sim::no_play_cutoff`, `holder_act`: with no play, an outfielder beyond the dirt throws to a cutoff/relay man in front of him (any base's job) instead of straight to second.
2. **Q79** `holder_act`, `fielder_step` (`jog_in`): an infielder (and the pitcher) with no play trots toward the mound at 3.5 m/s instead of throwing to second or standing.
3. **Q78** `backup_job`: infield row of the backup table (far-side OF behind second first; pitcher behind first with runners on; no extra OF behind the fielder if an OF is chasing).
4. **Q77 (c)** `PIVOT_MIN_P` gate for the pivot's throw to first when no runner from second/third is running (also in `holder.rs`'s continuation); `flip_throw` underhand flip on short force feeds (set-up, speed, release height in `set_up_for`, `throw_speed`, `throw_to`).
5. **Q80** `PRIMARY_LEAD_M` 4.8/5.8/3.8 → 3.1/4.1/2.1 m.
6. **Q84** `jump_from_reads`: the lean is by the evidence (estimate minus the batter's average pull), not the estimate's offset from the fielder's line.

## Questions, ranked by risk

1. **Q79 trot and the end of the play.** Can a trotting holder ever stall a play (never `settled`), e.g. the pitcher holding it, a holder inside the dirt whose runners never calm, a holder trotting while a runner keeps going? Is a runner who breaks during the trot still played (does `holder_act` re-read and throw)? Is `jog_in` cleared on every way he loses the ball (throw, tag, dropped)? Does the trot interfere with a carry or a pivot wait?
2. **Q76 rule.** Is "in front of him" (`no_play_cutoff`: >10 m from him, >10 m nearer home, nearer him than second is) right, and does the throw to a relay man for *third* leave a running batter-runner unplayed? What does the relay man then do (he is an infielder: Q79 trot)? Check a play where a runner is moving when the outfielder lets go (effort, `attempted_out`).
3. **Q77 flip.** Does `flip_throw` agree between the holder's estimate (`throw_race`, `holder_options`, `force_continuation`) and the executed throw? Any case where the flip is chosen for a feed that is not a force feed, or where release at 0.9 m with 15 m/s gives a ball the receiver cannot take (scoop height)? Is `SetUp::pivot` (no early release) right for the flip?
4. **Q77 gate.** `dp_turn_risk_free`: any runner state it misreads (a runner from second already scored or out; a batter-runner overrunning)?
5. **Q84.** Check the arithmetic against the spec and `analysis/oracle/anticipation_jumps.py` independently. Is the base rate (`MEAN_PULL_DEG` per side) the right "average" to subtract? Does leaning everyone in the zone the same way create a new systematic bias (count leans by side over a few hundred plays, as the thread did for play 86: 2B leaned toward second 26/29, SS 28/29 before)?
6. **Q78.** Table order when the pitcher is chasing or covering first; a ball to the right side.
7. **The numbers.** Runs fell from 4.24 [4.24] to about 4.0. The thread attributes most of it to the smaller leads (Q80). Check that with a run of your own (for example the head with only one ruling reverted), not by reproducing the thread's numbers. Look for a planner or movement bug before accepting any drop.

## Invariants (AGENTS.md)

No outcome rolls; agents never read world state (`bb_agents` has no `bb_world`); noise only in `bb_agents::motor`; determinism (`bb_math::m` for transcendental math, no HashMap iteration, RNG only through `KeyedRng`, draw order); no tautological tests; [E] parameters named; specs match code.

## Rules for you

- Verify claims by running tests or probes. Build in the checkout's `sim/target`; a probe build or copied tree uses `CARGO_TARGET_DIR=sim/target/review-probes`.
- Edit no source, test, spec or TASKS file. Commit nothing except your review file.
- Write only `docs/reviews/2026-12-01-opus-d24-review.md`: findings ranked P1–P3, a Verification section, and `## Resolution` set to "Open." Commit it on a new branch `review/d24` from the branch head and push that branch (the cloud machine is not kept). Say in your last message where it is.
