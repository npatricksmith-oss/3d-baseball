# What a fielder's speed is worth (2026-12-26, #801)

## 1. Result

- **The fault.** In a league, one step of top speed (ten grade points, 1.5 ft/s) gave a fielder far more outs than it gives an MLB fielder.
- **Two causes, both now corrected in `bb_league::game_spec`:**
  1. *The first steps.* A fast man's push at the start was as much stronger as his top speed. MLB's fast men gain only about half of that in their first steps. The steps of `Acceleration` were also more than twice as wide as MLB players differ.
  2. *Straight in and straight back.* There an outfielder runs as the ball lets him, not flat out. A faster man still got all of his extra speed.
- **One step of top speed on MLB's own balls, outs a season for one man:**

| Position | Before | Now | MLB 2023 to 2025 |
| --- | ---: | ---: | ---: |
| 2B, 3B, SS | 9.3 ± 1.1 | 6.6 ± 1.0 | 2.6 ± 0.7 |
| LF, CF, RF | 10.7 | 8.2 | 6.3 ± 0.6 |

- **The same corrections make batters right.** One step of speed gives a team's hitters 27 more hits on a season's ground balls (before 32; MLB 29 to 35).
- **Average players do not change.** A game of average players is the same game as before.
- Infielders still gain more than MLB's (§6).

## 2. MLB

`analysis/statcast/speed_in_the_field.py` has the sources and prints this section.

- **Outs.** Savant gives each batted ball a responsible fielder and the chance that an average man makes the out. The outs over that chance, against the man's sprint speed, for 2,641 fielder seasons (every man, not only the regulars): 2B 5.8 ± 1.1, 3B 1.0 ± 1.1, SS 1.5 ± 1.3, LF 4.9 ± 1.0, CF 9.4 ± 1.0, RF 4.9 ± 0.9 outs a season for one step. The issue compared runs of regulars only, 0.7 ± 0.4 and 3.4 ± 0.5.
- **The way he runs.** For one ball that needs a run (25 ft and more, a chance of 3 to 99%): 0.048 outs straight in, 0.043 to the side, 0.035 straight back.
- **The start.** Statcast's running splits time a hitter every 5 ft on the way to first, 1,404 player seasons. A man 1 ft/s faster is 0.017 s quicker over the first 15 ft, 0.034 s over 30 ft and 0.111 s over 90 ft. Between men of one speed, the part that comes back the next year has an sd of 0.021 s over 30 ft.
- **Outfielders on the run.** Savant's Outfielder Jump, 642 seasons: 1 ft/s more gives 0.18 ± 0.06 ft in the first 1.5 s from the pitch's release and 0.83 ± 0.05 ft in the next 1.5 s.

## 3. What is built

A man's speed-up follows v(t) = v_max · (1 − e^(−t/τ)). His first push is v_max/τ. τ was the same for every top speed.

- **τ now grows with top speed:** with its power 0.5 for a fielder and 0.3 for a runner (his push builds up in another way). One step of `Acceleration` moves τ by 3%, before 8%. Checked against the splits and the jump:

| 1 ft/s more speed | Before | Now | MLB |
| --- | ---: | ---: | ---: |
| Runner, quicker over 15 ft | 0.024 s | 0.017 s | 0.017 s |
| Runner, over 30 ft | 0.042 s | 0.034 s | 0.034 s |
| Runner, over 90 ft | 0.120 s | 0.112 s | 0.111 s |
| Fielder, over 30 ft | 0.047 s | 0.034 s | 0.034 s |

  In 60 games with slower and with faster outfielders, one step gave +0.3 ft in the first 1.5 s and +1.4 ft in the next (MLB +0.27 and +1.25).
- **Straight in and straight back** an outfielder loses the same *share* of his top speed as the average man does. Before, he lost the same number of m/s.

| Outs for one ball, one step of speed | Before | Now | MLB |
| --- | ---: | ---: | ---: |
| Straight in (0 to 45°) | 0.073 | 0.053 | 0.048 ± 0.007 |
| To the side (45 to 135°) | 0.063 | 0.051 | 0.043 ± 0.003 |
| Straight back (135 to 180°) | 0.087 | 0.062 | 0.035 ± 0.005 |

Stored players keep their numbers and grades. Only what a game makes of them changed, so saved leagues open as before.

## 4. How the game was measured

- **Infield:** 3,000 of MLB's ground balls of 2024, each played twice with the same luck, by infielders of `Speed` 40 and of 60 (`bb_league` example `fielder_skill_replay`). Scaled to the 1,720 ground balls a team fields in a season.
- **Outfield:** 8,300 of MLB's balls with the run that MLB's man had to make (`bb_game` example `of_chance_replay`, the balls of the [catch note](2026-12-25-catch-chance-gate.md)), weighted back to all balls.
- On the game's own balls the numbers are higher. Before: 16.7 (infield) and 13.3 (outfield). More of our batted balls are ground balls, and more of those go up the middle, where an infielder must run (#167).

## 5. In a league

One league of 30 clubs (seed 11) played its first 620 games twice, with the old speed and with the new one, by the same players:

| Runs a season for a regular | Old | New |
| --- | ---: | ---: |
| True spread (sd) of range runs, 2B 3B SS | 23.4 | 19.2 |
| True spread, LF CF RF | 22.4 | 15.1 |
| One step of `Speed` and of `Acceleration` together, 2B 3B SS | 31.2 | 16.5 |
| One step of both, LF CF RF | 31.4 | 22.3 |

The spread has the luck of 47 days taken out. The errors of the steps are about 3 to 5 runs.

Value counts what the game gives, so its weights were measured again with 3,124 games:
[the second measurement](2026-12-25-value-weights.md#the-second-measurement-2026-12-26).

## 6. What is left

- **Infielders still gain about 2.5 times MLB's outs.** More than half of what is left are ground balls where the slower man must dive (1.5 s to get up) and has no throw. The ground that a faster man gains agrees with MLB. The part that MLB clubs hide by choosing who plays is not known.
- **The game's own balls double it.** 56% of our batted balls are ground balls (MLB 43%), and too many go up the middle ([#167](https://github.com/npatricksmith-oss/3d-baseball/issues/167)).
- **Straight back** a faster outfielder still gains 0.062 outs for one ball, against 0.035.
- **League players differ more in speed than MLB's.** Among the regulars at one position the spread is 0.85 to 0.95 steps, in MLB 0.57 to 0.80. The generator sets this.
- **Range runs give a man credit for balls that a team-mate would have caught.** So their spread is larger than the spread of Savant's outs, which count one responsible man for each ball.
