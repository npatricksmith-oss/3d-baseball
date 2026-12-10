# Typical batted-ball spin refit (2026-12-10)

Branch `claude/project-thread-c5rcl8` from main `2500f5f` (main `ca56564` taken in before the final fit). Follows the runner-fielder-model note §5 ("Not done: the liner carry error"). **The live tables are the fair-ball refit of §8;** §2–§5 describe the first, all-launch fit.

## 1. What was wrong

Fielders and runners fly a ball they see with a *typical spin*: the median backspin of the contact model for that launch angle and exit speed (`SPIN_BACK_RPM`), and a drag-only allowance for the side and gyro spin they cannot see (`SPIN_REST_RPM`), fitted so the median ball in each cell carries as far as it truly does (agent-models §5.1, "The unseen spin"). The tables came from `examples/batted_spin.rs` on 96 games (seeds 0–95) on 2026-11-29.

The runner's first look carried liners too far on average (catch-read note §2; review P2-2). The cause is not a missing piece of physics. The tables were stale:

- `BB_SPIN_CHECK=1 batted_spin <first> <end>` (new mode in the example) reports the live tables' carry miss per cell: the believed flight (table spin) from each ball's own launch, against the ball flown with its own spin, open air.
- On games outside the fit (seeds 1000–1399, four sets of 100 games), every set gave the same signs: 15° liners from 75 to 105 mph carried +0.8 to +2.8 m too far in the median, 25° liners +0.3 to +2.5 m (table, §3).
- The same fit run again on today's games gives a larger unseen-spin allowance for most liner cells (for example 25° at 75 mph 3,396 → 5,368 rpm). The batted-ball mix has moved since 2026-11-29 through many fielding and running changes (the games' flow, counts and base states), and 96 games are few for cells of 30–150 balls.

## 2. Change

- Refit both tables with the existing method (median backspin per cell; unseen spin fitted per cell so the median carry miss is zero; sweeps until no cell moves by 50 rpm: five sweeps) on **400 games, seeds 200–599**. Seeds 100–195 are left out because the tests use them (`the_typical_spin_belief_follows_the_contact_model`, `a_zero_error_first_look_reads_deep_flies_without_bias`).
- A fit on seeds 0–399 gave cells within about 1,000 rpm of this one (largest: 35° at 65 mph, 4,615 against 3,615; 25° at 65 mph 5,401 against 6,151), which is the size of the sampling noise of the small cells.
- No new parameter and no change in method. The doc comment, spec (agent-models §5.1) and this note record the fit.

## 3. Check on games outside the fit (seeds 1000–1399)

Median carry miss of the believed flight against the truth (m; + = believed too far). New: 400 games; mean in brackets (the misses are skewed: a long tail of balls the belief carries too far, so the mean stays above the median by up to 1.6 m).

| Launch | Exit speed | Old tables: median in 4 sets of 100 games | New tables: median (mean) |
|---|---|---|---|
| 5° | 65 mph | −0.5 to −0.1 | −0.2 (−0.2) |
| 5° | 85 mph | −0.8 to −0.6 | −0.7 (−1.2) |
| 5° | 105 mph | −0.2 to +0.1 | −0.1 (−0.4) |
| 15° | 65 mph | −0.9 to −0.3 | −0.1 (+0.5) |
| 15° | 75 mph | +0.8 to +2.6 | +0.0 (+0.7) |
| 15° | 85 mph | +1.2 to +2.0 | +0.2 (+0.8) |
| 15° | 95 mph | +1.5 to +1.9 | −0.6 (+0.0) |
| 15° | 105 mph | +1.7 to +2.8 | +0.5 (+1.6) |
| 25° | 65 mph | −1.9 to −0.2 | +0.1 (+0.3) |
| 25° | 75 mph | +1.3 to +2.5 | −0.3 (+0.0) |
| 25° | 85 mph | +0.3 to +2.0 | −1.0 (+0.2) |
| 25° | 95 mph | +0.8 to +2.5 | +0.0 (+1.4) |
| 25° | 105 mph | +0.6 to +2.3 | +0.2 (+1.4) |
| 35° | 65 mph | −0.3 to +0.0 | +0.7 (+0.9) |
| 35° | 85 mph | −0.4 to +0.9 | −0.9 (−0.4) |
| 35° | 95 mph | +0.3 to +1.2 | +0.1 (+0.9) |
| 35° | 105 mph | −1.0 to −0.5 | +0.1 (+1.0) |
| 45° | 85 mph | −0.5 to +0.1 | −0.4 (−0.5) |
| 45° | 95 mph | −0.7 to −0.3 | +0.2 (+0.4) |
| 45° | 105 mph | −1.3 to −1.1 | −0.3 (−0.1) |

Every cell's median is now within 1.0 m. The 5° row has no unseen spin (the fit drives it to zero and the ball still falls a little short); it is unchanged.

The fit keeps the median, not the mean, as before. A mean fit would make the believed ball fall short on most balls to pay for the long tail. Not changed here.

## 4. Runner's first look (score probe, 300 games, seed 1000)

The runner's typical-spin projection at his first look, from the ball's true state, against where the ball truly lands; along the line from home (m, median (mean)); `score_probe` from `/mnt/project-files/scripts/runner-fielder-model/`.

| Launch | Main `2500f5f` | Branch |
|---|---|---|
| 10–15° | +0.5 (+1.2) | +0.2 (+0.7) |
| 15–20° | +0.8 (+1.7) | −0.1 (+0.5) |
| 20–25° | 0.0 (+1.0) | −0.4 (−0.3) |
| 25–35° | −0.6 (−0.4) | −1.4 (−1.1) |
| 35–50° | −1.3 (−1.3) | −1.3 (−1.3) |

The liner over-carry is gone (about 1 m less). Flies at his first look read 1.3–1.4 m short on both; the launch check in §3 is near zero for those cells, so the cause is elsewhere in the first look; not traced here.

His catch guess is not better or worse: Brier score at the first look (balls in the field) all .096 → .097, liners .146 → .148, flies .081 → .079. The liner carry error was small against the doubt the catch guess already allows.

## 5. Games

Standard run (300 games each): runs 3.39 → 3.39 [3.46 → 3.54]; PA/team-game 38.0 → 38.4 [38.4 → 38.7]; K% 19.6 → 19.4 [19.5 → 19.5]; BB% 11.8 → 11.8 [12.0 → 12.1]; HR/PA 2.22 → 2.22% [2.38 → 2.35%]; GB .251 → .253 [.249 → .252]; LD .626 → .628 [.612 → .612]; FB .081 → .083 [.092 → .089]; PU .004 → .005 [.003 → .003]; no rules warnings. Within noise (the second set's +0.08 runs comes with 0.3 more PA per team-game).

`runner_rates`, 1,800 games (600 from seed 0 and 1,200 from seed 600), main → branch: runner from first scores on a double 31.6 → 31.2% (out 3.0 → 3.0%), by outs 19.7 / 23.8 / 45.0 → 21.0 / 24.0 / 42.3; first to third 23.3 → 23.3%; second to home 58.3 → 58.2%; tag from third 0 / 1 out 74.4 / 77.1 → 73.1 / 78.6%; outs after a catch 0.034 → 0.035 per team-game. `catch_outs`, 1,200 games from seed 0: outs after a catch 80 → 83 (runner from second on liners, 0–1 out: 38 → 39; R2 tags to third 27.3 / 21.7% → 28.5 / 21.6%). All within noise.

## 6. Tests

All 658 tests ran; 653 passed. The five that failed are fixed plays or fixed balls whose premise moved with the fielders' new reads (no behaviour fault found):

- `a_runner_who_reads_a_home_run_pulls_up_when_the_fielder_settles_under_it`: the typical ball at 44 m/s now lands at 115.0 m, just past the test's 95–115 m window; now 43.5 m/s.
- `an_outfielder_gathers_a_ball_rolling_into_the_corner`: no play in the grid was a ball the left fielder runs down rolling away. On 1,134 plays (field angle −44° to −24°, 24–44 m/s, 2–20°) exactly one is: 44 m/s, 14°, −44°. 14° added to the grid. The gather is now rare in this set; the test still checks the timing bounds on all plays.
- `a_liner_read_in_mid_flight_is_given_its_launch_angle`: bound 3° → 3.5°. The test ball has the table's backspin plus 0–3,000 rpm side spin; the refit's unseen-spin drag for 15–25° liners is about 1,000 rpm larger, so the read puts the launch 0.7–1.1° flat with no side spin and 1.6–3.2° flat at 3,000 rpm (worst 21° at 90 mph, read 17.8°). The old belief's error (6–13° flat) is still checked.
- `a_throw_that_goes_by_the_double_cut_sends_the_first_baseman_back_to_first` (seed 23 play 94): as played, the second baseman now covers first at the release, so first is not empty and the first baseman has no reason to go back. Turned −1° (−1°, −2°, −4°, −6° keep the premise), and a new premise check: nobody covers first at the release.
- `the_relay_man_keeps_the_job_through_the_outfielders_pickup`: seed 63 play 211 lost its premise at every turn from −6° to 6° (an infielder takes the liner, or the third baseman is already the relay man at the pickup). Left out; the other two plays keep the check.

## 7. Open

- Flies 25–50° at the runner's first look read 1.3 m short on main and branch (§4).
- The tables go stale as the games change. `BB_SPIN_CHECK=1` on seeds outside the fit is the check; a refit takes about 17 minutes for 400 games.

## 8. Review fixes (2026-12-10)

Opus review: [2026-12-10-opus-typical-spin-refit-review.md](../reviews/2026-12-10-opus-typical-spin-refit-review.md). No P1.

**P2-1, fixed: fit on balls ruled fair only.** The ±45° launch filter let through 13–30% of balls that later curve foul. These have heavy side spin and the typical spin flies them 2–12 m too far, so the all-launch fit added drag to pay for them and read the fair 25–35° balls 1–3 m short (worse than main). `batted_spin.rs` now keeps only balls with `FairFoulDecided { fair: true }`; default seeds 200–600. Refit on games played on `cf71556` (this branch with main `ca56564` taken in; P3-1). The tables in §2–§5 above are the first, all-launch fit and are replaced. Unseen spin is lower where foul balls were many (25° at 85 mph 5,271 → 3,696 rpm; 35° at 85 mph 5,071 → 3,447).

Check on seeds 1000–1399 (`BB_SPIN_CHECK=1`, now reported for fair and foul balls separately), median (mean), m:

| Launch | 65 mph | 75 mph | 85 mph | 95 mph | 105 mph |
|---|---|---|---|---|---|
| 15° fair | −0.1 (+0.4) | +0.1 (+1.0) | +0.2 (+0.5) | −0.6 (−0.1) | +0.7 (+1.7) |
| 25° fair | +0.0 (+0.4) | −0.3 (+0.4) | −0.2 (+0.8) | +0.1 (+1.1) | +0.2 (+1.2) |
| 35° fair | +0.6 (+0.7) | +0.6 (+0.8) | +0.1 (+0.2) | +0.3 (+0.5) | −0.0 (+0.4) |
| 45° fair | +0.1 (+0.2) | −0.0 (+0.1) | +0.0 (+0.0) | +0.2 (+0.3) | −0.3 (−0.1) |
| 15–45° foul | +2.1 to +6.6 | | | | 25° at 95–105 mph +11 to +13 |

Every fair cell within 0.7 m. The balls that end foul are read long, as the reviewer expected: an observer cannot tell at contact which ball will curve foul, and the fielders' doubt covers it.

Games with the final tables (against main `ca56564`, the send-home fix merged): runs 3.38 → 3.44 [3.52 → 3.48]; PA/team-game 37.9 → 38.0 [38.5 → 38.6]; K% 19.8 → 19.7 [19.6 → 19.5]; BB% 11.9 → 12.0 [11.9 → 12.1]; HR/PA 2.16 → 2.21% [2.32 → 2.30%]; GB .250 → .248 [.249 → .251]; LD .625 → .632 [.619 → .609]; FB .080 → .081 [.091 → .091]; PU .003 → .005 [.004 → .004]; no rules warnings. Within noise. `runner_rates` 1,800 games: runner from first scores on a double 35.1% (out 1.4%), by outs 19.4 / 26.5 / 50.3; first to third 22.8%; second to home 57.4%; tag from third 0 / 1 out 72.9 / 76.8%; outs after a catch 0.035 per team-game (the rise from 31.6% before is the send-home fix on main, which this run includes).

**P3 fixes.** P3-1: fit commit named (doc comment, here). P3-2: stale test comment and example default fixed. P3-3: the liner launch-angle test ball now has none, half and all of the table's unseen spin as side spin; the comment says the residual is lift turned sideways, which the drag-only belief does not show; bound 3.5° kept. P3-5: the double-cut premise also checks that a middle infielder is the relay man. Review Q4: the typical-spin test now uses fair balls and checks the 15° row pooled within 1 m (the old tables failed this on later games).

**Two more fixed plays moved with the final tables:**
- `the_batter_runner_rounds_first_on_a_fly_still_in_the_air`: at 44 m/s, 25°, 18° to left the ball is still off the wall at 5.15 s, but the left fielder's carom pickup now holds the batter at first. 43 m/s keeps the premise (as does 44 m/s at 16°; most neighbours are caught at the wall).
- `the_tracking_read_is_harder_on_a_high_fly_early_and_converges_late`: the high fly is still the harder read early (RMS 9.1 against 7.7 m) and both converge; the "also harder at its top" check is dropped. On main it was close (2.09 against 1.90 m), and the 28° test ball does not carry as the belief says: the fixture `typical_ball` cannot match the belief's carry with pure backspin there and stops at the end of its search (1.5 × the table's backspin on main, 0.5 × now), so the low fly's read at its top carries a 2 m bias of the test ball's own. Flown with no look error, the branch's read of that ball from 1.5 s on is within 0.4 m (main 1.1–2.1 m).

**Deferred:** P3-4 (find a relay play to left to replace seed 63 play 211), P3-6 (fit on 800 games), P3-7 (gather test has one play: scan a finer grid), P3-8 (refit the runner's curve-doubt tables against the new projection). Also: `typical_ball` cannot match the belief at 28° (above).
