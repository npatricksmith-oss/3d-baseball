# Runner from first on corner doubles: where the 0-1 out gap is (2026-12-11, parked)

Owner ruling Q125 (2026-12-11): park this gap. This note records what was found.

## 1. The gap (main dbf7a9b, 1,200 games, `examples/double_chain`, `examples/r1_double_trace`)

Runner from first scores on a double, by outs: sim 21/28/51% (MLB 2024 Retrosheet 29/32/52%).
The line-drive carry fix (0f58bab) did not change it.

By field (sim, R1 only; corner = launch more than 15° off centre):

| Outs | Sim LF | Sim CF | Sim RF | MLB LF | MLB CF | MLB RF |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 4% | 38% | 2% | 29.6 | 35.7 | 24.5 |
| 1 | 2% | 47% | 3% | 30.4 | 41.1 | 27.5 |
| 2 | 3% | 76% | 23% | 46.2 | 70.0 | 49.2 |

MLB by fielder from Retrosheet 2024 (`analysis/retrosheet/sends_home_by_outs.py`). Centre field is
close to MLB; the whole gap is on corner doubles, even with two out, when the runner goes at contact.

## 2. The ball's way back in the sim (corner doubles, R1)

LF median: outfielder has the ball 5.0 s after contact (about 100 m out), throws at 6.1, the relay
man (about 49 m from home) catches at 7.7, releases 0.75 s later, the catcher has it at about 10.3 s.
The runner touches third at 7.4-7.5 s and would reach home at about 11.0 s: out by about 0.5 s.
So the hold at third is the right call for the sim's ball. The relay man's exchange in games is
0.75 s, as `RELAY_S_50`. The runner's belief at third is not the fault.

## 3. MLB video (2024 highlight clips, `analysis/video/find_corner_r1_clips.py`)

Doubles with only a runner on first, fielded 80-110 m out and at least 30° off centre: 600 in
Savant 2024, 162 clips in 400 games (136 where the runner scored, so the set is biased). Contact
from the bat sound (checked frame by frame on three clips). Ten clips where the runner stopped at
third (biased toward a quick ball, against the finding):

| Clip | Ball (mph, deg, fielded m, side) | MLB pickup | Sim, matched median |
|---|---|---:|---:|
| 746607_7 | 105, 10, 95, LF | 6.1 s | 4.97 (60) |
| 745580_82 | 101.7, 2, 100, LF | 6.2 | 4.84 (24) |
| 746468_50 | 71.4, 8, 86, RF | 7.25 | none |
| 746165_6 | 91.5, 15, 81, RF | 6.4 | 5.16 (2) |
| 745963_3 | 100.2, -12, 81, LF | 6.9 | 3.17 (1) |
| 747004_30 | 80.2, 21, 82, LF | 4.9 | 5.30 (2) |
| 744811_14 | 104.4, 21, 102, LF | 5.0 | 4.93 (43) |
| 746337_25 | 105.8, 23, 104, RF | ~7.7 | 4.93 (33) |
| 745715_20 | 104.4, 14, 97, RF | ~7.0 | 5.07 (83) |
| 745180_31 | 91.7, 11, 81, RF | 6.2 | 5.16 (2) |

Median MLB pickup about 1 s after the sim's. In several clips (746607, 745580, 745456) the ball is
at or near rest by the wall for 0.8-1.6 s before the fielder arrives: MLB is fielder-limited there.
In some (744811, 744857) the fielder is at the wall first and plays the carom, as in the sim.

## 4. The sim's corner fielder (`examples/corner_wall`, `examples/corner_pickup_probe`)

86% of the sim's corner doubles touch the wall before the pickup; the ball is at the wall at about
4.0 s, the fielder has it at 5.08 s (median), meeting it still rolling. He runs about 28 m from the
Savant 2024 spot at up to 8.0 m/s.

First 3 s against Statcast Outfielder Jump 2024 (`examples/of_jump`, balls MLB catches 90% or
less): jump on outs 35.0 ft (MLB 35.4), on hits 32.3 ft (MLB 32.0); best 1-s speed on hits 23.9
ft/s (MLB 23.3). The first 3 s match, so the extra MLB time is later in the run (route, speed on a
long run, or start spot on these plays). Not measured further (Q125: parked).

## 5. Leads if reopened

- Time the fielder's whole run on wide-shot clips (start spot, path, speed after 3 s).
- Statcast in-play best 1-s speed is 7.1-7.5 m/s; the sim's corner men reach 8.0 m/s on long runs.
