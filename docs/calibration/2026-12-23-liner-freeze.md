# Doubled off by pitchers and second basemen (2026-12-23, #490, PR #650)

After [#633](2026-12-23-stop-out-of-the-shuffle.md) two groups were still off: pitchers doubled off the runner on first too often, and second basemen too seldom. This note finds why and fixes both.

## A better major-league count

The older notes used one season. The 2024 file has only 23 liners caught by a pitcher with a runner on first. `analysis/retrosheet/doubled_off.py` now pools seasons and splits by the bases occupied. Retrosheet 2022, 2023 and 2024, balls scored as line drives, 0-1 out, runners not going on the pitch. Share of runners on first doubled off:

| Caught by | Only first | First and third | First and second | Loaded | All |
|---|---|---|---|---|---|
| Pitcher | 23 of 29 (79%) | 4 of 5 | 3 of 8 | 3 of 9 | 33 of 51 (65%) |
| First baseman | 117 of 169 (69%) | 9 of 14 | 14 of 71 (20%) | 4 of 17 | 144 of 271 (53%) |
| Second baseman | 72 of 327 (22%) | 4 of 28 | 3 of 85 (4%) | 2 of 29 | 81 of 469 (17%) |

With second open the first baseman is on the bag. With second occupied he is not, and far fewer runners are doubled off.

## What was wrong

1. **The first baseman held the runner with second occupied.** That runner has no open base to steal, so a real first baseman plays behind him. The [alignment work of 2026-11-14](2026-11-14-infield-alignment.md) (P2-1) built it that way. The running-game change of 2026-12-17 (`ab2ee760`) undid it, with no reason given. A pitcher with a liner therefore always had a man on the bag to throw to: 7 of 7 doubled off with other runners on. With only a runner on first our pitchers already matched the major leagues (11 of 13, 85%, against 79%).
2. **The runner went back before he knew.** In doubt about a catch, he worked out how far off he could stay and still get back, and walked back to that spot at once. That rule was made for fly balls. On a liner to second (median 1.27 s in the air) he was already 4.0 m from first at the catch, going back at 3.2 m/s, and home 1.3 s later. No throw from second beats that.

## What changed

- **First baseman** (agent-models §5.9): at his ordinary depth when first and second are both occupied, also with two out. The other infielders keep double-play depth. The pitcher does not throw over to first when nobody is there. The runner on first takes the bigger lead that rule already gave a runner nobody holds.
- **Runner** (agent-models §6.3, "He freezes on a line drive"): from first and third, on a ball that left the bat no steeper than 25° as he reads it, that an infielder may catch, while he cannot tell: he plants where he is and stays. When he sees how it ends he acts 0.25 s later, the reaction he already has to a catch.
- **From second he does not freeze.** He goes back as before.

The 25° is the top of Statcast's line-drive class. The 0.25 s is an existing value. Neither was fitted to double-offs.

## Sources for the freeze

- Nathan, #490: "Every runner executes an instant freeze... If the ball drops or clears the infielder, they immediately snap into a sprint."
- "Freeze on any line drive - with less than 2 outs" ([West Fargo drill sheet](https://cdn2.sportngin.com/attachments/document/0010/6586/Baserunning_Drills.pdf)). The [Dugout Edge guide](https://www.dugoutedge.com/coaching-handbook/baserunning/lead-runner-first-second) says the same.
- Runner on second: "Vault back on all head-high line drives" ([Coaches Insider](https://coachesinsider.com/baseball/baserunning-runner-on-second-base)).
- Against: [USA Baseball](https://cdn3.sportngin.com/attachments/document/e007-2640932/Baserunning_-_USA_Baseball.pdf) has the first reaction back to the bag, and warns that a runner who freezes "could get doubled up".

Nathan's words cover every runner. The runner on second is left out because of the guide above and because the freeze was tried there: shortstops then doubled him off on 27 of 62 (44%) and second basemen on 24 of 60 (40%), against 23% and 22%.

## Results

The same 1,620 games before and after (`doubled_off_probe` sets 5 with 420 games and 6, 7, 8 with 400), average fielders, balls below 25° caught by an infielder. Main `01250b70` against `ba7efa86`.

| Caught by | Runner on | MLB 2022-24 | Before | After |
|---|---|---|---|---|
| Pitcher | First | 33 of 51 (65%) | 18 of 20 (90%) | 12 of 18 (67%) |
| Second baseman | First | 81 of 469 (17%) | 5 of 111 (5%) | 17 of 100 (17%) |
| Second baseman | Second | 56 of 251 (22%) | 11 of 64 (17%) | 9 of 61 (15%) |
| First baseman | First | 144 of 271 (53%) | 43 of 95 (45%) | 45 of 94 (48%) |
| Third baseman | First | 26 of 363 (7%) | 8 of 108 (7%) | 16 of 104 (15%) |
| Shortstop | First | 30 of 497 (6%) | 4 of 116 (3%) | 7 of 115 (6%) |
| Shortstop | Second | 57 of 252 (23%) | 18 of 60 (30%) | 23 of 64 (36%) |
| All infielders | All | 502 of 2,924 (17%) | 116 of 751 (15%) | 141 of 736 (19%) |

Scoring did not clearly change ([ledger](../metrics-ledger.md)). Pitchers threw over to first and second 84 times in 600 games, 138 before.

## Open

*Followed up in [doubled off by first, third and shortstop](2026-12-23-liner-double-offs.md).*

- **Third basemen now double off the runner on first too often**, 15% against 7%. The freeze did this.
- **Shortstops and the runner on second**, 36% against 23%. It was 30% before, and the difference is within chance.
- **First basemen with first and second occupied** still double off about half (17 of 33, against 20%), though they now play back. With only first occupied they are low (47% against 69%).
- Pitchers are few: 18 plays in 1,620 games.
- The simulator's group is chosen by launch angle and the major-league group by the scorer's label, so the two are not exactly the same balls.
