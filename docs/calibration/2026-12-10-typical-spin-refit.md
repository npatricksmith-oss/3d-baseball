# Typical batted-ball spin refit (2026-12-10)

Branch `claude/project-thread-c5rcl8` from main `2500f5f`. Follows the runner-fielder-model note §5 ("Not done: the liner carry error").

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
