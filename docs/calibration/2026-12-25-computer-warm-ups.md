# The computer warms up its relievers

**In short.** A computer manager's reliever must now warm up before he comes in, by the same clock
and with the same penalty as a person's (#817). The viewer shows the hand of whoever is throwing for
the other club. Scoring, strikeouts and the number of pitchers stay where they were. What changes is
what you see: a man getting ready an inning ahead, and a starter who has to face another batter
because nobody is ready.

## What he does

Before each pitch the computer asks if it will need a reliever soon (`relief_needed` in
`bb_game::manager`):

- his pitcher would come out as things stand,
- or if the runners on base scored,
- or after one more inning (16 pitches and four batters, as the bench coach counts it),
- or, without a designated hitter, his pitcher is due to bat late in the game, or was batted for.
  He sends up the pinch hitter only if a man will be ready to follow, or his pitcher is worse off.

He then gets the man his usual rules would pick for that inning throwing, unless someone who suits
the spot is already throwing or loose. The closer's and the setup men's spots are theirs. Elsewhere a
middle or a long man will do for the other.

When it is time to change, the man for the spot comes in if he lacks no more than four warm-up
pitches, or else whoever is loosest. With nobody loose he waits, unless his pitcher is more tired
than the cold man would seem on the same scale (agent-models §2.5). So he takes a cold arm only
before an exhausted one.

**Style.** Each style already moves the pitch count and the runs at which a starter comes out, so a
quick hook also gets a man up sooner. He takes the chance on a cold arm a little sooner too. With the
game on the line (from the seventh, one run behind to three ahead, a runner on) nobody's style keeps
a starter in longer than usual.

The sizes (four pitches, 16 pitches an inning, the four batters before the pitcher's turn) are [E].

## Whole games, before and after

300 games for each seed set, `sim-cli games`, main `e082f311` and this change on top of it (`2c2476b3`).

| Measure | Seed 0 | Seed 1000 |
|:---|:---|:---|
| Runs a team-game | 3.70 → 3.64 | 3.68 → 3.70 |
| K% | 19.6 → 19.9 | 19.6 → 19.5 |
| BB% | 11.7 → 11.7 | 11.9 → 11.9 |
| HR/PA | 2.28 → 2.28 | 2.30 → 2.46 |
| Reached on balls in play | 27.8 → 27.5 | 27.1 → 27.1 |
| Pitchers a team-game | 4.62 → 4.57 | 4.58 → 4.48 |
| Starter's innings | 5.51 → 5.57 | 5.50 → 5.55 |
| Starter's pitches | 85.7 → 86.8 | 85.3 → 86.0 |

No rules warnings. The starter stays about one pitch longer. The other shifts are within the
difference between the two sets.

## The clubs' habits again

`cargo run --release --locked -p bb_league --example manager_styles -- 60 2`, the run of the
[style note](2026-12-24-manager-styles.md), on main `1435cfb` and on this change: 60 games, 120
team-games a row, one number for a team-game. "Not quite loose" counts relievers who came in lacking
up to six warm-up pitches, "Cold" those who lacked more.

| Style | Starter's pitches | Pitchers | Pinch hitters | Pinch runners | Late field changes | Intentional walks | Steal tries | Runs | Not quite loose | Cold |
|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|
| No club | 83.7 → 84.5 | 4.33 → 4.31 | 0.52 → 0.43 | 0.15 → 0.14 | 0.33 → 0.28 | 0.00 → 0.00 | 0.70 → 0.68 | 4.01 → 4.18 | 0.14 | 0.03 |
| Balanced | 83.7 → 84.5 | 4.41 → 4.33 | 0.47 → 0.42 | 0.17 → 0.17 | 0.30 → 0.26 | 0.18 → 0.17 | 0.67 → 0.71 | 4.06 → 4.30 | 0.17 | 0.02 |
| Quick hook | 77.3 → 78.6 | 4.60 → 4.66 | 0.49 → 0.49 | 0.29 → 0.15 | 0.25 → 0.23 | 0.23 → 0.14 | 0.66 → 0.70 | 3.97 → 4.16 | 0.28 | 0.05 |
| Trusts his starters | 89.4 → 89.3 | 3.95 → 4.04 | 0.48 → 0.45 | 0.13 → 0.16 | 0.38 → 0.33 | 0.17 → 0.16 | 0.61 → 0.61 | 4.12 → 4.14 | 0.17 | 0.01 |
| Uses his bench | 83.7 → 84.6 | 4.36 → 4.21 | 0.88 → 0.86 | 0.21 → 0.27 | 0.38 → 0.34 | 0.15 → 0.09 | 0.69 → 0.74 | 3.99 → 4.13 | 0.16 | 0.01 |
| Bold on the bases | 84.3 → 85.2 | 4.28 → 4.31 | 0.53 → 0.46 | 0.19 → 0.24 | 0.31 → 0.29 | 0.17 → 0.18 | 0.84 → 0.88 | 4.03 → 4.09 | 0.15 | 0.03 |
| By the numbers | 81.9 → 82.8 | 4.52 → 4.30 | 0.74 → 0.74 | 0.26 → 0.26 | 0.38 → 0.34 | 0.00 → 0.00 | 0.72 → 0.65 | 3.88 → 4.13 | 0.15 | 0.03 |
| Old school | 86.4 → 86.9 | 4.28 → 4.48 | 0.45 → 0.41 | 0.21 → 0.36 | 0.32 → 0.27 | 0.28 → 0.30 | 0.52 → 0.62 | 4.03 → 4.33 | 0.19 | 0.02 |

- **The styles keep their order.** A quick hook still takes his starter out about 11 pitches sooner
  than a manager who trusts his starters. Both columns stay inside the range of the 30 clubs of 2024
  (75.1 to 91.9 pitches, 3.97 to 4.68 pitchers).
- Runs are a little higher in every row (0.02 to 0.30), but the rows are the same 60 games, not eight
  separate samples. The 600 games above show −0.06 and +0.02.
- Pinch hitters, pinch runners, field changes, walks and steal tries move by no more than the luck of
  120 team-games. Nothing in this change touches them. They differ from the 2026-12-24 table because
  the game itself changed since: that is why main was run again.
- The table was made before two late fixes, for extra innings and for games without a designated
  hitter. League games have one, so only their few extra innings could differ.
- **A cold arm is rare.** About one team-game in five has a reliever who is a few pitches short, most
  often for the quick hook, and about one in 40 has a cold one. No source says how often that happens
  in the major leagues.
- The most pitches by any pitcher in a game average 86 to 93, so nobody is left out there.

## Checks

`bb_game::bullpen` tests look at every moment of whole games between managers of all seven styles: a
new pitcher is exactly as warm as his time in the bullpen made him; no worn-out pitcher is on the
mound with rested relievers all sitting; with nobody loose the manager waits for a pitcher who can go
on and replaces one who cannot. A person who takes over finds the same men throwing.

## Not built

- The computer does not visit the mound to win time, as a person can.
- A reliever who warmed up and did not pitch carries nothing of it to the next day.
- Pinch hitters and relievers for the hand of the opponent (#819).
