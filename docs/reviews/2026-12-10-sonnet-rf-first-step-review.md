# Review: outfielder turns with his first steps (cbb2a086..HEAD)

Reviewer: Sonnet 5.5 (medium effort; no Unreal launched or built). Scope: `client/Source/BaseballClient/BbDirector.{cpp,h}` and `docs/player-visuals.md`, one commit (`cfacf665`).

## Verdict

No blocking problem. The change does what it says: a right fielder who is to take a batted ball now stands in his ready stance until his feet actually move, then opens his shoulders no faster than his steps allow. Four small findings (all P3); none needs the owner.

## Findings (most serious first)

### P3-1. Pausing mid-opening swaps his stepping clip

`bTurnWithSteps` picks the sidestep or back-step clip only when `Move.SizeSquared2D() > 1e-4` (`BbDirector.cpp:4051`). While paused, play time does not move, so `Move` is zero. The speed is held at its old value (`SimDt` is 0, so the `St.SpeedCm` update at line ~3336 is skipped). The gait then falls to the plain `else` and picks walk or jog from that stale speed. A fielder paused partway through the side-step phase (about 0.4 s long on 67906/10; see Verification) pops from the sidestep clip to the forward walk, while still facing sideways. The runner's lead (`bShuffle`) has the same shape, so this is not new, but this change makes it reachable for outfielders on every fly ball. Fix: keep the last gait while `SimDt` is 0.

### P3-2. A jog clip is played while he is still turned about 70° off his heading

The sidestep/back-step choice is limited to `St.SpeedCm < 250.f`. Above 2.5 m/s the plain jog clip plays whatever the facing. In my model of 67906/10 the figure is still 72° off his line at 2.6 m/s and 34° off at 3.6 m/s, so about 0.3 s of forward jog while facing sideways. I could not look at frames (Unreal is off limits), so I cannot say whether it reads as a slide. If the owner sees a skate on the first step, raise the cap or use the turn bound's remaining angle instead of a speed.

### P3-3. A catch taken from a stand-still still turns at the old fast rate

`bSettle` (catch within the last 0.45 s, under 3 m/s) is excluded from the new turn bound and faces the ball at the quick rate. A fielder who has not moved, with the ball arriving from behind his ready facing, turns on the spot in the last 0.45 s. It is the same kind of pivot, but late and rare: a fielder who is planted at the catch is usually one who stood still because the ball came near him, and the ball then comes from the plate side he already faces. No change asked; note it if the owner reports a late spin.

### P3-4. The outfield test is written twice

`Position >= 7 && Position <= 9` appears in `PoseFigure` and, inline with a bare `0.f` in place of `PendingAfterS`, in `Tick` (line ~5259). They must agree: if one drifts, the pending flag and the facing rule disagree. A small helper or a named constant would stop that. Also `OutfieldTurnDegPerCm` is documented as a playback setting; fine.

## Verification

- **Turn bound.** `FMath::FixedTurn(St.Yaw, EasedYaw, Move.Size2D() * 0.6)` limits the turn to 0.6° per cm of his own travel in that frame, which is 90° per 1.5 m as the header and doc say. Because `Move` is the distance moved in the frame, a pause gives 0, fast play gives more per frame, and slow motion gives less, so the bound holds on play time, not on wall time. A new play or a jump gives a large `Move`, but `WantYaw` is held in that case (speed is reset to 0 above 14 m/s), so nothing snaps. The wrap-around is handled by `FixedTurn`, and the eased value is only ever a shorter step toward the same target, so the bound never turns him the long way.
- **Motion and direction on saved play 67906/10.** I decoded the right fielder (agent 0x89) from `saved-plays/seed67906-play10-20261206-094051.timeline` through `libbb_ffi.so`, and ran the new rules on that track at 60 Hz (a script of mine outside the repo, approximating the director: speed filter, 0.4 m/s gate, ease, bound). The sim track is still for the first ~0.6 s of the sampled window (my contact is the first ball jump, so it is approximate), then creeps at 0.2–1.7 m/s heading −30° (toward center, away from the plate). He faces −150° (toward home plate) until 0.75 s, so the old swing toward his eventual catch at 0.3 s is gone. He then turns −150° → −135° → −104° → −61° → −21° → +14° → +43° → +54°, about 200° in 1.2 s, and ends within 1° of his heading by ~2.2 s. The turn runs one way and never reverses; the sim's own later change of heading from −30° to +50° (yield to center, resume) is followed, not exaggerated. Nobody pivots on the spot: the facing does not move while his speed is under 0.4 m/s.
- **Paused and staged frames.** `bOutfieldApproach` requires `!In.bStaged`, so staged and reset frames keep their own rules. A paused frame holds his facing (see P3-1 for the gait).
- **Priorities.** A dive (`Motion 5`) and a throw (`St.Motion == 4 && In.bThrow`) overwrite `WantYaw` later and are excluded from the bound; `bSettle` and a manual clip are excluded too. A throw to him (`bThrown` catch) never sets `bPending`. After the catch the pending flag ends and the old rules resume.
- **Docs.** The `docs/player-visuals.md` line matches the code (90° per 1.5 m, receiving pose faces the ball, other positions unchanged). It does not state the 0.4 m/s gate; optional.
- **Not done.** No build, no tests (the client has none for this), no frame pictures. The ledger needs no row (client-only).

## Resolution

P3-1 and P3-2 fixed in the review follow-up. A paused approach keeps its gait, and a moving fielder keeps the side or back step until he faces within 45° of his path. P3-4 fixed in eeed4e41. P3-3 deferred: squaring up just before receiving is intentional; check it separately if a late pivot is seen. Headless replay of the first half-second at 30/60/120 fps gave 5.8°/4.8°/4.4° of turn. The corrected motion still awaits an in-game watch.
