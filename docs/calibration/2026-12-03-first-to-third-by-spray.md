# First to third on outfield singles: MLB Statcast against the sim, by where the ball is fielded (2026-12-03)

Branch `claude/project-thread-4dvwhr`, from main `1d62884` (sim changes there, not merged; this note is copied to main). Parked by the owner 2026-12-03. Follows [of-throw-video §7](2026-12-02-of-throw-video.md#7-the-ground-bounce-fitted-to-field-measurements-2026-12-02-owner-chose-to-keep-it).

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

## 6. Where a straight-in grounder spends its time (2026-12-03)

`kstate_roll` part 2 (no tilt noise, 1500 rpm topspin, from home toward CF): a grounder of 80–105 mph at −8° to +7° makes 3–4 hops and starts to roll 20–50 m from home at 19–30 m/s, then rolls about 50 m to a 250 ft pickup at 2.6–3.9 s (100 mph at −3°: 2.80 s). So the roll is most of its time. The roll keeps the rolling resistance of the surface where it began to roll (`live.rs`, `roll_from`): a ball that starts to roll on the infield dirt keeps dirt's 0.22 on the outfield grass.

Constant rolling resistance cannot match MLB: for a 100 mph grounder picked up at about 76 m in 3.6 s (video), a constant deceleration of about 0.76 g is needed, and then no grounder rolls past about 80 m. A drag that grows with speed (dv/dt = −μ_r·g − c·v) with c ≈ 0.35 s⁻¹ gives both the pickup time and a roll of about 80 m past the roll start (balls in the gaps still reach the wall). K-State's fescue (§4) needs c ≈ 0.75 s⁻¹: a slower surface than an MLB outfield, so it is a bound, not the target.

Proposed (owner's decision, card of 2026-12-03): time about 30 more MLB grounders to the outfield from video (the 14 of of-throw-video §3 are a small base for a law that changes every grounder), then fit c to them and check against Statcast's fielded distances, K-State, doubles and the gaps.

## 7. Trial: grass drag that grows with speed, fitted to the video pickups (2026-12-03; owner chose to try; failed)

Built on the branch: a rolling ball slows at μ_r·g + c·v of the surface under it, and the law changes where the ball crosses from dirt to grass (physics-spec §9.2 already asks for this switch; before, a ball that began to roll on the dirt kept dirt's 0.22 on the grass). Fielders believe the same law. At a wall the roll keeps its law plus an even slowing that stops it there.

`runner_timing`, 300 games each; straight-in CF/RF singles, sim median secure by exit velocity, and the median of (MLB pickup − sim median for its EV) over the timed plays (of-throw-video §3):

| c (1/s) | GB secure <80 / 80–90 / 90–100 / 100+ mph | MLB later, GB (7 plays) | MLB later, LD (7 plays) | First to third, all singles |
|---|---|---:|---:|---:|
| main | 3.73 / 3.33 / 2.92 / 2.77 s | +0.92 s | +0.30 s | 24.8% (600 games) |
| 0 (law switch only) | 3.66 / 3.26 / 2.95 / 2.78 | +0.99 | +0.30 | 23.9% |
| 0.10 | 4.03 / 3.32 / 2.93 / 2.82 | +0.75 | +0.29 | 26.3% |
| 0.15 | 4.12 / 3.38 / 3.02 / 2.85 | +0.72 | +0.25 | 26.1% |

The drag hardly moves hard grounders: the outfielder meets them about 15–25 m into the grass, so the grass has little time to act. A value that delays a 100 mph grounder by 0.7 s (c ≥ 0.25 in `kstate_roll`) stops 80 mph grounders before 250 ft. So the missing time on hard grounders is not in the roll on the grass. It is before it: in the hops and roll through the infield (the bounce law is fitted only at 25° and 35°, physics-spec §9.2; hard grounders strike lower), or in where the outfielder meets the ball (Statcast: the sim's outfielder fields grounders 5–40 ft deeper than MLB's at the same exit velocity, §2).

Selection check on the video sample: the 13 timed plays found in Statcast sit at the 5th–98th percentile of fielded distance for their kind, fielder and exit velocity; the two slowest grounders (q01, p09) were fielded deeper than 93–98% of their kind. The sample is noisy but not one-sided.

`DRAG_GRASS` is set to 0 (off). The law switch at the dirt edge stays (spec conformity).

## 8. Timing the ball through the infield from video: not workable (2026-12-03)

Owner chose to time contact to the ball passing the infielders from the 40 downloaded highlight clips. Trial on clip 00 (Manzardo, 81 mph): the audio onset was not the contact (it fell 0.6 s before it, during the delivery); the home-plate camera cuts to the wide shot about 0.25 s after contact, and in the wide shot the ball first shows as a 2–3 pixel dot already on the outfield grass. So the passage past the infielders falls in or before the cut, and reading it needs 3–4 zoomed frame sets per clip with an uncertain result. Stopped after one clip.

## 9. Search for low-angle bounce measurements (2026-12-03)

Owner chose a lab source for bounces below 25°. Found and read:
- Brosnan, McNitt & Serensits 2011 (*J. Testing and Evaluation* 39(3), Penn State copy): pace at 0.44 rad only.
- Brosnan, McNitt & Schlossberg 2007 (*JTE* 35(6)): 0.44 and 0.61 rad only (already used, physics-spec §9.2).
- Cross 2002, "Grip-slip behavior of a bouncing ball" (*Am. J. Phys.*): a baseball at about 3 m/s on a wood block at 41°: not a field surface.
Not reachable (refused to automated fetch): Brosnan's 2007 dissertation ([PSU record](https://etda.libraries.psu.edu/catalog/7488), PDF 403), and Carré, Baker, Newell & Haake 1999, "The dynamic behaviour of cricket balls during impact and variations due to grass and soil type", *Sports Engineering* 2(3):145–160 ([SHU record](https://shura.shu.ac.uk/2162), bot wall): a cricket ball striking clay-loam pitches at a fast-medium bowler's speed and a low angle, the closest known measurement to a hard grounder's first bounce on infield dirt.

No baseball bounce on a field surface below 25° was found.

## 10. Brosnan's dissertation (2007) and the low-angle check (2026-12-03)

Owner supplied Brosnan, *Effects of Varying Surface Conditions on Baseball Field Playing Quality*, PhD dissertation, Penn State, 2007. Pennbounce could be set at 0.26 rad (15°), but every baseball measurement in it is at 0.44 or 0.61 rad (p. 69, Table 3: 0.539 and 0.443, all surfaces). It cites low-angle pace on cricket pitches (rolled clay): 0.75–0.91 at 0.24 rad (14°) and 32.0 m/s (Baker et al. 1998), and 0.834–0.907 (Adams et al. 2005) with about a 10% loss at 0.28 rad (16°). It also states that skinned infields lose more speed than cricket pitches (p. 220 and the skinned-infield survey section).

The sim's bounce, spinless (`pace_angle` throwaway example): at 14° and 32 m/s, dirt 0.734, grass 0.717; at 16°, 0.697 / 0.679; at 25°, 0.586 / 0.520 (fitted). So at a hard grounder's impact angle the sim's infield is at or just below the bottom of the cricket range, which is what a slower surface should give. **This check finds no sign that the sim's low-angle bounce keeps too much speed.** The unsourced parts left on a hard grounder's way through the infield are the rolling resistance on dirt (0.22) and when a hopping ball changes to rolling (`ROLL_VZ`).
