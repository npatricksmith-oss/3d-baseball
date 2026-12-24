# Two-out forces at second, and how long runners expect a pickup to take (2026-12-24)

Issue #123, PR #714. It finishes what the [runner-race note](2026-12-07-runner-race.md) §7–§10 left open.

## 1. Result

- **Two out, runner on first.** Infielders nearly always threw to first. Now they take the force at second when it is clearly the easier out, about as often as MLB infielders do.
- **Runners' read of a pickup.** A runner expected an outfielder to let the ball go 0.75 s after he picked it up. That number had no source. It is now 1.0 s, timed from MLB video. More runners go from first to third.
- Runs do not move.

## 2. The force at second

Share of the two outs taken at second instead of first, with two out and a runner on first only (400 games, about 65 to 140 plays for each fielder):

| Fielder | Before | Now | MLB 2024 |
|---|---|---|---|
| Pitcher | 0% | 0% | 1% (1 of 194) |
| First baseman | 0% | 11% | 1% (3 of 323) |
| Second baseman | 14% | 11% | 15% (109 of 704) |
| Third baseman | 0% | 33% | 36% (205 of 565) |
| Shortstop | 18% | 65% | 57% (392 of 689) |

With about 120 plays, a share here is good to about ±4 points.

**MLB data.** Statcast search, 2024 regular season, ground balls with two out, runner on first only, first out at first or second by the play's description. Counted again on 2026-12-24: the count of 2026-12-07 also held plays with a runner on third. Without them the shares stay the same to within 1.2 points. Script: `analysis/statcast/two_out_choice_mlb.py`.

**Cause.** With two out either out ends the inning. When he has time in hand at both, their chances are both close to 1. The tie went to the out with more time in hand, which is nearly always the batter at first.

**Rule.** When both outs are sure (`SAFE_MARGIN_S`, 0.25 s in hand, the margin he already uses), he takes the batter at first, the routine throw, unless the ball gets to second at least 0.5 s sooner (`two_out_force_sooner_s`). A carry takes the same test as a throw. If first is not sure, the old value rule decides. The rule covers only the infield, only two out, and only the force at second.

**The form has a source; the number is a fit.** The form is the coaching rule for this play: "It's your choice of 1st or 2nd whichever you determine is the easiest throw. Most coaches will have you go to first since it is a more routine throw" (S. Gelfius, *Situation Baseball*, AuthorHouse 2012, situation "2nd – 3"). The 0.5 s is fitted to the MLB shares above. The fit read the options that infielders weighed (`examples/two_out_choice_dump.rs`) with `analysis/statcast/two_out_choice_rules.py`:

- On this branch the best fit is 0.55 s sooner with 0.25 s in hand.
- With PR #680 merged in (infielders speed up more slowly) it is 0.50 s sooner with 0.25 s in hand.

So one fitted number is enough. An older version of this rule (branch `claude/project-thread-2mtnkd`, 2026-12-07, never merged) had two: 0.5 s in hand and 0.3 s sooner. On today's infield it gave the shortstop 37% and the third baseman 11%. A change to the infielders' speed or throwing times needs a new check of the fit.

**He decides once.** He chooses at the first moment he could let the ball go, or as he sets off with it, and keeps that choice while he gets set. He gives it up only when that out is no longer a play. His times change while he waits, because the runner from first gets near second; a real fielder has made up his mind.

## 3. How long runners expect a throw to take

`TYPICAL_TRANSFER` (0.75 s) stood for every fielder. Measured times:

| Who | Measured | What runners expect now |
|---|---|---|
| Outfielder, pickup off the grass, hurried throw to third | 1.01 ± 0.11 s, 5 throws ([outfield video](2026-12-02-of-throw-video.md) §1) | 1.0 s (`TYPICAL_OUTFIELD_PICKUP_S`) |
| Infielder | 0.57 s hurried, 0.95 s with time in hand ([infield video](2026-12-07-runner-race.md) §9) | 0.75 s, halfway |
| Outfielder, ball caught in the air | not measured | 0.75 s, the soonest our average outfielder can let go |

The sim's own outfielders take 1.03 to 1.08 s (median, 100 games, balls that were not caught), so runners now expect about what they get. The third-base coach uses the same times.

Extra bases on hits, 600 games (before → now):

| | Before | Now | MLB |
|---|---|---|---|
| First to third on a single | 24.7% | 28.6% | 31.7% |
| ... put out | 2.3% | 3.4% | 1.1% |
| Second to home on a single | 54.4% | 54.3% | 61.7% |
| First to home on a double | 32.1% | 32.0% | 38.1% |

"Before" here has the two-out rule in it, which does not touch these rates.

## 4. Games

Main `5e0fbdda` against this change, 300 games a set: runs 3.23 → 3.25 [3.26 → 3.24]. The full table is in the [ledger](../metrics-ledger.md) §3.

**With the new leads (PR #695), which reached main later.** Main then gave 3.33 [3.25] runs; with this change it gives 3.36 [3.19], and no rules warnings. Two-out share to second (400 games): pitcher 0%, first baseman 13% (8 of 62), second baseman 11%, third baseman 24% (31 of 130), shortstop 62%. The third baseman is lower than in the table of section 2; 130 plays give about ±4 points. With 0.25 s in hand, the best fit on these games is still 0.50 s sooner (0.30 s in hand fits a little better, not clearly). Runners (600 games): first to third 30.0% (out 3.5%), second to home 56.8%, first to home on a double 31.0%.

## 5. Open

- The first baseman takes second too often (7 of 66; MLB 3 of 323).
- With runners on first and second, or the bases loaded, the choice was not fitted and not measured again.
- More runners are out at third than in MLB (3.4% against 1.1%).
- Runners score from second on a single, and from first on a double, less often than in MLB. This change does not touch that.
- No measurement for an outfielder's throw after a catch in the air.
