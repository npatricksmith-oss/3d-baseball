# Two-out wall doubles (2026-12-04)

Branch `claude/project-thread-0bkmmh`, from main `3c1736b`. Task (coordinator, from the first-home-on-double note §6): with two out the game gives too many doubles off the wall, so the runner from first scores too often. Measure against MLB first; find the physical cause with a source before changing the game.

Data: Statcast 2024, 22 game days (04-09, 04-16, 04-30, 05-07, 05-14, 05-21, 05-28, 06-04, 06-11, 06-18, 06-25, 07-02, 07-09, 07-23, 07-30, 08-06, 08-13, 08-20, 08-27, 09-03, 09-10, 09-17; `type=details`, one day per request), 16,455 fair balls in play. Sim: main `3c1736b`, 600 games (game seeds 0–299 and 1000–1299), probe `examples/bip_double_probe.rs` (one row per fair ball: outs, batted ball, where its free path lands, the scorer's hit), `double_mix` for the runner from first.

## 1. On today's main the two-out excess is mostly gone

| Measure | Sim | MLB |
|---|---:|---:|
| Doubles per fair ball in play | 6.1% | 6.3% |
| Doubles per single | 0.30 | 0.31 |
| … by outs 0 / 1 / 2 | 0.31 / 0.28 / 0.31 | 0.31 / 0.31 / 0.31 |
| Runner from first scores on a double, 0 / 1 / 2 out | 21 / 21 / 57% (96 / 130 / 227 chances) | 29 / 32 / 52% (Retrosheet 2024) |
| … all | 39.1% | 39.1% |

The two-out rate is 5 points high with a 95% range of about ±6.5 points: not shown to be wrong. The note of 2026-12-03 (doubles per single 0.40) was measured before the batting changes of 2026-12-03/04. The larger gap now is with 0–1 out (held runner, first-home-on-double note §4).

## 2. What is still wrong: outfielders miss balls hit right at them

Line drives and flies (launch 15–35°, 85–105 mph) by where the ball comes down relative to the nearest outfielder's starting spot (`of_catch_near_fielder.py`; MLB starting spots are the sim's, 290/320/290 ft at −30/0/30°, as MLB's per-batter positioning is not in the data):

| Lands within 15 m of him | Sim caught | MLB caught |
|---|---:|---:|
| Level with him (±3 m), within 6 m to his side | 71% (15% doubles) | 99% |
| Level, 6–15 m to his side | 71% | 90% |
| Behind him, within 6 m to his side | 91% | 97% |

By distance from his spot (`of_catch_by_distance.py`): 0–5 m 75% vs 98%, 5–10 m 84% vs 94%; farther out the sim is 5–25 points lower too, but there MLB's positioning by batter (unknown here) makes the comparison unsure.

`liner_misses` (`fly_misses` with liner bins): routine liners at 12–20° caught 82%. The responsible man's read is short at the end, by 1.5 m one second before the ball lands and 0.7 m half a second before, **with no read error at all** (−1.8 m / −0.7 m): a bias in his belief, not noise. He sets up in front of the ball and it goes over him.

## 3. Cause: his guess of the launch angle in mid-flight

`examples/belief_bias.rs`: the true state of each ball 2, 1 and 0.5 s before it lands, flown to the ground with the world's physics (miss 0), with its true backspin only, and with the observer's believed flight (`believed_flight`). Median miss along home → landing, 1 s out: 5–12° −1.1 m, 12–20° −1.2 m, 20–25° −1.0 m, 25–35° −0.2 m. Believed backspin 1 s out: −36 rpm for a 12–20° ball whose true backspin is 611 rpm; 1 rpm against 1,209 at 20–25°.

`believed_flight` looks up the typical spin at the launch he reconstructs by flying his read of the velocity back to the plate. The back-flight starts from a crude guess (the gravity drop added back), which puts a 16° liner at 24° and a 22° ball at 41°, where the table's drag allowance is large; flown back with that much drag, the launch comes out at 8.6° and 9.1° (true 15.8° and 22.1°). At 9° the table has almost no backspin, so the ball he believes in drops too soon. The spin tables themselves are current (`batted_spin` on `3c1736b` reproduces them within the fit's noise; the drag allowance at the median own spin moves the bias by under 0.3 m).

Real fielders do not have this bias: they are coupled to the ball optically through the flight (Chapman 1968; front–back: Fink, Foo & Warren 2009, J. Vision 9(13):14), which agent-models §5.1 already cites for the read's closing. The bias is in the sim's own model of the ball, not a mistake a real player makes.

## 4. Trial (not for merge): repeat the guess until it settles

`patches/2026-12-04-believed-launch-iterate.patch` (env `BELIEF_ITER`): after the first back-flight, look the spin up at the launch found, fly back again, and average the launch with the last one (without the average it swings between high and low). It settles in 4 rounds: believed backspin 1 s out 582 vs 599 rpm (12–20°), 1,168 vs 1,264 (20–25°); miss 1 s out +0.4 / +0.2 m, 0.5 s out +0.1 m.

600 games with it: balls level with him within 6 m caught 71% → 91%; within 5 m 75% → 89%, 5–10 m 84% → 88%. Doubles per ball in play 6.1% → 6.0%; runner from first scores on a two-out double 57% → 55% (131/238), 0–1 out 21% → 16–17%. Games run about 3 times slower (eight back-flights per read), so a build needs a cheaper solve (for example, solve the launch from the contact point, the position now and the time since, which the observer knows).

## 5. Built (owner Q113 A, 2026-12-04, `19b3d98`, `5b4e29e`)

The believed launch is solved from the observer's own forward physics: a launch-to-flight map built once (`LaunchTable`: −40° to 88° every 2°, 30–125 mph every 5 mph, every 0.1 s to 10 s), solved backward by Newton's method; the repeated back-flight of §4 is kept as the fallback outside the map (spec: agent-models §5.1, *The believed launch*). Same result as the trial (`belief_bias`, 60 games: miss 1 s out +0.35 m at 12–20°, +0.21 m at 20–25°; believed backspin 579 vs 611 rpm), and games are no slower (300 games 80–85 s before, 82–89 s after).

600 games (`bip_double_probe`, `double_mix`, seeds 0–299 and 1000–1299): balls level with him within 6 m caught 71% → 91%; within 5 m of his spot 75% → 89%, 5–10 m 84% → 88%; doubles per ball in play 6.1% → 6.0%; runner from first scores on a double 0/1/2 out 21/21/57% → 18/15/55%. Standard run in the ledger: runs 2.80 → 2.80 [2.62 → 2.65], line-drive hits .678 → .662 [.665 → .664] (on `5b4e29e`; the 600-game probe figures above are from `19b3d98`, whose solve stopped at 0.01 m/s). `cargo test --workspace` 614 passed, 0 failed, after a touch.

**Review (Opus, 2026-12-04), on new seeds 2000–2299:** level within 6 m caught 80% → 87% (n 45/46), 95–105 mph only 58% → 75%; level 6–15 m 62% → 76%; doubles per ball in play 6.2% → 5.9%. So the gain is real and almost all on hard-hit balls; the 71% → 91% above is probably high (about 45 balls per cell, one standard error about 6 points). The 0–1 out drop for the runner from first did not repeat (16% → 18%; with runners on the old belief 17%): noise. Fixed after the review: the map's level velocity is signed (P2-1; high pop-ups matched a launch ~24° steeper).

## 6. Open

- Hard-hit liners at an outfielder: 75% caught after the fix (MLB ~99%).
- Pop-up spin flip (review P3-1), in TASKS.
- Balls 15–35 m from his spot: sim catch rate 5–25 points under MLB's; needs MLB positioning by batter to judge.
- Doubles come from different balls: sim converts hard liners (90–105 mph, 10–20°) to doubles more often (0.20–0.36 vs 0.14–0.27) but has fewer of them (batted-ball mix; batting is another thread's).
