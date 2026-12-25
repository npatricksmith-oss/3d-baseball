# How far a fielder reaches, stretches and dives: sources and MLB checks (2026-12-07)

Branch `claude/project-thread-ri54w4` from main `edeb66a`. Task (coordinator, for the owner's goal of a sourced physical baseline): the fielder's reach, stretch and dive and the glove's error when he is stretched out had no source (`REACH`, `STRETCH`, `DIVE`, `DIVE_LUNGE_S`, k_reach, k_dive, `K_EXTEND`; [glove-muffs note](2026-12-05-glove-muffs.md), open item). Find measured values, replace the unsourced ones, and check with MLB data.

## 1. Result

- **Three of the four distances have a source and keep their values:** the reach on his feet (1.0 m), the stretch on his feet (0.4 m) and the dive (1.5 m). **The dive's time has a source and changes: 0.3 s → 0.5 s** (`DIVE_LUNGE_S`).
- **The glove's error when he is stretched out has no source** (k_reach 0.3, k_dive 1.0, `K_EXTEND` 1.5). No lab measure of hand error at full stretch was found. They stay as they are, marked unsourced. With them, right fielders catch 68% of the flies they dive for; SIS's average right fielder catches 54% (about 30 such dives in 300 games: about 1.5 standard errors, not a match). The error nearly doubled 1 cm past the reach, which is not physical (review P2-4); fixed after the merge (owner, 2026-12-07; §6).
- **MLB check, catch rate by distance and time (Statcast, 413,725 balls):** where there is about 4 s from the pitch to the ball coming down, the sim's outfielders catch half the balls at the same distance as MLB's, within 1 ft. On quicker liners (3.2–3.6 s) they fall 3–4 ft short; on longer flies (4.4–5.2 s) they get 2–5 ft further. This checks the standing reach and the running, not the dive: few catches near the line are dives, and the check does not move with the lunge (review P2-3). On liners Statcast's distance to the catch point and the sim's to the landing point differ by 5–13 ft, so the short rows do not show the cause. The better evidence on the running is the jump: Statcast's outfielders cover 33.6 ft toward the ball in the first 3 s after the pitch, the sim's 29.6 ft.
- **Full games** (standard run, seed sets 0 [1000]): runs 3.83 → 3.84 [3.81 → 3.83]; dives 2.2 → 2.0 a game (`dive_probe`, seeds 1000–1299; SIS-based estimate 2 to 3). Same games within noise.

## 2. Sources

| Value | Sim | Source | Measured |
|---|---|---|---|
| `REACH`: glove from the body's centre, on his feet | 1.0 m (kept) | ANSUR II, US Army 2012 anthropometric survey, public male file ([Penn State OpenLab](https://www.openlab.psu.edu/ansur2/)): the 544 men 1.83–1.93 m tall (mean 1.86 m) | Arm span 1.920 m (SD 0.056), so 0.96 m from the midline to the fingertips. A ball in the web is taken at about the fingertips |
| same | | Ficklin, Dapena & Brunfeldt 2016, *J Sport Health Sci* 5:361, Table 1 (PMC6188574): nine college players sliding head-first into a base | Hand 0.96 ± 0.09 m ahead of the centre of mass at base contact |
| `STRETCH`: lean past arm's length, feet on the ground | 0.4 m (kept) | Duncan, Weiner, Chandler & Studenski 1990, *J Gerontol* 45:M192, the functional-reach test (how far past arm's length a man reaches forward with his feet fixed) | About 0.42 m for men of 20–40 (16.7 in). The age norm is as clinical references give it; the paper's table was not read |
| `DIVE`: glove past `REACH` from a dive | 1.5 m (kept) | Monteiro et al. 2022, *Sci Rep* 12:18493 (PMC9630263): six goalkeepers (1.85 m) diving from a set stance at a ball hung 3.5 m to the side and 1.6 m up | Centre of mass moved 1.36–1.54 m sideways on average (by rule and by side, the paper's text), 1.44–1.68 m in all |
| `DIVE_LUNGE_S`: time to lay out the dive | **0.3 → 0.5 s** | same | 1.44–1.68 m at 2.84–3.18 m/s average, from the low point of the push to the top of the dive: 0.51–0.53 s |

Limits:
- **The goalkeeper source covers a dive from a set stance to the side only** (Opus review P2-1). About two dives in three in the game are by a fielder running at 5–6 m/s at a ball within 30° of his run (OF 72 of 136, IF and P 319 of 472, seeds 1000–1299). For those the source does not apply: the sim runs him at full speed to the capture and adds up to 1.5 m (mean 0.73 m), while a real diver on the run moves ballistically at about his running speed, his hand about 0.96 m ahead of his centre of mass (Ficklin, head-first slides; his centre of mass 7.63 m/s against 8.42 running through). The window measured starts after the keepers' sink, so for a set fielder 0.5 s is at the short end; the sim's linear growth of the extension from the first read gives short, late dives a little too much. Modelling the dive relative to his motion is a task (§5).
- The stretch's source is a forward lean, feet fixed, arm at shoulder height (another measure: 0.2076 of height, 0.39 m at 1.86 m; Age 2015, PMC4312309). To the side the lean is about 0.8 of that (PMC6686713), and a moving fielder can also take a lunge step, which the test does not allow (review P3-2).
- (*Both limits above and here were removed on 2026-12-25: [infield-reach note](2026-12-25-infield-reach.md).*) The reach is a circle round the body, the same at every height. At a ball at the knees a standing man reaches less far; there he bends or stretches, which the stretch covers.
- Not sourced and not changed: `STRETCH_COST_S` (0.3 s off balance after a stretch), `DIVE_GETUP_S` (1.5 s), `DIVE_MAX_Z` (1.2 m), `OF_DIVE_MIN_P` (0.5).

**The glove's error at full stretch.** The form the motor-control literature gives is that the hand's end-point scatter rises with the movement's average speed, distance over time (Schmidt, Zelaznik, Hawkins, Frank & Quinn 1979, *Psychol Rev* 86:415). The coefficients for a whole-body lunge were not found, and the lab values (a stylus over tens of cm) do not carry to a 1.5 m dive. So the three glove terms stay unsourced. The check is SIS's dive results: the average right fielder catches 54% of the balls he dives for, the sim's right fielders 68% of the flies they dive for (about 30 in 300 games, about 1.5 standard errors; all outfielders 60%; [dive-rate note](2026-11-13-dive-rate.md) has the SIS links). Schmidt's law would also say the slower lunge spreads the glove less at full layout; `K_EXTEND` is not changed (review P2-4).

## 3. The MLB check: catch rate by distance and time

**Data.** Savant's catch-rate breakdown ([statcast_catch_probability](https://baseballsavant.mlb.com/statcast_catch_probability), the chart's data at `?hang_time=all`, fetched 2026-12-07, every tracked season): balls to the outfield by opportunity time (pitch release to the ball coming down, 0.1 s) and distance (the outfielder's spot at the hit to where the ball came down, 5 ft), with the share caught. Saved as `analysis/statcast/data/catch_rate_grid.json`. The labels are bin centres: the counts rise as 1 : 2 : 3 with distance, as rings of equal width do. Savant shows no 0 ft bin.

**Sim.** `sim/crates/bb_game/examples/catch_grid.rs`: every fair ball that comes down at least 45 m out and is not a home run; the same two measures, from the nearest outfielder's spot at the release; caught by anyone before it touches the ground or a wall. 600 games (seeds 0–599, four runs of 150). Analysis: `python3 -I analysis/statcast/catch_grid.py analysis/statcast/data/catch_rate_grid.json <csv>`. The distance at which half are caught is a logistic fit within 30 ft of MLB's 50% point, per 0.2 s.

| Time (s) | MLB 50% (ft) | Sim before | Sim after | After − MLB |
|---|---|---|---|---|
| 3.0 | 34.9 | 34.2 | 34.9 | 0.0 |
| 3.2 | 41.2 | 36.8 | 37.1 | −4.1 |
| 3.4 | 47.0 | 42.5 | 42.6 | −4.4 |
| 3.6 | 52.3 | 49.6 | 49.6 | −2.6 |
| 3.8 | 57.5 | 57.5 | 57.5 | −0.1 |
| 4.0 | 62.4 | 62.6 | 62.5 | +0.1 |
| 4.2 | 67.2 | 68.3 | 67.9 | +0.7 |
| 4.4 | 72.5 | 74.8 | 75.0 | +2.5 |
| 4.6 | 77.7 | 82.3 | 82.6 | +4.9 |
| 4.8 | 82.9 | 85.4 | 85.4 | +2.5 |
| 5.0 | 88.7 | 92.3 | 91.9 | +3.2 |
| 5.2 | 94.7 | 100.1 | 99.9 | +5.2 |

About 230–340 sim balls in each fit window, so a row's sim value is good to about ±2 ft. The spread of the edge (25% to 75%) is 8–15 ft in both. Catch rate by distance from MLB's 50% line, all times pooled (after): 30–40 ft inside 0.972 (MLB 0.990), 10–20 ft inside 0.944 (0.926), 0–10 ft inside 0.775 (0.754), 0–10 ft outside 0.259 (0.251).

**Reading.** The reach, stretch and dive add the same distance at every time. The sim's offset changes sign with time (short on quick balls, long on slow ones), so it comes from how fast the outfielder gets going and how fast he runs later, not from the reach. Statcast's jump (feet covered toward the ball in the first 3 s after the pitch, plays with a catch rate of 90% or less; league average of the 2024 leaderboard, `f_bootup_distance` less the player's margin over the league, weighted by plays: 33.6 ft) against the sim's (same plays, by MLB's catch rate for the ball's cell: 29.6 ft) says the sim's outfielder starts slower. His reaction (0.35 s) and his acceleration (1.0 s) are unsourced [E] (`FielderAttrs::average`). A lead for another task; not changed here.

**What the check cannot tell.** Statcast's "distance needed" is to where the catch is made on the best route; the breakdown page says to where the ball landed. The sim uses where it lands (or first touches a wall). For high flies the two differ by about 3 ft; for liners by 5–13 ft (review P2-3, from the oracle: 95 mph at 12° is 13 ft from where it lands when it passes 1.5 m up), so the short-time rows do not separate the reach from the running. Balls far from every outfielder (more than 10 ft past MLB's 50% line) are caught 5–13% of the time in the sim against about 1% in MLB: infielders taking shallow flies. Savant's set may leave out balls an infielder caught. Past 5.2 s (deep flies, often at the wall) the sim's edge is 14–19 ft further out than MLB's; the wall's effect is not checked here.

## 4. What changed

- `bb_game::live`: `DIVE_LUNGE_S` 0.3 → 0.5 s; the sources on `REACH`, `DIVE`, `DIVE_LUNGE_S`, `STRETCH`; `K_EXTEND`, k_reach and k_dive marked unsourced. `REACH_M` exported for the probe.
- agent-models §5.3 (new item "Sources for the reach, the stretch and the dive") and §5.4 (table).
- `examples/catch_grid.rs`, `analysis/statcast/catch_grid.py`, `analysis/statcast/data/catch_rate_grid.json`.

- Tests re-pinned for the longer lunge (each with its reason in a comment): `a_dive_needs_its_lunge_time` (seen 0.3 s ahead he cannot lay out 1.2 m, 0.6 s ahead he can), `a_dive_read_that_changes_resets_the_lunge` (0.7 s lead, flip within 7 m), `an_outfielder_lays_out_for_a_grounder_passing_within_his_dive` (ball appears 0.55 s ahead, was 0.5 s; 12 of 20 dives, was 17, threshold 10), `the_pitcher_lays_out_at_a_chopper_up_the_middle` (the chopper 10% slower), bb_ffi `timelines_sample_to_plausible_frames` (lying still from the lunge's end + 0.15 s). New: `the_dive_lays_out_as_far_and_as_fast_as_measured_goalkeepers`.
- **The pitcher.** At the full-speed chopper of that test (seed 290 play 242, struck 30° to 64° down) he no longer lays out: he cannot start until 0.7 s after contact (`PITCHER_RECOVER_S`, unsourced), and a 0.5 s lunge then comes after the ball is by. His dives in 300 games: 0.07 → 0.06 a game. Real pitchers do lay out at balls back through the box; the 0.7 s recovery is the number to source next, not the lunge.

Dives (`dive_probe`, 300 games from seed 1000): 2.2 → 2.0 a game, 51 → 53% caught; outfielders 0.52 → 0.45 a game, flies in the air 0.22 → 0.19 a game, caught 58 → 60%. With the longer lunge a fielder must know he will dive 0.5 s ahead for the full 1.5 m, so a few late dives at the edge are now stretches or misses.

## 5. Open after the review

These leads are recorded here, not in TASKS.md, which is at its size cap.

- **Dive on the run** (P2-1): the extension past his run should come from the push across his line of motion; along it, only the laid-out reach at low height.
- **The client draws a 0.3 s fall** (P2-2: `BbDirector.h` and `BbPose.h` `DiveFallS`): to follow `DIVE_LUNGE_S` on the laptop, checked with `-BbDiveShots`. The cloud cannot build the client.
- **The glove's step at the reach** (P2-4, pre-existing): a lean of 1 cm dropped a clean catch from 99.5% to 77%. Owner chose to fix it after the merge (2026-12-07): §6.
- **The pitcher's 0.7 s recovery** (P3-4, `PITCHER_RECOVER_S`, unsourced) now holds his dives back.
- The probe counts catches by anyone; Savant may count outfielders only (P2-3). Infielders' catches past the line hide part of the short-time shortfall.

## 6. No jump in the glove's error at the reach (owner, 2026-12-07)

**Before.** A fielder who leaned past his reach on his feet took the whole off-balance cost of a dive at once: on a ball he had watched, 1 cm past the reach his clean-catch chance fell from 99.5% to 77%.

**Now.** On his feet he takes that cost bit by bit as he leans out: none at the reach, the cost of a dive that far at the stretch's limit (0.4 m past). Clean-catch chance on a watched ball: 99.3% 1 cm past, 89% 0.2 m past, 63% at the limit (as before there). Dives are not changed. The size of the cost is still unsourced (§2); only its shape changed. Test: `a_stretch_just_past_the_reach_is_gloved_about_as_well_as_a_take_just_inside_it`.

**Measured** (main `3968f15` → `e270a475`, same seeds):
- Standard run: runs 4.03 → 3.92 [4.03 → 4.01]; reached on BIP 32.6 → 32.2% [32.8 → 32.7%]; FB hit .096 → .090 [.094 → .089]. The seed-0 fall is about the size of run-to-run noise for 300 games; the other set does not move.
- Dives (`dive_probe`, seeds 1000–1299): 2.1 a game, 54% caught, both. Right fielders' dives at flies 68 → 69% caught (SIS 54%): unchanged, as expected.
- Statcast catch-rate check (`catch_grid`, 600 games): catches made by a stretch 131 → 150; ring just inside MLB's half-caught line .774 → .784 (MLB .754), just outside .258 → .265 (MLB .251); half-caught distances move under 1 ft except noise at 5.2 s and later. Within noise of the old figures.
