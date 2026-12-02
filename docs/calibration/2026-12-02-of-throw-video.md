# Outfield charge and throw on singles: timed from MLB video (2026-12-02)

Owner Q88 (2026-12-02): "We need to get real world measurements for outfielder charge and throw (maybe will be player variability). We also need a baseline (average) Measured runner first to third time." Measurement only: no sim change. Follows [extra-base-race §7.1–§8](2026-12-01-extra-base-race.md#71-right-against-center-by-where-the-ball-is-fielded-2026-12-01).

## 1. Result

On singles straight at the center and right fielders, MLB outfielders **pick up the ball at a median 3.54 s after contact** (mean 3.59 s, SD 0.67 s, 14 plays). The sim **secures it at 2.92 s (CF) and 2.97 s (RF)** (§7.1). **The sim's outfielder gets to the ball about 0.6 s too early.** That is the size of the missing half second in the race to third.

The other parts are close to the sim:

| Straight-in single, CF and RF | MLB video (n) | Sim (§7.1, median) |
|---|---:|---:|
| Contact to pickup | 3.54 s median, 3.59 ± 0.67 s (14) | 2.92 / 2.97 s |
| Pickup to release, hurried throw to 3B | 1.01 ± 0.11 s (5; 0.87–1.13) | 0.88 s |
| Pickup to release, all timed throws | 1.09 ± 0.17 s (7; 0.87–1.38) | |
| Release to ball at 3B | 2.04 ± 0.36 s (6; 1.57–2.60) | 2.18 / 2.40 s |
| Contact to ball at 3B (runner thrown out) | 6.75 s median, 6.65 ± 0.51 s (9) | 6.00 / 6.18 s (benchmark) |
| Contact to runner at 3B, close plays and sends | 7.00 s median, 6.94 ± 0.39 s (13) | 7.26 s mean, 6.70 median (§7.2, all runners) |

So the sim's ball reaches third about 0.6–0.75 s earlier than MLB's on close plays, and almost all of it is before the pickup. The exchange is about 0.13 s longer in MLB (small). Flight is the same or a little shorter in MLB.

Player spread: pickup time spreads ±0.67 s, mostly from the ball (slow rollers through the infield 4.25–4.65 s; hard liners on one hop 2.3–3.2 s). The hurried exchange spreads only ±0.11 s across five different outfielders. Throw speed is not measured here (see §4); Statcast's season arm strength for the 14 fielders timed is 83.2–96.1 mph.

## 2. Method

- **Plays.** Statcast search (2023–2025 regular season): singles with a runner on first only, hit to CF (hit location 8) or RF (9), ground balls and line drives: 9,084 plays. MLB's highlight clips (stats API `game/{pk}/content`, hosted on `mlb-cuts-diamond.mlb.com` and `bdata-producedclips.mlb.com`) were matched to plays by play id: 257 matches. Savant's own every-pitch clips (`sporty-clips.mlb.com`) refuse this cloud machine (Cloudflare 403), so only highlight clips were used.
- **Sample.** 43 plays drawn at random by kind (straight in at CF and RF, toward the line, runner to 2B or 3B), plus 24 drawn from 182 clips where the runner from first was thrown out at third. Throw-outs are the only clips that show the throw all the way to the bag; the others cut away (to the runner, the batter or the crowd) before or at the release.
- **Timing.** Clips are 59.94 fps (two at 120). Contact from the bat crack in the audio (2 kHz high-pass onset, 5 ms windows), checked against the frames around it; a clip whose contact did not match the frames was dropped. Events read from frame strips at 0.033–0.05 s: **pickup** = ball in the glove (or the bare hand) after the last bounce; **release** = ball leaves the hand; **ball at 3B** = ball in the third baseman's glove; **runner at 3B** = first touch of the bag (on a dive or slide, the hand or foot; on a tag play the frame where he would reach it). Reading error about ±0.05 s for each event; ±0.1 s where marked "coarse" (camera wide or far).
- Tools: [analysis/video/onset.py](../../analysis/video/onset.py) (contact from audio), [analysis/video/multi.py](../../analysis/video/multi.py) (frame strips with times from contact). The clips are not kept (MLB property); the game and at-bat numbers below find them again.

## 3. Per play

Times in seconds after contact. Count is balls-strikes; "on pitch" = runner going with the pitch. EV = Statcast exit velocity (mph).

Runner thrown out at third (direct throw):

| Play | Game, AB | Fielder | Ball | Pickup | Release | Exchange | Ball at 3B | Flight | Runner at 3B |
|---|---|---|---|---:|---:|---:|---:|---:|---:|
| q01 | 778432, 26 | RF Abreu (94.2) | GB 71 | 4.40 | 5.33 | 0.93 | 6.90 | 1.57 | ~7.1 |
| q09 | 716442, 61 | RF Rooker (85.6) | GB 108 | 2.88 | 3.97 | 1.09 | 6.05 | 2.08 | ~6.4 |
| q19 | 776535, 12 | RF Wiemer (90.4) | GB 81 | 4.25 | 5.12 | 0.87 | 6.95 | 1.83 | ~7.15 |
| q16 | 744953, 60 | RF Toglia | LD 102, 3-2 on pitch | ~3.1 coarse | 3.87 | | 5.80 | 1.93 | ~6.2 |
| q22 | 778307, 24 | CF Taylor (89.0) | LD 76 | 3.10 | 4.15 | 1.05 | 6.75 | 2.60 (bounced) | ~7.0 |
| q12 | 746932, 74 | CF Rafaela (92.1) | LD 97 | 3.20 | 4.33 | 1.13 | 6.57 | 2.24 | ~6.9 |
| q00 | 716771, 82 | CF Young (87.3) | GB 73, shallow | ~4.1 coarse | ~5.93 | | 7.47 | 1.54 | ~7.7 |
| q07 | 776169, 55 | CF Cole | LD 78 | ~2.9 coarse | ~4.3 coarse | | 6.40 | | ~6.65 |
| q04 | 777842, 64 | CF Marsh, toward LF, Coors | LD 107 | | | | 6.98 | | ~7.3 |
| q18 | 777634, 12 | RF Tauchman, via cutoff | LD 91 | 2.30 | 3.68 | 1.38 | 6.85 (relay) | | ~6.9 |

Runner went to 3B safe, or held at 2B (throw not to 3B, or not shown):

| Play | Game, AB | Fielder | Ball | Pickup | Release | Runner at 3B / note |
|---|---|---|---|---:|---:|---|
| p10 | 745540, 7 | CF Meyers (84.7) | LD 80, 3-2 on pitch | 3.30 | cut | |
| p09 | 777231, 33 | CF Lukes (87.0) | GB 73 | 4.65 | >6.2, no hurry | on the bag by 6.2 |
| p11 | 718026, 59 | CF Harris II (91.1) | GB 97 | 4.50 | 6.28, lob | ~7.0 (slide) |
| p12 | 717045, 55 | CF Doyle (96.1) | LD 95 | 3.50 | 3.97, on the run, to 2B | |
| p13 | 717131, 4 | CF Wiemer | GB 78 | wide shot | | ~7.2 |
| p26 | 746149, 38 | RF Sánchez (88.3) | GB 101 | 3.57 | cut | at 2B 4.37 |
| p28 | 746434, 28 | RF Soto (84.5) | LD 104 | 3.60 | ≥5.35, no hurry | 6.78 (slide) |
| p30 | 747056, 58 | RF Frelick (88.2) | GB 101 | 3.80 | ~4.98, to 2B | |
| p35 | 778481, 64 | RF Stowers (90.6) | LD 101, 3-2 on pitch | 3.20 | held >0.95 s | |
| p33 | 778459, 58 | RF Castellanos, toward line | GB 104 | hidden | ~5.3 coarse | ~6.9 coarse |

Clips seen but not timed (camera cut or contact not clear): p14, p27, p29, p31, q05, q10, q11 (relay), q14 (rundown), q17, q20, q21. Arm figures in brackets are Statcast's season arm strength at that position, that year.

## 4. Limits

- **Small sample, and not random.** 14 pickups, 5–7 exchanges, 6 flights. Highlight clips favour close plays and throw-outs; the throw-outs favour quick, accurate throws. The exchange and flight figures are from hurried throws to third, which is the case the race needs.
- **Pickup depends on the ball.** The MLB sample's exit velocity is mean 91, median 96 mph (8 ground balls, 6 line drives). The sim's 2.9 s secure (§7.1) has not been split by exit velocity. **Before any change, compare the sim's straight-in pickup times against these by exit velocity and launch angle**; if the sim's mix is the same, the gap is in how the ball gets to the fielder (ball speed through and past the infield, bounce and roll on grass) or in the fielder's charge (depth, start, speed coming in), not in the exchange or the throw.
- **Throw distance and speed not measured.** Statcast's hit coordinates are not the spot where the outfielder picked the ball up on these plays (q01's would need a 119 mph throw), and broadcast angles do not give a distance. Flight time (2.04 ± 0.36 s) is measured directly and is what the race uses.
- **Runner times are from close plays.** 6.94 ± 0.39 s contact to third, all runners who went hard. Statcast's 2016 average (7.92 s) includes runners who did not need to hurry, so it is the slower figure. One of the 13 (q16, 3-2 count, two out) ran on the pitch, which takes about 0.3–0.5 s off.

## 5. What this means for Q88

The measured exchange (1.0 s) and flight (2.0 s) are close to the sim's (0.88 s, 2.2–2.4 s). The difference is the pickup: MLB 3.5–3.6 s, sim 2.9–3.0 s on straight-in singles. That 0.6 s is the half second the race to third lacks (§7.1). Proposed next step, for the owner to decide: trace the sim's straight-in singles from contact to secure (ball speed and bounces through the infield, the outfielder's start, depth and charge) against this table, by exit velocity; then decide where the 0.6 s belongs. No sim change yet.

## 6. The sim's pickup by exit velocity (2026-12-02)

Owner (2026-12-02) approved §5's next step. Probe: a throwaway copy of `runner_timing` with extra columns (exit velocity, launch, spray, the fielder's start, first move and run, the ball's time past 150 and 200 ft, its speed at the secure, bounces); not kept. Main `89b27e4` (sim code), seeds 0–299 and 1000–1299, average fielders: 2,290 outfield singles with a runner on first or second, of them **557 ground balls and liners straight at the fielder** (CF spray within ±5°, RF 25–35°, as the MLB sample).

**Sim, median by exit velocity** (secure = pickup, s after contact; pickup and start as distance from home):

| Kind, EV (mph) | n | Secure | Ball past 150 ft | Pickup | Fielder start | Fielder runs | Ball speed at secure |
|---|---:|---:|---:|---:|---:|---:|---:|
| GB < 80 | 24 | 3.61 s | 2.05 s | 71 m | 88 m | 18 m | 7 m/s |
| GB 80–90 | 28 | 3.45 | 1.53 | 80 | 88 | 16 | 11 |
| GB 90–100 | 75 | 3.10 | 1.37 | 83 | 88 | 14 | 15 |
| GB ≥ 100 | 97 | 2.85 | 1.20 | 87 | 98 | 12 | 13 |
| LD < 80 | 59 | 3.68 | 1.70 | 80 | 88 | 18 | 8 |
| LD 80–90 | 89 | 3.37 | 1.47 | 84 | 98 | 16 | 10 |
| LD 90–100 | 112 | 3.08 | 1.30 | 87 | 98 | 14 | 14 |
| LD ≥ 100 | 73 | 2.83 | 1.17 | 91 | 98 | 12 | 16 |

Every outfielder starts to move 0.70 s after contact.

**Each MLB play against the sim's median for its kind and exit velocity** (MLB later by):

| Ground balls | p09 73 | q01 71 | q19 81 | p11 97 | p26 101 | p30 101 | q09 108 | Median |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| MLB pickup | 4.65 | 4.40 | 4.25 | 4.50 | 3.57 | 3.80 | 2.88 | |
| Sim | 3.61 | 3.61 | 3.45 | 3.10 | 2.85 | 2.85 | 2.85 | |
| MLB later by | +1.04 | +0.79 | +0.80 | +1.40 | +0.72 | +0.95 | +0.03 | **+0.80** |

| Line drives | q22 76 | p10 80 | q18 91 | p12 95 | q12 97 | p35 101 | p28 104 | Median |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| MLB pickup | 3.10 | 3.30 | 2.30 | 3.50 | 3.20 | 3.20 | 3.60 | |
| Sim | 3.68 | 3.68 | 3.08 | 3.08 | 3.08 | 2.83 | 2.83 | |
| MLB later by | −0.58 | −0.38 | −0.78 | +0.42 | +0.12 | +0.37 | +0.77 | **+0.12** |

**Result: the missing time is on ground balls.** A sim grounder reaches the outfielder about 0.8 s sooner than an MLB grounder of the same exit velocity (6 of 7 plays, +0.7 to +1.4 s). Liners are about right (median +0.1 s, spread both ways). About half the straight-in singles are grounders (MLB 2023–2025 Statcast: CF 49%, RF 58% under 10°), so grounders account for about 0.4–0.5 s of the 0.6 s.

**The ball, not the fielder.** The sim's outfielder moves at 0.70 s and runs in 12–18 m. An earlier or harder charge would make the pickup sooner, not later. The sim's grounder at 100+ mph covers 87 m (286 ft) by 2.85 s, a mean of 30.5 m/s. MLB's p26 and p30 (101 mph) were picked up 3.6–3.8 s after contact at about 72–79 m (235–258 ft, Statcast hit coordinates; for ground balls these are near the pickup, but see §4), a mean of about 21 m/s. So in MLB the ball loses much more speed on its way through the infield and over the grass. The ground parameters that set this (bounce restitution, friction, rolling resistance 0.22 dirt and 0.28 grass) are unsourced placeholders (physics-spec §9.2 table, research item R4), set in M4 only so that grounders stop in about 110 m.

**Mix.** The sim also has fewer grounders among straight-in singles (CF 34%, RF 49%) than MLB (49%, 58%); its sim EV is close (CF median 96.3 mph, MLB 96.3; RF 92.1, MLB 95.4). The two kinds have similar sim pickup times, so the mix alone moves the pickup little.

**Proposed (owner's decision, no change made):** source the ground ball's loss of speed (R4): how fast a grounder of a given exit velocity reaches the outfield grass and the outfielder. Candidates: Statcast's infielder data for ground balls (time to the infielder's depth), this video method on grounders through the infield (ball past the infielders, then pickup), and lab work on ball bounce on turf and dirt. Then refit the ground parameters to it, and remeasure first to third. Do not add time to the exchange or the throw: §1 shows they are close.

## 7. The ground bounce fitted to field measurements (2026-12-02, owner chose to keep it)

**Source.** Brosnan & McNitt's 2005 survey ([Penn State turfgrass report](https://plantscience.psu.edu/research/centers/turf/research/annual-reports/2005/brosnan3.pdf/@@download/file/brosnan3.pdf), Tables 1 and 9) measured the first bounce on 15 skinned infields and 9 turf fields with the Pennbounce apparatus: a spinless ball at 40.2 m/s striking at 0.44 rad (25°). Mean speed after ÷ speed before: 0.562 on dirt, 0.479 on grass. The sim's rigid bounce returned 0.661 and 0.668.

**Change.** A ploughing loss (physics-spec §9.2): after the rigid impulse, the tangential velocity and the spin keep 1 − p·|c_n|. Fitted p = 0.0092 s/m (dirt), 0.0173 s/m (grass). Restitution, friction and rolling resistance are unchanged.

**Check, not fitted.** Brosnan, McNitt and Schlossberg 2007 (*J. Testing and Evaluation* 35(6), [Table 3](https://plantscience.psu.edu/research/centers/ssrc/documents/pennbounce.pdf/@@download/file/pennbounce.pdf)): pace at 0.61 rad is 0.443 ÷ 0.539 = 0.822 of that at 0.44 rad. The model gives 0.875 (dirt) and 0.802 (grass), pooled 0.84.

**Outfield pickup** (straight-in singles, the §6 probe, 600 games): grounders reach the outfielder 0.1–0.25 s later. The median gap to the seven MLB grounders falls from +0.80 s to about +0.6 s; liners move from +0.12 to about −0.02 s. Grass rolling resistance 0.40 or 0.55 (trials) moved the gap only to 0.55–0.57 s, because hard grounders are still hopping when fielded; it stays 0.28 (unsourced).

**Races** (`runner_timing`, 600 games, final commit): first to third 21.5% → 24.6% (MLB 30.9%). By field, every runner on first at an outfield single (main and this build counted the same way): LF/CF/RF 17.6/29.6/24.6% → 19.4/34.7/26.2% (MLB 17.5/36.5/45.7%). Second to home 53.0% → 58.5% (61.7%).

**Game** (standard run, final commit): runs 3.90 → 3.43 [3.87 → 3.46]; ground-ball hit rate .301 → .263 [.304 → .261] (MLB about .24). The infielders now reach more grounders. Owner (2026-12-02) chose to keep the measured bounce and find the lost runs as a separate task.

**Open.** No measurement exists for impacts below 0.44 rad, where most hard grounders strike, or above 0.61 rad (steep choppers); the fit is extrapolated there. On dirt the measured pace rises from 31 to 40 m/s and the model's falls (review P2-1, physics-spec §9.2); a second source is needed (R4). MLB fields in the survey are slower than its all-field mean. Right field's first to third is still about 20 points under MLB.
