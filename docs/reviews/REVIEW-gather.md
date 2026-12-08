# Review brief: outfielder gathers a slow ball in the corner

Reviewer: Opus, high effort (a sim change that alters games). You wrote none of this change. Write your findings to `/mnt/project-files/reviews/2026-12-08-opus-gather-review.md` (P1/P2/P3, then answers to the questions below, then Verification). Edit nothing else.

## What to review

Repository `npatricksmith-oss/3d-baseball`, branch `claude/project-thread-g6pnrh` (head `38d9fd4` or later). Main is `19cb21b` (taken in at `16bfa96`). The sim change is in `sim/crates/bb_game/src/live.rs` (commits after `16bfa96`): `git diff 19cb21b...origin/claude/project-thread-g6pnrh -- sim`. Read `AGENTS.md` (invariants: determinism, agents never see world state, no outcome rolls, no fudge factors, no tautological tests) and `docs/cloud.md` (`cargo test --workspace --release --no-fail-fast` takes ~15 min; run it in the background).

Background: after the outfield-spots merge the runner from first scores on a double 27.5% (MLB 38.1%). MLB highlight clips (note `docs/calibration/2026-12-08-double-race-home.md` §1-§5) show the runner's time home is right, but MLB outfielders pick up corner doubles ~0.5-0.7 s later than matched sim plays; on video the fielder is nearly stopped and low when he gloves the ball (0.3-0.7 s from reaching the ball's path to the secure). No published source on this was found.

The change (spec: `docs/agent-models.md` §5.2 "The gather"; note §6):
- `move_fielders`: each tick, an outfielder chasing a ball on the ground (not still in the air since contact, not down from a dive) that is slower than `GATHER_BALL_MAX_MPS` 5 m/s and not coming at him within `GATHER_CHARGE_DEG` 45° gets `fd.gather = Some((ball pos, ball vel))`, seen directly (world ball state, in `bb_game`, as the existing "close to a slow ball, a chaser simply goes to it" rule).
- `gather_step` wraps `fielder_step`: speed at most (ball speed away from him) + √(`GATHER_MPS`² + 2·BRAKE·(d − REACH)); above it he brakes at BRAKE keeping his heading. `GATHER_MPS` 1.5 m/s [E, video].
- `fd.gather_away`: decided when the ball first comes within `GATHER_NEAR_M` 3 m: ball moving away from him by more than `GATHER_AWAY_DEG` 100°, or at rest (< 0.5 m/s). Only then `try_captures` holds the take until his speed against the ball is ≤ `GATHER_MPS` + `GATHER_TOL_MPS` (0.5). (A first build held every gathered ball; on balls passing beside him he ran past and came back, 1.4-1.8 s lost.)
- The plan (approach), teammates and runners do not know the gather.
- Test: `an_outfielder_gathers_a_ball_rolling_into_the_corner` (old-vs-new with a `NO_GATHER` switch).

Claimed numbers: 649 tests pass. Standard run (300 games, seeds 0 [1000]): runs 3.47 → 3.46 [3.50 → 3.54], hit rates level. 600 games (seeds 0-599, `examples/runner_rates`, `corner_pickup_probe`, `batter_race_probe`): runner from first scores on a double 27.5 → 29.7%; corner pickups (80-105 m, ≥35°) median 5.10 → 5.25 s, fielder's speed at the take 3.8 → 2.8 m/s; 12 MLB clips minus matched sim pickup median 0.46 → 0.44 s, mean 0.65 → 0.52 s.

## Questions

1. Is a tick-level rule that reads the true ball (not the fielder's belief) acceptable here (AGENTS invariant 2 concerns `bb_agents`; precedent in `replan_chasers`)? Any way a gathering fielder now loses a ball he used to get (ball let by, a second chase, a teammate taking over), in game data, not only the test?
2. The 45° / 100° / 3 m / 5 m/s thresholds are unsourced [E]. Do any of them create odd behaviour (e.g. a gather started then a charge, a fielder slowing for a ball that then speeds up off the wall)?
3. The effect is small (+2 pts, about one standard error). Is the measurement sound, and is the remaining gap better explained by the fielder's run (MLB fielders reach the ball path at 5.8-6.2 s after 30-33 m runs vs the sim's ~5.1-5.3 s) or by the bases-empty clips lacking hustle?
4. Does the gather change infield-hit, single, or triple rates, or throw choices, in ways the standard run hides?
5. Invariants: determinism (same seed, same game), isolation tests, no outcome rolls.

## Added: runners drawn on a curve round a base (commits 7f8b1d3, 0b79b09)

Owner asked (2026-12-08) that runners round the bases and not run point to point. The runner's time was already fitted with a speed cap through the bag (`ROUND_RADIUS_M` 3.2 m, 4.7 m/s); only his drawn position was straight. Now `runner_pos` adds `round_offset(s, wide)`: a 3.2 m circle through the bag, 0.94 m outside the lines, swing out/in over `WIDE_SPAN_M` 6 m [E, coaching only]; weight `wide` blends at `WIDE_RATE` 2/s while he goes on past the nearest base. Timing unchanged; standard run summary identical. Test `a_runner_rounding_a_base_swings_out_and_crosses_the_bag`. 650 tests pass on 7f8b1d3.

6. Can the blend jump the drawn runner sideways when his goal changes near a bag, and does the offset change any tag play (tags use `runner_pos`)? Should the drawn way's extra ~0.5 m a base be charged in time (refit of `ROUND_RADIUS_M`)?
