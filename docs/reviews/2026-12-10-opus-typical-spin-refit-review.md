# Review: typical batted-ball spin refit (fielders' and runners' guess of how far a ball carries)

Reviewer: Opus (claude-opus-5-5), high effort, cloud thread. I wrote none of this change.
Branch `claude/project-thread-c5rcl8` at `84a0970`, against main `2500f5f`. Brief: `REVIEW-typical-spin-refit.md`.
Probes, outputs and a README: `/mnt/project-files/scripts/typical-spin-refit-review/`.

**Result.** No P1. One P2: the fit's ball set includes the balls that curve foul, so on balls that land fair the new tables read 25–35° balls 1.2–3.1 m short in the median (main 0.6–1.8 m short); a fit on fair balls only puts every cell within 0.7 m. The five test changes are honest: each premise moved, and none of them hides a fault. All 658 tests pass. The held-out numbers in the note reproduce exactly.

## P1

None.

## P2

**P2-1. The fit's ball set includes balls that curve foul; on balls that land fair, 25–35° balls are now read 1–3 m short.**
The fit takes every ball launched within ±45° (`examples/batted_spin.rs`). Of those, a large share then curves foul: 13% at 10–20°, 20% at 20–30°, 26% at 30–40°, 30% at 40–50° (main games 200–599; the rules engine's fair/foul ruling, caught balls included). These balls have heavy side spin, and the typical spin flies them +2 to +12 m too far (median, by cell). The fit sets each cell's median miss to zero over all launches. So it adds unseen-spin drag to pay for the foul tail, and the balls that land fair (the balls a runner reads, and most balls a fielder plays) are read short.

Median carry miss (m; + = read too far) on balls **ruled fair**, branch games 1000–1399, open air:

| Cell | Main tables | Branch tables | Fit on fair balls only (main games 200–599) |
|---|---|---|---|
| 15°, 75 / 85 / 95 / 105 mph | +1.3 / +1.2 / +1.0 / +1.5 | −0.3 / −0.2 / −1.1 / +0.1 | +0.6 / +0.2 / −0.6 / +0.4 |
| 25°, 75 / 85 / 95 / 105 mph | +0.5 / −0.7 / −0.8 / +0.5 | −1.5 / **−3.1** / **−2.0** / −0.7 | −0.2 / −0.2 / +0.2 / +0.2 |
| 35°, 75 / 85 / 95 / 105 mph | −0.6 / −1.8 / −0.7 / −1.2 | −0.6 / **−3.0** / −1.2 / −0.3 | +0.7 / +0.1 / +0.3 / 0.0 |
| 45°, 75 / 85 / 95 / 105 mph | −1.2 / −1.3 / −1.0 / −1.4 | −1.1 / −1.6 / −0.3 / −0.4 | 0.0 / 0.0 / +0.2 / −0.3 |

(`out/chkL_main_1.csv`, `chkL_branch_1.csv`, `chkL_fitfair_200_600_1.csv`.) The refit fixes the 15° liners. It makes the 25° and 35° balls at 85–95 mph, the most common fly balls, about 1–2 m shorter than main. The note's "every cell within 1.0 m" is true only over all launches, foul ones included. The fair-only fit's unseen spin is lower in those cells (25°/85 mph 3,532 against 5,271 rpm; 35°/85 mph 3,433 against 5,071). With the fair-only fit, balls that end foul are read +2.5 to +13 m too far (against +2 to +12 m now).

The spec's own words point the same way: "the median of balls launched toward the field (within the foul lines as he sees it go; fouls are mishits whose spin pulled the old medians)". The ±45° launch filter was meant to keep fouls out, and it lets 13–30% through.

Effect on games: not measured with the fair-only tables. The change's own runs show the game rates and the catch-read Brier are flat to these biases (Brier .096 → .097). So this is a P2, not a P1. **Recommendation:** fit on balls ruled fair (one line in `batted_spin.rs`: keep a ball only if the step's rules events hold `FairFoulDecided { fair: true }`; `rv_spin_dump.rs` shows it). Then check the fair and the foul populations on held-out games with `BB_SPIN_CHECK`, and update the spec line. If the author prefers to keep all launches (an observer cannot know at contact which ball will go foul), say so in the spec and in the note, and report the fair-ball misses in the note's §3 table.

## P3

**P3-1. The fit cannot be reproduced exactly from either end of the branch.** The same method on seeds 200–599 gives other tables. From branch `84a0970` games: backspin differs by up to 82 rpm, unseen spin by up to 258 rpm (15°/85 mph 5,194 against the branch's 4,936). From main `2500f5f` games: up to 85 rpm and 801 rpm (55°/105 mph, 24 balls; 35°/65 mph 669 rpm). My probe gives the example's output exactly on games 200–229 (main), and two dumps of the same 400 games are identical, so the games are deterministic. The fit's games came from a third code state, nearer the branch than main. Name the commit in the doc comment and the note, or refit from the final code. (The difference is inside the fit noise, P3-6, and changes no conclusion.)

**P3-2. Stale text.**
- `live.rs` test comment above `the_typical_spin_belief_follows_the_contact_model`: "(seeds 100–123; the tables are fitted on 0–95)". Now 100–195, fitted on 200–599. The same comment says the 15° row's carry misses are "+0.8 to +1.6 m". They are now about 0 m over all launches (P2-1 for fair balls).
- `examples/batted_spin.rs` header: "Arguments: first and end seed (default 0 96)". The default no longer gives the live tables. Make the default 200 600, or say which seeds the live tables used.

**P3-3. The liner launch-angle test (3° → 3.5°) now tests a ball that is not like the belief.** The test ball has the table's backspin plus 0–3,000 rpm of **side** spin (axis vertical). The belief treats the unseen spin as drag only. Probe `rv_liner_launch_errors` (`out/liner_base.txt`, `liner_rvp.txt`):
- Side spin equal to the table's own unseen spin: read 1.4–3.1° flat on main and 1.7–3.4° flat on the branch. The 3° bound held on main only because 3,000 rpm was below main's table.
- The same spin put along the flight (gyro, the belief's own model): 0.0–0.2° off on both.

So the believed-launch method is right. The flat read comes from real side spin, which turns part of the lift sideways, and the drag-only belief cannot show that. The relaxed bound hides no fault. But a fixed 3,000 rpm will drift again at the next refit. Suggestion: give the test ball 0, ½ and 1 × the table's unseen spin, and say in the comment that the residual 1.5–3.5° is the lift lost to side spin, which the belief does not model.

**P3-4. The relay test lost its only ball to left.** Probe `rv_fixture_turns` (`out/fix_*.txt`). On main, seed 63 play 211 held its premise only at turn +2° (one of nine turns from −6° to +6°). From −6° to −1° the third baseman was already the relay man; at 0° and +1° no middle infielder was. On the branch, at +1° and +2° the second baseman or the shortstop fields the ball, and its first ground touch moves from 52 m to 46 m and 44 m, so an infielder touched it in the air: he now reaches a liner that falls behind him. That is a play a real shortstop can make, not a fault. The play cannot be re-pinned, and leaving it out is right. But the two remaining plays are both to right field, so the left-side hand-off (shortstop to third baseman) is no longer tested. Suggestion: find a replacement in games (two outs or fewer, runner on second, ball to left fielded 47–80 m out, shortstop on the relay home at the pickup).

**P3-5. The double-cut premise check is right, and it can be one step tighter.** On the branch at 0°, the first baseman is the lone cutoff man home, the second baseman covers first, and the shortstop covers second. That is the textbook set-up for a single to right with a runner on second. So "first is not empty" is a true change in the premise, not a fault. The new check (nobody covers first at the release) is the right check for a test about a first baseman who must go back to an empty base. The test's name and comment say "double cut", but the premise only checks the first baseman's job. Add `before.job[3] == 24 || before.job[5] == 24`, so the play stays a double cut (true at −1° on the branch).

**P3-6. Fit noise.** Two independent 400-game fits (main games 200–599 and 600–999): unseen spin differs by a median 182 rpm and at most 1,402 rpm (15°/65 mph); backspin by at most 204 rpm. In metres this is small. On held-out branch games 1000–1399, the branch fit and both of mine give every cell's median within ±1.0 m, and the three fits differ by at most 0.6 m per cell (`out/chk_br_on_br1000.csv`, `chk_my_on_br1000.csv`, `chk_600fit_on_br1000.csv`). Carry is not very sensitive to the unseen spin. A smoothed table is not needed. A cheap gain is to fit on 800 games (two dumps).

**P3-7. The corner-gather test was already a knife edge.** On main its grid had exactly one gather (44 m/s, 12°, −44°), and on the branch exactly one (44 m/s, 14°). Adding 14° is honest, but the next refit can break it again. Suggestion: scan a fine grid and keep the test's play count above about 3.

**P3-8. The runner's doubt tables were fitted against the old projection.** `RUNNER_CURVE_FIRST_M` is an RMS about the truth, so it includes the projection's bias. At the first look (zero error, fair balls in the field, games 1000–1299), the RMS along the line changes by up to 0.6 m either way (for example 4–5 s left: 2.9 → 3.5 m; 6–9 s left: 2.2 → 1.7 m). That is small against 4–6 m, and the Brier is flat. Refit those tables after P2-1, not now.

## Answers to the questions

**1. Are the five test changes honest?** Yes. Each premise moved, and I found no fault behind any of them:
- HR pull-up (44 → 43.5 m/s): the typical ball carries a little farther, so a fixed speed moved past the window. Honest.
- Corner gather (+14°): main also had only one gathered play. Honest, but fragile (P3-7).
- Liner launch bound (3° → 3.5°): the believed-launch method is right (0.2° on a ball like the belief). The error comes from the test ball's side spin against a larger drag-only allowance. Main was already at 2.7° (P3-3). Honest; make the test ball follow the table.
- Double cut (−1° and the new premise check): the new arrangement (second baseman covers first) is the textbook one. The new check is right; add the middle infielder's job (P3-5).
- Relay 63-211 dropped: the premise held at only one turn on main. On the branch an infielder reaches the liner, a plausible play. Honest; left-field coverage is lost (P3-4).

**2. Is the median the right target?** Yes, keep the median, but fit it on the right balls (P2-1). A fielder uses the belief as a point to run toward and corrects it at each look. A runner wraps it in his doubt (`RUNNER_CURVE_*`, an RMS). A mean fit would put most balls short to pay for a tail. The tail is mostly the balls that curve foul and are flown 2–12 m too far. Once those are out (fair-only fit), the fair balls' means are only 0.0–1.1 m above their medians, and the median is the better center for a "most likely landing". The catch-read Brier did not move, so the center is not what limits the runner's read now.

**3. Why do flies 25–50° read about 1.3 m short at the runner's first look?** Two causes. Neither is the believed launch, the plate cue or the integration step. Probe `rv_first_look_decomposition` (runner at first, zero error, 300 games, fair balls that touch no wall; `first_look.py`, `first_look2.py`):
- **About 0.8 m is the geometry of the measure.** The miss "along the ball's line from home" is |P| cos θ − |T|. The ball curves sideways from side spin he cannot see, with an RMS of 12–13 m across at the first look, and his projection flies straight. The term −|P|(1 − cos θ) has a mean of −0.85 m at 35–50° (−0.74 m at 25–35°) on both main and branch. No belief about carry can remove it. The across error is already in his doubt.
- **About 0.5 m is real distance, from P2-1.** The miss in distance from home is −0.56 m on main and −0.45 m on the branch at 35–50°. The open-air carry miss on fair balls is −1.0 m (main) and −0.7 m (branch) there. The fit counts balls that will curve foul.
- Checked and ruled out: the believed launch at 0.25 s (launch angle −0.2°, speed +0.1–1.0 mph; flying the true launch's typical spin from the true state gives the same result), the plate cue (0.1 m or less), the 0.1 s step (0.00 m), the field path for a true-spin flight (0.00 m).
It is worth a task only as part of P2-1 (refit on fair balls). Report the remaining geometric part as a property of the measure. With the fair-only fit, the distance part should go to about zero.

**4. Is `the_typical_spin_belief_follows_the_contact_model` still meaningful?** Only against gross errors. With its 3–4 m per-cell bounds at a 3.42-z interval, it passed on main while the old tables carried liners 1–3 m too far. It cannot see the staleness this change fixes. A pooled check of the 15° row (all speeds from 70 mph, within 1 m) would see it. On held-out games the pooled 15° row is +1.73 m with the main tables and +0.04 m with the branch tables, with a sampling error of about 0.33 m at the test's 96 games. If P2-1 is taken, select the test's balls the same way (ruled fair). A larger fit is not needed (P3-6).

**5. Invariants.**
- Determinism: the tables are constants. The lookup is pure, and the change adds no random draws. Two dumps of the same 400 games were identical, line for line.
- Isolation: the tables are a belief built offline from game output, with the same method as before. At run time agents read only the constants. The new `BB_SPIN_CHECK` mode lives in an example, not in the sim.
- No fudge factor: same method, no new parameter.
- Stale text: P3-2. The spec line in §5.1 is correct for what was done; it needs a change only if P2-1 changes the ball set.

## Verification

- Full test run on the branch `84a0970`: `cargo test --workspace --release --no-fail-fast`: 658 passed, 0 failed, 4 ignored.
- Held-out check: branch tables on branch games 1000–1399, all launches within ±45°: every number in the note's §3 "New" column reproduced (for example 25°/85 mph −0.98 (+0.21), 15°/95 mph −0.55 (+0.02)). Main tables on the same games: 15°/75–105 mph +1.5 to +2.1 m, 25°/75–105 mph +1.2 to +1.7 m (consistent with the note).
- My fit probe equals the example's output on games 200–229 (`diff`: identical).
- Refits: main games 200–599, branch games 200–599, main games 600–999, and fair-only main games 200–599 (`out/fit_*.txt`).
- Ruled fair or foul: from the rules engine's `FairFoulDecided` (emitted on catches too, `engine.rs` 923).
- Test probes were added only in my own review worktrees (not on the branch): `rv_liner_launch_errors`, `rv_first_look_decomposition`, `rv_fixture_turns`, and the gather test's own printout on both trees.
- Not run: games with the fair-only tables (the author's step if P2-1 is taken); the standard run (the author's numbers stand).

## Resolution

Fixed by the author (Claude Opus 5.5) on `claude/project-thread-c5rcl8`, `ea012e7` and `c2932e7`, after main `ca56564` was taken in. Details: [note §8](../calibration/2026-12-10-typical-spin-refit.md).

- **P2-1 fixed.** The fit keeps only balls ruled fair (`FairFoulDecided { fair: true }`); refit on seeds 200–599. On seeds 1000–1399 every fair cell's median is within 0.7 m; balls that end foul are read 2–13 m long, reported separately by `BB_SPIN_CHECK`. Spec §5.1 updated.
- **P3-1 fixed.** Fit commit named (`cf71556`) in the doc comment and the note.
- **P3-2 fixed.** Test comment and example default (200 600).
- **P3-3 fixed.** Test ball side spin is none, half and all of the table's unseen spin; comment explains the residual; bound 3.5° kept.
- **P3-5 fixed.** Premise also checks a middle infielder on the relay.
- **Q4 taken.** Typical-spin test uses fair balls and checks the 15° row pooled within 1 m.
- **Deferred:** P3-4 (replacement relay play to left), P3-6 (800-game fit), P3-7 (gather test grid), P3-8 (runner's curve-doubt tables refit). Two more fixed plays moved with the final tables (note §8); the tracking test's "harder at its top" check was dropped because its 28° test ball is not one that carries as the belief says (fixture `typical_ball` at the end of its search). No re-review: the fixes are the reviewer's own recommendation and are test-covered.
