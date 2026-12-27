# What the manager's tactics do

**In short.** A person who manages a practice game can now tell his players how to pitch, when to
swing, where to stand, how boldly to run, and to throw to a base (#295). Each instruction changes
only what a player tries. Measured on the same moments of 110 games, each one moves the game the
way baseball people expect, except the shift, which does not take hits away in this game yet. A
game without instructions does not change.

## What each one does

| Instruction | In the simulator | Where the size comes from |
|:---|:---|:---|
| Throw strikes | He throws as many strikes as he does at 3-2, and aims toward the middle | His own habit at that count ([agent-models §2.4](../agent-models.md#24-pitch-selection)) |
| Pitch around | He throws as few strikes as he does at 0-2, at the edges | The same |
| Take | No swing at the next pitch | |
| Be patient, Protect | A swing must be worth 0.02 runs more, or less, than a take | [E], agent-models §3.5 |
| Hit and run | The runners go and the batter swings at whatever comes | |
| Infield in, Corners | First to third base and shortstop 93, 109, 95 and 108 ft from home (until 2026-12-26 1 m inside the base paths) | Savant, men who were in, 2023-24 ([infield-in note §2](2026-12-26-infield-in.md)) |
| Lines | First and third basemen 2 m from the foul lines | [E] |
| Shift | Three men on the pull side | Measured: [Savant fielder positioning](https://baseballsavant.mlb.com/visuals/fielder-positioning), 2022, "Shaded: Yes", 25,248 plate appearances of left-handed and 14,601 of right-handed batters |
| Outfield shallow, deep | 20 ft in or back | [E]: regular outfielders differ by about 10 ft either way |
| Careful, Bold | The runner wants half a spread of doubt more, or less, in hand | [E], from the [first-to-third note](2026-12-23-first-to-third-caution.md) |

A first baseman who holds a runner stays at the bag under every infield instruction.

## Measured

`cargo run --release --locked -p bb_game --example tactics_probe -- 110 100`: 110 games from
seed 100. At chosen moments the game is copied and played on under each instruction, so the rows
of one block start from the same moments. In the first block a moment is a new batter and the
count runs to the end of his plate appearance.

| New batter, 1,375 each | Pitches | In the zone | Walks | Strikeouts |
|:---|:---|:---|:---|:---|
| No instruction | 3.72 | 51% | 12.0% | 20.3% |
| Throw strikes | 3.38 | 60% | 7.9% | 20.5% |
| Pitch around | 4.11 | 32% | 42.7% | 12.8% |
| Be patient | 4.00 | 51% | 14.3% | 22.8% |
| Protect | 3.47 | 51% | 9.6% | 17.4% |

With a runner on first and fewer than two out (1,113 each), the hit and run cuts double plays on
ground balls from 20.6% to 3.9%.

The next rows follow the same balls in play, so only the fielders and runners differ.

| Balls in play | Without | With |
|:---|:---|:---|
| **Infield in**, runner on third (34 ground balls): a run scores | 71% | 29% |
| **Corners**, the same balls | 71% | 50% |
| **Lines** (9,139 balls): doubles and triples | 6.0% | 5.7% |
| Lines: hits on ground balls | 25% | 31% |
| **Outfield deep** (9,139): doubles and triples | 6.0% | 5.0% |
| **Outfield shallow**, runner on second (1,997): doubles and triples | 5.1% | 7.9% |
| **Shift**, left-handed batter (824 ground balls): hits | 24% | 25% |
| Shift, right-handed batter (1,201 ground balls): hits | 24% | 30% |
| **Careful, normal, bold** (3,973 balls, runner on): runs for each 100 balls | 15.7 | 15.2 careful, 15.9 bold |

For the infield in, Sports Info Solutions counted a run on 49% of grounders and short liners with
the infield in and 63% with it back
([2019](https://www.sportsinfosolutions.com/2019/05/03/the-effectiveness-of-infield-in-defense/)).
The direction agrees. 34 ground balls are too few to compare the size.

## Bullpen warm-ups

A reliever a person brings in must have warmed up (agent-models §2.5). At 430 moments of 100 games
from seed 100, from the fifth inning on, the same new pitcher came in ready and cold
(`tactics_probe -- 100 100 "new pitcher"`).

| First batter he faces | Pitches in the zone | Walks | Strikeouts | Hits on balls in play | Runs for each 100 batters |
|:---|:---|:---|:---|:---|:---|
| Ready | 51% | 11.0% | 16.8% | 23% | 11 |
| Cold | 43% | 20.8% | 13.6% | 30% | 16 |

After twelve pitches to batters he is himself. The size is [E]: no source measures relievers who
did not warm up. The 20 pitches, six minutes, 15 minutes and 0.4 of a pitch's effort are the
spec's [E] values.

## What is open

- **The shift does not help.** The simulator's batters pull too few ground balls (32%, MLB 52%:
  [pitcher ground-ball note §7](2026-12-06-pitcher-ground-balls.md)), so three men on the pull
  side leave the wrong hole. The spots are the measured ones and stay. The order starts to pay
  when batted balls go where MLB's go.
- **Outfield shallow** gave up more extra-base hits and saved no run in this sample (20.7 to 21.3
  runs for each 100 balls). It can still matter for one run, late.
- **Careful and bold** differ little on average. Most balls leave no close race. The first-to-third
  note shows the same step on that one race: 28% go at normal and 31% one step bolder.
- Not built: bunts, pickoff steps without a throw, sitting on a pitch, custom positions. The
  computer manager gives some of these instructions since 2026-12-26
  ([note](2026-12-26-manager-signs.md)).
