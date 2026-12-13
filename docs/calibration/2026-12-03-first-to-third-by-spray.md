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

## 11. The infield laid out by the rule book; the gap at the same launch angle (2026-12-04)

Branch `claude/project-thread-3kgz8s` (main `3c1736b` with the branch above merged in: the rolling law changes at a surface edge, grass drag off).

**Rule-book fix.** The game's infield dirt was a 95-ft circle about home, so the whole diamond was dirt and the skin behind second ended at 95 ft. OBR 2.01(a) puts the outer grass line at a 95-ft radius about the center of the pitcher's plate (155.75 ft from home straight to center), and Appendix 1 (Diagrams 1 and 3) shows grass inside the diamond, with dirt only in the 26-ft home circle, the 18-ft mound, 13-ft cuts about the bases and 6-ft base paths. Built as `Field::surface_at` (physics-spec §9.1 "Reference layout"; test `infield_surfaces_follow_the_rule_book`).

| 600 games (seeds 0 and 1000) | main | + roll law switch | + rule-book infield |
|---|---:|---:|---:|
| Runs per team-game | 2.80 [2.62] | 2.81 [2.62] | 2.70 [2.73] |
| GB hit rate | .245 [.230] | | .231 [.223] |
| First to third, all singles (`runner_timing`) | 22.0% | | 23.3% |

The changes are within run-to-run noise (about ±1 point on first to third). Straight-in CF/RF grounders are picked up at the same times as before (median secure 3.80 / 3.20 / 3.12 / 2.73 s for <80 / 80–90 / 90–100 / 100+ mph).

**Grass drag again, now that the diamond is grass.** c = 0.15 and 0.30 1/s: secure 4.09 / 3.37 / 3.12 / 2.74 and 4.33 / 3.56 / 3.26 / 2.88 s; first to third 24.8% and 26.1%; straight-in CF/RF took third 10% and 13% (MLB 21–31%). As in §7, the drag slows soft grounders and hardly moves hard ones. Left off.

**Fielded depth at the same exit velocity and launch angle.** Savant 2024 regular-season singles (April–September, 25,860), grounders (launch < 10°) fielded straight in by CF or RF, against the sim (`runner_timing`, this branch), median distance from home by 10-mph and 5° bins. Where both have 10 or more balls or close to it, the depths agree within about 10 ft (100+ mph: 5–10° MLB 267 / sim 263 ft, 0–5° 255 / 253, −5–0° 249 / 258; 90–100 mph: 5–10° 256 / 257, 0–5° 248 / 252, −5–0° 251 / 254). So §2's "the sim fields grounders 5–40 ft deeper" came from the mix of launch angles (at 100+ mph the sim has 50% of these grounders at 5–10°, MLB 39%), not from the ball's way along the ground. That mix is the batter's, not this item's.

**The timed MLB grounders at their own launch angle and depth** (of-throw-video §3; launch, depth and angle from Savant's game feed):

| Play | EV, launch | Fielded | MLB pickup | Sim, same EV and launch bin |
|---|---|---|---:|---|
| q09 | 108.5 mph, 3° | 215 ft | 2.88 s | 2.75 s at 253 ft |
| p26 | 101.2, 4° | 254 ft | 3.57 | 2.75 at 253 ft |
| p30 | 101.4, −1° | 228 ft | 3.80 | 2.70 at 258 ft |
| p11 | 96.8, −13° | 249 ft | 4.50 | 3.33 at 238 ft |
| q19 | 81.1, −19° | 219 ft | 4.25 | 3.32 at 237 ft |
| q01 | 71.2, −4° | 278 ft | 4.40 | 3.58 at 230 ft |

At the same exit velocity, launch angle and depth, the MLB ball reaches the outfielder 0.5–1.4 s later in five of six plays (q09 by about 0.5 s, allowing for its shallower pickup). So the gap is on the ball's way through the infield and onto the grass, as §7 said, now with launch angle held equal. The lab bounce data (§9–§10) do not show a faster bounce. What is left without a source is how a fast, low ball slows in grass: the sim's hard grounder hops three times in the first 20–35 m and then "rolls" at 25–30 m/s at a constant 0.28 g; a ball whose lower part runs through the grass blades at that speed may lose much more. No measurement of that was found (searches of turf literature: ball-roll tests are at 2–5 m/s).

## 12. Remeasured on main `d3af1b0` (2026-12-09)

Since §11: outfielders' and infielders' start (0.15 s), curved base paths, corner gather, the measured infield exchange. `runner_timing` (600 games; its one-throw-per-release check removed, since a release can now come without a throw choice of its own) against Savant 2024 singles (April–September, same script):

| Took third | MLB 2024 | Sim |
|---|---:|---:|
| All outfield singles | 34% (5,042) | 28% (1,290) |
| LF / CF / RF | 17 / 37 / 46% | 22 / 27 / 33% |
| CF straight in | 21% | 3% |
| RF straight in / toward CF | 32 / 45% | 7 / 22% |
| RF toward the line, LF toward the line | 63, 20% | 75, 32% |

Straight-in races, sim median (benchmark throw): CF grounders secured 3.03 s, liners 2.96 s; RF 2.90 / 3.15 s; held runner would lose by 0.7–1.0 s. The actual catch-to-release on these plays is 0.98–1.05 s when the runner holds (MLB video, of-throw-video §1: 1.01 s), so the benchmark's 0.85 s overstates the margin by about 0.15 s; the exchange is not the gap.

**Trial: the bounce fitted to the survey's MLB fields only** (Brosnan & McNitt 2005, Tables 1 and 9: MLB skinned 0.539, mean of 4; MLB turf 0.430, mean of 2; the fit uses all fields, 0.562 / 0.479). Ploughing p 0.0114 (dirt) and 0.0218 (grass); pooled 0.61/0.44 rad check 0.813 against 0.822 measured (passes). Straight-in grounders secured 0.07 s later; first to third 28% unchanged, straight in CF 1%, RF 6%. Not kept: no effect.

**Skid-to-roll.** When a hopping ball is switched to rolling (`ROLL_VZ`), its horizontal speed is kept and its spin is set to rolling. A sphere that still slips at that moment (up to 12 m/s at the contact point for 100–105 mph grounders at −3° to +2°, `skid_probe`) should first slide at the surface's friction μ·g and end rolling at v − (2/7)·slip (I = 0.4·m·r²). Worked by hand for 100 mph at −3°: about 0.09 s later at 250 ft. A physics error, but too small to be the gap.

So the cause stands as in §7 and §11: the MLB ground ball reaches the outfielder 0.5–1.4 s later at the same exit speed, launch and depth, and no measurement of how a fast, low ball slows over grass has been found. Liners straight in are short by a similar margin with a smaller pickup gap (about 0.2–0.3 s, of-throw-video §3), so part of the liner gap is not yet traced.

## 13. Skid to roll built (2026-12-09)

Built on the branch as physics-spec §9.2 "Skid to roll" (commit `a4742e5`). `kstate_roll` part 2 (straight-in grounders, 1,500 rpm topspin): reaching 250 ft 0.00–0.14 s later (100 mph at −3°: 2.73 → 2.82 s; 80 mph at −3°: 3.60 → 3.74 s; balls already rolling when they land, +7°, unchanged). `runner_timing`, 600 games: first to third 28 → 27% (noise), straight in CF 3%, RF 9%; straight-in grounders secured 3.03 → 3.07 s (CF), 2.90 → 2.97 s (RF). Standard run in the ledger. It corrects the physics; it does not close the gap.

## 14. How much the unsourced sliding friction moves the result (2026-12-09, Opus review P2-1)

The slide's friction is the bounce μ (0.45 grass, 0.55 dirt), an unsourced placeholder. Scratch builds with only the slide's μ scaled (not kept):

| Slide μ | Runs seed 0 [1000] | GB hit | LD hit | 100 mph at −3°, to 250 ft | 80 mph at −3° |
|---|---:|---:|---:|---:|---:|
| no slide (main) | 3.32 [3.41] | .250 [.254] | .628 [.609] | 2.73 s | 3.60 s |
| ×0.7 | 3.34 [3.42] | .252 [.254] | .624 [.603] | 2.76 | 3.68 |
| ×1.0 (branch) | 3.28 [3.41] | .251 [.252] | .623 [.607] | 2.82 | 3.74 |
| ×1.3 | 3.29 [3.37] | .252 [.247] | .624 [.609] | 2.86 | 3.78 |

Every game measure stays within 300-game noise across the range; a straight-in grounder's arrival moves by ±0.04–0.06 s. The value matters little for games today.

## 15. Air drag on a ball on the ground (2026-12-10)

Branch `claude/project-thread-72o8a1`, from main `ca56564`. **Cause found:** a ball rolling or sliding on the ground had no air drag in the game. In flight the air takes ρ·A·C_D·v²/(2·m); on the ground the roll used only μ_r·g (0.28 g on grass) and the slide only μ·g. For a grounder rolling at 28 m/s the air is worth another 4.4 m/s² (6.2 m/s² while it slides; *corrected 2026-12-13, review P2-2: first version said 2–4 m/s²*), as much as the surface's law or more, and it falls with the square of speed, so it slows hard grounders much more than soft ones: the shape that a law linear in speed could not give (§7). Built as physics-spec §9.2 "Air drag on a rolling or sliding ball": C_D 0.45 (the flight model's own drag law at a rolling ball's spin; smooth-sphere data 0.44–0.52), divided by 1 + 0.4 for a rolling ball (the ground must also slow its spin). Tests: closed-form roll and slide against a step-by-step integration.

**Straight-in grounders, one ball each** (`roll_air_check`, `kstate_roll` part 2; no bounce noise, 1,500 rpm topspin), time to the depth where MLB's outfielder fielded it (§11):

| Play | EV, launch, depth | MLB pickup | Before | With air drag |
|---|---|---:|---:|---:|
| q09 | 108.5 mph, 3°, 215 ft | 2.88 s | 2.02 s | 2.15 s |
| p26 | 101.2, 4°, 254 | 3.57 | 2.78 | 3.07 |
| p30 | 101.4, −1°, 228 | 3.80 | 2.37 | 2.72 |
| p11 | 96.8, −13°, 249 | 4.50 | 3.53 | 4.13 |
| q19 | 81.1, −19°, 219 | 4.25 | 4.14 | 4.96 |
| q01 | 71.2, −4°, 278 | 4.40 | 5.72 | stops at 236 ft |

Hard grounders now arrive 0.1–0.6 s later; MLB's are still 0.4–1.1 s later than the sim's. The two soft ones were already slower than MLB and are now slower still (q01's Statcast depth is doubtful: of-throw-video §4 says its hit coordinates would need a 119 mph throw). So the shape has moved the right way at the top and the wrong way at the bottom: the constant μ_r 0.28, fitted at M4 to a 110 m roll with no air, is now too high for slow balls (on open grass a ball rolling from 25 m/s now stops in 73 m instead of 114 m, and from 15 m/s in 34 m instead of 41 m; *corrected 2026-12-13 after the Opus review P2-2: the first version said 77 → 74 m, but that ball met the wall*). μ_r has no source (physics-spec §9.1); it is not changed here. K-State (§4), 31.3 m/s over 30.5 m on fescue: 1.14–1.64 s (before 1.14–1.57 s), measured 1.77–2.08 s.

**Games** (600, seeds 0 and 1000; `runner_timing` with the same Savant 2024 singles as §12):

| | Before (`ca56564`) | With air drag |
|---|---:|---:|
| Runs per team-game | 3.38 [3.52] | 3.23 [3.52] |
| GB hit rate | .249 [.248] | .243 [.239] |
| First to third, all OF singles (MLB 34%) | 30% | 29% |
| CF / RF straight in (MLB 21 / 32%) | 3 / 13% | 4 / 10% |
| Straight-in CF grounders secured, 100+ / 90–100 mph | 2.95 / 3.20 s | 3.15 / 3.48 s |
| Straight-in RF grounders secured, 100+ / 90–100 mph | 2.68 / 2.92 s | 2.93 / 3.30 s |
| Held runner's margin (benchmark throw), CF / RF 100+ mph GB | 0.86 / 0.81 s | 0.78 / 0.70 s |

Outfielders now meet straight-in grounders 0.2–0.4 s later and 5–8 ft shallower (they charge more). The held runner would still lose the race by 0.3–0.8 s, so first to third does not move past noise. This change corrects a physics error and closes about a third to a half of the pickup gap; it does not close the first-to-third gap. What is left on hard grounders is still 0.4–1.1 s with no measurement behind it (§11: the infield bounces and how a fast ball runs through grass blades).

## 16. Grass rolling resistance refitted with the air's drag on (2026-12-13)

Branch `claude/project-thread-nj4cc3` (the §15 branch rebased on main `d6fbb72`). Opus review of §15 ([file](../reviews/2026-12-10-opus-roll-air-drag-review.md)): physics right, but μ_r = 0.28 on grass was set at M4 only so that a 25 m/s grounder rolls about 110 m with **no air**; with the air's drag that roll fell to 73 m and ground-ball doubles fell by two thirds.

**Sources looked for.** No measurement exists of a baseball's rolling loss on grass at game speed (searched turf-science work: Penn State's PennBounce and surveys measure bounce pace only; K-State's 2017 trial, §4, times a machine ball from "insertion into the machine", so its feed delay and launch are unknown, and it is 1-inch tall fescue, not an MLB outfield). What exists is slow rolls of other balls on grass, where the air is small and the constant term is all:

| Source | Ball, grass | Speed | Deceleration | As μ_r (decel / g) |
|---|---|---|---|---|
| Baker 1990, ASTM STP 1073 ("Standards for the playing quality of artificial turf for association football"), British natural pitches | soccer ball | ramp, 2.5–3.2 m/s | 0.45–1.5 m/s² (90% of pitches) | 0.05–0.15 |
| Stimpmeter definition, 10-ft green | golf ball, ~3 mm | 1.83 m/s | 0.55 m/s² | 0.06 |
| MLB video, q19 (81 mph, −19°, 219 ft, 4.25 s; slowest ball, rolls most of its way) | baseball, MLB grass | to 10 m/s | (fit below) | 0.06–0.10 |

A baseball sits deeper in 1–1.5-inch outfield grass (Camden Yards 1¼ in.; Twins ⅞–1 in.) than a soccer ball does, so a value toward the top of the soccer range is reasonable; that is a judgment, not a measurement. The other video balls do not constrain μ_r: the three hard ones are 0.5–1.1 s early whatever μ_r is (their gap is in the infield hops, §11), and the soft ones disagree with each other (p09, 73 mph 8°, 276 ft at 4.65 s and q01, 71 mph −4°, 278 ft at 4.40 s say soft balls run far; q00, 73 mph 10°, 179 ft at ~4.1 s says they run short; Statcast's fielded spots are doubtful for soft balls).

**One-ball check** (`roll_air_check`, C_D 0.45), time to MLB's fielded depth:

| μ_r | q09 (2.88) | p26 (3.57) | p30 (3.80) | p11 (4.50) | q19 (4.25) | q01 (4.40) | 25 / 15 m/s roll on open grass |
|---|---:|---:|---:|---:|---:|---:|---|
| 0.28 | 2.15 | 3.07 | 2.72 | 4.13 | 4.96 | stops 236 ft | 73 / 34 m |
| 0.14 | 2.13 | 2.96 | 2.66 | 3.82 | 4.41 | 6.58 | 113 / 58 m |
| 0.10 | 2.12 | 2.93 | 2.65 | 3.75 | 4.32 | 6.08 | 136 / 74 m |
| 0.06 | 2.12 | 2.91 | 2.63 | 3.70 | 4.25 | 5.76 | 174 / 102 m |

**Chosen: μ_r = 0.10 on grass** [E, range 0.05–0.15]. Dirt stays 0.22 (also unsourced; not in this task).

**Games** (standard run, 300 games at seeds 0 [1000]; doubles from `extra_base_rates`, 600 games from seed 0; ground-ball doubles from `wall_balls`, 300 games, hits secured past 70 m, launch below 10°):

| | main `d6fbb72` (no air on the ground) | air drag, μ_r 0.28 | 0.14 | **0.10** | MLB 2024 |
|---|---:|---:|---:|---:|---:|
| Runs per team-game | 3.33 [3.37] | 3.10 [3.33] | 3.21 [3.34] | 3.17 [3.16] | 4.39 |
| GB hit rate | .254 [.253] | .244 [.245] | .241 [.241] | .239 [.238] | ≈.24 |
| Doubles per team-game | 1.25 | 1.03 | 1.15 | 1.21 | 1.60 |
| Triples per team-game | 0.013 | 0.012 | 0.013 | 0.023 | 0.14 |
| Ground-ball doubles (300 games) | 157 | 50 | 93 | 111 | |
| Hits that reached the wall rolling | 117 | 70 | 74 | 81 | |
| First to third on a single (taken) | 22.2% | 21.9% | 20.6% | 20.8% | 34% |
| First to home on a double (taken) | 26.8% | 29.9% | 29.0% | 31.0% | 39% |

K%, BB%, HR/PA and PA move by no more than noise in any column; no rules warnings. With μ_r 0.10 the air's drag costs 3% of doubles instead of 18%, and about 70% of the ground-ball doubles come back. Runs at seed 1000 fall 0.2 against main, about the sets' spread; seed 0 by 0.16. Fewer GB hits with a lower μ_r: a quicker ball reaches the infielders sooner, so fewer beat the throw. MLB 2024 doubles and triples: Baseball-Reference league batting.

**Open.** The hard-grounder gap (0.5–1.1 s early) is in the infield hops and is not touched by μ_r. A sourced measure of grass rolling loss for a baseball at 10–30 m/s would replace the judgment above; a ramp test with a baseball on an MLB outfield, or timed roll-outs from MLB video of balls that die in the outfield, would do it.

## 17. Hard grounders remeasured with a random video sample (2026-12-13)

[2026-12-13-hard-grounder-pickup.md](2026-12-13-hard-grounder-pickup.md): 24 ground-ball singles to CF/RF timed from clips drawn at random (any base state). On main `21448dd` the MLB outfielder picks the ball up about 0.3 s later than the game's at the same exit speed and launch (median +0.37 s; smaller with the 10 plays cut before the pickup), not 0.5–1.1 s. The first touch of the ground matches Statcast. No game change: no source, and a speed-dependent grass loss that closes the rest makes soft grounders too slow.
