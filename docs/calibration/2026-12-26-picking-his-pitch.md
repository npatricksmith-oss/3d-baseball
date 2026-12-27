# Throws to hold the runner, and the runner who picks his pitch

**In short.** Our runners stole on the first pitch they could, and our pitchers almost never threw
to first (#886). Now the pitcher throws over to hold a runner who may go. The runner watches the
pitcher, waits for a pitch he likes, and takes more ground once the pitcher has used a throw. The
timing of steals, the throws to first and the share of safe steals are now near the big leagues'.

## What real players do

- **The pitcher throws over to hold him, not only to get him out**, and since 2023 he has two free
  throws. Fast runners draw most of them: from 1.2% of pitches at 25 ft/s to 18% at 30 ft/s.
- **The runner goes farther off after each throw.** Tracked leads in 2023 were 9.5, 10.3 and
  11.0 ft after no throw, one and two ([arXiv 2601.15608](https://arxiv.org/abs/2601.15608)).
- **He studies the pitcher first and picks his pitch.** Coaches teach runners to learn the
  pitcher's rhythm before they go. In play-by-play the first pitch a runner sees is the one he goes
  on least. After a throw he goes about four times as often.

## What was counted

- **Big leagues:** [Retrosheet](https://www.retrosheet.org/) event files
  ([Chadwick mirror](https://github.com/chadwickbureau/retrosheet)), a runner on first alone,
  every count but 3-2.
  - `analysis/retrosheet/steal_timing.py`, 2023 and 2024: the table below.
  - `analysis/retrosheet/throws_by_speed.py`, the same seasons with Baseball Savant's sprint speeds.
  - `analysis/retrosheet/steal_count_values.py`, 2021 to 2024: what a steal is worth by count, and
    the chance of another pitch.
- **Our game:** `cargo run --release --locked -p bb_league --example steal_timing -- 300 2`, the
  same 300 league games before (main 0f026ec) and after.

| | MLB 2023–24 | Before | After |
|:---|---:|---:|---:|
| Throws to first for each pitch, none yet | 6.3% | 0.5% | 6.8% |
| The same, one used | 5.5% | 6.7% | 6.7% |
| Goes, 0-1 out: first pitch he sees | 2.6% | 6.6% | 3.3% |
| second | 3.2% | 7.0% | 3.8% |
| third to fifth | 3.4–3.9% | 1.7–3.4% | 2.8–3.4% |
| Goes, 0-1 out, after no throw, one, two | 2.2, 9.5, 21.8% | 4.7, 4.2, 0% | 2.5, 8.8, 19.8% |
| Goes, 2 out, after no throw, one, two | 3.4, 11.5, 28.5% | 6.8, 2.6, 0% | 4.8, 13.7, 16.4% |
| Goes, 0-1 out, all | 3.3% | 4.7% | 3.4% |
| Goes, 2 out, all | 4.7% | 6.7% | 6.4% |
| Goes at 0-0, 1-1, 2-2 (0-1 out) | 2.5, 4.1, 4.3% | 5.8, 2.4, 1.1% | 3.5, 4.0, 1.8% |
| Safe | 81.1% | 77.7% | 83.7% |
| Lead after no throw, one, two, ft | 9.5, 10.3, 11.0 | 9.7, 10.3, 10.4 | 9.6, 10.6, 11.6 |
| Steals of second, a team-game | 0.63 | 0.74 | 0.63 |
| Caught at second | 0.13 | 0.21 | 0.13 |
| Picked off first | 0.06 | 0.04 | 0.06 |
| Runs, a side | 4.4 | 4.14 | 4.11 |

The "before" rows after one and two throws rest on 100 and 14 pitches. The change in runs is well
inside the luck of 300 games.

## The rules

They are in [agent-models §2.6 and §6.1](../agent-models.md). Three kinds of number:

- **Counted:** the worth of a steal and the chance of another pitch by count; the slope of the
  throws by speed.
- **From a paper:** how a used throw, a longer lead and the count change the pitcher's throws.
- **Fitted to the table above:** the level of the throws, the extra lead (0.13 and 0.22 m), how
  much his feeling for a pitch varies (0.12 s) and how true it is (0.25), and how much the pitches
  he has seen are worth to him.

A first version let him foresee his own jump. He was then safe 89% of the time and still went on
the first pitch. Big-league runners are not that sure, so most of the feeling is not true.

## What is open

- With two out he still goes somewhat too often, and too seldom at 2-2 with fewer out.
- Nobody steals second with a man on third (19% of big-league steals of second), and steals of
  third are rare (0.01 a team-game, big leagues 0.10). Both came with
  [the next change](2026-12-26-steals-with-a-man-on-third.md).
