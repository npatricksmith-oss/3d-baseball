# Runner from first on a double: the outfielder's pickup in the corner (2026-12-08)

Owner (2026-12-08, merge of the [short doubles](2026-12-07-short-doubles.md) change): fix the runner from
first next. After the merge he scores on a double 26% of the time (MLB 38%), and only 0-9% on doubles
fielded 80-105 m (MLB 27-31%). Work in progress; no game change yet.

## 1. The runner is not the cause

MLB highlight clips (statsapi game content, as in [OF throw video](2026-12-02-of-throw-video.md); finder
`analysis/video/find_double_depth_clips.py`): 2024 doubles with a runner on first only, fielded 80-105 m:
683 plays, 180 clips in 400 games (almost all of them the runner scoring). Runner from first at home,
seconds after contact (contact from the bat crack, `onset.py`; frames `multi.py`), 0-1 out:
about 9.0, 10.0, 10.4, 10.7, 11.0, 12.0, 12.0 (7 plays; median about 10.7). Sim scorers (`double_race_probe`,
600 games): 11.6 s (0 out), 11.1 s (1 out), 10.5 s (2 out). No clear runner fault.

## 2. The outfielder picks the ball up about 0.7 s later in MLB

Bases-empty doubles (no bias toward the runner scoring; finder with `empty`): 25 clips in 300 games.
Pickup = ball in the glove, read at 0.25 s steps (± about 0.15 s), seconds after contact:

| Clip | EV / LA | Fielded m / angle | Run from Savant spot | MLB pickup | Sim, same kind of double |
|---|---|---|---|---|---|
| 0 | 90 / 13 | 88 / -46 | 31.9 m | 6.1 | 5.04 |
| 1 | 107 / 15 | 90 / +41 | 23.9 | 4.7 | 5.23 |
| 2 | 91 / 25 | 99 / +43 | 29.8 | 6.2 | 5.22 |
| 3 | 96 / 18 | 92 / +14 | 21.4 | 6.7 (dive missed) | 5.50 |
| 5 | 90 / 23 | 93 / -37 | 17.6 | 5.6 | 5.27 |
| 7 | 95 / 13 | 87 / -47 | 32.7 | 6.6 | 5.11 |
| 9 | 112 / 10 | 101 / +10 | 21.4 | 5.4 | 5.48 |
| 12 | 108 / 19 | 97 / -46 | 32.4 | 5.4 | 5.12 |
| 13 | 95 / 24 | 95 / +43 | 24.0 | 6.2 (dive missed) | 5.17 |
| 14 | 109 / 16 | 96 / -43 | 28.4 | 5.1 | 5.13 |
| 15 | 104 / 15 | 102 / -45 | 33.5 | 6.9 | 5.12 |
| 17 | 94 / 15 | 97 / +12 | 23.9 | 4.8 | 4.38 |

Sim: bases-empty doubles (`examples/batter_race_probe`, 600 games, main 6b6ed02) within 6 mph, 6°, 10 m and
12° of the MLB ball. MLB minus sim: median +0.70 s, mean +0.66 s (12 plays). Scripts kept in /tmp only
(`matchpick2.py`); the clip list and times are above.

## 3. Not the wall

A ball rolling into the fence stops dead at it in the sim (physics-spec §9.5, skeleton). Trial: it caroms
like a ball in the air (normal speed × 0.35, tangential speed kept). Corner doubles' pickup 5.12 → 5.15 s.
Not the cause; reverted.

## 4. Where the sim gains: the run and the gather

`examples/corner_pickup_probe` (600 games): doubles fielded 80-105 m, 35° or more from centre. The
corner man runs 28 m (median) at up to 8.0 m/s, is above 6 m/s until 0.5-0.6 s before the pickup, and
takes the ball moving 3.4 m/s (ground balls), 3.8 (liners), 4.4 (flies). By run length: 25-29 m 5.05 s,
29-33 m 5.32 s. MLB at 30-33 m: 5.4, 6.1, 6.2, 6.6, 6.9 s (median 6.2). The sim is about an all-out
sprint to the spot (32 m from a 0.15 s start: about 5.1 s) with no time to gather the ball. On video the
MLB fielders are near a stop and low when they take a ball in the corner.

## 5. MLB gather on video

Fine strips (0.1 s steps, time from contact by audio onset) of five bases-empty corner doubles in §2:

| clip | arrives near ball | low / glove down | secures | arrive to secure |
|------|------------------:|-----------------:|--------:|-----------------:|
| c7   | 6.1 s | crouch | 6.6 s | ~0.5 s |
| c15  | 6.2 s | 6.5-7.0 s | 6.9-7.0 s | ~0.7 s |
| c0   | 5.8 s (slows) | 5.9-6.2 s | 6.1-6.2 s | ~0.3 s |
| c2   | set low at wall from 5.6 s, waits | | 6.1-6.2 s | (waits for ball) |
| c5   | stands near line 4.6-5.2 s, waits | | | (waits for ball) |

In every clip where the fielder runs to the ball, he is near a stop and low when he gloves it, and
the slow-down and gather take about 0.3-0.7 s after he reaches the ball's path. The sim takes the
ball at 3-4 m/s with no gather. This gather is most of the 0.7 s gap in §2. In two clips the fielder
is set and waits for the ball: there the pickup time is the ball's time, not the fielder's.

No published measure of an outfielder's gather time or pickup speed was found (coaching texts only).
The five clips are the only source; the sample is small and the times are read by eye (±0.1 s).

## 6. The gather, built (branch `claude/project-thread-g6pnrh`)

Owner chose "measure it on MLB video" (2026-12-08); §5 is that measure. Built from it (agent-models §5.2,
`live.rs` `GATHER_MPS` and `gather_step`):

- An outfielder chasing a ball on the ground that is slower than 5 m/s and not coming at him (more than
  45° off straight at him) slows as he nears it: his speed is at most the ball's speed away from him
  plus √(1.5² + 2·4.75·(d − 1 m)), d his distance to it. So he is at about 1.5 m/s against the ball when it
  is in his reach (`GATHER_MPS` 1.5 m/s [E, video §5: near a stop]).
- If the ball comes within 3 m of him moving away from him (more than 100° off) or at rest, he takes it
  only when his glove meets it at no more than 2 m/s against the ball. A ball that comes at him or
  passes beside him he may still take on the run. (A first build held back every gathered ball; on a
  ball passing beside him the fielder ran past it and came back, 1.4-1.8 s lost.)
- The plan, teammates and runners do not know the gather (they see it as it happens).

Tried and not kept: the gather inside the fielder's own plan (his approach, §5.2). Most deep pickups
were planned with no approach at all (no braked take found in time: a fast ball cut off in its path,
or a late read), so it changed little (+0.1 s).

Effect, 600 games (seeds 0-599), main `19cb21b` → branch:

| | main | gather |
|---|---:|---:|
| Corner pickups (80-105 m, ≥35°): fielder's speed at the take, median | 3.8 m/s | 2.8 m/s |
| same, time of the pickup, median | 5.10 s | 5.25 s |
| 12 MLB clips (§2) minus matched sim, median / mean | +0.46 / +0.65 s | +0.44 / +0.52 s |
| Runner from first scores on a double | 27.5% | 29.7% (MLB 38.1) |
| 1st to 3rd on a single | 22.3% | 22.1% |
| Standard run, runs a team-game | 3.47 [3.50] | 3.46 [3.54] |

The runner-from-first share moves about one standard error (n ≈ 540). The gather is real on video, but it
explains only about 0.15 s of the 0.5-0.7 s gap. What is left:

- In two of the five clips the fielder is set and waits for the ball (§5): there the ball, not the
  fielder, sets the time. In the others he reaches the ball's path at 5.8-6.2 s; the sim's fielder
  takes it at about 5.3 s after a 29-33 m run. So he also gets there later than the sim's sprint.
- The clips are bases-empty doubles: with nobody on, a fielder may not run all out. With a runner on
  first he would. This may make the MLB times too late for the runner-on-first play.

## 7. After the review (Opus, [review file](../reviews/2026-12-08-opus-gather-review.md))

The review found that the take-hold of §6 made outfielders run over a single that died in front of
them, cross a ball rolling beside them, or circle a ball at rest (36 pickups more than 1 s late in
600 games, up to 2.7 s). Fixed: the hold applies only to a ball he was already gathering (not one he
charged), moving away or at rest, and only if he can still brake for it; it is judged on his speed
onto the ball along its line, not his whole motion against it; he does not round a ball he gathers.
Paired against main (same seed, play and batted ball, 30,355 balls in play, `examples/secure_all`):
pickups more than 1 s later 36 → 1 (a second baseman's play, not a gather), more than 0.5 s later 8.

With the faults gone the gather is small: corner pickups (80-105 m, ≥35°) median 5.10 → 5.17 s
(fielder's speed at the take 3.8 → 3.6 m/s); runner from first scores on a double 27.5 → 28.6%
(600 games; MLB 38.1). Owner chose to merge it as it is (2026-12-08).

The drawn curve round the bases (commits `7f8b1d3`, `0b79b09`) is taken out of this branch: it turned
2-4 times harder than a runner's legs allow, moved him faster than his legs on the curve, and was
not drawn when he rounds his goal base and decides there (review P2-2, P2-3). It will be rebuilt as
the path the runner really runs, with his times refitted to Statcast.

Left: time the MLB pickups on the runner-on-first clips (§1; 180 found). If they match the sim, the
gap in §2 is the bases-empty fielders not running all out, and the sim's all-out run is right.

## 8. Runner-on-first clips (2026-12-08)

Clips: MLB 2024 highlight clips of doubles with a runner on first who scored (§1 list, `/tmp/dv`),
corner balls (at least 35° off center), contact from the bat sound, frames every 0.25 s. Of 14
corner clips, 9 show the pickup; 5 cut away to the runners. Pickup = ball held in the glove or bare
hand, read to about ±0.15 s.

| Clip | Ball (mph, deg, fielded m) | MLB pickup | Sim, matched median (n) |
|---|---|---:|---:|
| Freeman, LF | 94.8, 30, 99 (off the wall, came back) | 7.2 s | 5.02 (3) |
| Hoerner, LF | 81, 21, 86 | 5.6 | 5.19 (16) |
| Chisholm, RF | 96.2, 13, 92 (off the wall) | 5.9 | 5.18 (30) |
| O'Hoppe, LF | 106.5, 14, 97 | 5.4 | 5.09 (30) |
| Urías, LF | 103.2, 20, 95 (to the wall) | 6.1 | 5.13 (23) |
| Bleday, RF | 102, 5, 98 (rolling along the line) | 6.75 | 5.01 (14) |
| Heim, LF | 91.5, 16, 90 (off the wall) | 6.6 | 5.22 (23) |
| Duran, LF | 93.5, 14, 98 | 5.4 | 5.23 (35) |
| Lukes, LF | 88.9, 17, 86 (at the wall, juggled) | 6.5 | 5.17 (13) |

Sim match: doubles fielded by an outfielder at least 30° off center, exit speed within 5 mph, launch
within 5°, fielded point within 8 m (`examples/secure_all`, 600 games on the gather build).

MLB median 6.1 s, sim 5.15 s: the MLB fielder holds the ball about 0.9 s later (range +0.2 to +2.2).
This is more than the bases-empty clips (+0.45 s after the gather), so the bases-empty fielders were
not slower for lack of hustle. But these clips are biased: they are plays where the runner scored,
and a slow pickup helps him score. So +0.9 s is an upper bound for all such doubles.

What the clips show: in 6 of 9 the ball reaches the wall or the corner and the fielder plays it off
the wall or chases the carom (Freeman, Chisholm, Urías, Heim, Lukes, Bleday's ball along the line).
In the 3 clean pickups (Hoerner, O'Hoppe, Duran) MLB is +0.2 to +0.4 s, close to the bases-empty
clips. So the large part of the gap is on balls that reach the wall. The earlier wall-roll trial
(§3) changed nothing, so the next lead is how the sim's fielder plays a ball that comes off the wall
(where he waits, how the ball comes back, and whether he gets it too soon).

## 9. The runner's real path round a base (2026-12-08, WIP `0bd89c9`)

Owner: runners must round the bases, not run point to point. Built on the branch: the runner runs a
path that swings out before the bag, crosses it on a quarter circle, and comes back; the path is
longer than the line, and on each bend he is held to the speed his grip allows, braking in time.
Plans time him by the same legs. Measure: a league runner's home to third less home to first
(contact to touch, through first for the second), the probe `probe_home_to_third_less_home_to_first`;
main gives 7.58 s (the fit of §8 in the extra-base note, 7.41 s in games).

**Grip on a bend, sourced.** Sprinters on flat bends: radius 1 m 2.99 m/s, 6 m 5.66 m/s (Chang &
Kram 2007, J Exp Biol 210:971, as reported by [Tandfonline 2023](https://www.tandfonline.com/doi/full/10.1080/02640414.2023.2225026));
17.2 m 8.21 m/s against 9.12 m/s straight ([Diaz, Alcantara & Grabowski 2024](https://pmc.ncbi.nlm.nih.gov/articles/PMC11093109/)).
Sideways acceleration falls as the runner nears his top speed: about g·(1.2 − 0.9·v/v_top) fits all
three (0.91 g, 0.54 g, 0.40 g). The sim's fielders use a fixed 7 m/s² (0.71 g, unsourced).

**Result.** No path through the bag lets a league runner (8.2 m/s) match Statcast with the sourced
grip: the best found is 8.2 s (analysis/running/base_path_time.py; MLB-matched target 7.58). With the
fielders' 7 m/s² it matches when the runner stays wide between two bases he rounds (out about 2-3.5 m,
7.0-7.3 s); returning to the line between bases it is 7.8 s at best. So either MLB runners hold a
bend much better than lab sprinters (cleats on dirt; not sourced), or Statcast's times count something
else. Owner decision needed.

## 10. As built: the wide path, fitted to Statcast (2026-12-08, `6581fb0`)

Owner chose "fit the turn to MLB times" (card, 2026-12-08). Built: the path of §9 with the fielders'
grip (7 m/s²), a quarter circle of 7.5 m through the bag (fitted), swing bends of 12 m [E], 2.2 m
out at the widest, starting 15.3 m before the bag. Between two bags he rounds he stays wide. A
runner who rounds his goal only to decide there comes through it at no more than 4.73 m/s (the old
fit's turn speed). Plans run the same legs. Home to third less home to first: 7.60 s (main 7.58).

| 600 games, seeds 0-599 (`extra_base_rates -- 600 0`) | main `7919f24` | path | MLB |
|---|---:|---:|---:|
| First to third on a single | 499/2287 = 21.8% | 537/2398 = 22.4% | 30.9% |
| Second to home on a single | 632/1116 = 56.6% | 644/1146 = 56.2% | 61.7% |
| First to home on a double | 156/545 = 28.6% | 126/529 = 23.8% | 38.1% |
| Singles / doubles / triples | 5846 / 1726 / 63 | 6007 / 1667 / 40 | |
| Standard run, runs a team-game, seed 0 [1000] | 3.46 [3.52] | 3.42 [3.42] | |

Why first to home on a double falls: on a run that rounds two bags (the fit) the path costs what the
old speed limit did, but on a run that rounds one bag and decides at the next (the usual double, with
the runner's goal third) the path's extra length at second is not paid back: probe from a 3.5 m lead
at 3 m/s to third, deciding there, 7.33 → 7.47 s; on to home 10.98 → 11.00 s. The batter to second,
deciding there, 8.03 → 8.17 s. Statcast's first to third, 7.92 s from contact (extra-base note §7.2),
is above both; the runner's one-bag time moves toward it, so this is not taken as a fault. The gap to
MLB stays on the ball's side (§8: pickups of balls that reach the wall).

## 11. After the review (Opus, [review file](../reviews/2026-12-08-opus-base-path-review.md); `3b44239`, `b4db550`)

The review found that most runners who went on past a bag did not use the path: with the ball still
in the air they ran straight in, decided at the bag, and turned a right angle at full speed (about
five times a game). Fixed: a runner takes the path when the ball is beyond the infield in the air
too; a runner who came in straight to stop on a bag and then goes on leaves it no faster than a tight
turn (√(7 × 3.2) = 4.73 m/s, the old fit's radius, now marked unfitted); a runner at rest on a bag
leaves the path. In 300 games (review probe `examples/turns`) no runner now turns at a bag faster
than 7.3 m/s (before the fix 927 at second, 594 at third).

Runner times in games (300 games, review probe `examples/base_times`, seconds from contact; main from
the review's 600 games):

| Run | Main | Path, after fixes | Statcast 2016 |
|---|---:|---:|---:|
| Batter to second on a double | 8.12 | 8.52 | |
| Batter to third on a triple | 11.63 | 12.25 (17 triples) | 12.01 |
| First to third on a single | 7.35 | 7.64 | 7.92 |
| First to home on a double | 10.95 | 11.45 | |

| 600 games, seeds 0-599 (`extra_base_rates -- 600 0`) | main | path, after fixes | MLB |
|---|---:|---:|---:|
| First to third on a single | 21.8% | 510/2390 = 21.3% | 30.9% |
| Second to home on a single | 56.6% | 627/1143 = 54.9% | 61.7% |
| First to home on a double | 28.6% | 104/510 = 20.4% | 38.1% |
| Doubles / triples | 1726 / 63 | 1596 / 33 | |
| Standard run, runs a team-game, seed 0 [1000] | 3.46 [3.52] | 3.35 [3.41] | |

Reading: the runners now round every base on a path they can run, and their times are close to
Statcast's (first to third 0.3 s quick, home to third 0.2 s slow on few triples). But the race on
extra bases moves away from MLB: the runner's side is now about right, so the gap is on the
fielders' side (§8: pickups of balls that reach the wall) or in the runner's choices.
`ROUND_RADIUS_M` stays at the probe fit (7.5 m). Owner decision needed for the merge.
