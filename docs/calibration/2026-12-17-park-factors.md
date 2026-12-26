# What the 30 home fields change

> **2026-12-26:** the 0.85 to 1.20 limit is removed, and Denver has [normal walls](2026-12-26-denver-walls.md) again. The Denver numbers below are for the tall walls.

> Historical results. See [club park validation and Denver doubles](2026-12-20-club-parks.md) for the follow-up on draft #84. Open items below describe the earlier builds.

## Denver check on 2026-12-19

After porting [PR #70](https://github.com/npatricksmith-oss/3d-baseball/pull/70) to `9e33686a`, we played the same 48 seeds (0–47) in three conditions. All 144 games finished. Rates below combine both teams' official box scores per game.

| Field | Elevation (ft) | Runs | HR | Doubles | Triples | Run factor ± SE |
|:---|---:|---:|---:|---:|---:|---:|
| Cedar Hollow | 15 | 7.312 | 2.042 | 2.688 | 0.062 | 1.000 |
| Cedar Hollow | 5,280 | 11.771 | 4.583 | 3.354 | 0.083 | 1.610 ± 0.139 |
| Platte Terrace | 5,280 | 7.938 | 0.979 | 5.875 | 0.229 | 1.085 ± 0.118 |

At Cedar Hollow, changing only elevation added 0.67 doubles per game. Switching to Denver’s layout at the same altitude added another 2.52 doubles while home runs fell by 3.60. This points to field geometry as a contributor. The comparison does not separate the effects of distance, wall height and foul territory or trace individual doubles to wall contacts. No dimensions were changed. The uncertainty in the run factor is too large to certify Denver’s balance. The 1,000-game check at every park is still open.

To repeat this comparison from `sim/`, run

```sh
cargo run --release --locked -p bb_game --example park_factors -- 48 --match-elevation 27
```

## Original measurements from PR #70

The results below describe the December 17 builds, including their own client compatibility checks. Later changes to the simulation can change the numbers. The Three.js port keeps C ABI 2.

**Denver now measures 1.19885 ± 0.028 in 1,000 games.** Its point estimate falls just inside the [league band](../league-spec.md#21-teams-and-parks) of 0.85 to 1.20. The other 29 parks measured 0.880 to 1.115 in the 200-game comparison. The complete 1,000-game comparison is still outstanding. The cloud machine stopped before the run finished. The samples do not establish that every true factor is inside the band.

Before the final Denver change, the 30 clubs averaged **6.8105 runs and 1.7615 home runs per game** across 6,000 games, compared with 6.625 and 1.835 in 200 games at Cedar Hollow. That is a 1.028 run factor for an equal mix of the 30 clubs. The league actually plays with different players, schedules and weather. None of these measurements changes the game or adjusts a player's statistics.

## How to repeat it

From `sim/`, at `8ccf83f9` or later, run

```sh
nice -n 10 cargo run -j 8 --release -p bb_game --example park_factors -- 200
nice -n 10 cargo run -j 8 --release -p bb_game --example park_factors -- 1000 27
```

Without arguments the example plays 1,000 games at every park. The table uses the same 200 seeds (0–199) everywhere, including the reference, for 6,200 games. We ran the parks in batches and repeated the affected rows after moving walls. The longer check includes those first 200 seeds. Both teams use the standard average-player setup, including the same seeded bat speeds. Every game has still air at 70 °F, 50% humidity, dry ground and the park's own elevation. The [club list and dimensions](../park-visuals.md#30-parks) use the same IDs.

All counts combine both teams and include extra innings. Hits on balls in play are official hits less home runs. Doubles and triples are included in that column. Foul outs count catches of foul balls. The two factors divide the park's runs or home runs per game by Cedar Hollow's corresponding mean. The 0.85–1.20 target applies to the run factor. A home-run factor of 0.57 means about 43% fewer home runs.

Each SE is for the factor to its left. For each seed subtract the reference count times the estimated factor from the park count. Divide the sample standard deviation of those differences by the square root of the number of games and by the reference mean. This paired estimate accounts for the shared seeds and uncertainty in the denominator. Cedar Hollow divided by itself is exactly 1. Nearby rankings can easily swap. The estimates also reuse the seeds used to choose dimensions.

## Results with 200 games at each park

This table records the earlier revision `e51b6b84`. For Denver only, use the updated row under [the longer check](#longer-denver-check) for the current field.

| ID | Park | R/G | HR/G | Non-HR H/G | 2B/G | 3B/G | Foul outs/G | Run factor | SE | HR factor | SE |
|---:|:---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 255 | Cedar Hollow Park | 6.625 | 1.835 | 12.240 | 2.665 | 0.055 | 1.965 | 1.000 | 0.000 | 1.000 | 0.000 |
| 0 | Charles Bend Park | 6.940 | 1.980 | 12.500 | 2.665 | 0.060 | 1.595 | 1.048 | 0.042 | 1.079 | 0.054 |
| 1 | Harlem Yard Park | 6.830 | 1.960 | 12.215 | 2.370 | 0.055 | 1.610 | 1.031 | 0.038 | 1.068 | 0.042 |
| 2 | Lakeshore Yard | 6.845 | 1.810 | 12.535 | 2.695 | 0.070 | 1.875 | 1.033 | 0.044 | 0.986 | 0.057 |
| 3 | Patapsco Yard | 7.100 | 2.175 | 12.240 | 2.490 | 0.065 | 1.765 | 1.072 | 0.036 | 1.185 | 0.051 |
| 4 | Garrison Channel Park | 6.780 | 1.925 | 12.375 | 2.625 | 0.050 | 2.025 | 1.023 | 0.022 | 1.049 | 0.029 |
| 5 | Stockyards Field | 7.205 | 1.915 | 12.765 | 3.005 | 0.075 | 2.080 | 1.088 | 0.055 | 1.044 | 0.070 |
| 6 | Cuyahoga Yards | 7.210 | 2.255 | 12.185 | 2.415 | 0.050 | 1.590 | 1.088 | 0.054 | 1.229 | 0.082 |
| 7 | Ironworks Field | 6.800 | 1.525 | 12.960 | 3.225 | 0.100 | 2.190 | 1.026 | 0.055 | 0.831 | 0.057 |
| 8 | Fountain Bluff Park | 6.300 | 1.045 | 13.115 | 3.510 | 0.095 | 2.245 | 0.951 | 0.046 | 0.569 | 0.045 |
| 9 | Northgate Field | 7.385 | 2.100 | 12.650 | 2.810 | 0.045 | 1.815 | 1.115 | 0.055 | 1.144 | 0.076 |
| 10 | Sunbird Field | 6.295 | 1.475 | 12.270 | 2.965 | 0.090 | 2.155 | 0.950 | 0.042 | 0.804 | 0.047 |
| 11 | Gusher Park | 6.410 | 1.420 | 12.465 | 2.670 | 0.095 | 1.745 | 0.968 | 0.036 | 0.774 | 0.043 |
| 12 | Trinity Range Field | 6.225 | 1.625 | 12.370 | 2.980 | 0.075 | 1.970 | 0.940 | 0.043 | 0.886 | 0.059 |
| 13 | Foghorn Field | 6.420 | 1.645 | 12.310 | 2.770 | 0.060 | 2.035 | 0.969 | 0.030 | 0.896 | 0.035 |
| 14 | Estuary Field | 5.875 | 1.205 | 12.330 | 3.170 | 0.105 | 2.790 | 0.887 | 0.034 | 0.657 | 0.038 |
| 15 | Liberty Row Park | 7.260 | 2.275 | 11.995 | 2.260 | 0.045 | 1.635 | 1.096 | 0.046 | 1.240 | 0.063 |
| 16 | Bridgeview Park | 6.940 | 2.170 | 12.030 | 2.285 | 0.065 | 1.675 | 1.048 | 0.042 | 1.183 | 0.056 |
| 17 | Peachtree Yards | 7.205 | 1.860 | 12.955 | 2.970 | 0.060 | 1.835 | 1.088 | 0.058 | 1.014 | 0.071 |
| 18 | Marshals Landing Park | 7.165 | 2.105 | 12.490 | 2.735 | 0.060 | 2.340 | 1.082 | 0.041 | 1.147 | 0.052 |
| 19 | Biscayne Palms Park | 6.600 | 1.850 | 12.370 | 2.670 | 0.055 | 2.005 | 0.996 | 0.022 | 1.008 | 0.026 |
| 20 | Gale Harbor Park | 6.780 | 1.630 | 12.785 | 3.120 | 0.060 | 1.950 | 1.023 | 0.052 | 0.888 | 0.061 |
| 21 | Riverbend Ballpark | 7.090 | 1.920 | 12.490 | 2.750 | 0.045 | 1.875 | 1.070 | 0.051 | 1.046 | 0.071 |
| 22 | Three Rivers Yard | 7.100 | 1.930 | 12.680 | 2.920 | 0.075 | 2.020 | 1.072 | 0.051 | 1.052 | 0.070 |
| 23 | Gateway Brickyard Park | 7.135 | 2.245 | 12.210 | 2.610 | 0.055 | 2.180 | 1.077 | 0.051 | 1.223 | 0.080 |
| 24 | Kinnickinnic Yard Park | 6.710 | 1.770 | 12.555 | 3.050 | 0.050 | 2.025 | 1.013 | 0.052 | 0.965 | 0.065 |
| 25 | Bunker Rim Park | 6.365 | 1.235 | 12.805 | 3.240 | 0.095 | 2.295 | 0.961 | 0.045 | 0.673 | 0.051 |
| 26 | Saguaro Yard | 6.285 | 1.085 | 13.280 | 3.500 | 0.160 | 2.115 | 0.949 | 0.051 | 0.591 | 0.046 |
| 27 | Platte Terrace Field | 9.065 | 2.330 | 14.395 | 5.500 | 0.105 | 2.365 | 1.368 | 0.073 | 1.270 | 0.091 |
| 28 | Embarcadero Yard | 6.165 | 1.325 | 12.585 | 3.065 | 0.095 | 2.505 | 0.931 | 0.034 | 0.722 | 0.040 |
| 29 | China Basin Yard | 5.830 | 1.055 | 12.525 | 3.165 | 0.120 | 2.245 | 0.880 | 0.032 | 0.575 | 0.036 |

Kansas City, San Francisco and Arizona recorded the fewest home runs. All three produced more doubles and triples than Cedar Hollow. The New York Skyliners' short right porch gave 1.960 homers per game against San Francisco's 1.055. Denver's lead over Philadelphia is only 11 home runs in 200 games. The sample supports the difference between the extremes much better than the order of the top few.

Oakland has 80 ft behind home and 65 ft down the sides. It averaged 2.790 foul outs, compared with 1.595 in Boston (46 and 40 ft). That fits the extra room to make a catch. The comparison also changes the outfield and elevation, so it cannot tell us exactly how many runs the foul ground alone saves.

## What moved and what remains open

To keep the short porches without excessive scoring, we moved centre field back and raised parts of the fence for the New York Skyliners (run factor 1.229 → 1.031), Cincinnati (1.208 → 1.070) and Atlanta (1.248 → 1.088). San Francisco started at 0.812. Bringing the fence in, lowering the left and centre walls and trimming foul ground gave 0.842 and then 0.880 while keeping the 23 ft wall in right.

For Denver we kept 5,280 ft and changed dimensions alone. These are 200-game trials. The taper starts where each side wall turns toward its foul pole. Measurements are in feet.

| Denver layout | L/C/R | Wall L/C/R | Back/side | Taper | R/G | HR/G | 2B/G | Run factor | HR factor |
|:---|:---|:---|:---|---:|---:|---:|---:|---:|---:|
| Original | 341/423/341 | 13/12/14 | 78/64 | 100 | 9.420 | 2.410 | 5.245 | 1.422 | 1.313 |
| Deeper, taller | 341/426/341 | 21/14/19 | 80/65 | 260 | 9.085 | 1.830 | 5.775 | 1.371 | 0.997 |
| Near the limits | 341/426/341 | 29/29/29 | 80/65 | 275 | 8.550 | 1.080 | 6.440 | 1.291 | 0.589 |
| Closer, high wall | 335/405/338 | 29/24/28 | 80/65 | 269 | 8.925 | 2.195 | 5.540 | 1.347 | 1.196 |
| **Previous** | **338/411/340** | **22/19/21** | **80/65** | **260** | **9.065** | **2.330** | **5.500** | **1.368** | **1.270** |

The previous layout lowered scoring while keeping the home-run lead. In the largest layout the home-run rate fell below Cedar Hollow's, but doubles rose to 6.44 per game. None of the five layouts met both goals. The larger sample below still shows nearly twice as many doubles as the reference. How much comes from extra carry, changes to pitching at altitude or the way fielders play deep balls remains unexplained. Physics, climate and the statistics constant `PARK_FACTOR = 1.0` are unchanged.

### Longer Denver check

The first two rows are from the earlier branch. The next four are additional runs of seeds 0–999 with the same calm conditions, measured on the cloud build based on `7d0120dd`. The reference totals agree exactly. The additional runs recorded standard errors for the run factor only.

| ID | Park | R/G | HR/G | Non-HR H/G | 2B/G | 3B/G | Foul outs/G | Run factor | SE | HR factor | SE |
|---:|:---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 255 | Cedar Hollow Park | 6.809 | 1.912 | 12.300 | 2.745 | 0.059 | 1.936 | 1.000 | 0.000 | 1.000 | 0.000 |
| 27 | Platte Terrace Field | 9.185 | 2.307 | 14.494 | 5.358 | 0.123 | 2.446 | 1.349 | 0.030 | 1.207 | 0.036 |
| 0 | Charles Bend Park | 7.039 | 2.044 | 12.535 | 2.657 | 0.048 | 1.557 | 1.034 | 0.016 | 1.069 | — |
| 2 | Lakeshore Yard | 6.653 | 1.779 | 12.492 | 2.841 | 0.050 | 1.950 | 0.977 | 0.018 | 0.930 | — |
| 8 | Fountain Bluff Park | 6.032 | 1.000 | 12.870 | 3.683 | 0.109 | 2.151 | 0.886 | 0.020 | 0.523 | — |
| 27 | **Platte Terrace Field, current** | **8.163** | 1.031 | 15.464 | 6.298 | 0.260 | 2.489 | **1.19885** | 0.028 | 0.539 | — |

Denver at 341/425/341 ft, 29½ ft walls, 80/65 ft foul ground and a 270 ft taper start produced 8,163 runs against Cedar Hollow's 6,809. Two earlier 1,000-game trials gave 9.190 runs per game at 341/423/341 with 13/12/14 ft walls and 8.174 at 341/426/341 with 29 ft walls and a 260 ft taper start. That last ratio rounds to 1.200 but exceeds the limit. Only the dimensions changed. The extra foul outs and shift from homers to doubles are consistent with the larger foul ground and taller fence. Denver still has unusually many doubles and fewer homers than Cedar Hollow. This comparison does not isolate the effect of elevation alone.

Giving each club equal weight and replacing just the previous Denver rate in the 200-game table with the current 1,000-game rate gives **6.7804 runs per game**. This mixed sample is provisional. Repeat the command with 1,000 games and no club filter for a common denominator.

## Reference and old records

We built main (`345469b9`) and the park branch separately. Running `nice -n 10 cargo run -j 8 --release -p bb_game --example digest_sets` on each gave byte-identical output for seeds 0–299 and 1,000,003,000–1,000,003,299. Both 600-line files had SHA-256 `15aeaf6eb912a9963e6028dfcc63e8d8302e60ee376afad6b743d4faa4741847`.

The standard `sim-cli games --n 300` reports also matched line for line apart from elapsed time. These are the same before and after. The seed-1000 set had one `play_timeout` warning in both builds. Its cause is outside this comparison.

| CLI seed | Runs/team-game | PA/team-game | Pitches/game | K% | BB% | HR/PA | Reached on BIP | Hit rates GB / LD / FB / PU | Foul outs/game |
|---:|---:|---:|---:|---:|---:|---:|---:|:---|---:|
| 0 | 3.45 | 37.9 | 280 | 19.1% | 11.9% | 2.51% | 28.7% | .237 / .625 / .065 / .001 | 1.97 |
| 1000 | 3.31 | 38.1 | 280 | 19.4% | 11.9% | 2.20% | 28.6% | .233 / .618 / .071 / .001 | 1.98 |

A C caller built against each matching header compared the play info and 21 frames apiece from all 63 saved timelines, the seeded weather at all 31 IDs and the original part of the plain game's park export. The bytes matched. A six-club league created on main (seed 4, 12 scheduled games per club, two days played) verified all 12 logs in both builds, with the same state digest prefix `ec87983b70476109`. All three top-level games from the latest day replayed on the reference field with their original digests. No save migration was needed.
