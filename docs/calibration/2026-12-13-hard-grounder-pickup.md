# Hard grounders to the outfield: a random MLB video sample against main `21448dd` (2026-12-13)

Question (coordinator, after the roll air-drag merge): hard grounders reach the outfielder 0.5–1.1 s too early (of-throw-video §3, first-to-third note §11, §15–16). Find the physical cause with a source and fix it.

## 1. Result

- **The gap is much smaller than the old sample said.** With a random sample of MLB clips and the game on main `21448dd` (air drag on the ground, grass μ_r 0.10), an MLB outfielder picks up a straight-in ground-ball single about **0.3 s** later than the game's outfielder at the same exit speed and launch angle (median of 24 timed plays +0.37 s; mean +0.31 s). Ten more plays were hidden by a camera cut before the pickup; those are early pickups, so the true median is smaller still, about 0.2–0.35 s.
- The old 0.5–1.1 s came from 6 grounders in clips picked for runners going first to third, timed against the game before the air drag. Those clips favour slow pickups (a runner goes to third more often when the ball is slow to the outfield).
- **The flight is right.** Statcast's distance for grounders is the first touch of the ground. MLB grounders at 95+ mph (Savant, 1–3 June 2024, 238 balls) land at 30 ft (launch −5° to 0°), 70 ft (0°–5°) and 120 ft (5°–10°), median. The game's ball lands at 33, 66 and 112 ft (`kstate_roll`). So what is left is on the ground, not in the air.
- **No sourced physics was found for a fast ball (15–45 m/s) on grass.** Turf standards measure ball roll at 2–5 m/s only. A speed-dependent grass loss of the standard form (deceleration a + b·v, DIN 18035-7 as described by Kolitzus, ISSS) was tried in a one-ball check. b = 0.15–0.20 /s closes the hard-ball gap, but it makes 70–81 mph grounders much slower than the few MLB soft grounders timed before (q19, q01, p09). It was not built.
- **Decision: no change to the game.** The residual is about one reading error of the coarse clips plus the censoring. It has no source, and the only law that closes it disagrees with the soft balls. The new sample and tools are kept for a future source.

## 2. Method

- Plays: Savant 2024–2025 regular-season singles, ground balls, hit location CF or RF (8 or 9), May, July and August of each year (11,700 singles; the other months' queries came back empty). Highlight clips matched by play id through the stats API ([find_hard_gb_clips.py](../../analysis/video/find_hard_gb_clips.py)). Unlike the 2026-12-02 search, any base state is used, so the clips are mostly RBI singles, not first-to-third plays. About 1 single in 4 had a clip. Kept: straight-in balls (spray within 10° of center for CF, 15–35° for RF), launch −10° to +5°.
- Drawn at random: 30 clips at 98–112 mph and 20 at 80–95 mph.
- Timing as in of-throw-video §2: contact from the bat crack (`onset.py`), checked against frames. Three clips had a wrong onset; one (c06) was fixed from the frames, the others dropped. Pickup is the frame where the ball reaches the glove, read from 0.067 s strips (`multi.py`), ±0.05 s ("fine"), or ±0.1–0.15 s where the camera is far or the ball is too small ("coarse").
- Kept: 24 timed plays, 10 cut before the pickup (lower bounds), the rest dropped (wrong onset, a replay after a cut, or not a straight-in ball). Table: [gb_pickups_2024_25.csv](../../analysis/video/gb_pickups_2024_25.csv).
- The game: `secure_all`, 400 games from seed 0 on `21448dd`. The game's first secure on singles fielded by CF or RF, the same spray and launch limits. Each MLB play is paired with the median of the game's plays within ±3 mph and ±3° of it.

## 3. MLB against the game

| Exit speed | MLB timed (n) | MLB median pickup | Game median secure (n) | Game median depth | Statcast depth, MLB plays |
|---|---:|---:|---:|---:|---:|
| 84–95 mph | 8 | 4.0 s | 3.62 s (93, 85–95 mph) | 261 ft | 236 ft |
| 98–105 mph | 12 | 3.5 s | 3.23 s (130, 100–105) | 269 ft | 259 ft |
| 105–111 mph | 4 | 3.9 s | 3.18 s (142, 105+) | 274 ft | 278 ft |

Paired by play: median +0.37 s, mean +0.31 s, range −0.35 to +0.95 s. The 8 "fine" plays only: median +0.14 s. Plays cut before the pickup (10, mostly 98–111 mph) were last seen without the ball at 2.75–3.75 s; most of them were early. If each is counted at its bound, the 98–111 mph median falls from 3.5 to about 3.35 s.

## 4. Why not a fast-roll law

One-ball check (`gb_video_check`, straight out, 1,500 rpm topspin, no bounce noise), time to the Statcast depth, median gap over the 23 plays with a usable depth, and the soft grounders of first-to-third §16:

| Grass law | Median gap, 23 plays | q19 (81 mph, MLB 4.25 s) | q01 (71 mph, MLB 4.40 s) |
|---|---:|---:|---:|
| main: μ_r 0.10, no speed term | +0.61 s | 4.32 s | 6.08 s |
| a + b·v, b 0.10 /s, μ_r 0.085 | +0.43 | 4.62 | 8.02 |
| b 0.15, μ_r 0.077 | +0.30 | 4.81 | stops at 268 ft |
| b 0.20, μ_r 0.069 | +0.14 | 5.04 | stops at 253 ft |

(μ_r is lowered with b so that the slow-roll data of note §16, about 1 m/s² at 3 m/s, still hold. The one-ball gap is larger than the game's paired gap because Statcast's fielded spot for a grounder is often wrong: c12, c24 and c06 at 184–203 ft would need a 100 mph ball to average 16 m/s; and a game outfielder charges.) Also tried: the ball's spin at contact. Backspin instead of topspin makes the game's ball *faster* (it carries farther before the first bounce), so spin is not the cause. Topspin of 1,500 rpm is the case closest to MLB.

The game's roll law (`roll_at`) can not take a speed term above about 0.15 /s with the air on (the closed form needs decel > drag²/4·air, review P3-1). A second closed form for larger drag was written and tested in the probe; it is not kept, because the term is not built.

## 5. Open

- What makes a hard grounder lose more speed on grass than a soft one is not measured anywhere found. A radar or high-speed camera test of a baseball at 20–40 m/s across an MLB infield and outfield would settle it.
- Soft grounders (below 85 mph) were not resampled. The old soft-ball times (q19, q01, p09, q00) disagree with each other; a random sample like §2 at 65–85 mph would show whether the game's soft grounders are too slow.
