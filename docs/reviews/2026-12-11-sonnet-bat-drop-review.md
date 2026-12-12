# Review: bat release on contact and on ball four

Reviewer: Sonnet (medium), read-only. Range `19927067..HEAD` (a6421bad), `BbDirector.{cpp,h}` and `docs/player-visuals.md` §9.
Nothing in the sim, ball, runner or result changes: client playback only.

## Findings

No P1.

### P2

1. **A batter hit by a pitch still carries the bat to first.** The release fires only for a ball put in play (`bHitAway`) or ball four (`bWalk`: `pitch_call == 1 && balls == 3`). `pitch_call == 7` (hit by pitch) and a dropped third strike that sends the batter running get no `DropT`, so these batters trot away with the bat on the shoulder. That is the "bat goes with him" look this change removes, and a real player almost always drops the bat on a hit by pitch. Fix: add `pitch_call == 7` to the walk-style release (with a short toss, as for a walk). Defer the dropped third strike if it is more work.

2. **The grip does not release visually (unverified by eye).** At `DropT` the director swaps the drawn bat for `LooseBat`, and the hand pose keeps going. For a full swing, `PoseFigure` (the `Bn.bSwing && PlayTime > Bn.EndT` branch) still holds the finish pose for `BatHoldS`, then unwinds the hands to the shoulder, as if still gripping a bat that has left. For a walk, the hands stay at the `DropKnob` pose until the walk clip takes over. The bat starts exactly at the hands (`LooseBat(0)` gives `DropKnob`/`DropTip`, so there is no positional jump), but a closed grip on nothing for 0.3–0.5 s may look odd. The doc's "fading grip pose" is not implemented as a fade. I looked at no frames, so this needs an eyeball pass on saved plays 58 and 6 before it is called done.

### P3

3. **The loose bat vanishes when the reset starts.** The draw is gated on `!bReset`, and `bShowBat` is false during a reset, so the bat is hidden the moment the next-pitch walk begins, not left "on the dirt until reset" for the whole walk. That is a visible pop if the camera is on home. If a hit-away `EndT` plus the hold runs past `duration_s + HoldAfter`, the bat is still in the hand when the reset hides it.

4. **A walk toss by a left-handed batter in the top half crosses the plate.** `Landing.Y = ±152.4` is on the dugout side (`top` ⇒ third base). A lefty (box at +X) throws it 2.4 m across the front of the plate at about 1.2 m high, `X` 15–45 cm (in front of the plate, clear of the catcher and umpire). It works, but a real batter tosses it on his own side. Consider tossing to the batter's own side, or to the dugout side only when it is the same side as his box.

5. **`LooseBat` has no guard for a start below the floor.** `Flight` takes `sqrt(Vz² + 2g(Start.Z − Floor))`. A start with `Start.Z < Floor` and small `Vz` gives a NaN, and `Air / Flight` divides by zero. A finish pose that low is not expected, but one `FMath::Max(0, …)` is cheap.

6. **The doc is slightly off.** §9 says "the barrel turns down", but the code slerps the axis to a horizontal bat that keeps its heading (no spin, ends nearly flat). The doc also does not say that hit by pitch gets no release (see 1).

## Checked and fine

- **Grip and release continuity:** `LooseBat(0)` returns `DropKnob`/`DropTip` exactly (`Center = Start`, `Knob = Center − 0.64·Axis`), so the hit-away starts exactly at the recorded finish pose (`EndKnob`/`EndTip`) with no snap.
- **Math:** the flight time solves `Start.Z + Vz·t − g t²/2 = Floor`. The skip speed `g·Flight − Vz` is the impact speed, and the skip is 14% of it, with duration `2·Skip/g`. The rest height is the centre of mass of a bat resting on two different radii, and the logs agree: knob z 3.51, tip z 4.46, centre of mass at the landing spot (−18, 152.4) for play 58 and (20, −152.4) for play 6. There is no ground penetration in the plausible range of start tilts: I checked tilt against height at several points along the slerp for 60° and 90° starts.
- **Side and ground:** the hit-away lies in foul ground behind the box on the batter's side (`Landing.X = −18` is behind the plate, `|Y| = 152` is outside the box). The walk's `Side` follows `top` (away bats in top: third-base side, log confirmed `Y < 0` for play 6).
- **Unchanged plays:** no release for takes, swings and misses, foul tips (`pitch_call 5`), a foul where the batter stays within 0.5 m, the swing viewer or the swing strip (`bSwingViewer`/`bSwingStrip` skip it). Play 9 (control) has no `BB_BATDROP` lines.
- **Reset and seek:** `LooseBat` is a pure function of `PlayTime − DropT`, so pausing, seeking and replays need no history. `NoteBat` resets the note for each play, and `NextBatNote` carries no `DropT`, so the next batter is not affected. The `!bReset` guards in `PoseFigure` and `Tick` match.
- **Determinism and invariants:** client-only, no sim types touched. AGENTS.md invariants are not at risk.

## Verification

- Read the full diff and the surrounding `NoteBat`, `PoseFigure` and `Tick` code. No engine builds, sim runs or commits by me.
- Replays (queued job 788, built and run by the Coordinator): `sim/target/codex-probes/bat58.log` (59 `BB_BATDROP` lines, `walk=0`) and `bat6.log` (64 lines, `walk=1`), and `bat9.log` (none). In both, the bat settled by `dt ≈ 0.85 s` at the expected landing spot and rest heights.
- Not done: no frames or screenshots looked at, so the grip look, the toss path past the catcher and the reset pop are unconfirmed visually.

## Resolution

Hydrogen High built the corrected client (271392bd) and ran the three saved plays in queue job 788. The headless check passed. I inspected the rendered sequences at home. In 58 the runner pulls away and pumps his arms while the bat falls behind him. In 6 the bat clears the catcher, then settles to the visitors’ side. The batting pose already blends into locomotion over MotionBlendS (0.30 s). The swing pose does not stay fully weighted through BatHoldS when he starts moving. Keep this transition. There is no separate finger-opening animation.

Keep the dugout direction requested on play 6. The loose prop clears on reset so the next batter can carry the bat. A separate pickup is deferred. The text now describes the leveling motion. The sim supplies a regulation-length bat at hand height. Invalid below-ground poses are outside these checks.

A hit batter needs a separate reaction. No saved hit-by-pitch fixture was available. Leave it for a follow-up with that pose, and handle an uncaught third strike when the catcher simulation supports it. Neither is one of the two departures addressed here.
