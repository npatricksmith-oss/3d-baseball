# Why hitters struck out too often against their own hand

**In short.** Against a pitcher of his own hand our hitter struck out 4.0 points more often than against
the other hand. Big leaguers have 1.7. The cause was a mistake in what the hitter knows, not in how well he sees.
When he is wrong about how a pitcher's ball spins, the ball goes wrong sideways and in height *together*. He
treated the two as unrelated. Now he knows they belong together, and the gap is 2.4 points (#831, task 1). No
number was turned to get there. The four kinds of batted ball are counted below (task 3). Nothing about balls in
play was changed.

## The cause, found before anything was changed

Average players who differ only in their hands, one error of the hitter taken away at a time
(`--example platoon -- 4000 11 <change>`, 8,000 plate appearances for each side, main `e010d126`):

| Taken away | K% same hand | K% other hand | Gap |
|:---|:---|:---|:---|
| Nothing | 21.7 | 17.7 | 4.0 |
| His error about **speed** (`speed`) | 20.4 | 16.4 | **4.0** |
| His error about **which way the ball spins** (`axis`) | 16.4 | 14.5 | **1.9** |
| How fast it spins (`rate`) | 21.4 | 17.9 | 3.6 |
| How much of the spin moves the ball (`efficiency`) | 21.3 | 17.1 | 4.2 |
| All three about movement (`movement`) | 15.6 | 13.7 | 1.9 |
| Movement and speed (`picture`, the test in #818's note) | 14.5 | 12.2 | 2.3 |

One standard error of a gap is about 0.6. So it is movement and not speed, and of movement it is the direction of the spin.

**Why only one side pays.** His errors are equally large against both hands (about 9 cm in height and 6 cm
across at the end of his swing). Their direction differs. A fastball that spins a little more to one side goes off
line across *and* in height, about 0.8 correlated. Seen from behind the plate, a right-hander's fastball errs along a line
from low left to high right. A left-handed hitter's bat lies along that line, so he meets the ball farther in or out.
A right-handed hitter's bat lies across it, so he swings over or under it.

**What was wrong.** The hitter's doubt about a pitch had a size across and a size in height, and said nothing about
the two going together. A ball that broke farther across than he expected told him nothing about its height. This was
an open point in the [plate-discipline note](2026-12-01-plate-discipline-remeasure.md) §40 since 2026-12-06.

## The change

`pa::break_doubt` already flew each error to the plate to get the two sizes. It now also keeps their product
(`BreakDoubt::picture_xz`, `pitch_xz`), and the hitter's filter starts with it (`Bank::new_anchored`). No new
constant, no constant changed, and nothing looks at which hand anybody uses.

His doubt is honest now, and the same for both hands (`strike_belief.rs` holds this). At the moment he decides, on a
right-hander's fastball: his real errors are 9.3 cm across and 8.2 cm in height, correlated +.21, and he believes
9.1, 8.3 and +.22 (right-handed hitter). For a left-handed hitter it is 9.1, 8.2, +.35 against 9.0, 8.2, +.27.

| Average players, 32,000 PA for each side | Before | After |
|:---|:---|:---|
| K% same hand, other hand | 21.1, 17.5 | 20.0, 17.8 |
| Gap | 3.6 | 2.2 |

## Three full-schedule leagues

As in [#818's note](2026-12-25-lefty-righty-gap.md): the first 45 days of three 30-club leagues (seeds 1 to 3),
switch hitters left out, each hitter against himself. Main `2b779b43` with and without the change. Other hand minus same hand,
± from the spread between the three leagues.

| Other hand minus same hand | Majors 2022–2024 | Before | After | Farm clubs, before | Farm clubs, after |
|:---|:---|:---|:---|:---|:---|
| Strikeouts, points of K% | −1.7 ± 0.2 | −4.0 ± 0.3 | **−2.4 ± 0.2** | −3.9 ± 0.3 | −2.9 ± 0.3 |
| Walks, points of BB% | +1.6 ± 0.1 | −0.5 ± 0.2 | −0.6 ± 0.3 | −0.9 ± 0.2 | −0.3 ± 0.3 |
| Home runs, points of HR/PA | +0.76 ± 0.06 | +0.16 ± 0.04 | −0.03 ± 0.19 | +0.14 ± 0.16 | +0.20 ± 0.04 |
| Hits on balls in play (BABIP) | +.007 ± .002 | −.020 ± .003 | −.025 ± .001 | −.014 ± .004 | −.019 ± .001 |
| OPS | +.077 ± .005 | +.007 ± .007 | −.026 ± .007 | +.007 ± .013 | +.004 ± .001 |
| All hitting (wOBA) | +.029 ± .002 | +.002 ± .003 | **−.011 ± .002** | +.002 ± .005 | +.001 ± .001 |

One by one (seeds 1, 2, 3), the strikeout gap was −4.2, −4.5, −3.4 and is −2.0, −2.7, −2.6. #831 asks for within one
point of the majors: it is 0.7 away. The farm clubs, a second and smaller sample, are 1.1 away.

All their plate appearances together (120,641 before, 120,509 after): strikeouts 22.3 → 22.1%, walks 8.2 → 8.3%,
home runs 3.2 → 3.2%, BABIP .314 → .314.

**The whole gap went further the wrong way**, from +.002 to −.011. Fewer strikeouts against his own hand means more
balls in play against it, and those were already too good for him. The large strikeout gap had been hiding that.

## Batted balls, same hand and other hand

The same league balls and the same hitter weights. Ours are sorted by launch angle (under 10°, 10–25°, 25–50°, over
50°). The majors' (Retrosheet 2022–2024) are sorted by the scorers' eyes, so compare the gaps and not the levels.
Hit rates leave out home runs.

| | Ours: same | Ours: other | Gap | Gap before | Majors: same | Majors: other | Gap |
|:---|:---|:---|:---|:---|:---|:---|:---|
| Ground balls, % of balls in play | 55.1 | 49.5 | −5.6 ± 0.4 | −6.3 | 45.7 | 41.1 | −4.6 ± 0.2 |
| Line drives, % | 18.4 | 18.2 | −0.2 ± 0.4 | 0.0 | 23.2 | 24.6 | +1.4 ± 0.2 |
| Flies, % | 19.4 | 21.9 | +2.5 ± 0.1 | +2.8 | 24.0 | 27.8 | +3.8 ± 0.2 |
| Pop-ups, % | 7.0 | 10.4 | **+3.4 ± 0.1** | +3.6 | 7.1 | 6.6 | −0.5 ± 0.1 |
| Hits on ground balls | .302 | .300 | −.003 ± .002 | +.002 | .239 | .245 | +.005 ± .003 |
| Hits on line drives | .680 | .660 | −.021 ± .003 | −.026 | .620 | .627 | +.007 ± .004 |
| Hits on flies | .142 | .120 | −.022 ± .006 | +.001 | .124 | .121 | −.003 ± .003 |
| Hits on pop-ups | .008 | .007 | −.001 ± .004 | +.001 | .016 | .016 | .000 ± .002 |
| **All** | .323 | .298 | **−.025 ± .001** | −.020 | .289 | .296 | **+.008 ± .002** |
| from the mix of balls | | | −.016 ± .002 | −.017 | | | +.004 ± .001 |
| from the hit rate of each kind | | | −.009 ± .002 | −.003 | | | +.003 ± .002 |

1. **More ground balls against his own hand is right.** Big leaguers do it too, by nearly as much. #818's note took it for
   part of the fault. It is not.
2. **The pop-ups are wrong.** Against the other hand ours pops up 10.4% of his balls in play, against his own 7.0%. Big
   leaguers show no such thing. A pop-up is an out, so this is a large part of what the mix costs.
3. **Our ground balls fall in too often** (.30 against .24). That makes the extra ground balls against his own hand worth
   more to him than they should be, and in the majors their mix points the other way.
4. About two thirds of the gap in hits comes from the mix and one third from the hit rates of liners and flies.

## Overall play

300 games per set, seeds 0 [1000], main `e010d126` with and without the change. No rules warnings.

| | Before | After |
|:---|:---|:---|
| Runs per team-game | 4.41 [4.43] | 4.35 [4.50] |
| K% | 19.6 [19.5] | 19.1 [19.6] |
| BB% | 11.5 [11.9] | 11.9 [12.0] |
| HR/PA | 2.26 [2.36] | 2.31 [2.37] |
| Reached on balls in play | 30.9 [30.6] | 30.3 [31.0] |
| Ground-ball hits | .270 [.269] | .264 [.278] |
| Line-drive hits | .692 [.669] | .684 [.682] |
| Fly-ball hits | .115 [.104] | .111 [.109] |
| Pop-up hits | .003 [.004] | .003 [.005] |
| PA per team-game, pitches per game | 39.3, 290 [39.0, 288] | 38.8, 288 [39.1, 289] |

## Left open

1. **The whole gap leans the wrong way** (above). Walks and the pitchers' part are #863 and #864. The pop-ups and the
   ground-ball hits have no issue of their own yet.
2. **Arrival and height.** A slower pitch also drops more. His doubt still takes those two as unrelated (real covariance
   −21 cm·ms on a fastball, believed −9). It is the same against both hands, so it does not bear on this gap.
3. The take and sit shares (`APPROACH_SHARE`) were not fitted again.

## How to run it again

```bash
cd sim && cargo run --release --locked -p bb_game --example platoon -- 4000 11 axis
cargo run --release --locked -p bb_league --example platoon_gap -- 45 1 > gap1.csv   # 35 to 80 minutes on 4 cores, for each seed
python3 -I ../analysis/retrosheet/platoon_gap.py big gap1.csv gap2.csv gap3.csv
```

The information used here was obtained free of charge from and is copyrighted by Retrosheet.
Interested parties may contact Retrosheet at "www.retrosheet.org".
