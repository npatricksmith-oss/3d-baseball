# Review brief: the rundown (Q11) and the runner stopped short of his bag

You are an independent reviewer. You wrote none of this change. Read AGENTS.md first: its invariants (no outcome rolls, agents never see world state, determinism, specs before code, no tautological tests) are the main checks.

**Branch:** `claude/project-thread-kxqhdg`, commits `origin/main` (3791f4f) .. branch head. Diff: `git diff 3791f4f...HEAD`.
**Files:** `sim/crates/bb_game/src/live.rs` (all logic and tests), `docs/agent-models.md` §6.3–§6.4 (spec, "The rundown"), `sim/crates/bb_game/examples/rundown_probe.rs` (diagnostic), `docs/calibration/2026-12-06-rundown.md` (note with numbers and sources).

## What changed

1. **Runner stopped short of his bag.** In `move_runners`, a runner at rest within 1e-6 m of the base he is going to was frozen there without a `BaseTouched`; the rules engine held him between bases and the play ran to its time limit (seed 176 play 13 on main d3ee642). Now he is put on the bag and touches it.
2. **The rundown.** A runner caught between two bases by the man with the ball:
   - `rundown_look`, `mark_rundowns`: when a runner is in a rundown, from what everyone sees (holder on the runner's line, running at him).
   - `rundown_option`: the holder's estimate that the runner is trapped (ball beats him to both bases; a base the holder stands in the way of counts as reached by the ball), with the value it replaces among the base throws. `holder_act` takes it when it beats every other option.
   - `rundown_act`: run at the runner with the ball (`chase_runner`, `fielder_step`); if he can catch him (`rundown_chase_catches`) keep running; else throw to the man covering the far base when the throw puts the runner out on its own (`rundown_throw_outs`); after the throw, cover the near base.
   - `rundown_jobs`: men covering the two bases stand 9 ft in front of their bags, except the holder, the receiver of a throw in the air, and a man the holder called to his bag.
   - `runner_relook`: in a rundown, no turn limit (`MAX_TURNS` applies only outside a rundown) and he reacts to a release after his reaction time.

## Questions, ranked by risk

1. **Visibility (AGENTS invariant 2 and the isolation harness).** Does any rundown decision read a teammate's private choice or the world's truth that the deciding agent could not see? Check `rundown_option`/`rundown_act` (uses `self.seen(by, i)` for the receiver; runner position and velocity are visible), `mark_rundowns` (shared fact from what everyone sees), `rundown_jobs` (reads `shown_then(by)` for the call; reads `self.f[i].role` for each man's own job). The `iso_check(&sim, "rundown_jobs")` hook is in the main loop. Run the isolation tests.
2. **Endless plays.** Can a rundown loop (throw back and forth, holder and runner circling) until the time limit? Probe: `cargo run --release -p bb_game --example rundown_probe -- 300 0` and `-- 300 1000` (reports "time limit reached"). Try sets the author did not run, e.g. `-- 300 7` and `-- 300 2000`.
3. **Decision quality.** Would a real fielder do this? In particular: the "committed runner" skip (a runner running hard at the base ahead is a tag play, not a rundown); the value rule (a standing runner is run down only when there is no other play); the holder throwing only when the throw alone puts the runner out (Martinez: fewest throws). Look for cases where the rundown takes the ball away from a better play (a force, a runner scoring). `BB_RUNDOWN_TRACE=1` prints when each runner's rundown begins and ends.
4. **Physics of `rundown_throw_outs` and `rundown_chase_catches`.** One-dimensional races along the base line with each man's legs (`run_dist_from`) and the runner braking at `BRAKE`. Are the receiver and runner models right in sign and timing? Note the receiver only moves toward +x (toward where the runner started); is that a fault when the runner has already passed him?
5. **Stuck-play fix.** Is the `on_bag` condition safe for a runner going back to a base (goal below his position), for home (goal 4 sets `scored`), and does it emit at most one `BaseTouched`?
6. **Tests.** Are the new tests independent of the implementation (bounds from the runner's legs, a decision scenario), and do they fail on the old code where they should?
7. **Spec match.** Does the code do what agent-models §6.4 "The rundown" says, and are its [E] parameters named constants?

## How to work

- Verify claims by running tests or probes. Build in the checkout's `sim/target`; a copied tree or a probe build uses `CARGO_TARGET_DIR=sim/target/review-probes`.
- `cargo test --workspace` takes about 20 minutes on a cloud machine: run it in the background. Single tests: `cargo test -p bb_game --lib -- <name>`.
- Edit no source, test, spec or TASKS file, and commit nothing except your review file.
- Write only `docs/reviews/2026-12-06-opus-rundown-review.md`, with findings ranked P1–P3, a Verification section (what you ran and what it gave), and `## Resolution` set to "Open." Your thread can push only its own branch: commit the file there, push it, and give the branch and commit in your reply.
