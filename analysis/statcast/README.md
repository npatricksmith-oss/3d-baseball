# Statcast bat-tracking analysis (2026-11-14, swing model v2)

Standard-library Python over Baseball Savant pitch-level CSVs, used by
`docs/calibration/2026-11-14-swing-model.md`. The CSVs are not committed; fetch each date with

```
curl -s -o <dir>/sc_<date>.csv "https://baseballsavant.mlb.com/statcast_search/csv?all=true&hfGT=R%7C&hfSea=2025%7C&player_type=batter&game_date_gt=<date>&game_date_lt=<date>&type=details"
```

for 2025-04-22, 2025-05-20, 2025-06-17, 2025-07-22, 2025-08-19 and 2025-09-16, then run, for example,
`python3 -I analysis/statcast/savant_bat.py <dir>`.

- `savant_bat.py`: bat speed, swing length, attack angle and direction, path tilt; by horizontal location, height, intercept depth, lateral intercept and outcome.
- `savant_sd.py`: within-batter and between-batter bat-speed SD; home runs' bat speed; bat speed by strikes.
- `savant_spray.py`: spray of balls in play by location and type (left-handed batters mirrored).
- `savant_sprayad.py`: spray against attack direction by handedness pair.
- `savant_ev.py`: exit speed and home runs by location; exit-speed shares.

Attack direction's CSV sign is taken as negative = pulled (inside pitches and out-front contact are negative).
- `savant_collision_targets.py`: spray of balls in play by launch-angle band, batter side, horizontal location and height third (cells with n, mean, SD), spray against launch angle, spray minus attack direction by band; run on twelve dates (R13's) for `docs/calibration/2026-11-14-collision-targets.md`. Fetch all twelve dates: 2025-04-08, 04-22, 05-06, 05-20, 06-03, 06-17, 07-01, 07-22, 08-05, 08-19, 09-02, 09-16.
- `runner_leads.py`: leads off first and second for runners who stay, 2023-2026 (`docs/calibration/2026-12-23-runner-leads.md`).
- `savant_slope_by_tilt.py`: slope of spray − attack direction on launch angle (0–50°) by terciles of the swing's tilt, the batter's mean tilt and the swing's attack angle, with standard errors.
- `savant_square_contact_spray.py` — spray by launch angle for swings with attack direction near zero (square contact), and the offset spray minus attack direction across the attack-direction ladder. Usage: `python3 -I analysis/statcast/savant_square_contact_spray.py sim/target/data/savant [window_deg]`.
- `square_contact_direction.py`: where the best-hit balls go against the swing's attack direction, and direction and scatter by launch angle (`docs/calibration/2026-12-26-thin-tips-slide.md`).
- `glancing_foul_speed.py`: exit speed of tracked fouls by launch angle, the measure of ball-bat friction (same note).
- `ev_la_bins.py`: exit speed × launch angle table, sim against Savant, HR-deficit decomposition and direction check (`docs/calibration/2026-11-15-ev-la-bins.md`).
- `power_mix.py`: who supplies the 105+ mph contact, real batters by bat-speed fifth against the sim's batters (needs `ev_bat` example output; `docs/calibration/2026-11-15-power-mix.md`).
- `gb_hits_by_part.py`: ground-ball hits, through the infield and infield hits, by speed, launch, direction and first fielder, MLB 2024 beside the sim's `gb_hit_probe` (`docs/calibration/2026-12-23-ground-ball-hits.md`).
- `outfield_chances.py`: MLB's 2024 balls to the outfield with the run each outfielder had to make, as input for the sim's `of_chance_replay` example, and the comparison by catch chance and by the way he runs; it also makes the test fixture of `catch_chance_gate` (`docs/calibration/2026-12-25-catch-chance-gate.md`).
- `infield_range.py`: how far infielders get, from Savant's play-by-play infield Outs Above Average file, beside the sim (same note); its last table compares balls of the same speed and distance to go (`docs/calibration/2026-12-25-infield-reach.md`).
- `hit_spot_check.py`: the published hit spots (`hc_x`, `hc_y`) beside Savant's tracked fielding spots. On the right side the published direction of ground balls is about 7 degrees too near the foul line: do not use it there without a correction (`docs/calibration/2026-12-26-on-his-way-to-first.md`).
- `two_out_choice_mlb.py`, `two_out_choice_rules.py`: with two out and a runner on first, whom each infielder puts out (MLB), and the fit of the sim's rule to it (`docs/calibration/2026-12-24-two-out-force.md`).
- `throw_speeds.py`: how hard fielders throw, from every tracked throw of 2024 joined to MLB's play-by-play: by length, base and situation, as a share of each man's own arm strength; beside the sim's `throw_speeds` example (`docs/calibration/2026-12-24-throw-speeds.md`).
- `infield_grounder_runners.py`: what a runner on second or third does on an infield ground ball with 0–1 out, MLB 2024, by bases, fielder, exit speed and launch angle; beside the sim's `caught_probe` example (`docs/calibration/2026-12-24-stay-costs-the-out-at-first.md`).
- `ball_on_the_ground.py`: MLB's 2024 hits as input for the sim's `mlb_bip_replay` example, and the comparison: how often a hard, low hit gets past the outfielders, and where singles are picked up (`docs/calibration/2026-12-25-ball-on-the-ground.md`).
- `count_swing.py`: how the same hitter's bat speed, contact depth, attack angle and whiffs change with the count, at the same kind of pitch in the same place; beside the sim's `count_swing_probe` example (`docs/calibration/2026-12-26-count-swing.md`).
- `of_depth_by_park.py`: how much deeper or shallower than usual outfielders stand in each MLB park, 2023-2025, from the spots at each plate appearance (`docs/calibration/2026-12-26-outfield-depth-by-park.md`).
- `coors_batted_balls.py`: what balls in play become at Coors Field and in the Rockies' road games, by launch angle, beside the sim's Denver (same note).
- `count_table.py`: strikes thrown, swings, contact and fouls by count, MLB beside our `count_table_probe`, and which part makes the walks and strikeouts (same note as the next one).
- `swing_area_by_movement.py`: how the area where MLB hitters swing moves with the way the pitch bends; the sim's pitches come from the `count_table_probe` example (`docs/calibration/2026-12-27-the-curve-still-to-come.md`).
- `situation_swing.py`: how the same hitter's swing changes with the runners and the outs, against the bases empty, with the direction of the bat and of the ball (the method of `count_swing.py`); beside the sim's `runners_swing_probe` example (`docs/calibration/2026-12-26-hitting-for-the-runners.md`).
- `bunts.py`: how often big leaguers bunt, in which spots and who, how the ball leaves the bat and what becomes of it; the fit behind the managers' bunt sign (`docs/calibration/2026-12-27-bunts.md`).
- `bunt_fielders.py`: where the first and third basemen start on a bunt, how far they run and where they pick it up, from the tracked spots (same note).
- [First-base receiving](../../docs/calibration/2027-01-01-first-base-receiving.md) compares 2024 MLB outs on throws to first with physical game reports. Use `throws_to_first.py 2024 --cache DIR --physical SET0.csv SET1000.csv` for the bases-empty sample.
