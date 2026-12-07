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
