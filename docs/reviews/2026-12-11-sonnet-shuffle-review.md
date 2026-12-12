# Review: first steps after contact (d01a9a2b..HEAD)

Reviewer: Sonnet, medium effort. Read-only: no builds, sim runs or commits. Scope: `BbDirector.{cpp,h}`, `client/check-first-steps.py`, `docs/player-visuals.md` (first-steps bullet), against AGENTS.md.

## Findings

**P1: none.** The change is client-only (no sim, physics, RNG or crate-graph effect), so invariants 1–6 are untouched and no metrics-ledger row is owed.

**P2: the regression check ends at 0.75 s, but the rule runs to first possession.**
`check-first-steps.py` examines only `0.16 <= t <= 0.75`. Logs go to 1.5 s, and that tail is where facing hands back to the old rules. In the new 60 fps log, 1B turns another 86°, SS 53° and RF 39° after 0.75 s. Per-frame turns there stay at or below 3.9°, so I saw no pop, but the script would not catch one. Extend the per-frame turn check (turn ≤ 0.6·step + ε) to the full 0–1.5 s window. Keep the distance and degree totals on the 0.75 s window.

**P2: the per-frame check restates the implementation.**
`turn <= 0.6*step + 0.01` is the same constant as `FieldTurnDegPerCm`, so it can only fail if `FixedTurn` breaks. The independent checks are the SS and 1B ones (old log: SS 64°, 1B 137° over the window; new: 3.9° and 67°). Say so in the script comment, or add a bound that does not reuse the constant, such as a peak per-frame turn of 5° or less at 60 fps. It is also tuned to one recording (7855/26), and the saved-play name is fixed in the script.

**P3: catch, throw and dive risk looks contained.**
- `bFirstMove` ends at `Catches[0].T`, so the throw side is unaffected.
- `bTurnWithSteps` still excludes `bSettle`, `Manual`, `In.bThrow` and any motion ≥ 5 with weight (dive, slide).
- The close-receiving yaw override is also untouched.
- Because `bSettle` can start up to 0.15 s before the catch, the step-limited turn drops out for that final stretch and the eased 12/s turn takes over. In the log there is no jump around the SS catch (`BB_CATCH` at about 0.7 s of play; per-frame turn ≤ 3 deg).
- Residual: nothing exercises a diving or throwing backup. Only one popup is covered.

**P3: broader effect of `PendingAfterS` 0.3 → 0.15.**
This constant also moves when every pending fielder (not only 3–9) starts facing his catch spot. The doc line says "from 0.15 s", which is correct, but the change is wider than the title suggests. It looks intended.

**P3: no cutoff when nobody takes the ball.**
If `Catches` is empty and `dead_s < 0` (ball never fielded or a rolling ball), `bFirstMove` stays true for the whole play. Fielders then turn only with their steps. That reads naturally for the case seen, but pitcher and catcher (positions 1–2) are excluded by design and not tested.

**Do backups and infielders turn naturally?**
Yes on this recording. The shortstop (pending) barely moves and now turns 3.9° over the window, against 64° before. The first baseman opens 67°, not 137°. The outfielders open with their steps, with peaks of 2.6–3.9° per frame, with no snap.

## Verification

- `popup-old.log`: `check-first-steps.py` fails ("First baseman failed to open", 1B turn 137°), as intended for the old playback.
- `popup60.log` (60 fps, 630 rows, 90 per position, to 1.48 s): the script passes for positions 3–9. Distance/turn/peak: 3: 115 cm/67°/3.3; 4: 124/63/3.6; 5: 125/70/3.9; 6: 9.6/3.9/1.3; 7: 0.3/0/0; 8: 104/39/2.6; 9: 126/60/3.2.
- Transitions through 1.5 s: the largest per-frame turn is 3.9° (old log: 25.8°), and the SS gait goes 0→4→2 smoothly as speed rises after 0.65 s. A 30 fps log was not available to me, so I only read the script's frame-count thresholds (≥ 14 frames in the window, which 30 fps meets).
- No builds or sim runs by me.

## Resolution

Extended the check through the full 1.5 s trace, retaining the shortstop and first baseman totals through 0.75 s. The new checks cover stationary turns and angular speed independently of the distance multiplier. Queue job 786 also covered the popup at 30 fps and the 67906/31 relay at 60 fps. Both release errors stayed within 3 mm.

The log records the approach, not the handoff at the catch. The saved shortstop catch actually occurs at play time 6.54 s. Its glove error is zero in the 60 fps log. The close receiving override begins up to 0.45 s before the catch and continues up to 0.15 s afterward. No diving backup was tested. The earlier pending read for the battery is documented. Keep the turn limit until the ball is held or dead even if nobody reaches it.
