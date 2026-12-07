# Runners caught off second on ground balls (2026-12-06)

Branch `claude/project-thread-kxqhdg` (with the rundown work). Owner rulings: "Fix caught runners first" (05:16 UTC), then "Measure MLB leads first" (12:31 UTC).

## 1. Result

Runner on second, first and third open, 0–1 out, ground ball first played by an infielder. Share of plays, by what happened:

| | Batter out at first, runner to third | Batter out, runner stays | Runner out at third | Runner out at or near second | Infield hit |
|---|---:|---:|---:|---:|---:|
| MLB 2024 (1,807 plays) | 47.2% | 22.9% | 2.9% | 0.3% | 20.3% |
| Sim before (300 games, 204 plays) | 35.3% | 20.1% | 20.6% | 11.8% | 12.3% |
| Sim after (300 games, 202 plays) | 32.7% | 49.0% | 6.4% | 3.0% | 9.0% |

**The fix turns outs into holds (review P2-2).** The runner now stays on 49% of these plays against MLB's 23% (24% before). Summed over the five classes, the sim is about as far from MLB as before (half the summed difference: 25 points before, 31 after, review's 600 games); it is closer where runs are decided, outs on the bases. With the old 0.5 s read and the other fixes, outs were 19% and stays 37% (review trial).

Over all runners in 300 games: tag outs going back 43 → 9; outs ahead (not forced) 106 → 102 (seed set 0, `examples/caught_probe.rs`). Part of the drop in outs going back is runners from second after a deep fly out, now put out at third instead of near second (§5, review P2-3).

**Runner on third** (not forced, 0–1 out, infield grounder; the wait-for-the-throw rule is for the runner from second only, review P2-1): advances 57–58%, holds 34–36%, out ahead 6–9% (seed sets 0 and 1); MLB 2024 56.7 / 31.3 / 11.6%; before 62.8 / 25.2 / 8.3% (review).

By the fielder who first played the ball (advance on the throw / stay / out at third):

| Fielder | MLB | Sim before | Sim after |
|---|---|---|---|
| Pitcher | 49 / 28 / 8 | 5 / 19 / 62 | 5 / 85 / 10 |
| First baseman | 64 / 1 / 0 | 67 / 0 / 12 | 62 / 27 / 5 |
| Second baseman | 76 / 3 / 0 | 65 / 7 / 13 | 56 / 37 / 0 |
| Third baseman | 12 / 58 / 2 | 16 / 53 / 4 | 16 / 69 / 4 |
| Shortstop | 34 / 31 / 8 | 19 / 14 / 33 | 19 / 45 / 12 |

**Open:** runners now stay too often on balls to the right side (27–37% against MLB 1–3%) and seldom go on a pitcher's throw to first (5% against 49%). See §5.

## 2. The lead is not the cause (MLB measurement)

Baseball Savant's basestealing run value leaderboard ([page](https://baseballsavant.mlb.com/leaderboard/basestealing-run-value)) carries each runner's average primary lead (at the pitcher's first move) and secondary lead (at the release; [MLB.com](https://www.mlb.com/news/breaking-down-statcast-s-new-baserunning-stats)). 2024 regular season, all runners, weighted by opportunities (`n_init`), read from the page's data on 2026-12-06:

| Base | Opportunities | Primary | Secondary (at release) |
|---|---:|---:|---:|
| First (target 2B) | 123,483 | 10.26 ft (3.13 m) | 13.73 ft (4.18 m) |
| Second (target 3B) | 84,441 | 13.24 ft (4.04 m) | 17.28 ft (5.27 m) |

Sim off second: primary 4.1 m (`PRIMARY_LEAD_M`, an old fit cut by 1.7 m with no source for second), 4.7 m at the release, 5.7 m at contact. The primary lead now has its source and matches; the sim is 0.6 m short at the release. So the 7–8 m the runner was off second when an infielder had the ball came after contact, not from the lead.

## 3. MLB count (method)

Retrosheet 2024 event files (Chadwick mirror), `analysis/retrosheet/runner_on_second_grounders.py`: plays with only second occupied, 0–1 out, a `G` location modifier, not a bunt; first fielder from the play or the modifier. Classes from the runner's move and the batter's fate. Not visible in the data: throws to third that failed without an error (counted under "runner to third").

## 4. What was wrong, and the fixes

Traced plays with `BB_DBG` prints (patch kept outside the repository).

1. **He read the ball too late.** With 0–1 out a runner coasted forward at the shuffle's 3 m/s until his first look 0.5 s after contact (`RUNNER_READ_DELAY_S`, no source), then braked: about 8 m off second when an infielder had the ball. Now he looks at `RUNNER_CONTACT_REACT_S` = 0.25 s, the infielders' reaction and the two-out runner's (Breen's field study: 0.18 s from contact to a pitcher's first move). Alone among the fixes this one moves the out share most: with the other fixes and 0.5 s, outs were 18%; with 0.25 s, 9%. Owner card (2026-12-06): A 0.25 s (recommended), B read on the first bounce (14%), C keep 0.5 s.
2. **He counted on the throw to first on a ball in front of him.** At his first look he ran the defense's rule, saw the batter as the better play, and broke for third; the shortstop or pitcher, a short throw from third, then threw there. Now, on a ball fielded on the left side or up the middle and not yet thrown, the throw to his base is his to beat (Roberts, *Baserunning*). He goes on the throw across.
3. **He missed the pitcher's glove.** His read of where the ball is fielded checked the path every 0.15 s; a comebacker passed the pitcher between two checks, and he read it fielded behind the mound. Now every tick.
4. **A trapped runner ran away from the ball, toward third.** With both chances under 5% he took the base the ball reaches later, written when no rundown existed. Now he takes the base he has the better margin at, unless a fielder stands on that base with the ball (a runner 8 m past second with the third baseman on third holding the ball still turns back); a rundown follows if he is beaten. This alone took the pitcher's out share at third from 47% back to 10% once the other fixes were in.

*Tried and dropped:* a hold off the bag (stop at the farthest point he can still get back from). It changed no result on these plays, and a runner standing off his bag with no further event kept 8 plays in 300 games running to the time limit.

## 5. Open

- **Right side and the pitcher's throw to first.** After the fixes the runner stays on 27–37% of balls to the first and second basemen (MLB 1–3%) and goes on 5% of pitchers' throws to first (MLB 49%). His read says a direct throw to third beats him, and in the sim it often would. In MLB that throw is rare. Candidates: the fielder on the right side cannot see the runner behind him while he fields, so he takes the out at first; the runner's belief of that fielder's set-up omits the turn (`TYPICAL_TRANSFER` only); runners leave as the fielder commits to first, before the release. Needs a source first. *Right-side holds: cause found and fixed 2026-12-07 ([right-side note](2026-12-07-right-side-grounders.md)); the pitcher's throw stays open.*
- **Runner from second going on an outfielder's throw to the cutoff man after a deep fly out** (review P2-3, an older fault): he did not tag at the catch, leaves second as the throw is released, and the cutoff man's throw to third beats him: about 47 outs in 600 games (MLB at most 15). Before this change he was trapped and tagged near second (40). *Fixed 2026-12-06 ([cutoff-throw note](2026-12-06-cutoff-throw-read.md)). The 47 is the review's count of all runner outs on outfield fly outs at 0–1 out; by that note's measure (runners from second put out at third after any outfield catch, all outs) 26 → 0 in 600 games.*
- The front/behind line counts a slow roller the first baseman or catcher fields short of the rubber on the first-base side as in front (review P3-4; probably rare). The cutoff test's play turned 9° has a narrow window (P3-5).
- Runs: 3.62 → 3.73 [3.67 → 3.83] after the review fixes; see the ledger row.
