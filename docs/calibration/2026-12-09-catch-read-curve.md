# Runner's catch read: the curve he cannot see (2026-12-09)

Thread "Fix runner's catch guess on fly balls", branch `claude/project-thread-c5rcl8` from main `3000c16`. Follows [partway run](2026-12-09-partway-run.md) (review Q5: the first-look catch score is not calibrated).

## 1. What the sim did

A runner grades each look at a ball in the air with a catch score (agent-models §6.3): the mean, over eight read-error paths, of the best chance along the path that a fielder's glove gets to the ball. Each chance is a margin (how far inside a typical fielder's run the point is) over three doubts in quadrature: the glove, the fielder's speed, and the curve from the spin he cannot see. The curve doubt was the outfielders' own prior, ½·`CURVE_PRIOR`·t² with `CURVE_PRIOR` = 3 m/s² per axis: 6, 14, 23 and 45 m at 2, 3, 4 and 5.5 s.

Probe `score_probe` (not committed; runner on first, 0–1 out, launch 10° or more, average fielders), main `3000c16`, 300 games from seed 1000, first look:

| Read | Line drives caught | Fly balls caught | Pop-ups caught |
|---|---:|---:|---:|
| 0.50–0.65 | 46% | 64% | 54% |
| 0.65–0.80 | 58% | 89% | 98% |
| 0.80 or more | 54% (41) | 100% (10) | 100% (4) |

He almost never read a ball as a sure catch at first look (59 of 3,253 looks), and a held runner kept doubting balls that were caught 9 times in 10.

## 2. The cause, with its source

The source is the sim's own Tier-A flight physics, as for `PLATE_SPIN_M` (`examples/plate_cue`): a runner who flies a ball with typical spin should doubt it by as much as real balls stray from that. The probe took the true ball state at each look, flew it on with his spin model and no read error (`ContactLook::project` from the true motion), and compared that landing spot with where the ball came down. 300 games, seed 0, root mean square, m:

| Flight left | First look: along | across | Axis seen: along | across | Old doubt ½·a·t² |
|---:|---:|---:|---:|---:|---:|
| 1 s | 4.2 | 1.8 | 0.5 | 0.6 | 1.5 |
| 2 s | 5.6 | 6.2 | 1.1 | 1.9 | 6.0 |
| 3 s | 5.3 | 9.8 | 1.4 | 3.4 | 13.5 |
| 4 s | 3.8 | 13.0 | 1.3 | 4.6 | 24.0 |
| 5 s | 2.5 | 12.0 | 1.3 | 5.6 | 37.5 |
| 6 s | 1.8 | 11.6 | 1.1 | 6.6 | 54.0 |

"Along" is along the ball's line from home, "across" is across it. The old doubt was 2–5 times the real spread over a fly's last seconds, and more after he has seen the spin axis. The real spread is not round: slice and hook he cannot see (across) are far larger than carry errors (along), most of all on long flies.

Also found, not changed: at first look his typical-spin projection carries line drives 2.6–2.9 m too far on average (along, 1–3 s flights). The typical spin comes from `believed_flight`, which fielders share; it is a lead for its own task.

## 3. The change

`RUNNER_CURVE_FIRST_M` and `RUNNER_CURVE_SEEN_M` (live.rs, [E], fitted above) replace ½·`CURVE_PRIOR`·t² in `runner_catch_read`. He looks up the spread at landing by the flight time left to the projection's first touch, before or after he has seen the axis. At a point on the way it grows as the square of the time to it (a steady push). He weighs it in the direction that counts: from the fielder to the point for the reach margin, and across the wall for the wall margin. The fielders' `CURVE_PRIOR` is unchanged. Spec: agent-models §6.3.

## 4. Result

Calibration on held-out games (300 games from seed 1000), Brier score (lower is better; always guessing the base rate 0.23–0.25):

| | First look | Later looks |
|---|---:|---:|
| Main | 0.132 | 0.051 |
| Branch | 0.116 | 0.031 |

At first look he now reads 1,086 of 3,211 balls as 0.8 or more (84% caught) and 1,251 as 0.2 or less (1% caught, as before). The middle band shrinks from 2,225 balls (49% caught) to 874 (24% caught).

*Corrected after the review (2026-12-10, P2-1):* the first version of this line said he is now too sure on fly balls (read 0.65–0.80, caught 45%). That count took home runs and fouls into the stands as "not caught". With only the balls that stay in the field, fly balls read 0.65–0.80 are caught 82%, 0.80–0.95 90%, 0.95+ 96%; pop-ups 95–99%. In the field, first-look Brier main 0.150 → 0.105. The gap was liners (read 0.80+ caught 64%); see §6.

Runner rates (`examples/runner_rates`, 600 games, seed 0, main → branch):

| | Main | Branch | MLB |
|---|---:|---:|---:|
| 1st to home on a double, 0 / 1 / 2 out | 18 / 24 / 44% | 21 / 30 / 42% | 29 / 32 / 52% |
| Put out going home from first on a double | 3.2% | 3.7% | 2.5% |
| 1st to 3rd on a single | 23.3% | 23.4% | 31.7% |
| Tag from third, 0 / 1 out | 84 / 81% | 84 / 80% | 75–80% |
| Outs after a catch, per team-game | 0.037 | 0.041 | |

1,800 games (seeds 0–1799): runner from first scores on a double 30.4 → 32.0% (out 2.9 → 2.9%), by outs 16.7 / 21.2 / 44.7 → 19.7 / 24.4 / 44.0%; tag from third 0 / 1 out 76.0 / 79.0 → 76.7 / 78.2%; outs after a catch 0.030 → 0.034 per team-game.

Standard run: runs 3.37 [3.48] → 3.44 [3.46].

## 5. Tests

- `LATE_READ_RAIL_FLOOR` 0.4 → 0.25. Three balls at the railing (two foul flies at the seats, the 77° pop-up turned 10°; spins far from typical) read 0.26–0.28 for a second or two in mid-flight. He holds partway on them; he never reads them as dropping (cut-off 0.2).
- `tests/partway_hold.rs`: the pinned play (seed 0 play 69) now gives back 1.89 m once (bar 1.5): one real change of read larger than `HOLD_BAND_M`. Over games he rocks less than on main (300 games, held runners giving back over 1.5 m: main 7%, branch 6%, branch without the band 11%). The test now counts over 40 games: under 9.5% (6.8% with the band, 12% without).

## 6. Review fixes (2026-12-10)

Opus review: [file](../reviews/2026-12-09-opus-catch-read-curve-review.md). No P1.

- **P2-3, balls that leave the field.** The first fit dropped every look at a ball that did not come down in the field (about half the flies and pop-ups). The probe now also keeps: a ball that left the field, measured where it really was when his projection came down; a projection that left the field, measured where it was when the ball really came down. Refit, 300 games seed 0 (2,218 first looks, 12,566 later): first look along / across 4.0 / 2.2, 5.8 / 6.4, 6.2 / 10.4, 5.4 / 13.1, 3.9 / 13.2, 3.1 / 13.7 m at 1–6 s; axis seen 0.5 / 0.7, 1.1 / 1.9, 1.4 / 3.5, 1.4 / 4.7, 1.5 / 5.8, 1.1 / 7.4 m. Carry doubt over long flights rises most (2.5 → 3.9 m at 5 s).
- **P2-2 (a), liners.** The side part of the curve doubt (across the line from the fielder to the point) was not counted: a liner's side curve can carry it away from a fielder on its line. `reach_chance` now takes the chance that the ball is inside the fielder's reach over both directions (three-point quadrature over the side error). Leads (b) the runner's model of the fielder (stretch, dive, turn back; also P2-4, three new doubled-off runners from first on flies in 1,200 games) and (c) the liner carry bias stay open.
- **P3-2.** The rocking test also counts runners who move back twice or more: 1.0% with `HOLD_BAND_M`, 4.5% without (40 games); bar 2.5%.
- **P3-3.** The railing reads did not rise with the refit (least 0.26, 0.27, 0.28: two foul flies at the seats and the turned 77° pop-up, all spins far from typical). The floor stays 0.25.
- **P3-1** (one table for all ball types; pop-ups get about twice their side doubt) deferred: pop-ups are near-sure catches either way.

Calibration on held-out games (300 games seed 1000), balls in the field only, Brier:

| | First look: liners | fly balls | pop-ups | all | Later looks: all |
|---|---:|---:|---:|---:|---:|
| Main | 0.162 | 0.154 | 0.116 | 0.150 | 0.073 |
| First build | 0.173 | 0.079 | 0.024 | 0.106 | 0.040 |
| After fixes | 0.156 | 0.079 | 0.028 | 0.099 | 0.040 |

First look, after fixes: liners read 0.80–0.95 caught 62% (n 81), read 0.95+ now 1 ball (was 28 at 64%); fly balls read 0.65–0.80 / 0.80–0.95 / 0.95+ caught 87 / 93 / 97%.

`runner_rates` 1,800 games, main → after fixes: runner from first scores on a double 30.4 → 31.9% (out 2.9 → 3.2%), by outs 16.7 / 21.2 / 44.7 → 20.3 / 23.8 / 44.4%; first to third 23.1 → 23.3%; second to home 57.7 → 58.2%; tag from third 0 / 1 out 76.0 / 79.0 → 75.3 / 77.9%; outs after a catch 0.030 → 0.036 per team-game (review: 0.031 → 0.034 on 1,200 games is within noise; the new kind, doubled off from first on a fly, is P2-4). Standard run: runs 3.37 → 3.42 [3.48 → 3.46]. 657 tests pass.
