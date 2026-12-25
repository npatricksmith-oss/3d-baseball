# Putouts, assists and errors (2026-12-25, #331)

**In short.** The game now says who made each out, who helped, and who made each error. Play on the field did not change. A club makes 95 errors in 162 games (MLB 84), its fielding percentage is .984 (MLB .985), and 7.3% of runs are unearned (MLB 8.1%). The total is near MLB, but the mix is not: our fielders throw too many balls away and fumble too few.

## 1. What was missing

A ball that went through a fielder's hands counted as a hit, because nothing in the log said that an average man makes that play. Putouts and assists existed on steals and pickoffs alone, and nearly every run was earned.

## 2. How an error is decided

The game writes the facts and the scorer rules (rules-spec §10.1–10.3, OBR 9.12).

1. A glove does not hold a ball, or a throw goes wide. The game writes who, when, how far he reached, and how fast the ball came.
2. After the play it works out a clean play from that moment: an average man at that position, with an average arm.
3. The scorer charges an error when the chance was ordinary and the clean play beats the runner by 0.15 s.

An ordinary chance: the man is on his feet, does not have to stretch, and the ball is in the air or slower than 35 m/s (78 mph). The first rule in rules-spec was stricter: a glove within 0.7 of his reach, and 0.2 s in place. With it, 4 of 43 fumbles in 60 games were errors. But our average infielder holds more than 99 of 100 balls that he meets on his feet, near or far, set or on the run. A play he makes 99 times in 100 is ordinary effort, so those two conditions went.

The 0.15 s, the 35 m/s, and the distances for a wild throw (1.0 m and 2.5 m) are estimates, not measurements.

## 3. Against MLB

One club, 162 games. The game: 240 games (seeds 1000–1239), `errors_probe 240 1000`. MLB: the mean of 2023, 2024 and 2025 from the [MLB Stats API](https://statsapi.mlb.com/api/v1/teams/stats?season=2024&sportIds=1&stats=season&group=fielding&gameType=R), `analysis/league/fielding_totals.py`.

| | The game | MLB |
| --- | --- | --- |
| Putouts | 4,337 | 4,309 |
| Assists | 1,598 | 1,383 |
| Errors | 95 | 84 |
| of these, throws | 77 | 41 |
| of these, all others | 19 | 43 |
| Fielding percentage | .984 | .985 |
| Unearned runs | 7.3% | 8.1% |

| Position | Errors | MLB | Assists | MLB |
| --- | --- | --- | --- | --- |
| Pitcher | 5 | 11 | 247 | 123 |
| Catcher | 0 | 11 | 33 | 59 |
| First base | 6 | 7 | 119 | 101 |
| Second base | 11 | 10 | 415 | 398 |
| Third base | 31 | 16 | 352 | 290 |
| Shortstop | 25 | 16 | 409 | 389 |
| Left field | 4 | 4 | 5 | 8 |
| Center field | 7 | 4 | 7 | 6 |
| Right field | 6 | 5 | 9 | 9 |

## 4. What it did to the numbers

600 standard games were played before and after. Every figure that describes play is the same: runs, strikeouts, walks, home runs, pitches, steals. Only the rulings moved. A ground ball is a hit .243 [.235] of the time, from .275 [.268], because an error is no longer a hit (MLB .242).

## 5. What it shows about the fielders

None of this is corrected here. It is work for the physics ([#873](https://github.com/npatricksmith-oss/3d-baseball/issues/873)).

- **Throws.** 77 throwing errors against 41. The third baseman and the shortstop make most of them. In the plays looked at, about half were throws 1 to 2.5 m off the mark that the first baseman caught in time, but off the bag.
- **Fumbles.** 19 against 43. An infielder on his feet misses about 0.7% of ground balls (4 of 457 in 25 games).
- **Pitchers' assists.** Twice MLB's. The game has too many ground balls, and too many of them go to the pitcher.
- **Catchers.** No errors and half the assists. The game has no passed ball, and few throws to a base after a bunt or a tap.

## 6. Not done

- A dropped foul fly that keeps a batter alive (9.12(a)(2)), and errors for interference or obstruction.
- A walk charged to the pitcher who left in the middle of it is not followed when the inning also has an error (9.16(h)).
- Seasons with games from before this change show a dash for these columns.
