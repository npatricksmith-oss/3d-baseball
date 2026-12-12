# Swing strip review, 2026-12-12

Independent Codex review of `f5e1779a..92d08260`. No simulation changes.

## Findings

- **P2 — A checked swing can earn the batter first base.** In `ABbDirector::NotePitch` the first checked miss qualifies even on ball four or a hit by pitch. The rules can judge a braked swing a take (`pa.rs`), while the viewer can see a partial turn. Holding off reset does not stop the recorded jog. A pitch ending at 0.45 s sends the batter to first at 1.05 s (`timeline.rs`, award signal and reaction). A 0.365 s finish needs the strip through 1.12 s. At 6 m/s he can be 42 cm away, outside the 20 cm batting area in `PoseFigure`. The last screenshots can then lose the batter pose and its log. Skip awarded bases when selecting a miss for recovery.
- **P3 — A missing kind can pass silently.** At game end `Finish` exits normally even if one kind never occurred. Report which kinds went uncaptured so a caller can distinguish a partial set, especially if the output folder already has older shots.
- **P3 — The pre-roll camera can go overhead.** Before the first settle, `SwingStripAngle - 1` is −1 and selects the overhead fallback. The same occurs between sample times at very high frame rates. Keeping the angle at zero until the first request avoids an unnecessary cut. Captured angles themselves are correct in the probe.

## Verification

I traced the bat classification against the viewer, reset and game-end paths, and the pose logger. An independent float32 timing probe compared requests with the Cartesian product of 10 ms samples and four angles at 15, 60, 120 and 1,000 fps at 8× playback. A 1.115 s recovery endpoint gave 572 requests through 1.12 s. A 1.76 s endpoint gave 828 through 1.76 s. All requested views matched. The award case above is a timing example from the code, not an observed seed. No engine run or build in this review.

## Resolution

Fixed all three. The strip skips walks and hit-by-pitches, logs missing kinds at shutdown, and selects the current angle before advancing. The seed 7 checker requires all four kinds with matching poses and images.
