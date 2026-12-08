# Review brief: infielders start 0.15 s after contact

Reviewer: Opus, high effort (a sim change that alters games). You wrote none of this change. Write your findings to `/mnt/project-files/reviews/2026-12-08-opus-infield-start-review.md` (P1/P2/P3, then answers to the questions below, then Verification). Edit nothing else.

## What to review

Repository `npatricksmith-oss/3d-baseball`, branch `claude/project-thread-tqb0lu` (head `dc51aca` or later). Main is `6b6ed02` (taken in). The sim change is commit `788382e`, plus the test commits `3d13106` and `7c637bb`; the rest is docs, a probe and the merge of the measure-only branch `claude/project-thread-dhtdr6`. `git diff 6b6ed02...origin/claude/project-thread-tqb0lu`. Read `AGENTS.md` (invariants: determinism, agents never see world state, no outcome rolls, no fudge factors, no tautological tests) and `docs/cloud.md` (how to build and run in the cloud; `cargo test --workspace` takes ~20 min, run it in the background).

The change:
- `play::IF_REACTION_S` = 0.15 s for 1B, 2B, 3B, SS (was 0.25 s). Source: Kasai, Tawa, Eda & Matsunaga 1970 (force-plate onset at shortstop, live batting, experts mean 0.140 s, novices 0.259 s). `play::BATTERY_REACTION_S` = 0.25 s for P and C, unchanged. Outfielders keep `OF_REACTION_S` 0.15 s.
- `live.rs` `simulate_live_inner`: the staff's first assignment (`assign()`: everyone's read and decision, cover/relay/backup tables) now comes at the LATEST reaction among fielders 0-5 (was the earliest), so the pitcher and catcher never decide before their own reaction (the outfield-jump review's P1-1, carried on). Any fielder (was only outfielders) who reacts before that reads alone and goes if he decides Go (`first_read_alone`); other decisions (cover second, 1B stay) wait for the assignment.
- Spec: `docs/agent-models.md` §5.7 "When each man first reads the ball".
- Tests: one lab test (`intercept_finds_a_grounder_passing_between_scan_samples`) pins the 0.25 s its figures assume. Nine frozen-play tests in `tests/throw_choices.rs` replay with the old infield start (`old_if_start`); four were traced (note §6), five were not. `home_run_trot.rs` pole home run re-found (seed 1 play 82).
- Note: `docs/calibration/2026-12-07-infield-start.md` (§1-§5 measure-only work, §6 built). Ledger row in `docs/metrics-ledger.md`.

Claimed numbers (300 games each, seeds 0 [1000]): own branch from `4df987f`: runs 4.01 → 3.48 [3.85 → 3.52]; GB hit .284 → .251 [.287 → .252]. Merged with `6b6ed02`: runs 3.75 → 3.49 [3.86 → 3.54]; GB hit .278 → .249 [.285 → .255]. All tests pass on `7c637bb` (648+).

## Questions

1. Is Kasai 1970's force-onset time the right stand-in for the sim's push start (the movement law's start), given the softball pitch and college players? Is the sim's first visible movement after a 0.15 s push consistent with Statcast's 2015 first-step plays?
2. The assignment at the latest of six reactions: any case where a man decides or acts on the ball before his own reaction? Any play where an infielder going alone at 0.15 s, before the tables exist, leaves a base uncovered longer than before (coverage trace, `examples/coverage_trace.rs`)?
3. The five untraced frozen plays: premise lost, or a fault hidden by the old start? In particular seed 13 play 140 (home force with 0.15 s in hand) and seed 106 play 191 (third baseman stands still after a first read 11 m short of a foul pop: is that planner behaviour a real player's mistake?).
4. Runs fall ~0.3 a game: is any of that from a fault (double plays, forces, infield hits, throws) rather than more ground balls fielded? Double plays were already 13% vs MLB 9.8%.
5. Invariants: determinism, isolation of private state (the `isolation_*` tests), no outcome rolls.
