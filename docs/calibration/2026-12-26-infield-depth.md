# Where infielders take a ground ball

2026-12-26. Asked for by the owner: use the techniques of real fielders, such as funneling ("Vizquel lets the ball come to him a bit more"). Rule: agent-models §5.2, "Let it come". Code: `live/let_it_come.rs`.

## 1. The fault

Our infielders took ground balls 2 to 3 m nearer home than MLB's men, at each ball speed. The first look at this is in [on-his-way-to-first](2026-12-26-on-his-way-to-first.md) §7.

**Measure.** Savant's fielding data (2024, all clubs) gives where each infielder started and where he met the ball. `analysis/statcast/infield_depth.py` uses only balls that he turned into an out. "In" is his distance from home at the start less that of the place where he took the ball. Mean ± error of the mean, in m:

| Man | Ball (mph) | MLB | Game before | Game now |
|---|---|---:|---:|---:|
| 1B | under 80 | 2.9 ± 0.1 | 4.8 ± 0.2 | 3.2 ± 0.2 |
| 1B | 80 to 95 | 1.0 ± 0.1 | 2.5 ± 0.3 | 0.9 ± 0.3 |
| 1B | over 95 | 0.4 ± 0.1 | 0.5 ± 0.5 | -0.2 ± 0.4 |
| 2B | under 80 | 2.6 ± 0.1 | 6.1 ± 0.2 | 5.5 ± 0.2 |
| 2B | 80 to 95 | 0.7 ± 0.1 | 3.9 ± 0.2 | 3.3 ± 0.2 |
| 2B | over 95 | 0.1 ± 0.1 | 2.9 ± 0.2 | 2.0 ± 0.2 |
| 3B | under 80 | 3.3 ± 0.1 | 5.3 ± 0.1 | 4.8 ± 0.2 |
| 3B | 80 to 95 | 1.4 ± 0.1 | 2.6 ± 0.2 | 2.0 ± 0.2 |
| 3B | over 95 | 0.5 ± 0.1 | 1.7 ± 0.3 | 1.0 ± 0.3 |
| SS | under 80 | 3.4 ± 0.1 | 6.8 ± 0.2 | 6.7 ± 0.2 |
| SS | 80 to 95 | 1.5 ± 0.1 | 4.7 ± 0.1 | 4.2 ± 0.1 |
| SS | over 95 | 0.5 ± 0.1 | 2.7 ± 0.2 | 2.1 ± 0.2 |

(MLB: 30,708 balls. Game: seeds 0 to 199, about 3,500 balls each.)

**Is MLB's number right?** Three checks:

- Tom Tango of MLB says that for an out the point is where the fielder took the ball ([infield OAA](https://www.mlb.com/glossary/statcast/outs-above-average)). For a ball that goes through, it is a computed place, so those are left out.
- The start points and the meeting points use one grid of 15 ft squares, with no shift between them.
- On 16 MLB highlight clips, middle infielders take balls of 85 to 105 mph at the back edge of the dirt, almost without moving in.

Savant's published hit spots (`hc_x`, `hc_y`) put the same balls 5 to 6 m too near home. Do not use them for depth.

## 2. Cause 1: he took the first ball that he could

An infielder with time in hand already came in under control (2026-12-22). But he went for the *first* take that he could make under control. That is the one nearest home. A real man with time lets the ball come to him.

**Now** he goes for the last take under control that still makes each out the first one made. He gives up no out for it. With a slow ball or a fast runner he has no such time, and he charges as before.

In the unit test, 279 ground balls are played with and without the rule: the same man takes each ball, 97 of them later, and the outs are 329 in both.

**A check that was not fitted: the first baseman and the pitcher.** With first base empty, MLB's first baseman makes 55% of these outs alone and gives the other 45% to the pitcher who covers (4,199 outs of 2024, Savant's play text). Ours made 69% alone; now 54% (478 outs). With a runner on first: MLB 79%, ours 71% before and 68% now (186 outs, too few to tell).

## 3. Cause 2: our ground ball gets to him late

> Corrected the next day: [a quicker ground ball](2026-12-27-quick-ground-ball.md).

This is the larger part. The same speed, angle and depth, timed frame by frame on 24 MLB highlight clips (two samples, 11 and 13 clips; `gb_video_check`, 2,000 rpm):

- Our ball reaches the infielder 0.45 s later than MLB's (median; 0.46 s and 0.37 s in the two samples). 23 of the 24 are late.
- It crosses the back of the dirt at 11 to 20 m/s. The time that MLB's ball takes needs a mean speed of about 20 to 40 m/s over the whole way.
- With the friction of the bounce at 0.6 of its value and no loss from ploughing into the dirt, the median gap is 0.00 and -0.03 s, and our men take the ball about as deep as MLB's.

It cannot be corrected alone. With a ball as quick as that, our infielders let .28 (ploughing at 0.3 of its value) to .34 (both changes) of MLB's mix of balls through (MLB .185), and hits on ground balls go from .24 to .32 or more. Their first steps and reach were fitted to the slow ball. The ball and the infielders' first steps must be fitted again together, and the outfielders' pickups checked after that. That is the next change.

**Why, as far as known.** The loss at a bounce comes from a field survey ([Brosnan & McNitt 2005](https://plantscience.psu.edu/research/centers/turf/research/annual-reports/2005/brosnan3.pdf/@@download/file/brosnan3.pdf), physics-spec §9.2): a ball at 40 m/s that strikes at 25 degrees. Its dirt was the skin beside first and third and at second, with 5 to 25 mm of loose material. It did not test the hard dirt round home plate, where about 65% of our ground balls strike first ([note](2026-12-07-dirt-pace-speed.md)), and it did not test flat bounces. So the clips do not contradict the survey. They contradict the way the game uses it at those two places.

A trial with no digging loss on the dirt at home, and elsewhere a loss that grows with the square of the downward speed (equal to the survey at its own angle), brings the median gap from -0.45 to -0.11 s. The scatter falls from 0.21 to 0.15 s. The same balls then reach the outfielders about 0.5 s too early, so the outfield grass must slow them more. That is not solved.

## 4. In games

Runs, walks, strikeouts and hits do not move beyond chance (300 games a set; base `8473aab5`; no rules warnings):

| Before → after | Seeds 0 to 299 | Seeds 1000 to 1299 |
|---|---:|---:|
| Runs a team-game | 5.04 → 5.00 | 4.82 → 4.71 |
| K% | 19.9 → 20.0 | 19.5 → 19.5 |
| BB% | 11.2 → 11.2 | 11.0 → 11.1 |
| HR/PA | 2.87% → 2.83% | 2.60% → 2.53% |
| Hits on ground balls | .247 → .246 | .236 → .233 |
| Hits on line drives | .689 → .690 | .678 → .682 |
| Hits on fly balls | .105 → .102 | .107 → .106 |
| Ground balls with two outs or more | .058 → .058 | .060 → .060 |

## 5. Again

```bash
cd sim
cargo run --release -p bb_game --example gb_hit_probe -- 0 50 > <dir>/g_0.csv     (and 50, 100, 150)
python3 -I ../analysis/statcast/infield_depth.py <Savant OAA files> <Savant ground-ball files> <dir>
RPM=2000 cargo run --release -p bb_game --example gb_video_check < clips.csv      (id,ev,la,depth_ft,seconds)
```

The 24 clips (id, exit speed in mph, launch angle, depth in ft, seconds from bat to glove):

```
c9,91.6,2,148,1.25
c16,97.3,-18,148,1.41
c83,86.4,-20,138,1.68
c84,87.1,2,150,1.6
c85,88.1,-11,148,1.77
c87,90.8,-21,130,1.5
c90,92.4,-5,150,1.42
c95,95.7,-15,148,1.6
c99,96.5,-1,149,1.3
c107,100.2,-2,141,1.37
c118,104.8,-6,142,1.17
c200,74.5,-1,138,1.8
c202,62.2,-15,74,1.1
c203,64.9,-11,116,1.45
c205,81.6,-26,141,1.9
c206,83,-17,135,1.77
c207,83.9,4,128,1.4
c208,80.1,-10,95,0.98
c209,83.3,-20,150,1.9
c210,91.5,3,142,1.28
c212,91.2,-21,135,1.72
c214,86.6,-8,142,1.4
c215,104.2,-8,151,1.16
c219,95.6,-6,138,1.3
```
