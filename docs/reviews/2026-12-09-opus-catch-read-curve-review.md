# Review: the runner's catch read doubts the ball's curve by the real spread

Reviewer: Opus 5.5, high effort, cloud thread. Branch `claude/project-thread-c5rcl8` at `aeeeec8`, from main `3000c16`. Brief: `REVIEW-catch-read-curve.md`. I wrote none of this change.

## Result

- **No P1.** The code does what the note says. The fit is honest: I made the table again from main, 300 games from seed 0, and got the same values within a few tenths of a metre. The claimed calibration (300 games from seed 1000) is the same to the last digit.
- **P2-1. "Too sure at first look on fly balls" is mostly a counting error.** The probe counts home runs and balls into the stands as "not caught". With only the balls that stay in the field, fly balls he reads 0.65–0.80 at first look are caught 82% of the time (not 45%), 0.80–0.95 90%, 0.95+ 96%. Pop-ups: 95 / 97 / 99%. First look Brier, balls in the field only: main 0.150 → branch 0.105; later looks 0.074 → 0.043. The change is a clear gain.
- **P2-2. Liners are the real gap, and they are a little worse than on main.** First look, liners he reads 0.65–0.80 are caught 49%, 0.80–0.95 64%, 0.95+ 64%. Liner Brier at first look: main 0.162 → branch 0.173. Causes found (question 2): the runner's model of the fielder, and the side-to-side error of liners. His read noise plays no part. The carry bias adds little by itself.
- **P2-3. The fit leaves out every ball that does not come down in the field.** That is about half of the fly balls and pop-ups in its sample (fouls into the stands, home runs). So the doubt toward walls and railings is cut. This is the likely reason three railing catches now read 0.26–0.28.
- **P2-4. A new, small kind of out: doubled off from first on a fly ball** (0 → 3 in 1,200 games). The runner's model of the fielder cannot see a fielder who drifts past the spot come back. The old wide doubt hid this.
- **Outs after a catch** (question 3): 75 → 82 in 1,200 games (0.031 → 0.034 per team-game). This is noise (the difference is about half of one spread). By kind: from first on liners 30 → 32, from second on liners 39 → 41, from first on fly balls 0 → 3 (P2-4).
- **Tests** (question 4): fair. The rocking count is a real old-against-new bar, but it is blunt. A count of runners who go back two or more times is five times sharper (P3-2). The railing floor is set just under the new values (P3-3).
- **Tag-ups** (question 5): a runner on second tags to third more often after a deep catch: none out 25.6 → 28.2%, one out 17.1 → 21.6% (MLB 37 / 26%). Both move toward MLB. No refit is needed to merge.
- Determinism and isolation are kept. Two lines of stale text (P3-4).
- Tests: 657 pass, 0 fail, 4 ignored (`cargo test --workspace --release --no-fail-fast` on `aeeeec8`).

## Findings

### P2-1. The fly-ball overconfidence in the note is mostly home runs and balls into the stands

The probe (`score_probe`) marks a look "caught" only if a fly out follows. A home run, or a foul fly into the seats, is "not caught". At first look the runner often reads such a ball as a catch at the wall or railing (his typical-spin projection comes down a few metres short of the fence). That costs him nothing in a game: on a home run he scores anyway, and a ball in the seats is dead.

First look, 300 games from seed 1000, runner on first, 0–1 out, launch 10° or more. "Left the field" = the world's path has no ground or wall touch (over the fence or into the stands).

| Read at first look | Fly balls not caught | of which left the field | Fly balls caught, balls in the field only |
|---|---:|---:|---:|
| 0.50–0.65 | 62 | 51 | 61% (n 28) |
| 0.65–0.80 | 79 | 65 | 82% (n 78) |
| 0.80–0.95 | 59 | 38 | 90% (n 209) |
| 0.95+ | 29 | 17 | 96% (n 339) |

Pop-ups, balls in the field only: 95% (0.65–0.80, n 21), 97% (0.80–0.95, n 88), 99% (0.95+, n 217). Calibration in the field (Brier, lower is better):

| | First look, main → branch | Later looks, main → branch |
|---|---:|---:|
| Liners | 0.162 → 0.173 | 0.061 → 0.056 |
| Fly balls | 0.154 → 0.080 | 0.082 → 0.043 |
| Pop-ups | 0.116 → 0.024 | 0.069 → 0.030 |
| All | 0.150 → 0.105 | 0.074 → 0.043 |

**For the author:** the note §4, the ledger row's "Open" cell and the observations line say he is now too sure on fly balls. Correct this: fly balls and pop-ups in the field are close to calibrated (fly balls a little shy at 0.65–0.80). The gap is liners. Make the calibration probe leave out (or count apart) balls that leave the field.

### P2-2. Liners: what makes the first look too sure

Liners, first look, balls in the field: read 0.65–0.80 caught 49% (n 90), 0.80–0.95 64% (n 121), 0.95+ 64% (n 28). I scored each first look again four ways, with the same code and fielders (probe patch below):

| Score | What it removes | Liners 0.80–0.95 / 0.95+ caught | Liner Brier |
|---|---|---:|---:|
| His score | nothing | 62% / 64% | 0.147 (all balls) |
| True ball state, no read error, his typical spin | read noise | 61% / 67% | 0.149 |
| True flight (true spin), no curve doubt | read noise and the curve | 43% (n 23) / 86% (n 214) | 0.060 |
| True ball state, curve doubt as a 2-D shift of the whole path (64 shifts), no one-direction weighting | the one-direction weighting | 60% / 90% | 0.164 (in the field) |
| The same, plus the measured mean carry error (−2.7 m) | also the carry bias | 59% / 91% | 0.170 (in the field) |

What this says:

1. **His read noise is not the cause.** Without it the score is as bad.
2. **The runner's model of the fielder is part of it.** With the true flight and no curve doubt, 14% of the liners he scores 0.95+ are not caught, and most at 0.80–0.95 are not. His model is a straight run at a typical speed from now, with no stretch, dive, route or misread.
3. **The weighting in one direction is part of it.** The code takes the curve doubt only in the direction from the fielder to the point. When the fielder stands close to the ball's line, a side error of 6–11 m (liners at 2–3 s) moves the ball away from him in a direction the code does not count. A 2-D shift lifts liners read 0.95+ from 67% to 90% caught.
4. **The carry bias adds little by itself.** His typical-spin projection carries liners 2.4–3.4 m too far on average. Of the liners he reads 0.65+ that drop out of reach on the true flight, 49 of 69 come down more than 2 m short of his projection, and 63 of 69 more than 5 m to the side. Adding the mean shift does not change the calibration much.

After 2 and 3, liners read 0.65–0.95 are still caught only 45–60%. I did not find the last part. A guess with no evidence: the side error of liners has longer tails than a normal spread with the same root mean square.

**Effect on runners.** A runner on first who reads a liner 0.8+ goes back. About a third of such liners drop. He looks again every 0.5 s and the later reads are near calibrated (liners read 0.95+ later are caught 96%), so he turns again before it comes down. Doubled off on liners does not rise (from first 30 → 32, from second 39 → 41, 1,200 games). He scores from first on doubles more often than on main (the author's 1,800 games: 30.4 → 32.0%).

**Leads (for the author or later):** (a) do the side doubt as a 2-D shift of the path, not only along the fielder's direction; (b) give the runner's model of the fielder the fielders' stretch and dive reach (P2-4 is the same model in the other direction); (c) the liner carry bias, already in the note.

### P2-3. The fit leaves out every ball that does not come down in the field

`fit.py` drops rows with no true landing. In the main 300-game sample that is 54% of first looks at fly balls and 55% at pop-ups (48–49% of later looks): balls over the fence and fouls into the stands. These are exactly the balls whose true flight goes past his projection toward a wall. A ball his projection puts in the seats but which really lands in the field stays in. So the spread toward walls and railings is too small, and the table is cut on that side.

It shows at the railing: the three railing catches in the late-read tests (two foul flies at the seats, the 77° pop-up turned 10°) now read 0.26–0.28 for a second or two with the fielder standing where the ball comes down. In the field the effect is small: fly balls are near calibrated (P2-1).

**Possible fix:** for a ball that leaves the field, measure the error at the time his projection touches down (the true ball's position then), or use the end of the path in the stands, as `late_read_scores_to` does with `seats`. Then fit again.

### P2-4. Doubled off from first on a fly ball: a new, small kind

0 in 1,200 games on main, 3 on the branch (seed 917 play 193, 0 out, 46°; seed 26 play 169, 1 out, 31°; seed 275 play 48, 1 out, 27°). Seed 917 play 193, fly to right, caught about 5.6 s after contact:

- Looks 0–5 (0.25–2.75 s): his score is 0.99–1.00.
- At 3.25 s the right fielder is 6.3 m from where the ball comes down, 2.3 s before it does, but he is moving **away** from that spot at 4.6 m/s (he ran past it). The runner's model of the fielder brakes him at 4.75 m/s², then runs him from rest with reach 1.0 m: he cannot get back. With the true flight and no curve doubt the score falls from 1.000 to 0.005. His own score falls to 0.14 at 4.25 s.
- The runner goes. The fielder comes back and catches the ball. The runner is doubled off.

On main the wide curve doubt (½·3·2.3² ≈ 8 m) kept such reads in the middle, so the runner held. Now the read is sharp, and the fielder model's gap shows. The other two plays show the same fall of the true-flight score in mid-flight (1.00 → 0.28 and 0.73 → 0.34) on balls that are caught.

It is small (3 in 1,200 games; outs after a catch move within noise). It is the same fielder model as in P2-2, here too slow. A real runner sees a fielder near the ball who has run past it, and does not read a drop. Lead: the stretch/dive reach and the fielders' own turn-back in the runner's model of the fielder.

### P3-1. One table for all ball types

The table pools liners, fly balls and pop-ups by the flight time left. The runner can see roughly how high a ball is going. Side spread, main, seed 0 (the author's sample):

| | First look, 4 s / 5 s / 6 s left | Axis seen, 3 s / 4 s / 5 s left |
|---|---|---|
| Fly balls | 13.2 / 13.5 / 12.8 m | 3.4 / 5.3 / 6.9 m |
| Pop-ups | 5.0 / 8.1 / 10.5 m | 2.1 / 2.5 / 3.1 m |
| Table | 13.0 / 12.0 / 11.6 m | 3.4 / 4.6 / 5.6 m |

Pop-ups get about twice their real side doubt, fly balls a little less than theirs. Pop-ups landing within 20 m of home: first look 2.6 / 5.0 m along / side against about 2.9 / 12.3 m in the table. Pop-ups are near-sure catches, so this costs little. A split by launch (liner / fly / pop-up) is cheap and more honest. Not needed to merge.

### P3-2. The rocking test is fair but blunt

On the branch, 47 of 690 held runners give back more than 1.5 m (6.8%). With `HOLD_BAND_M` = 0, 85 of 690 (12.3%). So the bar of 9.5% catches the loss of the band, and it is an old-against-new bound, not a restatement of the code. But 39 of the 47 are one move in and back out (one change of read), not rocking. Runners who go back two or more times: 8 of 690 with the band, 43 of 690 without (1.2% against 6.2%). That count is about five times sharper. Suggest it as a second assertion (for example under 3%).

I checked the note's claim on the old pinned play (seed 0 play 69): one move back of 1.88 m and out again, as it says.

Note: the count takes every runner with an "in the air" trace (tag-up, hold or retouch), not only held runners. The return of a runner who reads a catch and goes back to tag can be counted. It is the same on both sides of the bar, so the bar is still fair.

### P3-3. The railing floor 0.25

The floor is set 0.01 under the new lowest read (0.26). It keeps the line that matters: he never reads a railing catch as a drop (above the 0.2 advance cut-off). It is fair, but it was fitted to the new output. If P2-3 is fixed, raise it again.

### P3-4. Stale text

- `live.rs`, doc comment of `RUNNER_CURVE_FIRST_M`: it cites agent-models §6.3 "The curve he cannot see". There is no such heading; the bullet is "His doubts".
- agent-models §6.3 "His doubts": "against where the ball came down (300 games)" does not say that balls which do not come down in the field were left out (P2-3).
- Note §4, ledger row, observations line: "flies read 0.65–0.80 caught 45%" (P2-1).

## Answers to the brief's questions

1. **Is the fit honest, and is the model right?** Yes, the fit is honest: I got the same table again from main, seed 0. The fit is cut on the wall side (P2-3) and pools ball types (P3-1). The table uses the true flight left; the code uses the flight left on his projection, per path. For fly balls the two differ by a few tenths of a second; for liners his projection flies a little longer. That is a small effect. Growth as (dt/flight)²: right for a steady push. It is not right for the carry error (a change of lift moves the landing by changing when the ball comes down, not where it is at a given time). But catches happen within the last few tenths of a second, where the growth is 0.8–1.0, so it does not matter. Along/across from home: near home the direction is arbitrary, but the fit used the same direction, so it is consistent. A zero vector gives a zero direction (`Vec3::normalized`), so all the doubt goes to "across". No NaN. Pop-ups near home get about twice their real side doubt (P3-1). Balls near the foul lines that land in the field: 4.1 / 8.1 m along / side against about 5.3 / 9.8 m in the table at 3 s. Close.
2. **Now too sure at first look.** For fly balls and pop-ups, mostly not true (P2-1). For liners, true; causes in P2-2: the fielder model, the one-direction weighting, and an unexplained part. Not his read noise; little from the carry bias. Doubled off: no rise on liners; a new small kind on fly balls (P2-4). Staying too close on balls that drop: the runner from first scores on doubles more often, not less.
3. **Outs after a catch: real or noise?** Noise as far as the count shows: 75 → 82 in 1,200 games (± about 12). By base and ball type in P2-4 and the Result. The 3 fly-ball double-offs from first are a real new kind but rare.
4. **Test changes.** Fair, independent bars, not weakened to pass. The rocking share separates the band from no band (6.8% against 12.3%); a reversal count would be sharper (P3-2). The railing floor is tight to the new output (P3-3).
5. **Tag-ups and R2/R3 holds.** Runner on second tagging to third after a catch deeper than 55 m (1,200 games): none out 153/598 = 25.6% → 167/593 = 28.2%; one out 169/989 = 17.1% → 213/987 = 21.6%; MLB 37 / 26% (fly-read note §3). Outs on these: 1 → 3. Tag from third is flat (author's 1,800 games). The 0.2 advance cut-off is safe: first-look reads of 0.2 or less are caught 1% of the time. The 0.8 return cut-off is right for fly balls (90–96% caught) and wrong for liners (64%). Advice: fix the liner read (P2-2) before touching the 0.8 cut-off. Refit `RUNNER_TAG_FROM_SECOND` after that, against the Retrosheet tag-up rates, as in the fly-read note; with the sharper score a slightly higher cut-off may now give MLB's rates. Nothing needs a refit to merge.
6. **Invariants.** Determinism: the tables are constants, the math goes through `m::sqrt`, no new random draw, no hash map; the determinism tests pass. Isolation: the runner uses his own projection (`look.project`), the fielders' visible position and motion, the field's walls, and the axis from his own looks. Nothing new from the world. No outcome roll. Not a fudge factor: the tables come from the sim's own flight physics. Stale text in P3-4.

## Verification

- `cargo test --workspace --release --no-fail-fast` on `aeeeec8`: 657 passed, 0 failed, 4 ignored (including `runners_holding_partway_on_flies_do_not_rock`).
- The author's probe patch on main `3000c16` and on the branch (`/mnt/project-files/scripts/catch-read-curve/`): `score_probe 300 1000` on both; `brier.py` on the branch gives 0.116 / 0.031, n 3,211 / 22,018, as claimed. `score_probe 300 0` on main, `fit.py` and a pooled fit: the table within a few tenths of a metre.
- My probe patch on the branch (`/mnt/project-files/scripts/catch-read-curve-review/review_probe.patch`): adds to each look the score from the true ball state, from the true flight with and without the curve doubt, and from a 2-D shift of the whole path (first looks). Scripts `inplay.py`, `decomp.py`, `mc.py`, `cat.py`, `err.py`, `ld.py` in the same folder.
- `catch_outs 1200 0` (no patch needed) on main and the branch, `co.py`: outs after a catch by base, ball type and outs; runner on second's tag to third.
- `rock_probe 40` on the branch, and again with `HOLD_BAND_M` = 0 (put back after).
- The standard run was not run again.

## Resolution

Fixed by the author 2026-12-10 (`6344dae`, docs after; note §6):
- P2-1: the note §4, ledger row and observations line are corrected; calibration is reported on balls in the field only.
- P2-2 (a): the side part of the curve doubt is counted (`reach_chance`, three-point quadrature over the side error). First-look liner Brier 0.173 → 0.156 (main 0.162). Leads (b) runner's model of the fielder and (c) liner carry bias deferred (ledger Open).
- P2-3: refit with balls that leave the field (true position when his projection came down, and the projection's position when the ball came down).
- P2-4: deferred with lead (b): the runner's model of the fielder.
- P3-1: deferred (pop-ups are near-sure catches either way).
- P3-2: the rocking test also counts runners who move back twice or more (1.0% with the band, 4.5% without; bar 2.5%).
- P3-3: the railing reads did not rise with the refit (least 0.26); the floor stays 0.25.
- P3-4: stale text fixed (doc comment heading, spec §6.3 on balls that leave the field, note/ledger/observations).
No re-review: the fixes are small and test-covered; 657 tests pass, standard run 3.42 [3.46].
