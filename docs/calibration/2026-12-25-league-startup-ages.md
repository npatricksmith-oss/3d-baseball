# Player ages at the start of a league, and 20 seasons with games (2026-12-25)

Issues [#314](https://github.com/npatricksmith-oss/3d-baseball/issues/314),
[#315](https://github.com/npatricksmith-oss/3d-baseball/issues/315) and
[#319](https://github.com/npatricksmith-oss/3d-baseball/issues/319).

## 1. The problem

A new league started with players of 28.3 years on average. In later seasons the average was about
26.5. So the first ten years of each league had a trend that no real cause explained.

The startup history kept the players with the best Value now. The clubs keep the players with the
best worth, and worth also counts the future. So the clubs replaced old players with young ones in the
first winters.

## 2. The change

The last 12 of the 40 years of the history are now real offseasons: the same code, general managers
and money as in the league ([league-spec](../league-spec.md) 5.6). No games are played in them.

A first trial only changed the rule of the history from Value to worth. It closed about half of the
gap (27.5 against 26.5) and made the hitters too good, so it was not kept.

## 3. Result: 50 offseasons without games

30 clubs, seed 12, players on a club.

| | Start, before | Start, now | Mean of years 10 to 50, now |
| :--- | ---: | ---: | ---: |
| Mean age (years) | 28.26 | 26.70 | 26.50 |
| Mean Value of hitters | +0.72 | −1.17 | −2.65 |
| Mean Value of pitchers | not kept | +6.85 | +7.25 |
| Mean fastball (m/s) | not kept | 42.26 | 42.28 |
| Mean bat speed (m/s) | not kept | 32.29 | 32.21 |

The hitters still lose about 1.5 of Value after the start; before the change they lost about 3.
The startup of 30 clubs takes about 1 second.

@@TWENTY@@
