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
