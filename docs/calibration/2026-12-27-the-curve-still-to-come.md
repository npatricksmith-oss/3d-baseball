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

The 40% is not from the walks. It is the share with which the same fit, on our games, gives the 2.4 cm of MLB: 60 games gave 0.2 cm with 0%, 2.6 cm with 43% and 3.1 cm with 54%.

