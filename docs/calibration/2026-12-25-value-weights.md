# What each skill is worth: Value weights measured by position

**In short.** A player's Value now counts his fielding, and counts it by position (#317). In a league that
the weights had not seen, Value explains about half of what hitters truly do for their clubs
(R² 0.45 to 0.52). The old first guess explained about a quarter (0.23 to 0.30). Because the grades
now say more, results say less: a full season moves a club's number for a regular hitter about 49% of
the way from the grades to the results (before: 67%).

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

- **Speed is worth too much in the field in our game.** The difference between our infielders in range runs has
  an sd of about 28 runs a season. The weights are right for our game, but not for MLB. See
  [#801](https://github.com/npatricksmith-oss/3d-baseball/issues/801). Measure the weights again after that fix.
- Extra bases that a runner takes on hits are not in a player's results, so they are not in his Value.
  Speed is worth about 4 more runs there for ten points.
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
