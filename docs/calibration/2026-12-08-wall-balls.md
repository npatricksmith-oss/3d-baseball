# Balls at the wall: how they come off it and how the outfielder plays them (2026-12-08)

Coordinator's task (2026-12-08), after the [double-race note](2026-12-08-double-race-home.md) §8: the
runner from first scores on a double about 20% of the time (MLB 38%). Nine MLB clips of a runner
from first who scored had the outfielder hold the ball about 0.9 s later than the sim, mostly on balls
that reached the wall. Find how a ball comes off the wall and how fielders play it, compare, propose
a fix. Branch `claude/project-thread-26212h` from main `d3af1b0`.

## 1. What the sim did at the wall (main `d3af1b0`)

Probe `examples/wall_balls` (300 games, seeds 0-299): every hit an outfielder secured 70 m or more
from home, how the ball reached the wall, and when.

| Doubles (300 games, 807) | count | ball at wall, s | secured, s | fielder from wall point at the touch |
|---|---:|---:|---:|---:|
| Rolled into the wall | 388 | 5.51 (stopped) | 5.60 | 1.6 m |
| Bounced, then hit the wall | 232 | 4.39 | 5.33 | 6.1 m |
| Hit the wall on the fly | 46 | 4.24 | 5.08 | 6.6 m |
| Never reached it | 141 | | | |

Half of all doubles rolled into the wall. A rolling ball **stopped dead** at the wall (physics-spec
§9.5, "skeleton"), and the code did it by giving the whole roll an even extra slowing that brought it
to rest exactly there. So the ball crawled from the start of its roll, in the infield too for a
grounder through it, and met the wall at no speed about 0.8 s (quartiles 0.5-1.2 s) after its own
rolling law would have brought it there, at a median 9.2 m/s (quartiles 7.7-11.4). The fielder's
own prediction used the same crawl. In the air the wall was frictionless and halved the spin, not
the §9.4 contact (§8 solver, padding e_n 0.35, μ 0.5).

The earlier trial (double-race note §3: carom like a ball in the air) changed the corner pickups by
only 0.03 s, so the wall alone looked like no lead. That trial did not give the wall grip or spin,
and it was read only on the median.

## 2. MLB video: wall doubles, any base state

Clips: MLB 2024 highlight clips (statsapi game content, as in [OF throw video](2026-12-02-of-throw-video.md))
of doubles fielded 88 m or more from home and 25° or more off centre, any base state, finder
`analysis/video/find_wall_double_clips.py` (287 clips in 500 of 1,471 games; 60 downloaded, 42 with a
clear bat crack, 19 with the pickup in view). Contact from the bat sound (`onset.py`); frames every
0.25 s (`multi.py`); pickup = ball in the glove or bare hand, ±0.15 s. Savant 2024 BIP CSVs in 6-day
windows fetch fine from this thread. Times in `analysis/video/wall_double_pickups_2024.txt`.

Sim: doubles and triples of the same exit speed (±5 mph), launch (±5°), fielded distance (±8 m) and
angle (±12°), widened ×1.5 or ×2 to reach 5 plays; median time of the first secure.

| Batter | Date | Ball: mph, deg, fielded, angle | What the clip shows | MLB pickup, s | Sim main (n) | Sim, wall built (n) |
|---|---|---|---|---:|---:|---:|
| Gleyber Torres | 2024-06-22 | 98, 19, 99 m, -39° | rolls to the wall, he is there | 4.1 | 5.00 (33) | 5.00 (41) |
| Matt Vierling | 2024-08-11 | 98, 10, 90 m, -45° | taken on the track | 5.4 | 5.10 (10) | 4.55 (5) |
| Josh Bell | 2024-05-10 | 102, 22, 110 m, -38° | off the wall, chased along it | ≥ 6.0 | 5.02 (10) | 4.68 (11) |
| Lawrence Butler | 2024-07-20 | 109, 16, 93 m, +37° | at the wall | 5.0 | 5.47 (6) | 4.88 (7) |
| Justin Turner | 2024-04-14 | 98, 1, 89 m, -44° | ball at the wall first (4.25 s) | 4.9 | 5.10 (13) | 6.65 (11) |
| César Salazar | 2024-06-15 | 92, 29, 102 m, +46° | fly near the wall | 5.9 | 5.32 (18) | 5.33 (19) |
| Luis Urías | 2024-04-13 | 92, 18, 91 m, -47° | into the corner | 5.7 | 5.10 (13) | 4.68 (6) |
| Wilyer Abreu | 2024-04-11 | 93, 28, 98 m, -41° | off the Green Monster, taken on the carom | 5.3 | 5.13 (21) | 4.90 (18) |
| Dansby Swanson | 2024-08-12 | 94, 20, 102 m, -40° | at the wall | 5.1 | 5.18 (33) | 5.04 (34) |
| Drew Romo | 2024-08-24 | 91, 25, 99 m, +43° | at the wall | 6.0 | 5.20 (33) | 5.15 (35) |
| Alek Thomas | 2024-07-30 | 109, 19, 108 m, +37° | at the wall | 4.5 | 5.15 (14) | 4.82 (15) |
| Luis Arraez | 2024-09-15 | 99, 23, 97 m, +39° | rolls to the wall | 4.9 | 5.29 (36) | 5.02 (35) |
| Oneil Cruz | 2024-05-11 | 120, 14, 108 m, +47° | at the wall | 4.4 | 5.23 (4) | 5.40 (5) |
| Jarren Duran | 2024-07-21 | 102, 23, 110 m, -40° | fly off the wall | 5.3 | 4.78 (6) | 4.41 (6) |
| Andrew Benintendi | 2024-07-29 | 94, -5, 97 m, +47° | along the line (time uncertain) | 6.0 | 4.93 (10) | 6.57 (5) |
| Anthony Santander | 2024-04-20 | 105, 21, 111 m, -39° | on the track | 4.7 | 4.98 (9) | 4.68 (7) |
| Luke Williams | 2024-08-28 | 96, 22, 108 m, -30° | set at the wall, off it past him, chased | 7.1 | 4.97 (16) | 5.00 (23) |
| Adley Rutschman | 2024-05-05 | 106, 17, 96 m, -44° | on the track | 4.9 | 5.02 (19) | 5.02 (22) |
| Jonny DeLuca | 2024-05-25 | 103, 10, 98 m, -41° | on the track | 3.8 | 5.09 (18) | 5.17 (32) |

| | MLB | Sim main | Sim, wall built |
|---|---:|---:|---:|
| MLB minus matched sim, median / mean | | -0.08 / +0.10 s | +0.06 / +0.11 s |
| Pickups at 6.0 s or later (sim: share of its matched plays) | 4 of 19 = 21% | 6% | 14% |
| Pickups before 4.6 s | 4 of 19 | almost none | some |

**Reading.** The typical MLB pickup of a wall double is no later than the sim's. What differs is the
spread: MLB runs from 3.8 to 7.1 s; the sim's matched plays sit at 4.8-5.5 s. The slow MLB plays are
caroms: off the wall past a fielder who set up for the catch (Williams), along the wall (Bell), into
the corner. The quick ones are fielders already deep or shaded. So the +0.9 s of the runner-on-first
clips (double-race note §8) was mostly how those clips were chosen (the runner scored, which a slow
pickup helps). These clips are biased too (highlights of RBI doubles), but most of their runners
came from second and scored whatever the pickup.

## 3. Sources for the wall itself

No measurement of a baseball off outfield-wall padding was found (searches 2026-12-08: padding
restitution, carom, Green Monster). A baseball off a rigid wall: e ≈ 0.5 at 60 mph (ASTM ash wall,
0.546 ± 0.032; [Kagan, CSU Chico](https://physics.csuchico.edu/baseball/resources/POBActivities/SW/COR.pdf)),
tangential e about 0.2 on a rigid surface ([Cross, Sydney](https://www.physics.usyd.edu.au/~cross/baseball.html)).
Padding is softer than ash, so a value below 0.5 fits; the spec's e_n 0.35 and μ 0.5 stay unsourced
[E]. MLB warning tracks are about 16 ft wide, with no fixed rule
([Wikipedia: Warning track](https://en.wikipedia.org/wiki/Warning_track)); the sim has none (grass to the
wall), and no rolling measure of a track surface was found.

On video a ball that rolls into the wall comes off it only a little (Torres, Turner, Arraez: it is
near the base of the wall when the fielder takes it), and a ball that strikes the wall in the air,
or rolls into it at an angle, goes on along it or comes well off (Bell, Williams; a ball along the
track by the wall in the Willi Castro clip).

## 4. Built: the wall as physics-spec §9.4 says (`ground::wall_contact`, `roll_into_wall`)

- **Every wall contact** (outfield fence, backstop, foul-territory walls; batted balls and throws) is
  §8's solver against the immovable wall: restitution e_n 0.35, friction μ 0.5 on the ball's velocity
  and spin. Before: normal speed reversed × 0.35, along-wall speed kept, spin halved.
- **A rolling ball** rolls on to the wall at its own law's speed, rolling without slipping, and
  caroms by the same solver: it comes back at 0.35 of its speed into the wall, its forward roll
  lifts it 2/7 of that speed up the wall (a short hop), and along the wall it keeps most of its speed.
  Then it bounces and rolls by the usual laws.
- **The fielder** (first build, `e758220`): his prediction of a rolling ball (`fly_estimate` through
  `roll_from`) had it stop dead at the wall. A wall touch ends his track, after which he reads the
  ball by the snapshot read (agent-models §5.1, *A wall carom*).
- **The fielder after the review** (2026-12-09, Opus review P1): the first build was not one belief.
  Only his read of a ball already rolling had it stop dead; his read of a ball in the air, the
  snapshot read and the runners' reads all foresaw the exact carom. So he ran to a spot the ball
  never stopped at, while the runners knew where it went. Now his rolling read also caroms the ball
  (`ground::roll_path`), and every read is the same belief. The slow pickups of the first build were
  this error, so most of the first build's gain is gone (§5).
- **A ball held at the wall** (review P2-1): a ball that meets a wall again within 0.05 s of its last
  carom stops there (`WALL_HOLD_S` [E]). Along the curved fence the first build caromed up to 40
  times in 0.1 s and could end its path still moving; the review's stress probe (58,476 paths) now
  ends every path at rest or out of play.
- **Wall contact uses the ball's own size and weight** (review P3-2), not a fixed radius.

## 5. Effect

`wall_balls`, 300 games: doubles and triples fielded 88 m or more, 30° or more off centre:

| | main | first build | after review |
|---|---:|---:|---:|
| Doubles in 300 games (fielded 70 m+) | 807 | 974 | 873 |
| Corner/gap doubles and triples, pickup deciles 10/50/90%, s | 4.72 / 5.18 / 5.70 | 4.67 / 5.20 / 6.68 | 4.65 / 5.07 / 5.55 |
| same, share at 6.0 s or later | 4.6% | 21.7% | 3.6% |

(Recomputed 2026-12-09 from the saved CSVs, doubles and triples together; the first figures here,
4.7% and 23.2%, used a slightly different cut.)

600 games, seeds 0-599 (`examples/extra_base_rates -- 600 0`), main `d3af1b0` → branch:

| | main | first build | after review | MLB |
|---|---:|---:|---:|---:|
| Runner from first scores on a double | 105/509 = 20.6% | 156/601 = 26.0% | 109/557 = 19.6% | 38.1% |
| First to third on a single | 503/2368 = 21.2% | 474/2266 = 20.9% | 544/2371 = 22.9% | 30.9% |
| Second to home on a single | 627/1144 = 54.8% | 625/1152 = 54.3% | 654/1175 = 55.7% | 61.7% |
| Singles / doubles / triples / home runs | 6015 / 1596 / 35 / 1045 | 5853 / 1897 / 48 / 1040 | 5987 / 1750 / 58 / 1032 | |
| Doubles per team-game | 1.33 | 1.58 | 1.46 | 1.64 (2024) |

Standard run (300 games, seeds 0 [1000]), main → after review: runs 3.32 → 3.42 [3.41 → 3.39];
K% 19.5 → 19.4 [19.4 → 19.6]; reached on BIP 29.3 → 29.8% [29.5 → 30.0%]; GB hit .250 → .251
[.254 → .253]; LD .628 → .641 [.609 → .623]; FB .075 → .082 [.080 → .082]; no rules warnings.
(First build: runs 3.47 [3.56].)

Reading: with one belief, about 150 singles in 600 games become doubles (balls that roll to the wall
now come off it, and a fielder who ran to the wall must turn), and triples rise. The runner from first
on a double is back at main's rate (19.6%, within noise of 20.6%): the first build's +5.4 points came
from the fielder's wrong read, not from the wall. So the wall is not the cause of the 18-point gap to
MLB on that play. The first-to-third rate rises 1.7 points (about one standard error).

**The slow-pickup tail (review P2-3).** MLB's 21% at 6.0 s or later rests on 4 of 19 clips, three of
them timed at exactly 6.0 s; with 19 clips the share fits anything from about 5% to 25%. The sim's
3.6% is at the low edge of that, so the tail is not a firm gap.

## 6. Open

- Wall padding e_n and μ have no source; the warning track is not built (its surface would slow a
  ball before the wall, physics-spec §9.1 has a placeholder row).
- How well a real outfielder foresees a carom is not measured. He now foresees it from his own
  estimate of the roll (same belief as his other reads); a fielder who misjudges caroms would need a
  sourced error, not a dead stop.
- Hard caroms depend on the missing warning track and on rolling speeds: 25% of rolling balls meet
  the wall at 17 m/s or more (review P2-2). A ball rolling at 20-35 m/s into the left-field taper can
  climb it and go over fair (stress probe only, none in 300 games; review P3-3).
- The deep-ball relay rule reads the outfielder's distance while the ball is still in the air
  (review P3-1): compare with his spot before the pitch, and then restore the 105 mph fixture in
  `throw_choices` (seed 5 play 60, re-pinned at 0.93).
- The runner from first on a double (19.6% vs MLB 38.1%) needs another cause: the runner's choices,
  or how fast balls reach the corner.
