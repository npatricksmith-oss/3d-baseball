# Fly-ball hits: sim against Statcast (2026-12-07)

Thread "Find why fly balls give too few hits". Main `782a888`. Measurement only: no game change.

## 1. Question

Balls launched 25–50° fall for hits .082 [.078] of the time in the standard run (home runs left out); `sim-cli games` prints "MLB ≈ .13". Is the gap in the fielding or in the balls?

## 2. Data

- MLB: every 2024 regular-season ball in play from Baseball Savant (`statcast_search/csv`, `hfPR=hit_into_play`, six-day windows, 123,709 balls with exit speed and launch angle). Spray from `hc_x`/`hc_y`, pull side positive; carry from `hit_distance_sc`.
- Sim: `examples/fly_hits.rs`, one line per ball in play, standard-run seeds (0 and 1000, 300 games each, 31,669 balls). Carry is home plate to where the ball first comes down (ground, wall, or past the fence).
- Script: `analysis/statcast/fly_hits.py`. Catch-grid check: `examples/catch_grid.rs` (seeds 0–599) against `analysis/statcast/data/catch_rate_grid.json`.

## 3. Results

| Launch band | MLB share | MLB hit | Sim share | Sim hit |
|---|---|---|---|---|
| < 10° | 44.1% | .266 | 53.1% | .287 |
| 10–25° | 22.0% | .628 | 17.7% | .629 |
| 25–50° | 23.7% | .129 | 20.3% | .081 |
| > 50° | 10.2% | .014 | 9.0% | .004 |

The .13 target for flies is right by this rule. Liners (10–25°) match MLB (.628); the ".68" that `sim-cli` prints for them is from another source's classification, not from the launch-angle rule.

**Same balls, MLB rates.** Give each sim fly the 2024 MLB hit rate of balls with the same exit speed (5 mph), launch angle (5°) and spray (15°): .075 (94% of sim balls in cells with 20+ MLB balls), against the sim's own .077 on the same balls. By landing place (carry 15 ft × spray 10°): .077 against .081. So an MLB defense facing the sim's flies would give up about as many hits as the sim's defense does. **The gap is in the flies the batters hit, not in the fielders.**

**What differs in the flies.** Spray of flies (pull side +):

| Spray | MLB share | MLB hit | Sim share | Sim hit |
|---|---|---|---|---|
| oppo 30°+ | 18.0% | .168 | 3.9% | .210 |
| oppo 15–30° | 17.4% | .111 | 32.1% | .067 |
| oppo 0–15° | 18.8% | .094 | 29.2% | .088 |
| pull 0–15° | 17.8% | .110 | 21.7% | .069 |
| pull 15–30° | 14.6% | .121 | 11.7% | .046 |
| pull 30°+ | 13.2% | .214 | 1.3% | .264 |

MLB flies spread evenly from line to line: 31% go more than 30° from center, to the corners, where they fall most often. Sim flies bunch toward center and the opposite-field side: 5% go to the corners. Exit speed and launch angle alone explain about half of the gap (.104 with MLB rates by speed and angle only); spray explains the rest. Spray is batting code (swing and contact direction), owned by another session; see the same pattern for grounders in `2026-12-06-pitcher-ground-balls.md` §7.

**Fielding, by landing place (carry × spray), sim own vs MLB rates on the same balls:**

| Carry | Sim balls | Sim hit | MLB rate |
|---|---|---|---|
| < 200 ft | 301 | .242 | .315 (60% covered) |
| 200–275 ft | 988 | .136 | .203 |
| 275–350 ft | 2,896 | .037 | .011 |
| 350 ft + | 1,398 | .109 | .088 |

The sim catches too many short flies (bloopers in front of the outfielders) and lets too many medium flies fall (most are 3.6–4.5 s balls into the right-center gap, 45–87 ft from the nearest outfielder). The two cancel. Both may come from fixed fielder spots: MLB outfielders shade for each batter, so MLB's rate for a landing place already includes that shading; the sim's spots are the league average for every batter. Not checked here.

**Catch grid (Statcast opportunity time × distance).** On the same mix the sim lets 21.1% of balls land, MLB's cell rates give 24.6%. Statcast measures the distance to where the catch is made ("distance needed … to make the catch", [MLB glossary](https://www.mlb.com/glossary/statcast/catch-probability)); the probe measures to where the ball lands. Moving the sim's distances 3–5 ft shorter, the size of that offset, makes the two equal (22.4% and 21.1%). So the outfielders' reach is within the measurement's error, as found in `2026-12-07-outfield-jump.md`.

## 4. Conclusion and leads

- Cause of the low fly-ball hit rate: the sim's flies go too much to center and the opposite-field gap and too little to the corners (batting). With MLB's spray the fielders as built would give about MLB's rate (MLB mix with sim rates by speed, angle and spray: .139, but only half of MLB's balls fall in cells the sim fills).
- Fielding leads (no change made): too many bloopers caught (200–275 ft, .136 vs .203) and too many medium flies dropped (275–350 ft, .037 vs .011); a per-batter outfield shade is the first thing to check.
- `sim-cli`'s printed liner target ".68" should read ".63" (2024, launch 10–25°).

**Correction (2026-12-07, [outfield-positioning note](2026-12-07-outfield-positioning.md) §5):** the spray comparisons above set the sim's launch direction against Savant's caught-or-fielded direction. Sim flies curve about 6° toward the opposite field in the air. By landing direction, sim flies go too much to the opposite field (not to center), medium flies match MLB, and the sim's fielders catch too many short and deep flies: about 40% of the gap is fielding.
