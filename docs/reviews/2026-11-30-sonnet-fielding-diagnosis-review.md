# Review: the fielding diagnosis of the owner's seed-58186 plays (Sonnet, 2026-11-30)

Subject: `docs/calibration/2026-11-30-fielding-decisions.md` at `074de9d`. Updated after the first commit with the P1-2 route trace and the P1-1 recount; the items not done are listed at the end.

## Findings

**P1-1. The pivot counts (note §2) leave out one-out plays such as play 89 itself.** The probe's PIVOT hook is gated on `self.st.outs < 2` *after* the pivot man's touch. The force out at second is already booked at the touch tick: in play 89 (one out before) `st.outs` is 2 at t = 3.144. So the note's 300 pivots are the zero-out-before cases only. **Recount** (my own hook, seeds 0–299, one record per play at the first tick after the touch, split by outs before the force):

| outs before the force | threw to first | held, chance 0.3 or more | held, 0.1–0.3 | held, 0.05–0.1 | held, under 0.05 | sum of held chances ≥ 0.05 |
|---|---|---|---|---|---|---|
| 0 | 198 | 11 | 17 | 15 | 47 | 8.1 |
| 1 (the inning-ending double play) | 280 | 18 | 30 | 17 | 92 | 12.9 |

The zero-out row matches the note's (207 thrown, 93 held, sum 9.7; the small differences come from my counting at the first tick only). The one-out row is the part the note missed: 65 held with a 5% or better chance and about 13 expected double plays, so the total is about **21 in 300 games, twice the note's "about 10"**. Direction and the owner's proposals stand; the size, and the comparison with MLB's 9.8% double-play rate, need the corrected figure. (The pivot counts need a one-out rerun in the worker's own harness if the note is kept as a record.)

**P1-2. The relay-route cause for plays 58 and 73 is incomplete: being 13 m off the line is necessary but not sufficient.** I printed the route inputs of the no-play throw (`throw_race(by, 2)`) for both plays (left fielder, id 6; relay man = shortstop, index 5, job Relay(3)):

| | play 58, at the release (6.469 s) | play 73, at the release (7.485 s) |
|---|---|---|
| relay man along / off the line to second | 45.7 m / 13.4 m | 45.3 m / 13.0 m |
| `men_in_throw`, `lined_in_throw(any_base)` at the 5 m limit | none, none | none, none |
| direct, via | direct 9.32 s, via ∞ → throw direct | direct 10.36 s, via ∞ |

So the note's account is right as far as it goes: the 5 m line test excludes him and the throw goes direct. But with the line limit raised to 20 m (throwaway copy), he is counted (`lined_any [5]`) and the route is still **direct**: at the release via = 9.77 s against direct 9.32 s (play 58), and via 10.79 s against direct 10.36 s (play 73). Through him is about 0.45 s *later at second* than the 82 m throw, because `throw_race` picks the route by time to the base (`v < d`). (Earlier ticks, 5.45 s and 6.57 s, showed `through true`, then it flips before the release.) Therefore the note's fix, "throw to the relay man when he is out for any base and short of second", is a **different rule** from the existing route test, not a widening of the line limit: it chooses the throw by what the cutoff is for (hold the runner, keep the ball in front) and not by the quickest ball to second, and it needs a rule for when with no play the quicker throw to second is still right. The owner's ruling ("definitely should have hit the cutoff man") covers that choice, but he should be told the throw through the shortstop is slower to second by about 0.45 s and what that is for. No outcome was changed by the line-limit knob alone, which is why my first run showed identical plays.

**P2-1. Play 89 gate: the mechanism is right, but the fix would not have produced the double play.** Confirmed: p at the touch tick is 0.266 and falls (0.261 at 3.16 s … 0.18 at 3.56 s); 0.375 the tick before. With the pivot gate at 0.25 he still does not throw (p is under 0.25 within two ticks of his set-up), which supports fix (a). With 0.1 he throws (released 3.877 s) and the ball is caught at first at 4.760 s against the runner at 4.677 s: **0.083 s late, the batter is safe.** So lowering the gate makes him throw and still no double play; only a quicker feed (fix c) could. The note's "costs nothing to try" holds, but "about 10 more double plays" assumes each estimated chance converts; here the estimate was right and the throw lost.

**P2-2. "A runner took the next base during the throw, about 1 a game" (§1) is an upper bound, not a cost.** The hook counts any runner with a BaseLeft after the release who later touches the next base, including runners already on their way (play 73's batter) who would have gone anyway. The note says so in a parenthesis, but the table's "Yes: extra bases" and "1 a game" read as the harm. A counterfactual run (same games, throw to the relay man) is needed to count bases the throw actually gave.

**P2-3. Play 86 (question 4) is not verified.** The trace has the ball passing about 7 m lateral of the second baseman's start (15, 43) at about 1.7 s, 1.2 s after contact; from an ideal start at his reaction time, a man at about 7 m/s plus dive reach is not obviously out of range. The note's claim holds only from his state after the wrong-way jump and the 0.99 s stop (needs about 4 m more, has about 2 m). I did not run my reach probe. Treat "by the game's physics no catch could reach" as true for that late state only; the likelier cause of the owner's "gives up too soon" is the early wrong read, which the note files as a "smaller point".

**P3-1. Backup table (§3).** Counts match the probe output (784 throws; P idle 442; nobody behind first 376; RF behind second 23). But the right fielder sent "behind the fielder" is 118 of 784 (15%), so the headline describes play 89, not the typical game. "Rarely changes an outcome" is asserted, not measured. The pitcher backing up first with a runner on first is the owner's comment on play 89; the usual convention has him back up third or home, so flag it as the owner's call.

**P3-2. §5 counts.** 3,258 / 256 / 119 use "first secured beyond 47.4 m" and the nearest ground approach within 4 s; reasonable, and the note says only 10 of 119 matter.

**P3-3.** Code line references check out (RACE_MIN_P 906/9085, no-play branch 9105, CUT_LINE_M 273, `lined_in_throw` 9298, backup tables 6634/6636, `relay_base` 5585). Play 97 (§4) reproduces from the code and the owner's comment: the holder at 48.7–48.9 m is at or beyond `INFIELD_R` and throws to second.

## Verification

- Reproduced plays 58, 73, 86, 89 with `trace_play` and 89 with `throw_choices_play` (code equal to `702faed`): events and times match the note (58: LF release 6.469 s, 2B catch 9.302 s; 89: touch 3.144 s, p 0.375 → 0.266).
- Throwaway copy (outside the repository) with env knobs for the pivot gate, the any-base relay line limit and the no-play radius, plus read-only prints of the no-play route inputs and of the pivot at its touch tick, built through the job queue; the 300-game recount (job 652, seeds 0–299, single thread) and the route trace results are above.
- Read `analyse.py` and the probe patch; the hooks read only. I did not re-run them, so the 300-game run's neutrality is not independently confirmed.

**Not done:** the play 97 radius mutation; the reach probe for play 86 (P2-3); a counterfactual for P2-2. The recount keys on the first tick after the touch and does not separate plays where the second out was not a force.

## Resolution

2026-11-30, Coordinator. Merged with the note. The note stays a dated record; its pivot counts (P1-1: about 21 double plays in 300 games, not 10) and its relay-route cause (P1-2: the route test picks the quicker ball to second, so the fix is a new rule, not a wider line limit) are corrected here and carried into the owner's questions Q76–Q79 and the fix job. P2-1 (a lower gate alone would not have turned play 89) and P2-3 (play 86's likelier cause is the wrong first read) go into the fix job's brief. P2-2, P3-1–P3-3 deferred: the fix job measures advances with a counterfactual run.
