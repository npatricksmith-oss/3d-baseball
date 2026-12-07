# Outfielders running in and back, against Statcast (2026-12-07)

Thread "Check outfielder positioning by batter", second step. Main `782a888`. Measurement only: no game change. Follows the [outfield-positioning note](2026-12-07-outfield-positioning.md) §5–6: measured by landing place, the sim catches too many short flies and too many deep flies.

## 1. Data

- **MLB catch rate by time and distance:** Statcast's grid (`analysis/statcast/data/catch_rate_grid.json`, opportunity time = pitch release to ball down, distance = outfielder's start to the ball).
- **MLB catch rate by direction:** Statcast's own direction study ([mlb.com, "Catch Probability updated to include direction", 2017](https://www.mlb.com/news/catch-probability-updated-to-include-direction-c232532408)): around each fielder, 0° = toward home plate, 180° = straight back. "Most showed little or no difference at all, but going backwards did"; going back (150–210°) plays as if the fielder were about 1 ft/s slower. So the MLB expectation for a ball is the grid's rate at its time and distance, with 1 ft/s × time added to the distance when he goes back. Since 2018 Statcast also counts plays at the wall as harder ([glossary](https://www.mlb.com/glossary/statcast/catch-probability)); no size is published.
- **MLB outcomes by landing place:** 2024 balls in play (Savant `statcast_search/csv`), `hit_location` for who made the out.
- **Sim:** `examples/catch_grid.rs` (now also writes the direction from the nearest outfielder, the carry and his position), seeds 0–599. `examples/fly_hits.rs`, seeds 0 and 1000 × 300 games. Scripts: `analysis/statcast/catch_by_direction.py`, `analysis/statcast/fly_outcome_by_landing.py`.

## 2. Catches by direction (sim caught minus MLB expectation, same time and distance)

| Direction he runs | Balls | All catches | Outfielders' catches only (balls an infielder caught left out) |
|---|---|---|---|
| In (0–30°) | 1,325 | +13 pts | +4 pts |
| In and to the side (30–90°) | 2,154 | 0 | 0 |
| Back and to the side (90–150°) | 3,395 | +3 pts | +2 pts |
| Straight back (150–180°) | 1,372 | +10 pts | +9 pts |

By carry: straight back past 350 ft +14 pts (793 balls, 23% of them reach the wall in the air); straight in under 250 ft +17 pts. With the sim's distance taken 4 ft shorter (catch point, not landing point), side runs are −3 to −1 pts, straight back still +6 pts (+9 past 350 ft), straight in +12 pts.

- **Side runs match MLB.** The outfielders' speed and reach are right.
- **Straight back is too easy, most near the wall.** Of 181 balls that reach the wall in the air, the sim catches 132 (73%). The distance question cannot explain this: a catch point in front of the landing point makes a going-back ball look harder, not easier.
- **Straight in: the excess is mostly infielders going out.** With balls an infielder caught left out, the outfielders' excess is +4 pts, within the catch-point question (a ball coming in is caught before it lands, a few feet nearer him).

## 3. Who catches short flies, by landing place

Launch 20–60°, no home runs. MLB rate = 2024 outcome at the same landing place (field angle 5° × carry 15 ft × batter hand).

| Carry | Balls | Sim: IF out / OF out / hit | MLB same places: IF / OF / hit |
|---|---|---|---|
| 150–200 ft | 519 | .684 / .160 / .156 | .606 / .096 / .298 |
| 200–250 ft | 1,173 | .103 / .706 / .191 | .099 / .591 / .310 |
| 250–300 ft | 1,900 | .001 / .897 / .103 | .000 / .897 / .103 |
| 300–350 ft | 2,636 | .000 / .918 / .082 | .000 / .913 / .087 |
| 350–420 ft | 1,861 | .000 / .798 / .202 | .000 / .749 / .251 |

Short flies (150–250 ft) fall for hits about half as often as in MLB. Both infielders (150–200 ft) and outfielders (150–250 ft) catch more of them. 250–350 ft matches exactly.

## 4. What does not explain it

- **MLB's spread of start spots.** MLB outfielders' start spot varies by about 10 ft from one plate appearance to the next (park, batter, count, rounding); the sim's does not. Trial: all three outfielders 10 ft deeper, and 10 ft shallower, 600 games each (not merged). The two mixed give short flies .184 hits (main .191) and deep .213 (main .202). The spread changes almost nothing.
- **MLB's spots by batter hand** (positioning note §4): short flies .168 at 200–275 ft (main .136, MLB about .20), deep fewer hits. Part of the short gap, not all.

## 5. Other lead: the sim's flies carry farther

At the same exit speed and launch angle (10 mph × 10° bins, 70–90 mph, 20–40°), sim flies carry 3–11 ft farther than MLB's (median). A ball that carries farther for its speed and angle hangs longer, which gives the fielders more time. This is the ball's spin off the bat (batting) and its flight; not checked further here.

## 6. Conclusion

- The outfielders' running is right for side runs. Two things are too easy: **going straight back near the wall** (73% of balls that reach the wall in the air are caught), and **short flies** (both infielders going out and outfielders coming in catch more than MLB; .17 hits vs .30).
- Neither is from where the outfielders start.
- Next leads: (A) short flies: who goes for them, how the infielder and the outfielder share them, and whether the ball hangs too long; (B) catches at the wall: what the sim's fielder does at the warning track and the wall against Statcast and video.
