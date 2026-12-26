# The lefty/righty gap, measured again

*Later (#831): the strikeouts are fixed and the batted balls counted, in [this note](2026-12-25-same-side-reads.md). It also corrects cause 2 below: more ground balls against his own hand is right.*

**In short.** A big-league hitter does clearly better against a pitcher of the other hand. In our
game he gains almost nothing on average (#818): 3 points of wOBA, give or take 4, where the majors have 29. Mistakes hide
each other. Against his own hand he strikes out more often, as he should, but by two and a half times the
real amount. He also gets more hits when he does put the ball in play, which is backwards, and walks
don't lean to the other hand as they should. So the November lead ("twice the real size") is still true for
strikeouts and wrong for the whole gap. The average doesn't say what a manager could gain from single late-game choices. That
was not measured. But he would be playing on a strikeout gap that is far too big and on hits that go the
wrong way, so #819 should wait for the fix below (#831).

## Our game and the major leagues, counted the same way

Our game: every plate appearance of the first 45 calendar days, about 600 games, of three new 30-club leagues on
the normal 162-game schedule (seeds 1 to 3, main `9f6ecc18`), and as a second sample the games of their
farm clubs. Major leagues: the
[Retrosheet](https://www.retrosheet.org/game.htm) event files of
[2022](https://www.retrosheet.org/events/2022eve.zip), [2023](https://www.retrosheet.org/events/2023eve.zip)
and [2024](https://www.retrosheet.org/events/2024eve.zip). Hitters listed as left or right that season (a man
listed as a switch hitter one year can count in another), no pitchers at bat. A plate appearance goes to the
pitcher who finishes it, also when he comes in halfway. There is one rare exception in our leagues: when the
pitchers change in a hitter's count (2–0, 2–1 or any three balls) and he walks, the walk counts for the pitcher
who left, as in the scoring rules. Apart from that the counting and the hitting weights (FanGraphs' usual ones)
are the same for all three, and wOBA and OPS are
defined as in `bb_stats::rates`.

Each number is **other hand minus same hand**, so a plus is what the hitter gains. Each hitter is
compared with himself, and left- and right-handed hitters count equally, so it matters less who plays
against whom. For the majors, ± is one standard error from resampling the hitters. For our leagues it
comes from the spread between the three leagues, because hitters in one league share its pitchers.

| Other hand minus same hand | Majors 2022–2024 | Our leagues | Our farm clubs |
|:---|:---|:---|:---|
| Plate appearances | 489,043 | 116,889 | 47,032 |
| Strikeouts, points of K% | −1.7 ± 0.2 | **−4.4 ± 0.3** | −4.9 ± 0.5 |
| Walks, points of BB% | +1.6 ± 0.1 | **−0.9 ± 0.2** | −0.5 ± 0.1 |
| Home runs, points of HR/PA | +0.76 ± 0.06 | **+0.19 ± 0.08** | +0.33 ± 0.17 |
| Hits on balls in play (BABIP) | +.007 ± .002 | **−.016 ± .002** | −.019 ± .012 |
| OPS | +.077 ± .005 | **+.008 ± .011** | +.025 ± .030 |
| wOBA | +.029 ± .002 | **+.003 ± .004** | +.008 ± .011 |

The whole gap is the wOBA row. Three leagues are few, so these margins are rough themselves. In the big
leagues ours is clearly below the real one. The farm clubs point the same way but are too uncertain to
settle it alone, and they come from the same three seeds. The project's own target is +.015 to +.045
(calibration-targets §5.2), and the major-league number falls in the middle of it.

| Our leagues one by one | Strikeouts | Walks | BABIP | wOBA | Farm: strikeouts | Farm: wOBA |
|:---|:---|:---|:---|:---|:---|:---|
| Seed 1 | −5.1 | −0.7 | −.012 | +.010 | −5.8 | +.029 |
| Seed 2 | −3.9 | −1.2 | −.017 | −.004 | −4.0 | −.007 |
| Seed 3 | −4.3 | −0.7 | −.020 | +.002 | −5.0 | +.002 |

874 of our hitters and 801 major leaguers batted against both hands (865 and 780 for BABIP: a hitter
counts for a rate only if he has it against both).

The four pairings as they come, with nothing evened out:

| Pitcher / hitter | Majors: PA | K% | BB% | HR% | BABIP | wOBA | Ours: PA | K% | BB% | HR% | BABIP | wOBA |
|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|
| R / R | 215,485 | 23.1 | 7.3 | 3.0 | .292 | .306 | 54,245 | 24.1 | 8.4 | 3.2 | .293 | .308 |
| L / L | 39,911 | 23.8 | 8.0 | 2.3 | .292 | .295 | 11,070 | 24.4 | 9.1 | 3.0 | .273 | .293 |
| R / L | 142,812 | 22.2 | 9.6 | 3.2 | .292 | .321 | 30,874 | 20.1 | 7.9 | 3.0 | .259 | .293 |
| L / R | 90,835 | 22.4 | 8.5 | 3.2 | .301 | .322 | 20,700 | 19.5 | 8.0 | 3.5 | .275 | .314 |

**How good are the comparisons?** The November note compared our games with a
[published table](https://mlbanalytic.com/articles/platoon-splits-explained.html) of 2000–2025 that
counts players and matchups differently ([sources](2026-11-14-sources.md)). That table has K 18.6%
with the advantage and 20.1% without, walks 9.7% and 7.4%, and OPS 56 points apart. Our own count
of 2022–2024 agrees with it (raw gaps: K −0.9, walks +1.7, OPS +47 points), and is now the better
yardstick because the method is the same on both sides. It does not adjust for how good the left-handed
and right-handed pitchers a hitter faced were. The reviewer of PR #822 did that for the majors and got nearly
the same (strikeouts −2.0, walks +1.9, BABIP +.009, wOBA +.032).

## What causes it

12,000 plate appearances for each pairing with average players, who differ only in their hands
(`--example platoon -- 12000 11 <change>`). Each row takes one thing out of the game.

| Average players | K% same, other | Gap | On the ground: same, other | Launch angle: same, other |
|:---|:---|:---|:---|:---|
| As it is | 21.8, 17.6 | 4.2 | 57.8%, 52.5% | 2.8°, 7.0° |
| No pitch moves sideways | 18.5, 16.8 | 1.7 | 53.5%, 51.0% | 5.8°, 7.6° |
| Released over the middle of the rubber | 20.7, 17.8 | 2.9 | 56.5%, 53.3% | 3.6°, 6.4° |
| Both | 17.3, 16.9 | 0.4 | 52.3%, 52.3% | 7.0°, 6.6° |

"No pitch moves sideways" also gives the changeup more drop or rise, and the middle release is also about 20 cm
higher, so each row changes more than one thing.

(One standard error is about 0.4 points for a strikeout gap and 0.6 for a ground-ball gap.)

1. **Strikeouts.** The gap comes from where the ball is let go and how it moves sideways, as it should,
   but the batter pays too much for it. It is not mainly the breaking ball: in the zone he meets 76% of fastballs
   from his own side and 82% from the other, with much smaller differences on the other pitches (`platoon_diag 1500 3`).
   **The November cause is gone.** Then most of it came from the eyes falling behind the ball
   (`pursuit_limit`). Taking that limit away now changes nothing (4.3 → 4.1 points). Removing the
   batter's error about how a pitcher's ball moves takes the gap from 4.3 to 2.4.
2. **Hits on balls in play: a likely part, not measured.** Against his own hand he hits the ball just as hard (88 mph
   both ways) but lower, with 5 more ground balls in each 100 balls in play. In our game a ground ball is a hit 24% of the
   time and a fly ball only 7% (13% in the majors), so hitting it lower can earn more hits. If every extra
   ground ball took the place of a fly ball, that would be worth about .009 of the .016. That is a what-if and not a
   measurement: we counted only ground balls against everything else, with average players, and line drives and
   pop-ups change too. How much of the gap the mix makes, and how much comes from different hit rates within each
   kind of ball, is open.
3. **Walks.** The pitcher picks his pitch by the count alone (`bb_game::pa::choose_pitch_told`) and
   throws the same mix, to mirrored spots, whichever side the batter stands on. Nothing makes him more
   careful with a hitter of the other hand. With average players walks don't differ. In the leagues
   they even lean slightly the wrong way, and why is not traced.

## What would fix it

1. **Strikeouts first.** The cause is known best. Cut what sideways movement costs a batter from his own
   side by more than half, starting with his error about how the ball moves (`ModelError`), and check
   fastballs from the same side first. Aim for 1.5 to 2 points.
2. **Walks:** a pitch mix and targets that depend on the batter's side, from major-league usage.
3. **Hits on balls in play: measure before changing anything.** Count the share and the hit rate of all four
   kinds of batted ball (ground balls, line drives, flies, pop-ups), same hand and other hand, on the league balls
   and with the hitter weights used here. More hits on fly balls (.07 against .13) is needed anyway. What it
   would do to this gap isn't known until then.

Before #819 is built, also try some realistic late-game choices with and without the matchup, to see
what a manager gains from them.

After each step, run the two commands below again. The gap is right when wOBA is between +.015 and
+.045 and strikeouts and walks are each within a point of the majors.

## How to run it again

```bash
python3 -I analysis/retrosheet/platoon_gap.py <folder with the 2022 files> <2023> <2024>
cd sim && cargo run --release --locked -p bb_league --example platoon_gap -- 45 1 > gap1.csv   # about 35 minutes on 4 cores, for each seed
python3 -I ../analysis/retrosheet/platoon_gap.py big gap1.csv gap2.csv gap3.csv
```

The information used here was obtained free of charge from and is copyrighted by Retrosheet.
Interested parties may contact Retrosheet at "www.retrosheet.org".
