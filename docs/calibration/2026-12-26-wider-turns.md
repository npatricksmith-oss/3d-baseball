# Runners go out wider round the bases and keep their speed

**In short.** A runner now takes a curve as wide as his speed needs, before and after the
base. He starts it as soon as he knows that he will round the base. An average runner goes
through second and third at almost full speed. Before, he had to slow down for one small curve.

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

@@GAMES@@

## What is open

- **Real runners slow a little.** Nathan asked for no loss of speed, and the times above agree
  with that better than the old path. The measured players lost 7 to 14%.
- **The width before first.** Runners who go for a double go 3.0 m into foul ground before
  first in the games. The measured mean is 2.1 m, the widest about 2.7 m. After first the
  games give 3.1 m against 2.9 m.
- **Runners who learn very late** (less than about 7 m before the base) still turn tight on it.

Count again with `cargo run --release -p bb_game --example round_widths -- 25 0`.
