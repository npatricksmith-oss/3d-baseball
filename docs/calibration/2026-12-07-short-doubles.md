# Short doubles: outfielders start at MLB's spots (2026-12-07)

Owner Q122 A gave this thread the doubles finding of [held runner gap](2026-12-07-held-runner-gap-liners.md) §4
(branch `claude/project-thread-gnvdcd`): half of the sim's doubles are fielded 115 m or deeper (MLB 12-15%),
almost none short of 95 m (MLB 43-45%). Find the cause with a source; no batting change.

**Result.** The outfielders stood 2-4 degrees too close to the foul lines (290 ft / ±30° for every batter).
MLB's league-average spots (Baseball Savant 2024, already measured in
[outfield positioning](2026-12-07-outfield-positioning.md)) leave the corners more open. With them, balls
down the lines become doubles at about MLB's rate, and the share of doubles fielded at the wall falls.
Built on branch `claude/project-thread-g6pnrh`. The rest of the gap is batting spray (too few balls to the
lines) and the outfielder's early pickup (below, §5).

## 1. Where MLB's short doubles go

MLB 2024 doubles (Savant BIP CSVs, as in [fly-ball hits](2026-12-07-fly-ball-hits.md); `analysis/statcast/mlb_doubles_by_depth.py`):

| Fielded | Share | GB / LD / FB | 30° or more from centre |
|---|---|---|---|
| under 80 m | 20% | 44 / 40 / 13% | 90% |
| 80-95 m | 23% | 27 / 62 / 10% | 81% |
| 95-115 m | 42% | 7 / 77 / 16% | 49% |
| 115 m+ | 15% | 0 / 73 / 26% | 6% |

Short doubles are grounders and liners down the lines, into the corner.

Check of the hit point: for liners, Savant's hit coordinates lie past the carry by a median 12 m on singles,
and by 0-2 m on outs. So they are where the ball was fielded, not where it landed.

## 2. Sim against MLB by type and direction (main, 1,200 games, `examples/bip_double_probe`)

Doubles per ball in play (`analysis/statcast/doubles_by_direction.py`; MLB direction = fielded point,
sim = landing point; MLB hits fielded past 46° kept in the line band, review P2-1 — the first version
dropped them and with them 17% of MLB's doubles):

| | MLB share of BIP | sim | MLB 2B per BIP | sim |
|---|---|---|---|---|
| GB line (≥30°) | .173 | .103 | .063 | .020 |
| LD line | .074 | .058 | .327 | .189 |
| LD mid (15-30°) | .077 | .066 | .151 | .239 |
| LD centre | .082 | .062 | .128 | .170 |

Two parts: too few balls go down the lines (batting spray, known: [fly-ball hits](2026-12-07-fly-ball-hits.md),
pitcher-ground-balls §7), and those that do become doubles less often, while balls in the gaps become
doubles too often.

At the same place: line liners landing 50-65 m are fielded at the same depth in both (median 80 m MLB,
78 m sim), but MLB makes 24% doubles, the sim 5%. Sim timing (`examples/batter_race_probe`, bases
empty): the outfielder has those balls at 3.2 s (90% by 4.1 s) and releases at 4.4 s; the batter is at
first at 4.5 s and needs 8.2 s to reach second, so a double needs the outfielder to secure at about 5 s.
The sim's few doubles there were secured at 5.15 s.

## 3. Cause: start spots

The sim's corner outfielders stood at 290 ft, ±30°, for both batter sides. Savant 2024 league average
(per-batter positions, PA-weighted): vs RHB LF 302.7 ft / -26.2°, CF 322.5 / +1.7, RF 291.2 / +28.1;
vs LHB 290.2 / -28.8, 320.9 / -2.1, 300.8 / +25.8. The pull-side corner man is deeper and 3-4° farther from
the line; the opposite-side one is 1-2° off the line. A ball down the line is then a longer run.

Trial with these spots (patch `patches/2026-12-07-of-spots-by-hand.patch`, 600 games):

Line liners (10-25°), extra-base hits per ball by carry (`analysis/statcast/liner_xbh_by_carry.py`):

| carry | MLB | sim old spots | sim MLB spots |
|---|---|---|---|
| 30-50 m | .15 | .02 | .12 |
| 50-65 m | .35 | .06 | .23 |
| 65-80 m | .35 | .21 | .40 |
| 80-95 m | .36 | .35 | .46 |
| 95-110 m | .44 | .21 | .35 |

Doubles per BIP by direction: GB line .020 → .055 (MLB .063), LD line .189 → .331 (.327), LD mid .239 → .159
(.151), LD centre .170 → .149 (.128). All doubles per BIP .056 → .057 (MLB .070, review P2-1). The review's
new seeds (2000-2599) give the same picture.

Doubles by fielded depth:

| | <80 m | 80-95 | 95-105 | 105-115 | 115+ |
|---|---|---|---|---|---|
| MLB | .20 | .23 | .22 | .20 | .15 |
| sim old spots | .05 | .07 | .21 | .19 | .48 |
| sim MLB spots | .05 | .16 | .31 | .12 | .35 |

At the lines the sim now matches MLB. The sim still makes about 15% too few doubles (.057-.059 against
.070): too few balls go to the lines (spray, batting code). Line liners landing 80-95 m now fall in more
often than in MLB (.62 against .49), near the corner man's depth; the sim's spray differs from MLB's, and
MLB's spots fit MLB's spray, so this is not a reason to move the spots. Per-batter shading is small (depth sd 3-5 ft, 1-1.5°) and is not modelled. MLB
outfielders also move with runners and outs; not modelled (one table by batter side).

## 4. Build

`play::SAVANT_OUTFIELD_RHB` / `_LHB`, used by `home_positions_for` (agent-models §5.9, alignment list).
Tests: the hand-conversion test now checks the outfield spots; three lab tests had balls aimed at the old
spots (re-aimed to keep their distances); the frozen plays of `tests/throw_choices.rs` replay with the old
spots (`LiveInput::of_home`, `None` in games), since they were frozen with them and test infield jobs.

Standard run (300 games each, before main `4df987f` + docs → after):

| | seed 0 | seed 1000 |
|---|---|---|
| runs/team-game | 4.01 → 3.75 | 3.85 → 3.86 |
| K% / BB% | 19.2 / 12.0 → 19.0 / 12.0 | 19.2 / 12.1 → 19.1 / 12.0 |
| HR/PA | 2.38 → 2.23% | 2.19 → 2.24% |
| GB / LD / FB hit | .284 / .651 / .085 → .278 / .629 / .082 | .287 / .632 / .082 → .285 / .621 / .090 |

MLB 2024 LD hit is .628 (not sim-cli's .68: fly-ball hits note). Review seeds 2000 and 3000: runs 3.85 → 3.84,
3.97 → 3.80; mean change over four sets about −0.11.

Where the runs go (review P2-2): all three outfielders now stand nearer the gaps, and deep balls into the
gaps (95-125 m, 15-30°) fall in .17 of the time (MLB .24; before .29). Mid liners 110-125 m give extra
bases .57 (MLB .81). Before, the gaps were a little too open and the lines far too closed, and the two
errors offset. The fault is the known excess of deep catches ([in and back](2026-12-07-outfield-in-and-back.md):
straight back +9 points over the Statcast grid, deep +14), now exposed.

Runner rates (`runner_rates`, 600 games from seed 0): batter out stretching 0.091 → 0.062 per team-game (MLB 0.058);
first to third on a single 19.9 → 22.7% (MLB 31.7); first to home on a double 36.9 → 26.2% (MLB 38.1), by outs
26/22/54 → 13/15/41%.

## 5. Open: the race home on short doubles

First to home on a double falls because more doubles are now short ones. By where the double is fielded
(`double_race_probe`, 600 games, runner on first only; share, scored):

| 0-1 out | <80 m | 80-95 | 95-105 | 105-115 | 115+ |
|---|---|---|---|---|---|
| MLB | 20%, 18% | 23%, 27% | 20%, 31% | 21%, 38% | 15%, 35% |
| old spots | 1%, 0 | 2%, 0 | 23%, 16% | 21%, 20% | 52%, 29% |
| MLB spots | 3%, 0 | 11%, 0 | 32%, 13% | 10%, 5% | 43%, 28% |

On doubles fielded short of 105 m the runner from first scores about half as often as in MLB (samples small).
Review seeds 2000-2599: 42.4% → 25.8% (MLB 38.1), two out 63 → 39% (MLB 52). On doubles fielded 80-105 m the
outfielder has the ball at about 5.2 s and lets it go at 6.2 s, the relay man has it at 8.1-8.4 s; the
runner at third at 7.3 s stops. Owner merged anyway (2026-12-08) and asked for this fix next.
This is the same early pickup: on singles fielded 60-95 m the sim outfielder secures at 3.0-3.1 s, MLB video
3.54 s ([OF throw video](2026-12-02-of-throw-video.md) §1; Q88 found it on grounders, the ball's speed loss on
the grass). Next lead: time MLB outfielders' pickups on corner doubles from highlight video
(`analysis/video/find_double_clips.py` on branch gnvdcd), then compare with the ball's pace on the grass.
