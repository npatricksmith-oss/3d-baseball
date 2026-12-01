# Review brief: a tag at home takes 0.55 s (owner Q86)

You are an independent reviewer. You wrote none of this. Read AGENTS.md and docs/cloud.md first (cloud: no job queue; run long commands in the background; build probes with `CARGO_TARGET_DIR=sim/target/review-probes`).

**Branch** `claude/project-thread-i58wct`, commits `6f7a5c7..HEAD` (main is `f1b8922`, which holds only the diagnosis note). Files: `sim/crates/bb_game/src/play.rs` (`HOME_TAG_EXTRA_S`, `tag_extra_at`), `sim/crates/bb_game/src/live.rs` (world tag, runner beliefs, holder estimate, new test `a_tag_at_home_takes_longer_than_a_tag_at_third`), `sim/crates/bb_game/src/live/holder.rs`, PLAN.md D26, docs/agent-models.md §6.4, docs/metrics-ledger.md (new row), docs/calibration/2026-12-01-extra-base-race.md, TASKS.md.

**The change.** A tag on a runner going home lands `tag_apply_s` + 0.30 s after the tagger secures the ball. Runners' beliefs (race, relook, tag-up, hopeless-tag) and the holder's tag-option estimates at home add the same. Owner decision Q86 (option 1 of the note's §4).

## Questions, by risk

1. **World and beliefs agree?** The world adds the extra when the runner's `goal == 4`; the beliefs add it when the base raced for is 4. Find any case where they differ in a way that matters: a runner retreating to third tagged near home, a rundown stand-in between third and home, a runner past home's line, the batter-runner, a pitcher covering home, a runner whose goal flips during the tag window. Also: is any tag estimate at home left without the extra (search `typical_tag_s`, `tag_apply_s`, and any other hard-coded tag time; the outfielder's planned base `outfield_round_base`, `throw_race`, `quickest_home_with_tag`)?
2. **Determinism and invariants.** No new randomness; agents still see no world state (the extra is league knowledge, a constant). Check D1 (no outcome rolls) and that `bb_agents` is untouched.
3. **The headline mechanism, tested by a run the author did not make.** The note claims time added only at home leaves first to third unchanged while second to home rises, and that a 0.3 s slower outfield catch-to-release instead overshoots first to third. Reproduce the "as built" side on a seed set the author did not use (e.g. `runner_timing 150 1000`, or `--seed 1000` style ranges) and say whether the claims hold.
4. **The doubles explanation (note §5).** First to home on a double rose 57.7% → 65.5% (MLB 38%). The author says it is the batter-runner stopping at first on balls at the wall, so the sim's doubles are only the deepest balls, with no throw home. Check this with your own probe: depth of scorer's doubles and singles with a runner on first, throws home on those doubles, and whether the home tag changed any race that had a throw home.
5. **Tests.** Is the new test independent of the implementation (not a restatement)? Do existing tests that build a play at home (`quickest_home_with_tag`, around the tests that use `sim.f[1].a.tag_apply_s`) still check what they claim?
6. **Docs.** Stale text: any spec line, comment or figure the change made untrue (agent-models §6.3–§6.4, tag-up note references, the ledger §1 line).

## Rules for you

- Verify claims by running tests or probes. Do not edit any source, test, spec or TASKS file, and commit nothing except your review file if your thread's instructions say to push it; otherwise report its content.
- Write only `docs/reviews/2026-12-01-opus-home-tag-review.md`, with findings ranked P1–P3, a Verification section, and `## Resolution` set to "Open."
