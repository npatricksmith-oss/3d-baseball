# Runners' leads from tracking data (2026-12-23, #122, PR #695)

**In short.** Runners off first and second now take the leads that major-league runners take, and
they move as far as those runners do before the pitcher lets go. Runners take the extra base on a
single about 1 point more often, which is inside the noise. Runs do not change. The cost: infielders
double off more of them on line drives, 19% to 22% (major leagues 17%).

## What was wrong

The lead off second had no source. The lead off first was from 2015. Statcast now publishes both
([Savant, Basestealing Run Value](https://baseballsavant.mlb.com/leaderboard/basestealing-run-value)),
with a filter for runners who did not go. `analysis/statcast/runner_leads.py` reads it: 2023-2026,
the next base open, 482,921 chances off first and 340,011 off second.

`lead_mix` counts the simulator's pitches the same way (60 games, seed set 0, average players).

| | Major leagues | Before | After |
|---|---|---|---|
| Off first, before the pitcher moves | 10.28 ft | 10.13 | 10.2 |
| Off first, when he lets go | 13.50 ft | 12.03 | 13.4 |
| Off second, before the pitcher moves | 13.21 ft | 14.02 | 13.2 |
| Off second, when he lets go | 17.11 ft | 15.98 | 17.1 |

So the first lead off second was too long, and runners off both bases started to move too slowly.
The major-league figures hardly change from year to year (first 10.19-10.37 ft, second 13.13-13.28).

## What changed

- `PRIMARY_LEAD_M` off second: 4.1 to 3.85 m. First (3.1 m) and third (2.1 m) stay.
- The runner reaches the same 3.0 m/s, but he pushes off harder: 5.0 m/s² off first and 6.2 m/s²
  off second (`SHUFFLE_ACCEL_MPS2`), fitted to the distances above. Before, it was 2.9 at every
  base. For comparison, men who stop out of a side shuffle do it at 10.2 m/s²
  ([note](2026-12-23-stop-out-of-the-shuffle.md)).
- The pitcher's idea of an ordinary lead off second is 0.25 m shorter, as the lead is.
- On a pitch that is not hit, the runner stops out of his shuffle at 10.2 m/s² also. Before, he
  braked as if out of a run. This is what the viewer shows. It does not change a game.
- **Third does not change.** Savant has no lead distances for runners on third.

## Results

`runner_rates -- 600 0`, 600 games. First, on main `5e0fbdda`, with the slower turn at the bases (PR #668)
and the freeze on caught liners (PR #681) in both versions:

| Extra base | MLB 2024 | Before | After |
|---|---|---|---|
| First to third on a single | 31.7% | 24.6% of 1,690 | 25.3% of 1,682 |
| Second to home on a single | 61.7% | 56.2% of 1,025 | 57.0% of 1,021 |
| First to home on a double | 38.1% | 30.9% of 511 | 30.9% of 512 |

Runners doubled off on liners below 25 degrees that an infielder catches, 0-1 out, on the same two
versions (`doubled_off_probe`, sets 5 to 8, 1,620 games). This count has the few runners who went on
the pitch in it; the major-league count does not.

| Caught by | Runner on | MLB 2022-24 | Before | After |
|---|---|---|---|---|
| First baseman | First | 53% | 48 of 91 (53%) | 64 of 97 (66%) |
| Second baseman | First | 17% | 19 of 105 (18%) | 31 of 102 (30%) |
| Third baseman | First | 7% | 13 of 102 (13%) | 16 of 108 (15%) |
| Second baseman | Second | 22% | 10 of 62 (16%) | 9 of 64 (14%) |
| Shortstop | Second | 23% | 26 of 71 (37%) | 28 of 69 (41%) |
| All infielders | All | 17% | 145 of 769 (19%) | 173 of 769 (22%) |

The step for all infielders could still be chance (p = .09), but runners who are farther off should be
doubled off more often, so take it as real. The lead itself is measured. The fielder's side is not
finished: PR #680 slows the infielders' start, and the note of #681 says that it lowers these shares.

The first comparison, on main `2f198d4`, without #668 and #681:

| Extra base | MLB 2024 | Before | After |
|---|---|---|---|
| First to third on a single | 31.7% | 28.9% of 1,750 | 30.0% of 1,738 |
| Second to home on a single | 61.7% | 58.8% of 1,029 | 61.1% of 1,029 |
| First to home on a double | 38.1% | 34.1% of 460 | 38.3% of 441 |

Each step is inside the noise (about 1.5, 2 and 3 points). The turn at the bases (#668) takes away
more extra bases than the leads give back, so the gap to the major leagues is still open.

The table below is from the comparison without #668 and #681.

Runners doubled off on liners below 25 degrees that an infielder catches, 0-1 out, not more than 8 m
off at contact (`doubled_off_probe`, sets 7 and 8, 800 games):

| Caught by | Runner on | MLB 2022-24 | Before | After |
|---|---|---|---|---|
| First baseman | First | 53% | 21 of 46 (46%) | 24 of 50 (48%) |
| Second baseman | First | 17% | 8 of 57 (14%) | 15 of 57 (26%) |
| Second baseman | Second | 22% | 5 of 37 (14%) | 5 of 41 (12%) |
| Shortstop | Second | 23% | 14 of 29 (48%) | 13 of 27 (48%) |
| All infielders | All | 17% | 66 of 369 (18%) | 79 of 389 (20%) |

Steals hardly change: 1.63 → 1.62 attempts a game, 79% safe [1.54 → 1.52, 82% → 83%].
Scoring is in the [ledger](../metrics-ledger.md).

## Tried and not kept: he lands as the pitch arrives (#487)

Coaches teach the last step to land as the pitch reaches the plate. In a trial the runner slowed to a
stop between the release and the plate. His whole move was then 5.2 ft off first and 5.9 ft off
second, inside the 4-6 ft that Nathan describes. But runners took far too few extra bases, and were
doubled off too seldom:

| | MLB | Kept (3.0 m/s) | Standing at contact |
|---|---|---|---|
| Second to home on a single | 61.7% | 61.1% | 46.1% |
| First to third on a single | 31.7% | 30.0% | 19.2% |
| First to home on a double | 38.1% | 38.3% | 21.2% |
| Doubled off by infielders, liners | 17% | 20% | 6% (400 games) |

So a runner who has fully stopped does not fit the games, with the rest of the simulator as it is.
Nothing public gives a runner's speed at contact. #487 stays open.

## Open

- Runners on third: no tracked lead, and the old slower move.
- Runners doubled off second by the shortstop: nearly twice the major-league rate, before and after.
- Runners doubled off first by the second baseman: 30%, major leagues 17%. Measure again after #680.
- Doubled off on outfield flies: 1 of 2,390 here (before 2 of 2,414), MLB 0.29%, so about 7.
- In the viewer, a man who scores passes a pitcher who runs to back up home within 0.7 m on about 3 in 100 runs. Runners now reach home a little sooner, so the two meet more often.
