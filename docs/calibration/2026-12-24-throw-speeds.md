# How hard fielders throw, against every tracked MLB throw (2026-12-24)

Issues [#125](https://github.com/npatricksmith-oss/3d-baseball/issues/125) (infielders' arms) and [#126](https://github.com/npatricksmith-oss/3d-baseball/issues/126) (outfielders throw at full effort too often). Before: main with PR #728 and PR #744.

## Result

Infielders and outfielders in the game threw harder than major leaguers when it mattered, and infielders threw softer than major leaguers on easy plays. Now an infielder throws nearly as hard every time, softer only when the throw is short, and an outfielder with no play lobs the ball in. RESULT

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

So the game now has one rule (`throwing::infield_share`): the share of his arm by length, one curve to first and home, one to second and third, and the 6% spread. `ArmStrength` is his mean long throw, 0.93 of Savant's figure. A first baseman makes few full throws and his figure is his hardest 1%, so his arm is set from his throws to second (100 throws of 20–32 m, .885 of the figure): 1.02.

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

## 5. Left alone

- **The spread between players.** The league draws arms with σ 2.2 m/s (4.9 mph) at every position. The players' own figures spread 3.1 mph at 2B, 2.6 at 3B, 3.9 at SS, 4.1 at 1B, 3.2–3.5 in the outfield (2024, 200 throws or more, sampling noise taken out).
- **The pitcher's and the catcher's throws to bases.** No tracked throws are published for them on this page. The pitcher still throws a short ball to first at up to his whole arm.
- **Infielders' throws with no play** (a lob back to the pitcher): the game's are rare and harder. They change nothing on the field.

## 6. Games

GAMES
