# Game speed: 2 times faster with the same output (2026-12-14)

Owner's order, 2026-12-14: "next fix the slow game time". Branch `claude/project-thread-wjke6j`.

## 1. Result

Standard run (300 games at `--seed 0`, then 300 at `--seed 1000`), 4 cloud cores:

| | Before | Changes 1 to 3 | Change 4 also |
| :--- | ---: | ---: | ---: |
| 300 games at `--seed 0` | 224.8 s | 129.2 s | 109.1 s |
| 300 games at `--seed 1000` | 241.5 s (a build ran at the same time) | 128.4 s | 109.6 s |
| One game on one core (from the `--seed 0` set) | 3.0 s | 1.7 s | 1.45 s |
| A 2,430-game season on 4 cloud cores | about 30 min | about 17 min | about 15 min |

The game is 2 times faster (224.8 s to 109.1 s).

**The output did not change.** Checked for each step against the program before the changes:
- the standard run: all lines but the time line are identical (runs 3.41 [3.46]);
- the play-by-play of 16 games (`sim-cli game --seed 1..16 --pbp`): identical, byte for byte.

Changes 1 to 3 are exact: they compute the same numbers with less work. Change 4 is not exact in principle (see section 3); in these 600 + 16 games it moved nothing.

Tests: the full suite passed with changes 1 to 3 (742 passed, 0 failed, 4 ignored). With change 4 also, the tests of the crates that use it (`cargo test -p bb_physics -p bb_agents -p bb_game`) passed: 607 passed, 0 failed, 4 ignored. The league and other crates' tests were not run again with change 4.

The plan's budget is 0.2 s a game (PLAN §13.4; agent-models §12 measured 0.16 s on 2026-10-31). The game is still about 7 times over it. Section 4 says why and what more speed needs.

## 2. Where the time went

Method: `valgrind --tool=callgrind` on one game (seed 3: 289 pitches, 85 live plays), release build.

- 96% of a game was the live play after contact (`live::simulate_live`). All 289 pitches together are 4% of the work now.
- **Half of a game was one job.** Each time a fielder looks at a ball in the air (2,915 looks a game), the sim computes his doubt about where it comes down (`Sim::track_doubt`). It does that with 14 flights of the ball from slightly changed starts. Each flight was a whole path: every bounce and the roll to a stop. The job reads only the first bounce of each.
- Wall checks: a fielder's movement step computed his distance to the walls two times, each with an arctangent and a hypotenuse. A ball's flight and a rolling ball's probe did the same at every step.
- A rolling ball's path looked for the wall and for the grass-dirt edge in two passes over the same points.

## 3. What was changed

1. `ground::believed_path_to_first_bounce`: the same path code, stopped at the first bounce. `track_doubt` uses it. A rolling ball's "first bounce" is where the fielder believes it is now, so that case needs no path.
2. `Field::clearance_at_least`: a lower bound of the wall clearance without the arctangent (the fence is taken at its nearest distance over the angles the point can have; a margin of 1 µm). It is used only where the exact value is needed near a wall: the flight's boundary crossing, the rolling ball's wall probe, the wall rule of a fielder's step. Where the bound answers the question, the exact value answers it the same way; a test checks the bound on a grid of two fields.
3. `ground::roll_from`: one pass of probe points for the wall and the edge. The first exit found decides the same way as before (a later exit never changed the choice).
4. A believed ball that is already beyond a wall (a foul ball over the seats that fielders still look at) flies on at the agent's time step (0.1 s), not at the world's step (0.005 s). A believed ball that crosses a wall in its path already did that (`path_dt`, the `OverFence` branch); only a path that starts beyond the wall used the world's step (`over_the_wall`). The world's own path of the ball is not changed. **This change is not exact**: the place where a fielder believes the ball comes down in the seats can move by millimetres. No output moved in 600 standard-run games and 16 play-by-play games. Astra and Neon: please look at this one.

## 4. Where the time goes now, and what more speed needs

Shares of one game's work after changes 1 to 3 (they overlap; change 4 took about 15% of the time off, mostly from the first two rows):

| Part | Share |
| :--- | ---: |
| Fielders' looks at the ball (`read`: prediction, intercept, doubt) | 38% |
| of that, the doubt flights (`track_doubt`) | 25% |
| Fielders' run-time estimates (`run_gap`) | 15% |
| Runners' reads of a catch (`runner_catch_paths`) | 14% |
| Catch and pickup tests, chase plans, throws, the rest of the live play | about 30% |
| All pitches (selection, flight, batter) | 4% |

One process also builds throw tables one time (about 0.4 s); a league run pays that once.

No other single cost is large. What is left is the model itself: fielders and runners fly the ball again at each look. More speed needs a change that moves results a little. Each needs the owner's OK and a standard run:

| Change | Gain (estimate) | Effect on results |
| :--- | ---: | :--- |
| The doubt from 10 flights, not 14 (one-sided spin differences) | 5% | small change of the doubt |
| No fielder looks at a foul ball that is already over the seats | small now (change 4 took most of it) | fielders stop moving for it sooner (seen in the 3D view) |
| A table in place of the doubt flights | up to 25% | a new approximation; needs its own check |
| The 0.2 s budget | 7 times | most belief flights replaced with tables: a redesign of how agents predict the ball |

Compiler settings were tried also: whole-program optimization (`lto = "fat"`, `codegen-units = 1`) gives the same results and 5% more speed (48 games 22.2 s → 21.1 s), and each build of the program takes about two minutes. It was not taken.

The 0.16 s of 2026-10-31 was measured before the look-by-look reads of fielders and runners were built (November and December). Those reads are where the time is.
