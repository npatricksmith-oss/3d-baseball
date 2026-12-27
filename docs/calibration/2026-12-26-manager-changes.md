# How often clubs change managers (2026-12-26)

**In short.** In a league, 21% of the clubs now start a season with another manager. In the big
leagues it was 23% from 1998 to 2018. After a bad season it is 38% (big leagues: 40%). A person's club never changes
its manager by itself (#776, `bb_league::skipper`).

## The big leagues

Source: the `Managers.csv` and `People.csv` files of the
[Lahman baseball database](https://github.com/cbwinslow/baseballdatabank), the 30 clubs from 1998 to
2018. A change is a club whose first manager of the next season is not its first manager of this
one: 630 club-seasons, for every reason (dismissed, left, retired).

| Share of wins | below .400 | .400 to .449 | .450 to .499 | .500 to .549 | .550 to .599 | .600 or more |
|---|---:|---:|---:|---:|---:|---:|
| Another manager next season | 40% | 41% | 24% | 13% | 15% | 3% |

| His season with the club | 1st | 2nd | 3rd or 4th | 5th to 7th | 8th or later |
|---|---:|---:|---:|---:|---:|
| Another manager next season | 6% | 21% | 30% | 27% | 25% |

- Of the new managers, 68% had managed in the big leagues before.
- Of the men who left a club and managed again, 93% did so within five years.
- Ages: half are 53 or older, and 80% are 44 to 63. In a man's first season as a manager half are 48 or older, and 80%
  are 41 to 55.

## What the league does

The chance uses the record in five groups and his years in three (1st, 2nd, later), and is close to
these tables. In a season shorter than 162 games a bad record counts for less.

The test `clubs_change_managers_as_often_as_in_the_big_leagues` plays 200 winters of 30 clubs with
made-up records:

| | League | Big leagues |
|---|---:|---:|
| All clubs | 21% | 23% |
| Below .450 | 38% | 40% |
| .450 to .499 | 21% | 24% |
| .500 to .549 | 14% | 13% |
| .550 to .599 | 14% | 15% |
| .600 or more | 4% | 3% |
| The new man has managed before | 66% | 68% |

## Limits

- Clubs change managers only in the winter. In the big leagues some also go during a season.
- The chances are from records only. A club does not ask if the manager was the cause.
- All managers of a new league start in their first season with their clubs, so few go after Season 1.
