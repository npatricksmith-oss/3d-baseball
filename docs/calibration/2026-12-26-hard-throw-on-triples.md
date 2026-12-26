# Outfielders throw hard when a batter runs for third

**Triples were too frequent in every park, because an outfielder lobbed the ball in as soon as he judged that he would be a little late at third. Now he throws with his whole arm while the race is close. Triples fall by about half.**

## What was wrong

A full season had 0.26 triples a team-game ([note](2026-12-26-full-season.md)). MLB has 0.13 to 0.15. The rise came with PR #761 (2026-12-24, [note](2026-12-24-throw-speeds.md)), which made outfielders lob the ball in when no throw can stop a runner.

The rule was too strict about "no throw". When the fielder judged that his best throw would be late at third by any amount, he looked only at home. The batter was still far from home, so a lob was enough. In one Denver game the ball was picked up 405 ft out at 6.6 s and got to the relay man at 10.3 s. The batter was on third at 12.7 s.

Major leaguers do not do this. In 900 games of 2024, joined to Statcast's tracked throws, the throw on a triple with the bases empty has 0.90 of the fielder's own arm strength (73 throws). A lob has 0.66.

## The change

In `Sim::no_play_effort`, an outfielder gives up a base to a runner he sees go forward only when the runner would beat his hardest throw by more than `HOLD_MARGIN_S`, 1.0 s. That is the margin he already uses to hold a runner. There is no new number. Nobody holds a batter from first with a throw in, so first is not counted.

## Result

**Throw speed as a share of the fielder's own arm strength**, 100 games, seeds 0 to 99:

| Situation | Before | After | MLB 2024 |
| :--- | ---: | ---: | ---: |
| Triple | .71 | .89 | .90 |
| Double, bases empty | .80 | .83 | .86 |
| Double, runner on first | .87 | .93 | .88 |
| Double, runner on second | .84 | .88 | .88 |
| Single, bases empty | .80 | .75 | .69 |
| Single, runner on first | .80 | .82 | .75 |
| Single, runner on second | .80 | .85 | .85 |
| Caught, bases empty | .66 | .66 | .66 |

There are only 13 triples in the last sample. Throws of 80 mph and more a team-game (left, center, right) are now 0.45, 0.74 and 1.06. MLB has 0.43, 0.51 and 0.51, so center and right are a little high.

**Triples a game, both teams**, 100 games of average players in a trial that also counted first base: Cedar Hollow 0.24 to 0.13, Denver 2.12 to 1.12. Denver's runs barely moved, 13.15 to 13.01.

**Runners**, 300 games of average players at Cedar Hollow (`extra_base_rates`, seeds 0 to 149 and 1000 to 1149, on main at `63acb9eb`):

| | Before | After | MLB |
| :--- | ---: | ---: | ---: |
| Triples a team-game | 0.12 | 0.055 | 0.13 to 0.15 |
| Doubles a team-game | 1.65 | 1.71 | 1.60 |
| First to third on a single | 36.3% | 35.5% | 31.7% |
| Second to home on a single | 71.2% | 70.8% | 61.7% |
| First to home on a double | 41.3% | 43.4% | 38 to 39% |

Only the triples move beyond chance (73 to 33). Average players hit fewer triples than MLB now. League clubs, with fast and slow runners and 29 parks without Denver, have 0.115 a team-game (220 games), close to MLB. A full season must confirm this.

The two standard sets of 300 games are in the [ledger](../metrics-ledger.md).

## To measure again

From `sim/`: `cargo run --release -p bb_game --example throw_speeds -- 100 0 > throws.csv`. The MLB side is `analysis/statcast/throw_speeds.py`.
