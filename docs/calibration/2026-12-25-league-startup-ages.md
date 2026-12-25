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

One more effect: the clubs make fewer trades in the week before opening day, 1.9 on average against
4.0 before (30 clubs, 8 leagues; 0.4 against 0.8 with 12 clubs, 30 leagues). The players now fit their
clubs' rules from the start. Earlier runs showed the same after season 1: 32 trades in season 1, then
7 and 8 ([league-spec](../league-spec.md) 12.1, B7).

## 4. Result: 20 short seasons with games

One league of 8 clubs with 10 games each (seed 31), from a save file, all clubs run by the
computer: 1,559 games with the farm games and the playoffs, and 19 off-seasons. `league verify`
finds no fault, and the example `long_test` finds no impossible number in season 20. The games were
played with the game code of commit `041b18ca`. The table comes from `long_test`.

| Season | Runs a team a game | K% | BB% | HR a team a game | Mean age | Fastball (m/s) | Bat speed (m/s) | Champion |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :--- |
| 1 | 4.28 | 25.0 | 9.7 | 1.19 | 26.70 | 42.48 | 32.12 | Detroit Foundry |
| 2 | 3.35 | 25.5 | 8.1 | 1.05 | 26.58 | 42.45 | 32.17 | Cleveland Ironmen |
| 3 | 3.55 | 24.3 | 9.1 | 1.02 | 26.62 | 42.37 | 32.20 | Detroit Foundry |
| 4 | 4.46 | 21.8 | 9.0 | 1.26 | 26.60 | 42.32 | 32.21 | Boston Lanterns |
| 5 | 3.38 | 23.5 | 7.8 | 0.99 | 26.66 | 42.25 | 32.27 | Detroit Foundry |
| 6 | 4.26 | 23.1 | 7.3 | 1.45 | 26.78 | 42.28 | 32.22 | Tampa Pelicans |
| 7 | 3.26 | 24.1 | 7.3 | 1.05 | 26.83 | 42.22 | 32.11 | Detroit Foundry |
| 8 | 3.77 | 22.8 | 7.4 | 1.10 | 26.68 | 42.19 | 32.16 | Chicago Smokestacks |
| 9 | 4.04 | 24.0 | 7.6 | 1.30 | 26.50 | 42.24 | 32.18 | Cleveland Ironmen |
| 10 | 3.46 | 23.2 | 9.3 | 0.82 | 26.50 | 42.26 | 32.14 | Detroit Foundry |
| 11 | 4.11 | 24.4 | 9.2 | 1.19 | 26.70 | 42.34 | 32.10 | Baltimore Stevedores |
| 12 | 4.21 | 22.9 | 9.0 | 1.25 | 26.53 | 42.32 | 32.14 | Baltimore Stevedores |
| 13 | 3.62 | 24.3 | 8.6 | 1.09 | 26.65 | 42.36 | 32.07 | Detroit Foundry |
| 14 | 4.53 | 23.1 | 8.1 | 1.34 | 26.70 | 42.28 | 32.06 | Chicago Smokestacks |
| 15 | 3.95 | 24.3 | 8.5 | 1.24 | 26.70 | 42.30 | 32.12 | Detroit Foundry |
| 16 | 4.40 | 23.4 | 8.9 | 1.36 | 26.73 | 42.28 | 32.17 | Boston Lanterns |
| 17 | 4.65 | 23.0 | 8.1 | 1.52 | 26.68 | 42.27 | 32.20 | Boston Lanterns |
| 18 | 4.86 | 23.4 | 8.9 | 1.38 | 26.52 | 42.34 | 32.20 | Boston Lanterns |
| 19 | 4.10 | 22.7 | 7.9 | 1.39 | 26.60 | 42.33 | 32.26 | Boston Lanterns |

Season 20 (its off-season is not played yet): 3.81 runs, 22.6% strikeouts, 9.8% walks, 1.04 home
runs.

- **Ages stay level**: 26.5 to 26.8 in every season. Fastball and bat speed move by less than 1%.
- **Runs**: 3.78 in the first ten seasons and 4.22 in the last ten. With 40 games a season, chance
  moves one season by about 0.3 to 0.4 runs, so this is a weak sign (a straight line through the 19 seasons
  gives t = 2.3, and ten columns were looked at). A second check found no cause: over 50 offseasons
  of 30 clubs without games, no ability of the players on the active rosters moves by more than
  about 2.6 grade points (20 to 80 scale), and the abilities that matter most (bat speed, timing,
  fastball, command) move by less than 1.3. It needs full seasons to be sure (#320, #327).
- **Champions**: Detroit won 7 of 19 titles and Boston 5, in a league of 8. Chance alone gives each
  club about 2.4. Ten games a season are too few to judge the balance of the clubs; that check stays
  with the full seasons (#320, #327).

A league game costs about 8 to 10 seconds of one processor core, so 20 full seasons of 30 clubs are
not practical in one run.
