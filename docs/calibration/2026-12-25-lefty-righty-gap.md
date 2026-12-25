# The lefty/righty gap, measured again

**In short.** A big-league hitter does clearly better against a pitcher of the other hand. In our
game he gains almost nothing (#818): 3 points of wOBA, give or take 3, where the majors have 29. Mistakes hide
each other. Against his own hand he strikes out more often, as he should, but by two and a half times the
real amount. He also gets more hits when he does put the ball in play, which is backwards, and walks
don't lean to the other hand as they should. So the November lead ("twice the real size") is still true for
strikeouts and wrong for the whole gap. **A manager who plays the matchups in today's game would gain
almost nothing by it**, so #819 should wait for the fix below (#831).

## Our game and the major leagues, counted the same way

Our game: every plate appearance of the first 45 days, about 600 games, of three new 30-club leagues on
the normal 162-game schedule (seeds 1 to 3, main `9f6ecc18`), and as a second sample the games of their
farm clubs. Major leagues: the
[Retrosheet](https://www.retrosheet.org/game.htm) event files of
[2022](https://www.retrosheet.org/events/2022eve.zip), [2023](https://www.retrosheet.org/events/2023eve.zip)
and [2024](https://www.retrosheet.org/events/2024eve.zip). Hitters who never switch, no pitchers at bat. The
counting and the hitting weights (FanGraphs' usual ones) are the same for all three, and wOBA and OPS are
defined as in `bb_stats::rates`.

Each number is **other hand minus same hand**, so a plus is what the hitter gains. Each hitter is
compared with himself, and left- and right-handed hitters count equally, so it does not matter who
plays against whom. After ± is one standard error from resampling the hitters.

| Other hand minus same hand | Majors 2022–2024 | Our leagues | Our farm clubs |
|:---|:---|:---|:---|
| Plate appearances | 488,835 | 116,889 | 47,032 |
| Strikeouts, points of K% | −1.7 ± 0.2 | **−4.4 ± 0.3** | −5.0 ± 0.5 |
| Walks, points of BB% | +1.6 ± 0.1 | **−0.9 ± 0.2** | −0.5 ± 0.4 |
| Home runs, points of HR/PA | +0.76 ± 0.06 | **+0.19 ± 0.11** | +0.34 ± 0.16 |
| Hits on balls in play (BABIP) | +.007 ± .002 | **−.015 ± .004** | −.018 ± .008 |
| OPS | +.077 ± .005 | **+.009 ± .008** | +.026 ± .014 |
| wOBA | +.029 ± .002 | **+.003 ± .003** | +.008 ± .005 |

The whole gap is the wOBA row. Ours is about seven standard errors below the real one, and four at the
farm clubs. The project's own target is +.015 to +.045 (calibration-targets §5.2), and the
major-league number falls in the middle of it.

One league is not enough to see this. League by league the wOBA gap is +.010, −.004 and +.002, and at
the farm clubs +.029, −.007 and +.002, each ± .006 to .010. The strikeout gap is 3.9 to 5.8 points in all six.

The four pairings as they come, with nothing evened out:

| Pitcher / hitter | Majors: PA | K% | BB% | HR% | BABIP | wOBA | Ours: PA | K% | BB% | HR% | BABIP | wOBA |
|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|
| R / R | 215,490 | 23.1 | 7.3 | 3.0 | .292 | .306 | 54,245 | 24.1 | 8.4 | 3.2 | .293 | .308 |
| L / L | 39,840 | 23.8 | 8.0 | 2.3 | .291 | .294 | 11,070 | 24.4 | 9.1 | 3.0 | .273 | .293 |
| R / L | 142,670 | 22.2 | 9.6 | 3.2 | .292 | .321 | 30,874 | 20.1 | 7.9 | 3.0 | .259 | .293 |
| L / R | 90,835 | 22.4 | 8.5 | 3.2 | .301 | .322 | 20,700 | 19.5 | 8.0 | 3.5 | .275 | .314 |

**How good are the comparisons?** The November note compared our games with a
[published table](https://mlbanalytic.com/articles/platoon-splits-explained.html) of 2000–2025 that
counts players and matchups differently ([sources](2026-11-14-sources.md)). That table has K 18.6%
with the advantage and 20.1% without, walks 9.7% and 7.4%, and OPS 56 points apart. Our own count
of 2022–2024 agrees with it (raw gaps: K −0.9, walks +1.7, OPS +47 points), and is now the better
yardstick because the method is the same on both sides. What it does not do: it uses the event files as published,
and it does not adjust for how good the left-handed and right-handed pitchers a hitter faced were.
The errors count only which hitters are in the sample, not which pitchers, so they are a little too small.

## What causes it

12,000 plate appearances for each pairing with average players, who differ only in their hands
(`--example platoon -- 12000 11 <change>`). Each row takes one thing out of the game.

| Average players | K% same, other | Gap | On the ground: same, other | Launch angle: same, other |
|:---|:---|:---|:---|:---|
| As it is | 21.8, 17.6 | 4.2 | 57.8%, 52.5% | 2.8°, 7.0° |
| No pitch moves sideways | 18.5, 16.8 | 1.7 | 53.5%, 51.0% | 5.8°, 7.6° |
| Released over the middle of the rubber | 20.7, 17.8 | 2.9 | 56.5%, 53.3% | 3.6°, 6.4° |
| Both | 17.3, 16.9 | 0.4 | 52.3%, 52.3% | 7.0°, 6.6° |

(One standard error is about 0.4 points for a strikeout gap and 0.6 for a ground-ball gap.)

1. **Strikeouts.** The gap comes from where the ball is let go and how it moves sideways, as it should,
   but the batter pays too much for it. It is not mainly the breaking ball: in the zone he meets 76% of fastballs
   from his own side and 82% from the other, with much smaller differences on the other pitches (`platoon_diag 1500 3`).
   **The November cause is gone.** Then most of it came from the eyes falling behind the ball
   (`pursuit_limit`). Taking that limit away now changes nothing (4.3 → 4.1 points). Removing the
   batter's error about how a pitcher's ball moves takes the gap from 4.3 to 2.4.
2. **Hits on balls in play.** Against his own hand he hits the ball just as hard (88 mph both ways) but
   lower, with 5 points more ground balls. In our game a ground ball is a hit 24% of the time and a
   fly ball only 7% (13% in the majors), so hitting it lower earns *more* hits. That is the likely
   reason the sign is wrong. It follows from the two tables and was not tested by itself.
3. **Walks.** The pitcher picks his pitch by the count alone (`bb_game::pa::choose_pitch_told`) and
   throws the same mix, to mirrored spots, whichever side the batter stands on. Nothing makes him more
   careful with a hitter of the other hand. With average players walks don't differ. In the leagues
   they even lean slightly the wrong way, and why is not traced.

## What would fix it

In this order, because the ball-in-play mistake hides part of the strikeout one:

1. **Fly balls that fall in** (.07 against .13). With that right, ground balls stop being the better
   result, and the hits on balls in play should lean to the other hand.
2. **Strikeouts:** cut what sideways movement costs a batter from his own side by more than half, starting with his error about
   how the ball moves (`ModelError`), and check fastballs from the same side first. Aim for 1.5 to 2 points.
3. **Walks:** a pitch mix and targets that depend on the batter's side, from major-league usage.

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
