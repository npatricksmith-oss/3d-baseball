# What each skill is worth: Value weights measured by position

**In short.** A player's Value now counts his fielding, and counts it by position (#317). In a league that
the weights had not seen, Value explains about half of what hitters truly do for their clubs
(R² 0.45 to 0.52). The old first guess explained about a quarter (0.23 to 0.30). Because the grades
now say more, results say less: a full season moves a club's number for a regular hitter about 49% of
the way from the grades to the results (before: 67%).

**The weights in use are from [the fourth measurement](#the-fourth-measurement-2026-12-27) (#976).**

**Measured again on 2026-12-26 (#801).** Fast fielders no longer gain too much
([note](2026-12-26-fielders-speed.md)). See
[the second measurement](#the-second-measurement-2026-12-26). The numbers before it are those of the first measurement.

## The question

Value turns skills into runs a season (league-spec §7.1). Lineups, drafts, trades, free agents and pay
all use it. Its weights were a first guess, and had almost nothing for the glove. The
[results-and-pay note](2026-12-24-results-and-pay.md) found that most of what the grades left out was fielding.

## The method

`sim/crates/bb_league/examples/results_weight.rs` plays the first 47 days of a league of 30 clubs and
writes each player's exact grades and his runs. Five such parts were played, about 3,130 games:

| League seed | Copies (same players, other luck) | Runs a team-game |
|---:|---:|:---|
| 11 | 2 | 4.40, 4.45 |
| 12 | 1 | 4.41 |
| 7 | 2 | 4.72, 4.41 |

`analysis/league/value_weights.py` fits runs to grades by least squares: batting and stolen-base runs
for 650 plate appearances, and fielding runs for the balls in play that a regular sees at his position in a
season. For a catcher, the steals against him count too. A skill that came out below zero is left out.

2B, 3B and SS share one set of weights, and so do LF, CF and RF. A set for each position predicts no
better (R² 0.476 against 0.479). Curved effects were tried too, and did not help.

## The result

Runs a season for ten grade points, before the scale of 0.32 (see below).

| Part | Weights |
|:---|:---|
| Bat | BatSpeed 18.3, Vision 11.5, Adjustability 11.0, Timing 6.2, Speed 4.9, BatControl 2.7, Acceleration 2.2, QuickHands 1.1, SpinRecognition 0.8, Discipline 0.7 |
| Legs (steals) | Acceleration 0.6, Speed 0.5, JumpRead 0.2 |
| Glove, C | ArmStrength 7.0, Transfer 2.9, Speed 1.6, Acceleration 1.6, ArmAccuracy 0.9, ReadSkill 0.3 |
| Glove, 1B | Speed 8.7, Acceleration 7.4, Hands 6.7, Agility 5.4, ReadSkill 4.4, Reaction 4.3, Transfer 0.8 |
| Glove, 2B 3B SS | Speed 18.0, Acceleration 10.4, ArmStrength 5.2, Transfer 3.2, Agility 2.3, Hands 1.7, Reaction 1.4, ReadSkill 0.8, Anticipation 0.1 |
| Glove, LF CF RF | Speed 14.0, Acceleration 6.2, ReadSkill 2.9, Hands 2.6, Agility 2.3, Reaction 1.7, ArmStrength 1.4, Transfer 1.4, ArmAccuracy 1.2, Anticipation 0.9 |

Typical errors: bat 0.5 to 0.8; catcher's arm 0.5 to 0.8; infield and outfield gloves up to about 1.4;
first base 1.3 to 2.0. Weights smaller than their error are only the best guess.

**Does it hold in another league?** Each league was predicted from the other two.

| | Before, R² | Now, R² |
|:---|:---|:---|
| Hitters (leagues 11, 12, 7) | 0.28, 0.30, 0.23 | 0.52, 0.52, 0.45 |
| Starters | 0.06, 0.06, 0.09 | 0.06, 0.05, 0.09 |
| Relievers | 0.09, 0.09, 0.10 | 0.08, 0.07, 0.08 |

The pitchers' measured weights predict no better, so **the pitchers' weights stay as they were**.

## Three choices

1. **No new fit in each league.** The spec asked for a fit from each league's first season. A fit to one league
   predicts another one no better than the fit to all, and the game is the same in every league. So the
   weights are measured once, and again when the game changes.
2. **A hitter's runs count 0.32 in Value.** In plain runs, our hitters differ about three times more than
   our pitchers, and no pitcher would be among the 375 best paid. With 0.32, pitchers keep about their part of
   all asking prices. In the leagues of the measurements it was 34.4%, before 34.6%. In leagues that start as they do now
   ([the new startup](2026-12-25-league-startup-ages.md), added on the same day) it is 31%, before 28% (8 leagues each).
3. **Practice games keep the old weights.** A saved play opens its game again from its seed, so the
   two practice clubs must not change. They did not in 100 of 100 seeds.

## What results still add

The measurement of the [results-and-pay note](2026-12-24-results-and-pay.md) was made again, with leagues 11 and 7
(two copies each, 651 hitters). It shows how far hitters truly differ from their grades, in Value runs a season.

| Hitters | Own part, variance | Own part, sd |
|:---|---:|---:|
| Old weights | 107.9 ± 19.4 | 10.4 |
| New weights | 23.9 ± 6.4 | 4.9 |

- `EvidenceConfig::model_sd` for hitters is now **4.5** (before 8.5), rounded down. Starters (82 ± 35) and
  relievers (18 ± 17) came out too rough to change, so 6.5 and 2.5 stay.
- A full season weighs about 49% for a regular hitter (37% to 62%), or 45% with exact grades.
- Results move his asking price by about $1M on average (before $1.7M) and by $6M to $7M at most.
- The limit of 6 runs stays. With the new weights, a wider limit predicts no better.

These two leagues also helped to set the weights, so the new variance can be a little too low.

## What changes in a league

- A shortstop with Speed 70 and all other skills 50 has an Overall of 54.5 (before 51.3). First
  baseman 52.9, catcher 51.9.
- Clubs of the computer trade about as often as before: 23 trades in four weeks in 4 leagues (before 33) with exact
  grades, and 18 (before 17) with scouts' errors.

- Over 50 offseasons without games, hitters start at +1.1 (mean of 6 leagues) and settle at -0.4 runs of Value;
  pitchers start at +7.2 and settle at +7.1. The start of one league can be about a run off, so
  `fifty_offseasons_keep_the_league_level` now takes the mean start of six leagues, with the same limit of 2.0.

## Limits

- **Speed was worth too much in the field in our game** ([#801](https://github.com/npatricksmith-oss/3d-baseball/issues/801)).
  Corrected on 2026-12-26 and measured again, below. Infielders still gain more from it than MLB's do.
- Extra bases that a runner takes on hits were not in a player's results in the first two measurements. They are since
  2026-12-26 (#874), and the third measurement counts them.
- An outfielder's arm that holds runners is not counted.
- All leagues of the measurements had the old startup, with players about 1.6 years older than now. What ten points of
  a skill are worth comes from the game, so the weights stay. The pay and trade numbers above can be a little different now.
- The fits use 47 days, so nobody was tired or old at the end of a long season.

## How to repeat it

```
cd sim
cargo run --release -p bb_league --example results_weight -- <league seed> <first copy> <last copy> 47 <out.csv>
python3 ../analysis/league/value_weights.py league11.csv league12.csv league7.csv
python3 ../analysis/league/results_weight.py <the copies of one league>
```

One part of 630 games takes about 26 minutes on 4 cores.

## The second measurement (2026-12-26)

The same leagues, copies and days (3,124 games, 4.64 to 4.91 runs a team-game), played with the corrected speed and all
that main had gained since: infielders' reach, outfielders' catches, dives and younger clubs at the start.

| Part | Weights in use, runs a season for ten grade points |
|:---|:---|
| Bat | BatSpeed 17.8, Vision 11.4, Adjustability 10.0, Timing 7.0, Speed 4.0, Discipline 3.0, QuickHands 2.9, BatControl 1.6, Acceleration 0.9, SpinRecognition 0.4 |
| Legs (steals) | Speed 0.3, JumpRead 0.3, Acceleration 0.2 |
| Glove, C | ArmStrength 7.2, Transfer 4.6, Speed 1.5, Reaction 1.4, ArmAccuracy 1.1, Acceleration 0.9, Hands 0.3, Anticipation 0.3 |
| Glove, 1B | Speed 9.7, Acceleration 6.0, Hands 5.8, Reaction 3.5, ArmStrength 2.7, ReadSkill 2.3, Transfer 0.6, ArmAccuracy 0.1 |
| Glove, 2B 3B SS | Speed 15.1, ArmStrength 7.6, ArmAccuracy 7.6, Hands 5.9, Reaction 4.7, ReadSkill 4.5, Acceleration 2.9, Transfer 2.4, Anticipation 0.2 |
| Glove, LF CF RF | Speed 14.7, ReadSkill 4.4, Reaction 3.5, Hands 3.4, Acceleration 2.6, ArmStrength 1.6, Agility 0.9, ArmAccuracy 0.6, Transfer 0.6 |

- Speed and `Acceleration` together: an infielder 18.0 (before 28.4), an outfielder 17.3 (before 20.2). Hands, reads and arms now count more for infielders.
- **In a league not seen,** Value explains 0.38, 0.29 and 0.27 of what hitters do (leagues 11, 12, 7). It was 0.52, 0.52 and 0.45.
  Most of that fall is older than this correction: in league 11 with the old speed, the old weights explain 0.36.
  With the new speed they explain 0.29, and the new weights fitted to the other two leagues 0.38.
- **Hitters' scale 0.30** (before 0.32). In 8 new leagues pitchers then get 32% of all asking prices. The same 8 leagues gave 34% with the old weights.
- **`model_sd` for hitters 4.0** (before 4.5): the variance is 17.6 ± 4.7, so 4.2, rounded down. With exact grades a full season weighs about 44%.
- Pitchers' measured weights again predict no better, so theirs stay.

## The third measurement (2026-12-26)

A hard swing now costs contact, and a step in a contact skill does less ([#909](https://github.com/npatricksmith-oss/3d-baseball/issues/909), [note](2026-12-26-hitters-apart.md)), so a hitter's skills are worth less at the plate. The same leagues 11, 12 and 7, one copy of 47 days each (1,874 games, 4.23 to 4.35 runs a team-game), 1,138 hitters.

| Part | Before | Weights in use, runs a season for ten grade points |
|:---|:---|:---|
| Bat, skills that #909 changes | BatSpeed 17.8, Vision 11.4, Adjustability 10.0, Timing 7.0, BatControl 1.6 | BatSpeed 9.6, Vision 7.6, Adjustability 5.6, Timing 4.6, BatControl 1.6 |
| Bat, the other skills | Speed 4.0, Discipline 3.0, QuickHands 2.9, Acceleration 0.9, SpinRecognition 0.4 | Speed 3.7, QuickHands 2.8, Discipline 1.7, SpinRecognition 1.0, Acceleration 0.4 |
| Legs | Speed 0.3, JumpRead 0.3, Acceleration 0.2 | Speed 1.5, JumpRead 0.4, Acceleration 0.4 |

- The first row is this measurement alone (standard errors 0.7 to 0.8). #909 does not touch the skills of the second row, so theirs are the mean of the second and the third measurement.
- The legs count more because a runner's results now hold the extra bases he takes (#874). Before, they held only steals.
- The gloves and the pitchers keep the weights of the second measurement: #909 does not touch them, and this sample is smaller.
- **In a league not seen,** the measured weights explain 0.19, 0.18 and 0.22 of what hitters do (leagues 11, 12, 7), against 0.38, 0.29 and 0.27 in the second measurement. Hitters now differ less, and one copy of each league has more luck in it than several. (The first weights of all explain 0.09 to 0.12.)
- **Hitters' scale 0.40** (before 0.30), so that pitchers keep about 32% of all asking prices. In 8 new leagues they get 34.5% at 0.38, 33.1% at 0.39 and 31.7% at 0.40.
- `model_sd` for hitters stays 4.0. It needs several copies of one league, and was not measured again.
- **The greedy trader still gains nothing** (league-spec §7.6 item 2; `greedy_seasons`, eight 12-club leagues, eight seasons each, made-up results, with scouting and draft picks): he gained true worth in 26 of 64 seasons, lost $0.6M a season on average and won .480. Before: 28 of 64, $0.4M and .496.
- With scouting off, a trader who knows the next draft class can gain when he pays with his first-round pick. This is not new: over 12 leagues and three weeks he gained $23M with the weights before and $37M with these. With players alone he stays within a tenth of what he gets.

## The fourth measurement (2026-12-27)

Good hands and a good aim counted too much ([#976](https://github.com/npatricksmith-oss/3d-baseball/issues/976)). Their weights were measured while good and bad fielders still differed far too much in both ([#908](2026-12-26-club-errors.md)). The same leagues, copies and days were played on the code of the fifth shared run (`9b701ab7`: 3,124 games, 3.95 to 4.25 runs a team-game, 1,365 hitters).

| Part | Weights in use, runs a season for ten grade points |
|:---|:---|
| Bat | BatSpeed 9.8, Adjustability 7.6, Vision 6.7, Speed 5.2, Timing 3.9, QuickHands 2.5, BatControl 1.6, SpinRecognition 0.9 |
| Legs | Speed 1.6, Acceleration 0.3, JumpRead 0.3 |
| Glove, C | ArmStrength 7.9, Transfer 6.1, Agility 0.8, Reaction 0.7, Hands 0.6 |
| Glove, 1B | Speed 7.8, Acceleration 5.3, Reaction 2.4, Agility 2.3, ArmAccuracy 2.3, Hands 2.1, ArmStrength 1.4, ReadSkill 1.3, Anticipation 1.1, Transfer 0.3 |
| Glove, 2B 3B SS | Speed 13.0, ArmStrength 4.0, Acceleration 3.4, Reaction 2.5, ReadSkill 2.0, Agility 1.7, Hands 1.7, Transfer 1.5, ArmAccuracy 1.4 |
| Glove, LF CF RF | Speed 12.9, ReadSkill 4.2, Acceleration 3.7, Agility 1.4, Anticipation 1.3, Reaction 0.6, Hands 0.3, ArmAccuracy 0.2 |

- **Infielders:** `Hands` 1.7 (before 5.9) and `ArmAccuracy` 1.4 (before 7.6). All glove skills together 31 (before 51). Standard errors 1.0 to 1.4. **Outfielders:** together 25 (before 32).
- **First base** has only 86 players (standard errors near 3), so its weights are the mean of the second measurement and this one. `Hands` and `ArmAccuracy` there are from this one alone, because #908 changed them.
- `Discipline` came out at -0.1 ± 0.7, so it is left out (before 1.7).
- **In a league not seen,** the measured weights explain 0.24, 0.21 and 0.19 of what hitters do (leagues 11, 12, 7). The weights before explain 0.21, 0.18 and 0.16. For infielders alone: 0.26, 0.29, 0.26 against 0.17, 0.23, 0.20.
- **Hitters' scale 0.44** (before 0.40). In 32 new leagues pitchers then get 30.9% of all asking prices, before 29.3%.
- **`model_sd` for hitters 3.0** (before 4.0): the variance is 11.0 ± 8.4, so 3.3, rounded down. Leagues 11 and 7, two copies each, 759 hitters.
- **Pitchers' weights stay.** Measured again (starters: ArmSpeed 7.8, Command 7.6, SpinCapacity 2.4, Extension 1.0), they again predict no better: 0.04, 0.07 and 0.05 against 0.04, 0.06 and 0.06.
- **The greedy trader still gains nothing** (`greedy_seasons`, as above): he gained true worth in 28 of 64 seasons, $0.15M ± 0.75M a season on average, and won .489. With the weights before, on the same code: 23 of 64, -$1.06M ± 0.65M and .462.
