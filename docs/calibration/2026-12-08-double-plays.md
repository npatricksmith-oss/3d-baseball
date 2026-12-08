# Too many double plays: where the excess comes from (2026-12-08)

Measurement only. No game change. Main `19cb21b`. Branch `claude/project-thread-pk3clp`.

## 1. Result

- The sim turns 11.6–12.1% of double-play opportunities into ground-ball double plays (runner on first, fewer than two out). MLB 2024: 9.8% (Baseball-Reference situational batting, league row: 3,227 GIDP in 33,097 opportunities).
- **About four fifths of the excess is more ground balls, not better fielding.** A double-play chance (fair ground ball, runner on first, fewer than two out) comes from 34% of opportunities in the sim against 29.5% in MLB (9,757 Statcast 2024 chances over B-Ref's 33,097). Once the chance is there, the sim converts 34–35% against MLB's 33.1%. The sim's ground-ball share of balls in play is 54% (`sim-cli games`, 100 games, seed 0) against MLB's 42.7% (Savant league page, 2024, "GB %"). That is batting (launch angle), which this thread may not change.
- **The MLB figures by fielder in the ledger were wrong for the pitcher.** Statcast 2024 (non-bunt ground balls, runner on first, fewer than two out, first fielder from `hit_location`): pitcher 26.4%, first baseman 22.8%, second baseman 43.9%, third baseman 39.7%, shortstop 53.8%. The older 19.6% / 21.5% / 44.7% / 37.8% / 54.1% (FanGraphs 2025, read through the pivot note) put the pitcher 7 points too low.
- Sim by fielder (600 games, seeds 0–299 and 1000–1299): pitcher 50%, first baseman 30–34%, second baseman 45–47%, third baseman 34–36%, shortstop 50–54%. Only the pitcher is far off (about +24 points). The first baseman is about +10. The third baseman and shortstop are a little low. Net, these cancel to the near-MLB conversion above.
- **The runner's read at contact (0.25 s) is not the cause.** It acts on every fielder's double play the same way, and the shortstop, second and third basemen are at or under MLB. A quicker runner would push them further under.

## 2. The pitcher

- He fields 11% of chances against MLB's 6.3%: more balls up the middle (batting; pitcher-ground-balls note §7).
- At the same exit speed he still converts far more. DP / force only / batter only, %:

| Exit speed | MLB 2024 | Sim |
|---|---|---|
| under 70 mph | 19 / 17 / 42 | 42 / 22 / 16 |
| 70–85 | 32 / 18 / 33 | 50 / 24 / 8 |
| 85–95 | 46 / 12 / 20 | 55 / 28 / 3 |
| 95+ | 39 / 13 / 15 | 78 / 17 / 0 |

- On slow balls MLB pitchers throw to first more than they turn two. These are steep chops in both (MLB median launch −57°, sim −62°). MLB records them fielded about 10 m from the plate; the sim's pitcher takes them on the mound (17.6 m) at a median 1.37 s after contact. MLB's `hc_x/hc_y` put every pitcher-fielded ball about 4 m nearer the plate than the sim (hard balls 14 m against 18 m), so part of that is the coordinate, not the play.
- MLB pitchers' outcome mix holds at every distance (10–20 m: about a third turned two, a third to first), and 33 of 617 were deflections, so deflections do not explain it.
- Not yet known: the time from contact to the pitcher's catch on a high chop in MLB. That is what decides whether the force at second is there. It needs video.

## 3. Smaller items

- Runner going on the pitch: MLB conversion falls on 3-2 (35% DP, 29% batter only against 46% / 16% on 0-0). The sim has no runner going on the pitch with fewer than two out. Small, all fielders.
- The pitcher's catch-to-release to second in the sim is 0.59 s (median feed, including the turn), less than Kita et al. 2014's quickest infielder exchange (0.64 s). Pitchers' exchange is unmeasured (agent-models §5.5).

## 4. Tools

- `examples/dp_probe.rs`, `DP_ROWS=1`: one ROW/TIM/POS line per chance (fielder, exit speed, launch, spray, outs, times, where secured).
- `analysis/statcast/dp_by_fielder.py`, `dp_outcomes.py`, `sim_dp_outcomes.py`. Data: Savant weekly ground-ball CSVs for 2024, as in `pitcher_gb_by_speed.py`.

## 5. The chops on video, and where they come down (owner chose "time MLB chops on video", 2026-12-08)

*Corrected by §7: the distances from `hc` below are wrong for pitcher plays, and the spin is not shown to be too high.*

- **Clips.** `analysis/video/find_chop_clips.py`: 2024 non-bunt ground balls first fielded by the pitcher, under 80 mph and steeper than −25°, matched to MLB highlight clips: 154 clips, 24 with a runner on first and 0–1 out. Contact from the bat's sound (`onset.py`), checked against the pitcher's follow-through and the batter's swing in the frames (`multi.py`).
- **Catch times (three clips with the pitcher in view at the catch):** 0.9 s (79 mph, −58°), about 0.9 s (77 mph, −48°, bare hand), about 1.35 s (49 mph, −65°). The sim's pitcher takes these chops at a median 1.30 s. So the catch is not earlier in the sim. What differs is where and how: in every clip the MLB pitcher comes in hard toward the plate and takes the ball on the grass in front of the mound, moving away from second. Two of the three went to first.
- **Where steep chops are fielded (outs by infielders, all 2024, median distance from the plate):**

| Exit speed, launch | MLB 2024 (`hc`) | Sim |
|---|---|---|
| under 65 mph, steeper than −55° | 8.2 m (pitcher 68%, catcher 22%) | 19.6 m (pitcher 67%) |
| 65–80 mph, steeper than −55° | 12.9 m | 19.8 m |
| under 65 mph, −55° to −35° | 20.1 m | 27.2 m |
| shallower than −35° (all speeds) | 30–37 m | 30–39 m |

  Only the steep chops differ. MLB's `hc` puts pitcher-fielded balls a few metres short (§2), but not 11 m, and MLB catchers field a fifth of these balls: they die near the plate.
- **Why the sim's chops carry: their topspin.** The sim's contact gives these balls 7,000–11,000 rpm of topspin (`dp_probe`, `DP_BOUNCE=1`). On the bounce off the dirt in front of the plate, that spin drives the ball forward, and its first hop comes down at 15–20 m, on the mound. With the same ground physics and little spin, the hop comes down at 9–12 m (`examples/chop_bounce.rs`: 60 mph, −60°, down to glove height at 9.5 m with no spin, 13.0 m with 4,500 rpm). So the pitcher stands on the mound and the ball comes to him, while in MLB he must charge in and take it moving toward the plate.
- **Source needed.** No measurement of the spin of a steeply topped ball was found in this search (spin by launch angle from TrackMan/Hawk-Eye is not public below 0°; Nathan's lab work on spin and undercut was not reached). The dirt's bounce at steep angles is also unsourced (Pennbounce stops at 35°, physics-spec §9.2).
- **Owner:** the spin of a batted ball comes from the bat-ball collision, which is batting code. Not changed here.

## 6. Source search for the spin of a topped ball (owner chose "find a source for chop spin", 2026-12-08)

- **No measurement found.** Lab work on batted spin covers launch angles 0–30° only: Kensrud, Nathan & Smith 2017 (*Am. J. Phys.*, [arXiv 1610.03464](https://arxiv.org/abs/1610.03464)), spin linear in launch angle, 0–3,500 rpm; the sim's collision is built on this paper (e_t, μ 0.5, physics-spec §8). The same paper says that with μ 0.5 the ball grips the bat up to an impact angle of about 60° and gross slip starts beyond it. A topped chop at −60° is past that angle, so its spin is the paper's model extrapolated outside its data. The paper's Fig. 10 also notes that a square hit (D = 0) already leaves with topspin, from the pitch's backspin.
- Public tracking data does not help: TrackMan's public batted-ball spin has no axis, so topspin and backspin cannot be told apart ([FanGraphs](https://blogs.fangraphs.com/the-lurking-influence-of-batted-ball-spin/)); Statcast publishes no batted-ball spin. Rapsodo and Driveline material gives only coaching rules (balls under the attack angle carry topspin), no numbers below 0°.
- **So the sim's 7,000–11,000 rpm is not contradicted by any measurement, and not confirmed.** The one check is where MLB fields these balls (§5): it says the sum of spin and the bounce off the dirt carries the ball about twice too far. The dirt bounce at steep angles is unsourced too: Pennbounce measured only 15–35°, and its pace already falls fast with angle (0.539 at 25°, 0.443 at 35°; Brosnan et al. 2007, Table 3); a steep ball digs into the loose top layer.
- **What would settle it:** the chop's first hop on video (where and when the ball comes down after the bounce near the plate). In the center-field view the ball and the pitcher are both in frame on some clips (§5).

## 7. The chop's hop on video (owner chose "measure the chop's hop on video", 2026-12-08). **This corrects §5.**

- **Method.** Six clips with the pitcher in view from the center-field camera at the moment he meets the ball (§5's clips). Contact from the pitcher's release frame plus about 0.4 s (the bat's sound can lead the picture by up to 0.15 s). Distance from the plate from the field's own marks in the frame: the 26-ft dirt circle around the plate (7.9 m) and the front edge of the mound's dirt (50 ft, 15.2 m; OBR Appendix).
- **Where MLB pitchers meet these chops:** all six at 14–15 m from the plate, just in front of the mound, 0.8–1.2 s after contact. On the two slowest, steepest balls (55 mph −67°, 60 mph −63°) the ball is still high: he takes it with his glove above his head (about 2–2.5 m). On the two hardest (79 mph −58°, 78 mph −48°) it is at his feet.
- **The same balls in the sim's ball physics** (`examples/chop_pass.rs`, the clip's exit speed and launch, topspin 0–9,000 rpm): to be at 14–15 m in 0.8–1.2 s, these balls need thousands of rpm of topspin; with little spin they never get there (55 mph −67°: with 3,000 rpm the ball reaches 13 m only after 1.65 s, on the ground). The two high balls are higher in MLB than even 9,000 rpm gives here. So **the sim's spin on chops is not shown to be too high, and §5's "carry twice too far" was wrong.** The cause of that error: Statcast's `hc_x/hc_y` put pitcher-fielded balls about 4–6 m nearer the plate than the video shows; it is a drawing coordinate, not a measured spot.
- **Where the pitcher stands.** The sim's pitcher is at 60 ft (18.3 m) at contact; MLB pitchers release the ball at 54.0 ft on average (Statcast 2024 `release_pos_y`, 52,993 pitches; extension 6.5 ft) and finish their stride there. A trial with the pitcher at 54 ft (not kept): his conversion 50.3% (was 50%), double plays per opportunity 11.6–11.7%. No change.
- **What is left.** The MLB pitcher meets these balls moving in toward the plate and goes to first more often; the sim's pitcher meets them at the mound at about the same time and turns two. Still not traced: his catch-to-release to second and his choice of base. Five of the clips are pitcher-started double plays (`find_chop_clips.py` rows 7, 8, 37, 48, 74) and can be timed for that.

## 8. The pitcher's throw to second on video (owner chose "time the pitcher's throw on video", 2026-12-08)

- **Clips.** `analysis/video/find_p2_clips.py`: 2024 ground balls first fielded by the pitcher and thrown to second, runner on first, 0–1 out, matched to MLB highlight clips: 30 clips. Two had the pitcher in view from catch to release (most cut away or replay).
- **Times.** Clip d09 (hard comebacker): catch to release about 0.75–0.8 s, release about 1.15 s after contact. Clip d16: release about 1.4 s after contact. The sim's pitcher feeds to second release at about 1.8–1.9 s after contact (`dp_probe`, TIM lines). **So the sim's pitcher is not quicker than MLB; his throw is not the cause.** Two clips only: weak.
- **First touch, not first secure.** Statcast `hit_location` names the first fielder to touch the ball. The probe counted the fielder who secured it. With the probe changed to count the first touch (FT line, 600 games, seeds 0 and 1000): pitcher first-touch share 10.9%, and **no play** where the pitcher touched first and another fielder secured the ball. The sim's pitcher does not knock down or deflect balls.

| Exit speed | MLB 2024 pitcher: DP / no out | Sim pitcher: DP / no out |
|---|---|---|
| under 70 mph | 18.9% / 18.0% | 44.5% / 9.8% |
| 70–85 mph | 32.0% / 15.6% | 50.0% / 12.0% |
| 85–95 mph | 45.9% / 23.0% | 55.2% / 10.4% |
| 95+ mph | 39.2% / 32.9% | 76.3% / 5.3% |

- **Reading.** On hard balls at the pitcher, a third end with no out in MLB: he knocks the ball down, it deflects off him, or it goes past his glove. In the sim nearly every hard ball at him is caught clean and turned. On slow balls the MLB "no out" share is also about twice the sim's, and the MLB pitcher goes to first more often (§4, §7).
- **Next lead.** The pitcher's glove on balls hit at him (clean catch, knockdown, deflection), with a source for how often a pitcher, just off his follow-through, catches a hard comebacker clean. Not built.

## 9. The pitcher's glove on balls hit at him (owner chose "study pitcher's glove on comebackers", 2026-12-08)

- **MLB 2024** (Savant weekly ground-ball CSVs, non-bunt, first touch by the pitcher, all base states; `des` text "deflected by pitcher"): out 85.7 / 86.4 / 84.6 / 77.7%, single after a deflection to another fielder 1.8 / 4.6 / 9.7 / 14.6%, other single 7.7 / 4.9 / 4.0 / 4.9%, error 4.8 / 4.1 / 1.7 / 2.8% for under 70 / 70–85 / 85–95 / 95+ mph. With a runner on first and 0–1 out, deflected singles are 13% (85–95) and 20% (95+).
- **Sim** (`examples/p_touch_probe.rs`, 600 games, seeds 0–299 and 1000–1299): of the balls the pitcher touches first, he secures 95 / 97.5 / 99 / 100% clean and **none** goes on to another fielder. Untouched balls that pass within 0.3 m of his body: 0–10 per band (no body collision in the sim; worth at most ~5% at 95+).
- **Share of ground balls the pitcher touches first:**

| Exit speed | MLB 2024 | Sim |
|---|---|---|
| under 70 mph | 24.3% | 27.3% |
| 70–85 | 5.8% | 12.0% |
| 85–95 | 2.9% | 8.2% |
| 95+ | 2.7% | 3.4% |

  So at 70–95 mph the sim's pitcher gets two to three times as many balls. Earlier work found the sim sends about twice as many grounders up the middle as MLB (pitcher-ground-balls note §7): batting, not fielding.
- **Source for a hurried hand.** Mazyn, Montagne, Savelsbergh & Lenoir 2006 (*Motor Control* 10:143, read in full; the source of the sim's 2.3 m/s glove limit): screened catchers caught 19.9, 18.4, 17.3, 15.3, 13.3, 11.4 of 20 balls as the hand's movement time fell from 618 to 335 ms. The sim takes the speed limit from the fastest row but gives no loss of accuracy near it.
- **Trial (not kept; `docs/calibration/patches/2026-12-08-pitcher-hurried-glove.patch`):** the pitcher's glove error multiplied by the Mazyn rate for the glove speed his catch needs (1.0 at ≤1.26 m/s to 2.5 at 2.33 m/s). Bobbles 0–5% → 6–11% by band, but most stay at his feet and he still gets the out. With ground-ball rim touches also as a collision (`glove_deflection`, as for balls in the air): about 1% go on to another fielder. Double plays per opportunity 11.6 / 12.1% → 11.5 / 12.0% (seeds 0 / 1000); pitcher's DP rate 49.8 → 47.4%.
- **Reading.** The pitcher's glove is a small part of the excess. What is left: (1) more balls reach the pitcher at 70–95 mph (ball direction, batting); (2) higher conversion at every speed (sim pitcher-secured 42 / 50 / 55 / 78% against MLB 19 / 32 / 46 / 39%), largest on slow balls, where MLB pitchers go to first more often (§4, §7).

## 10. The pitcher's choice of base (owner chose "study pitcher's base choice", 2026-12-08)

- **MLB 2024** (Savant weekly ground-ball CSVs; first touch by the pitcher, runner on first, 0–1 out, any other runners; first throw read from `des`; script `/tmp/scr/pchoice.py`, logic as in `dp_outcomes.py`): first throw to second 27 / 38 / 46 / 51 / 46%, to first 42 / 32 / 27 / 20 / 10%, no throw for an out (hit, deflection, error) 17 / 20 / 16 / 21 / 32% for under 60 / 60–70 / 70–85 / 85–95 / 95+ mph. His throws to second get the lead runner nearly always (force or double play on 96–100%; the double play on 51 / 58 / 66 / 84 / 75% of them).
- **Sim** (`dp_probe` rows, 600 games; same plays, pitcher secures first): throw to second 50 / 63 / 62 / 67 / 78%, to first 17 / 10 / 6 / 3 / 2%. His throws to second get the lead runner 94–100% and turn two on 48 / 65 / 55 / 57 / 78%: **the same as MLB, try for try.** So the pitcher's extra double plays come from how often he tries, not from how the try goes.
- **His time in hand at second** (`examples/p_choice_probe.rs`, runner on first only, the holder's own estimate at the moment he commits): median 0.55 s on balls under 60 mph (46% of them under 0.5 s), 0.7–0.8 s at higher speeds. He commits about 1.9 s after contact (catch 0.7–1.3 s, catch to release 0.67 s median; the two MLB clips of §8: release 1.15–1.4 s on hard balls, so not slower in MLB).
- **Why he picks second.** The holder's rule (agent-models §5.6): chance of an out p = Φ(margin / 0.12 s), value p² × weight (second 1.0, first 0.9, plus the double play's chance). With 0.12 s, a 0.25 s margin is already 98% sure, so the lead out wins on nearly every ball. The 0.12 s spread and the weights are [E], unsourced. Infielders as a whole match MLB with 0–1 out (force at second 66.7 vs 66.1%, runner-race note), so the gap is the pitcher's own: MLB pitchers take the batter at first on many balls where the sim's rule sees a sure lead out.
- **No source found** for why pitchers are more careful (coaching search found only highlights). Same pattern as the two-out force (branch `claude/project-thread-2mtnkd`, not merged): MLB throws to second only with about 0.5 s in hand. Applied to the pitcher here, a 0.5 s rule would send 46% of slow balls (under 60 mph) to first (MLB 42%) but only 6–18% at 60–95 mph (MLB 20–32%).
- Unknown: how often the MLB runner was going on the pitch (Statcast does not say); that shortens his time to second and favors first.

## 11. MLB pitchers' choice of first on video (owner chose "time MLB pitcher choices on video", 2026-12-08)

- **Runner on first only** (no other runners), MLB 2024, share of the pitcher's throws that went to second: 38 / 59 / 63 / 72 / 81% (under 60 / 60–70 / 70–85 / 85–95 / 95+ mph); sim 82 / 89 / 93 / 96 / 100% (`p_choice_probe`). §10's MLB table mixed in runners on third, where the pitcher often goes to first to hold that runner.
- **Clips** (`analysis/video/find_p1_clips.py`): of 197 plays in 2024 where the pitcher took a grounder with a runner on first and 0–1 out and threw to first, 19 have a highlight clip. 15 of them have a runner on third (they are clipped for the run that scored). The 4 with a runner on first only are all unusual: two deflections (the out was made after the ball came off the pitcher), one diving barehand play where he fell, one replay review. Routine plays where the pitcher went to first are not clipped. **So the runner's place at the pitcher's release cannot be timed from highlight clips.** The broadcast camera also stays on the pitcher; the runner from first is out of frame until the wide replay.
- One thing the clips do show: some of MLB's throws to first come after the pitcher lost time (a knockdown, a fall), which the sim's pitcher almost never does (§9).
- **Size of the effect.** The pitcher fields 11.6% of double-play chances and turns two on 50% (MLB 26%). If his choice matched MLB with the same conversion per try, double plays per opportunity would fall by about 1 point (11.6 → about 10.7%; MLB 9.8%).

## 12. Built: the pitcher's caution at second (owner chose "build a fitted rule for the pitcher", 2026-12-08)

- **Rule** (`live.rs`, `P_FORCE_SECOND_SURE_S` = 0.7 s [E, fitted]; agent-models §5.6): with fewer than two out, the pitcher throws for the force at second only with at least 0.7 s in hand there by his own estimate, while another play is on; otherwise the value rule as before (in practice he takes the batter at first). Throws only; carries and other fielders unchanged. Test `the_pitcher_takes_the_force_at_second_only_with_time_in_hand` (the same play by a second baseman still goes to second).
- **Fit.** One value for all five exit-speed bands together, from the margins at his commit (`p_choice_probe`, §10): 0.65–0.7 s fits; 0.7 s chosen. The shape across the bands is not fitted.
- **Result, runner on first only** (`p_choice_probe`, 600 games): share of his throws to second 39 / 62 / 52 / 62 / 81% (MLB 38 / 59 / 63 / 72 / 81%; was 82 / 89 / 93 / 96 / 100%). Samples are 27–76 plays a band.
- **Double plays** (`dp_probe`, 300 games each, both on main `7919f24` + this branch): the pitcher's double plays per chance 50.5 → 44.8% [49.8 → 45.9%]; all double plays per opportunity 11.7 → 12.0% [12.1 → 11.7%], mean 11.9 → 11.85%: within the run-to-run spread (MLB 9.8%). The effect is about 0.2 points, smaller than §11's estimate of 1 point, which assumed MLB's conversion per chance (26%); the sim's pitcher still has few chances end with no out (§9) and gets more chances (§9, batting).
- **Standard run** (300 games): runs 3.46 → 3.44 [3.52 → 3.50]; GB hit .250 → .249 [.253]; GB fielder's choice .056 → .052 [.062 → .057]; K%, BB%, PA unchanged.

## 13. Review fixes (Opus review 2026-12-08, [file](../reviews/2026-12-08-opus-pitcher-second-caution-review.md))

- **P2-1:** the rule now acts only with no runner on second (the base state it was fitted on: first only, and first and third, where it moved the choice toward MLB: first 3 → 25%, MLB 30%). With first and second it had taken throws from second (29 → 19%, MLB 52%) toward third; that base state keeps the value rule. Its old gap (third 63–65%, MLB 4%) is in TASKS "Open".
- **Reviewer's larger sample** (1,800 games, runner on first only): throws to second 43 / 66 / 56 / 60 / 73% (MLB 38 / 59 / 63 / 72 / 81%; ±2–6 points sim, ±4–7 MLB). §12's 81% at 95+ came from 27 plays. The rule is a little bold on slow balls and a little careful on hard ones; 0.65 and 0.7 s fit equally, 0.6 and 0.75 s clearly worse.
- **P2-2:** the double-play rate does not change (11.9% per opportunity before and after, MLB 9.8%). The rule corrects how often the pitcher tries for the lead runner, not the double-play excess. After the fix (300 games, `9880bbd`+): DP per opportunity 11.7% [12.0%]; pitcher's DP per chance 44.8% [46.2%]; runs 3.44 [3.50], the same as §12.
- P3-1 (a test comment on the wrong test) and P3-4 (tests for no other play and a runner on second) fixed. P3-2 (no whole-game frozen pitcher feed to second; re-pin seed 12-105 with more time or find a new seed) and P3-3 (`other_play` could prefer a doubtful play over the force; not seen in 1,800 games) deferred.

## 14. The throw to third with runners on first and second (coordinator, from the owner's standing rule, 2026-12-08)

- **MLB 2024** (Statcast, runners on first and second only, 0–1 out, first throw from `des`; script `/tmp/scr/r12.py`): first throw to third by the pitcher 3% (of 136 plays), by the shortstop 3% (479), by the second baseman 1% (394); no double play came from any of them. To second: pitcher 36% (DP on 57% of those), shortstop 58% (65%), third baseman 54% (65%). Even the third baseman, near his bag, throws to second more often than he steps on third.
- **Sim** (`p_choice_probe` with `P_ALL=1`, 600 games, main `dbe1446`): first throw to third by the pitcher 68%, by the shortstop 29%; the third baseman steps on third 44%.
- **Why the sim goes to third.** With both lead outs sure, the value rule (p² × weight + the double play's chance) gives third 1.1 against second's 1.0 (agent-models §5.6, [E], unsourced), and the double play through third is estimated as likely as through second. The estimates are not far off what then happens in the sim: on the pitcher's throws to third the ball reaches first at a median 4.05 s against the batter's 4.37 s, and he turns two on 50% (through second 53%). The third baseman takes the throw at the bag and throws on in 0.53 s median (the receiver's quick exchange, 0.7 × 0.65 s); pivot men at second take 0.70 (2B) and 0.85 s (SS). At the pitcher's choice the third baseman is 1–4 m from the bag (he starts 10–12 m off it).
- **Not found:** why MLB fielders all but never go to third. Candidates: MLB third basemen are not at the bag in time on balls hit up the middle (measurable on the center-field camera, which shows the third baseman at the pitcher's catch), the quick turn at third is not real (no measurement), or the habit of the double play at second (coaching). The lead-runner weights are [E], unsourced.
- `examples/p_choice_probe.rs` now prints every base state, the margins at first, second and third, out chances and values, and with `P_ALL=1` every first fielder; a `CONT` line compares each chosen throw's estimate of the second out with what happened.

## 15. The third baseman on video (owner chose "time the third baseman on video", 2026-12-08)

- **Clips** (`analysis/video/find_r12_clips.py`): 2024 ground balls to the pitcher, second baseman or shortstop with runners on first and second only, 0–1 out: 1,009 plays, 153 with a highlight clip, 16 of them to the pitcher.
- **The third baseman is seldom in frame.** The center-field camera is tight on pitcher and batter until contact; the cut that follows looks from behind home toward second and first, with third at or past the left edge. Of the 16 pitcher clips, one (`f109`, a 1-6-3 double play, Iglesias, ATL, 69.6 mph) has a high replay from behind home with the whole infield. In it the third baseman stands a few metres off his bag, on the dirt, before the pitch, and **stays at his spot** while the runner from second runs past him to third; he does not go to the bag. Four other clips (crops of the left side) do not show him.
- **What this gives:** one play, in which the throw went to second, so his staying put may only be because the pitcher had already turned to second. It does not show whether MLB third basemen could be at the bag in time. Not a measurement.
- In the sim the third baseman starts 10–12 m from the bag and is 1–4 m from it when the pitcher chooses (§14).
