# League build step B0: the exit gate (2026-12-14)

Thread "Build the league from the spec". Branch `claude/project-thread-wjke6j` (not merged).
Gate: [league-spec §4.4](../league-spec.md#44-b0-exit-gate). Commands below run
`sim-cli` built with `--release --no-default-features` on the 4-core cloud machine.

## Measured again, 2026-12-24 (#311)

The gate **passes**: all four rates are inside. The same command on main `b9e8a1f5`, with the
fielding, throwing and running work of December in the game:

| Metric | 2026-12-14 | 2026-12-24 | Envelope | Target |
| :--- | ---: | ---: | :--- | ---: |
| Runs a team a game | 3.37 | **4.04** | 3.5–5.5 | 4.4 |
| K% | 23.3 | 22.4 | 15–28 | 22.5 |
| BB% | 7.5 | 8.9 | 5–12 | 8.3 |
| HR a team a game | 1.20 | 1.16 | 0.6–1.6 | 1.1 |

Hits on balls in play .285 (.272 before). Win shares of the clubs .318–.697. 116 games went to extra
innings, all games ended, and one game had a rules warning. Digest of the 1,000 games
`46badd24775e1bb8`. As before, the starter pitches the whole game here.

## Result, 2026-12-14

| Gate item | Result |
| :--- | :--- |
| 1. Distributions, position averages, family links match agent-models §10 | **Pass** (unit tests of `bb_league::generate`) |
| 2. A 30-club population plays 1,000 games inside the Tier B envelope | **3 of 4 inside. Runs a team a game 3.37, under the floor of 3.5.** The game with average players is at 3.30: the cause is below the league (§2) |
| 3a. "More is never worse" with varied players | **No attribute made its side worse.** 9 of 24 clearly better; 15 too small to see in 100 games (§3) |
| 3b. The same seed gives the same players, byte for byte | **Pass** (pinned digests of a class and of the whole startup) |

`Discipline` above grade 50 is settled: capped at honest (league-spec §4.3 item 2).

## 1. The league that plays

`sim-cli league startup --seed 1 --teams 30`: 40 virtual classes, 1,380 players on 30 clubs
and about 146 free agents, in about 0.2 s. Mean grade of the rostered players on the fixed
scale (50 = agent-models §10): hitters `BatSpeed` 51.7, `Vision` 52.5, `Timing` 50.7,
`Discipline` 46.8, `Speed` 45.5; pitchers `ArmSpeed` 54.6, `Command` 55.4, `SpinCapacity` 49.7.
The league is a little above grade 50 where Value looks, because clubs keep the best of each
class. `Speed` is low because a rostered player's mean age is 27 and foot speed peaks at 24.

A side in a game is the club's automatic lineup: its best hitter of each position by Value,
its best other bat as the designated hitter, and one of its five best starters in turn. **The
game has no substitutions or fatigue yet** (PLAN M6), so the starter pitches the whole game
and the other 36 players do not play.

## 2. 1,000 games between the 30 startup clubs

`sim-cli league gate --seed 1 --games 1000` (12.5 minutes; each club 67 games).

| Metric | League | Envelope | Target | Average players, main (`sim-cli games --n 40`) |
| :--- | ---: | :--- | ---: | ---: |
| Runs a team a game | **3.37** | 3.5–5.5 | 4.4 | 3.30 |
| K% | 23.3 | 15–28 | 22.5 | 17.7 |
| BB% | 7.5 | 5–12 | 8.3 | 12.1 |
| HR a team a game | 1.20 | 0.6–1.6 | 1.1 | 0.76 (2.03% of PA) |

Also: HR 3.23% of PA; hits on balls in play .272; mean exit speed 88.5 mph (MLB about 88 to
89); mean fastball of the starters used 95.7 mph (grade 50 is 93.5); 130 extra-inning games;
no game unfinished; no rules warning; home side won 50.5%. Clubs over 67 games: win share
.318 to .606, runs scored 2.75 to 4.06 a game, runs allowed 2.85 to 4.17.

**Reading.**

- Runs are under the envelope with league players (3.37) and with average players (3.30;
  3.2 to 3.4 on main in the ledger). The league did not cause it and must not repair it:
  calibration-targets §2.1 forbids fixing a lower level at a higher one, and league-spec §4.3
  item 4 allows tuning only through the population's distributions. The open batting and
  fielding items on main (too many ground balls, too few doubles and triples) own this gap.
- The league moves the other rates toward MLB: more strikeouts, fewer walks, more home runs.
  Two causes act together and were not separated: every game has one of a club's five best
  starters for nine innings (96 mph, `Command` above 55), and the hitters who play are the
  better bats. With a bullpen and tired starters (M6) the pitching side will be weaker than
  this.

## 3. "More is never worse" with varied players

`sim-cli league more --seed 1 --games 100 --step 20` (36 minutes). The same 100 games are
played 25 times: once as they are, and once for each attribute with the away side given
+20 grade points in that attribute (its nine batters, its pitcher, or its nine fielders).
The figure is the change in the away side's run difference a game, with its standard error
over the 100 paired games. "Better" and "worse" need two standard errors.

| Whose | Attribute | Change | | Whose | Attribute | Change | |
| :--- | :--- | ---: | :--- | :--- | :--- | ---: | :--- |
| batters | `BatSpeed` | +2.39 ± 0.45 | better | pitcher | `Command` | +0.50 ± 0.45 | |
| batters | `QuickHands` | +1.10 ± 0.49 | better | pitcher | `Extension` | +0.02 ± 0.44 | |
| batters | `BatControl` | +0.08 ± 0.42 | | fielders | `Speed` | +1.18 ± 0.35 | better |
| batters | `Timing` | +0.79 ± 0.45 | | fielders | `Acceleration` | +0.37 ± 0.31 | |
| batters | `Adjustability` | +1.10 ± 0.50 | better | fielders | `Agility` | +0.51 ± 0.18 | better |
| batters | `Vision` | +2.18 ± 0.50 | better | fielders | `Reaction` | +0.37 ± 0.27 | |
| batters | `SpinRecognition` | −0.11 ± 0.37 | | fielders | `Hands` | +0.38 ± 0.22 | |
| batters | `Discipline` | +0.47 ± 0.30 | | fielders | `ArmStrength` | +0.22 ± 0.22 | |
| batters | `Speed` | +1.03 ± 0.37 | better | fielders | `ArmAccuracy` | −0.14 ± 0.12 | |
| batters | `Acceleration` | +0.09 ± 0.30 | | fielders | `Transfer` | +0.27 ± 0.23 | |
| pitcher | `ArmSpeed` | +0.99 ± 0.46 | better | fielders | `ReadSkill` | +0.19 ± 0.24 | |
| pitcher | `SpinCapacity` | −0.18 ± 0.43 | | fielders | `Anticipation` | −0.04 ± 0.09 | |

**Reading.** No attribute is worse by two standard errors. Four have a negative mean inside
one to two standard errors (`SpinRecognition`, `SpinCapacity`, `ArmAccuracy`, `Anticipation`);
100 games cannot tell them from zero. A whole game is a blunt tool for a small attribute:
calibration-targets §7 tests each one on its own metric in the cage, and that test stays the
hard check of direction. To see the small ones in whole games needs about 1,000 paired games
each (about 6 hours for all 24 on this machine).

## 4. Cost of a game

| Run | Games | Wall time, 4 cores | One game on one core |
| :--- | ---: | ---: | ---: |
| `sim-cli games --n 40` (average players) | 40 | 29.7 s | 2.9 s |
| `sim-cli league gate --games 1000` | 1,000 | 750 s | 3.0 s |

League-spec §10.3 plans 200 ms a game. At 3 s a 2,430-game season is about 30 minutes on 4
cores, and the 20- and 50-season tests of build steps B3 to B6 are 10 to 25 hours of 4 cores
each. They need a faster game, more cores, or a small league.
