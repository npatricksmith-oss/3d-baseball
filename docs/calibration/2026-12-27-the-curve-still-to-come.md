# Hitters misjudge the curve still to come (2026-12-27)

**In short.** Our hitters walked too often, because they almost never swung at bad pitches. The cause: they judged the movement of each pitch almost perfectly. MLB hitters do not. They swing too high at fastballs, too low at curveballs and changeups, and too far to the side that the pitch runs. Our hitters now make the same error, as large as in MLB. They chase more, walk less and strike out more.

## 1. Where the walks came from

570 MLB games of 2025 (43 days, 164,805 pitches) beside 60 of our games, with the late checked swings and wild pitches in ([count_table.py](../../analysis/statcast/count_table.py)). A pitch is "in the zone" when the ball touches it.

| | MLB | Ours before |
| --- | ---: | ---: |
| Pitches in the zone, % | 50.8 | 51.2 |
| Swings at pitches in the zone, % | 66.8 | 65.2 |
| Swings at pitches outside, % | 28.1 | 18.2 |
| Contact on swings, % | 74.7 | 72.7 |
| Fouls, % of contact | 50.8 | 39.3 |

Our pitchers throw enough strikes in each count. If each count goes on as measured, a time at bat ends in a walk 11.8% of the time in our game and 8.1% in MLB. With MLB's swings alone, our game has 6.9%. With MLB's zone share, contact or called strikes alone, walks stay above 11%. So the walks come from the swings, and nearly all of that from the swings our hitters do not make at bad pitches.

Fouls are the other gap: with MLB's share of fouls our strikeouts go from 19.3% to 24.5%. That is a separate fault (#166).

## 2. The cause

Where do hitters swing? The area is a soft box round the strike zone. [swing_area_by_movement.py](../../analysis/statcast/swing_area_by_movement.py) fits its place for each kind of pitch. In cm from the middle of the zone:

| MLB pitch | To the side it runs | Height |
| --- | ---: | ---: |
| Four-seam fastball | 1 | +9 |
| Sinker | 13 | +1 |
| Cutter | 4 | -1 |
| Slider | 4 | -10 |
| Sweeper | 11 | -6 |
| Changeup | 8 | -10 |
| Splitter | 5 | -11 |
| Curveball | 4 | -16 |

One number explains it almost as well as sixteen free ones: the area moves **2.4 cm for each m/s² of the pitch's acceleration**, across and in height alike. Minus log likelihood on 60,000 pitches: 31,337 with no move, 29,164 with this one number (and the usual acceleration in height), 29,022 with a free place for each type. It also holds inside each kind of pitch, where only the differences from pitch to pitch count: 0.8 to 4.1 cm across, 2.1 to 3.9 cm in height, all of the same sign.

So an MLB hitter places a pitch where it would go with less bend than it has. The size is that of the full bend in the last 0.22 s of the flight. In our game the same fit gave 0.2 cm: our hitters knew the bend.

**In the lab.** Football players who judge a curved free kick [do not count in the acceleration that spin gives the ball](https://pure.qub.ac.uk/en/publications/judging-where-a-ball-will-go-the-case-of-curved-free-kicks-in-foo/) (Craig et al. 2006, professional players). Goalkeepers' hands [go first toward where the ball is heading](https://pmc.ncbi.nlm.nih.gov/articles/PMC2950839/), away from where the curve takes it (Dessing & Craig 2010; 12 people, 2 of them professional goalkeepers). They write that people can learn gravity, which is always the same, but not spin, which changes from ball to ball.
Professional baseball hitters who saw only the first 0.15 s of a pitch in virtual reality [swung at 46% of balls and 67% of strikes](https://pmc.ncbi.nlm.nih.gov/articles/PMC11822940/) (23 players of a Japanese professional team).

**The bat is different.** When MLB hitters swing, the place where they make contact does not move with the bend (-0.5 cm for each m/s², against +2.4 for the choice to swing). By then they have seen more of the flight. So only the choice to swing has the error.

## 3. The change

When he decides to swing, and at each later look that can stop the swing, he leaves out 40% of the bend that is still to come (`batter::LATE_CURVE_MISSED`, `batter::late_curve_miss`; agent-models §3.3). In height the bend counts from the acceleration he is used to, -6.4 m/s², the one at which MLB's swing area sits on the zone.

The 40% is not from the walks. It is the share with which the same fit, on our games, gives the 2.4 cm of MLB: 60 games gave 0.2 cm with 0%, 2.6 cm with 43% and 3.1 cm with 54%. With 40% they give 2.3 cm.

**Fitted again:** how often a hitter takes a pitch, or sits on one, before he sees it (`APPROACH_SHARE`), by the same rule as before: swings at pitches down the middle as in MLB, 450 games. The largest change is at 2-1 (he sits on a strike 66% of the time, before 45%).

## 4. What it does

Two sets of 300 full games, on the fifth shared run with the late checked swings, before and after:

| | Seed 0 before | Seed 0 after | Seed 1000 before | Seed 1000 after | MLB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Walks (% of plate appearances) | 11.5 | 9.7 | 11.5 | 9.9 | 7.9 |
| Strikeouts (%) | 19.6 | 19.9 | 19.4 | 20.0 | 22.4 |
| Home runs (%) | 2.59 | 2.46 | 2.73 | 2.55 | 3.1 |
| Runs per team | 4.84 | 4.41 | 4.81 | 4.45 | 4.45 |
| Fouls per game | 34.4 | 34.8 | 34.6 | 33.9 | 38 |
| Pitches per game | 289 | 282 | 289 | 278 | 289 |

Our hitters' swing area now moves 2.3 cm for each m/s² of acceleration (MLB 2.4), and they swing at 24 to 26% of the pitches outside the zone (MLB 28). The share by distance from the edge follows MLB at every number of strikes.

**With the new directions of batted balls** ([note](2026-12-26-ball-direction.md)), which join it in the same shared run, 300 games from seed 0 [1000]: without this change 3.98 runs a team [3.95], strikeouts 22.1% [22.7], walks 11.3% [11.5], home runs 2.71% [2.84]; with both 3.81 [3.69], 23.5% [23.4], 9.5% [9.6], 2.85% [2.64].

So together the runs are too few. For each team and game, 120 of our games beside MLB's 570:

| | Ours, both changes | MLB |
| --- | ---: | ---: |
| Singles | 4.67 | 5.28 |
| of these on ground balls / line drives | 2.43 / 1.91 | 2.57 / 2.21 |
| Doubles | 1.49 | 1.53 |
| Triples | 0.09 | 0.14 |
| Home runs | 1.00 | 1.16 |
| Walks | 3.63 | 2.93 |
| Strikeouts | 9.16 | 8.35 |
| Pop-ups caught | 3.83 | 2.52 |

The missing runs are in singles and home runs. The balls that should be line drives are pop-ups, and hitters miss too often: they meet the ball on 67% of their swings (MLB 75%). The walks still add runs that MLB does not have.

## 5. What is left

- **Full counts.** At 3-2 our hitters swing at 53% of the pitches, MLB hitters at 71%. This is now the largest gap in the swings, and it holds the walks up. Most hitters protect the plate there; ours weigh the walk.
- **0-2.** They swing at about half of the pitches outside (MLB 32%).
- Misses, pop-ups and fouls: "Direction of batted balls" (#166, #167).
- Inside one kind of pitch, MLB's shares differ (four-seam across 0.8 cm, slider 4.1 cm). One share for all is the simplest that fits.

## 6. How to repeat

```
python3 -I analysis/statcast/swing_area_by_movement.py DATA
cd sim
cargo run --release -p bb_game --example count_table_probe -- 60 0 > sim.csv
python3 -I ../analysis/statcast/count_table.py DATA sim.csv
cargo run --release -p bb_game --example approach_fit_probe -- 150 0
cargo run --release -p bb_cli -- games --n 300 --seed 0
```

The last argument of `count_table_probe` scales the error: `60 0 0` gives hitters who know the bend.
