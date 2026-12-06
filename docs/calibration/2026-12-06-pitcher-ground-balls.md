# Pitchers on ground balls: how many the pitcher can get to (2026-12-06)

Branch `claude/project-thread-sqr1ae`. Built and probed on `a899566` (main `f040cae` merged with the glove-muffs branch before it reached main); brought up to main `b3995a6` (glove muffs merged, with a throw fix) at `120d755`, where the standard run gives the same numbers within 0.01. Task (owner, Q-card 2026-12-06 "Fix pitcher's range"): the [glove-muffs note](2026-12-05-glove-muffs.md) §6 left open that pitchers missed 2.7% of the ground balls they reached on their feet, against MLB's 0.85% pitcher fielding errors. The first measurement showed that the miss rate is not the fault: the sim pitcher reaches about three times as many ground balls as MLB pitchers, mostly hard ones.

## 1. Result

- **Cause:** at the end of his reaction time (0.25 s) the pitcher could have his glove anywhere within 1 m of his body, at any height, at once. A real pitcher is finishing his delivery: his glove is at his chest and his hand needs time to get down and across to the ball.
- **Fix:** his glove starts at his chest (1.1 m up) and moves at most 2.3 m/s after his reaction time (§3, agent-models §5.4 "The pitcher's glove"). A ball it cannot reach gets by him.
- **Pitcher first fielder on ground balls:** 19.6% → 10.8% (MLB 2024 6.9%). At 80 mph and over: 17–18% → 3–10% (MLB 2.6–3.6%). With the sim's balls weighted to MLB's directions (§2.3): 85–95 mph 8.3 → 4.0% (MLB 2.9%), 95+ 8.4 → 2.0% (MLB 2.7%).
- **His misses** on balls he reaches on his feet: 2.33% → 1.13% of first attempts (the hard short hops are now out of his reach). MLB charged pitchers a fielding error on 0.95% of the ground balls they fielded first.
- **Games:** runs 3.56 → 3.85 [3.31 → 3.66]; ground-ball hits .233 → .271 [.238 → .270], now above MLB's .245 (§4).

## 2. MLB 2024 against the sim before the change

### 2.1 Data

Baseball Savant, 2024 regular season, every ground ball in weekly requests (52,036 not bunts, 2,429 games). Script `analysis/statcast/pitcher_gb_by_speed.py`. `hit_location` is the first fielder to touch the ball; 1 is the pitcher. Sim: `examples/pitcher_gb_probe.rs`, seeds 0–299, ground balls are launch under 10°.

| | MLB 2024 | Sim before |
|---|---:|---:|
| Pitcher first fielder, share of ground balls | 6.9% | 19.6% |
| Per team-game | 0.74 | 2.71 |
| Exit speed of those balls, median | 67 mph | 88 mph |

### 2.2 By exit speed

| Exit speed | MLB: pitcher first | Sim before | Sim after |
|---|---:|---:|---:|
| under 60 mph | 32.6% | 41.6% | 37.7% |
| 60–70 | 15.5% | 20.2% | 21.6% |
| 70–80 | 6.4% | 17.5% | 12.8% |
| 80–90 | 3.6% | 17.5% | 9.7% |
| 90–100 | 2.8% | 18.1% | 6.3% |
| 100+ | 2.6% | 17.1% | 3.2% |

MLB pitchers field slow balls; above 80 mph almost everything goes by them. The sim's pitcher took about one hard ground ball in six.

### 2.3 Direction

The sim sends about twice MLB's share of ground balls up the middle (within 8° of centre: 21% against 11%; MLB direction from `hc_x`/`hc_y`, the place the ball was fielded, coarse to a few metres). That is the swing (batted-ball direction), not fielding, and a desktop session is changing swings, so it is left alone here. To compare fielding alone, the sim's pitcher share in each direction band is weighted with MLB's direction mix:

| Exit speed | MLB | Sim before | Sim after |
|---|---:|---:|---:|
| under 70 mph | 22.5% | 28.1% | 26.7% |
| 70–85 | 5.6% | 12.3% | 8.8% |
| 85–95 | 2.9% | 8.3% | 4.0% |
| 95+ | 2.7% | 8.4% | 2.0% |

Where the sim pitcher took the balls before: hard balls (95+ mph) at a median 0.57 s after contact, 0.8 m to his side (90th percentile 1.7 m); 85–95 mph at 0.70 s, 1.1 m. Moving him from 60 ft to his place after his stride (54 ft; MLB release point 54.0 ft, `release_pos_y`) changed almost nothing (19.6 → 18.4%). Holding his glove back until 0.45 s or 0.6 s after contact cut only the hardest balls: the gap at 70–95 mph is the distance his glove must go, not his reaction time alone.

## 3. Sources

- **Where his glove is.** At ball release the glove is tucked at the chest (Christoffer, Melugin & Cherny 2019, "A clinician's guide to analysis of the pitching motion", Curr. Rev. Musculoskelet. Med., Table 1). The trunk is bent forward about 45° when the arm stops (41 ± 8° American, 45 ± 8° Japanese professionals at maximum internal rotation, Oi et al. 2019, OJSM 7:2325967119825625, Table 2; 49 ± 9° in follow-through, Christoffer Table 1), the front knee flexed 28–39°. With the chest 0.72 of standing height and the hip 0.53, a 1.88 m pitcher bent 45° over a flexed knee has his chest at about 1.1–1.15 m. `PITCHER_GLOVE_Z` = 1.1 m. The 0.72 and 0.53 are standard body proportions (Drillis & Contini); the step from angles to height is ours.
- **How fast his hand can get there.** Mazyn, Montagne, Savelsbergh & Lenoir 2006, "Reorganization of catching coordination under varying temporal constraints", Motor Control 10:143 (read in full). Nine skilled catchers, arms relaxed at the side, caught balls arriving 15 cm above the shoulder at 8.6–19.7 m/s (flight 976–426 ms). Movement time fell to 335 ± 25 ms at the fastest balls, where they still caught 57%. The wrist's path, side to above the shoulder, is about 0.78 m by body proportions (0.75 m up, 0.21 m forward, their DxW). 0.78 m / 0.335 s = 2.3 m/s: `GLOVE_SPEED_MPS`. Their movement time starts at the first wrist movement, as the sim's reaction time ends at the first visible move.
- **His reaction time.** Lyu, Smith & Smith 2025, "Pitcher reaction time in slow pitch softball", Sports Eng. (open access, read): EMG onset in the catching arm 0.202 ± 0.046 s after contact in play, visible motion about 0.05 s later. The sim's 0.25 s infield reaction fits. They also found pitchers defended themselves 85% of the time with 0.25–0.35 s of movement time, and always with more: a pitcher needs about a quarter to a third of a second of hand movement.

What the sources do not give: the glove's start for any one pitcher (deliveries differ), and a hand speed for reaching down rather than up. The pitcher's body still moves as before (reaction, then the speed law), and a pitcher whose run carries him to the ball still has his glove limited from his chest over his body.

## 4. In games

300 games each, `--seed 0` [`--seed 1000`], main `b3995a6` → `120d755`:

| | Before | After |
|---|---|---|
| Runs per team-game | 3.56 [3.31] | 3.85 [3.66] |
| PA per team-game | 38.2 [38.1] | 38.9 [39.4] |
| K% / BB% | 19.6 / 12.6 [20.1 / 12.5] | 19.9 / 12.4 [20.1 / 12.8] |
| HR/PA | 2.24% [2.23%] | 2.16% [2.16%] |
| Reached on ball in play | 30.9% [30.8%] | 33.6% [32.8%] |
| Ground-ball hits | .233 [.238] | .271 [.270] |
| Line-drive hits | .658 [.635] | .664 [.630] |
| Fly-ball hits | .105 [.086] | .104 [.094] |

The probe figures in §1–§2 are seeds 0–299 on `a899566` (before) and `89b4660` (after).

The run gain is the ground balls the pitcher no longer stops. Ground-ball hits are now .03 above MLB's .245. The cause is outside this change: before it, the sim's grounders hit too often away from the middle (8–30° off centre .26–.30 against MLB .16–.25) and too seldom up the middle (.17 against .39), and the two cancelled. The middle is now .33 (MLB .39); the sides are unchanged. HR/PA moved by about one sampling SD; nothing here touches the bat.

Tests at `120d755`: 622 passed, 2 failed, 4 ignored. The two failures were saved-play tests whose premise was a comebacker the pitcher fields: seed 12 play 105 (76 mph) and play 102 turned 8° (94 mph). Both balls now get by him, as such balls get by MLB pitchers (§2.2). Both tests now replay the ball at 0.7 of its speed (53 and 66 mph), where he fields it and the rules they guard (the feed to the covering second baseman; second covered, no cutoff) are checked as before; that test file passes (40 tests). New test: `a_hard_ground_ball_at_his_feet_gets_by_the_pitcher_finishing_his_delivery` (a ball 0.5 s after contact gets by him, the set shortstop takes it, and he takes it 0.9 s after contact); it fails with the hand-speed limit removed.

## 5. Open

- Grounders away from the middle go for hits too often (above). Not traced; the middle infielders' range and the ball's speed on the grass are the first leads.
- The sim sends twice MLB's share of ground balls up the middle (batting; wait for the swing work).
- Slow balls (under 85 mph) at the mound: still fielded by the pitcher a little more than in MLB at MLB's directions.
- Only the pitcher's hand travel is built. The other fielders' hands (agent-models §5.4, 6 m/s) are not limited; a third baseman on the hardest balls (0.5–0.7 s) is the place to check.
