# The first baseman's throw to the man who covers first (2026-12-27)

**Result.** The first baseman now tosses the ball to the pitcher at about 33 mph, as MLB's men do. Before, he threw it at about 63 mph from 12 m. He gets the same outs.

## 1. What MLB's first basemen do

Savant publishes the speed of each tracked throw. We took the first baseman's throws in a sample of 800 games of 2024 that gave an out at first on a ground ball, with his assist (464 throws, no double plays), and joined them with the play-by-play (`analysis/statcast/first_base_toss.py`). The length is from the place where he took the ball to the bag. It is corrected for the error of the published hit spots ([note](2026-12-26-on-his-way-to-first.md), section 2).

| Length | Throws | Middle | Middle half | 45 mph and more |
| --- | --- | --- | --- | --- |
| 8 to 10 m | 28 | 30 mph | 29 to 32 | 0% |
| 10 to 12 m | 59 | 31 | 29 to 33 | 10% |
| 12 to 14 m | 120 | 32 | 29 to 35 | 4% |
| 14 to 16 m | 106 | 32 | 30 to 34 | 7% |
| 16 to 20 m | 82 | 34 | 31 to 39 | 18% |

The length does not change the speed, and the speed of the batted ball does not either (middle 32 or 33 mph in all four groups). A second baseman throws to first at 54 to 63 mph from 8 to 20 m.

Limit: he can walk nearer to the bag before he lets the ball go, so the true throws can be shorter than the table says.

## 2. Why ours was too hard

- The curve that sets how hard an infielder throws to first (`INFIELD_TO_FIRST`, [note](2026-12-24-throw-speeds.md)) comes from second basemen, third basemen and shortstops, and only from throws of 45 mph and up. The first baseman used it too.
- He tossed the ball only from 12 m or less, and only when the toss got there before a hard throw. MLB's man does not make that a race: he has time, and the pitcher must take the ball while he runs.

## 3. The change

From up to 20 m (`FIRST_TOSS_MAX_M`), the first baseman tosses the ball to the man who covers first. He throws it hard only when, by his own judgment, the toss would beat the batter by less than 0.25 s (`SAFE_MARGIN_S`, the same margin as for his other throws) and the hard throw gets there sooner. The toss keeps the speed that the game's short feeds had, 15 m/s (34 mph). That number had no source before; for this throw it has one now.

| Middle speed, throws for an out at first | Before (100 games) | Now (60 games) | MLB |
| --- | --- | --- | --- |
| 8 to 10 m | 57 mph | 33 | 30 |
| 10 to 12 m | 63 | 34 | 31 |
| 12 to 14 m | 62 | 34 | 32 |
| 14 to 16 m | 64 | 33 | 32 |

We also played MLB's own ground balls to the first baseman, bases empty (3,593 balls of 2024), with the game's fielders. He threw on 584 of them, and the batter was safe on 42 before and 43 now.

## 4. Not done

- **He goes to the bag himself too often.** On those same balls MLB's first basemen gave the ball to the pitcher on 46% of all plays. Ours does on 19%. From 6 to 10 m MLB's man takes it himself on about 62% of the outs, ours on about 90%. From 12 m and more ours almost never does, and MLB's does on 22%.
- All tosses have one speed. MLB's differ more (one in ten is 27 mph or less, one in ten 42 or more).
- The pitcher still times his run to first by a set overhand throw. For a toss of 13 m the two get there within about 0.1 s of each other.
