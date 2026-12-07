# The runner from first on doubles: what is left after the drop read (2026-12-07)

Branch `claude/project-thread-gnvdcd`, from main `c9f6220` (the drop read merged, [part 2](2026-12-07-first-home-on-double.md)). Task (coordinator, from part 2 §6): on liners to the gaps the runner from first still holds at his first look. Diagnostic only; no game change.

## 1. MLB 2024 by batted-ball type (Statcast)

Statcast search CSV, every 2024 regular-season double, runner on first only (second and third empty), scored when the play text has "<runner> scores" (names from the stats API; 4 of 1,503 unmatched). Script [`analysis/statcast/first_home_double_by_type.py`](../../analysis/statcast/first_home_double_by_type.py). Sim: `double_mix`, 1,800 games (game seeds 0–299, 1000–1299, 2000–2299, 3000–3299, 4000–4299, 5000–5299), main `c9f6220`, same filter.

| Outs | Launch | MLB n | MLB scored | Sim n | Sim scored |
|---|---|---:|---:|---:|---:|
| 0–1 | ground (<10°) | 191 | 28.8% | 121 | 41.3% ± 4.5 |
| 0–1 | liner (10–25°) | 624 | 30.9% | 533 | 25.0% ± 1.9 |
| 0–1 | fly (25°+) | 146 | 24.7% | 81 | 6.2% ± 2.7 |
| 0–1 | all | 961 | 29.6% | 735 | 25.6% ± 1.6 |
| 2 | ground | 95 | 41.1% | 67 | 62.7% ± 5.9 |
| 2 | liner | 361 | 47.1% | 306 | 58.5% ± 2.8 |
| 2 | fly | 82 | 53.7% | 68 | 60.3% ± 5.9 |
| 2 | all | 538 | 47.0% | 441 | 59.4% ± 2.3 |

(Retrosheet 2024 over all base states, part 1: 28.6 / 32.0 / 52.3% by outs.)

**Two faults, in opposite directions:**
1. **With two out, when the runner goes on contact, he scores too often**: 59% against 47%, on every type. Ground-ball doubles with none or one out (no hold: the ball is on the ground at once) are high too, 41% against 29%. So the race home itself is too easy for a runner who starts at contact, by about 12 points.
2. **A hold costs the sim's runner twice what it costs MLB's.** On liners, holding (0–1 out) against going at contact (2 out): MLB 47 → 31% (16 points), sim 58 → 25% (33 points). On flies: MLB 54 → 25%, sim 60 → 6%.

The two partly cancel in the overall 0–1 out rate (26% against 30%). Fixing the hold alone would put the runner who held above MLB once the race is right; the race should be found first.

## 2. The held runner's read (sim)

New opt-in trace (`runner_trace::FlyLook`, recorded at every catch look with the score the same look gives with no read error drawn) and probe `examples/hold_look_probe` (600 games, 0–1 out, runner from first):
- Liner doubles he held on (first look 0.2–0.8; n 186): first-look score median 0.53, the same with no read error. He reads the drop (0.2 or less) at a median 1.25 s after contact; the ball comes down at 3.3 s. The doubt, not the read error, keeps him holding: the read error moves the score little.
- Calibration of the score against whether the ball was caught (all looks at balls in the air): relooks scoring 0.1–0.2 were caught 20%, 0.2–0.3 27%, 0.3–0.4 39%, 0.4–0.5 66%, 0.5–0.6 86%. In the holding range the score is about right; it is too flat (under-confident) above 0.4. Not a clear bias where he decides to go.

## 3. Open (owner's choice)

- The race home on doubles with a runner going on contact: the ball's retrieval at the wall, the relay and the throw home, against a sourced time (none found yet: Statcast has no relay or first-to-home times).
- The hold on flies (6% against 25%) and liners: how far and how fast he goes while holding, and the 0.5 s look interval (`RUNNER_FLY_LOOK_S`, unsourced).

## 4. The race home (owner Q121 A): it is the mix of balls, not the race

`examples/double_race_probe` (1,200 games, doubles with only a runner on first): the sim's doubles are fielded a median 115 m from home, 5.6 s after contact; the outfielder lets go 1.0 s later, the relay man has it at 8.7 s, and the runner from first scoring is home at 10.5 s.

MLB 2024 by where the double was fielded (Statcast hit coordinates, distance = 2.5 ft per unit from home; the sim uses its first secure):

| Fielded | 0–1 out MLB share, scored | Sim share, scored | 2 out MLB share, scored | Sim share, scored |
|---|---|---|---|---|
| under 80 m | 20%, 18% | 2%, 0% | 19%, 32% | 3%, 14% |
| 80–95 m | 23%, 27% | 4%, 0% | 26%, 36% | 6%, 33% |
| 95–105 m | 20%, 31% | 21%, 9% | 23%, 44% | 19%, 10% |
| 105–115 m | 21%, 38% | 22%, 22% | 20%, 62% | 18%, 62% |
| 115 m+ | 15%, 35% | 50%, 37% | 12%, 76% | 54%, 86% |

- **Half of the sim's doubles are balls fielded at the wall, 115 m or more (MLB 12–15%), and almost none are fielded short of 95 m (MLB 43–45%).** At the same depth, a two-out runner scores about as often as MLB's (105–115 m: 62% both). So the high two-out rate is the mix: the sim's doubles are the easy ones to score on.
- **Short doubles are missing.** Bases empty, share of singles plus doubles that are doubles, by where fielded: MLB (May and July 2024) 13% at 60–80 m and 16% at 80–95 m; sim 2% and 4%. And at 115 m+ the sim fields 11% of its singles plus doubles, MLB 4%.
- **The batter-runner is thrown out more, not less.** Batter out stretching a hit, per team-game: MLB (May and July 2024, play text) 0.058 (0.048 at second after a single, 0.010 at third after a double); sim 0.090 (`runner_rates`, seed 0). So on balls in front of the outfielders the ball reaches second too soon for him: he is not too timid.
- **The outfielder still gets to those balls early.** Sim contact to secure on singles fielded 60–95 m, within 30° of center: 3.0–3.1 s (ground balls and liners alike). MLB video, straight-in singles to center and right: 3.54 s median (14 plays, [OF throw video note](2026-12-02-of-throw-video.md) §1). The gap of about 0.45 s is the same one Q88 found (0.6 s before the ground bounce was fitted).

**Reading.** The runner from first's race home is not too easy. The sim makes the wrong doubles: too many balls reach the wall, and balls in front of the outfielders are reached about 0.45 s too soon, so batters seldom stretch them into doubles (and are thrown out when they try). Both are on the ball's and the outfielder's side (batting spray and depth, the outfielders' range and pickup), not the runners'.
