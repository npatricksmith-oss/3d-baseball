# One slow-motion clip of Mookie Betts, and what the swing was changed to after it (2026-11-30)

**Status: a look at one clip, not measured MLB values.** The owner's rule is that references are things to look at and get in the ballpark of, never numbers to copy (PLAN D48). Everything below is what one worker read off one YouTube slow-motion clip by eye on 2026-11-30, then used to move some default numbers and some figure timings. There is no measurement behind any figure here: no frame counts, no scale, no camera calibration. The clip's slow-motion factor was not known (the earlier clips' timings rest on a guessed factor, ±40 %: [note 12](12-real-swing-on-the-figure.md) §Looked at). Do not cite these as what MLB hitters do. For measured values use [the Miami study](4-miami-study.md), [Welch](3-welch-1995.md), [OpenBiomechanics](6-openbiomechanics.md) and [the synthesis](swing-synthesis.md).

**The clip.** YouTube `YYC9aS60Q60`, Mookie Betts (a right-handed hitter), slow motion, seen from the pitcher's side (the 2026-11-27 note 12 also looked at it from there, for timing only). Compared on 2026-11-30, with a second look at the Konnor Griffin clip, when the owner asked for the swing to be checked against a real hitter (`observations.md` item A). The raw clip is not in the repository.

## What was read from it

Each line is a reading by eye, then the number it became (commit `821e293`, `work/base-swing-visuals`; the number is in the code and [agent-models §3.6](../../agent-models.md), the look in [player-visuals §9](../../player-visuals.md)).

| Reading | Became |
| :--- | :--- |
| In his stance the hands sit about upper-chest / shoulder height with room between the elbows and the ribs, the barrel standing steep. | `stance_knob = (+0.27 m, −0.24 m, 0.74·H)`, `stance_elev = 58°`, `stance_azim = −186°`; relaxed elbow poles. |
| The load gathers the hands back a little, not far. | launch pose `(+0.25, −0.27, 0.73·H)`, `50°`, `−214°`. |
| Coming into the slot the hands stay in front of the torso (they do not dive back into the rear armpit). | outward slot clearance, 0.07 m, bell-shaped. |
| A wide stride with a clean lift of the front foot, landing well out in front. | foot lift 22 cm; front foot 36 cm further forward (a 98 cm ankle-to-ankle base). **Not sourced beyond this eyeballing:** the repo's measured stride is shorter (42 % of height, about 78 cm at 1.85 m: [synthesis](swing-synthesis.md) line 31), and see the 2026-11-30 review's P2-1 for what the 98 cm did to the figure's leg. |
| After contact the hands come back round over the front shoulder on a tight arc, the barrel climbing to about 33° above level, the finish high. | `follow_start_s = 0.022`, `follow_mid_s = 0.125`, `follow_mid_elev = 33°`, `finish_knob = (−0.15, +0.24, 0.81·H)`, `finish_elev = −10°`. |
| The head stays down on the contact point for roughly 80 ms after contact before it lifts. | the eyes hold on the contact zone for 80 ms, then lift. |
| The back-tilt of the trunk at contact and through the extension. | 14–15° at contact, about 10° through extension (the figure's formulas; no number was measured). |

## What it does not say

- It gives no timing in real seconds (see above), so the 0.125 s and 0.022 s are the swing's own clock, set to look right.
- It was one hitter's swing, one pitch, one camera pair. A different hitter stands and finishes differently; the batters' variation is drawn in `StanceStyle::sample`, whose ranges are likewise a look, not a survey.
- Nobody counted frames. If the swing's look is ever to be argued from data, use the OpenBiomechanics swings ([note 12](12-real-swing-on-the-figure.md)) or the Miami study, not this clip.
