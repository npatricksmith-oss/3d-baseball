# Review: the outfielder's believed launch (line drives hit at him)

Reviewer: Opus 5.5, high effort, a separate cloud thread that wrote none of this change. Brief: `REVIEW-believed-launch.md`. Branch `claude/project-thread-0bkmmh`, commits `3c1736b..c07f7bd`. Nothing in the branch was edited; the probes below were run in scratch worktrees and thrown away.

## Verdict

The change is sound and does what the note says. The launch solve is correct on every launch below 55° that a fielder will see on a liner or a fly, the sim stays bit-identical run to run, and games are no slower. The gain on balls hit at an outfielder repeats on new seeds, but it is smaller than in the note. The side effect on the runner from first (0–1 out) did not repeat: it is noise, not runners' reads. One latent fault (P2-1) is in the map itself: it loses the direction of the ball's level travel, so on high pop-ups the solve can accept a launch that is 20–25° wrong. Today the harm is almost nil, because the spin tables are flat above 55°. No P1.

## Findings

### P2-1. The launch map holds level speed without its sign; on high pop-ups the solve accepts a ball that moves the other way

`LaunchTable::build` keeps `hypot(v.x, v.y)`. A high pop-up's backspin turns its level travel back toward the plate. So a 59° launch at 113 mph, 2.5 s out, and an 83.7° launch at 120 mph have the same level speed in opposite directions (+6.47 and −6.45 m/s) and the same vertical speed (9.08 and 9.09 m/s). I flew both with his own physics to check this; it is not an interpolation artefact. `solve` then accepts the wrong launch through the tolerance, not through the 0.01 m/s fallback.

Sweep (launch −30° to 88° by 3.3°, 25–130 mph by 6.3 mph, read every 0.2 s while the ball is up, 9,569 reads): 808 reads gave a launch more than 1° or an exit speed more than 2 mph wrong. All of them were at 59° or higher, mostly 95 mph and up, 1.8–4 s after contact. The worst was 28.7° wrong. The same balls also go in and out of the fallback from one look to the next (for example 70°/80 mph: table, table, fallback, wrong 85°, wrong 85°, fallback, table).

Effect today: very small. Above 55° the spin tables do not change with launch angle, so the believed spin changes by under 2.5% and the decay by under 0.3%. The believed landing moved under 0.02 m in every case I checked. But the spec says the launch is "the one his own physics flies from", and here it is not. Any later change to the spin tables above 55° would make this a real read error on pop-ups.

Fix: store the signed level velocity along the launch direction (`st.v.y` in the build, where the launch is along +Y). Solve against the read's level velocity measured along the direction from the plate to the ball, or along the spin axis the observer already uses. A test for one high pop-up whose level travel turns back would cover it.

### P3-1. Not from this change: a pop-up whose level travel turns back gets its believed spin flipped

`believed_flight` takes the spin axis from the direction of the ball's level velocity now. When an 80° pop-up's level travel turns back toward the plate, the believed backspin turns into topspin. With no read error, 2.0–3.5 s after contact, the believed landing is 7.2–7.8 m short (an 80°/75 mph pop-up landing 5.5 m from the plate). The old and new code give the same miss to 0.01 m, so this change did not cause it and does not fix it. The tracking read's learned extra acceleration may hide it in games; I did not check that. It should go in TASKS.md as its own item.

### P3-2. The spec's "same physics forward" is not quite true for the unseen spin

The map flies each launch with the unseen spin held at its contact value for the whole flight. A read at time s then flies forward with the unseen spin times the decay since contact (`typical(la, ev, decay)`). These are two slightly different models of the same ball. Against the map's own physics, the forward read lands +0.01 to +0.08 m long 0.5–2 s out. This is small and in the safe direction, but agent-models §5.1 should say it, or the map should decay the unseen spin as it decays the backspin.

### P3-3. The tracked-doubt test floor was raised to fit the new value

The test's floor went from 3.0 cm to 4.5 cm because the across-sight value moved from 2.9 to 3.0 cm, so the old floor had only 1 mm of margin. The new comment gives the reason (the shift is zero by symmetry). That is acceptable. I record it only because a floor raised to pass is a pattern to watch.

### P3-4. Tests

- `a_liner_read_in_mid_flight_is_given_its_launch_angle` is the strong test. The world flies the ball with side spin that the observer cannot see, the test checks the believed launch within 3°, and it rebuilds the old belief to show that it failed. This is independent of the implementation.
- `the_believed_launch_is_the_one_his_own_physics_flies_from` flies with the same model as the map (unseen spin held, typical spin). So it checks the interpolation and the Newton solve, not the model. That is a fair numerical test, but its cases stop at 61°/77 mph and miss the region of P2-1. Add one launch of 60° or more at 100 mph or more, read 2.5–3.5 s out.
- `the_back_flight_fallback_agrees_with_the_launch_map` compares two methods of finding the same launch (within 1°). That is acceptable.

## Answers to the brief's questions

1. **Map and solve.** Indexing (`(i·NEV + j)·NT + k`), `cell` (clamps to the last cell, fraction 1 at the top edge) and the trilinear `at` are correct. At a clamped edge the finite-difference Jacobian becomes zero and `det < 1e-12` returns None, so a ball off the grid goes to the fallback and is not accepted at the edge. In my sweep, every fallback inside the grid was at 25 or 126 mph (off the grid) or a high pop-up. Balls hit downward: −30° to −10° launches solve within 0.5° while the ball is up. A brute search of the interpolated map found other launches with the same velocity only for downward launches 3–5 s out, when the ball is already below ground. The 10 s limit is enforced. The decay by the trapezoid rule on speed matches `spin_rate` for still air (believed and true spin agree to the rpm on the pop-ups I checked), and it means the same thing as the old `w0/launch.w`. Sensitivity to read error is mild: a 0.5 m/s velocity error moves the believed launch by 0.4–1.9°.
2. **Other readers.** Every game builds its air with `FlightEnv::default_env()` (game.rs, pa.rs, cage.rs), with no wind and no change of density, and `reference_env()` is the same air. So the map is used in every game and the fallback only in labs. `run_to`, the bounce update, `public_path`, `fly_estimate` and the plate cue all change through the believed spin only. At the plate cue's first look (0.2–0.5 s) the old and new launch differ by under 0.5°. Runners' reads: see 5.
3. **The headline claim, on new seeds** (2000–2299, 300 games, before `3c1736b` and after `c07f7bd`; liners and flies 15–35°, 85–105 mph):

   | Lands near the nearest outfielder's spot | Before | After |
   |---|---:|---:|
   | Level with him, within 6 m to his side | 80% (n 45) | 87% (n 46) |
   | … 95–105 mph only | 58% (19) | 75% (20) |
   | Level, 6–15 m to his side | 62% (79) | 76% (75) |
   | … 95–105 mph only | 42% (40) | 65% (37) |
   | Behind him, within 6 m | 92% (144) | 93% (140) |
   | Doubles per ball in play | 6.2% | 5.9% |

   The gain is real and almost all of it is on hard-hit balls (95–105 mph). On these seeds the "before" was already 80%, not 71%. With about 45 balls in a cell, one standard error is about 6 points, so the note's 71% → 91% is probably somewhat high. The remaining gap on hard-hit balls (75% against MLB's 99%) is the next thing to look at. On the Statcast comparison: MLB players are positioned by batter, and the note uses fixed spots. That spreads MLB's balls further from the real fielder than the table shows, so it can only lower MLB's figure. The 99% is therefore a floor for "balls hit at him", and the comparison's direction is safe.
4. **Determinism and speed.** The same 24 games run twice gave identical output. They also gave the same rows as the first 24 games of the 300-game run. The map uses only `m::exp`, RK4 and multiplications. `to_radians`/`to_degrees` are plain multiplications. There is no new randomness and the draw order is unchanged. 300 games took 217 s before and 187 s after (4 threads), so there is no slowdown.
5. **Runner from first scores on a double, 0–1 out.** Seeds 2000–2299: 16% (n 110) before, 18% (111) after, the opposite direction to the note's 21% → 15–18%. I also ran a trial build in which only runners read with the old belief (one back-flight) and fielders used the new one: 17% (107). So runners' reads of liners do not cause it. Across all 900 games the change is about −2 points with a standard error of about 3. It is noise. The 0–1 out gap to MLB (29–32%) was there before this change.
6. **Tests:** see P3-4.

## Verification

- `cargo test -p bb_game --lib` on `c07f7bd` after a touch: 336 passed, 0 failed, 4 ignored (374 s). I did not run the full workspace; the change is only in `bb_game`.
- The three new tests pass. Throwaway probes in a scratch copy, not committed: a sweep of the solve against forward flight (9,569 reads); a brute search of the map for second solutions; landing miss and sensitivity by launch; old versus new belief on pop-ups; a direct flight of the two pop-up launches that the solve confused.
- `bip_double_probe` and `double_mix` (copied into a `3c1736b` worktree for the "before" runs), 300 games, seeds 2000–2299, before and after. `double_mix` was also run on a trial build in which runners use the old belief.
- No Statcast data was downloaded. The MLB figures are the note's.

## Resolution

- **P2-1 fixed** (next commit after `c07f7bd`): the map keeps the level velocity along the launch's direction, signed; the read's level speed is matched as along its own level direction (as the spin's axis is taken), so a launch whose level travel has turned back is not matched. Spec agent-models §5.1 says so. Test: `the_believed_launch_is_the_one_his_own_physics_flies_from` gains 59°/113 mph and 64°/104 mph; with the unsigned map it fails (59°/113 mph at 3 s came back at 82.5°).
- **P3-1 deferred** to TASKS (older than this change): the pop-up spin flip.
- **P3-2 documented** in agent-models §5.1 (the unseen spin held along the map, decayed in the read; 0.01–0.08 m long). Not changed: the spin tables were fitted with it held.
- **P3-3 accepted** as the reviewer says; the reason is in the test's comment.
- **P3-4:** the high-launch cases above added.
- Headline figures: the note now gives the reviewer's new-seed figures (80% → 87%; hard-hit 58% → 75%) beside the first ones, and calls the 0–1 out runner change noise.
- No re-review: the fix is small and covered by the test above.
