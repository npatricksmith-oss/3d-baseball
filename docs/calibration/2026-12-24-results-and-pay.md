# How much a player's results say about him

**In short.** Clubs now let results count much more when they price a player (#329). After a full
season, a club moves its number about 67% of the way from the grades to the results for a regular
hitter, 25% for a starter and 18% for a reliever, at most 6 runs (before: 7%, 2% and 3%). The reason is measured: the grades leave out a large part of what
a player does, and most of that part is fielding.

**Changed on 2026-12-25 (#317):** the Value weights are measured now and count fielding by position.
The hitters' number fell from 8.5 to 4.5, and the weight of a full season from about 67% to 49%.
See [the new note](2026-12-25-value-weights.md). The numbers below are from before that change.

## The question

A club has two sources for a player: its scouts' grades and his results. `EvidenceConfig::model_sd`
says how far results can truly differ from exact grades ([stats-engine-spec §8.2](../stats-engine-spec.md)).
It was 0, so results only helped to see through the scouts' errors. The owner asked for a measured
season in place of a guess (2026-12-24).

## The method

One season mixes skill with luck. So the same season was played again with the same players and
other luck (`sim/crates/bb_league/examples/results_weight.rs`, league seed 7, 30 clubs):

- one full season: 2,430 games, 4.54 runs a team-game;
- its first 47 days four more times: 630 games each, 4.50, 4.31, 4.65 and 4.29 runs.

A player's *difference* is his results less what his exact grades promise. Luck is new each time.
The part that comes back each time is the player's own. `analysis/league/results_weight.py`
takes the mean product of one player's differences in two copies, which has no luck in it, and
takes off the part that club-mates share (park and defense).

## The result

In Value runs a season. The error comes from drawing the 30 clubs again 1,000 times.

| | Players | Own part, variance | Own part, sd | Now used | Luck in a full season, variance |
|:---|---:|---:|---:|---:|---:|
| Hitters | 380 | 76.3 ± 10.0 | 8.7 | 8.5 | 35 |
| Starters | 319 | 42.3 ± 17.2 | 6.5 | 6.5 | 115 |
| Relievers | 98 | 7.6 ± 3.8 | 2.75 | 2.5 | 11 |

The numbers are rounded down to a half, because this is one league. The luck column is from the four
parts, which count the luck in fielding. The three kinds differ too much for one number.

**What the grades leave out.** For hitters, in real runs a season: batting runs that come back
and are not in the grades have an sd of about 12, range runs in the field about 18 (shortstops about 29).
The Value weights are a first guess (league-spec §7.1) and hardly count fielding. The better cure is to
fit those weights again (#314, #317). When that is done, measure this again: the number must fall.

**A Value run is worth more than one run.** The fitted slope of a full season is 2.5 real runs for a hitter,
1.1 for a starter and 3.7 for a reliever. The old upper limit of 2 cut off the first and the
last, so it is 4 now.

**Fielding luck.** The old noise counted only the luck in batting. A hitter's results include his range runs,
so the luck in those counts too now (`rates::range_luck`).

## Does it help?

Clubs read the four parts (2,520 games, about one season) and predicted the other full season. The
share of the spread between players that they predicted (R², within each role; "old rule" is `model_sd` 0):

| | Old rule | New rule | New rule, cap 15 |
|:---|---:|---:|---:|
| Hitters | 0.39 | 0.54 | 0.60 |
| Starters | 0.22 | 0.29 | 0.29 |
| Relievers | 0.27 | 0.34 | 0.34 |

This is the same league and the same players that gave the numbers, so it checks the rule and not
its fit to another league. The result for hitters is flat: 6 gives 0.54 and 13 gives 0.54.

## The effect on pay

After one season (regulars; public view, which sets the asking prices):

| | Weight, middle (5% to 95%) | Asking price moves, average | At most | At the cap of 6 runs |
|:---|---:|---:|---:|---:|
| Hitters | 67% (53% to 77%) | $1.7M | $7M | 96 of 244 |
| Starters | 25% (20% to 28%) | $0.8M | $7M | 9 of 145 |
| Relievers | 18% (13% to 22%) | under $0.05M | under $0.5M | 0 of 91 |

The cap of 6 Value runs did not change. It holds back about 4 in 10 regular hitters, and a wider cap
would predict better (table above). It stays until the Value weights are fitted again, because it keeps a
wrong fielding number from setting a player's whole price.

## Limits

- One league (seed 7), its first season, before any player ages or moves.
- The four parts are April and May only.
- Regular: at least 400 plate appearances, 350 outs for a starter, 120 for a reliever.
- No change to a game: only the winter's prices read this.

## Do it again

```
cd sim && cargo run --release -p bb_league --example results_weight -- 7 1 4 47 rows.csv   # about 1 h 50 min on 4 cores
python3 analysis/league/results_weight.py rows.csv
```
