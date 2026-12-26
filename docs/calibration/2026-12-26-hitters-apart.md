# How far hitters are apart (2026-12-26, #909)

**In short.** In MLB the men who swing hardest miss more. In our leagues they did not, so one man could have power and contact together, and 36 men hit 40 home runs in a season (MLB 4 to 7). Now a hard swing costs contact, and ten points of a contact skill count for 0.7 of what they did. Both numbers are fitted to MLB's hitters. The league's average man is the same man as before.

## 1. The question

The full season of 2026-12-26 ([note](2026-12-26-full-season.md)) had an average hitter near MLB's, but the men were too far apart: a spread of OPS of .116 against .079 to .086.

## 2. The method

- **MLB**: the qualified hitters of 2023 to 2025, 408 seasons, from Baseball Savant's [custom leaderboard](https://baseballsavant.mlb.com/leaderboard/custom?year=2025&type=batter&min=q) and [bat tracking](https://baseballsavant.mlb.com/leaderboard/bat-tracking?type=batter&minSwings=q&seasonStart=2025&seasonEnd=2025).
- **The game**: `hitter_spread` lets the nine regular hitters of each of 30 clubs bat 200 times against the league's own pitchers, without fielders.
- **One scale**: a ball in play is worth what MLB's balls of the same exit speed and launch angle are worth (24 whole days of 2024, 16,710 balls), and the chance of a home run is MLB's for the same distance and direction.
- **Without luck**: a "true" spread is what comes back. In MLB it is from the same men a year later, in the game from each man's own sample.
- "Ten points" are ten grades of `BatSpeed`, 2.81 mph. The slope compares men with each other. It does not say what one man gains when he swings harder.

## 3. What was wrong

| | MLB, true spread | Before | Now | MLB, ten points of bat speed | Before | Now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Strikeouts, % | 5.0 | 5.5, 6.4 | 5.0, 5.6 | +2.9 | +0.5, +0.8 | +2.8, +2.9 |
| Misses a swing, % | 5.7 | 6.2, 6.7 | 5.7, 6.2 | +3.8 | +1.0, +1.1 | +3.3, +3.4 |
| Expected wOBA | .027 | .043, .045 | .026, .026 | +.016 | +.029, +.027 | +.015, +.013 |
| Expected wOBA on contact | .043 | .051, .053 | .039, .039 | +.034 | +.045, +.046 | +.034, +.035 |
| Exit speed, mph | 2.0 | 2.8, 2.9 | 2.4, 2.6 | +1.6 | +2.6, +2.6 | +2.3, +2.3 |
| Hard-hit balls, % | 7.0 | 9.7, 9.9 | 8.8, 9.0 | +6.1 | +9.0, +8.9 | +8.2, +8.0 |
| Walks, % | 2.5 | 1.1, 1.2 | 1.0, 0.9 | +0.7 | +0.2, -0.2 | +0.5, 0.0 |

The two numbers are leagues 2026 and 7, before and after this change on one build. That build holds PR #884 (thin tips) and PR #887 (fast fielders) too.

The spread of bat speed itself is right: 2.65 mph in MLB, 2.9 to 3.0 in the league. So are the strikeouts, nearly. What was wrong is how they go together. In MLB power and strikeouts partly cancel out. In the game they were independent, so the good and the bad added up.

## 4. The change

In `bb_league::game_spec`, on the way from a player's grades to the game:

- `HARD_SWING_COST` 0.4: for each grade of `BatSpeed` above 50, a hitter times, places and corrects his swing like a man with 0.4 of a grade less. A slow swing gains as much. His eyes are not touched.
- `CONTACT_STEP` 0.7: the size of a step in `Vision`, `Timing`, `Adjustability` and `BatControl`. The steps in agent-models §10 were estimates.

A first number of 0.5 was tried without #884. It gave strikeouts +3.5 to +3.9 for ten points of bat speed, which is more than MLB's.

The stored skills and the grades do not change, so a saved league keeps its players, and its stars come down too. New players are made as before.

**What this number is.** It is a link between men, taken from the men who play. Part of it is the swing itself: a harder swing is harder to aim. Part of it is who gets to the majors: a man with neither power nor contact does not. The numbers cannot tell the two apart.

## 5. What it does to a season

This is an **estimate, not a season that was played**. Three leagues (11, 12 and 7) played 47 days each, 1,874 games. Every regular's home runs were then carried on to 162 games, with his rate pulled toward the average as far as the luck in 47 days asks for.

| | Season 2026, before | League 11 | League 12 | League 7 | MLB 2023–2025 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Men with 40 home runs | 36 | 2 | 14.5 | 4.7 | 4–7 |
| Most home runs | 78 | 43 | 62 | 48 | |
| Runs a club and game | 4.98 | 4.35 | 4.29 | 4.23 | 4.39–4.62 |

- The "before" season also lacks PR #884 and PR #887, so not all of the fall in runs is from this change.
- Our leagues have about 250 regulars and MLB has about 135 qualified hitters. With as many men as MLB, fewer would reach 40.

A hitter's skills are now worth less, so the weights in `Value` were measured again ([the third measurement](2026-12-25-value-weights.md#the-third-measurement-2026-12-26)).

## 6. What is left

- Exit speed and hard-hit balls still spread about 25% too wide, and a hard swing still gains about a third too much there.
- Walks spread less than half as much as MLB's (1.0 against 2.5 points).
- The mean strikeout rate rises a little.
- Clubs seldom rest a man, so about 250 hitters qualify.

## 7. How to repeat

```
cd sim
cargo run --release -p bb_league --example hitter_spread -- 2026 200 spread.csv
cargo run --release -p bb_league --example results_weight -- 11 1 1 47 league11.csv
```

`analysis/league/hitter_spread.py` compares the first file with MLB's hitters, and `analysis/league/value_weights.py` fits the weights to files of the second kind. What they need is written at the top of each script.
