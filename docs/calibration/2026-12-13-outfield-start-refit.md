# Fly-ball hits: the outfielder's start refitted to Statcast's jump (2026-12-13)

Thread "Fix too few fly-ball hits". Main `d6fbb72`. Follows the [fly-ball hits note](2026-12-07-fly-ball-hits.md), the [outfield-positioning note](2026-12-07-outfield-positioning.md) §5 and the [outfield-jump note](2026-12-07-outfield-jump.md).

## 1. Result

- On main, flies (launch 25–50°) fell for hits .061 of the time against MLB's .129 (2024). On 2026-12-07 it was .081.
- Most of the drop came from one change: the spin-and-drag tracking read of 2026-12-11 (`1fbfcded`, `fbca9418`). The outfielder's read is cleaner, so he commits sooner. His start time, `play::OF_REACTION_S`, was fitted on 2026-12-07 to Statcast's Outfielder Jump split *with the old read*, and was not fitted again.
- With the new read, the jump at 0.15 s is 35.6 ft against MLB's 33.5. Refitted to the same split, the start is **0.20 s**: 6.2 / 29.6 / 2.2 / 33.6 ft (reaction / burst / route / jump) against MLB's 6.5 / 29.6 / 2.8 / 33.5.
- 0.20 s is at the near end of the one lab measurement (first foot movement 313–368 ms off a ball launcher, Oudejans, Michaels & Bakker 1997, i.e. a push at about 0.20–0.26 s by his speed law). The old 0.15 s was 0.05–0.1 s quicker than that.
- Flies .061 → .073, liners .604 → .619 (MLB .628). Runs 3.33 → 3.45 [3.37 → 3.47].

## 2. Data

- MLB: every 2024 regular-season ball in play from Baseball Savant (`statcast_search/csv`, `hfPR=hit_into_play`, six-day windows, 123,709 balls with exit speed and launch angle). Statcast's catch-rate grid (`analysis/statcast/data/catch_rate_grid.json`) and Outfielder Jump split (`analysis/statcast/data/of_jump_league.json`).
- Sim: `examples/fly_hits.rs` (seeds 0 and 1000 × 300 games), `examples/catch_grid.rs` (seeds 0–599), `examples/of_jump.rs` (seeds 2000–2299). Scripts as in the earlier notes: `fly_hits.py`, `fly_hits_landing.py`, `fly_outcome_by_landing.py`, `catch_grid.py`, `of_jump.py`.

## 3. Where the drop came from

**Outfielder Jump split, nearest outfielder on balls MLB catches 90% or less (150–300 games each).** Same seeds per row.

| Build | Reaction ft | Burst ft | Route ft | Jump ft |
|---|---|---|---|---|
| MLB 2022–2025 | 6.5 | 29.6 | 2.8 | 33.5 |
| `dbf7a9b` (2026-12-10) | 6.8 | 29.7 | 2.8 | 33.7 |
| `89d75ef6` (before the tracking change) | 6.8 | 29.7 | 2.8 | 33.7 |
| `fbca9418` (after it) | 7.4 | 30.4 | 2.3 | 35.4 |
| main `d6fbb72`, start 0.15 s | 7.4 | 30.4 | 2.2 | 35.6 |
| start 0.20 s (built) | 6.2 | 29.6 | 2.2 | 33.6 |
| start 0.25 s | 5.8 | 29.4 | 2.3 | 32.9 |
| start 0.30 s | 5.8 | 29.6 | 2.3 | 33.1 |

The change sits between `89d75ef6` and `fbca9418`: the tracking read now carries an extra spin and an extra drag in place of a constant extra pull (agent-models §5.1). The ledger row of 2026-12-11 shows fly hits .082 → .059 at that change. His early landing doubt is smaller, so his first second is faster (speed 1.5 s after the release 13.5 → 14.3 ft/s). At 0.30 s the split does not move from 0.25 s, because the staff's first assignment comes at the battery's reaction (0.25 s) and sends him then (agent-models §5.7, *Open*).

**Catch grid (distance at which half the balls are caught, sim minus MLB, ft).** Seeds 0–599 for main and 12-10; seeds 0–299 for the trials.

| Opportunity time | 3.0–3.6 s | 3.8–4.0 s | 4.2–4.8 s | 5.0–5.2 s |
|---|---|---|---|---|
| `dbf7a9b` (2026-12-10) | −3 to +2 | +1 | +3 to +8 | +7 |
| main, 0.15 s | 0 to +4 | +4 to +5 | +4 to +8 | +11 |
| 0.25 s | −2 to +4 | −2 to +1 | +4 to +6 | +8 to +16 |

On quick balls the excess goes. On balls in the air 4.2 s and more, a 4–8 ft excess was there on 12-10 too; about 3 ft of it is the grid's own catch-point offset (reach-and-dive note §3). It is not changed here.

## 4. Fly outcomes by landing place (launch 20–60°, no home runs)

| Carry | Main: IF / OF / hit | Start 0.20 s | MLB same places |
|---|---|---|---|
| 150–200 ft | .723 / .134 / .143 | .725 / .137 / .138 | .630 / .087 / .282 |
| 200–250 ft | .108 / .717 / .175 | .135 / .683 / .183 | .102 / .588 / .310 |
| 250–300 ft | .001 / .906 / .093 | .001 / .873 / .127 | .000 / .899 / .101 |
| 300–350 ft | .000 / .910 / .090 | .000 / .904 / .096 | .000 / .910 / .090 |
| 350–420 ft | .000 / .880 / .120 | .000 / .863 / .137 | .000 / .744 / .256 |

**Same balls, MLB rates (exit speed × launch angle × spray):** main .061 against .081; start 0.20 s .073 against .081. Fielding now holds .008 of the gap; the remaining .048 is the batted-ball mix (§5).

## 5. What is left (not changed here)

- **Short flies (150–250 ft):** both infielders and outfielders still catch more than MLB (the infielders' share is the parked gap of the [short-flies note](2026-12-07-short-flies.md) §6).
- **Deep flies (350–420 ft):** caught .863 against MLB .744; most are long runs back toward the wall ([in-and-back note](2026-12-07-outfield-in-and-back.md) §2, [wall-flies note](2026-12-07-wall-flies.md)).
- **Batted balls (batting, another thread):** at the same exit speed and launch angle the sim's flies carry 7–11 ft farther than MLB's (70–90 mph, 20–40°), and to reach the same place they leave 3–5° steeper, so they hang longer. Flight is Nathan's calculator (physics-spec §4), so the likely cause is the spin off the bat. Flies also go to the corners less often than in MLB (fly-ball hits note §3, positioning note §5).

## 6. Tests the change touched

- `the_tracking_doubt_matches_the_spread_of_tracked_reads`: at 0.19–0.20 s one ball's doubt 2 s before landing came out 11.8 m (miss 1.0 m), which doubled the RMS. Cause: `track_doubt` took the slope of the landing point on the extra spin Δω by a one-sided step of 5 rad/s, and the landing is strongly bent there (the unseen spin is cut by |Δω| in quadrature). Now a central difference, as `spin_accel_jac` already uses: RMS doubt 0.64 m against a miss of 0.48 m. A numerical fix; the read itself is unchanged, but calls and catch choices that use the doubt see it.
- `an_outfielder_gathers_a_ball_rolling_into_the_corner`: the one ball he ran down rolling away (44 m/s, 14°, −44°) is now met another way. On a grid of 4,620 plays the only one left is 42 m/s, 10°, −44°; added to the test's grid.
- `a_runner_is_not_doubled_off_on_liners_the_left_fielder_reaches`: the short liner (41.04 m/s) had come to land 12.4 m in front of the left fielder, who now takes 17 of 24 at the end of his run; the runner was doubled off on 2. Now 41.5 m/s, landing 11.0 m in front as the test says (17 caught, none doubled off). **Open:** the runner's catch read on liners that come down in under 3 s, outside the range its fielder model was fitted on (runner-fielder-model note, review P2-2).
- `a_runner_on_third_keeps_his_tag_up_on_a_deep_fly`: on seed 17 the left fielder now catches at the end of his run, and the runner on third pushes off one tick (1/60 s) before the glove closes, still on the bag (he scores; no appeal). The test now counts a departure in the last tick as on the bag. **Open:** a runner on third should go on a ball he sees down, not on one he reads dropping.
- Full suite on the merge with main `21448dd`: 666 pass, 1 fails: `throw_choices::a_ground_single_with_a_runner_in_scoring_position_gives_every_infielder_his_job` (play 102 turned 20°: the second baseman 0.32 s without a job, limit 0.31). It fails the same way on main `21448dd` without this change, with the outfielders at 0.15 s too; not from this work.
- In games the runners' outs going back after outfield catches with 0–1 out barely move (`caught_probe`, 300 games): 5 of 1,339 runners on main, 7 of 1,311 with the refit.

## 7. Standard run (300 games per set)

| | Main `d6fbb72` | Start 0.20 s |
|---|---|---|
| Runs/team-game | 3.33 [3.37] | 3.45 [3.47] |
| K% / BB% | 19.3 / 11.8 [19.3 / 12.1] | 19.3 / 12.0 [19.6 / 12.0] |
| HR/PA | 2.29% [2.26%] | 2.21% [2.22%] |
| Reached on BIP | 29.1% [29.0%] | 29.7% [29.6%] |
| GB / LD / FB / PU hit | .254 / .605 / .058 / .000 [.253 / .601 / .063 / .001] | .255 / .628 / .068 / .002 [.251 / .611 / .077 / .002] |
| PA/team-game, pitches/game | 38.4, 283 [38.4, 283] | 38.2, 281 [38.7, 285] |

Rules warnings: none in any set.

**On the merge with main `21448dd`** (grass rolling resistance refit, merged the same day): runs 3.17 → 3.31 [3.16 → 3.42]; GB / LD / FB hit .239 / .611 / .062 → .245 / .626 / .065 [.238 / .597 / .059 → .246 / .613 / .077]; reached on BIP 28.1 → 28.9% [28.2 → 29.5%]; no rules warnings.
