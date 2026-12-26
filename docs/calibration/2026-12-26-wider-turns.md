# Runners go out wider round the bases and keep their speed

**In short.** A runner now takes a curve as wide as his speed needs, before and after the
base. He starts it as soon as he knows that he will round the base. An average runner
has a top speed of 8.2 m/s. He now goes through second at about 7.4 m/s and third at 7.9 m/s.
Before, it was 6.8 and 7.1 m/s, because he had to slow down for one small curve.

## The request

Nathan, 2026-12-26: "When at full speed the path curve should extend out so they maintain
speed." And: "Before and after the bag. For example its notmal to see the batter widen out
well before the 1st base (in foul territory) when planning to take a second base. Same for
runner from 2nd to home."

## The cause

All runners used one curve: a circle of 7.5 m radius, 2.2 m outside the line. It started
15.3 m before the base. The grip of a runner's feet (7 m/s² sideways) holds only 7.25 m/s on
that circle. An average runner has a top speed of 8.2 m/s, so he slowed down at each base. A
fast runner lost more.

A runner who learned less than 15.3 m before the base that he would go on had no curve. He
ran straight at the base and turned tight on it.

## What real runners do

| Source | What it shows |
|:---|:---|
| [Imawaka, Yanaka & Tsunoda 2025](https://www.jstage.jst.go.jp/article/jjpehss/70/0/70_007-23067/_article/-char/en/), 15 college players, home to second, 3-D video | They leave the line in their first steps. Widest before first: 2.1 ± 0.5 m, 17.8 m from home. Widest after first: 2.9 ± 0.6 m (up to about 3.8 m), 9 m past the base. They lose 14% of their speed after first; the best loses 7%. A wider path before first goes with a better time (r = −0.63). |
| Statcast 2016 league averages (MLB.com, [extra-base note §7.2](2026-12-01-extra-base-race.md)) | Home to third 12.01 s, less home to first 4.6 s: 7.41 s. |
| Statcast, two of the fastest triples of 2017 (MLB.com clips: [10.52 s](https://www.mlb.com/video/statcast-buxton-s-speedy-triple-c1803194983), [10.57 s](https://www.mlb.com/video/statcast-buxton-races-to-third-c1870725483)) | Byron Buxton, sprint speed 30.9 ft/s (9.42 m/s) on the first. |

## What changed

The path is now in `live/round_path.rs`: a bend out from where he is, a straight run, and a
circle through the base. The way out is the mirror image, straight to the next base.

- **Width.** The radius is v²/5.1 for his top speed v, up to 13 m. The limit of 13 m gives
  3.8 m outside the line, the widest of the measured players. The value 5.1 m/s² is fitted
  to the Statcast 7.41 s. An average runner gets the 13 m.
- **Start.** He starts as soon as he knows. If he learns late, he takes the widest circle
  that still fits.
- **The batter on a single.** If second base is out of the question by his own read, he stays
  on the old 7.5 m circle, 2.2 m outside the line. If a later look changes that, he goes wider.
- **Cut back.** If an infielder gets the ball, or the throw goes to that base, he cuts
  straight in to the base.

## Check of the times

Same speed law, a run that rounds first and second. The games add about 0.47 s for the swing
and the start.

| Runner | Old path | New path | Statcast |
|:---|:---|:---|:---|
| Average (8.2 m/s), home to third | 12.11 s | 11.89 s | 12.01 s |
| Buxton (9.42 m/s), home to third | 11.36 s | 10.51 s | 10.52 and 10.57 s |

The average runner is as near to Statcast as before, now on the fast side. The fast runner was
0.8 s too slow and is now right.

## Check of the games

300 games for each set (300 more in brackets), all players average, version before this
change (6246edf4) against this change:

| | Before | After |
|:---|---:|---:|
| Runs a team a game | 4.71 [4.66] | 4.71 [4.72] |
| Batters a team a game | 39.9 [39.6] | 39.8 [39.7] |
| Strikeouts | 20.7% [20.6%] | 20.6% [20.5%] |
| Walks | 12.2% [12.3%] | 12.2% [12.3%] |
| Home runs a batter | 2.33% [2.39%] | 2.31% [2.44%] |
| Hits on ground balls | .256 [.249] | .257 [.247] |
| Hits on line drives | .681 [.671] | .682 [.671] |
| Hits on fly balls | .109 [.113] | .110 [.114] |

No rules warnings. The extra bases, 100 games a set:

| | Before | After |
|:---|---:|---:|
| First to third on a single | 128 of 411 [121 of 359] | 131 of 423 [108 of 355] |
| Second to home on a single | 195 of 251 [166 of 235] | 198 of 259 [165 of 230] |
| First to home on a double | 46 of 103 [55 of 115] | 54 of 112 [60 of 115] |
| Triples | 28 [35] | 22 [39] |

The two sets move in different directions, so these samples show no clear change.

Speed as he goes through the base, runners who go on, 40 games: second 6.76 to 7.42 m/s, third
7.05 to 7.92 m/s. Runners who had no curve and turned tight on the base: 18 to 12 at second,
16 to 14 at third.

Times, 50 games: batter to second on a double 8.83 to 8.75 s, first to third 7.77 to 7.64 s
(Statcast 7.92 s), first to home on a double 10.86 to 10.77 s, second to home 7.08 to 7.00 s.
First to third was already quicker than Statcast and is now 0.13 s farther from it.

## What is open

- **Real runners slow a little.** Nathan asked for no loss of speed, and the times above agree
  with that better than the old path. The measured players lost 7 to 14%.
- **The width before first.** Runners who go for a double go 3.0 m into foul ground before
  first in the games. The measured mean is 2.1 m, the widest about 2.7 m. After first the
  games give 3.1 m against 2.9 m.
- **Runners who learn very late** (less than about 7 m before the base) still turn tight on it.

Count again with `cargo run --release -p bb_game --example round_widths -- 25 0`.
