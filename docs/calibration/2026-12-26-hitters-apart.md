# How far hitters are apart (2026-12-26, #909)

**In short.** In MLB the men who swing hardest miss more. In our leagues they did not, so one man could have power and contact together, and 36 men hit 40 home runs in a season (MLB 4 to 7). Now a hard swing costs contact, and ten points of a contact skill count for 0.7 of what they did. Both numbers are fitted to MLB's hitters. The league's average man is the same man as before.

## 1. The question

The full season of 2026-12-26 ([note](2026-12-26-full-season.md)) had an average hitter near MLB's, but the men were too far apart: a spread of OPS of .116 against .079 to .086.

## 2. The method

- **MLB**: the qualified hitters of 2023 to 2025, 408 seasons, from Baseball Savant's [custom leaderboard](https://baseballsavant.mlb.com/leaderboard/custom?year=2025&type=batter&min=q) and [bat tracking](https://baseballsavant.mlb.com/leaderboard/bat-tracking?type=batter&minSwings=q&seasonStart=2025&seasonEnd=2025).
- **The game**: `hitter_spread` lets the nine regular hitters of each of 30 clubs bat 200 to 400 times against the league's own pitchers, without fielders.
- **One scale**: a ball in play is worth what MLB's balls of the same exit speed and launch angle are worth (24 whole days of 2024, 16,710 balls), and the chance of a home run is MLB's for the same distance and direction.
- **Without luck**: a "true" spread is what comes back. In MLB it is from the same men a year later, in the game from each man's own sample.
- "Ten points" are ten grades of `BatSpeed`, 2.81 mph. The slope compares men with each other. It does not say what one man gains when he swings harder.

## 3. What was wrong

| | MLB, true spread | Before | Now | MLB, ten points of bat speed | Before | Now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Strikeouts, % | 5.0 | 5.8 | 5.2 to 5.5 | +2.9 | +1.0 | +2.9 to +3.4 |
| Misses a swing, % | 5.7 | 6.3 | 5.7 to 5.9 | +3.8 | +1.0 | +2.9 to +3.6 |
| Expected wOBA | .027 | .042 | .026 | +.016 | +.027 | +.011 to +.015 |
| Expected wOBA on contact | .043 | .050 | .034 to .039 | +.034 | +.045 | +.030 to +.037 |
| Exit speed, mph | 2.0 | 2.8 | 2.5 | +1.6 | +2.6 | +2.3 to +2.4 |
| Hard-hit balls, % | 7.0 | 9.5 | 8.3 to 8.6 | +6.1 | +8.9 | +7.8 to +8.1 |
| Walks, % | 2.5 | 1.1 | 1.1 to 1.3 | +0.7 | +0.1 | +0.1 to +0.4 |

"Before" is league 2026. "Now" is leagues 2026, 7 and 11.

The spread of bat speed itself is right: 2.65 mph in MLB, 2.85 in the league. So are the strikeouts, nearly. What was wrong is how they go together. In MLB power and strikeouts partly cancel out. In the game they were independent, so the good and the bad added up.

## 4. The change

In `bb_league::game_spec`, on the way from a player's grades to the game:

- `HARD_SWING_COST` 0.4: for each grade of `BatSpeed` above 50, a hitter times, places and corrects his swing like a man with 0.4 of a grade less. A slow swing gains as much. His eyes are not touched.
- `CONTACT_STEP` 0.7: the size of a step in `Vision`, `Timing`, `Adjustability` and `BatControl`. The steps in agent-models §10 were estimates.

0.5 for the first number gave strikeouts +3.5 to +3.9 for ten points of bat speed, which is more than MLB's.

The stored skills and the grades do not change, so a saved league keeps its players, and its stars come down too. New players are made as before.

**What this number is.** It is a link between men, taken from the men who play. Part of it is the swing itself: a harder swing is harder to aim. Part of it is who gets to the majors: a man with neither power nor contact does not. The numbers cannot tell the two apart.

