# Outfield positioning by batter, and fly-ball hits by landing place (2026-12-07)

Thread "Check outfielder positioning by batter". Main `782a888` plus the fly-ball-hits note (`f9ee61a`). Measurement only: no game change.

## 1. Question

The [fly-ball-hits note](2026-12-07-fly-ball-hits.md) found two fielding differences that cancel: the sim catches too many short flies (200–275 ft) and lets too many medium flies (275–350 ft) fall. Lead: MLB outfielders move for each batter; the sim's stand at one spot for all batters (LF 290 ft at 30° toward the line, CF 320 ft straight away, RF 290 ft at 30°). Do MLB outfielders move by batter, and does that explain the two differences?

## 2. Data

- **MLB positions by batter hand:** Baseball Savant Fielder Positioning, 2024, `/visuals/position_data?type=player&firstBase=0&shift=0&batSide=<R|L>&season=2024&attempts=1` (the endpoint of the [infield alignment note](2026-11-14-infield-alignment.md)), PA-weighted means.
- **MLB positions by batter:** the Batter Positioning visual's endpoint (`type=player_at_bat&player_id=<id>`), one row per plate appearance, positions rounded to 10 ft. All 418 batters with 150+ PA in 2024 (236 right, 182 left). Means saved in `analysis/statcast/data/of_positions_by_batter_2024.json`; script `analysis/statcast/of_positioning.py`.
- **MLB balls in play:** 2024 season from `statcast_search/csv` as in the fly-ball-hits note (123,832 balls).
- **Sim:** `examples/fly_hits.rs`, seeds 0 and 1000, 300 games each, on main and on a trial with the outfielders at MLB's spots by batter hand (patch `patches/2026-12-07-of-spots-by-hand.patch`, not merged). Script `analysis/statcast/fly_hits_landing.py`.

## 3. Where MLB outfielders stand

Depth in ft from home plate, angle in degrees (+ toward the 1B line). Sim for all batters: LF 290 / −30, CF 320 / 0, RF 290 / +30.

| | LF | CF | RF |
|---|---|---|---|
| vs right-handed batter | 302.7 / −26.2 | 322.5 / +1.7 | 291.2 / +28.1 |
| vs left-handed batter | 290.2 / −28.8 | 320.9 / −2.1 | 300.8 / +25.8 |

- **By hand:** the outfielder on the batter's pull side plays about 11 ft deeper. All three stand a few degrees toward center from the sim's spots (LF vs a right-handed batter: 13 ft deeper and 4°, about 20 ft, nearer center).
- **By batter, within one hand, the shade is small.** One spread (standard deviation) of the batter means: 3–5 ft in depth, 1.0–1.5° sideways (5–8 ft at 300 ft). The middle 90% of batters fall within about ±6 ft depth and ±2°.
- **It follows the batter.** Against each batter's own flies (25–50°, 2024): the outfield's sideways shade follows the batter's average fly direction (r = 0.75 right, 0.71 left), but at only 0.16° per degree; its depth follows the batter's average fly carry (r = 0.61, 0.63) at 0.11–0.14 ft per ft. So MLB outfielders do shade per batter, by about one sixth of how far the batter's flies differ from average.

## 4. Sim outfielders at MLB's spots by hand (trial)

| Fly balls 25–50°, home runs out | Main | Trial |
|---|---|---|
| Hit rate, all flies | .081 | .081 |
| Carry 200–275 ft | .136 | .168 |
| Carry 275–350 ft | .037 | .052 |
| Carry 350–400 ft | .109 | .061 |

The total does not move. More short flies fall (toward MLB), but more medium flies fall and fewer deep ones. **MLB's spots do not close the gap; per-batter shade, at ±1° and ±4 ft, is too small to matter.**

## 5. A measurement fix: landing direction, not launch direction

Savant's spray (`hc_x`, `hc_y`) is where the ball was caught or fielded. The fly-ball-hits note compared it with the sim's *launch* direction. Sim flies curve in the air toward the opposite field: landing minus launch is −6.0° on average (spread 7.2°). Compared like for like, by where the ball comes down:

**Spray of flies, by landing direction (pull side +):**

| Direction | MLB share | MLB hit | Sim share | Sim hit |
|---|---|---|---|---|
| oppo 30°+ | 20.3% | .165 | 27.9% | .095 |
| oppo 15–30° | 19.2% | .109 | 24.6% | .097 |
| oppo 0–15° | 20.8% | .092 | 19.1% | .044 |
| pull 0–15° | 18.5% | .109 | 13.9% | .044 |
| pull 15–30° | 12.2% | .118 | 9.0% | .110 |
| pull 30°+ | 9.0% | .210 | 5.4% | .112 |

Sim flies are not bunched in center. They go too much to the opposite field (52% past 15°, MLB 39%) and too little to the pull side (14%, MLB 21%).

**Same balls, MLB rates, by landing direction:**

| Measure | Sim own | MLB rate on sim balls |
|---|---|---|
| Exit speed × launch angle × landing direction (15°) | .075 | .092 (93% covered) |
| Landing place: field angle 5° × carry 15 ft, by hand | .076 | .097 (93%) |
| — carry 200–275 ft | .133 | .174 |
| — carry 275–350 ft | .037 | .039 |
| — carry 350–400 ft | .102 | .150 |

So, measured like for like:

- **Medium flies match MLB** (.037 vs .039). The "too many medium flies fall" finding came from the launch-direction mismatch.
- **The sim catches too many short flies and too many deep flies.** On the sim's own balls MLB would give .092–.097 hits; the sim gives .075. Fielding is about 0.02 of the 0.048 gap (about 40%); the ball mix (speed, angle, direction) is the rest.
- Short flies 200–250 ft: sim outfielders catch 62% of them, MLB outfielders 48% (pooled, not same balls). Infielders' share is the same (11% both).

## 6. Conclusion and leads

- MLB outfielders shade per batter, but little (±4 ft deep, ±1° sideways, one spread). Shade by hand is bigger (about 11 ft deeper on the pull side). Putting the sim outfielders at MLB's spots by hand does not change fly hits. **Positioning is not the cause.**
- Measured like for like, the sim's outfield catches too many short flies (in front of the outfielders) and too many deep flies (350–400 ft, near the wall). Medium flies match. This is about 40% of the fly-ball hit gap. Next lead: how far an outfielder can run in and back in the time (catch grid by direction: in, back, side), and hang time against carry.
- Batting leads (for the desktop session): sim flies curve about 6° toward the opposite field in the air, and land too much to the opposite field. Whether real flies curve that much is not checked here (Savant gives no launch direction).
- The MLB-spots-by-hand trial is kept as a patch. MLB's by-hand spots are sourced and could replace the fixed spots later, but alone they change nothing in the fly-ball rate.
