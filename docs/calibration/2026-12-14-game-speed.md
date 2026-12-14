# Game speed: 1.8 times faster with the same results (2026-12-14)

Owner's order, 2026-12-14: "next fix the slow game time". Branch `claude/project-thread-wjke6j`.

## 1. Result

| | Before | After |
| :--- | ---: | ---: |
| 48 games (`sim-cli games --n 48 --seed 7`), 4 cloud cores | 39.4 s | 22.0 s |
| One game on one core (48-game run) | 3.3 s | 1.9 s |
| Work of one game (seed 3, instructions, without the one-time tables) | 26.4 G | 13.8 G |
| A 2,430-game season on 4 cloud cores | about 33 min | about 19 min |

**The results did not change.** The play-by-play of 16 games (`sim-cli game --seed 1..16 --pbp`) and the summary of the 48 games are identical, byte for byte, before and after. The test suite passes.

The plan's budget is 0.2 s a game (PLAN §13.4; agent-models §12 measured 0.16 s on 2026-10-31). The game is still about 9 times over it. Section 4 says why and what more speed needs.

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

## 4. Where the time goes now, and what more speed needs

Shares of one game's work after the change (they overlap):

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
| A fielder's believed flight of a ball that is over the seats: the agent step (0.1 s), not the world step (0.005 s) | 10% | millimetres in where he thinks it lands in the seats |
| The doubt from 10 flights, not 14 (one-sided spin differences) | 5% | small change of the doubt |
| No fielder looks at a foul ball that is already over the seats | up to 10% | fielders stop moving for it sooner (seen in the 3D view) |
| A table in place of the doubt flights | up to 25% | a new approximation; needs its own check |
| The 0.2 s budget | 9 times | most belief flights replaced with tables: a redesign of how agents predict the ball |

The 0.16 s of 2026-10-31 was measured before the look-by-look reads of fielders and runners were built (November and December). Those reads are where the time is.
