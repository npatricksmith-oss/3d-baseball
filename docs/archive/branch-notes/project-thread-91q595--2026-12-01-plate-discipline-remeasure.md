# Plate discipline measured again, and a plan (2026-12-01)

TASKS §4 "Plate discipline, last measured 2026-11-14: measure again before acting." This note measures it on main `c7ec1ee`, finds where the misses come from, and proposes an order of work. **No simulation code or value changed.** It adds one diagnostic example, `bb_game/examples/discipline_probe.rs`.

## 1. Measurement

`run_env_diag 300 0` and `run_env_diag 300 1000` (the two standard seed sets, 300 games each, about 22,700 PA and 71,000 pitches each; files `sim/target/codex-probes/env300-c7ec1ee-seed*.txt`, untracked). Bands are the PA lab's B1 bands (`B1Report::rows`).

| Measure | 2026-11-14 | Now, seed 0 [1000] | Target | Band | State |
|---|---|---|---|---|---|
| O-Contact% | 42.8 | 39.2 [39.8] | 57 | 45–68 | out, further away |
| SwStr% (of pitches) | 16.1 | 16.5 [16.4] | 11 | 8–15 | out |
| Contact% | 65.9 | 65.4 [65.6] | 76 | 70–83 | out |
| Z-Contact% | 72.9 | 73.3 [73.2] | 85 | 79–91 | out |
| Pitches/PA | 3.11 | 3.13 [3.12] | 3.9 | 3.5–4.3 | out |
| O-Swing% (chase) | 24.5 | 24.6 [24.5] | 29 | 20–36 | in, low |
| Foul/contact% | 28.1 | 29.2 [28.9] | 50 | 40–60 | out |
| Zone% | — | 55.3 [55.4] | 48 | 40–55 | just out |
| K% / BB% | 22.0 / 8.1 | 22.0 / 7.9 [21.6 / 7.9] | 22.5 / 8.3 | | in |

The O-Contact drop from 42.8 to 39.2 is the sourced collision change (Q6, [note](2026-11-15-collision-q-and-poor-contact.md), "Plate discipline": 42.8 → 39.7). Nothing since then moved plate discipline by more than its noise.

## 2. Where the misses are: off-speed pitches

By pitch type, seed 0, 300 games. MLB: 2024 starting-pitcher averages by pitch type from Alex Chamberlain's pitch leaderboard (Statcast), as published by FanGraphs ([four-seam](https://fantasy.fangraphs.com/know-your-averages-2024-four-seam-fastball-edition), [changeup, curve, slider](https://fantasy.fangraphs.com/know-your-averages-2024-changeup-edition)). Contact per swing for MLB is computed as 1 − SwStr%/Swing%.

| Pitch | Sim Zone% | MLB | Sim SwStr% | MLB | Sim contact per swing | MLB |
|---|---|---|---|---|---|---|
| Four-seam | 59.3 | 54.4 | 11.0 | 10.0 | 78.5 | 79.1 |
| Slider | 50.8 | 45.7 | 17.1 | 15.2 | 60.5 | 68.5 |
| Changeup | 54.0 | 38.8 | 31.9 | 12.7 | 28.9 | 73.8 |
| Curveball | 48.3 | 43.9 | 21.6 | 11.7 | 50.4 | 71.2 |

The four-seam fastball is close to MLB. The changeup and the curveball are far off: a changeup whiffs 2.5 times as often per pitch as in MLB. If changeups and curveballs had MLB's swinging-strike rates, the sim's SwStr% would be about 12.7% (in band) with no other change.

`discipline_probe 100 0` (swings only; aim error = where the batter aimed minus where the ball was, at contact depth; positive timing = late):

| Pitch | Read the type right | Final timing error, ms | Final height error, cm | Estimate's own error at last update, ms / cm | Known correction not made, ms |
|---|---|---|---|---|---|
| Four-seam | 97.5% | −6 ± 13 | +0.6 ± 7.1 | −1.7 / +0.2 | 4 |
| Slider | 67.1% | −15 ± 20 | +11.6 ± 17.2 | −5.5 / +4.7 | 10 |
| Changeup | 29.6% | −24 ± 21 | +18.0 ± 14.5 | −7.2 / +7.4 | 17 |
| Curveball | 56.3% | −18 ± 19 | +15.0 ± 16.5 | −6.2 / +6.4 | 12 |

On a changeup the batter reads "fastball" seven times in ten, swings 24 ms early and 18 cm over the ball. The bat and ball touch only within about 7 cm (barrel radius plus ball radius), so most of those swings miss. That a changeup fools a batter is real; the size is not.

## 3. Why: the perception knob carries the strikeouts

Same 100 games (seeds 0–99), with only the perception scale changed (`BB_K_PERCEPTION`; files `cf-*.txt`):

| Perception scale | Runs | K% | P/PA | Contact% | Z-Con% | O-Con% | SwStr% | O-Swing% | Foul/contact% | Changeup contact |
|---|---|---|---|---|---|---|---|---|---|---|
| 2.9 (now) | 4.32 | 22.7 | 3.12 | 64.9 | 72.9 | 38.6 | 16.8 | 25.1 | 29.3 | 29.1 |
| 2.0 | 6.39 | 8.8 | 2.72 | 80.0 | 84.2 | 60.6 | 10.7 | 21.6 | 29.2 | 52.3 |
| 1.5 | 8.39 | 4.0 | 2.50 | 89.0 | 91.2 | 75.3 | 6.0 | 17.9 | 28.1 | 73.8 |
| 1.0 | 11.20 | 1.2 | 2.33 | 95.3 | 95.8 | 91.3 | 2.6 | 14.5 | 26.9 | 89.8 |

- At 2.0, the top of the knob's own sweep range (calibration-targets §2.3: 0.5–2.0), all four contact measures are in band. But strikeouts fall to 8.8% and plate appearances get shorter.
- **The foul share does not move** (27–29% at every setting). With so few fouls, contact ends the plate appearance, so the only way to make strikeouts is to make batters miss. The perception scale was raised to 2.9 to reach K% 22, and the contact measures paid for it. This is the compensation that calibration-targets §2.4 warns about: one mechanism (fouls) is wrong, and another (perception) hides it.
- The changeup stays the worst pitch at every setting (52% contact at 2.0, while the four-seam is 87%). Its deception is too strong relative to the fastball, apart from the knob.
- Pitchers throw strikes too often (Zone% 55–57 at every setting), most of all with off-speed pitches (changeup 54% against MLB 39%). Fewer pitches near the zone means fewer chances to chase and shorter counts.

The [2026-11-11 diagnosis](2026-11-11-chase-diagnosis.md) §5 reached the same order: fouls first, then chase. Since then the foul share went from 21% to 29% (swing v2), still far from 50%.

## 4. Plan (owner to rule: Q87)

1. **Fouls first** (the parked "spray experiment" item). Find why moderately mistimed contact stays fair (foul-measures note §5–§8), then make it physical. Expected: longer plate appearances, more two-strike counts, strikeouts that come from two-strike fouls and whiffs.
2. **Pitchers' zone targets** (run-environment diagnosis rank 4). Off-speed pitches aimed at the edge and below the zone, as MLB pitchers do. Expected: Zone% toward 48, more chase chances, more pitches per PA.
3. **The changeup read.** Find why the batter reads "fastball" on 70% of changeups and cannot correct: the time-to-arrival cue's noise (Weber fraction 0.10 × 2.9 = 0.29 now), the speed anchoring, and the in-swing correction limit. Diagnose before any change.
4. **Then refit the perception and miss scales** inside their sweep ranges (perception ≤ 2.0), with K% from the longer counts.
5. **Last, chase.** Measure O-Swing% again. Change Discipline's grade-50 values only if chase is still low.

Steps 1–3 change games and each needs its own ledger row and review. Step 1 touches the swing and contact model, not `live.rs`.

## 5. How to repeat

```bash
cd sim && CARGO_TARGET_DIR=target/std cargo build --release -p bb_game --example run_env_diag --example discipline_probe
target/std/release/examples/run_env_diag 300 0          # and 300 1000
target/std/release/examples/discipline_probe 100 0
BB_K_PERCEPTION=2.0 target/std/release/examples/run_env_diag 100 0
```

## 6. Step 1 started: the foul share measured again (2026-12-02, main `40af916`, same games as `c7ec1ee`)

Owner Q87 = fouls first. Measured, nothing changed. `foul_diag 3000` (average R/R matchup) and `foul_in_games 100 0`; new counterfactual `foul_shift_probe`.

- **Foul share:** 30.9% of contact in 100 games (29.3% by the PA model's own call), MLB 52.5% with caught fouls (R13 F1). By launch angle the shortfall is below 25°: under −30° 26% (MLB 57), −30 to −10° 13% (41), −10 to 10° 9% (22), 10–25° 17% (37). Above 40° the sim is within a few points.
- **A pull shift alone does not help.** Turning every forward ball 4–16° toward the pull side (the spray − attack-direction level gap, collision-targets note §8) moves fouls from the opposite line to the pull line: the share stays 27–28% (`foul_shift_probe 6000`). The level gap is real but is not the foul gap.
- **Cause 1: the attack direction is too narrow and never late.** Share of swings with the barrel going 12° or more to the opposite field: sim 4.9%, MLB 26% (R13 F3). Those swings foul 57–80% of their contact in both. The attack direction moves 0.91° per inch of contact depth (MLB 1.48, R13 F6): near contact the sweet spot travels a flatter arc (radius about 52 in against about 32 in, from those slopes and the bat and pitch speeds) and a longer path (swing length 9.9 ft over the last 150 ms, MLB 7.2). The batters are also early on average (attack direction mean +8.8°, MLB about 0; timing error median −8 ms).
- **Cause 2: square contact is rarely foul.** With the barrel within 6° of straight, the sim fouls 28% of contact (MLB about 40%); topped balls on time stay fair (under −30°: 11% against MLB 62%).
- **Size of each, estimated.** Re-weighting the sim's foul and whiff rates by attack-direction bin to MLB's mix of attack directions gives about 41% fouls; keeping the sim's mix but MLB's foul rate per bin gives about 46%. Each cause is about half of the gap. These are re-weightings of binned rates, not runs.

### 6.1 Proposed order inside step 1 (owner to rule: Q89)

1. **The swing's turn near contact.** Refit the swing so the sweet spot turns at MLB's rate near contact (attack direction 1.48° per inch of depth, swing length about 7.2 ft), from the swing's own measured shape, not a fitted foul rate. Late swings then push the ball to the opposite field and early ones pull it, as owner Q64 asked. Downstream: the fielders' spray reads and the bat's turning rate used in the live play (`live.rs`, `play.rs`) are refit mechanically, so this step needs a window when no other thread changes `live.rs`.
2. **Topped balls on time.** Find a source for how real topped balls go foul (off the plate, the dirt in front of it, or the batter) before any physics change.
3. **The early timing** goes with step 3 of §4 (the changeup read and perception).

### 6.2 Correction after the first Q89 measurements (2026-12-02)

Owner Q89 = refit the swing's turn first. Before any change, two checks (`turn_probe`, new; `foul_diag 3000 [timing σ ms] - [perception]`) show that §6's cause 1 was read wrongly.

- **Swing length is not a fault.** The 9.9 ft comes from Fortenbaugh's full launch arc, which the owner kept (PLAN D23, 2026-11-29; agent-models §3.6). Savant's 7.2 ft starts later.
- **A late swing does push the ball.** Cage, average RHB, middle four-seamer, the same planned swing shifted in time: 16 ms late gives attack direction −14°, 16 ms early +12°. With timing alone the slope is +1.18° per inch out front (five pitch locations, 1.07–1.30), against Statcast's +1.48. The 0.91 in games is lower because depth there also varies for other reasons. Only the hands' rate ratio q and the hand-arc center x_C move the slope (q 0.15 → 1.38, x_C −0.9 m → 1.36); bump widths and peaks do not. So the turn is about 20% slow: a real but smaller part.
- **The main part is timing.** The sim's batters are rarely late. Their timing errors are small and one-sided: the spread comes from being fooled early by off-speed pitches. With less perception noise the attack direction centers on 0 but narrows (perception 1.0: p10 −10°, p90 +9°; MLB −25°, +23°) and fouls stay at 30%.
- **Counterfactual: wider execution timing** (PA lab, average R/R, 3,000 PAs; timing σ at grade 50 now 6 ms × miss scale 1.4):

| timing σ, perception | fouls % of contact | contact % | AD p10 / p50 / p90 ° | K% |
|---|---|---|---|---|
| 6 ms, 2.9 (now) | 31.5 | 62.0 | −8 / +6 / +31 | 26.7 |
| 12 ms, 2.0 | 35.8 | 73.0 | −16 / +2 / +24 | 15.4 |
| 18 ms, 2.0 | 39.0 | 65.6 | −22 / +3 / +31 | 22.0 |
| 18 ms, 1.5 | 38.8 | 74.9 | −23 / +1 / +27 | 12.3 |
| MLB | 52.5 | 76 | −25 / ≈0 / +23 | 22.5 |

With about 18 ms of symmetric timing scatter the attack directions match MLB's spread and fouls reach about 39%. The rest of the gap is cause 2 (topped balls on time) and the 20% slow turn. These are counterfactuals, not proposals: the timing σ of 6 ms is a grade anchor from lab interception (agent-models §10), and where real batters' extra scatter comes from (their judgment of arrival time, or their swing start) needs a source before anything changes.

**Revised proposal (owner to rule: Q90, replaces Q89's order).** (1) Find a measured value for hitters' contact-timing scatter, or derive it from Statcast's intercept depth by batter, and decide where it belongs (perception or execution). (2) Build it and refit perception down into its range in the same step, since the two trade against each other. (3) Then the swing's turn (q and x_C, against Statcast's 1.48° per inch). (4) Then topped balls.

### 6.3 Q90: the timing scatter, sourced (2026-12-02)

Owner Q90 = source the timing scatter first.

- **Lab studies do not give it.** Higuchi et al. 2016 (PLoS ONE 11(2): e0148498; ten college hitters against a pitching machine at fixed speed) report contact scatter along the bat (49–53 mm) and across it (17–19 mm), but no timing figure for the pitcher-to-catcher direction. Nakashima et al. 2025 (Front. Sports Act. Living, PMC11985794) give the timing window for sweet-spot contact (9.4 ± 6.3 ms), not the hitters' scatter. Neither has pitch-to-pitch speed uncertainty, which is the game's main timing problem.
- **Statcast gives it indirectly, and the sim already matches it closely.** The intercept depth relative to each batter's own mean (R13 F6, already in `foul_diag`) is the game measure of contact timing. Its SD by outcome, sim (MLB): fair pulled 5.6 (6.5) in, fair opposite 6.1 (7.5), foul 8.5 (10.2). The sim's timing scatter is about 85% of MLB's. The 18 ms trial of §6.2 overshoots it (foul 14.6 in, whiff 28.1 against 10.2 and 15.6) and still leaves fair-ball attack directions short (SD 9.4 and 12.5° against 14 and 19). **So §6.2's reading was wrong too: wider timing is not the fix.**
- **What is short is the direction for a given depth.** Attack-direction SD of fair balls is about half of MLB's (7.1 and 7.8° against 14 and 19). Two parts: (a) the turn per inch of depth, 0.91° in games and 1.18° in the cage against 1.48°; perception noise lowers it in games (1.20 at perception 1.0, 0.91 at 2.9); (b) MLB's direction varies from swing to swing apart from depth (correlation 0.87; in the sim 0.93, and the planned direction is a fixed function of location). Separately, (c) the sim's batters are early on average (mean attack direction +8.8°, MLB about 0).
- **Next, under Q89 as ruled:** the swing's turn near contact, with Statcast's +1.48° per inch as the target. The only template values that move it are the hands' rate ratio q and the hand-arc center x_C (both [E], no source). Then (b) and (c).

### 6.4 The swing's turn tried, and where the gap is (2026-12-02)

`foul_diag` takes `q=` and `cx=` now (counterfactuals of the swing's turn). PA lab, average R/R, 3,000 PAs:

| hands' rate ratio q | turn in the cage, ° per inch | in games-like PAs | fouls % of contact | fair-ball AD SD, pulled / opposite ° | swing length ft |
|---|---|---|---|---|---|
| 0.32 (now) | 1.18 | 0.91 | 31.5 | 7.1 / 7.8 | 9.9 |
| 0.2 | 1.34* | 1.00 | 31.9 | 7.7 / 8.8 | 9.1 |
| 0.1 | 1.47 | 1.09 | 32.5 | 8.2 / 9.7 | 8.4 |
| MLB | | 1.48 | 52.5 | 14 / 19 | 7.2 |

\* with λ_c 45°; q 0.2 alone not run in the cage.

**The turn adds about one point of fouls.** Q89's change, done to Statcast's turn rate, would not close the gap.

**Where the gap is: the spread of direction around the swing's path at low launch.** Fair balls, spray minus attack direction, SD by launch band, sim (MLB right-handed, collision-targets §2): below 0° 14.7 (27.2), 0–10° 13.6 (22.1), 10–25° 17.1 (21.7), 25–35° 16.9 (16.5), 35–50° 16.0 (21.9). At fly-ball launch the sim's spread is MLB's; on grounders and low liners it is about 60% of MLB's. That is where the foul shortfall is (§6), and the re-weighting of §6 (MLB's foul rate per attack direction gives 46%) points the same way: at a given swing direction, real low contact scatters more widely and goes past the lines more often.

**Proposed next (owner, Q91):** find the physical source of that scatter before any change: what turns a topped or low-launch ball sideways in a real collision (the bat's face angle against its path varying from swing to swing; contact above the ball's center on a bat sloped about 30° down; the ball's spin and the bat's roundness), measured in the cage against the Statcast spread, and with a published source for any new value. No game change until then.

### 6.5 Q91: spin off the bat, and square contact (2026-12-02)

Owner Q91 = find the cause, with a source. The owner suggested the ball's spin off the bat.

- **Spin on the bounce (`grounder_turn_probe`, new; PA lab, average R/R, 4,000 PAs, no bad hops).** The sim's batted balls carry spin about their direction of travel (the part a bounce turns sideways): mean ± SD +1,930 ± 3,350 rpm on balls launched below −10°, about ±1,500–1,700 rpm on the others. From launch to 40 m the direction turns −3.7 ± 9.8° below −10° and under ±3.2° SD at −10–25°. That is about what a skidding bounce gives: the lateral speed it adds is about 2/7 of r·ω (3,000 rpm: 3.3 m/s), 9° on a 20 m/s chopper and 2–3° on a hard grounder. So the bounce does turn steep choppers, the sim already models it, and it is too small to be the gap on hard low balls.
- **Spin in flight, at square contact (`square_spray_probe`, new; cage, average RHB, middle four-seamer, on time, attack direction −1.4°, vertical offsets −5 to +5 cm).** Landing direction minus attack direction against launch angle, sim (Statcast at |AD| ≤ 3°, both hands, collision-targets §8): 3–8° launch −3 to −8 (+22.0 at 0–10°); 12–21° −14 to −26 (+9.3 at 10–25°); 26–35° −31 to −41 (−1.5); 39–47° −47 to −54 (−13.2). **At square contact the sim sends the ball 25–40° further to the opposite field than MLB at every launch angle.** Two parts: the launch itself (−5 to −13° at 8–21°; the face is square to its path. That MLB's face is closed about 20° toward the pull side was an inference from Statcast only, and §6.6 finds no measurement for it) and the in-flight slice (−3 to −20°: sidespin about the vertical of −600 to −4,700 rpm on these balls). In games this is partly hidden because the batters are early and pull (mean attack direction +8.8°), so the aggregate gap is the 10–20° of §6 and of the direction-gap item.
- **What this means for fouls.** This is the old direction gap (TASKS §4, physics-spec §8.2.1), larger at square contact than in the aggregate. It is now the lead candidate for the foul shortfall at low launch, together with the batters' early bias. The sidespin per degree of spray against Nathan 2020's −65 rpm per degree, and the bat's face against its path (Fortenbaugh's bat lag at contact, 65 ± 10°, research/swing/launch-position.md §3), are the sourced checks to run next.
- **Sources for the bat's face against its path (2026-12-02).** Two lab studies measure the mechanism directly but could not be read from the cloud (J-STAGE refuses automated access; ResearchGate failed): *Two mechanisms of ball impact that determine the horizontal direction of batted ball velocity in baseball: their contributions to batted ball speed* ([ResearchGate 318212881](https://www.researchgate.net/publication/318212881)) and International Journal of Sport and Health Science 16:180–190, 2018 ([J-STAGE](https://www.jstage.jst.go.jp/article/ijshs/16/0/16_201822/_pdf)); also Morishita & Yanai on the bat's path for hitting to each field ([J-STAGE advance publication 17004](https://www.jstage.jst.go.jp/article/jjpehss/advpub/0/advpub_17004/_pdf)). Statcast does not say how it derives the sweet spot's velocity at the tracked frame (§4 of the collision-targets note); a smoothed derivative would make its attack direction lag the true one and add to the apparent pull, so that is a second open question.

### 6.6 Q92: the two lab papers, read (2026-12-02)

The owner sent both papers (copies in the project files). Neither measures the bat's face against its path, so the inference in §6.5 (MLB's face closed about 20° against the path) has **no direct support**. What they do measure, and how the sim compares:

- **Kidokoro & Yanai**, *Two mechanisms of ball impact that determine the horizontal direction of batted ball velocity in baseball* (Japan J. Phys. Educ. Hlth. Sport Sci., early view). 16 college hitters, machine fastballs 31.4 m/s, 1,000 fps, 193 swings. Direction = 1.660·θH − 0.055·θV·θimp + 7.583 (Table 2; R² 0.843, SEE 16.45°). θH is the bat's angle on the ground (pull positive), θV the head's drop, θimp the line of impact (positive when the bat meets the lower half). The hitting point's sideways speed tracks θH at r = −0.97: the face moves with the path, as in the sim. At a given direction, fly balls had θH 11.0° more pulled than grounders (selection by outcome, not a mechanism). Line of impact: grounders −5.6 ± 7.4°, flies 16.7 ± 8.9°.
- **Shimura, Miyazawa & Yanai**, *Optimal bat angles and under-cut distance for maximizing the batted ball velocity in opposite field hitting* (Int. J. Sport Health Sci. 16:180–190, 2018). A finite-element impact model checked against 116 of the hits above (direction r = 0.865). §3.3: θH −7°, θV 27°, line of impact 10/20/30° → −12/−22/−34°. §3.2: at top exit speed the ball goes 1.6 ± 1.1 times θH.
- **The sim against the measured formula** (`kidokoro_probe`, new; cage, average RHB, middle four-seamer, timing ±12 ms, offsets ±4 cm, 153 contacts over 80 mph). The sim's own fit: 1.581·θH − 0.026·θV·θimp − 2.98. Face gain: matches (1.58 against 1.66). Tilt-and-undercut: half the measured strength. Level: at a level line of impact the sim's ball goes about 10° further to the opposite field than the formula. Mean residual −5.5°, SD 16.0° (the formula's own SEE is 16.45°).
- **The sim's collision with the model's inputs** (`shimura_probe`, new; pitch 27.8 m/s, 5° down, 30 rps backspin; bat 2,500°/s, head 32.7 m/s, swing 4° up; the sim's own bat). θH −7°, θV 27°: line of impact 10/20/30° → −16.7/−23.2/−30.8° (paper −12/−22/−34). Tilt-and-undercut: −0.71° per degree of the line of impact against −1.1°, so about two-thirds. Near a square line of impact the sim is 3–5° more to the opposite field. Spin restitution (0 or 0.41) and friction (0.2 or 0.5) move these by under 2°.
- **What this means.** The sim's collision agrees with a validated lab model within about 5°, and with the measured formula within its scatter except for a level of about 10°. So the collision explains at most 5–10° of the 25–40° square-contact gap against Statcast (§6.5). The rest must come from where the bat points at contact for a given swing direction, or from how Statcast measures attack direction, and no readable source measures either. The weaker tilt-and-undercut effect changes the slope of direction against launch angle, which is already steeper than MLB's (2026-11-14 collision note §7.1), so strengthening it would not obviously help the foul share.
- Not checked independently: both comparisons are mine; the paper values are the authors' (the finite-element values after their own regression correction).

- **Q93 ruled (2026-12-02): owner chose "park fouls, go to next step".** The foul share stays a recorded gap; the next plate-discipline step is the pitchers' zone targets (§4), then the changeup read.

## 7. Step 2: pitchers' zone targets (2026-12-02, branch `claude/project-thread-dk1ks2`, base `e2e89f0`; merged with §8)

**What pitchers did.** One in-zone aim share per count group for every pitch type (42/55/72/38% ahead/even/behind/two strikes), and chase aims only 3–13 cm outside the edge. With the command spread (about 13–16 cm rms each way, `zone_target_probe`), a third of chase aims still arrived in the zone. Changeups arrived in the zone 55% of the time (MLB 39%).

**MLB targets.** By count (Statcast-era, all pitches): 0-0 55–58%, 1-1 50%, 2-2 47%, 0-2 33–36%, three balls about 61–63%, league 47.5–49% ([Pebble Hunting, Miller 2026](https://pebblehunting.substack.com/p/whats-even-possible-strikewise); [FanGraphs, Ciardiello 2021](https://blogs.fangraphs.com/how-should-pitchers-approach-0-2-counts/), 2019–20, MLBAM zone; [Pitcher List, Gerli 2019](https://pitcherlist.com/going-deep-count-data-and-pitch-type-performance/), four-seam 0-0 56.4 / 0-2 36.3 / 3-0 62.8, curveball 49.6 / 29.7 / 64.5). By type: §2's FanGraphs 2024 values.

**Change.** Pitchers now aim inside the zone often enough that the expected arrival share is the count's MLB value plus the type's offset (`aim_in_zone_share`, agent-models §2.4), and chase aims sit 5–17 cm outside the edge.

**Result** (300 games, seeds 0 [1000]):

| | Before | After | MLB / band |
|---|---|---|---|
| Zone% | 55.3 | 50.2 [50.1] | 40–55, about 48 |
| Four-seam / slider / curve / changeup Zone% | 59 / 51 / 48 / 54 | 57 / 45 / 44 / 39 | 54 / 46 / 44 / 39 |
| P/PA | 3.13 | 3.24 [3.22] | 3.5–4.3 |
| O-Swing% | 24.7 | 22.8 [23.1] | target 29 |
| BB% | 7.9 [8.4] | **13.0 [12.9]** | about 8.3 |
| K% | 22.0 [21.9] | 20.9 [20.9] | about 22 |
| Runs/team-game | 3.90 [3.87] | 4.51 [4.60] | 4.4 |

The zone shares now match MLB by type and by count. **But walks go from 7.9% to 13.0%.** Pitches further from the zone are not chased: swing rate in the chase band (8.5–25.5 cm out) stays 17%, and O-Swing falls to 23%. The change exposes the low chase rate that step 5 was to fix last; it cannot be merged on its own. Owner decision Q94.

## 8. The chase lean, with the new zone targets (2026-12-02, owner Q94: fix both, merge together)

**Where the swings are** (`chase_band_probe`, new; games; bands from the zone's edge widened by the ball's radius, 8.5 cm either side of it for the shadow; MLB swing rates from Savant's swing/take, league average 2024 via [FanGraphs](https://blogs.fangraphs.com/joey-ortiz-is-succeeding-strangely/) and 2019 via [FanGraphs](https://blogs.fangraphs.com/where-mike-trout-stands-out-most/); MLB shares of pitches by band from [FanGraphs 2021–22](https://blogs.fangraphs.com/who-makes-the-best-swing-decisions-in-baseball/), read from a summary, not checked line by line). With the new aims, the pitches' spread over the bands is MLB's: heart 28.5%, shadow 41.4%, chase 23.6%, waste 6.4% (MLB about 26 / 42 / 22 / 9). The swings were not:

| Band | Swing%, zone targets only (b 0.9) | b 1.2 | b 1.5 | c 0.35, b 1.2 | MLB |
|---|---|---|---|---|---|
| Heart | 70.8 | 74.7 | 77.4 | 73.9 | 73 |
| Shadow, in the zone | 55.9 | 61.2 | 65.6 | 62.8 | 59.9 |
| Shadow, just off | 34.8 | 40.6 | 45.0 | 43.1 | 43.6 |
| Chase | 16.9 | 20.6 | 23.3 | 25.0 | 23 |
| Waste | 8.7 | 10.0 | 12.8 | 13.9 | 5 |
| O-Swing / BB% | 23.1 / 12.8 | 27.3 / 10.8 | 30.6 / 8.8 | 30.7 / 9.7 | 29 / 8.3 |

(100 games each, seed 0.) The batter's belief is already blurry: at commit he gives a pitch in the chase band 0.27 to be a strike and one in the waste band 0.21. What holds him back is the take side of his value model: Discipline's bias b, which leans him toward "strike" when unsure. A flatter c adds waste swings for no more chase, so only b moves.

**Adopted: b 0.9 → 1.4** (`DISCIPLINE_B50`), the middle of the b 1.2–1.5 runs. Standard run, final commit (300 games, seeds 0 [1000]): Zone% 50.1 [50.2], O-Swing 29.5 [29.3], swing rate shadow just off / chase / waste 44.0 / 22.3 / 12.4 (MLB 43.6 / 23 / 5), Z-Swing 71.3 (MLB about 67), BB% 9.5 [9.2], K% 20.8 [20.1], P/PA 3.08 [3.05], runs 4.33 [4.30].

**Again on main with the ground-bounce fit** (`daca86e` → merge `dd57787`, 300 games, seeds 0 [1000]): Zone% 55.1 → 50.3 [55.4 → 50.1], O-Swing 24.3 → 29.0 [24.7 → 29.3], BB% 8.2 → 9.7 [8.3 → 9.3], K% 21.6 → 20.5 [22.0 → 20.5], runs 3.43 → 3.98 [3.46 → 3.75] (metrics ledger).

**Left open (corrected after the review, see below).** The waste-band excess is b's, not the perception scale's: at b 0.9 the waste band was at MLB on the same band rule (7.6 against 7.7%), and b moves every band up by about the same amount. Pitches per PA stay low because fouls are still 29% of contact (parked, Q93).

**Two timeline faults found by the new games** (presentation only): a runner jogging to an awarded base got a knot at the same time as his last one (seed 3 play 10), and a runner-track test bound (0.1 mm) was tighter than the chord's sag at the shuffle's 15 m/s² (0.75 mm). Both fixed in `timeline.rs`.

### 8.1 After the independent review (2026-12-02, [Opus review](../reviews/2026-12-02-opus-zone-chase-review.md))

- **Two-strike targets (P1-1).** The 36% two-strike target was the 0-2 value applied to 1-2, 2-2 and 3-2 too. Now per count from the reviewer's Statcast 2024 sample (21,346 pitches): 0-2 30.6, 1-2 37.7, 2-2 46.6, 3-2 59.6%; and ahead / even / behind 45.5 / 51.7 / 56.9%.
- **Behind in the count (P2-1).** The pitcher's belief of how often an in-zone aim arrives in the zone now rises by 0.08 when he aims toward the middle (behind in the count). `zone_target_probe 100 0`: ahead 45.0, even 51.5, behind 58.6 (was 63.6), two strikes 40.5 (was 34.5; MLB group 42.1), all 50.5%.
- **The MLB band values (P2-2).** §8's MLB column (Savant attack zones) is on a different band rule from the probe's. The reviewer applied the probe's rule to the Statcast sample: heart 72.3, shadow in 61.0, shadow just off 45.4, chase 26.1, waste 7.7% swings; pitch shares 27.9 / 39.1 / 21.7 / 11.2%.
- **b refit** (100 games, seed 0, with the fixes; MLB 2024 season, Savant leaderboard: O-Swing 28.5, Z-Swing 67.8, BB 8.2):

| b | O-Swing | Z-Swing | Heart / chase / waste swing% | BB% | K% | P/PA |
|---|---|---|---|---|---|---|
| 0.9 | 22.8 | 64.6 | 71.1 / 17.0 / 8.6 | 11.1 | 21.8 | 3.25 |
| 1.1 | 25.0 | 67.2 | 73.7 / 18.8 / 10.3 | 9.9 | 21.7 | 3.16 |
| 1.25 | 26.9 | 69.4 | 75.7 / 20.2 / 9.4 | 9.3 | 21.4 | 3.11 |
| **1.4** | **28.9** | **70.9** | 76.5 / 22.0 / 11.1 | **8.5** | 21.5 | 3.07 |

  b is a uniform lean, so no value fits both O-Swing and Z-Swing: b 1.1 fits Z-Swing and leaves walks at 9.9%; b 1.4 fits O-Swing and walks and swings 3 points too often in the zone and 3 points too often at waste pitches. **Kept at 1.4** (fitted to O-Swing, as the review asks), with those costs stated here and in the ledger. A batter who can tell a waste pitch from a chase pitch needs a sharper eye, which is step 4 (perception refit within 0.5–2.0), when b is refit again.
- **Final standard run** (`daca86e` → `bec9301`, 300 games, seeds 0 [1000]): runs 3.43 → 3.52 [3.46 → 3.60], BB% 8.2 → 8.6 [8.3 → 8.8], K% 21.6 → 21.6 [22.0 → 21.1], Zone% 55.1 → 50.4, O-Swing 24.3 → 28.9, Z-Swing 65.6 → 71.4, P/PA 3.13 → 3.09. All tests pass.

## 9. Step 3: the changeup read (2026-12-02, main `1d62884`)

**What fails.** `changeup_probe 3000 1` (PA lab, average pitcher and batter, calibrated knobs). Each row divides one of the batter's perception noises by the perception scale (2.9), so that cue is at its grade-50 sourced size and the others stay as calibrated. Contact per swing / type read right at commit / mean timing error (ms, negative = early):

| Variant | Four-seam | Slider | Changeup | Curveball |
|---|---|---|---|---|
| Calibrated (now) | 74 / 98 / −6 | 52 / 59 / −18 | **24 / 26 / −27** | 44 / 50 / −22 |
| Time-to-arrival (Weber) noise at grade 50 | 84 / 99 / −1 | 81 / 85 / −2 | **64 / 57 / −3** | 77 / 81 / −3 |
| Angle noise at grade 50 | 90 / 99 / −3 | 83 / 84 / −8 | 68 / 68 / −10 | 72 / 72 / −11 |
| Spin noise at grade 50 | 74 / 98 / −6 | 65 / 76 / −13 | 26 / 31 / −26 | 48 / 54 / −19 |
| All at grade 50 | 94 / 99 / 0 | 97 / 98 / −1 | 88 / 83 / −1 | 94 / 94 / −2 |
| MLB contact per swing (§2) | 79 | 69 | 74 | 71 |

The spin cue does not cause it. The time-to-arrival cue does most of it: with the perception scale on it, its Weber fraction is 0.10 × 2.9 = 0.29, too coarse to tell the changeup's later arrival (about 40 ms) from the fastball's, so the batter reads "fastball" and swings 27 ms early. With that one cue at its sourced size, the changeup/four-seam contact ratio goes from 0.32 to 0.76 (MLB 0.93). The angle noise is most of the rest.

**Source for the size.** Landwehr, Baurès, Oberfeld & Hecht (2013), "Visual discrimination thresholds for time to arrival", *Atten Percept Psychophys* 75:1465–1472, Table 1, lists the published Weber fractions for arrival-time discrimination: 0.016–0.34 over seven studies; Regan & Hamstra (1993), trained observers, 0.049–0.129; most others 0.08–0.25. The grade-50 value 0.10 is inside the trained observers' range; 0.29 is at the top of all studies (Simpson 1988's recession events, 0.15–0.34). A major-league batter is a trained observer, so 0.29 is not a real batter's value. ([paper PDF](https://link.springer.com/content/pdf/10.3758%2Fs13414-013-0497-y.pdf))

**What the sourced size does to the game** (trial: the perception scale no longer multiplies the Weber fraction; all else as main; patch: [patches/2026-12-02-weber-sourced.patch](patches/2026-12-02-weber-sourced.patch), not applied):

- 300 games, seed 0: runs 3.52 → **6.23**, K% 21.6 → **5.4**, BB% 8.6 → 8.0, HR/PA 2.78% → 3.87%, pitches/game 236 → 208.
- `sim-cli pa --n 3000` (command 0.8, miss 1.4): Contact% 80.2 (band 70–83), Z-Contact 83.5 (79–91), O-Contact 66.8 (45–68), all in band; **K% 7.5** (15–28). Raising the perception scale on the other cues does not give strikeouts back without breaking contact: at 6.0, K% is 13.8 and Contact% 69.7, Z-Contact 74.1, both out of band.

**Reading.** With a sourced time-to-arrival sense, batters make contact at MLB rates, and strikeouts disappear because two-strike contact ends the plate appearance: the foul share is too low (§6, parked as Q93). The inflated Weber fraction is the compensation of §3: it carries most of the game's strikeouts. The changeup fix and the foul gap cannot be separated. Owner decision Q95.

- **Q95 ruled (2026-12-02): owner chose A, "fix fouls first, then both".** The foul work (§6, Q93) is unparked. The sourced time-to-arrival noise (the perception scale no longer multiplies the Weber fraction) waits on the branch and merges together with the foul fix, when strikeouts come from two-strike fouls and misses as in MLB.

## 10. Fouls again, with the sourced timing sense (2026-12-02, Q95 A)

All rows: `foul_diag 3000` (PA lab, average R/R) with the sourced time-to-arrival noise of §9 applied. Trial code: [patches/2026-12-02-foul-trials-dir-tilt.patch](patches/2026-12-02-foul-trials-dir-tilt.patch) (not applied; `BB_DIR_SIGMA_DEG`, `BB_TILT_GAIN` in `foul_diag`).

- **The sourced timing sense fixes the early bias, not the fouls.** Mean attack direction +8.8° → +0.3° (MLB ≈ 0), the timing errors are now two-sided, but fouls stay at 32.1% of contact (MLB 52.5) and K% is 7.5.
- **The timing scatter then matches MLB at an execution timing σ of 10 ms** (grade 50 now 6 ms). Intercept-depth SD by outcome, sim (MLB): fair pulled 6.4 (6.5) in, fair opposite 7.3 (7.5), foul 10.0 (10.2), whiff 13.0 (15.6). Fouls 34.9%, K% 8.8. At 14 and 18 ms the depth scatter overshoots MLB's; fouls 37.5 and 40.3%.
- **Swing-to-swing direction scatter adds no fouls.** MLB's attack direction varies about 10° apart from depth (from R13 F6: SD and the 1.48° per inch slope); the sim's about 3°. A trial per-swing direction σ of 6° and 10° brings the AD–depth correlation to MLB's (0.89, 0.77 against 0.87) and fouls stay at 34.5 and 34.4%: the ball follows the swing's direction.
- **The bat's tilt and undercut moves fouls most.** Kidokoro & Yanai's measured term is −0.055·θV·θimp (§6.6); the sim's collision gives −0.026. Trial: an extra horizontal turn of the batted ball of −g·θV·θimp after the collision (a counterfactual, not physics):

| Extra g | Fouls % of contact | K% | P/PA | Foul % by launch: < −30° / −30 to −10 / −10 to 10 / 10–25 / 25–40 |
|---|---|---|---|---|
| 0 | 34.9 | 8.8 | 2.9 | 16 / 8 / 12 / 34 / 50 |
| 0.014 (Shimura model's strength) | 41.7 | 11.2 | 3.1 | 21 / 11 / 15 / 38 / 60 |
| 0.029 (Kidokoro's strength) | 48.4 | 13.7 | 3.3 | 34 / 14 / 16 / 46 / 69 |
| 0.060 | 57.7 | 17.9 | 3.6 | 60 / 22 / 19 / 55 / 80 |
| MLB | 52.5 | 22.5 | 3.9 | 57 / 41 / 22 / 37 / 47 |

  At Kidokoro's strength the total reaches 48%, but the shape is wrong: fly balls at 25–40° foul too often (69 against 47) while grounders at −30 to −10° still foul a third as often as MLB's (14 against 41), and the new fouls go backward (8.8 → 20.2% of contact) rather than past the pull line (2.9 → 3.4%). With the 6 ms timing instead of 10, the same g gives 48.3%, K% 12.6.
- **Reading.** None of the three single levers is the cause. The shortfall that stays at every setting is pull-side fouls on low contact: the sim's fouls past the third-base line (for a right-handed batter) are 2–6% of contact, the opposite line 21–26%. MLB's split by side is not published (Statcast has no foul coordinates, R13 F5). The tilt-and-undercut strength is a real, sourced difference (the sim is at one-half to two-thirds of two lab measures), but a stronger term alone overshoots on fly balls. Not checked independently.
- **A fixed pull turn moves fouls from one line to the other** (as §6 found with the old timing). Timing 10 ms, every batted ball turned toward the pull side (`BB_PULL_OFFSET`): +10° fouls 32.7% (pull line 5.7, opposite 19.1), +20° 31.7% (9.6, 14.6). With g 0.014 added: 39.4% and 39.6%; at +20° and g 0.014 the steep grounders come closest to MLB (under −30°: 38 against 57; −30 to −10°: 25 against 41), K% 10.0.
- **What is left.** With every sourced or Statcast-fitted lever at once (sourced timing sense, 10 ms swing timing, tilt-and-undercut at the lab model's strength, Statcast's pull level), fouls reach about 40% and K% about 10. The remaining 12 points are low contact that real batters send wider to both sides. No readable source measures that spread (§6.5–6.6).

## 11. Where MLB fouls go: what the public data records (2026-12-02, Q96 A)

Sample: Baseball Savant pitch CSV (`statcast_search/csv`, `type=details`), regular season, six days (2025-06-03/04/05/10/11/12): 80 games, 23,120 pitches, 4,444 fouls. Scripts: [foul_by_launch.py](../../analysis/statcast/foul_by_launch.py), [foul_side_from_attack_dir.py](../../analysis/statcast/foul_side_from_attack_dir.py) (each takes the folder of day CSVs).

- **No public source records the direction of an uncaught foul.**
  - MLB Stats API, `api/v1.1/game/778566/feed/live` (2025 All-Star Game): 58 foul pitches (54 fouls, 4 tips), none with `hitData`. Only balls in play carry launch data and coordinates.
  - Savant pitch CSV: fouls have `launch_speed`, `launch_angle` and `hit_distance_sc` (82–84% of fouls; no foul tip has them), but `hc_x`, `hc_y`, `bb_type` and `hit_location` are empty. So speed, angle and distance, not direction.
  - Savant game feed (`gf?game_pk=`, now open from this environment): fouls carry no launch data or coordinates.
  - A web search found no study of foul direction; one 2018 blog post saw caught foul pop-ups all on the opposite side (small sample, [Spray Charts from Statcast Data](https://baseballwithr.wordpress.com/2018/01/22/spray-charts-from-statcast-data/)).
- **Caught fouls do have coordinates** (they are balls in play). 116 in the sample, launch angle median 71°: opposite side 81, pull side 10, behind the plate (catcher) 25. By fielder, RHB: 1B 34, RF 17, 3B 9, C 10; LHB: 3B 24, LF 5, 1B 5, C 10. High fouls go mostly to the opposite side, as in the sim. They are only 2.5% of fouls and say nothing about low contact.
- **Foul share of contact by launch angle** (fouls with launch data plus caught fouls, over all tracked contact; the 18% of fouls with no launch data are left out). This repeats the R13 F1 figures from a new sample:

| Launch angle | < −30° | −30 to −10° | −10 to 10° | 10–25° | 25–40° | 40°+ | All contact (with untracked fouls) |
|---|---|---|---|---|---|---|---|
| RHB | 64 | 42 | 17 | 32 | 46 | 73 | 51.6 |
| LHB | 63 | 46 | 24 | 41 | 50 | 75 | 55.6 |
| MLB in §10 (R13 F1) | 57 | 41 | 22 | 37 | 47 | | 52.5 |

- **Low fouls come from pull-side swings (indirect).** Statcast's bat tracking gives the swing's attack direction for each foul. Sign as in `savant_sprayad.py` (+ = toward the pull side):

| Launch angle | RHB foul AD mean (SD) | RHB fair AD mean (SD) | LHB foul AD mean (SD) | LHB fair AD mean (SD) |
|---|---|---|---|---|
| < −30° | +4.0 (16.3) | −6.2 (20.4) | +2.9 (17.0) | −3.9 (24.4) |
| −30 to −10° | +13.0 (14.0) | −3.1 (18.1) | +13.4 (16.2) | −2.1 (21.7) |
| −10 to 10° | +1.2 (25.1) | −2.7 (12.3) | +1.8 (24.2) | −2.9 (12.3) |

  Steep and medium grounders that go foul come from swings about 16° more to the pull side than fair grounders at the same angle. Fouls at −10 to 10° come from swings spread wide to both sides (SD 25° against 12° for fair balls).
- **Estimated side split for low fouls (a model, not a measurement).** Fair grounders and liners (−30 to 10°) give spray = a + 1.42 × AD (pull-positive; RHB a ≈ 11.7°, LHB ≈ 18.6°; scatter SD 18.6° and 16.8°). Put each foul's AD through that line with that scatter and ask which foul line it more likely crossed (backward fouls not separated). Share that goes past the pull line, RHB / LHB: under −30° 0.87 / 0.88, −30 to −10° 0.94 / 0.95, −10 to 10° 0.67 / 0.73. The same model gives 0.65 / 0.83 pull at 40°+, where the caught fouls show about 10% pull. So the model fails for fly balls; trust it only for the low bands it was fitted on, and only as a direction, not a figure.
- **Reading against the sim.** The sim sends 2–6% of contact foul past the pull line and 21–26% past the opposite line (§10). MLB's high fouls agree (mostly opposite side). MLB's low fouls do not: they come from pull-side swings and most likely go past the pull line. This is the same gap as §10's "missing pull-side fouls on low contact", now with indirect MLB evidence. Not checked independently.
- **Limits.** Six days, one season. 18% of fouls (776, of which 243 tips) have no launch data; 760 of them have bat-tracking data, so these are swings where the ball was not tracked, likely weak or straight-back fouls. Backward fouls cannot be counted from public data.

## 12. Fouls: matching MLB's fair spray is not enough (2026-12-02, after §11)

`foul_diag 3000 10` (sourced timing sense, 10 ms swing timing), trials in [the trial patch](patches/2026-12-02-foul-trials-dir-tilt.patch) (`BB_PULL_OFFSET`, `BB_SPRAY_NOISE`).

- **The sim's fair spray against MLB's** (spray − AD, right-handed batters, pull-positive; collision-targets §2): below 0° launch +8.3 (MLB +17.3), 0–10° −1.9 (+11.3), 10–25° −8.7 (+5.1), 25–35° −15.6 (−1.4), 35–50° −22.9 (−7.7), 50°+ −30.1 (−17.0). So the level is 9–15° short at every launch band, and the SD is 14–19° against 16–27°.
- **Trial: give fair spray MLB's level and spread.** Every ball turned 13° to the pull side, plus a random turn by launch band (σ 23/16/13/0/12/15°, the SD MLB has beyond the sim's). Fouls 35.8% (pull line 8.7, opposite 18.8, backward 8.3), K% 9.0. Below −30° launch 24% foul (MLB 57); −30 to −10°, 22% (41); −10 to 10°, 23% (22); 10–25°, 34% (37); 25–40°, 42% (47). Level alone 32.0%, spread alone 37.5%.
- **Reading.** With the direction of contact as wide and as pulled as MLB's, the medium and high bands come close, but steep grounders still foul at less than half of MLB's rate. So the missing fouls at steep launch are not a direction effect. What happens to a ball driven into the ground next to the plate is the candidate: by rule a batted ball that touches the batter in the box is foul (OBR 5.09(a)(7), per [Umpire Bible](https://umpirebible.com/index.php/rules-batting/batter-touched-by-live-ball); rule text not read), and the plate area and the box are where a −30° to −60° ball first lands. The sim has no batter's body for the ball to hit. Next: measure where MLB's steep fouls stop (Savant `hit_distance_sc` on fouls, §11) and where the sim's steep balls first land and pass the batter's feet. Not checked independently.

## 13. Steep contact: distance and exit speed, fouls against fair balls (2026-12-02)

Same six-day sample as §11. Script: [steep_foul_distance.py](../../analysis/statcast/steep_foul_distance.py). Question: do MLB's steep fouls stop within a few feet, as a ball that hits the plate or the batter would (rule 5.09(a)(7))? Percentiles p10 / p25 / p50 / p75 / p90; distance `hit_distance_sc` in ft, exit speed `launch_speed` in mph.

| Hand, launch angle, kind | n | Distance | Exit speed |
|---|---|---|---|
| RHB < −30°, foul | 259 | 1 / 2 / 2 / 3 / 4 | 53 / 61 / 70 / 79 / 88 |
| RHB < −30°, fair | 149 | 1 / 1 / 2 / 3 / 4 | 51 / 63 / 75 / 84 / 91 |
| RHB −30 to −10°, foul | 202 | 3 / 4 / 5 / 6 / 8 | 61 / 71 / 80 / 90 / 98 |
| RHB −30 to −10°, fair | 284 | 4 / 5 / 6 / 9 / 10 | 66 / 75 / 90 / 99 / 103 |
| LHB < −30°, foul | 175 | 1 / 2 / 2 / 3 / 4 | 47 / 56 / 66 / 75 / 83 |
| LHB < −30°, fair | 101 | 1 / 1 / 2 / 3 / 4 | 46 / 63 / 73 / 81 / 85 |
| LHB −30 to −10°, foul | 196 | 3 / 4 / 5 / 7 / 9 | 62 / 73 / 82 / 91 / 97 |
| LHB −30 to −10°, fair | 230 | 4 / 5 / 7 / 8 / 10 | 72 / 79 / 92 / 97 / 102 |

- **Fouls with no launch data:** RHB 440 of 2,391 (18.4%; 139 tips), LHB 336 of 2,053 (16.4%; 104 tips). Their launch angle is unknown, so they cannot be put in a band.
- **The distance cannot answer the question.** For steep contact, `hit_distance_sc` is the distance to the first bounce: fair grounders, which run on into the field, have the same 1–4 ft (< −30°) and 4–10 ft (−30 to −10°) as fouls. A ball that bounces off the plate and a ball that bounces in front of it look the same. (This reading of the field comes from the fair rows, not from a Savant definition.)
- **What the data does show.** Steep fouls are a little softer than fair balls at the same angle: median exit speed 4–10 mph lower (−30 to −10°: 80–82 against 90–92 mph), and first bounce about 1–2 ft shorter. Most steep fouls still leave the bat at 60–90 mph, which is enough to reach foul ground fast after one bounce off the plate or near it. A foul off the batter's own body cannot be told from this data; if Statcast loses such balls, they are among the 16–18% with no launch data.
- **Reading.** Public data neither confirms nor rules out fouls off the plate or the batter. It does not show a separate group of steep fouls that stop dead.

## 14. The sim's steep balls against §13 (2026-12-02)

`steep_contact_probe 3000 1` (new; PA lab, average R/R, calibrated knobs, main's timing sense). First ground contact, distance from the plate's rear apex, p10 / p50 / p90:

| Launch | Sim | MLB (§13, Savant distance to first bounce, fair and foul alike) |
|---|---|---|
| < −30° | 0.49 / 1.15 / 1.79 m (1.6 / 3.8 / 5.9 ft) | median about 2 ft |
| −30 to −10° | 1.70 / 2.60 / 3.93 m (5.6 / 8.5 / 12.9 ft) | median 5–7 ft |

The sim's contact point is 0.29–0.81 m in front of the apex (median 0.55 m). The sim's first bounce is 2–3 ft further out than MLB's; Savant's distance origin is not stated, so this may be a convention, not a gap. The steep balls pass the batter's legs (the HBP body cylinder, extended to the ground) at a median 0.88 m from its axis, p10 0.52 m: with a 0.16 m body radius, hardly any would touch the batter, but the sim has no front foot or stride (not modeled). Since MLB's fair and foul steep balls bounce at the same distance, their fate is decided by direction and by what the ball does after the first bounce, not by where it first lands. With MLB-like direction (§12) the sim still fouls a third to a half of MLB's rate at steep launch, so what the ball does after its first bounce off the dirt in front of the plate is the next thing to check. Not checked independently.

## 15. Fouls: the collision's direction matched to the lab-measured formula (2026-12-02)

- **In games the after-bounce call adds little.** `foul_in_games 100 0` (main): below −30° launch, 16.1% foul where the ball first comes down, 24.3% by the rules engine after the play (MLB 57); −30 to −10°, 9.7% → 14.5% (41). So the PA lab's first-landing call understates steep fouls by about 5–8 points, not 30.
- **Topped balls go to the pull side in the sim too** (`glancing_probe`, new; cage, average RHB, middle four-seamer, on time): the bat 5 / 6 / 6.5 cm over the ball's center gives launch −45 / −55 / −61°, direction +29 / +44 / +57° pull, 86 / 76 / 68 mph. Undercut balls go to the opposite side, and past 7 cm both go backward. The mechanism of §11's indirect MLB evidence (low fouls from pulled swings) is there, at less strength.
- **Matching Kidokoro & Yanai's formula.** The sim's direction fit (§6.6) is 1.58·θH − 0.026·θV·θimp − 2.98; the measured one is 1.66·θH − 0.055·θV·θimp + 7.58. The difference is about 10.6° toward the pull side plus 0.029·(−θV·θimp). Trial (`foul_diag 3000 10`, sourced timing sense, `BB_PULL_OFFSET=13 BB_TILT_GAIN=0.029`): **fouls 46.8% of contact, K% 12.9**, P/PA 3.2. By launch, sim (MLB): < −30° 46 (57), −30 to −10° 23 (41), −10 to 10° 16 (22), 10–25° 37 (37), 25–40° 61 (47), 40–50° 81 (66). Fair spray − AD below 0° +20.3 (+17.3), 0–10° +2.2 (+11.3), 10–25° −8.9 (+5.1), 25–35° −17.1 (−1.4). Adding §12's spread: 49.1%, K% 13.8.
- **Reading.** A collision that sends the ball where the lab measurement says closes most of the foul gap (32 → 47–49%, MLB 52) and makes about half the missing strikeouts. Two things do not fit: fly balls at 25–50° foul 14–15 points too often and still go 15° too far to the opposite side, and grounders at −30 to −10° foul half as often as MLB's. The trial is a turn added after the collision, not physics. The sim's collision agrees with the Shimura model (§6.6), which the same group validated against these hits (r 0.865), yet differs from the measured regression by 10° in level; why is the open question. Not checked independently.

- **Q97 ruled (2026-12-02): owner chose A, "find the physical cause first".** Next: why the sim's collision matches the Shimura finite-element model but sits about 10° to the opposite side of Kidokoro & Yanai's measured regression, with half its tilt-and-undercut term. Checks in order: (1) the definitions behind the regression's inputs (θH, θV, θimp: at which frame before impact, which reference line, the sign of the line of impact) against `kidokoro_probe`'s; (2) whether the finite-element model reproduces the regression's level (Shimura et al. §2–§3 validation, the paper in the project files); (3) only then the collision itself (bat face against path, roundness, friction at game speed). The sourced timing sense and the foul fix merge together (Q95).

## 16. Q97 checks 1–2: the lab sources say the collision is only a little off (2026-12-02)

- **Definitions (Kidokoro & Yanai, §2.3, read from the paper).** Origin at the rear of home plate, y toward the pitcher, z up, x = y × z: the sim's frame. θH: the bat's long axis (grip end to head) projected on the ground, against x; θV: the head's downward tilt; θimp: the line through the ball's and bat's section centers, against the horizontal in the plane square to the bat, positive when the bat meets the lower half; direction: a line fitted to the ball's positions over the 5 frames (5 ms) after impact, pull positive. All as in `kidokoro_probe`. One difference: the bat's angles come from "the frame in which ball and bat are seen in contact" (1,000 fps), up to about 1 ms after first touch, when the bat has turned a further 1–3°; with the 1.66 gain that moves the formula's level by at most 2–5° to the pull side.
- **The finite-element model against the hits (Shimura et al. Table 2).** Raw model direction −18.3 ± 6.6° against measured −22.9 ± 8.4° (error −4.5 ± 4.2°): the raw model is 4.5° more to the pull side than the hits; the authors then corrected it by regression to the measured mean. §6.6 compared the sim to the corrected values and found the sim 3–5° more to the opposite side near a square line of impact. So against the measured hits the sim is 0–5° to the opposite side.
- **The tilt-and-undercut strength, three ways.** The regression gives −0.055·θV·θimp. The same paper's group comparison (at one direction, fly balls had θH 11.0° more to the pull side than grounders; line of impact −5.6 against +16.7°) gives 1.66 × 11.0 / (about 27° × 22.3°) ≈ 0.030. The corrected finite-element model gives about 1.1/0.71 × 0.026 ≈ 0.040 (§6.6). The sim has 0.026. So the sim is 15–50% weak, not half; 0.055 is the outlier, likely because θH and θV·θimp are correlated in the hits (flies are hit with a more pulled bat).
- **What that is worth.** A collision changed within these bounds (level 0–5° to the pull side, tilt term 0.030–0.040) is close to §10's g = 0.014 trial: fouls 41.7%, K% 11.2. §15's 47% used the regression's outlying values and is an upper bound, not a sourced result.
- **Statcast's attack direction** is "reported at the intercept point" with the sweet spot ([MLB glossary](https://www.mlb.com/glossary/statcast/attack-direction)); the bat turns about 4° per tracking frame ([MLB.com, 2025](https://www.mlb.com/news/new-statcast-swing-metrics-2025), quoting Tom Tango). A frame of timing error in the measure would be up to 4°, not the 9–15° by which the sim's fair spray − AD falls short of Statcast's (§12).
- **Reading.** The lab-sourced collision explains about a third of the gap (32 → ~42%). The rest of the spray − AD level gap against Statcast (9–15° at every launch band) is not in the collision as far as the lab data show, and not in a frame of measurement lag. Open candidates: the pitch's incoming spin and speed at game conditions (the lab used machine fastballs at 31 m/s with pure backspin), and contact away from the sweet spot along the barrel. Not checked independently.

## 17. The pitch's spin, and where the gap now sits (2026-12-02)

- **The incoming spin moves direction by 2–3° only** (`pitch_spin_dir_probe`, new; cage, average RHB, middle four-seamer, on time, the bat 3 cm under to 3 cm over center). Direction minus the sweet spot's attack direction at a given offset: the game four-seamer's spin (with its tilt) gives 2–3° more to the pull side than pure backspin of the same rate; no spin is within 2° of the game spin. Not the 10° gap.
- **Against the lab at the lab's own conditions the sim is in range.** At θH −7°, θV 27° (`shimura_probe`, §6.6), line of impact 10/20/30°: sim −16.7/−23.2/−30.8°, corrected finite-element model −12/−22/−34°, Kidokoro's regression −18.9/−33.7/−48.6°. The two lab sources differ from each other by 7–15°, and the sim lies between them at 10° and near the model at 20–30°.
- **Against MLB without attack direction**, fair spray by type, pull-positive, sim (MLB): grounders +5.2 (+15.3), liners −6.8 (+6.6), fly balls −12.3 (−2.8), pop-ups −15.4 (−21.7) (`foul_diag`, §10's 10 ms row). The sim's batters average +0.3° attack direction (MLB about +2°, MLB glossary). So with MLB-like swings the sim's balls go about 10° further to the opposite side than MLB's, except pop-ups.
- **Where the gap sits.** The lab data say the collision is close; Statcast says the balls go about 10° too far to the opposite side for MLB-like swing directions. Both cannot hold unless real swings meet the ball further around than Statcast's attack direction shows, or the lab (college hitters, 31 m/s machine pitches) differs from MLB contact. No readable source separates these. Not checked independently.

## 18. Q98 A: the sourced parts in full games (2026-12-03, branch `claude/project-thread-dk1ks2` `80fc31e`, not merged)

Built: the perception scale no longer multiplies the time-to-arrival Weber fraction (§9); `TIMING_SIGMA_50_S` = 10 ms (was 6; §10). Not built: a stronger tilt-and-undercut effect, because no physical parameter of the collision moves it (§6.6) and a turn after contact is the correction the owner did not choose (Q97). Standard run, main `1d62884` → `80fc31e`, seeds 0 [1000]:

| Measure | Before | After | MLB |
|---|---|---|---|
| Runs/team-game | 3.52 [3.60] | 5.47 [5.47] | about 4.4 |
| K% | 21.6 [21.1] | 7.0 [7.0] | 22.6 |
| BB% | 8.6 [8.8] | 8.8 [8.7] | 8.2 |
| HR/PA | 2.78% [2.76%] | 3.35% [3.24%] | |
| Pitches/game | 236 [230] | 215 [220] | |
| P/PA | 3.09 | 2.73 | 3.89 |
| Contact% / Z-Contact / O-Contact | | 81.4 / 84.7 / 67.8 | 76 / 85 / 57 |
| Z-Swing / O-Swing | 71.4 / 28.9 | 85.6 / 21.9 | 67.8 / 28.5 |
| Changeup contact per swing | about 24 | 63.8 | 73.8 |
| Fouls % of contact (`foul_in_games 100 0`) | 30.5 | 33.8 | 52.5 |

By launch angle, fouls in games (MLB): below −30° 21.8 (57), −30 to −10° 13.3 (41), −10 to 10° 13.1 (22), 10–25° 28.8 (37), 25–40° 45.0 (47), 40–50° 55.0 (66).

**Reading.** The changeup is now read like other pitches (contact 64% against MLB 74%; four-seam 85%). Contact rates are in or near MLB's bands. Strikeouts fall to 7% for two reasons: fouls stay at a third of contact, so contact ends the at-bat; and batters now swing at 86% of strikes (MLB 68%) and chase less (22% against 28.5%). The second is new: with an accurate timing sense the batter's belief that he will make contact is high, so the swing decision (Discipline c and b, §8) now leans to swinging in the zone. That is Q87 step 4 (refit the decision on the new perception). Not checked independently.

## 19. MLB swing rate by count and attack band (2026-12-03, Q99 A)

Same six-day Savant sample as §11 (2025-06-03/04/05/10/11/12, regular season, 22,921 pitches after bunts, pitchouts, intentional and automatic calls are left out). Script: [swing_by_count_band.py](../../analysis/statcast/swing_by_count_band.py). The CSV has no `attack_zone` field, so the bands use the sim probe's rule (`chase_band_probe.rs`): the plate crossing against each batter's zone, widened by the ball's radius; heart more than 8.5 cm inside, shadow 0–8.5 cm either side, chase 8.5–25.5 cm out, waste beyond. Shadow is split in and out by Statcast's `zone` field; Z-Swing and O-Swing also use `zone` (1–9 in). The totals agree with the 2024 sample in the zone review (heart 72.3, shadow out 45.4, chase 26.1, waste 7.7).

Swing % (pitches):

| Count | Heart | Shadow in | Shadow out | Chase | Waste | Z-Swing | O-Swing | Zone % |
|---|---|---|---|---|---|---|---|---|
| 0-0 | 49.5 (2000) | 37.7 (1305) | 26.6 (1005) | 12.9 (1173) | 3.9 (437) | 44.9 | 16.6 | 55.8 |
| 1-0 | 63.9 (760) | 49.0 (502) | 35.0 (389) | 18.8 (405) | 2.9 (137) | 58.0 | 23.2 | 57.5 |
| 2-0 | 65.4 (272) | 45.8 (177) | 27.1 (118) | 17.7 (124) | 3.3 (30) | 57.7 | 20.2 | 62.3 |
| 3-0 | 18.8 (96) | 9.1 (44) | 0.0 (24) | 0.0 (38) | 0.0 (7) | 15.7 | 0.0 | 67.0 |
| 0-1 | 81.4 (813) | 66.7 (636) | 49.1 (534) | 25.5 (679) | 7.0 (369) | 74.9 | 29.1 | 47.8 |
| 1-1 | 84.2 (670) | 72.3 (524) | 49.3 (410) | 27.2 (485) | 5.5 (199) | 79.0 | 31.5 | 52.2 |
| 2-1 | 84.2 (406) | 69.9 (256) | 46.4 (196) | 23.0 (213) | 6.0 (67) | 78.7 | 30.3 | 58.2 |
| 3-1 | 81.9 (166) | 60.5 (119) | 37.3 (75) | 21.2 (80) | 0.0 (18) | 73.0 | 26.0 | 62.2 |
| 0-2 | 88.2 (263) | 81.6 (267) | 62.8 (277) | 35.8 (436) | 9.0 (387) | 84.9 | 33.2 | 32.5 |
| 1-2 | 94.1 (494) | 84.4 (417) | 65.6 (453) | 38.4 (576) | 8.9 (380) | 89.7 | 39.2 | 39.3 |
| 2-2 | 94.6 (482) | 82.9 (398) | 72.1 (341) | 41.5 (441) | 8.2 (233) | 89.3 | 44.1 | 46.4 |
| 3-2 | 93.6 (406) | 83.1 (255) | 64.0 (186) | 38.3 (201) | 2.9 (70) | 89.6 | 43.3 | 59.1 |
| All | 71.9 (6828) | 61.0 (4900) | 46.3 (4008) | 25.9 (4851) | 6.6 (2334) | 67.4 | 29.2 | 51.2 |

By strikes: 0 strikes heart 53.5, Z-Swing 48.4, O-Swing 18.2 (9,043 pitches); 1 strike heart 82.9, Z-Swing 76.8, O-Swing 29.9 (6,915); 2 strikes heart 93.2, Z-Swing 88.7, O-Swing 39.3 (6,963).

- **Real batters' selectivity is mainly at 0 strikes.** They swing at about half of heart pitches at 0 strikes (first pitch 49.5%, 3-0 only 18.8%), about 83% at 1 strike and about 93% at 2 strikes. The sim's 92% heart and 84% strike swing rates at 0 strikes are about 40 and 35 points above MLB; at 2 strikes MLB itself is near 90%.
- **The count lean is the same in every band.** From 0 to 2 strikes, swing rate rises by about 1.7× in the heart, 2.1× in shadow-in, 2.3× in shadow-out and 2.7× in chase. Balls ahead in the count (1-0, 2-0) add about 15 points at 0 strikes; 3-0 is a near-take.
- **Limits.** Six June days, one season; small cells at 3-0 and 2-0 waste. The bands are the probe's rule, not Savant's own `attack_zone`, and the totals are within about 1–3 points of the 2024 Savant swing rates quoted in `chase_band_probe.rs` (heart 73, shadow in 59.9, shadow out 43.6, chase 23, waste 5).

## 20. MLB swing rate by pitch type: is 0-strike selectivity sitting on a fastball? (2026-12-03)

Same sample and band rule as §19. Script: [swing_by_pitch_group.py](../../analysis/statcast/swing_by_pitch_group.py). Groups by Statcast `pitch_type`: four-seam and sinker (FF, SI), cutter (FC), slider and sweeper (SL, ST), curve (CU, KC, SV), changeup and splitter (CH, FS, FO). Swing % (pitches).

| Pitch group | Heart 0 str | Heart 1 str | Heart 2 str | Z-Swing 0 str | Z-Swing 1 str | Z-Swing 2 str |
|---|---|---|---|---|---|---|
| FF + SI | 56.5 (1724) | 84.2 (1058) | 92.6 (837) | 50.2 (2815) | 76.8 (1800) | 87.7 (1479) |
| FC | 57.3 (253) | 90.0 (150) | 94.9 (98) | 51.3 (448) | 81.7 (263) | 90.6 (171) |
| SL + ST | 49.8 (607) | 79.3 (411) | 93.7 (399) | 45.1 (986) | 75.0 (720) | 89.4 (717) |
| CU | 36.9 (287) | 72.4 (163) | 92.6 (149) | 34.6 (454) | 67.0 (288) | 89.7 (281) |
| CH + FS | 56.6 (235) | 85.5 (262) | 94.4 (160) | 55.3 (414) | 82.2 (495) | 89.7 (330) |
| All | 53.5 (3128) | 82.9 (2055) | 93.2 (1645) | 48.4 (5156) | 76.8 (3590) | 88.7 (2982) |

At 0 strikes, by balls 0 / 1 / 2 / 3:

| Pitch group | Heart | Z-Swing |
|---|---|---|
| FF + SI | 51.8 / 70.4 / 71.7 / 19.0 (n 1068 / 388 / 184 / 84) | 46.1 / 62.6 / 62.5 / 15.1 |
| FC | 55.1 / 63.2 / 66.7 / – (156 / 68 / 24 / 5) | 48.0 / 59.0 / 57.4 / – |
| SL + ST | 48.8 / 52.3 / 51.9 / – (422 / 153 / 27 / 5) | 44.1 / 47.9 / 48.1 / – |
| CU | 32.5 / 52.4 / 35.7 / – (209 / 63 / 14 / 1) | 31.7 / 43.3 / 40.0 / – |
| CH + FS | 53.8 / 64.2 / 47.6 / – (132 / 81 / 21 / 1) | 52.6 / 63.9 / 39.4 / – |
| All | 49.5 / 63.9 / 65.4 / 18.8 | 44.9 / 58.0 / 57.7 / 15.7 |

(– : fewer than 10 pitches.) Pitch mix at 0 strikes: FF+SI 51%, SL+ST 20%, CU 10%, CH+FS 10%, FC 9%.

- **The 0-strike selectivity is general, not mainly sitting on a fastball.** A four-seam or sinker down the middle at 0-0 gets a swing only 52% of the time; at 0 strikes over all ball counts, 57%. Changeups and cutters are the same as fastballs. Only the curve is taken clearly more (heart 37%), and sliders a little more (50%).
- **Some fastball sitting appears when the batter is ahead.** At 1-0 and 2-0 the heart swing rate on fastballs rises to about 71%, while on sliders it stays at about 52%. At 3-0 batters take almost everything, fastballs included (19%).
- **By 2 strikes every type converges** at 92–95% in the heart and 88–91% Z-Swing.
- **Limits.** Six June days; cells under about 100 pitches (cutters and off-speed at 2-0, all 3-0) are noisy.

## 21. Why real batters take hittable strikes at 0 strikes (2026-12-03, Q99 A)

- **The sim's batter swings by expected runs** (`batter::decide`, agent-models §3.5): at 0-0 a heart strike taken costs the 0-0 → 0-1 count value (−0.040 runs, `values::count_value`), and a swing is worth about 0.0 to +0.03 (contact chance × the foul-or-ball-in-play value). With the sourced timing sense his contact chance is high, so he swings at about 92% of heart pitches at every count (§18, `chase_band_probe`).
- **Real batters do not** (§19–20): heart swing 53.5 / 82.9 / 93.2% at 0 / 1 / 2 strikes; 52% on a 0-0 fastball down the middle; 19% at 3-0. At 0 strikes it holds for every pitch type (curves 37%), so it is not only sitting on a fastball; sitting shows only when ahead (1-0, 2-0: fastball 71%, slider 52%).
- **By run value this taking is a cost, not a gain.** With MLB's heart outcomes (about 15% whiffs, 45% fouls, 40% in play at about +0.06 runs), a 0-0 heart swing is worth about 0.0 against −0.04 for a take. So the cause is not a wrong value table in the sim; it is how real batters approach an at-bat (taking early pitches to see the pitcher and time him, waiting for one pitch in one area). That is a mental behaviour, not a physical limit, and no source here measures its parts.
- **Owner decision Q100.** Options: model a count-dependent approach (at 0 strikes, and less at 1, the batter swings only at a pitch he expects to drive), with its strength fitted to §19–20 and later carried by a rating; or keep the expected-runs batter, who is then more aggressive than MLB's early in the count.

## 22. Q100 A: the pre-pitch approach in full games (2026-12-03, `93fdeee`, not merged)

Built: `batter::READY_SHARE` by count (§19 heart rates over the two-strike rate); on the other pitches the batter takes, whatever he sees (draw: `Purpose::AgentPolicy`, batter, sub-index 0). On top of §18 (`80fc31e`). Seeds 0 [1000], 300 games; `run_env_diag 300 0`; `chase_band_probe` (100 games).

| Measure | §18 | Now | MLB |
|---|---|---|---|
| Runs/team-game | 5.47 [5.47] | 5.25 [5.54] | about 4.4 |
| K% | 7.0 [7.0] | 9.9 [9.6] | 22.6 |
| BB% | 8.8 [8.7] | 11.2 [11.6] | 8.2 |
| P/PA | 2.73 | 3.30 | 3.89 |
| Pitches/game | 215 [220] | 265 [268] | |
| Z-Swing / O-Swing | 85.6 / 21.9 | 64.4 / 19.3 | 67.4 / 29.2 |
| Z-Swing at 0 / 1 / 2 strikes | 83.8 / 84.2 / 98.0 | 48.8 / 75.3 / 97.7 | 48.4 / 76.8 / 88.7 |
| O-Swing at 0 / 1 / 2 strikes | 15.3 / 19.0 / 47.1 | 8.2 / 17.3 / 47.2 | 18.2 / 29.9 / 39.3 |
| Heart / shadow in / shadow out / chase / waste swing % | 91.9 / 77.0 / 40.6 / 10.6 / 1.0 | 69.0 / 58.3 / 34.0 / 10.9 / 1.1 | 71.9 / 61.0 / 46.3 / 25.9 / 6.6 |
| Called-strike share of pitches | | 18.2 | |

**Reading.** In the zone the batters now swing as MLB's do at every count. Outside the zone they swing too little (chase 11% against 26%; at 0 strikes 8% against 18%), so walks rise to 11% and strikeouts reach only 10%. Two gaps remain: too few chases off the zone (the swing decision against the believed location: Discipline b and the angle noise, Q87 step 4) and too few fouls (§10–§17).

## 23. MLB swing curve against distance from the zone edge (2026-12-03, Q101 A)

Same six-day sample as §19 (22,921 pitches). Script: [swing_curve_by_edge_distance.py](../../analysis/statcast/swing_curve_by_edge_distance.py) (it also prints the pitch count of each cell). Distance is signed, from the edge of the zone widened by the ball's radius as in the band rule: negative inside (distance to the nearest edge), positive outside (straight-line distance to the zone). Direction: for a pitch outside, the side with the larger excess; for a pitch inside, the nearest edge. Inside and outside are relative to the batter. Pitch groups are over all counts.

**Summary of each curve.** Plateau = swing % from −20 to −12 cm; floor = 30 to 40 cm; d50 = where the curve (3-bin running mean) crosses halfway between them; width = distance from the 75% point to the 25% point of the drop.

| Curve | Plateau % | Floor % | d50 (cm) | Width 75→25% (cm) | Pitches |
|---|---|---|---|---|---|
| 0 strikes | 54.8 | 3.3 | +3.2 | 18.2 | 9,043 |
| 1 strike | 84.2 | 8.4 | +4.3 | 15.8 | 6,915 |
| 2 strikes | 93.8 | 8.8 | +10.2 | 18.3 | 6,963 |
| FF + SI | 73.1 | 0.4 | +5.5 | 16.3 | 10,555 |
| SL + ST | 73.5 | 10.0 | +9.9 | 23.0 | 5,138 |
| CU | 62.3 | 17.9 | +9.2 | 21.4 | 2,340 |
| CH + FS | 80.3 | 6.4 | +9.6 | 17.6 | 3,126 |
| Below | 70.0 | 12.8 | +10.3 | 22.7 | 6,044 |
| Above | 74.0 | 1.2 | +9.6 | 14.7 | 3,866 |
| Inside (toward batter) | 74.1 | 2.4 | +9.5 | 19.7 | 4,922 |
| Outside (away) | 73.5 | 4.2 | +4.9 | 18.2 | 8,089 |
| All | 73.1 | 7.2 | +6.9 | 18.0 | 22,921 |

- **The curve is wide.** For all pitches, swing rate falls from 75% of its drop to 25% over about 18 cm (about two ball widths), and the drop starts about 10 cm inside the edge. Real batters do not see a sharp zone edge at commit.
- **Strikes move the curve outward, with the same width.** The halfway point is +3 cm at 0 strikes, +4 cm at 1 strike and +10 cm at 2 strikes; the width stays 16–18 cm.
- **Breaking and off-speed pitches get a wider curve and more far chases.** Fastballs: halfway at +5.5 cm, width 16 cm, almost no swings past 30 cm (0.4%). Sliders and sweepers: +9.9 cm, 23 cm, floor 10%. Curves: floor 18%. Changeups and splitters: +9.6 cm, 18 cm.
- **Below the zone is where far chases happen.** Low pitches: floor 13% and width 23 cm. High pitches: narrow (15 cm) with almost no far chase (1%). Away from the batter: halfway only +4.9 cm, so batters chase less off the outer edge than off the inner one (+9.5 cm).
- **Limits.** Six June days; bins past +30 cm and the curve and changeup columns have fewer than 100 pitches a bin, so their floors are noisy. The zone top and bottom are Statcast's per-pitch estimates, which add some width to every curve. The halfway points come from a running mean and move by about 1–2 cm with the choice of plateau and floor ranges.

Swing % by 2 cm bin:

| Distance (cm) | 0 | str | 1 | str | 2 | str | FF+SI | SL+ST | CU | CH+FS | below | above | inside | outside | all |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| -20..-18 | 54.6 | 84.5 | 96.4 | 73.1 | 77.4 | 61.7 | 76.4 | 72.7 | 72.2 | 73.7 | 74.9 | 73.8 |
| -18..-16 | 55.5 | 85.0 | 92.7 | 73.0 | 73.8 | 65.5 | 81.4 | 69.9 | 73.5 | 72.6 | 76.5 | 73.7 |
| -16..-14 | 53.6 | 85.5 | 95.5 | 74.2 | 71.6 | 54.4 | 80.4 | 69.3 | 72.3 | 74.9 | 72.4 | 72.4 |
| -14..-12 | 55.7 | 82.3 | 91.4 | 72.2 | 72.0 | 65.6 | 81.5 | 68.8 | 76.8 | 74.9 | 71.0 | 72.7 |
| -12..-10 | 49.8 | 78.3 | 90.7 | 68.1 | 65.9 | 57.9 | 76.0 | 66.1 | 75.3 | 71.4 | 63.1 | 67.9 |
| -10..-8 | 42.7 | 79.2 | 88.3 | 67.7 | 62.8 | 53.7 | 70.0 | 64.8 | 66.5 | 69.5 | 64.4 | 66.1 |
| -8..-6 | 44.7 | 70.8 | 88.5 | 62.9 | 66.2 | 56.6 | 74.2 | 64.6 | 68.2 | 67.0 | 60.7 | 64.4 |
| -6..-4 | 40.4 | 68.8 | 81.6 | 57.3 | 61.5 | 54.0 | 71.6 | 60.5 | 70.1 | 58.2 | 54.9 | 59.8 |
| -4..-2 | 41.8 | 70.2 | 82.2 | 58.4 | 59.2 | 60.4 | 73.8 | 57.8 | 68.3 | 66.1 | 56.0 | 60.8 |
| -2..+0 | 33.3 | 62.1 | 79.7 | 53.3 | 60.6 | 54.9 | 72.5 | 63.3 | 59.3 | 54.7 | 53.5 | 57.2 |
| +0..+2 | 34.4 | 55.1 | 73.9 | 48.6 | 54.9 | 52.4 | 62.9 | 55.4 | 54.1 | 59.6 | 46.1 | 52.8 |
| +2..+4 | 28.5 | 50.7 | 67.6 | 45.8 | 49.3 | 39.6 | 59.3 | 47.3 | 53.0 | 52.4 | 40.4 | 47.2 |
| +4..+6 | 25.4 | 42.0 | 63.8 | 34.2 | 49.5 | 41.8 | 61.3 | 46.1 | 41.4 | 43.2 | 40.4 | 42.6 |
| +6..+8 | 24.6 | 41.8 | 62.2 | 34.9 | 47.0 | 39.0 | 53.4 | 48.5 | 37.9 | 50.0 | 35.2 | 42.1 |
| +8..+10 | 20.3 | 37.9 | 51.4 | 27.8 | 44.1 | 41.7 | 38.0 | 38.8 | 43.5 | 32.2 | 28.3 | 34.9 |
| +10..+12 | 19.9 | 33.2 | 51.9 | 26.7 | 40.8 | 40.5 | 44.3 | 44.8 | 37.1 | 37.3 | 23.6 | 34.3 |
| +12..+14 | 15.1 | 24.1 | 43.2 | 20.7 | 32.2 | 29.3 | 36.0 | 36.5 | 19.2 | 30.0 | 21.8 | 27.1 |
| +14..+16 | 15.5 | 27.3 | 43.2 | 15.5 | 37.0 | 36.1 | 44.3 | 43.3 | 22.2 | 23.0 | 23.0 | 29.3 |
| +16..+18 | 10.6 | 24.0 | 36.6 | 15.0 | 30.8 | 26.5 | 35.8 | 33.9 | 18.8 | 23.6 | 16.5 | 23.8 |
| +18..+20 | 8.7 | 18.8 | 28.2 | 9.4 | 26.0 | 41.2 | 21.1 | 24.3 | 12.5 | 19.8 | 15.1 | 18.8 |
| +20..+22 | 10.0 | 15.7 | 31.6 | 7.3 | 30.5 | 23.8 | 26.0 | 31.2 | 9.2 | 22.4 | 13.0 | 19.2 |
| +22..+24 | 12.9 | 18.8 | 20.0 | 5.0 | 27.2 | 28.2 | 22.5 | 32.3 | 3.0 | 16.9 | 9.6 | 17.1 |
| +24..+26 | 1.8 | 21.2 | 16.3 | 3.5 | 17.3 | 25.5 | 15.0 | 20.2 | 4.8 | 10.3 | 6.6 | 12.3 |
| +26..+28 | 6.4 | 11.1 | 19.0 | 8.0 | 15.5 | 22.9 | 13.2 | 21.4 | 3.5 | 5.9 | 9.8 | 12.9 |
| +28..+30 | 6.8 | 5.5 | 11.8 | 3.2 | 17.4 | 6.2 | 8.9 | 11.5 | 0.0 | 13.6 | 8.3 | 8.5 |
| +30..+32 | 2.9 | 4.7 | 9.5 | 0.0 | 10.7 | 14.3 | 7.1 | 12.0 | 0.0 | 5.0 | 3.8 | 6.1 |
| +32..+34 | 1.5 | 5.9 | 8.7 | 0.0 | 5.0 | 11.5 | 11.6 | 8.8 | 0.0 | 0.0 | 6.8 | 5.8 |
| +34..+36 | 4.4 | 17.6 | 10.8 | 2.3 | 14.8 | 26.5 | 4.9 | 17.4 | 3.8 | 0.0 | 5.9 | 11.2 |
| +36..+38 | 5.3 | 10.9 | 8.1 | 0.0 | 11.4 | 22.2 | 2.9 | 17.1 | 3.2 | 0.0 | 0.0 | 8.2 |
| +38..+40 | 4.2 | 3.1 | 5.8 | 0.0 | 11.5 | 8.3 | 3.7 | 7.0 | 0.0 | 12.5 | 3.4 | 4.6 |

## 24. Q101 A: the sim's swing curve against MLB's (2026-12-03, on `93fdeee`)

`swing_curve_probe` (new; 60 games, seed 0; same bins and summary as §23: plateau, floor, halfway point, 75→25% width), sim (MLB §23):

| Curve | Halfway, cm | Width, cm |
|---|---|---|
| All | +3.5 (+6.9) | 11.2 (18) |
| 0 / 1 / 2 strikes | +0.3 / +2.8 / +10.8 (+3.2 / +4.3 / +10.2) | 7.9 / 10.2 / 13.4 (18 / 16 / 18) |
| Four-seam / slider / curve / changeup | +2.3 / +4.3 / +5.3 / +3.8 (+5.5 / +9.9 / +9.2 / +9.6) | 11.5 / 11.8 / 12.6 / 9.2 (16 / 23 / 21 / 18) |

Counterfactuals (same games): perception scale 2.9 → 4.0 (angle, spin and release noise): halfway +4.0, width 12.6; Discipline b 1.4 → 2.0: halfway +5.5 (2 strikes +14.6, past MLB's +10.2), width 13.1. Neither gives MLB's width.

How sure the batter is at the moment he decides (dominant hypothesis at commit, against the true crossing): believed σ 4–5 cm each way for every type; actual RMS error four-seam 7.1 / 6.5 cm (across / height), slider 9.1 / 11.6, curve 6.8 / 13.1, changeup 9.3 / 14.5. He is two to three times too sure of himself on off-speed pitches, which is a second, separate finding.

**Reading.** The sim's curve is too sharp (about 60% of MLB's width) and, before two strikes, set too far inside. MLB's width mixes many batters with different leans and per-pitch zone estimates (Statcast's sz_top/sz_bot), so part of it is talent spread that the average-player baseline should not have (owner, 2026-12-03); how much is not known. Not checked independently.

## 25. Q102 A: is the batter too sure, and how wide is one MLB batter's curve? (2026-12-03, `a670987`)

**The batter's belief is nearly right on average.** `swing_curve_probe` (60 games, seed 0) now splits §24's error check by whether the dominant hypothesis is the true type, and checks the believed P(strike) against the true call:

| | Correct read: believed σ across / height, cm | RMS error across / height, cm | Misread: RMS error across / height, cm |
|---|---|---|---|
| Four-seam (n 7,663 / 148) | 5.4 / 5.2 | 6.8 / 5.7 | 14.9 / 25.2 |
| Slider (2,749 / 574) | 4.7 / 5.1 | 5.1 / 5.5 | 18.3 / 25.6 |
| Curve (1,603 / 337) | 4.2 / 4.4 | 5.4 / 5.9 | 10.1 / 28.9 |
| Changeup (1,196 / 782) | 4.7 / 5.2 | 4.7 / 6.4 | 13.3 / 21.9 |

Believed P(strike) against the true share in the zone, by tenth: 0.02→0.04, 0.15→0.20, 0.25→0.27, 0.35→0.39, 0.45→0.45, 0.55→0.55, 0.65→0.61, 0.75→0.71, 0.85→0.82, 0.97→0.95. So §24's "two to three times too sure" came from misread pitches, which the batter's mixture of types already allows for; on correct reads he is only 0–30% too sure. **§24's overconfidence reading is withdrawn.** The slope of believed crossing height on true height is 0.90 (n 7,474, 30 games).

**MLB's curve is just as wide inside one batter.** Script: [swing_curve_within_batter.py](../../analysis/statcast/swing_curve_within_batter.py): P(swing) = floor + (plateau − floor)·sigmoid((d50 − d)/s), with a plateau and d50 for each count, a floor for each strike count, a d50 offset for each pitch group, and (within-batter fit) a d50 shift for each batter with at least min_n pitches; width 75→25% = 2 ln3·s. Savant, 20 days (2025-06-03 to 06-22, 71,779 pitches from −20 to +40 cm; run in the thread "Measure where MLB fouls go"):

| Fit | s, cm | Width, cm | Batter shift SD, cm |
|---|---|---|---|
| MLB pooled | 8.62 | 18.9 | – |
| MLB within batter, min_n 100 (313 batters) | 8.69 | 19.1 | 4.4 |
| MLB within batter, min_n 200 (174 batters) | 8.67 | 19.1 | 4.3 |
| Sim, same model (60 games, all batters average) | 3.84 | 8.4 | – |

Batters do differ in where they stop swinging (SD about 4 cm), but once count and pitch type are in the model this adds nothing to the width. **The width is inside each batter**, so it is not talent spread and the average-player baseline should have it. With a normal error in place of the logistic, MLB's width is that of a decision made on a location estimate with an error of about 15 cm SD (1.7·s); the sim's is about 6.5 cm. (Statcast's own location and per-pitch zone errors are a few cm at most and are part of the 15.) MLB d50 within batter: 0 strikes −1 to +2 cm, 1 strike +2 to +4 cm, 2 strikes +8 to +10 cm.

**Sources on a batter's location error** (read 2026-12-03): Gray 2002 (J Exp Psychol HPP 28:1131, virtual batting, six college players, no binocular cues): mean absolute swing height error 0.2 m, and swing height followed the pitch's height change from speed with only 26–57% of its slope; he fitted the batter's height estimate as taken at a fixed 440 ms after release. This is an upper bound (no stereo, monitor). The "Bayesball" preprint (authors not checked) (bioRxiv 2022.10.12.511934) shows from Statcast that batters lean on a prior for height, but gives its sizes only in figures. Neither gives a judgment error at commit for a real pitch.

**Reading.** The sim batter is not overconfident; he sees too well. His location error when he decides is about 6 cm; a real batter's effective error is about 15 cm. Raising the perception scale to 4.0 (§24) gave only 12.6 cm of width, so the angle noise is not where the error lives. Next: split the sim's error at commit into its parts (angle noise, time-to-arrival, break spread, view cut-off and commit time) and compare each with a source.

## 26. Where the sim batter's location error comes from (2026-12-03, counterfactuals on `ca10660`)

`swing_curve_probe`, 20–30 games, seed 0; width = the §25 model fit (pooled, all batters average), or the §24 curve summary where marked.

| Change | Correct-read RMS error at commit, four-seam across / height, cm | Slope believed on true height | Width, model fit, cm | Plateau (all), % |
|---|---|---|---|---|
| None (perception scale 2.9, decision latency 0.05 s) | 6.9 / 5.7 | 0.90 | 8.4 | 70 |
| Perception scale 0.01 (no angle, release or spin noise) | 0.9 / 0.7 | 1.00 | (curve 1.5) | 71 |
| Break-spread belief × 0.01 | 6.9 / 5.7 | 0.91 | (curve 12.3) | 69 |
| Decision latency 0.10 s | 9.1 / 7.6 | 0.82 | 9.5 | 66 |
| Decision latency 0.15 s | 12.9 / 11.9 | 0.69 | 10.9 | 56 |

- **All of the error comes from the angle, release and spin noise** (the perception scale), which the filter averages over about 20 samples. The break-spread belief has no effect in games (as in §24; the probe's setting may not reach the per-batter memory that sets it, not checked).
- **The decision latency matters.** `T_latency` (decision to first motor output, 0.05 s) is an [E] value with no source (agent-models §3.4). It is also the batter's last look: he uses nothing he sees after the commit to decide. Longer latency gives more error and a flatter height slope (more lean on the type's usual path), and much more on breaking pitches, which is MLB's pattern (§23: slider and curve curves wider than the four-seam's). But at 0.15 s the fitted width is still only 11 cm (MLB 19) and in-zone swings fall to 56% (MLB 73), so latency alone is not the fix.
- **Sources read for the next step**: Calderone & Kaiser 1989 (Percept Psychophys 45, Table 1): the threshold to detect that a target speeds up is a change of 39–90% of its speed, against about 6% for a speed difference, and people report free fall as constant speed. So a batter senses the ball's curving (its acceleration) much worse than its position or speed. The sim's filter fits each pitch's break from the angles as if it sensed acceleration as well as position. This is the next mechanism to check, together with a sourced visual-to-motor delay (to find: Brenner & Smeets; Brouwer, Brenner & Smeets 2002, Percept Psychophys 64:1160, not yet read).
- **Brouwer, Brenner & Smeets 2002** (Percept Psychophys 64:1160, read 2026-12-03): with 300–900 ms of viewing, people need a change of about 25% of the target's speed over the view to detect that it speeds up or slows down, in a percentage that does not depend on viewing time; the authors say this probably underestimates the threshold, and conclude that acceleration "is not used in this simple manner to intercept moving targets." Earlier values: about 20% (Babler & Dannemiller 1993), about 60% (Calderone & Kaiser 1989). **Proposed mechanism (Q103):** each pitch, the batter misjudges how much the ball curves (its acceleration away from a straight line) by a persistent error of about 25% (SD), the same way the sim already models his persistent angle and timing misjudgments, and his filter knows that spread. Not built.

## 27. Q103 A: the misjudged curve, built (2026-12-03, `b194f82`, not merged)

Built from the spec (agent-models §3.3, *Misjudged curve*): each pitch the batter sees the ball's bow away from its release→plate chord multiplied by (1 + ε), ε ~ N(0, 0.25²) across and in height, and his filter carries ε as two more persistent-error states. The Jacobian test covers the new columns.

Swing curve (60 games, seed 0), before (`93fdeee`/§24–25) → now, MLB (§23, §25):

| Measure | Before | Now | MLB |
|---|---|---|---|
| Width, §25 model fit, cm | 8.4 | 9.4 | 19 |
| Width, all pitches (curve summary), cm | 11.2 | 15.3 | 18 |
| Width four-seam / slider / curve / changeup, cm | 11.5 / 11.8 / 12.6 / 9.2 | 10.5 / 15.1 / 18.8 / 22.5 | 16 / 23 / 21 / 18 |
| Halfway 0 / 1 / 2 strikes, cm | +0.3 / +2.8 / +10.8 | +0.3 / +3.7 / +14.0 | +3.2 / +4.3 / +10.2 |
| Correct-read height error, four-seam / slider / curve / changeup, cm | 5.7 / 5.5 / 5.9 / 6.4 | 6.6 / 9.2 / 10.1 / 9.0 | – |

His believed P(strike) stays about as right as before (0.96 believed → 0.93 true at the top, 0.03 → 0.04 at the bottom).

Full games (300, seeds 0 [1000]), before → now: runs 5.25 [5.54] → 4.33 [4.03]; K% 9.9 → 11.2 [11.5]; BB% 11.2 → 10.9 [11.2]; HR/PA 2.65% [2.36]. `chase_band_probe` swing % by band: heart 67.8, shadow in 57.4, shadow out 37.3, chase 13.5 (before 10.9; MLB 26.1), waste 1.2 (MLB 7.7).

**Reading.** The misjudged curve is real and in the right direction: breaking and off-speed curves are now wider than the four-seam's, as in MLB, and runs fall to about MLB's level because he meets breaking balls less squarely. But the curve as a whole is still about half MLB's width and chases are half MLB's. The four-seam curve did not widen (its bow is small), and MLB's four-seam curve is 16 cm. So a second limit acts on every pitch, the fastball too. Candidates: the decision latency (0.05 s, no source; §26 shows it widens every pitch's curve), and how long the batter looks before he decides.

## 28. Q104 A: a sourced decision delay (2026-12-03, counterfactuals on `36efcb4`)

**Sources** (read 2026-12-03): Higuchi et al. 2016 (PLoS ONE 11:e0148498; 10 college players, pitching machine at 32 and 40 m/s, shutter goggles): hiding the last 150 ms before the ball's arrival did not change how well the bat met the ball (vertical spread as with full view), while hiding from 150 ms after release did; they put the limit on the late part of the flight down to visuo-motor delay. Nasu 2018 (NTT Technical Review 16(3):12; motion capture of former professional batters): the swing begins to adjust to a changeup about 300 ms after release (about 280 ms before it arrives), and "another 150–200 ms" passes from seeing to responding (stated, not measured there). Muraskin et al. 2015 (NeuroImage 123:1; simulated pitches, button press, not a swing): college players' go/no-go responses at 445 ms after pitch start. So what a batter sees in about the last 150 ms does not reach the swing, against the sim's 50 ms (`T_latency`, no source).

**Counterfactuals** (`swing_curve_probe` 30 games, seed 0, curve misjudgment on):

| Decision delay | Four-seam height error, correct read, cm | Width, model fit / curve summary, cm | Plateau (swing % well inside), % | Halfway 0 / 2 strikes, cm |
|---|---|---|---|---|
| 0.05 s (now) | 6.6 | 9.4 / 15.3 | 69 | +0.3 / +14.0 |
| 0.15 s | 12.8 | 12.9 / 18.1 | 54 | −3.8 / +12.3 |
| 0.20 s | 19.6 | 14.2 / 15.1 | 29 | +4.9 / +14.9 |
| MLB | – | 19 / 18 | 73 | +3.2 / +10.2 |

His belief stays honest at every delay (mean z² 0.8–1.3). **The sourced 0.15 s gives about the right error on the four-seam (13 cm) and the right curve width, but the batter then stops swinging at strikes** (54% well inside the zone against MLB's 73%; at 0 strikes 39% against 55%). The swing decision weighs his chance of contact at the moment he decides, and with 13 cm of doubt that chance is low. A real batter swings anyway, because most of what he will learn about the location still reaches the bat while it moves: the swing is corrected until about 150 ms before contact (Higuchi 2016), and the decision is made earlier than that. In the sim the decision already credits a correction (`CORRECTION_CREDIT`, `Adjustability`, until 60 ms before arrival, `adj_cutoff_s`), so the next question is whether that credit and his own contact window are right. Not built: `T_latency` stays 0.05 s on the branch.

## 29. Q105 A: decide early, count on the later bat adjustment (2026-12-03, branch, not merged)

Built from the spec (agent-models §3.4–§3.6): `T_latency` 0.15 s and `adj_cutoff_s` 0.15 s (Higuchi 2016, Nasu 2018); the swing decision's contact chance uses the doubt his filter will have when his bat stops adjusting (`Bank::expected_doubt`: covariance-only updates at the look times he still has), in place of `CORRECTION_CREDIT`.

| Run | Runs | K% | BB% | Z-Swing | O-Swing | Contact (zone) | Chase band swing % |
|---|---|---|---|---|---|---|---|
| Before (`36efcb4`, delay 0.05 s, perception scale 2.9) | 4.33 | 11.2 | 10.9 | – | – | – | 13.5 |
| Q105, perception scale 2.9 (100 games) | 1.98 | 39.0 | 15.0 | – | – | – | 13.9 |
| Q105, perception scale 1.0 (`run_env_diag` 60 games) | 3.77 | 19.0 | 12.9 | 58.6 | 21.7 | 69.3 (76.1) | 14.6 |
| MLB 2024 | ~4.4 | 22.6 | 8.2 | 67.8 | 28.5 | ~76 (~85) | 26.1 |

Swings, RMS height error of his aim at commit → when the bat stops adjusting: perception scale 2.9: 19.0 → 10.0 cm; 1.0: 14.5 → 7.6 cm.

**Reading.** With the sourced delay, the perception scale of 2.9 makes the batter nearly blind late in the pitch: he misses so often that K% is 39. That scale was set when the batter decided and corrected his bat on what he saw 0.06–0.2 s before the ball arrived, and it is above its own sourced range (0.5–2.0, calibration-targets). With the delay sourced, the scale's own middle value (1.0) gives K% 19 and runs 3.8, close to MLB. Chases are still about half of MLB's (14.6% against 26%) and swings at strikes 59% against 68%. The perception scale is a calibrated value, so changing it is the owner's decision (Q106).

## 30. Q106 A: perception scale back to 1.0, full games (2026-12-03, branch, not merged)

`Knobs::calibrated_m3().perception` 2.9 → 1.0 (owner Q106; the middle of its 0.5–2.0 range). Standard run, 300 games, seeds 0 [1000]: runs 3.60 [–]; K% 19.7 [20.0]; BB% 13.1 [13.0]; HR/PA 2.00% [1.94]; P/PA 3.60. `run_env_diag` 300: Z% 50.5, Swing 39.9, Z-Swing 58.7, O-Swing 20.8, contact 68.5 (zone 74.6), SwStr 12.6, called strikes 20.8, fouls 32.8% of contact. `chase_band_probe` swing %: heart 63.4, shadow in 51.4, shadow out 34.1, chase 11.6, waste 1.2 (MLB 72.3 / 61.0 / 45.4 / 26.1 / 7.7). Swing curve (60 games): width 15.6 cm (curve summary) / 11.2 cm (model fit), MLB 18 / 19; RMS height error of a swing's aim 14.5 cm at the decision, 7.5 cm when the bat stops adjusting. Believed P(strike) still close to the true share (0.95 → 0.90 at the top, 0.03 → 0.08 at the bottom).

**Reading.** Strikeouts and runs are now near MLB's; walks are high (13 against 8) because batters swing less than MLB batters in every band, by 9 points at the heart and 15 in the chase band. The batter's location belief is honest, so the gap is in what he thinks a swing is worth: in the chase band he expects a swing to cost 0.03 runs more than a take. Next: check his value of a swing and of a take by band against MLB's measured run values of swings and takes by attack zone (Savant swing/take).

## 31. What a swing is worth: the batter's belief against MLB's measured run values (2026-12-03)

MLB: mean `delta_run_exp` of swings and of takes by band, 20 Savant days (2025-06-03 to 06-22), script [swing_take_value_by_band.py](../../analysis/statcast/swing_take_value_by_band.py) (run in the thread "Measure where MLB fouls go"). These are values after the fact, of the pitches batters chose to swing at or take, so they carry the batters' own selection. Sim: the batter's believed values at the decision (`chase_band_probe`, on `243d8fb`), relative to the count, same sign.

| Band | MLB swing / take / swing − take | Sim believed swing / take / swing − take |
|---|---|---|
| Heart | +0.005 / −0.057 / +0.062 | −0.029 / −0.067 / +0.038 |
| Shadow in | −0.026 / −0.037 / +0.011 | −0.036 / −0.059 / +0.023 |
| Shadow out | −0.049 / +0.039 / −0.088 | −0.047 / −0.048 / +0.001 |
| Chase | −0.078 / +0.057 / −0.135 | −0.062 / −0.030 / −0.032 |
| Waste | −0.108 / +0.053 / −0.161 | −0.083 / −0.006 / −0.077 |

MLB by strikes, chase band swing − take: 0 strikes −0.092, 1 strike −0.114, 2 strikes −0.176.

- **Off the zone, MLB batters chase pitches that cost them far more than our batter thinks a chase costs** (−0.135 runs against −0.032). So our batter does not chase less because he fears it more. He already leans hard toward "strike" (Discipline's distortion makes a chase-band pitch look 58% likely a strike to him, against 24% believed), and still the swing looks bad to him.
- **In the zone he thinks a swing is worth about 0.03 runs less than MLB swings turn out to be** (heart −0.029 against +0.005). That would lower his swing rate in every band, which is what §30 shows (9 points low at the heart, 15 in the chase band).
- Swing-miss scale 1.4 → 1.0 (60 games): zone contact 74.6 → 78.4% (MLB about 85), swings in the zone 58.7 → 59.3%: his contact is not what holds his swings down.
- **Next:** find which part of his swing value is low with a source: his believed contact chance against his real contact by band, and the run value he gives a ball in play and a foul (`values::contact_value`, `FOUL_SHARE`) against MLB's.

## 32. The chases are lost to stopped swings (2026-12-03, counterfactuals on `d63ac02`)

**His contact belief is flat; his real contact is not** (`swing_curve_probe` 20 games, swings by band, believed contact chance → real contact): heart 0.61 → 0.77, edge in 0.60 → 0.73, edge out 0.58 → 0.58, chase 0.53 → 0.22. His belief does not know that a pitch off the plate is harder to reach. Fixing that alone would lower his chases further, so it is not the chase fix (kept as a separate finding).

**Deciding on his best guess** (his doubt shrunk to a tenth in the decision; 30 games): chase band 9.2%, O-Swing 14.6: fewer chases. Not the fix.

**No check swings** (`CHECK_THETA_RUNS` 0.03 → 99, so he never stops a swing he has started; `run_env_diag` 30 games, seed 0), against the same 30 games as they are:

| | As now | No check swings | MLB |
|---|---|---|---|
| Swing % shadow out / chase / waste (`run_env_diag` bands) | 36.7 / 14.5 / 1.4 | 40.1 / 26.2 / 9.8 | 45.4 / 26.1 / 7.7 |
| O-Swing / Z-Swing | 21.9 / 58.8 | 29.7 / 58.1 | 28.5 / 67.8 |
| K% / BB% / runs | 20.1 / 12.6 / 3.59 | 20.7 / 9.2 / 3.42 | 22.6 / 8.2 / ~4.4 |
| Check swings started | 472 (16 a game; 332 called balls) | 0 | – |

**Reading.** The batter does start swings at chase pitches about as often as MLB batters swing at them. He then stops most of them: he keeps watching after he decides, sees the pitch is a ball, and brakes in time for a called ball. Sixteen stopped swings a game is far more than a real batter manages. What limits a real batter is how late he can still stop a swing he has started and how long the stop takes (the brake now starts 0.15 s after he sees the ball is bad, takes 40 ms, and may begin until 60% of the way from the swing's start to contact, all [E]). Next: find sources for these and for how often MLB batters check a swing.

## 33. Q107 A: a sourced limit on stopping a swing (2026-12-04, `ff0afa4`, not merged)

**Source.** Petrich & Clark 2018 (presented at SABR's Sabermetrics, Scouting and the Science of Baseball; jpetrich.github.io/CheckedSwings): one hitter, pitching machine, a red light at a random 10–250 ms after the ball left the machine told him to check his swing (77 tries): every check succeeded with the light at least 380 ms before the plate, every one failed under 240 ms, and his commit point was about 280 ms before the plate. One hitter and a light cue (a simpler signal than judging a pitch), so a weak source; the time is a lower bound for a pitch judged in flight. Gray 2009 (J Exp Psychol Applied 15:91) models a batter's check swing in a simulator but its numbers were not readable here. **Built:** a check is allowed only until `CHECK_COMMIT_S` = 0.28 s before his own planned contact (agent-models §3.6).

Standard run, 300 games, seeds 0 [1000], before (§30, `243d8fb`) → now: runs 3.60 → 3.10 [3.07]; K% 19.7 → 21.3 [20.8]; BB% 13.1 → 9.7 [9.5]; HR/PA 2.00 → 2.13% [2.05]; P/PA 3.60 → 3.41. `run_env_diag` 300: Z-Swing 58.8, O-Swing 29.7 (MLB 67.8 / 28.5), contact 66.1 (zone 74.6), SwStr 15.0, checks started 53 in 300 games (was about 16 a game).

| Band (`chase_band_probe`) | Swing % now | MLB |
|---|---|---|
| Heart | 62.9 | 72.3 |
| Shadow in | 52.6 | 61.0 |
| Shadow out | 40.5 | 45.4 |
| Chase | 26.0 | 26.1 |
| Waste | 11.5 | 7.7 |

Swing curve (60 games): width 18.2 cm (model fit; MLB 19.1), 19.2 cm (curve summary; MLB 18.0); halfway 0 / 1 / 2 strikes −1.3 / +4.6 / +15.5 cm (MLB +3.2 / +4.3 / +10.2); far-off floor at 2 strikes 27.5% (MLB 8.8); slider / curve / changeup floors 13 / 19 / 16% (MLB 10 / 18 / 6).

**Reading.** Chases and the curve's width now match MLB. Still off: swings at strikes (59 against 68% in the zone), so too few balls are put in play early and P/PA is low; two-strike swings at pitches far off the plate (28% against 9%); and runs fell to 3.1 (MLB about 4.4), because more chases make weak contact and fewer walks. None of this is tuned; the open items are in TASKS.md.

## 34. Review P1-1 and Q110 A: hitter's counts, his own contact, sitting on a pitch (2026-12-04, `d2c932a`, merged)

The review (docs/reviews/2026-12-04-opus-batter-discipline-review.md) found that in hitter's counts the batter took nearly every strike down the middle: swing % at heart pitches 3-0 0, 3-1 16, 2-0 37, 2-1 69 (MLB 18.8 / 81.9 / 65.4 / 84.2, §19).

**His own contact.** His believed contact chance at the heart was 0.53 against 0.77 real (with the bat-limit fix, review P2-2). The hand-set windows (6 cm, 25 ms, 12 cm) were narrower than the sim's own bat-ball contact. Fitted by maximum likelihood to 6,183 full swings (60 games, `swing_curve_probe` `BB_SWING_CSV`, his final aim error against contact, his own execution noise fixed): height 10.0 cm, time 34 ms, along the bat 23 cm, height edge softness 4.8 cm. He now expects 0.70 at the heart (real 0.75). Off the plate he expects 0.65 where he makes 0.43: his aim error grows off the plate (RMS height 7 cm at the heart, 17 cm in the chase band), mostly from misread breaking balls he does not know he misread.

**MLB values by count** (`analysis/statcast/contact_value_by_count.py`, 20 June-2025 Savant days, run in the thread "Measure where MLB fouls go"; output kept at `/mnt/project-files/reviews/contact_value_by_count_mlb.txt`): at 3-1 a swing at a heart pitch is worth −0.086 runs and a take −0.069, yet MLB batters swing at 80% of them. A batter who weighs each pitch takes them; with any sourced value table the weighing decision cannot reach MLB's 3-1 rate.

**Q110 A (owner, 2026-12-04): sitting on a pitch.** The pre-pitch approach is now take, weigh or sit (`batter::Approach`, `APPROACH_SHARE`); a sitting batter swings at any pitch he believes is a strike (`SIT_INSET` 0; with 5 cm he reached only 76% at 3-1 sitting on every pitch). Shares fitted on the weighing decision to the §19 heart rates. Result (60 games): heart swing % 0-0 46, 1-0 60, 2-0 63, 3-0 12, 0-1 83, 1-1 83, 2-1 86, 3-1 80, two strikes 97-100 (MLB 93).

Standard run (`d2c932a`): runs 3.10 → 2.80 [3.07 → 2.62]; K% 21.3 → 20.1 [20.8 → 20.2]; BB% 9.7 → 6.3 [9.5 → 6.5]; HR/PA 2.14% → 1.97% [2.08% → 2.20%]. `run_env_diag 30 0`: Z-Swing 58.1 → 64.1 (MLB 67.8), O-Swing 29.6 → 34.4 (28.5), swing % shadow out / chase / waste 46.9 / 28.8 / 14.3 (MLB 45.4 / 26.1 / 7.7), P/PA 3.31 (3.89).

**Open (Q111, owner chose to merge first):** with two strikes he swings at pitches far off the plate 44% (MLB 8.5-9.3%) and in the chase band 59-81% (MLB 34-40%), so walks are low (6.4%) and runs fall. Cause to test first: his read of the pitch type is overconfident (changeups misread about 46% of the time while his weight on his read averages 0.75), so he does not expect the larger error off the plate.

## 35. Q111: why he chases far off the plate with two strikes (2026-12-04, main `3c1736b`, no game change)

Probes (60 games, seed 0, `Game::with_population`): [two_strike_chase_probe](../../sim/crates/bb_game/examples/two_strike_chase_probe.rs), [two_strike_cf_probe](../../sim/crates/bb_game/examples/two_strike_cf_probe.rs), [far_contact_probe](../../sim/crates/bb_game/examples/far_contact_probe.rs), [read_calibration_probe](../../sim/crates/bb_game/examples/read_calibration_probe.rs). The lean counterfactuals use the probe-only [env override](patches/2026-12-04-discipline-env-override.patch).

**Swing % by strikes and band** (heart / shadow in / shadow out / chase / waste; MLB from §19):

| Discipline lean (c_D, b_D) | 0 strikes | 1 strike | 2 strikes |
|---|---|---|---|
| As now (0.5, +1.4) | 50.7 / 40.8 / 25.5 / 11.4 / 2.6 | 83.1 / 69.1 / 50.8 / 23.4 / 6.9 | 98.7 / 96.9 / 86.1 / 69.8 / 39.8 |
| None (1.0, 0.0) | 46.3 / 28.1 / 15.5 / 6.0 / 2.6 | 75.6 / 53.6 / 28.4 / 12.7 / 3.4 | 86.6 / 66.7 / 44.8 / 20.7 / 5.5 |
| (1.0, +0.5) | 50.7 / 31.5 / 17.8 / 7.8 / 1.2 | 78.8 / 57.3 / 35.6 / 14.4 / 4.8 | 90.8 / 76.7 / 54.2 / 30.4 / 14.3 |
| (0.75, +0.7) | 50.7 / 34.6 / 19.4 / 8.0 / 2.2 | 78.6 / 60.7 / 37.6 / 16.5 / 4.5 | 93.1 / 82.4 / 66.2 / 38.9 / 15.4 |
| MLB | 53.5 / – / – / ~14 / ~3.5 | 82.9 / ~68 / ~48 / ~25.5 / ~6 | 93.2 / 83 / 66 / 38.5 / 8 |

1. **The first suspect is wrong: his read of the pitch type is honest.** Binned by his own weight on his read at commit, the share of reads that are right equals the weight within about 5 points, whether he sees the pitch in the zone, at the edge or off the plate (`read_calibration_probe`; e.g. off the plate, weight 0.75 → 0.76 right, 0.86 → 0.87). His believed contact chance on full swings is also honest by what he sees (`BB_CONTACT_CAL`: 0.66 → 0.62, 0.76 → 0.74 in the zone; 0.65 → 0.76, 0.75 → 0.71 off the plate). Sliced by where the pitch really ended, he looks overconfident (two-strike waste breaking balls: he expects contact 0.61, makes 0.16; 37% misread), but that is selection: a breaking ball ends far off the plate mostly when he misjudged it, and he cannot know which pitches those are. On full swings at breaking balls off the plate, the misses come from his aim error in height (RMS 9 cm at the heart, 19 cm chase, 27 cm waste); when his aim is good the bat meets the ball 75-79% of the time, so reach is not the cause.
2. **The cause is the Discipline lean.** With his weighing decision recomputed with no lean (`two_strike_cf_probe`, weighing pitches only), two-strike waste swings fall 40 → 9% and chase 70 → 27%. The lean, logit(P̃) = 0.5·logit(P) + 1.4, makes a pitch he believes 12% likely a strike look 43% likely (two-strike waste band, `two_strike_chase_probe`); at two strikes a called strike is a strikeout, so the lean costs most there. It has no source: it was set 2026-11-11 (b 0.9, chase diagnosis §4) and refitted 2026-12-02 (b 1.4, §8), both when the batter stopped about 16 swings a game and decided late; the sourced decision delay (§29), the sourced check-swing limit (§33) and the sit approach (§34) came later and were not refitted against it.
3. **No single lean fits all counts.** At 1 strike the lean as now matches MLB; at 2 strikes about half of it does (0.75, +0.7). With none, swings are too few at every count off the heart. Full games with none (`sim-cli games --n 300 --seed 0`, `BatterGrades::apply` overridden): runs 2.80 → 2.97, K 20.1 → 24.2%, BB 6.3 → 12.2%, pitches/game 242 → 286.
4. **Reading.** An honest batter who weighs each pitch with the current values swings too little at pitches near the edge at every count, and the lean was the patch that hid that. Its count shape says the missing part is in what he believes a swing or a take is worth by count (the value table, `values::*`: count values, `bip_value`, `FOUL_SHARE`), not in his eyes. MLB's measured values by count and band are in `/mnt/project-files/reviews/contact_value_by_count_mlb.txt` (§34). Next (Q112): take the lean out on a branch and find, with a source, which value makes an honest batter swing less than MLB batters at the edge.

## 36. Q112 A: the lean taken out (2026-12-04, `d3ee642`, branch `claude/project-thread-bf3dxc`, not merged)

Built: `Discipline` at grade 50 is c_D 1, b_D 0 (`DISCIPLINE_C50`, `DISCIPLINE_B50`; grade spreads kept; agent-models §3.5, §10). Standard run, 300 games, seeds 0 [1000], main `3c1736b` → `d3ee642`: runs 2.80 → 2.97 [2.62 → 3.10]; K% 20.1 → 24.2 [20.2 → 24.1]; BB% 6.3 → 12.2 [6.5 → 11.9]; HR/PA 1.97 → 1.76% [2.20 → 1.93%]; pitches/game 242 → 286 [235 → 286]. **Rules warnings, seed 0: one `play_timeout` and 1,947 `runner_between_bases`** (one play; not yet traced). Seed 1000: none.

`run_env_diag 60 0`: Z-Swing 55.2 (MLB 67.8), O-Swing 17.2 (28.5); by strikes Z-Swing 38.5 / 66.2 / 77.3 (MLB 48.4 / 76.8 / 88.7), O-Swing 9.5 / 17.9 / 27.4 (18.2 / 29.9 / 39.3); zone contact 75.6% (about 85). Miss scale 1.4 → 1.0 (`BB_K_MISS`): zone contact 78.2%, Z-Swing 55.1: contact does not hold his swings down (as §31).

[value_parts_probe](../../sim/crates/bb_game/examples/value_parts_probe.rs) 100 games, swing % by count (heart / shadow in / shadow out / chase / waste), sim (MLB §19):

| Count | Sim | MLB |
|---|---|---|
| 0-2 | 93.5 / 82.1 / 58.3 / 30.1 / 11.9 | 88.2 / 81.6 / 62.8 / 35.8 / 9.0 |
| 1-2 | 92.1 / 75.7 / 53.6 / 23.9 / 7.0 | 94.1 / 84.4 / 65.6 / 38.4 / 8.9 |
| 2-2 | 89.0 / 65.9 / 37.6 / 16.9 / 4.4 | 94.6 / 82.9 / 72.1 / 41.5 / 8.2 |
| 3-2 | 80.4 / 44.3 / 23.4 / 9.1 / 1.9 | 93.6 / 83.1 / 64.0 / 38.3 / 2.9 |
| 0-0 | 44.1 / 30.2 / 15.5 / 5.9 / 2.6 | 49.5 / 37.7 / 26.6 / 12.9 / 3.9 |
| 1-1 | 71.0 / 46.7 / 21.7 / 9.3 / 1.6 | 84.2 / 72.3 / 49.3 / 27.2 / 5.5 |

- **The two-strike swings far off the plate now match MLB** at every two-strike count (waste 12 / 7 / 4 / 2% against 9 / 9 / 8 / 3%).
- **At 0-2 he swings like MLB batters in every band. With balls in the count he swings less and less**: at 3-2, 44% in shadow in against 83%. His values of a whiff, a ball and contact at 3-2 are close to MLB's measured ones (whiff −0.33 against −0.31, ball +0.26 against +0.28; contact −0.005 against MLB foul −0.017 / ball in play −0.006 in shadow in). What holds him back is his doubt at the decision: on shadow-in pitches he believes 58% strike and expects contact 66% of the time (real 74%), and with that a take is worth more than a swing when a walk is one ball away.
- **Before two strikes he is about 10 points low in every band.** Part of that is the pre-pitch take shares (owner Q100/Q110), which were fitted with the lean in place (0-0 take share 0.467).
- Source search: Yee & Deshpande 2023 (arXiv 2305.05752) find MLB batters make the run-value-best decision 69% of the time but give no count or edge split; Carleton's signal-detection "response bias" (Baseball Prospectus) is relative to the league, not absolute. No source yet sizes a swing lean in absolute terms.

## 37. Q113 A: take shares refitted; where the edge swings are lost (2026-12-04, `6131d03`, not merged)

**Built:** `APPROACH_SHARE` refitted by the Q100/Q110 method with the honest Discipline ([approach_fit_probe](../../sim/crates/bb_game/examples/approach_fit_probe.rs), 150 games): take 0-0 0.406, 0-1 0.072, 1-0 0.108; sit 1-1 0.566, 2-0 0.443, 2-1 0.804, 3-0 0.216, 3-1 0.885. Standard run, `d3ee642` → `6131d03`, seeds 0 [1000]: runs 2.97 → 3.09 [3.10 → 3.08]; K% 24.2 → 22.6 [24.1 → 22.3]; BB% 12.2 → 10.9 [11.9 → 10.9]; HR/PA 1.76 → 1.95% [1.93 → 1.97%]; pitches/game 286 → 279 [286 → 270]; no rules warnings (the stuck play of `d3ee642` seed 0 is not in these games; not yet traced).

Swing % by count (`value_parts_probe` 100 games; heart / shadow in / shadow out / chase / waste): 0-0 47.9 / 31.2 / 15.8 / 6.4 / 3.2; 1-1 83.2 / 60.1 / 30.4 / 14.6 / 3.4; 3-1 76.8 / 63.3 / 31.6 / 12.9 / 6.7; 2-2 87.9 / 65.0 / 38.3 / 16.5 / 4.8; 3-2 77.4 / 46.6 / 20.4 / 9.2 / 0.0 (MLB §19). Heart now matches MLB at every count before two strikes; the edge bands are low everywhere.

Swing curve (`swing_curve_probe` 60 games): halfway at 0 / 1 / 2 strikes −2.6 / +0.1 / +2.9 cm (MLB +3.2 / +4.3 / +10.2), width 14.5 cm (MLB 18), plateaus 53 / 83 / 88 (MLB 53.5 / 83 / 93), two-strike floor 6.2% (MLB 8.8). **His swing boundary is about 5–7 cm further in than MLB batters' at every count.**

**MLB umpires call the rulebook zone.** Called-strike share of taken pitches against the distance from the ball-widened rulebook zone ([called_strike_by_edge_distance.py](../../analysis/statcast/called_strike_by_edge_distance.py), the six §19 days): 50% at −0.5 cm (beside the plate −0.1, below −1.3); 29% at 0–2 cm out, 8% at 4–6 cm, 1% at 8–10 cm. So MLB batters' halfway points of +3 to +10 cm are on pitches that are mostly called balls: real batters swing at pitches a few cm off the plate more than an honest weighing of the called zone gives. It is not the umpire.

**Trial: he sees the zone a little bigger** ([probe patch](patches/2026-12-04-zone-widen-probe.patch), `BB_ZONE_WIDEN`, decision only): +3 cm: halfway −1.5 / +1.4 / +4.4, two-strike floor 13.2%; +5 cm: −0.1 / +2.6 / +7.5, floor 14.7%, plateaus 60 / 90 / 95. The boundary moves only part of the widening, and far chases with two strikes come back above MLB. Not a clean fix, and no source sizes a perceived zone.

**Reading.** The two-strike chase this thread was opened for is fixed (§35–§36). What is left is a separate gap: real batters swing at pitches just off the plate more than an honest batter does, at every count, and in full counts most. No source found yet says why.

**Correction (independent review of the sit fix, 2026-12-04).** §34's walk drop (9.7 → 6.3%) was not all from two-strike chases: a no-sit trial gave BB 7.8% and runs 2.91, so about half came from the sit approach. The same review notes that the weighing batter still takes about half of good strikes at 2-0 and all at 3-0, likely the same cause as the full-count takes here (he is not sure enough the pitch is a strike when he decides).

Tests on `437dc30`: `cargo test --workspace --no-fail-fast` all pass. One test bound changed: `bb_ffi` `timelines_sample_to_plausible_frames` let a runner's dive back blend one 0.1 s track sample after its end; game 6 play 208 needs one more 1/60 s tick (0.105 s), because the dive ends between ticks.

**Review corrections (2026-12-04, [Opus review](../reviews/2026-12-04-opus-honest-discipline-review.md)).** (1) §35 item 1 is true only when all reads are pooled. Split by what he reads, his "fastball" reads are too sure and his other reads not sure enough (in the zone, weight 0.6-0.7: fastball read right 41%, other read right 71%; same on seeds 1000+). The two errors cancel in the pooled table. The branch did not cause this. It is the next thing to check for the edge swings and the breaking-ball chases (the filter's type model against the world's). (2) The off-plate contact-belief rows of §35 were measured on main; with the honest judgment he no longer makes full swings at pitches he sees more than 8.5 cm off the plate, so they are no longer tested by real swings. (3) §37's "below −1.3 cm" mixed the top and bottom edges (script side label fixed): below −0.2 cm, above −2.3 cm, beside −0.1 cm, all −0.5 cm (unchanged).

## 38. The pitch-type belief made honest (2026-12-05, branch `work/type-read`, base main `f3181d6`)

Review 2026-12-04 honest-discipline P2-1: split by what he reads, his "fastball" reads were too sure. Probe: [type_read_probe](../../sim/crates/bb_game/examples/type_read_probe.rs) (60 games, seed 0; his weight on every type at commit, `PitchRecord::type_post`, and the three parts of each weight: what he expected, the path and timing, the spin). Every pitcher in the standard population throws four types (four-seam, slider, curveball, changeup), so no read is a merged pair: the error is real, not the probe's.

**Before** (main). His weight on a type against the share that are that type:

| His weight | on the four-seam | on a breaking ball | on the changeup |
|---|---|---|---|
| 0.3–0.4 | 0.16 | 0.37 | 0.49 |
| 0.5–0.6 | 0.40 | 0.63 | 0.68 |
| 0.7–0.8 | 0.65 | 0.78 | 0.89 |
| 0.8–0.9 | 0.80 | 0.88 | 0.93 |

He took 40.7% of changeups and 11.8% of sliders for four-seams; changeups read right 52%, curveballs 75%. By part: what he expected before the pitch was honest (0.54 → 0.56); the spin alone a little off; **the path and timing carried the error** (a weight of 0.55 on the four-seam from expectation, path and timing was right 0.36 of the time).

**Three causes**, each a mismatch between what he believed and the world he plays in:

1. **Arrival time too loose.** His prior spread on the flight time was a flat 20 ms. The world's flight time is within 7.4 ms (SD) of what he expects for a fastball on a first pitch, 9.9 ms for a breaking ball, 8.9 ms for a changeup (one pitcher's own pitch-to-pitch spread 4.4–5.9 ms; the rest is the error of his first-look picture of the pitcher's speed). A changeup, 50 ms slower, was to him a plausible slow fastball. Now `PRIOR_SPEED_SIGMA` 0.75 m/s of release speed (0.45 m/s pitch-to-pitch and 0.6 m/s first-look error together), as a share of the type's flight time. Alone: changeups taken for four-seams 40.7 → 24.0%.
2. **Every type expected at the middle of the zone ± 30 cm.** Pitches really cross (cm above the zone's middle, SD): four-seam +7, 22; breaking −20, 23; changeup −25, 21. Where he believed the pitch would come in low, a weight of 0.55 on the four-seam was right 0.18 of the time. Now he is told the pitcher's target map for the type in this count, with the command scatter (`pa::location_beliefs`; public scouting, like the usage shares). With 1: 24.0 → 20.7%; curveballs read right 85%.
3. **The time-to-arrival reading judged with the wrong σ.** The world's error on that reading is a share of the true time to arrival. The filter gave every hypothesis the same σ, a share of the *perceived* time, so the quicker type's misfit was forgiven and the slower type's punished: about 0.05 in log weight per look toward the fastball, about 0.5 by commit. Now each hypothesis uses its own predicted time (`Bank::observe`; `Bank::expected_doubt` already did). With 1 and 2: 20.7 → 12.2%, and the weights come out honest on a first pitch and over all pitches together (not split by the pitch before: see *Left*). The reviewer's exact-likelihood test of the time-to-arrival readings alone: with the old σ the filter's log-weight gap was off by 1.3–2.4 toward the quicker type by commit, with the new one 0.1–0.3.

**After** (seed 0; seeds 1000–1059 the same within 3 points):

| His weight | on the four-seam | on a breaking ball | on the changeup |
|---|---|---|---|
| 0.3–0.4 | 0.43 | 0.33 | 0.31 |
| 0.5–0.6 | 0.54 | 0.53 | 0.53 |
| 0.7–0.8 | 0.79 | 0.79 | 0.68 |
| 0.8–0.9 | 0.89 | 0.85 | 0.85 |

Read right: four-seam 97% (was 98), slider 82% (81), curveball 91% (75), changeup 78% (52). Two-strike pitches alone: the same. The review's one number per group, mean |weight − share right| over bins: four-seam 0.038 → 0.008, breaking 0.008 → 0.003, changeup 0.023 → 0.003.

**Take and sit shares refitted** (`approach_fit_probe 150 0`): take 0-0 0.430, 0-1 0.085, 1-0 0.167; sit 1-1 0.424, 2-0 0.350, 2-1 0.579, 3-0 0.209, 3-1 0.851. The shares at 1-1, 2-0 and 2-1 rest on gaps of 8–22 points between the weighing and the sitting swing rate, so 150 games move them by about ±0.1 (review P3-1: on seeds 2000+ 2-0 is 66.9 and 2-1 80.3; a 450-game fit would give about 1-1 0.35, 2-0 0.29, 2-1 0.65); left for the refit after the anchoring. The sit shares fell (1-1 0.566 → 0.424, 2-1 0.804 → 0.579): the weighing batter now swings at more heart pitches (1-1 80%, 2-0 52%, 3-1 34%, 3-0 0%). Heart swing % as played, seeds 1000–1149 (not fitted): 0-0 48.1, 0-1 80.6, 1-0 62.4, 1-1 84.5, 2-0 70.7, 2-1 81.7, 3-0 19.8, 3-1 84.9 (MLB 49.5 / 81.4 / 63.9 / 84.2 / 65.4 / 84.2 / 18.8 / 81.9).

**Standard run**, 300 games, seeds 0 [1000], main `f3181d6` → branch: runs 3.08 → 3.81 [2.87 → 3.60]; K% 22.6 → 19.7 [22.3 → 20.2]; BB% 11.0 → 12.5 [10.7 → 12.5]; HR/PA 2.01 → 2.23% [1.92 → 2.08%]; ground balls 59.6 → 56.3% of balls in play, line drives 16.0 → 17.5%; pitches/game 277 → 288 [269 → 284]; no rules warnings. He is fooled less, so he squares up more pitches. `run_env_diag 60 0`: contact on swings by type four-seam 78%, slider 64%, changeup 63%, curveball 72% (MLB about 78 / 65 / 69 / 68); Z-Swing 59.8 (MLB 67.8), O-Swing 16.3 (28.5); zone contact 77.7% (about 85); called third strikes 40% of strikeouts (MLB about 24%).

**The edge swings are still low** (`value_parts_probe 100 0`; heart / shadow in / shadow out / chase / waste): 0-0 47.3 / 32.7 / 14.8 / 4.2 / 0.7; 1-1 84.5 / 58.8 / 28.2 / 10.9 / 2.4; 2-2 87.6 / 69.6 / 45.6 / 13.3 / 3.0; 3-2 80.6 / 51.3 / 28.5 / 7.9 / 3.1 (MLB §19). Swing curve (`swing_curve_probe 60 0`): halfway at 0 / 1 / 2 strikes −3.4 / −0.2 / +4.2 cm (was −2.6 / +0.1 / +2.9; MLB +3.2 / +4.3 / +10.2), width 14.0 cm (MLB 18), two-strike floor 3.4% (was 6.2; MLB 8.8). The honest read moved two-strike shadow swings up a little (2-2 shadow out 38 → 46%) and nothing else. So the type read was not what holds the edge swings down; the low strikeouts and high walks are the same gap (he chases 16% where MLB batters chase 28%).

Tests: `cargo test --workspace --no-fail-fast`, 621 pass (three new in `bb_game/tests/type_belief.rs`: the scouted target map is the one the pitcher draws from; the world's pitches against the belief his filter starts from; his weight against how often it is right). With the old time-to-arrival σ put back, the third fails (four-seam weight 0.52, right 0.31).

**Left in his beliefs, found by the same probe:**

- *The pitch before* (corrected after the [review](../reviews/2026-12-05-opus-type-read-review.md), P2-1). The weights are honest on a first pitch (0.55 on the four-seam → 0.56) and when every pitch before is put together (→ 0.54). Split by the pitch before they are not: after a fastball a weight of 0.55 on the four-seam is right 0.78 of the time, after another pitch 0.19 (seed 0; seeds 1000+: 0.80, 0.34; cells of 45–100 pitches). On main it was 0.54 and 0.25. The cause is the speed anchoring alone (`ANCHOR` 0.2: each type's expected speed moves 20% of the way toward the last pitch's): the reviewer's runs with `ANCHOR` 0 give 0.59 and 0.62, with the repeat factor off (`SEQ_REPEAT` 1) 0.77 and 0.34. The anchoring moves the types' expected arrival times toward each other by 5–8 ms, which is now 0.6–0.75 of his prior SD (0.2–0.4 of the old 20 ms). Its type-read side runs against the meant effect: after a fastball a real fastball fits his quicker "changeup" better, so he takes fastballs for changeups. The timing side (a changeup read right is expected early after a fastball) is the meant one. Reworked the same day: §39.
- *Spin.* On expectation and spin alone, a weight of 0.75 on the changeup is right 0.63 of the time: the spin likelihood counts only his seeing error, not the error of his picture of the pitcher's spin (axis 15°, rate 8% at first look).
- *Across the plate.* When his read is right, his plate error over his own doubt is 1.27 across, 1.02 in height, 1.18 in time (honest: 1). Across he is about a quarter too sure (not changed by this work: 1.22 before); in time the anchoring's unknown bias.

## 39. The last pitch's speed moves his clock, not his read (2026-12-05, branch `work/anchor`, base main `c210409`)

§38's first item left, and review 2026-12-05 type-read P2-1. The speed anchoring (`ANCHOR` 0.2) was each type's starting belief about its arrival time inside the filter, so after a fastball his "changeup" expected a quicker pitch, the types came together, and a real fastball fit "changeup" better.

**The change** (agent-models §3.1). Each hypothesis now holds two things. The estimate from his evidence starts at the type's scouted flight time, and the type weights come from it alone. A pull (`Hypothesis::pull`) starts as the anchoring's old shift of the arrival time and is corrected at each look as a wrong starting belief would be (`pull ← (I − K·H)·pull`). What he acts on is the two together: when he commits, where and when he aims, the plate crossing his swing decision weighs, and the speed he carries to the next pitch. His doubt does not know of the pull, as before.

**His read, split by the pitch before** (`type_read_probe 60 0` [`60 1000`], weight 0.5–0.6 on a fastball type, share that were fastballs; cells of 50–100 pitches, so ±0.06):

| | first pitch | after a fastball | after another pitch |
|---|---|---|---|
| main | 0.56 [0.56] | 0.78 [0.80] | 0.19 [0.34] |
| this branch | 0.55 [0.57] | 0.65 [0.60] | 0.61 [0.59] |
| this branch, shares refitted (seed 0) | 0.61 | 0.52 | 0.59 |

Off-speed weight 0.5–0.6: after a fastball 0.40 → 0.45 [0.53 → 0.60], after another pitch 0.68 → 0.51 [0.64 → 0.60]. Read right (seed 0): four-seam 97%, slider 82 → 87%, curveball 91 → 89%, changeup 78 → 79%. What is left of a split is the repeat factor (`SEQ_REPEAT` 0.85, a meant bias) and noise. Steadier, over weights 0.3–0.7 (the [review](../reviews/2026-12-05-opus-anchor-review.md)'s pooling, cells of 225–300 pitches): main 0.51 → 0.51 on a first pitch, 0.53 → 0.75 after a fastball, 0.51 → 0.31 after another pitch; this branch with the refit 0.52 → 0.55, 0.50 → 0.56, 0.51 → 0.53 [0.53 → 0.57, 0.52 → 0.57, 0.52 → 0.55].

**His clock, as before.** Later pitches pooled, repeats included: true flight time minus what he expected for the true type on later pitches (section I): fastball −5.1 ms, breaking +7.4 ms, off-speed +5.0 ms, the same as main to 0.2 ms. `tests/anchoring.rs`: a changeup he swings at finds his plan 10.6 ms early after a fastball and 3.1 ms early after a changeup (main 10.4 and 5.7; about 95 swings).

**Take and sit shares refitted on 450 games** (review P3-1; `approach_fit_probe 150` on seeds 0, 1000 and 2000, pooled by pitches): take 0-0 0.427, 0-1 0.100, 1-0 0.170; sit 1-1 0.083, 2-0 0.260, 2-1 0.638, 3-0 0.202, 3-1 0.808 (were 0.430 / 0.085 / 0.167; 0.424 / 0.350 / 0.579 / 0.209 / 0.851). The 1-1 share fell most: weighing alone he now swings at 83.6% of heart pitches there (MLB 84.2). The reviewer's set 4000: every count within 1.0 point. Heart swing % as played on seeds 3000–3149, not fitted: 0-0 51.6, 0-1 82.1, 1-0 66.4, 1-1 84.3, 2-0 65.8, 2-1 84.9, 3-0 18.2, 3-1 79.4 (MLB 49.5 / 81.4 / 63.9 / 84.2 / 65.4 / 84.2 / 18.8 / 81.9): all within 2.5 points.

**Standard run**, 300 games, seeds 0 [1000], main → rework alone → with the refit: runs 3.81 → 3.84 → 3.71 [3.60 → 3.63 → 3.69]; K% 19.7 → 19.2 → 19.4 [20.2 → 19.5 → 19.6]; BB% 12.5 → 12.5 → 12.7 [12.5 → 12.2 → 12.6]; HR/PA 2.23 → 2.30 → 2.13% [2.08 → 2.09 → 2.16%]; pitches/game 288 → 288 [284 → 284]; no rules warnings. Nothing moved beyond the sets' spread: the read was wrong in opposite directions after a fastball and after a slower pitch, and pooled it was already about right (§38). `run_env_diag 60 0`: Z-Swing 59.8 → 61.0, O-Swing 16.3 → 15.5; contact on swings four-seam 78 → 77%, slider 66 → 69%, changeup 60 → 61%, curveball 71 → 71%.

Tests: one new in `bb_game/tests/type_belief.rs` (with a four-seam's or a curveball's speed before it, his weight on each type is as often right as he believes, within 0.10). With main's anchoring put back it fails: four-seam weight 0.52 right 0.67 after a fastball.

**Still open:** the edge swings (§37–§38: he chases 16%, MLB 28%), the spin likelihood, his doubt across the plate. `ANCHOR` 0.2 is unsourced; leads for its size, not checked here: Gray 2002 (*J. Exp. Psychol. HPP* 28, swing timing in a virtual batting task by the pitches before) and de Lussanet, Smeets & Brenner 2001 (*Exp. Brain Res.* 137, the preceding target's speed in hitting).

## 40. Where he believes the pitch will cross, made honest (2026-12-06, branch `work/break-doubt`, base main `77f47b1`)

§39's "his doubt across the plate". Two errors in the belief his swing decision weighs, found one after the other; the second was the one that mattered. A third came from the [review](../reviews/2026-12-06-codex-crossing-belief-review.md). Figures are 60 games from seed 0 unless said, and of the final version unless said.

**1. His doubt about a pitch's movement was a flat 6 cm** for every type and both directions. Against the world's crossings, when he had the type right (`swing_curve_probe 60`, his squared error across over his own variance; 1 is honest): four-seam 1.91, slider 1.27, curveball 1.85, changeup 1.16 (in height 1.09 / 1.00 / 1.04 / 1.14). The doubt is now computed (`pa::break_doubt`, agent-models §3.8): each error his picture starts with (axis 15°, rate 8%, efficiency 0.08, speed 0.6 m/s) and each of the pitcher's own pitch-to-pitch errors (axis 3°, rate 2%, speed 0.45 m/s) taken one SD to both sides from the same release of the pitch as he pictures it, the squared shifts at the judging plane averaged and summed. From an exact picture of the average pitcher of either hand, across / height: four-seam 11.5 / 7.7 cm, slider 7.1 / 6.5, changeup 6.8 / 11.3, curveball 9.7 / 9.5. Now 0.98 / 1.14 / 1.07 / 1.00 across and 1.01 / 0.98 / 1.08 / 1.05 in height (seeds 5000–5119: 1.01 / 1.13 / 1.04 / 1.00 and 1.01 / 1.00 / 1.07 / 1.04; the reviewer found the same for left- and right-handed pitchers apart).

**Dead ends.** (a) That alone moved nothing he does: swing curve halfway points −3.9 / −0.9 / +2.9 cm at 0 / 1 / 2 strikes (before −2.6 / −0.6 / +3.7), and his strike belief was low on borderline pitches before and after it: of the pitches he gave 30–40%, 40% were strikes before (`77f47b1`) and 43% after; over all pitches he believed 46.3% and 50.6% were strikes. (b) The world's zone and his are the same flat zone at the same plane: not a cause. (c) A first version moved each error to one side only and used one pairing's doubt for the whole game: a 15° turn moves a four-seam 10.7 cm across one way and 12.4 the other, so a left-hander's doubt was not the mirror of a right-hander's.

**2. The pitch ends on the pitcher's target whatever the batter believes about its movement.** Split by direction (`strike_belief_probe 60`, on the computed doubt): his belief in height was honest (inside the top and bottom: believed 66.3%, were 66.9%); across he believed 71.0% and 76.7% were, and the truth was 2.64 cm nearer the middle of the plate than his belief on average (1.23 cm in height). Cause: the filter's crossing is the plate state plus the break state, and the two started independent, so his doubt about the movement widened where he thought pitches of a type end up, beyond the spread of the pitcher's targets and command; early evidence of a wide start was then read as a wide crossing. The pitcher aims with his real movement, so the prior now has variance `location² + picture²` on the plate state, `picture² + pitch²` on the break state and covariance `−picture²` (agent-models §3.8): the crossing's spread is location and the pitch-to-pitch part only.

**3. His line to the plate left the break out (review P2-1).** The world shows him the ball's bow away from the chord to where it crosses, misjudged by a fraction (§25–§26); his filter drew the chord to the plate state without the break, a difference of f·ε·break in what he expected to see. Now the same chord. With 1 and 2 only, strikeouts fell to 17.9% [17.9%]; with this they are back at 19.2% [19.4%] (in 60 games swinging strikeouts 544 → 609, called ones 273 → 271). **Not explained** why the chord moves his swings and misses.

Strike belief (believed → were strikes), `77f47b1` → final: 0–10% 3.0 → 6.9, now 3.5 → 3.6; 10–20% 14.8 → 20.3, now 14.7 → 13.4; 20–30% 25.0 → 32.9, now 25.0 → 25.3; 30–40% 35.1 → 40.1, now 35.0 → 31.4; 40–50% 45.1 → 50.5, now 45.0 → 45.0; 50–60% 55.1 → 58.1, now 55.0 → 51.4; 60–70% 65.2 → 65.3, now 65.0 → 61.7; 70–80% 75.3 → 74.3, now 75.2 → 73.4; 80–90% 85.3 → 82.9, now 85.3 → 84.0; 90–100% 95.3 → 94.0, now 95.0 → 94.3; all 46.3 → 50.6, now 51.3 → 50.6. On seeds 5000–5119 (120 games) every band is within 2.7 points, all one way: he now believes "strike" one to three points too often in the middle bands (review P2-3 found 4.6 too often against right-handers in the 30–40% band on the version before the chord). Truth minus belief across, away from the middle: −2.64 → −0.72 cm.

**What he does with it.** Swing curve (`swing_curve_probe 60`; halfway point / width), `77f47b1` → final [MLB, §23]: 0 strikes −2.6 / 12.2 → −1.5 / 12.6 [+3.2 / 18.2]; 1 strike −0.6 / 14.8 → +1.7 / 12.3 [+4.3 / 15.8]; 2 strikes +3.7 / 11.7 → +5.1 / 15.9 [+10.2 / 18.3] (seeds 5000–5119: −1.7, +0.4, +3.3). `run_env_diag 60 0`: Z-Swing 60.4 → 62.6; O-Swing 16.0 → 18.1 (two strikes 24.1 → 30.8); within 8.5 cm outside 27.5 → 31.4%, 8.5–25.5 cm 10.2 → 11.2%; contact on swings 73.4 → 73.0%; exit speed 88.4 → 88.2 mph. **Called third strikes 346 → 271** of 902 → 880 strikeouts (38.4 → 30.8% of them): he no longer reads borderline strikes as balls. The reviewer's own 120 games showed the same on the version before the chord (662 → 519).

**Take and sit shares refitted** (`approach_fit_probe 150` on seeds 0, 1000 and 2000, pooled by pitches, on the first version): take 0-0 0.441, 0-1 0.110, 1-0 0.213, 1-1 0.025; sit 2-0 0.240, 2-1 0.451, 3-0 0.195, 3-1 0.787 (were take 0.427 / 0.100 / 0.170, sit 1-1 0.083 / 0.260 / 0.638 / 0.202 / 0.808). Not refitted on the final version: heart swing % as played there, seeds 3000–3149, not fitted: 0-0 50.9, 0-1 83.0, 1-0 64.5, 1-1 85.0, 2-0 67.8, 2-1 85.8, 3-0 17.6, 3-1 80.6 (MLB 49.5 / 81.4 / 63.9 / 84.2 / 65.4 / 84.2 / 18.8 / 81.9): all within 2.4 points.

**Standard run**, 300 games, seeds 0 [1000], `77f47b1` → final: runs 3.77 → 3.73 [3.81 → 3.70]; PA/team-game 39.1 → 38.7 [38.9 → 38.3]; pitches/game 292 → 286 [289 → 283]; K% 19.5 → 19.2 [19.5 → 19.4]; BB% 12.6 → 11.9 [12.6 → 11.9]; HR/PA 1.98 → 2.23% [2.04 → 2.22%]; reached on BIP 33.1 → 32.8% [33.1 → 32.5%]; GB hit .275 → .273 [.276 → .265]; LD .648 → .658 [.648 → .645]; FB .088 → .084 [.083 → .093]; foul outs/game 2.02 → 1.86 [1.87 → 1.93]; no rules warnings. Walks fall 0.7 and at-bats are 6 pitches a game shorter: fewer takes of a strike on the edge. Home runs rise 0.2 points on both seed sets; the reviewer's 120 held-out games on the version before the chord went the other way (2.17 → 1.96%, interval −0.60 to +0.17), with contact quality unchanged. **Not explained;** more balls in play is about a sixth of it.

Tests: `bb_game/tests/strike_belief.rs`, 16 games on seeds 4000–4015: his strike belief within 6 points of the calls in each of three bands, the truth within 1.5 cm of his belief across, and his squared error across within 0.7–1.4 of his own variance for each type read right (the reviewer deleted the covariance alone: the first band fails by 7.9 points). `bb_agents` `observation_jacobian_matches_finite_differences`: at arrival he expects the ball at the crossing whatever his misjudgment of the bow.

**A stuck runner the re-measure turned up** (not this change's doing: the running code is the same). Seed 1000003052 play 31: a runner's step into second ended 0.85 µm short of the bag; the code took "within a micrometre" as arrived and stopped him with no touch reported, the rules had him between bases and the play ran to its 40 s timeout. Now a running step that ends within a micrometre short of his base is on it, and reports the touch on that step at his running speed (`live.rs` `move_runners`; test `a_step_ending_a_hair_short_of_the_bag_still_touches_it`, which fails without it).

**Still open.** With an honest belief he still swings halfway about 4.5 cm nearer the plate than MLB at every count and chases 18% (MLB 28); K 3 low and BB 3.5 high. What is left is not in what he believes about the crossing. Not looked at: what a called strike and a swing at an edge pitch are worth to him in the weighing (agent-models §3.4; §31), and how much less than this an MLB hitter knows at his commit (his doubt is honest here; its size is the perception knob's). Also open: why the chord moves his swings and misses; the one to three points he now over-believes "strike"; the across–height link of a type's movement errors (review: ±0.78 for a four-seam; his doubt takes the two as independent); the spin likelihood (§38).

## 41. Edge swings on main `ca56564`: not in what he sees (2026-12-10, thread "Fix batter swings at zone edges")

Re-measure on main `ca56564` (all desktop batting work through §40 is in it). `value_parts_probe 100 0`, `swing_curve_probe 60 0`, `run_env_diag 60 0`.

**Where he stands.** Heart swings match MLB at every count (§19), and at 0-2 every band matches. Off the heart he swings too little everywhere else, most with balls in the count: shadow out / chase, sim (MLB): 0-0 18.8 / 4.6 (26.6 / 12.9); 1-0 16.3 / 2.4 (35.0 / 18.8); 1-1 27.1 / 8.3 (49.3 / 27.2); 2-2 42.4 / 17.8 (72.1 / 41.5); 3-2 32.3 / 9.0 (64.0 / 38.3). Swing curve halfway at 0 / 1 / 2 strikes −2.1 / +1.1 / +4.3 cm (MLB +3.2 / +4.3 / +10.2), width 10.7 / 12.4 / 18.3 cm (MLB 18.2 / 15.8 / 18.3). By type halfway FF +2.7, SL +1.8, CU +3.2, CH +2.5 (MLB +5.5 / +9.9 / +9.2 / +9.6). Z-Swing 62.3 (MLB 67.8), O-Swing 18.3 (28.5), K 19.8, BB 11.9, runs 3.18 (60 games). His strike belief is honest by its own bins (0.35 → 0.34, 0.55 → 0.51).

**Counterfactuals on what he sees** (probe-only [patch](patches/2026-12-10-edge-swing-probe.patch), 40 games seed 0; halfway at 0 / 1 / 2 strikes, plateau at 0 strikes):

| Trial | Halfway (cm) | Width 0 str | Plateau 0 str |
|---|---|---|---|
| As now | −2.5 / +1.6 / +5.0 | 10.9 | 56 |
| Angle noise ×2 | −1.1 / +2.7 / +4.2 | 14.8 | 48 |
| Persistent share of angle noise 0.1 → 0.5 | −1.4 / +0.8 / +3.8 | 13.2 | 51 |
| Decision delay 0.15 → 0.25 s | +1.9 / +0.9 / −3.0 | 16.4 | 19 |
| Spin cue noise ×2 / ×4 (type read) | −0.3 / +1.0 / +2.8; −0.2 / +1.7 / +5.6 | 13.7; 10.5 | 55; 52 |

More blur widens the curve but does not move its middle out: an honest batter who sees less only swings less (his believed contact falls). A worse spin read hardly changes his type read at commit (the path tells the types apart) and does not add chases.

**MLB batters lose runs on these swings** (MLB values, `/mnt/project-files/reviews/contact_value_by_count_mlb.txt`, swing − take by band): shadow out 0-0 −0.056, 1-1 −0.077, 2-2 −0.122, 3-2 −0.318; chase −0.07 to −0.44. Selection would make swings look better, not worse. So a batter who weighs each pitch for runs with the right values takes these pitches; the sim's values agree with MLB's (2-2: strikeout −0.245 vs MLB whiff −0.227; contact he even rates a little high). Yee & Deshpande 2023 (arXiv 2305.05752): MLB batters make the run-best choice about 70% of the time.

**Value trials** (probe patch, 40 games; swing % shadow out / chase): a swing bonus of 0.02 runs: 0-0 24.9 / 8.0, 1-1 41.0 / 11.3, 3-2 38.0 / 5.5; 0.04: 0-0 32.9 / 14.0, 1-1 48.9 / 18.7, 3-2 43.1 / 7.5 (heart and 0-2 go above MLB); a ball's gain counted at half: 0-0 21.9 / 5.6, 1-1 38.1 / 10.2, 3-2 40.0 / 13.9. Each brings shadow swings toward MLB; none brings the chase band (8.5–25.5 cm off) near MLB at 3-2 or 2-2.

**Reading.** What is left is not in his eyes but in what an edge swing is worth to him: real batters swing at borderline pitches more than their run value pays. That reopens owner Q112 (honest batter, no lean) and is put to the owner as Q124.
