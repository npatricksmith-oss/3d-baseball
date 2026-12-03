# First to third on outfield singles: MLB Statcast against the sim, by where the ball is fielded (2026-12-03)

Branch `claude/project-thread-4dvwhr`, from main `1d62884`. Measurement only: no sim change. Follows [of-throw-video §7](2026-12-02-of-throw-video.md#7-the-ground-bounce-fitted-to-field-measurements-2026-12-02-owner-chose-to-keep-it).

## 1. Method

- **MLB.** Savant `statcast_search/csv`, regular-season singles 2023–2025 (`hfAB=single|`, `type=details`, monthly windows; 78,048 singles). A chance: runner on first, second empty, fielded by LF/CF/RF (`hit_location` 7/8/9): 15,110. The runner's result is read from the play text (`des`): "to 3rd" or "scores" = took third; "out at 3rd/home" = out. Where fielded: Statcast hit coordinates (Gameday's fielded spot).
- **Sim.** `runner_timing` (columns added: exit velocity, launch, spray, pickup point, fielder start), seeds 0–299 and 1000–1299, average fielders: 1,301 chances.
- Script: [analysis/statcast/first_to_third_spray.py](../../analysis/statcast/first_to_third_spray.py). "Straight" = fielded within 5° of the fielder's normal angle (LF −30°, CF 0°, RF +30°).

## 2. Result

| Took third (put out) | MLB 2023–25 | Sim |
|---|---:|---:|
| All outfield singles | 34% (0.8%) | 29% (1.7%) |
| LF / CF / RF | 17 / 37 / 45% | 19 / 38 / 26% |
| 0 / 1 / 2 outs | 29 / 31 / 41% | 24 / 22 / 39% |
| LF toward line / straight / toward CF | 19 / 6 / 25% | 22 / 9 / 27% |
| CF toward LF / **straight** / toward RF | 34 / **21** / 58% | 34 / **7** / 58% |
| RF toward line / **straight** / toward CF | 63 / **31** / 45% | 44 / **4** / 37% |

The gap is on singles fielded straight in at CF (−14 points) and RF (−27 points), at every exit velocity and for grounders and liners alike, and smaller on RF's other singles. LF and CF's side singles match. The game's mix of grounders, liners and flies by fielder matches MLB within 2 points.

**Where the ball is fielded.** At the same exit velocity the sim's outfielder fields grounders 5–40 ft farther from home than MLB's (median, e.g. GB 90–100 mph: LF 258 vs 237 ft, CF 288 vs 256, RF 256 vs 246), at 2.9–3.7 s. So the sim's ball reaches a deeper spot sooner: it keeps too much speed over the grass.

## 3. The runner's decision

On straight-in singles the held runners would lose the race in the sim's world by a median 0.8 s (benchmark throw: the fielder's real secure, his exchange, a noise-free throw). Only 0–3% of held runners would have been safe by more than 0.2 s. So the runner judges the sim's race correctly; he is not too timid. Sent runners are put out twice as often as MLB's (1.7% vs 0.8% of chances); that is a small, separate item.

Straight-in race, median (sim): secure 2.9–3.0 s, exchange 0.88 s, flight 2.2 (CF) – 2.5 s (RF), ball at third 6.0–6.3 s; runner at third 7.0 s. MLB video (of-throw-video §1): pickup 3.54 s, exchange 1.01 s, flight 2.04 s, ball at third 6.75 s; runner 6.94 s on close plays. The difference is the pickup.

## 4. An independent check on the grass: K-State's ground-ball trial

Hoyle & Knudson ([K-State Turfgrass, 2017](https://www.k-state.edu/news/turf/articles/2017/06/influence-of-tall-fescue-baseball-infield-mowing-height-on-ground-ball-speed.html)): a pitching machine set to 112.6 km/h (31.3 m/s) on a tall-fescue surface; time from insertion to a fielder 30.5 m away: 1.77 s (2.5 cm mow), 2.08 s (5 cm), 1.88 s (7.6 cm). Launch angle, height and spin not stated; journal paper not found; tall fescue is not an MLB turf.

The sim's grass (`GRASS`, throwaway example `kstate_roll`), the same ball over 30.5 m: 1.09–1.24 s for launches from +5° to 0°, 1.29–1.42 s at −5°, 1.51–1.60 s at −10°. Every launch is 0.2–0.7 s quicker than the shortest measured time. A 1.77 s run means a mean deceleration of about 16 m/s² from 31 m/s; the sim's rolling resistance is 0.28 g = 2.7 m/s². This agrees in direction and size with the video gap (grounders 0.6 s early at the outfielder).

## 5. Proposed (owner's decision)

Fit the grass loss (bounce on grass and speed-dependent rolling drag) to the K-State times, check it (not fitted) against the MLB video pickups and the Statcast fielded distances above, then remeasure first to third. Branch only; no merge without the owner.
