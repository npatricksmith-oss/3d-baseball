# How far clubs are apart (2026-12-26, #966)

**In short.** Clubs in a new league were nearly equal: in Season 1 their winning percentages spread by .054 (MLB .071 to .089). The cause is the draft that gave out all players just before Season 1. It undid what 12 winters of trades, signings and drafts had made. Now the draft comes before those winters, and Season 1 starts with the clubs that the winters leave. A new league has strong and weak clubs from the first day, about as far apart as in its later seasons. No rule holds a strong club back.

## 1. The gap

The season of 2026-12-26 (league seed 2026, [note](2026-12-26-hitters-apart.md#5-a-full-season)) against MLB's standings ([MLB Stats API](https://statsapi.mlb.com/api/v1/standings?leagueId=103,104&season=2025)):

| Spread between the 30 clubs | Our Season 1 | MLB 2021 | 2022 | 2023 | 2024 | 2025 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Winning percentage | .054 | .088 | .089 | .080 | .076 | .071 |

The runs scored less the runs allowed spread by 0.45 a game between our clubs, and by 0.73 to 0.88 in MLB. Luck alone gives .039 of winning percentage in 162 games. So in our league most of the spread was luck.

## 2. The cause

A club's strength is the `Value` of the men it puts on the field, in runs a game. In the season above it explains the clubs' real run difference well (slope 1.19, correlation .67).

| Spread of strength (old code, three leagues) | Season 1 | 2 | 3 | 4 to 7 |
| --- | ---: | ---: | ---: | ---: |
| Runs a game | 0.27 | 0.37 | 0.44 | about 0.47 |

So the clubs come apart by themselves in about four winters. A new league had made that way already: its history ends with 12 winters of real general managers. But then all 1,380 players were drafted again, the best man for each club in turn, and the clubs were level.

## 3. The change

In `bb_league::bootstrap` ([league-spec](../league-spec.md) §5.6):

- The snake draft comes first, then the 12 winters. The clubs, contracts and free agents of the last winter are those of Season 1.
- In those winters the weakest club picks first in the draft of young players. (Before, the order was random, because there were no records.)
- The general managers see players as the league's scouts do, with their mistakes. Two clubs that judge a man differently is one of the things that sets clubs apart.

| Spread of strength at the start | Runs a game |
| --- | ---: |
| Before | 0.27 |
| Now, if clubs knew each player exactly | 0.41 |
| **Now, with the scouts' mistakes** (24 leagues) | **0.43 to 0.45** |
| Now, 6 winters in place of 12 | 0.42 |
| Now, 20 winters | 0.46 |

So 12 winters are enough. Payrolls now go from about $41M to $99M in place of nearly equal ones.

## 4. What it means for a player of the game

- **The club you take can be good or bad.** Before, all 30 were nearly equal.
- Saved leagues do not change. Only a new league starts this way.
- The two clubs of a practice game have no history and stay as they were.

## 5. A greedy trader still gains nothing

Clubs that need different things say yes to more trades. So the test of the greedy trader ([league-spec](../league-spec.md) §7.6 item 2) was run again: one club takes every trade that it believes in.

| The trader | Before | Now |
| --- | --- | --- |
| Before Season 1, with his own scouts (4 leagues, 3 weeks) | gains nothing | gains nothing |
| Before Season 1, he sees every true skill (4 leagues) | +$1.0M in all | +$1.1M in all |
| Ten seasons, his own scouts, 120 games (4 leagues, made-up results) | gains in 13 of 40 seasons, -$2.0M a season | gains in 17 of 40 seasons, -$0.7M a season |
| Before Season 1, nobody makes scouting mistakes (4 leagues) | +$0.6M a league | +$3.7M a league |

He passes in every league that the Hub can make. The last row is a league without scouting mistakes, which the Hub does not offer. There the trader gains more, about 5% of the worth that he trades for, and never more than 10% of a trade.

## 6. A full season

From the strengths, the spread of winning percentage should be about .068 (an estimate). A season with games is not played yet: it comes after the fielding changes that go into main at the same time.

## 7. How to repeat

The test `bootstrap::tests::the_winters_set_the_clubs_apart` compares six leagues with and without the winters.

```
cd sim
cargo run --release -p bb_cli --bin sim-cli -- league new --seed 2026 --file season.bbl
cargo run --release -p bb_cli --bin sim-cli -- league advance --seasons 1 --file season.bbl
```
