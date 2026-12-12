# Review: full throw plants the front leg as the fielder slows (d50ab698..HEAD)

Reviewer: Sonnet 5.5, medium. Scope: `BbDirector.cpp` (the plant, the two log lines), `client/check-field-throws.py`, `docs/player-visuals.md` §10, AGENTS.md. Client-only change; no build or sim run by me. I compared `sim/target/codex-probes/after.log` (old) with `knee60.log` (new): saved play 67906/31, two full throws (0x185 third baseman, 0x184 second baseman), `quick=0.00`, 57 `BB_FIELDTHROW` samples each at 60 fps. I also ran `check-field-throws.py` on `knee60.log`; it passes (lead 11.7 and 11.7 cm, follow-through 22.0 and 21.8 cm).

## Findings

**P1. None.** The knee flicker the change targets is gone and the release did not move (see "Checked").

**P2. The plant also changes 0x184 well before and after the plant, and the doc does not say so.** The leg weight is `max(St.Lower, Throw·(1−Quick)·Plant)`, and `Plant` is above zero from 3 m/s down. So a man walking at 1.4 m/s already gets about half the throw stride legs. For 0x184 (moving 141 cm/s at −0.45 s, 24–50 cm/s through the plant, 130 cm/s again by +0.45 s) the front knee differs from the old run in these windows:

| t (s) | knee old | knee new | leg weight new |
|---|---|---|---|
| −0.30 | 78° | 109° | 1.00 |
| −0.20 | 79° | 103° | 1.00 |
| −0.10 | 73° | 84° | 1.00 |
| 0.00 (release) | 86.9° | 86.9° | 1.00 |
| +0.15 | 51° | 85° | 0.95 |
| +0.30 | 23° | 79° | 0.85 |
| +0.45 | 52° | 50° | 0.12 |

He keeps the stride knee bent about 80° while he is already moving at 0.9–1.2 m/s after the throw, where before he straightened into the walk. The log has no foot-position field for the moving case, so I cannot say whether the planted foot slides. `front_short_cm` is 0.0 throughout, but it only measures the ankle's shortfall from the ground, not travel. This needs an eye on the frame strip (client-check skill) for 0x184 from +0.15 to +0.45 s: a man stepping off after the throw with a bent knee under a moving body can look like skating. If it does, start the plant ramp lower than 3 m/s (the lower edge is a bare `60.f` and the upper is `SettleMaxCmps`; both are choices that the doc states only as "3 to 0.6 m/s").

**P2. Regression coverage guards the lock, not the flicker.** The new check requires the front knee to stay at or above 10° from −0.14 to +0.05 s and `front_short_cm` ≤ 0.5. That catches the old lock (3.9°) but not a smaller one: a drop of 20° in one frame that lands at 12° would pass. The old 0x185 trace had that shape (24.3 → 3.9 in one frame). A frame-to-frame limit (say no step over 8° between −0.14 and +0.12 s) is the same symptom stated directly. The log now carries `legs` and `speed_cmps`, which the check does not read. Only one play and two throws exercise it, both full throws by men who stop; a running throw (Plant = 0 above 3 m/s), a staged throw (`!In.bStaged` skips it) and a quick throw (`1−Quick` = 0) are unchanged by construction in the code, and I confirmed that by reading it, but nothing in the repo would show it if a later edit changed one.

**P3. A smaller knee wobble remains on 0x185 after release.** 46.9 → 43.9 → 44.6 → 47.2° at 0.017–0.067 s (−3.0 then +2.6° per frame). Small next to the old 20° steps, and it is probably the clip's own motion, but it is the only step over 2° in the plant window now.

**P3. The knee drop at −0.38 to −0.32 s on 0x185 is unchanged.** It falls 14, 15, 18 and 15° per frame (139.8° at −0.45 to 73° at −0.30), while the leg weight goes 0.87 → 0.60. Old and new numbers match to 0.1°, so the plant neither caused nor fixed it. It is before the window the new check looks at (−0.14 on), so if it reads as a flicker on screen nothing watches it. The leg weight is also a V (1.0 → 0.60 → 1.0): `St.Lower` is falling at 4/s while `Plant` is still small, and the two cross.

**P3. Lead at release on 0x185 rose from 9.5 to 11.7 cm, and 0x184's follow-through from 18.3 to 21.8 cm.** The trunk is built on the legs' hips, so changing the legs changes the lean. It is in the right direction and the ≥ 7 cm floor still holds, but "without changing other motions" is not strictly true of the trunk. The doc could say it.

**P3. A one-frame jump of 3.4 cm in the shoulder lead at −0.016 s on both men** (was 4.7 cm on 0x185 before). It is the step between the −0.04 and 0.00 throw keys, noted in the previous review, not caused here.

**P3. Small items.** `BB_LETGO`'s `lower=` now prints `Coded->LowerWeight`, not `St.Lower`; nothing in the repo parses it, but the number means something different now (0x185 read 0.40 before and reads 1.00 now), so anyone comparing old and new logs should know. The plant ramp uses two bare numbers (`60.f`, and the same `60.f` in the `St.Lower` line) instead of one named setting.

## Checked, no finding

- **Release.** `BB_LETGO` `hand_off` is 0.1 cm (0x185) and 0.3 cm (0x184), against 0.2 and 0.3 before; the hand point in his frame is identical. Invariant 4 holds.
- **Knee through the plant.** 0x185 reads 44 → 47° from −0.12 to +0.12 s with no step over 3°; before, 24 → 3.9 → 18 → 24 → 3.9 → 10 → 18. Front ankle shortfall is 0.0 cm in every sample (was up to 2.2). 0x184 is 84–87° from −0.12 to +0.07 s and steps no more than 0.8°.
- **Transitions around the plant.** The leg weight reaches 1.00 by −0.116 s on 0x185 (speed 69 cm/s) and stays there, so the switch to idle at 60 cm/s no longer happens under a loaded leg. On 0x184 the weight rises smoothly 0.54 → 0.95 over −0.37 to −0.32 s (+8 to +12° per frame knee, a ramp not a jump). After release it falls 0.97 → 0.12 as he starts walking; no knee step over 5° after +0.07 s.
- **Staged, running, quick throws.** By construction unchanged: `!In.bStaged` skips staged; `Plant` is 0 above 3 m/s; `(1−Quick)` is 0 for snap throws. A partial blend with `Quick` between 0 and 1 gets a part of the plant, as the doc says of the knee ("keep their normal leg blend" is true only at the ends).
- **Doc and check agree.** The doc says "3 to 0.6 m/s" and the code has 300 and 60 cm/s. The check's window (−0.14 to +0.05 s, first sample ≤ −0.10, last ≥ +0.02) is consistent with 60 fps sampling, and it fails on the old log's values as the comment says (3.9 < 10).

## Verification

Read-only: front knee, lead, ankle shortfall, leg weight and speed at every sample from −0.45 to +0.48 s for both throws in both logs; step sizes between consecutive samples; `BB_LETGO` for both; `check-field-throws.py` on `knee60.log` (passes). Code read around `BbDirector.cpp:3420–3430` and `3745–3780` for the other throw kinds. No build, sim run or commit by me; I did not look at a frame strip, so the foot-slide question under the first P2 is open.

## Resolution

The first P2 led to a narrower plant. The extra leg weight now loads during the stride and starts fading at release, reaching zero after 0.25 s. The regression checks that the second baseman returns to his walking animation by +0.30 s. The test measures pose and blend, not world-space shoe travel.

The second P2 is covered by a time-scaled bound on adjacent knee angles in addition to the lock and ankle tests. The standing threshold and leg blend duration now have shared names. The spec explains partial feeds, trunk motion and the logged weight. The gait switches to idle below 40 cm/s. The 60 cm/s threshold is for blending the legs.

The rapid rise from the ground ball and the shoulder acceleration predate this change. Leave those for visual review. A few degrees of knee movement through follow-through is consistent with stepping into the throw. Running, staged and pure snap throws were checked by code inspection only.

Hydrogen High ran the final build in queue job 784. At 60 and 30 fps both throws passed. At +0.30 s the second baseman was back at 23.2° with zero throw leg weight in both runs. The third baseman's largest knee step during the checked plant at 60 fps fell from 20.4° to 3.7°. Both the original lock and the first patch's extended plant failed the updated checks as expected.
