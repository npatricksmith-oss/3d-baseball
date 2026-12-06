# Review brief: runners caught off second on ground balls

You are an independent reviewer. You wrote none of this change. Read AGENTS.md first: its invariants (no outcome rolls, agents never see world state, determinism, specs before code, no tautological tests) are the main checks.

**Branch:** `claude/project-thread-kxqhdg`. This review covers commits `ae6eca9..HEAD` only (the rundown before it was reviewed already). Diff: `git diff ae6eca9 HEAD -- sim docs analysis`.
**Files:** `sim/crates/bb_game/src/live.rs` (logic and tests), `sim/crates/bb_game/tests/throw_choices.rs` (one fixture turned), `docs/agent-models.md` §6.3–§6.4, `docs/calibration/2026-12-06-caught-runners.md` (note: numbers, sources, MLB counts), `analysis/retrosheet/runner_on_second_grounders.py` (MLB count), `sim/crates/bb_game/examples/caught_probe.rs` (diagnostic).

## What changed

1. **First read at 0.25 s.** With 0–1 out, existing runners first read the batted ball `RUNNER_CONTACT_REACT_S` (0.25 s) after contact instead of `RUNNER_READ_DELAY_S` (0.5 s, unsourced). `RUNNER_READ_DELAY_S` stays only for watching a throw from a base.
2. **Wait for the throw on a ball in front.** `with_expected_play` returns the straight throw to his base while the ball is not thrown and the fielding point is `in_front_of_runner` (in the infield, and x ≤ 0 or no deeper than the rubber). Source: Roberts, *Baserunning*, as quoted in the note.
3. **Intercept read every tick.** `believed_field_intercept` steps by `DT` instead of 0.15 s.
4. **Trapped runner.** In `runner_relook`, safe at neither base, he goes to the base with the better margin unless a fielder holding the ball stands within `RECEIVE_REACH` of it (was: under 5% at both, away from the ball).

## Questions, ranked by risk

1. **Visibility.** `in_front_of_runner(at)` uses the runner's own believed fielding point (`pickup_time_to`) or the holder's observed position (`ball_time_to`). The trapped rule reads `self.f[by].pos` of the holder. Is any of this world truth a runner could not see? Run the isolation tests.
2. **Side effects of the 0.25 s read.** It applies to every batted ball, flies and liners included. Look for worse decisions on liners and flies (doubled off, going on catches), with the probe: `cargo run --release -p bb_game --example caught_probe -- 300 1000` (stderr lines `out_back`, `out_ahead`, `TIMEOUT`); compare with `ae6eca9`. Use a separate target dir for the old build (stale binaries: touch sources).
3. **Is the front/behind line right?** Balls to the pitcher, slow rollers the catcher or first baseman field in front of the plate, and balls to the second baseman on the left of second base. Would a real runner on first or third behave sensibly under the same rule (it applies to every runner)?
4. **Trapped exception.** Does `held_at` send a runner into a worse spot, e.g. a fielder standing near a bag without having secured it, or at home?
5. **Tests.** `the_runners_read_finds_the_pitcher_on_a_comebacker`, `a_runner_on_second_waits_for_the_throw_only_on_a_ball_in_front_of_him`, and the edited `an_early_bounce_does_not_skip_the_contact_read` and `a_runner_from_first_passing_second_keeps_the_first_baseman_at_first` (9° turn). Independent? Do the new ones fail on `ae6eca9`?
6. **Spec match** with agent-models §6.3 "Read at contact", "A ball in front of him", §6.4 "Looking again".

## How to work

- Verify by running tests or probes. Build in the checkout's `sim/target`; a second build uses `CARGO_TARGET_DIR=sim/target/review-probes`.
- `cargo test --workspace` takes about 20 minutes on a cloud machine: run it in the background. Single tests: `cargo test -p bb_game --lib -- <name>`.
- Edit no source, test, spec or TASKS file; commit nothing except your review file.
- Write only `docs/reviews/2026-12-06-opus-caught-runners-review.md`, with findings ranked P1–P3, a Verification section, and `## Resolution` set to "Open." Your thread can push only its own branch: commit the file there, push it, and give the branch and commit in your reply.
