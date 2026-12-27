# How many players reach the Hall of Fame

**In short.** The limit of 500 runs for a career was a guess (#326, #327). With it, our Hall of Fame is about as
hard to reach as the real one. So the limit stays. A limit of 600 would also be inside the real range.
Fewer pitchers get in than in real baseball.

## The question

A player who leaves the league goes into the Hall of Fame when his season scores add up to 500 runs above
a spare player (league-spec §12.1 B8). The best hitters of one measured league had 95 to 130 runs in a
season, so four or five such seasons looked like enough, and 500 looked too low.

## The method

Careers need decades of full seasons, and one full season of real games takes about two hours on four cores. So two
measurements are put together:

1. **Real games:** 630 games of a 30-club league (seed 7), with `examples/results_weight.rs`. They give the
   score that a player's Value and position promise, the luck in it, and how clubs share the playing time.
2. **Fifty seasons:** four 12-club leagues (seeds 51 to 54), with `all_cpu_seasons`. The clubs, contracts, trades,
   ages and skills are the league's own. The results of the games are made up.

Each player then gets the score that (1) promises for each season of (2), with new luck each season
(`analysis/league/hall_of_fame.py`). Only careers that ended in seasons 20 to 49 count: 4,455 players. Who retires
earlier had a part of his career before the league began.

## The result

| Limit (runs) | New members in ten years, 30 clubs | Future members on each club | Of all players | Of players with ten seasons |
|---:|---:|---:|---:|---:|
| 400 | 55 | 2.7 | 5.9% | 14.7% |
| **500** | **33** | **1.7** | **3.6%** | **8.9%** |
| 600 | 20 | 1.1 | 2.2% | 5.4% |
| 700 | 13 | 0.7 | 1.4% | 3.4% |
| Real, 1969 to 1992 | | 1.5 | | |
| Real, born 1940 to 1979 | | | 1.1% | 4.3% |
| Real, all years | | 0.7 to 2.1 | 1.6% | 7.1% |

The real numbers are from [Jay Jaffe's counts at
FanGraphs](https://blogs.fangraphs.com/cooperstown-notebook-insights-from-the-spreadsheets-part-2). They rise when more old
players are elected. The share of all players says less, because our league has no injuries
and so few players who come up for some games only.

Great seasons alone are not enough, because players also have ordinary years. The best season score in a
12-club league is 108 on average, and the best career is about 1,400.

## Limits

- **Pitchers:** 17% of the members with the limit of 500 are starters, and none are relievers. One Value run of a starter
  gives 0.9 runs of score, against 2.6 for a hitter, so starters differ less. A lower limit for pitchers would change
  this. It is not built.
- The scale comes from one league. The error of the slope is 8% for hitters, about 30% for starters and relievers.
- Nobody gets hurt yet. Injuries will make careers shorter. Measure again then.
- Skills that our game counts too much also count here. Speed in the field was the largest
  ([#801](https://github.com/npatricksmith-oss/3d-baseball/issues/801), corrected 2026-12-26, after this measurement).

## How to repeat it

```
cd sim
cargo run --release -p bb_league --example results_weight -- 7 0 0 47 /tmp/games.csv
PEOPLE=/tmp SEED=51 SEEDS=4 CLUBS=12 cargo test --release -p bb_league --lib trade::tests::all_cpu_seasons -- --ignored --nocapture
python3 ../analysis/league/hall_of_fame.py /tmp/games.csv -- /tmp/people-5*.csv
```

On four cores the first takes about 30 minutes, and the second about 50.
