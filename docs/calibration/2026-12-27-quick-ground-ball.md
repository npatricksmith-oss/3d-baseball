# A quicker ground ball, and infielders who start quicker

2026-12-27. Follows [where infielders take a ground ball](2026-12-26-infield-depth.md) §3. Rules: physics-spec §9.1 and §9.2, agent-models §5.2 and §5.3. Code: `bb_physics/src/ground.rs`, `INFIELDER_TAU_S`, `PIVOT_S_50`.

## 1. The fault

Two things on MLB video did not agree with our ground ball:

- **A flat ground ball got to the infielder late:** 0.37 s in the middle of 24 clips, and up to 0.45 s with less spin.
- **A chopped ball went on too fast over the grass:** 8 m/s, against 5 to 6 on MLB video (four clips). Its first hop off the clay was right.

The infielders were fitted to the late ball, so ball and men had to change together.

## 2. The ball

**The old rule** kept a *share* of the ball's speed at each bounce: the harder the ball came down, the smaller the share. It was fitted to the only field survey ([Brosnan & McNitt 2005](https://plantscience.psu.edu/research/centers/turf/research/annual-reports/2005/brosnan3.pdf/@@download/file/brosnan3.pdf)): 40 m/s, 25 degrees.

**The new rule** takes a fixed *speed* for each m/s that the ball comes down. The ball digs in and must climb out of the dent, and that costs a slow ball as much as a fast one.

| Ground | Speed lost for each m/s down | From / in full, m/s down | Fitted to |
|---|---:|---:|---|
| Raked dirt | 0.29 | 4 / 5 | the survey, 0.539 kept |
| Grass | 0.57 | 4 / 5 | the survey, 0.430 kept |
| Clay round home plate | 0.22 | 10 / 20 | nine chopped balls on video |

**Which source wins.** They do not disagree. The survey measured balls that came down at 13 to 23 m/s on raked dirt and on turf, and the new rule gives its two numbers exactly. It did not measure flat bounces, slow balls or the packed clay at home plate. For those the clips decide.

**Checks**

| Check | Measured | Old rule | New rule |
|---|---:|---:|---:|
| Speed kept at 35° against 25° (survey team, 2007) | 0.822 | 0.813 | 0.765 |
| Speed kept at 40 m/s against 31 m/s, mean of two fields | 0.99 | 0.90 | 0.99 |
| 24 flat clips to infielders, ours later by (middle), s | 0 | 0.37 | 0.15 |
| 20 flat clips to outfielders, ours later by (mean), s | 0 | | -0.18 |
| First hop of nine chopped balls, ours faster by (mean), m/s | 0 | 0.1 | -0.1 |
| Four of them later, on the grass, ours faster by (mean), m/s | 0 | 2.5 | 0.7 |

The clay round home plate needs a loss of its own. A trial with no loss there made the first hop of the chopped balls 4.3 m/s too fast.

The first check is worse than before. The angle of the survey is a small sample too, so this stays open.

**Air.** A ball that rolls on a plane has a drag coefficient of about 1 in the only measurements. We use 1.0 now, not 0.7 (physics-spec §9.2).

**Spin.** Our ground balls leave the bat with topspin: about 2,000 rpm at -5°, 3,300 at -15°, 4,100 at -25° and 5,800 at -45° (80 games). The clips are played with the spin of their angle.

### The chopped balls

2024 highlight clips of balls to third base and shortstop, launched below -40° and under 85 mph. The place of each bounce comes from the bases, the plate and the rubber in the picture. First-hop speed is the way from the first bounce to the second over its time.

| Exit speed, mph | Launch | First hop, m/s: MLB | before | now | On the grass, m/s: MLB | before | now |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 78.3 | -66° | 10.2 | 10.5 | 9.9 | 5.0 | 7.6 | 6.4 |
| 54.0 | -57° | 13.8 | 11.9 | 11.2 | 6.2 | 8.0 | 5.6 |
| 48.5 | -52° | 11.6 | 12.3 | 12.6 | 5.8 | 8.2 | 7.0 |
| 53.0 | -57° | 9.6 | 11.8 | 11.1 | 4.8 | 8.0 | 5.4 |
| 69.6 | -66° | 10.1 | 10.6 | 9.6 | | | |
| 55.0 | -46° | 13.9 | 13.9 | 14.6 | | | |
| 67.4 | -52° | 14.4 | 13.6 | 13.7 | | | |
| 69.4 | -56° | 14.3 | 12.8 | 12.8 | | | |
| 77.0 | -57° | 11.8 | 12.8 | 13.0 | | | |

(Ours on the grass: between 2.2 and 2.7 s after contact.)

The clips are not in the repository.

## 3. The men

- **First steps.** An infielder waits on his toes. Trained athletes who start from that stance ([Vuong et al. 2023](https://pmc.ncbi.nlm.nih.gov/articles/PMC9808808/), Table 2) fit a τ of 0.70 to 0.87 s. We take the middle, 0.78 s, for infielders (1.0 s before). Other fielders keep 1.0 s.
- **Two wrong choices.** The quicker ball showed them. An infielder waited for the pitcher on a ball that the pitcher was not sure to reach. And a man who could step on second himself threw the ball there, unless he had much time to spare. Both are corrected.
- **The pivot at second.** 13 pivots on MLB video take 0.62 s in the middle. Clips show the plays that worked, so 0.70 s is used for all (0.45 s before). Double plays on ground balls with a man on first and less than two outs, by the man who fields it, ours / MLB: shortstop .57 / .54, second .44 / .44, third .34 / .40, pitcher .31 / .27, first .34 / .23 (200 games, few balls each).

## 4. MLB's own ground balls

Statcast 2024. Our infield plays the same balls (about 40,300). Before is the fifth shared run (`9b701ab7`). The start of 0.78 s is the middle of the source, not a fit to this table; 0.70 s gives .163 through and .226 safe.

| Exit speed | Through the infield: MLB | before | now | Batter safe: MLB | before | now |
|---|---:|---:|---:|---:|---:|---:|
| all | .19 | .199 | .180 | .27 | .262 | .248 |
| under 80 mph | .03 | .057 | .047 | .15 | .142 | .110 |
| 80 to 90 | .11 | .150 | .100 | .19 | .218 | .175 |
| 90 to 100 | .24 | .237 | .234 | .32 | .290 | .303 |
| 100 and more | .37 | .349 | .334 | .43 | .397 | .398 |

So the infield as a whole is about as good as before against MLB. Balls through at 80 to 90 mph are better. Infield hits on slow balls are worse.

**Steep choppers to the third baseman.** Share of batters safe:

| Launch | MLB | before | now |
|---|---:|---:|---:|
| below -55° | .57 | .44 | .44 |
| -55° to -45° | .43 | .19 | .26 |
| -45° to -35° | .18 | .19 | .16 |
| -35° to -25° | .09 | .12 | .12 |

He still gets too many outs on slow balls: under 65 mph .23 of the batters are safe, in MLB .30 (before .25).

**Where they take it.** Metres nearer home than the start, for outs, 70 to 105 mph, on balls of the same launch angle, so that the mix of balls does not count. MLB / before / now:

| Launch | 1B | 2B | 3B | SS |
|---|---:|---:|---:|---:|
| below -35° | 4.3 / 3.6 / 3.3 | 4.8 / 8.4 / 7.9 | 5.3 / 6.3 / 5.5 | 5.1 / 8.9 / 8.9 |
| -35° to -20° | 1.6 / 1.0 / 0.4 | 2.2 / 4.9 / 3.5 | 2.1 / 2.7 / 2.0 | 2.9 / 5.8 / 4.7 |
| -20° to -8° | 0.7 / 0.7 / 1.0 | 0.6 / 2.5 / 2.0 | 1.0 / 1.4 / 1.2 | 1.5 / 3.5 / 2.2 |
| above -8° | 0.5 / -0.5 / -0.3 | -0.1 / 1.3 / 1.5 | 0.7 / 0.8 / 0.1 | 0.4 / 1.9 / 1.4 |

First and third basemen are right to about 1 m. **Open:** second basemen and shortstops still come in 1 to 2 m too far, and 3 to 4 m on steep choppers.

**Who fields it** (share of ground balls, not fitted). MLB / before / now:

| Launch | P | C | 1B | 2B | 3B | SS |
|---|---:|---:|---:|---:|---:|---:|
| below -35° | .33 / .36 / .37 | .06 / .02 / .08 | .14 / .20 / .16 | .09 / .09 / .10 | .29 / .22 / .19 | .09 / .10 / .08 |
| -35° to -15° | .06 / .13 / .09 | 0 / 0 / 0 | .16 / .13 / .15 | .23 / .25 / .25 | .26 / .23 / .22 | .26 / .23 / .22 |
| above -15° | .03 / .03 / .02 | 0 / 0 / 0 | .10 / .09 / .11 | .22 / .20 / .22 | .16 / .12 / .16 | .24 / .22 / .21 |

## 5. In games

300 games a set, on a version with new batting that is not in the game yet (`161bed06`), before → after. The seventh shared run measures the games again on its own version. No rules warnings.

| | Seeds 0 to 299 | Seeds 1000 to 1299 |
|---|---:|---:|
| Runs a team-game | 3.81 → 3.59 | 3.69 → 3.75 |
| K% | 23.5 → 23.6 | 23.4 → 23.1 |
| BB% | 9.5 → 9.4 | 9.6 → 9.7 |
| HR/PA | 2.85% → 2.74% | 2.64% → 2.65% |
| Hits on ground balls | .240 → .233 | .235 → .231 |
| Hits on line drives | .687 → .674 | .695 → .679 |
| Hits on fly balls | .120 → .114 | .120 → .117 |
| Ground balls with two outs or more | .056 → .053 | .056 → .050 |

Runs do not move beyond chance. The game has too few runs now (MLB about 4.4). The ground ball is not the cause.

## 6. Throws bounce too

- A long throw that comes in on one hop now costs more time: 0.07 s at 60 m and 0.17 s at 88 m, against 0.05 and 0.08 s before (mean of third and home). Everybody on the field expects that (`tag_throw::long_hop_cost_s`).
- Dirt takes only half as much speed as grass. A throw home from near a foul line comes down on the base path, and gets there up to 0.18 s sooner than the men expect. They expect grass. Left as it is: a real fielder does not know that to a tenth of a second either.

## 7. Open

- The loss at a steeper angle (0.765, measured 0.822).
- Slow balls: too few infield hits, most of all to the third baseman (§4). The speed of the ball is not the whole cause. Next look: his run in, and the time from glove to release on the run.
- Depth of the middle infielders (§4). Only four clips show a chopped ball far out on the grass.
- Hits between 8° and 15° up the middle give too many extra bases.

## 8. Again

```bash
cd sim
cargo test --release -p bb_physics ground
cargo run --release -p bb_physics --example hops -- 54 -57 6260        (exit speed, launch, rpm)
cargo run --release -p bb_game --example gb_hit_probe -- 0 50 > <dir>/g_0.csv     (and 50, 100, 150)
python3 -I ../analysis/statcast/infield_range.py <Savant OAA files> <Savant ground-ball files> <dir>
python3 -I ../analysis/statcast/infield_depth.py <Savant OAA files> <Savant ground-ball files> <dir>
```
