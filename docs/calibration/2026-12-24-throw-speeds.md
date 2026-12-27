# How hard fielders throw, against every tracked MLB throw (2026-12-24)

> **2026-12-26:** an outfielder no longer lobs the ball in when a runner would beat his best throw by only a little ([note](2026-12-26-hard-throw-on-triples.md)).

Issues [#125](https://github.com/npatricksmith-oss/3d-baseball/issues/125) (infielders' arms) and [#126](https://github.com/npatricksmith-oss/3d-baseball/issues/126) (outfielders throw at full effort too often). Before: main with PR #728 and PR #744.

## Result

Infielders and outfielders in the game threw harder than major leaguers when it mattered, and infielders threw softer than major leaguers on easy plays. Now an infielder throws nearly as hard every time, softer only when the throw is short, and an outfielder with no play lobs the ball in. The old hard feeds also hid a turn at second base that was far too slow; the man there now lets the ball go in 0.45 s, not 0.80 s, and the game keeps MLB's rate of double plays.

## 1. The data

Baseball Savant's arm-strength page serves every tracked throw of a player (`/leaderboard/arm-strength/<player>/<year>`: position, speed, play id). For 2024 that is 117,000 throws by 388 players. The play id joins a throw to MLB's play-by-play (`statsapi.mlb.com`), here for 600 random games (28,000 throws): who threw, where the ball was fielded, what came of it. `analysis/statcast/throw_speeds.py` fetches both and prints the tables below. A length is from the fielded spot (the hit coordinates, good to 1–2 m) to the base.

"Share" is a throw's speed against its thrower's own arm strength as Savant defines it: the mean of his hardest 1% of throws at first base, 5% at second, third and short, 10% in the outfield.

## 2. What was wrong

**The league means were the strong arms'.** The game took the "League Average" row the leaderboard prints. That row is the hardest share of all the league's throws put together, so most of them are the strongest arms' (computed here from the throws: 77.1, 79.3, 85.7, 86.9, 88.1, 89.7, 89.4 mph for 1B to RF in 2024, exactly the printed row). The average player is lower:

| mph | 1B | 2B | 3B | SS | LF | CF | RF |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Used until now | 79.3 | 79.1 | 84.9 | 86.1 | 87.4 | 89.6 | 90.7 |
| Average player, 2023–2026 | 75.2 | 78.2 | 83.6 | 84.5 | 86.3 | 88.3 | 89.1 |

**His hardest throws were taken for his usual full throw.** The issue asked for the infielders' competitive share: about half of their tracked throws are made at 60 mph or more (2B 38%, SS 50%, 3B 71%); the rest are tosses and flips. So a shortstop's hardest 5% is the top tenth of his real throws, 1.75 spreads over their mean. With the spread measured below, 6%, that puts their mean at about 0.9 of the figure, and the throws themselves say the same (§3).

**Easy throws were eased too much, close ones not enough.** A fielder in the game eased a throw he had time for, down to 80% of his arm. MLB's infielders do not (§3). And every double-play feed went at his whole arm: a shortstop fed second base at 75 mph, MLB's at 44.

## 3. How hard MLB infielders throw

Throws for an out on grounders, 45 mph and up (softer ones are flips), by length:

| Length, m | To first: throws, mean share | Spread | To second: throws, mean share | Flips to second |
| --- | --- | --- | --- | --- |
| 8–12 | 119, .75 | .08 | 42, .63 | 72% |
| 12–16 | 501, .78 | .09 | 110, .66 | 45% |
| 16–20 | 409, .80 | .09 | 119, .71 | 30% |
| 20–25 | 359, .84 | .09 | 209, .78 | 5% |
| 25–30 | 524, .86 | .07 | 62, .81 | 2% |
| 30–35 | 1,026, .89 | .06 | | |
| 35–40 | 920, .91 | .06 | | |
| 40–45 | 352, .91 | .06 | | |
| 45–60 | 143, .93 | .06 | | |

The second baseman, third baseman and shortstop lie on one curve. Exit speed, which decides how much time he has, does not move it (.89, .89, .91, .90, .90 from under 70 to over 100 mph). The feed of a double play is no harder than the feed for one out.

So the game now has one rule (`throwing::infield_share`): the share of his arm by length, one curve to first and home, one to second and third, and the 6% spread. Most of that spread is meant (he aims for the speed he throws at), so a softer throw is a little higher, not short; the old 3% error of speed is still in it. `ArmStrength` is his mean long throw, 0.93 of Savant's figure. A first baseman makes few full throws and his figure is his hardest 1%, so his arm is set from his throws to second (100 throws of 20–32 m, .885 of the figure): 1.02.

## 4. How hard MLB outfielders throw

| Situation | Throws | Mean share | Middle |
| --- | --- | --- | --- |
| Put a runner out | 98 | .95 | .96 |
| Sacrifice fly | 213 | .92 | .94 |
| Caught, a runner moved up | 164 | .88 | .91 |
| Double, bases empty | 549 | .86 | .88 |
| Single, runner on second | 656 | .85 | .89 |
| Single, runner on first | 882 | .75 | .75 |
| Single, bases empty | 2,120 | .69 | .69 |
| Caught, nobody moved | 2,790 | .66 | .66 |

A full throw is .955 of the figure. With nobody to stop he lobs it at .66, 0.69 of his arm (`LOB_EFFORT`). In between, the game's outfielder throws as hard as he must to hold the runners he sees moving: for each, the next base his hardest throw would keep the runner from is one his throw must have the ball at `HOLD_MARGIN_S` before the runner could be there. That margin, 1.0 s, is fitted to the table (36 games each; mean share after singles and doubles with the bases empty: .73 and .80 at 0.75 s, .79 and .87 at 1.5 s; MLB .69 and .86).

## 5. The turn at second base

With MLB's throw speeds alone, double plays fell by a third. The fielders were not the cause: MLB's feeds are this soft. The man who turns it held the ball too long. The game gave him 0.80 s from catch to release, the middle of a coaching norm that nobody measured. What is known:

| Source | Catch to release |
| --- | --- |
| Five pivots of 2024 timed on MLB video ([runner-race note §9](2026-12-07-runner-race.md)); the catch is often hidden, so a time can be up to 0.1 s short | 0.32, 0.40, 0.42, 0.45–0.55, about 0.6 s |
| Weiskopf, *Sports Illustrated*, September 1961, quoted by Smith 1967 | 0.3–0.5 s |
| [Smith 1967](https://thekeep.eiu.edu/theses/4205/): five college freshmen, foot on the bag to the ball at first, quickest of three ways. The ball was already in the hand, so this is a lower limit | 1.32 s to the ball at first; about 0.4 s if the throw flies for 0.9 s (my estimate) |
| J.J. Hardy, one play (FanGraphs 2014, [pivot note](2026-11-14-tag-ups.md#6-double-play-pivots)) | 0.67 s |
| Coaching pages, no measurement | 0.7–0.9 s |

So the value is not firm by itself. The double plays decide it (120 games each, seeds from 3000; MLB from the [double-plays note](2026-12-08-double-plays.md)):

| | Double plays per opportunity | Per chance | From 1B | 2B | 3B | SS | P |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MLB 2024 | 9.8% | 33% | 23% | 44% | 40% | 54% | 26% |
| Before | 10.0% | 29% | 16% | 33% | 35% | 51% | 29% |
| New throws, turn 0.80 s | 6.4% | 18% | 10% | 18% | 18% | 30% | 28% |
| New throws, turn 0.60 s | 8.5% | 23% | 13% | 28% | 27% | 40% | 24% |
| **New throws, turn 0.45 s** | 10.3% | 29% | 24% | 37% | 29% | 49% | 29% |

An opportunity is a plate appearance with a runner on first and fewer than two out; a chance is a ground ball in one. The turn is now 0.45 s (`PIVOT_S_50`), the middle of the video times. The throw to first on it is a little harder than a fielded ball's over that length: 71.1 mph from second basemen (362 throws, .905 of the figure) and 74.5 mph from shortstops (279, .876), so `PIVOT_SHARE` is 0.96 of his arm.

## 6. When to go for the lead runner

The soft feeds also cost forces at second. With 0–1 out and a grounder to an infielder, the runner from first was put out at second 48.5% of the time before this change and 41.8% with the new throws (`caught_probe`, 150 games, 655 and 620 runners). MLB: 66% ([runner-race note §6](2026-12-07-runner-race.md)). Batters who reached on a fielder's choice fell to 0.35 a team-game (300 games; MLB 0.88), under the floor of the test `fielders_choice_rates`.

In 80 games, on 243 grounders to the first, second or third baseman or the shortstop, about 40 times the fielder read an 80–97% chance of the out at second as he picked the ball up, and threw to first. His rule scores a play p² × weight, with 0.9 for first and 1.0 for second, so it takes second only from 95%. The 0.9 had no source.

The value of the two outs is known. By the run-expectancy table the runners already use (2021–24, Clemens, FanGraphs), with a runner on first:

| | Safe everywhere | Out at first | Out at second | Break-even |
| --- | --- | --- | --- | --- |
| Nobody out | 1.51 | 0.71 | 0.54 | 0.80 / 0.97 = 82.5% |
| One out | 0.94 | 0.33 | 0.23 | 0.61 / 0.71 = 85.9% |

So the weight of first is now the square of those, 0.68 and 0.74 (`FIRST_OUT_W`). The chance of a second out behind the force is added as before. The same weight counts against a play at third or home, where the table asks for even less than the rule still does (first and second, nobody out: 67% at third; the rule asks for 79%).

Result: forced out at second 47.9% (637 runners, 150 games), as often as before the soft feeds but still far from MLB's 66%. Fielder's choices 0.44 a team-game (0.35 without the rule), so the test passes with its limits unchanged. Double plays 10.8% of opportunities (120 games, 199 of 1,842; 10.3% without the rule, 10.0% before this change, MLB 9.8%; one standard error is 0.7 points).

What is left is a race against the clock. Medians when a shortstop or second baseman picks the ball up: 1.8 s after contact, the runner 1.4 s from second, the ball 1.1–1.3 s from there. In 20–36% of the plays he waits for the man who covers the bag. The first measurement, 64–67% on 2026-12-07, was before the longer leads (#695) and the infielders' slower speed-up (#680); nobody measured it after them.

## 7. Left alone

- **The spread between players.** The league draws arms with σ 2.2 m/s (4.9 mph) at every position. The players' own figures spread 3.1 mph at 2B, 2.6 at 3B, 3.9 at SS, 4.1 at 1B, 3.2–3.5 in the outfield (2024, 200 throws or more, sampling noise taken out).
- **The pitcher's and the catcher's throws to bases.** No tracked throws are published for them on this page. The pitcher still throws a short ball to first at up to his whole arm.
- **Infielders' throws with no play** (a lob back to the pitcher): the game's are rare and harder. They change nothing on the field.
- **The force at second** is still too rare (§6, issue [#769](https://github.com/npatricksmith-oss/3d-baseball/issues/769)).
- **Infield hits** stay too common (0.104 of ground balls, 0.092 before, MLB 0.074), as the [ground-ball-hits note](2026-12-23-ground-ball-hits.md) left them. MLB's infielders throw no harder on the balls that become infield hits than on outs (shortstop, 35–45 m: .84 against .90), so their throws are not the place to look.

## 8. Games

**Throw speeds**, 200 games from seed 1000 (`examples/throw_speeds.rs`, printed by `throw_speeds.py --sim`), after the change. Infielders' throws for an out on grounders: 64 mph from second basemen to first, 74.5 from third basemen, 74.4 from shortstops; feeds to second 38, 62 and 46 mph (MLB on double plays: 43, 66, 42). Outfielders' throws at 80 mph and more a team-game:

| | LF | CF | RF |
| --- | --- | --- | --- |
| Before | 1.57 | 1.77 | 2.17 |
| After | 0.28 | 0.47 | 0.59 |
| MLB 2024 | 0.43 | 0.51 | 0.51 |

By situation (share of Statcast's figure, after, MLB in brackets): caught with the bases empty .66 (nobody moved: .66), single with the bases empty .74 (.69), runner on first .81 (.75), runner on second .81 (.85); double with the bases empty .79 (.86), runner on first .88 (.88), runner on second .84 (.88).

**Full games**, 300 per set (all rows in the [ledger](../metrics-ledger.md)): runs per team-game 3.70 → 3.88 [3.81 → 3.97], hits on grounders .248 → .262 [.248 → .256] (MLB .242). Fewer of the batters who reach do so on a fielder's choice. On MLB's own mix of ground balls (50,298 of 2024, 130 games of the game's each side) the hit rate does not move, .226 → .225; the rest of the gap is where our batters hit them.

**Runners**, 300 games (`extra_base_rates`, seeds 0–149 and 1000–1149):

| | Before | After | MLB |
| --- | --- | --- | --- |
| First to third on a single | 28.7% | 29.2% | 31.7% |
| Second to home on a single | 57.5% | 59.5% | 61.7% |
| First to home on a double | 39.9% | 42.0% | 38–39% |
| Doubles a team-game | 1.61 | 1.75 | 1.60 |
| Triples a team-game | 0.02 | 0.07 | 0.15 |

An advance of 1–2 points is inside the noise of 300 games; the triples (10 → 40) are not. The throw speeds by situation, the .226 → .225 on MLB's mix and the infield hits (§7) were measured before the choice rule of §6, which changes no throw's speed.
