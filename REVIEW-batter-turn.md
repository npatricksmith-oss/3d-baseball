# Review brief: the batter-runner's turn at first

You are an independent reviewer. You wrote none of this. Read CLAUDE.md, AGENTS.md and docs/cloud.md first (the cloud rules apply: no job queue; run long commands in the background, build with `CARGO_TARGET_DIR=sim/target/review-probes` for any probe or copied tree).

**Change.** Branch `claude/project-thread-od1smq`, `de10404..HEAD` (main is `de10404`). Code: `sim/crates/bb_game/src/live.rs` (look for `TURN_M`, `turn_s`, `turn_blocked`, `turn_depth`, `base_stood_on_ahead`, `runner_ahead_returning_to_first`, and the `through` clause in `base_uncleared_ahead`); tests: three `a_batter_runner_*` tests in `live.rs`, the premise change in `sim/crates/bb_game/tests/throw_choices.rs` (3° → 4°). Docs: agent-models §6.2 "the turn at first", note `docs/calibration/2026-12-01-extra-base-race.md` §6, ledger row.

**Claim.** Before, a batter-runner who reached first while the runner ahead had not cleared second ran through the bag and lost second; now, on a ball beyond the infield that has come down, he rounds first to a turn only as deep as he can get back from, and decides again from there. First to home on a double 65.5% → 50.8% (MLB 38%); doubles +8%; batter-runners tagged out 97 → 119 per 300 games; first to third on a single 29.8% → 24.4%.

**Questions, by risk.**
1. Invariants (AGENTS.md): no outcome rolls; agents never read world truth. Does `turn_depth`, the turn's relook trigger or the `through` clause read anything a runner could not see (other runners' private goals, the true ball)? `ball_at(self.t)` is used to judge the ball beyond the infield and `no_catch_at` for "it has come down": are those public?
2. Can the turn leave a runner stuck (play never settles, a `play_timeout`), e.g. turn_blocked with a runner ahead who neither clears nor stands on second, or a turn with no further secure/release? Look for such plays in games, not only in the fixtures.
3. Interaction with existing runner logic: `settle_guard`, `runner_yields`, `return_crowded`, `turned_back` (deliberately not set when a turn ends), dives back, the rules' overrun protection (a turn is an attempt toward second: he must be liable to a tag; an overrun must not be judged on a turn). Is there any path where the turn and the overrun both act, or where `turn_s` survives a goal change?
4. The 22 extra batter-runner outs: are they believable decisions (a real batter would have tried) or a mechanism bug? Trace a few on your own probe.
5. The headline mechanism: confirm on games the author did not run (e.g. seeds 1000–1299 with `extra_base_rates`, which now takes `-- <games> <first seed>`) that first to home on a double falls and doubles rise, and that the change in first to third on singles comes from deep singles becoming doubles, not from a change to the runner from first's decisions.
6. Do the new tests fail on main (they should), and do they test something independent of the implementation?

**Rules.** Edit no source, test, spec or TASKS file; commit nothing. Write only `docs/reviews/2026-12-01-opus-batter-turn-review.md`: findings ranked P1–P3, a Verification section (what you ran and saw), and `## Resolution` set to "Open."
