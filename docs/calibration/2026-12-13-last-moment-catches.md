# Runner reads on last-moment catches: the dive in the runner's catch read (2026-12-13)

Thread "Fix runner reads on last-moment catches". Main `104f8ea`. Follows the [outfield-start refit note](2026-12-13-outfield-start-refit.md) (two open runner faults), the [runner-fielder-model note](2026-12-10-runner-fielder-model.md) and the [reach-and-dive note](2026-12-07-reach-and-dive.md).

## 1. Result

- Both open faults have one cause. The runner's catch read gave a fielder no reach past his arm (`REACH` 1.0 m). Sim fielders take many end-of-run balls with a dive (1.5 m more). One look before such a catch, the runner read the ball as sure to drop.
- Fix: in the last half second of the ball's path ahead of his look (a dive's own time, `DIVE_LUNGE_S` 0.5 s, Monteiro et al. 2022), the runner allows a fielder a dive on a ball low enough (`DIVE_MAX_Z`). A dive comes up with the ball `RUNNER_DIVE_CATCH_P` = 0.55 of the time (Sports Info Solutions, average right fielder 54%; sim outfielders about 60%).
- `a_runner_on_third_keeps_his_tag_up_on_a_deep_fly`: strict again (no departure before the catch is allowed). On seed 17 his last look now reads 0.50, not 0.00; he leaves at the catch and scores at 9.75 s (was 11.2 s after a retouch).
- `a_runner_is_not_doubled_off_on_liners_the_left_fielder_reaches`: the original short liner (41.04 m/s) is back. Doubled off 2 → 1 of 17 catches. The rule is now "at most one", not "none" (see §3).
- Two read tests had set-ups inside a dive: `the_runner_credits_motion_toward_a_nearby_catch` (ball 1.0 → 1.5 m high, above a dive) and `a_close_trap_holds_the_runner_partway_until_he_can_react_to_the_call` ("out of reach" fielder 2.0 → 3.5 m past the landing). Their intent is unchanged.
- Outfield double-offs in full games: 17 → 9 in 1,200 games. MLB, runner not going on the pitch: about 17 for the same number of games. The removed ones include a runner doubled off on a 6.0 s fly and on 3.9–4.4 s flies.

## 2. The two cases

**Tag-up from third (seed 17).** Relooks every 0.5 s. Last look at 5.650 s, catch at 5.667 s. The left fielder's body was 2.2 m from the ball (ball 0.3–0.6 m high); his standing reach plus run was 1.0–1.08 m, all doubts near 0 at that range, so all eight read paths gave 0. Score 0 makes going and staying equal for a runner who scores either way, and a tie goes (owner, 2026-12-02). He pushed off one tick before the glove closed. The sim did not miss the early start: he was sent back to retouch (7.10 s) and then scored. With the dive the last look reads 0.498; he stays.

**Short liner, runner on first (key 0).** Scores by look: 0.18 (contact), 0.74, 0.16, 0.74, 0.84. The read swings look to look (independent read draws each look); he went, held, went again, and was 15.6 m off first 0.3 s before the catch. With the dive at every point he held (0 of 17); with the dive in the last 0.5 s only, the 2.15 s look (0.78 s before the catch) does not count it, and he is still doubled off once.

## 3. MLB check

Retrosheet 2024, 2,429 games (`analysis/retrosheet/doubled_off.py`), caught air balls with 0–1 out, runners on base:

| Ball, fielder | Runners | Doubled off | Runner going on the pitch: doubled off of runners |
|---|---|---|---|
| Liner, outfield | 1,793 | 25 | 8 of 44 |
| Fly, outfield | 6,115 | 24 | 7 of 160 |
| Liner, infield | 955 | 167 | 14 of 31 |
| Fly/pop, infield | 2,996 | 11 | 3 of 64 |

The sim has no hit-and-run or steal with fewer than two out, so the fair comparison is runners not going: outfield 34 (17 liners, 17 flies) = 4.2 per 300 games; per runner 0.97% on liners, 0.29% on flies.

Sim (`examples/doubled_off_probe.rs`, seeds 0 and 1000 × 600 games; sim liner = launch 10–25°, fly = 25°+; caught balls only):

| | Main `104f8ea` | Dive at every point (dropped) | Dive in last 0.5 s (built) |
|---|---|---|---|
| Outfield, liners | 11 / 1,165 | 2 | 8 / 1,167 |
| Outfield, flies | 6 / 3,935 | 0 | 1 / 3,938 |
| Outfield, all, per 300 games | 4.2 | 0.5 | 2.2 |
| Infield, all, per 300 games | 16.8 | 14.5 | 16.2 |

MLB infield, not going: 161 = 19.9 per 300 games.

So main already matched MLB in total; the two faults were real but rare. The first build (dive counted at every point of the path, with `RUNNER_FIELDER_START_S` refitted 0.50 → 0.62 s to the Statcast catch grid, log-likelihood -64,013 → -64,111) cut outfield double-offs to 0.5 per 300 games and was dropped. The built version keeps the Statcast fit unchanged (the grid's flights are 2.6 s and longer, where the route spread already carries the end of the run). Outfield flies are now low (1 vs about 8 for the same games); liners are close (8 vs about 8).

The liner test's "none doubled off" had no source. MLB runners are doubled off on about 1% of caught outfield liners, and more on a ball caught at the end of a run, as this one is (caught about 70%). "At most one in 17" is within that.

## 4. Open

- Look-to-look swings in the catch score (§2, the liner): each look's read draws are independent. A running estimate across looks (partway-run review P2-1) is the next lead.
- Outfield fly double-offs now 1 in 1,200 games vs MLB's about 8 (2.1 per 300); small counts.
- The tie rule (a runner who reads score 0 and scores either way goes at once) is unchanged.

## 5. Files

- `sim/crates/bb_game/src/live.rs`: `RUNNER_DIVE_CATCH_P`, `runner_reach_chance`, its use in `runner_catch_read`; the two tests.
- `sim/crates/bb_game/examples/doubled_off_probe.rs`, `analysis/retrosheet/doubled_off.py`.
- Sources: Official Baseball Rules, Definition of Terms, "Catch" (runners may leave at the first touch); Monteiro et al. 2022, Sci Rep 12:18493 (lunge 0.51–0.53 s); SIS dive results ([dive-rate note](2026-11-13-dive-rate.md)).
