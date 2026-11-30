# Review: the fielding diagnosis of the owner's seed-58186 plays (Sonnet, 2026-11-30)

Subject: `docs/calibration/2026-11-30-fielding-decisions.md` at `074de9d`. **Interim:** written at the Coordinator's request after 2.5 h (queue waits dominated); the unchecked items are listed at the end and the file will be updated.

## Findings

**P1-1. The pivot counts (note §2) leave out one-out plays such as play 89 itself.** The probe's PIVOT hook is gated on `self.st.outs < 2` *after* the pivot man's touch. The force out at second is already booked at the touch tick: in play 89 (one out before) `st.outs` is **2** at t = 3.144 (my debug print). So the 300 "pivots with fewer than two out" are the zero-out-before cases only. The one-out cases, where the double play ends the inning, are in neither "207 thrown / 93 held" nor "about 10 more double plays in 300 games". The size of the effect of fixes 2(b)/(c) is therefore unknown, probably larger. Re-count with the condition on outs before the force.

**P1-2. The relay-route cause for plays 58 and 73 is not confirmed by a run I made.** The code path is as stated (no-play branch → `throw_race(by, 2)` → `lined_in_throw(.., any_base = true)` with `CUT_LINE_M`), and the geometry reproduces (SS 12–13 m off the line to second). But in a throwaway copy where the any-base fallback's line limit is raised from 5 m to 20 m, plays 58 and 73 are **unchanged**: same release (6.469 s / 7.485 s), same catch at second (9.302 s / 10.385 s), same triple in 73. So either the relay man fails another test in `lined_in_throw` (more than 10 m out, closer to the base, his job as the thrower sees it via `seen`), or `through` stays false because `v < d` fails, or my knob is not reached. "No route because he is 13 m off the line" is plausible but not shown sufficient. Fix 1 is already the owner's ruling, but the stated cause should be re-checked (print `between`, `via`, `direct` at those two throws) before a worker builds on it.

**P2-1. Play 89 gate: the mechanism is right, but the fix would not have produced the double play.** Confirmed: p at the touch tick is 0.266 and falls (0.261 at 3.16 s … 0.18 at 3.56 s); 0.375 the tick before. With the pivot gate at 0.25 he still does not throw (p is under 0.25 within two ticks of his set-up), which supports fix (a). With 0.1 he throws (released 3.877 s) and the ball is caught at first at 4.760 s against the runner at 4.677 s: **0.083 s late, the batter is safe.** So lowering the gate makes him throw and still no double play; only a quicker feed (fix c) could. The note's "costs nothing to try" holds, but "about 10 more double plays" assumes each estimated chance converts; here the estimate was right and the throw lost.

**P2-2. "A runner took the next base during the throw, about 1 a game" (§1) is an upper bound, not a cost.** The hook counts any runner with a BaseLeft after the release who later touches the next base, including runners already on their way (play 73's batter) who would have gone anyway. The note says so in a parenthesis, but the table's "Yes: extra bases" and "1 a game" read as the harm. A counterfactual run (same games, throw to the relay man) is needed to count bases the throw actually gave.

**P2-3. Play 86 (question 4) is not verified.** The trace has the ball passing about 7 m lateral of the second baseman's start (15, 43) at about 1.7 s, 1.2 s after contact; from an ideal start at his reaction time, a man at about 7 m/s plus dive reach is not obviously out of range. The note's claim holds only from his state after the wrong-way jump and the 0.99 s stop (needs about 4 m more, has about 2 m). I did not run my reach probe. Treat "by the game's physics no catch could reach" as true for that late state only; the likelier cause of the owner's "gives up too soon" is the early wrong read, which the note files as a "smaller point".

**P3-1. Backup table (§3).** Counts match the probe output (784 throws; P idle 442; nobody behind first 376; RF behind second 23). But the right fielder sent "behind the fielder" is 118 of 784 (15%), so the headline describes play 89, not the typical game. "Rarely changes an outcome" is asserted, not measured. The pitcher backing up first with a runner on first is the owner's comment on play 89; the usual convention has him back up third or home, so flag it as the owner's call.

**P3-2. §5 counts.** 3,258 / 256 / 119 use "first secured beyond 47.4 m" and the nearest ground approach within 4 s; reasonable, and the note says only 10 of 119 matter.

**P3-3.** Code line references check out (RACE_MIN_P 906/9085, no-play branch 9105, CUT_LINE_M 273, `lined_in_throw` 9298, backup tables 6634/6636, `relay_base` 5585). Play 97 (§4) reproduces from the code and the owner's comment: the holder at 48.7–48.9 m is at or beyond `INFIELD_R` and throws to second.

## Verification

- Reproduced plays 58, 73, 86, 89 with `trace_play` and 89 with `throw_choices_play` (code equal to `702faed`): events and times match the note (58: LF release 6.469 s, 2B catch 9.302 s; 89: touch 3.144 s, p 0.375 → 0.266).
- Throwaway copy (outside the repository) with env knobs for the pivot gate, the any-base relay line limit and the no-play radius, built through the job queue; results above.
- Read `analyse.py` and the probe patch; the hooks read only. I did not re-run them, so the 300-game run's neutrality is not independently confirmed.

**Not done:** the play 97 radius mutation; the reach probe for play 86; the 300-game recount for P1-1; the relay-route trace for P1-2.

## Resolution

Open.
