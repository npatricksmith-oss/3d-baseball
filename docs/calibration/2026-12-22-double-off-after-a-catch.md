# Doubling a runner off after a caught liner (2026-12-22, #596)

Nathan's play report: "The first basemen should have looked to see if they could make the double play."
The picture shows a caught line drive. The first baseman stands about 3 m from the bag with the ball, the umpire calls the out, and the runner is still in his lead. The report's league save is only on Nathan's computer, so that exact play was not rebuilt. The cases below were found by what happens in them.

## What was wrong

1. **He saw no play.** The fielder's list of plays held only runners who were moving. A runner still in his lead had no play on him, so the fielder turned for the mound with the ball.
2. **He allowed time for a tag.** Once the runner started back, the fielder added the time of a tag. After a catch, touching the base is enough ([OBR 5.09(b)(5)](https://www.mlb.com/official-information/umpires/rules)).
3. **He stopped short of the bag.** Under a ball in the air a fielder keeps short of his spot by his doubt about where it comes down. He kept that doubt after the catch. In one play he stood 1.6 m from the bag for more than a second.

The rule is in [agent-models §5.6](../agent-models.md). The code is in `live/holder.rs` (`owes_retouch`, `retouch_eta`) and at the catch in `live.rs`.

## Results

Runners on base with 0-1 out when an infielder catches a ball hit below 25 degrees. Simulator: `doubled_off_probe -- 600 0` and `-- 600 1`, average fielders, 1,200 games for each build. Major leagues: Retrosheet 2024 event files, balls scored as line drives, runner not going on the pitch (`analysis/retrosheet/doubled_off.py`, split by fielder and base).

| Caught by | Runner on | MLB | Before | After |
|---|---|---|---|---|
| First baseman | First | 48 of 92 (52%) | 12 of 66 (18%) | 44 of 63 (70%) |
| Second baseman | First | 22 of 153 (14%) | 4 of 92 (4%) | 11 of 90 (12%) |
| Second baseman | Second | 18 of 75 (24%) | 14 of 60 (23%) | 28 of 57 (49%) |
| Shortstop | Second | 19 of 78 (24%) | 17 of 35 (49%) | 23 of 36 (64%) |
| All infielders | All | 153 of 938 (16%) | 76 of 553 (14%) | 136 of 543 (25%) |

Outfield catches of every kind: 15 of 4,694 before, 24 of 4,686 after. The major-league figure for the same number of games is about 17 ([2026-12-13 note](2026-12-13-last-moment-catches.md)), so this is a little high now.

On the short liner to left of `a_runner_is_not_doubled_off_on_liners_the_left_fielder_reaches`, the runner is doubled off on 13 of 514 catches before (2.5%) and 22 of 514 after (4.3%): the left fielder now throws straight to first. The test's limit stays at 1 in 17 (5.9%). It is now checked on 144 balls of each kind, because on 24 the count was chance.

The simulator's group is chosen by launch angle and the major-league group by the scorer's label, so the two are not exactly the same balls.

## Review fix: the throw waits for the touch

The review of PR #620 found a fourth fault. The holder judged an appeal throw over when the covering man caught it, which may be up to 1.5 m from the bag. The out needs that man to touch the bag, so the estimate now waits for him to get there, as it already did for a force. The figures above were measured before this fix and before `main` was merged in again. They were not measured again.

## Open

*Fixed on 2026-12-23: the runner now stops out of his shuffle as quickly as men measured doing it, and the total is 14% ([note](2026-12-23-stop-out-of-the-shuffle.md)).*

**Runners are now doubled off too often.** The total is about one and a half times the major-league rate. Pitchers (runner on first, 89% against 57%) and shortstops (runner on second) were already well above it before this change, so the likely cause is on the runner's side: how far off he is at the catch and how soon he gets back. In the traced plays he was 5-7 m off and needed about 1.9 s. This was not studied here. The fielders' mistakes had hidden part of it.
