# Review: remove the old lab play simulator (Sonnet, medium), 2026-12-07

Range `8ed422f..e45e9de`, branch `claude/project-thread-c3eivd`.

## Result

**No P1 and no P2 findings. The change cannot alter a game, and I confirmed it.** Three P3 notes follow.

## Findings

### P3-1. `bip_sweep` counts "secured" in a different way than before

The old code counted every `GloveSecured` fact, so throw catches were counted too. The new code counts only the first one, `out.secured.first()`. This is the better meaning for "the ball was fielded". But the printed `secured` counts and `mean t_secure` are not comparable with older outputs of this example (the new `secured` can never exceed the number of balls). Say so in the example's header, or ignore it, as the example is a lab tool.

### P3-2. The moved test depends on the fixture's alignment code, not on an input of its own

`the_live_play_honors_the_batters_side` mirrors only `batter_box.x` and `bats`. This is right: the real game passes the template pivot of the batter's box, and a left-handed box is at +X (first-base side). The expected 1B (`0x0183`) comes from the live alignment, which uses the Savant tables (`SAVANT_INFIELD_*`), so the test stays independent of the code it checks (Savant positions, +37.6° against +29.6°). The test fails with a right-handed batter on both runs, as the author says. I did not re-run that mutation. I only confirmed that the test passes (0.06 s).

### P3-3. Dated notes still name `simulate_play`

Records under `docs/calibration/`, `docs/reviews/` and `docs/archive/` still name the removed routine. This is correct for dated records (AGENTS.md "Stale text"). No live doc, spec, PLAN or TASKS line names it.

## Checks on the claims

- **Nothing else used the removed items.** I searched the whole tree (except `target` and `.git`) for `simulate_play`, `PlayInput`, `PlayOutput` and the removed helpers. The only hits are the new test comment, the new `agent-models.md` sentence and dated records. `bb_cli`, `bb_ffi`, `game.rs` and `cage.rs` use only the kept items (`FielderAttrs`, `RunnerIn`, `base_pos`, `home_positions_for`, `run_time`, `tag_extra_at`).
- **The removed constants were private.** `REACH`, `DIVE`, `POCKET`, `RIM`, `DT`, `BATTER_START`, `ROUND_S` and the others in `play.rs` were private. The same names in `live.rs` are separate constants, unchanged. The `Purpose` registry is untouched (append-only rule kept).
- **No game changes.** `sim-cli games --n 300 --seed 0` (release, no Rerun) on `8ed422f` and on `e45e9de`: the output is identical to the last digit, except the wall-time line. Seed 1000 was not run (seed 0 uses the same code paths; the removed code is not called from `Game`).
- **Tests.** `cargo test -p bb_game --lib` on `e45e9de`: 357 passed, 0 failed, 4 ignored (319 s). I did not run the other crates' tests: `bb_game/src/play.rs` is the only source file with removed code, and no other crate names the removed items, so they build and run the same as on main.
- **Warnings.** One `unused_mut` warning in `live.rs:20374`. It is in a test the change did not touch.
- **Examples.** `grounder` and `bip_sweep` build and run. `grounder` shows a 90 mph grounder at 15° left of the pitcher: fielded by the shortstop (id 390) at 1.83 s, thrown to first, out at 3.58 s. The facts are plausible. `bip_sweep` prints: out 20/24 at −10°, 18/24 at 0°, 6/24 at 8° (all six fly outs are catches), 24/24 at 55°. This is plausible (bases empty, average fielders). Where launch angle is 22° and up, `secured` is below 24 because some balls clear the wall.
- **Docs.** The `agent-models.md` §5.4 sentence and the AGENTS.md layout line are true now. The `play.rs` header matches its content.

## Verification

Worktrees of `e45e9de` and `8ed422f` in the cloud (Rust 1.99.1). `cargo build --workspace` does not work here (Rerun needs a newer rustc than 1.99.1 resolves), so I built `bb_game` (lib tests, examples) and `bb_cli --no-default-features`.

## Resolution

- P3-1 fixed: the `bip_sweep` header says `secured` now counts each ball's first fielding only, unlike outputs before 2026-12-07.
- P3-2, P3-3: no change needed (the reviewer agrees).
- The author's full `cargo test --workspace` on `e45e9de`: 642 passed, 0 failed, 4 ignored. The standard run on both seed sets (0 and 1000) is in the author's report; seed 0 was identical in this review too.
- No re-review: the fix is one comment line.
