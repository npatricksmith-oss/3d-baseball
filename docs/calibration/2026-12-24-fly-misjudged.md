# Runners caught off base on outfield flies (2026-12-24)

Issue #122, PR #744. It closes the second part of the issue; the [runner-leads note](2026-12-23-runner-leads.md) did the first.

## 1. Result

- **Runners can now be caught off base when an outfielder catches a fly.** Before, this almost never happened. In the major leagues it happens on about 1 fly in 300 for each runner.
- Counted over all balls that an outfielder catches in the air, the rate is now 0.48%. MLB has 0.53%.
- The mix is not exact. Flies are still under MLB, liners a little over.
- Runs do not move (3.72 → 3.70 and 3.75 → 3.81 a team-game, the two standard sets).

Runners doubled off on a ball caught by an outfielder, 0 or 1 out, runner not going on the pitch:

| Ball | Before | Now | MLB 2021–2024 |
|---|---|---|---|
| Flies | 0.01% ± 0.01 (1 of 9,595) | 0.19% ± 0.06 (18 of 9,475) | 0.33% (79 of 23,797) |
| Liners | 1.56% ± 0.32 (47 of 3,018) | 1.41% ± 0.25 (42 of 2,969) | 1.17% (86 of 7,346) |
| All | 0.38% ± 0.08 (48 of 12,613) | 0.48% ± 0.08 (60 of 12,444) | 0.53% (165 of 31,143) |

The sim columns are 600 games with each play run 5 times (§4). Both versions have PR #680 (slower infielder start) and PR #728 (runners' reads of throws). ± is one standard error, with the reruns of one play counted together. Flies in the sim are launch angles of 25° and more, liners 10–25°. Retrosheet's scorers draw that line by eye, so the "All" row is the safest comparison.

**MLB data.** Retrosheet play-by-play, 2021–2024 (9,718 games), counted with `analysis/retrosheet/doubled_off.py`. The information used here was obtained free of charge from and is copyrighted by Retrosheet (www.retrosheet.org).

| MLB, runner from | Flies | Liners |
|---|---|---|
| First | 0.34% (53 of 15,780) | 0.95% (46 of 4,837) |
| Second | 0.32% (22 of 6,957) | 1.73% (40 of 2,318) |
| Third | 0.38% (4 of 1,060) | 0.00% (0 of 191) |

## 2. Cause

A runner guesses whether a ball will be caught from two things: where it will come down, and how far the outfielder can run. His error on the first carries from look to look but shrinks as he watches. On the second he made no lasting error at all: he always knew how far an average outfielder gets. So by the time of the catch he always read a fly right, and was on his way back.

## 3. What changed

**He can misjudge the outfielder** (`RUNNER_RANGE_MISREAD` = 0.21). For each play a runner takes the fielders to cover more or less ground than they do, by one share that stays for the whole play. It is a share of the run the fielder still has to make, so it goes away as the fielder gets under the ball. The runner knows that he can be wrong, but not which way, so his doubt grows by the same amount.

*Source.* Oudejans, Michaels, Bakker & Dolné 1996, "The relevance of action in perceiving affordances: perception of catchableness of fly balls", J. Exp. Psychol. Hum. Percept. Perform. 22(4), 879–891 ([PDF](https://research.vu.nl/ws/portalfiles/portal/616806/296196.pdf)). People judged if a fly could be caught, and then their real limit was measured. Table 2 gives the judged limit divided by the real one. It spreads from person to person by 0.26 when they stand still and by 0.17 when they move. A runner does both, so the sim uses the middle, 0.21. In the same paper expert outfielders were no better than other people.

*Limits of the source.* The people judged their own running, not that of another player. They also thought on average that they could reach 18–34% more than they could; the sim leaves that average out, because the runner's typical outfielder is fitted to Statcast (below).

**He expects a dive on any ball low enough for one.** Before, he counted a dive only in the last half second before the catch. That made him too sure of a hit on a sinking liner until it was too late. With the dive counted at all times, the outfielder's start in the runner's mind was fitted again to Statcast catch rates: 0.62 s, was 0.50 s (`analysis/statcast/runner_fielder_fit.py`; the spread of routes stays 0.85 m). The two changes nearly cancel for an average ball.

**He looks again every quarter second** (`RUNNER_FLY_LOOK_S` 0.25 s, was 0.5 s). Neither number has a direct source. 0.5 s was left over from an old first-look delay; 0.25 s is the time his other reactions take.

## 4. How it was measured

The event is so rare that 600 games give only 5 to 20 of them. So each ball in the air to the outfield was run again from the same pitch, 5 times, with new random errors in what players see and in how gloves hold the ball. The pitch, the swing and the hit stay the same. The tool is a trial patch, not in the game: [`patches/2026-12-24-fly-reps.patch`](patches/2026-12-24-fly-reps.patch).

The choice was made on main before PR #680 and PR #728 merged; these numbers are from that build, so they differ a little from §1.

| Trial (600 games × 5) | Flies | Liners | All |
|---|---|---|---|
| Before | 0.07 | 1.90 | 0.46 |
| Look every 0.25 s only | 0.05 | 1.60 | 0.38 |
| Misjudgment 0.17 only | 0.20 | 2.45 | 0.69 |
| Look 0.25 s, misjudgment 0.17 | 0.20 | 2.30 | 0.65 |
| Look 0.25 s, misjudgment 0.26 | 0.55 | 3.14 | 1.11 |
| Look 0.25 s, dive, misjudgment 0.17 | 0.12 | 1.50 | 0.41 |
| **Look 0.25 s, dive, misjudgment 0.21 (kept)** | **0.18** | **1.84** | **0.53** |
| Look 0.25 s, dive, misjudgment 0.26 | 0.38 | 2.14 | 0.75 |
| MLB | 0.33 | 1.17 | 0.53 |

The misjudgment alone put too many runners in trouble on sinking liners. That is why the dive changed too. 0.21 was taken as the middle of the two measured values; it was not turned until the total agreed, but the trials at 0.17 and 0.26 had been seen before the choice.

Runners who should have gone did not become slower to go. On balls that drop, the runner from first takes two bases 54.3% of the time (54.7% before), and the runner from second 65.1% (65.4%). The changes are inside the noise (±1.6 and ±1.9).

## 5. Tests

- New: a runner misjudges an outfielder's long run but not one under the ball; his misjudgment stays the same for the whole play.
- Changed: the check of the runner's typical outfielder against Statcast now includes the dive and leaves out the misjudgment. The foul-fly hold test uses a ball hit at 55° in place of 50° and looks at 40 seeds, because the old ball came down only about 5° foul, inside what a runner can misread. The pitching-change test searches 12 games in place of 6 for its rare moment.

## 6. Open

- **Short liners.** A liner that an outfielder catches 70–85 m from home doubles off the runner from first about 7% of the time; MLB 3.5% (5 of 141, a small count). This was so before the change, on main without PR #680.
- **Runner from third** is never doubled off on a fly in the sim (0 of 1,096); MLB 4 of 1,060 in four seasons.
- **Lead off third.** #122 also asks for this. Statcast publishes no lead table for runners on third. The one public fact found is from Game 7 of the 2025 World Series: a 7.8 ft lead off third was among the shortest of that Series ([AP report](https://www.clickondetroit.com/sports/2026/02/10/kiner-falefa-in-hindsight-wishes-he-had-taken-bigger-lead-in-world-series-game-7/)). The sim's 6.9 ft (2.1 m) is shorter still, so it is probably too short. Issue #486 already asks for 10–14 ft there, so that work stays in #486.
