# Too few doubles: where the gap is, and outfielders going back (2026-12-13)

Thread "Fix too few doubles", branch `claude/project-thread-yzl7tf`, from main `477243f`.

## 1. Data

- **MLB:** Savant 2024 balls in play, eight 6-day windows (Apr 1, Apr 22, May 13, Jun 3, Jun 24, Jul 22, Aug 12, Sep 2; 37,923 balls, 1,488 team-games), fetched as in `analysis/statcast/fly_hits.py`.
- **MLB parks:** Savant's park-factors "dimensions" page for 2024 (`leaderboard/statcast-park-factors?type=dimensions&year=2024`, the page's own `var data`): fence distance and height at each line, gap and centre field.
- **Sim:** `examples/bip_double_probe 600 0` (600 games, 1,200 team-games; average fielders), `examples/catch_grid` seeds 0–399 (now also writes the catch height and the distance from the fence).

## 2. Where the doubles are missing

Per team-game, this sample:

| | BIP | 1B | 2B | 3B | HR |
|---|---|---|---|---|---|
| MLB 2024 | 25.5 | 5.25 | 1.62 | 0.147 | 1.08 |
| sim main | 24.8 | 4.88 | 1.36 | 0.015 | 0.86 |

(The standard run's 1.21 is the other seed set and setup; the shares below do not depend on it.)

Doubles per ball in play by launch type (`/tmp` script, kept in this note's numbers):

| type | MLB share | sim share | MLB 2B rate | sim 2B rate |
|---|---|---|---|---|
| GB (<10°) | .439 | .547 | .026 | .021 |
| LD (10–25°) | .220 | .185 | .193 | .208 |
| FB (25–50°) | .238 | .206 | .039 | .025 |
| PU (>50°) | .103 | .062 | .003 | .002 |

All: MLB .0636, sim .0550. Sim rates on MLB's mix: .0611. **About 70% of the gap is the batted-ball mix** (too many grounders, too few liners and flies: batting; on hold in thread "Fix too many grounders and pull gap"). By type and direction (`analysis/statcast/doubles_by_direction.py`) the sim's grounders and liners become doubles at MLB's rate in every band. **The rest is fly balls**: the sim's flies make doubles 35% less often.

Flies by carry (no home runs, 20–50°):

| carry m | MLB out | sim out | MLB 2B | sim 2B | MLB 3B | sim 3B |
|---|---|---|---|---|---|---|
| 90–100 | .929 | .914 | .056 | .061 | .005 | .001 |
| 100–110 | .875 | .912 | .099 | .072 | .012 | .000 |
| 110–120 | .760 | .840 | .200 | .146 | .028 | .000 |
| 120–130 | .533 | .866 | .357 | .127 | .100 | .000 |

The deep flies are caught too often.

## 3. Balls at the wall

Statcast's "wall ball" (MLB.com 2018, "Catch Probability updated to account for walls"): projected to land within 8 ft of the outfield wall, no more than 8 ft up it. `analysis/statcast/wall_ball_catches.py` (MLB: only wall parts no higher than 10 ft; sim: 8-ft wall):

| | wall balls (not HR) | caught | 2B | 3B |
|---|---|---|---|---|
| MLB 2024 | 606 | .599 | .337 | .030 |
| sim main | 836 | .738 | .217 | .000 |

The catch grid agrees (`examples/catch_grid`, 400 games): sim wall balls caught .749 against MLB's all-ball rate at the same time and distance .673, and MLB's wall balls are harder than its all-ball rate (Statcast's wall adjustment; Kiermaier's catch went from 49% to 6% with it). 17% of the sim's wall catches are leaps above 2.4 m (`WALL_CATCH_MAX_Z` 3.0 m, [E]).

By direction (`analysis/statcast/catch_by_direction.py`, MLB expectation with Statcast's going-back 1 ft/s):

| direction | balls | sim caught | MLB expect | diff |
|---|---|---|---|---|
| in (0–30°) | 928 | .797 | .651 | +.147 |
| in-side | 1,520 | .657 | .655 | +.002 |
| back-side | 2,128 | .775 | .756 | +.019 |
| straight back (150–180°) | 931 | .955 | .856 | +.099 |
| straight back, carry 350 ft+ | 574 | .939 | .809 | +.130 |

Side runs match MLB; straight back is too easy, as on 2026-12-07 (outfield in-and-back note).

## 4. Built: outfielders lose 1 ft/s going straight back

Source: Tango, MLB.com 2017, "Catch Probability updated to include direction": in 5° sectors around each fielder only going back (±30° about straight back) differs from the expectation by distance and time, and its rates match the others with the fielder one foot per second slower ("players going back were one foot per second slower than they were going elsewhere, which makes sense, given that it's difficult to run full speed while turning").

Sim: the sim's outfielders ran back at full speed. Now `FielderAttrs::back_slow` (0.3048 m/s for outfielders, `BACK_SLOW_OF_MPS`; 0 for infielders, not measured) comes off his top speed when he runs within 30° of straight away from home, none past 45°, linear in the cosine between (`live::back_loss`). The movement step (`step_toward`) and the run plan (`closed_gap`) use it, so he plans with the legs he has. Spec agent-models §5.3 "Going back".

Result, same 600 games: doubles 1.363 → 1.390 a team-game, triples 0.015 → 0.016, wall balls caught .738 → .728. Catch grid, 400 games: straight back +.099 → +.094, past 350 ft +.130 → +.123. **Small**: the sim's man going straight back mostly gets there with time to spare (at 40–80 ft straight back the sim catches 95–99%, MLB 81–94%), so top speed rarely limits him. The measured slowness is real and is kept; it is not the main cause.

## 5. Open

- **The rest of the going-back excess (about 9 points), with the wall.** Not top speed. Candidates, none sourced yet: the read of a ball hit over his head (depth only, no sideways cue), the turn (drop step, turning the wrong way), finding the wall. Straight back at 60–80 ft: sim .954, MLB .809, and the excess is the same on wall and non-wall balls.
- **Coming in (+15 points)** is mostly infielders going out on short flies (2026-12-07 note).
- **Triples are almost gone**: 0.015 a team-game against MLB 0.147 (MLB triples: 58% fielded by the RF, carry median 317 ft, EV median 100 mph, LA 19°). This is about as large as the fielding part of the doubles gap. Not traced.
- The mix (70% of the gap) waits on the batting decision.
